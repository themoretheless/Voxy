//! Diagnostic replay. A completed texture cannot qualify a presented frame.
use super::*;
use image::ImageEncoder;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8UnormSrgb;
struct Target {
    device: wgpu::Device,
    queue: wgpu::Queue,
    color: wgpu::TextureView,
    read: wgpu::Buffer,
}
impl Target {
    fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("3D control diagnostic"),
            size: wgpu::Extent3d {
                width: W,
                height: H,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let read = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("3D control readback"),
            size: u64::from(W) * u64::from(H) * 4,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            device,
            queue,
            color: texture.create_view(&Default::default()),
            read,
        }
    }
    fn frame(
        &self,
        scene: &mut Scene,
        mode: Mode,
        phase: f32,
        capture: bool,
    ) -> Result<(scene::Counts, Vec<u8>)> {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let counts = scene.encode(&mut encoder, &self.color, phase, mode, capture, None)?;
        if capture {
            encoder.copy_texture_to_buffer(
                self.color.texture().as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &self.read,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(W * 4),
                        rows_per_image: Some(H),
                    },
                },
                self.color.texture().size(),
            );
        }
        let submission = self.queue.submit([encoder.finish()]);
        let mapping = capture.then(|| {
            let (send, recv) = std::sync::mpsc::sync_channel(1);
            self.read
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |result| {
                    let _ = send.send(result);
                });
            recv
        });
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(Duration::from_secs(5)),
        })?;
        let mut png = Vec::new();
        if let Some(mapping) = mapping {
            mapping.recv_timeout(Duration::from_secs(1))??;
            let mut rgba = self.read.slice(..).get_mapped_range()?.to_vec();
            self.read.unmap();
            for pixel in rgba.chunks_exact_mut(4) {
                pixel.swap(0, 2);
            }
            image::codecs::png::PngEncoder::new(&mut png).write_image(
                &rgba,
                W,
                H,
                image::ExtendedColorType::Rgba8,
            )?;
        }
        Ok((counts, png))
    }
}

pub(super) async fn run(out: &Path) -> Result<()> {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = instance.request_adapter(&Default::default()).await?;
    let info = adapter.get_info();
    if info.backend != wgpu::Backend::Metal
        || !matches!(
            info.device_type,
            wgpu::DeviceType::IntegratedGpu | wgpu::DeviceType::DiscreteGpu
        )
    {
        return Err("physical Metal GPU required".into());
    }
    let (device, queue) = adapter.request_device(&Default::default()).await?;
    let renderer = SceneRenderer::new(&device, FORMAT);
    let mut scene = Scene::with_renderer(device.clone(), queue.clone(), renderer).await?;
    let target = Target::new(device, queue);
    let pixels = verify::run_with(out, |mode, phase| {
        target.frame(&mut scene, mode, phase, true)
    })?;
    let mut samples = Vec::with_capacity(SAMPLES);
    let mut last = Instant::now();
    for frame in 0..WARM + SAMPLES {
        let phase = (frame as f32 - WARM as f32) * std::f32::consts::TAU / SAMPLES as f32;
        let (counts, _) = target.frame(&mut scene, Mode::Full, phase, false)?;
        if !verify::counts_ok(counts) {
            return Err("bad diagnostic frame counts".into());
        }
        let now = Instant::now();
        if frame >= WARM {
            samples.push(u64::try_from((now - last).as_nanos())?);
        }
        last = now;
    }
    let elapsed = samples.iter().sum::<u64>();
    let p = p99(&samples);
    let timing = p <= LIMIT_NS && elapsed <= LIMIT_NS * SAMPLES as u64;
    let report = serde_json::json!({
        "adapter":info.name,"backend":"Metal","mode":"offscreen","format":format!("{FORMAT:?}"),"size":[W,H],
        "release":!cfg!(debug_assertions),"qualified":false,"pixels":pixels,
        "timing":{"interval":"completed texture to completed texture, no acquire or present","samples_ns":samples,
            "warmup":WARM,"mean_fps":SAMPLES as f64*1e9/elapsed as f64,"p99_ns":p,"max_ns":samples.iter().max(),
            "limit_ns":LIMIT_NS,"within_budget":timing}
    });
    std::fs::write(out.join("report.json"), serde_json::to_vec_pretty(&report)?)?;
    println!("3D diagnostic p99={p}ns offscreen only");
    if pixels["passed"] != true || !timing || cfg!(debug_assertions) {
        return Err("diagnostic failed, see report.json".into());
    }
    Ok(())
}
