//! A fixed-size offscreen frame target for both PNG capture and measured runs.
//! No surface, event loop, presentation or monitor is involved.
use super::{StandaloneGraphics, StandaloneRuntime, create_offscreen_tex, scene_views};
use image::ImageEncoder as _;
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};
use voxy_render::{FrameTimestampBatch, SceneRenderer};

const MAX_IN_FLIGHT: usize = 2;
const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

#[derive(Debug)]
pub struct OffscreenRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    info: wgpu::AdapterInfo,
    gfx: StandaloneGraphics,
    size: [u32; 2],
    output: wgpu::Texture,
    output_view: wgpu::TextureView,
    depth: wgpu::TextureView,
    msaa: Option<(wgpu::TextureView, wgpu::TextureView)>,
    pending: VecDeque<wgpu::SubmissionIndex>,
    measurements: Option<FrameTimestampBatch>,
    count: u32,
    expected: u32,
}

impl OffscreenRenderer {
    #[cfg(test)]
    pub(super) fn create_for_test(
        runtime: &mut StandaloneRuntime,
        size: [u32; 2],
    ) -> Result<Self, String> {
        Self::create(runtime, size, 0)
    }

    #[cfg(test)]
    pub(super) fn graphics(&self) -> &StandaloneGraphics {
        &self.gfx
    }

    #[cfg(test)]
    pub(super) fn graphics_mut(&mut self) -> &mut StandaloneGraphics {
        &mut self.gfx
    }

    #[cfg(test)]
    pub(super) fn reload(
        &mut self,
        current: &StandaloneRuntime,
        next: &StandaloneRuntime,
    ) -> Result<(), String> {
        self.gfx.reload(&self.device, &self.queue, current, next)
    }

