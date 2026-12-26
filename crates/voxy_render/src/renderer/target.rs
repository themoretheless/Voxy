//! Window and memory-backed resident terrain use the same pipelines, depth
//! target, uploads and pass encoders. Only a surface can present a frame.
use super::{Renderer, RendererError, SurfaceState};
use crate::GraphicsOptions;
use std::time::Duration;

#[derive(Debug)]
pub(super) enum Target {
    Window(wgpu::Surface<'static>),
    Memory(wgpu::TextureView),
}

impl Target {
    pub(super) fn configuration(
        surface: Option<&wgpu::Surface<'static>>,
        adapter: &wgpu::Adapter,
        width: u32,
        height: u32,
        options: GraphicsOptions,
    ) -> Result<wgpu::SurfaceConfiguration, RendererError> {
        let (width, height) = (width.max(1), height.max(1));
        if let Some(s) = surface {
            let mut config = s
                .get_default_config(adapter, width, height)
                .ok_or(RendererError::UnsupportedSurface)?;
            if let Some(mode) = options.present.mode()
                && s.get_capabilities(adapter).present_modes.contains(&mode)
            {
                config.present_mode = mode;
            }
            return Ok(config);
        }
        Ok(wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: wgpu::TextureFormat::Bgra8UnormSrgb,
            width,
            height,
            color_space: wgpu::SurfaceColorSpace::Auto,
            desired_maximum_frame_latency: 1,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: wgpu::CompositeAlphaMode::Opaque,
            view_formats: vec![],
        })
    }

    pub(super) fn new(
        surface: Option<wgpu::Surface<'static>>,
        device: &wgpu::Device,
        config: &wgpu::SurfaceConfiguration,
        active: bool,
    ) -> Self {
        if let Some(window) = surface {
            if active {
                window.configure(device, config);
            }
            Self::Window(window)
        } else {
            Self::Memory(memory_view(device, config))
        }
    }

    pub(super) fn configure(&mut self, device: &wgpu::Device, config: &wgpu::SurfaceConfiguration) {
        match self {
            Self::Window(window) => window.configure(device, config),
            Self::Memory(view) => *view = memory_view(device, config),
        }
    }

    pub(super) fn get_current_texture(&self) -> Result<wgpu::CurrentSurfaceTexture, RendererError> {
        match self {
            Self::Window(window) => Ok(window.get_current_texture()),
            Self::Memory(_) => Err(RendererError::UnsupportedSurface),
        }
    }
}

fn memory_view(device: &wgpu::Device, config: &wgpu::SurfaceConfiguration) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("Voxy offscreen resident terrain"),
            size: wgpu::Extent3d {
                width: config.width,
                height: config.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

impl Renderer {
    /// Initialize the resident terrain pipeline without a window or display.
    /// The color attachment is render-only. It cannot be copied to the CPU.
    ///
    /// # Errors
    /// Reports invalid sizes and the same GPU failures as native startup.
    pub async fn new_offscreen(
        width: u32,
        height: u32,
        options: GraphicsOptions,
    ) -> Result<Self, RendererError> {
        let instance = options.create_instance();
        Self::initialize(None, width, height, options, instance).await
    }

    /// Submit and wait for one resident voxel pass without presenting.
    ///
    /// A supplied `FrameTimestamps` pair is written at the beginning and end
    /// of the voxel pass. Resolve the batch only after the whole run is idle;
    /// Metal can otherwise copy a pass' end sample before it is visible and
    /// mix two submissions (see [`FrameTimestampBatch::read_ms`]).
    ///
    /// # Errors
    /// Rejects a window target, suspended renderer or a failed submission.
    pub fn render_resident_offscreen(
        &mut self,
        timestamps: Option<crate::FrameTimestamps<'_>>,
    ) -> Result<(), RendererError> {
        let submission = self.submit_resident_offscreen(timestamps)?;
        self.wait_resident_offscreen(submission)
    }

    /// Queue one terrain frame. Keep the queue bounded and drain before resolving timestamps.
    /// # Errors
    /// Rejects suspended, lost or window-backed renderers.
    pub fn submit_resident_offscreen(
        &mut self,
        timestamps: Option<crate::FrameTimestamps<'_>>,
    ) -> Result<wgpu::SubmissionIndex, RendererError> {
        self.check_device()?;
        let Target::Memory(view) = &self.surface else {
            return Err(RendererError::UnsupportedSurface);
        };
        if self.state == SurfaceState::Suspended {
            return Err(RendererError::UnsupportedSurface);
        }
        let view = view.clone();
        self.refresh_skinned_lod(false)?;
        let timestamp_writes = timestamps.and_then(|timing| timing.writes(true, true));
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Voxy resident offscreen encoder"),
            });
        self.encode_resident_voxels_to_targets(
            &mut encoder,
            &view,
            &self.depth_view,
            true,
            timestamp_writes,
            [None, None, None],
        );
        Ok(self.queue.submit([encoder.finish()]))
    }

    /// Wait up to five seconds for a frame submitted by this renderer.
    /// # Errors
    /// Reports missed deadlines or device loss.
    pub fn wait_resident_offscreen(
        &self,
        submission: wgpu::SubmissionIndex,
    ) -> Result<(), RendererError> {
        self.device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(Duration::from_secs(5)),
            })
            .map_err(|e| RendererError::OffscreenWait(e.to_string()))?;
        self.check_device()?;
        Ok(())
    }
}