    fn create(
        runtime: &mut StandaloneRuntime,
        size: [u32; 2],
        expected: u32,
    ) -> Result<Self, String> {
        let [width, height] = size;
        if width == 0
            || height == 0
            || width > 4096
            || height > 4096
            || width * height > 4096 * 2160
        {
            return Err("capture dimensions must fit 4096 per axis and 4096 x 2160 pixels".into());
        }
        // A capture at tick zero has no UI snapshot yet.
        runtime
            .ui
            .refresh(&runtime.project.loaded.graph, [width as f32, height as f32])
            .map_err(|e| e.to_string())?;
        let instance = voxy_render::GraphicsOptions::default().create_instance();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
            .map_err(|e| format!("no GPU adapter: {e}"))?;
        let required_features = if expected > 0 {
            wgpu::Features::TIMESTAMP_QUERY
        } else {
            wgpu::Features::empty()
        };
        if !adapter.features().contains(required_features) {
            return Err("offscreen profiling requires GPU pass timestamps".into());
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features,
            ..Default::default()
        }))
        .map_err(|e| format!("GPU device request failed: {e}"))?;
        let measurements = if expected == 0 {
            None
        } else {
            Some(FrameTimestampBatch::new(&device, &queue, expected)?)
        };
        let supports_msaa = [COLOR, DEPTH].into_iter().all(|fmt| {
            adapter
                .get_texture_format_features(fmt)
                .flags
                .contains(wgpu::TextureFormatFeatureFlags::MULTISAMPLE_X4)
        });
        let renderer = if supports_msaa {
            SceneRenderer::new_msaa4(&device, COLOR)
        } else {
            SceneRenderer::new(&device, COLOR)
        };
        let gfx = StandaloneGraphics::build(&device, &queue, renderer, runtime)?;
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let output = create_offscreen_tex(
            &device,
            width,
            height,
            COLOR,
            usage | wgpu::TextureUsages::COPY_SRC,
            1,
        );
        let output_view = output.create_view(&Default::default());
        let attachment = |fmt, samples| {
            create_offscreen_tex(&device, width, height, fmt, usage, samples)
                .create_view(&Default::default())
        };
        let depth = attachment(DEPTH, 1);
        let msaa = supports_msaa.then(|| (attachment(COLOR, 4), attachment(DEPTH, 4)));
        Ok(Self {
            device,
            queue,
            gfx,
            size,
            output,
            output_view,
            depth,
            msaa,
            measurements,
            expected,
            count: 0,
            info: adapter.get_info(),
            pending: VecDeque::with_capacity(MAX_IN_FLIGHT),
        })
    }

    /// Reuse one offscreen renderer for ordinary captured frames without timestamps.
    /// # Errors
    /// Rejects invalid dimensions, unavailable adapters and scene setup failures.
    pub fn new(runtime: &mut StandaloneRuntime, size: [u32; 2]) -> Result<Self, String> {
        Self::create(runtime, size, 0)
    }

    /// Model work for the most recently submitted frame, in view order.
    #[must_use]
    pub fn last_model_views(&self) -> &[super::ModelViewTelemetry] {
        &self.gfx.model_views
    }

    /// Prepare a fixed number of timed frames, optionally preceded by warmup.
    /// # Errors
    /// Rejects invalid dimensions or frame count, unsupported timestamps and setup failures.
    pub fn profiled(
        runtime: &mut StandaloneRuntime,
        size: [u32; 2],
        frames: u32,
    ) -> Result<Self, String> {
        if frames == 0 {
            return Err("offscreen report needs measured frames".into());
        }
        Self::create(runtime, size, frames)
    }

    #[must_use]
    pub fn adapter_info(&self) -> &wgpu::AdapterInfo {
        &self.info
    }

    #[must_use]
    pub fn scene_sample_count(&self) -> u32 {
        if self.msaa.is_some() { 4 } else { 1 }
    }

    fn wait_for(&self, index: wgpu::SubmissionIndex) -> Result<(), String> {
        self.device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(index),
                timeout: Some(Duration::from_secs(30)),
            })
            .map_err(|e| format!("offscreen GPU submission failed: {e}"))?;
        Ok(())
    }

    /// Complete all outstanding work before crossing a measurement boundary.
    /// # Errors
    /// Returns an error if a GPU submission fails to retire in time.
    pub fn drain(&mut self) -> Result<(), String> {
        if let Some(last) = self.pending.back() {
            self.wait_for(last.clone())?;
        }
        self.pending.clear();
        Ok(())
    }

    /// Submit exactly one rendered state, bounding resource retention even without VSync.
    /// Returns the instant at which the CPU finished preparing the draws.
    /// # Errors
    /// Rejects late warmup, excessive samples and encoding or completion failures.
    pub fn submit(
        &mut self,
        runtime: &mut StandaloneRuntime,
        measure: bool,
    ) -> Result<Instant, String> {
        if !measure && self.count > 0 {
            return Err("warmup cannot follow measured frames".into());
        }
        if measure && self.count == 0 {
            self.drain()?;
        } else if self.pending.len() == MAX_IN_FLIGHT {
            self.wait_for(self.pending[0].clone())?;
            self.pending.pop_front();
        }
        let mut timing = if measure {
            Some(
                self.measurements
                    .as_ref()
                    .and_then(|batch| batch.frame(self.count))
                    .ok_or("offscreen timestamp budget exhausted")?,
            )
        } else {
            None
        };
        let (renderer, world, secondary, overlays, split, fog) =
            self.gfx
                .prepare_draws(&self.device, &self.queue, runtime, self.size, &mut timing)?;
        let views = scene_views(&world, &secondary, split, self.size);
        let prepared = Instant::now();
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let mut volume = fog.fog;
        if let Some(pass) = &mut volume {
            pass.encode(
                timing,
                &mut encoder,
                &self.output_view,
                renderer,
                &views,
                &overlays,
            )
            .map_err(|e| e.to_string())?;
        } else {
            let timing =
                voxy_render::encode_shadow_passes(&mut encoder, fog.direct.as_slice(), timing)
                    .map_err(|e| e.to_string())?;
            let (color, depth, resolve) = if let Some((color, depth)) = &self.msaa {
                (color, depth, Some(&self.output_view))
            } else {
                (&self.output_view, &self.depth, None)
            };
            renderer
                .encode_view_frame_timed(
                    &mut encoder,
                    voxy_render::SceneViewTargets {
                        color,
                        depth,
                        resolve,
                        xray_depth: None,
                        overlay_depth: &self.depth,
                    },
                    wgpu::Color::BLACK,
                    &views,
                    &overlays,
                    timing,
                )
                .map_err(|e| e.to_string())?;
        }
        self.pending
            .push_back(self.queue.submit([encoder.finish()]));
        if let Some(fog) = volume {
            fog.submitted(&self.queue);
        }
        self.count += u32::from(measure);
        Ok(prepared)
    }

    /// Read back only the final image. This operation is outside the measured loop.
    /// # Errors
    /// Fails if no image has been submitted or the GPU copy or PNG encoding fails.
    pub fn png(&mut self) -> Result<Vec<u8>, String> {
        if self.pending.is_empty() && self.count == 0 {
            return Err("no rendered image to read".into());
        }
        let encoder = self.device.create_command_encoder(&Default::default());
        let bytes =
            readback_rgba8_png(&self.device, &self.queue, encoder, &self.output, self.size)?;
        self.pending.clear();
        Ok(bytes)
    }

    /// Resolve one timestamp pair per submitted measured frame, in order.
    /// # Errors
    /// Rejects partial reports or missing timestamps.
    pub fn finish(mut self) -> Result<Vec<f64>, String> {
        if self.count != self.expected {
            return Err("incomplete offscreen measurement".into());
        }
        self.drain()?;
        self.measurements
            .ok_or("offscreen profiling not enabled")?
            .read_ms()
    }
}

pub fn capture_offscreen_png(
    runtime: &mut StandaloneRuntime,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    let mut target = OffscreenRenderer::new(runtime, [width, height])?;
    target.submit(runtime, false)?;
    target.png()
}

fn readback_rgba8_png(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    mut encoder: wgpu::CommandEncoder,
    texture: &wgpu::Texture,
    size: [u32; 2],
) -> Result<Vec<u8>, String> {
    let [width, height] = size;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let unpadded = width * 4;
    let padded = unpadded.div_ceil(align) * align;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("voxy_player png readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        texture.size(),
    );
    let submission = queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    device
        .poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(std::time::Duration::from_secs(30)),
        })
        .map_err(|e| e.to_string())?;
    rx.recv_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let view = buffer
        .slice(..)
        .get_mapped_range()
        .map_err(|e| e.to_string())?;
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for row in 0..height as usize {
        let start = row * padded as usize;
        rgba.extend_from_slice(&view[start..start + unpadded as usize]);
    }
    drop(view);
    buffer.unmap();
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(&rgba, width, height, image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(png)
}
