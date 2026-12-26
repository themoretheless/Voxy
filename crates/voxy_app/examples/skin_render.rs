use glam::Vec3;
use voxy_demos::female_complexion;
#[allow(dead_code)]
// Renders the supplied full-body physical skin and its displacement map offscreen.
// Run with VOXY_SKIN_ONLY=1 to isolate skin from optional hair dynamics.
use voxy_demos::female_demo;
use voxy_demos::female_eyes;
use voxy_render::{GraphicsOptions, SceneCamera, SceneDraw, SceneProjection, SceneRenderer};

const WIDTH: u32 = 576;
const HEIGHT: u32 = 768;
const ROW_BYTES: usize = WIDTH as usize * 4;
const SEQUENCE_DIRECTORY: &str = "/tmp/voxy-full-character-frames";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let options = Options::parse();
    let mut model = options.model()?;
    if options.sequence {
        std::fs::create_dir_all(SEQUENCE_DIRECTORY)?;
    }
    let instance = GraphicsOptions::default().create_instance();
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))?;
    println!("Model smoke on {:?}", adapter.get_info());
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))?;
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut renderer = if options.msaa {
        require_four_samples(&adapter)?;
        SceneRenderer::new_msaa4(&device, wgpu::TextureFormat::Rgba8Unorm)
    } else {
        SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm)
    };
    pollster::block_on(renderer.reload_shader(&device, female_eyes::MATERIAL_SHADER))?;
    let mesh = model.mesh()?;
    // Generated eyes replace the legacy globes, as in female_render.
    let mut geometry = renderer.upload_mesh(&device, &female_eyes::partition_globes(&mesh)?.0)?;
    let mut eye = voxy_demos::female_eye_surface::FemaleEyeSurface::new(
        &renderer,
        &device,
        &queue,
        &model.eye_frame(),
        false,
    )?;
    let texture = complexion_texture(&renderer, &device, &queue)?;
    let camera = options.camera();
    let transform = renderer.create_transform(&device, camera.view_projection()?)?;
    transform.update_view_position(&queue, camera.eye)?;
    let targets = Targets::new(&device, options.msaa);
    let mut frames = Vec::new();
    let mut timings = Timings::default();
    for frame in 0..if options.sequence { 120 } else { 2 } {
        for _ in 0..options.steps_per_frame() {
            let started = std::time::Instant::now();
            model.advance(options.step_seconds())?;
            timings.record_step(started, model.solver_ms);
        }
        // The smoke verifier requires eight physical steps; the first sequence
        // sample contains six. Every subsequent sample validates the full state.
        if !options.sequence || model.steps >= 8 {
            model.verify()?;
        }
        model.show_skin = !options.sequence && frame == 1 && !options.strain;
        model.show_strain = !options.sequence && frame == 1 && options.strain;
        let started = std::time::Instant::now();
        let mesh = model.mesh()?;
        geometry.update(&queue, &female_eyes::partition_globes(&mesh)?.0)?;
        timings.meshes.push(started.elapsed().as_secs_f64() * 1000.);
        eye.update(&queue, &model.eye_frame(), &mesh)?;
        let mut draws = vec![SceneDraw {
            geometry: &geometry,
            texture: &texture,
            transform: &transform,
            overlay: false,
        }];
        eye.append_draws(&transform, &mut draws);
        let pixels = targets.render(&renderer, &device, &queue, &draws)?;
        assert!(
            pixels
                .chunks_exact(4)
                .filter(|p| p[0] > 70 || p[2] > 150)
                .count()
                > 1000,
            "body missing from render"
        );
        if options.sequence {
            image::save_buffer(
                format!("{SEQUENCE_DIRECTORY}/{frame:04}.png"),
                &pixels,
                WIDTH,
                HEIGHT,
                image::ColorType::Rgba8,
            )?;
        } else {
            frames.push(pixels);
        }
    }
    if let Some(error) = pollster::block_on(scope.pop()) {
        return Err(error.into());
    }
    timings.print();
    if options.sequence {
        println!(
            "PASS: full physical character rendered across {} steps and the six-second rig loop",
            model.steps
        );
        return Ok(());
    }
    save_side_by_side(options.output(), &frames)?;
    println!("PASS: full-body physical skin and selected diagnostic rendered");
    Ok(())
}

/// Command-line switches.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent command-line flags"
)]
struct Options {
    sequence: bool,
    frame_step: bool,
    probe: bool,
    msaa: bool,
    face: bool,
    strain: bool,
    side: bool,
    bare: bool,
}

impl Options {
    fn parse() -> Self {
        let flag = |name: &str| std::env::args().any(|a| a == name);
        Self {
            sequence: flag("--sequence"),
            frame_step: flag("--frame-step"),
            probe: flag("--probe"),
            msaa: !flag("--no-msaa"),
            face: flag("--face"),
            strain: flag("--strain"),
            side: flag("--side"),
            bare: flag("--bare"),
        }
    }

    fn model(&self) -> Result<female_demo::FemaleDemo, Box<dyn std::error::Error>> {
        let mut model = female_demo::FemaleDemo::new()?;
        model.show_complexion = !self.bare;
        model.animation_only = false;
        model.probe_enabled = self.probe;
        if self.probe {
            model.pressing = false;
        }
        model.preview_camera_eye = Some(self.preview_eye());
        Ok(model)
    }

    /// Viewpoint of the face, side or front preview.
    fn preview_eye(&self) -> Vec3 {
        if self.face {
            Vec3::new(0., 0.715, 0.57)
        } else if self.side {
            Vec3::new(2.4, 0.1, 0.4)
        } else {
            Vec3::new(0.4, 0.1, 2.4)
        }
    }

    fn camera(&self) -> SceneCamera {
        SceneCamera {
            eye: if self.probe {
                Vec3::new(0.20, 0.18, 0.65)
            } else {
                self.preview_eye()
            },
            target: if self.probe {
                Vec3::new(0., 0.16, 0.1)
            } else if self.face {
                Vec3::new(0., 0.70, 0.12)
            } else {
                Vec3::ZERO
            },
            up: Vec3::Y,
            projection: SceneProjection::Perspective {
                vertical_fov: 45f32.to_radians(),
                aspect: WIDTH as f32 / HEIGHT as f32,
                near: 0.01,
                far: 10.,
            },
        }
    }

    /// Physical steps between two rendered frames.
    fn steps_per_frame(&self) -> usize {
        if self.sequence {
            if self.frame_step { 1 } else { 6 }
        } else if self.probe {
            40
        } else {
            30
        }
    }

    fn step_seconds(&self) -> f64 {
        if self.sequence && self.frame_step {
            0.05
        } else {
            1.0 / 120.0
        }
    }

    fn output(&self) -> &'static str {
        if self.probe {
            "/tmp/voxy-skin-probe-preview.png"
        } else if self.side {
            "/tmp/voxy-skin-side-preview.png"
        } else if self.strain {
            "/tmp/voxy-skin-strain-preview.png"
        } else {
            "/tmp/voxy-skin-preview.png"
        }
    }
}

fn save_side_by_side(path: &str, frames: &[Vec<u8>]) -> image::ImageResult<()> {
    let mut pixels = Vec::new();
    for y in 0..HEIGHT as usize {
        for frame in frames {
            pixels.extend_from_slice(&frame[y * ROW_BYTES..(y + 1) * ROW_BYTES]);
        }
    }
    image::save_buffer(
        path,
        &pixels,
        WIDTH * frames.len() as u32,
        HEIGHT,
        image::ColorType::Rgba8,
    )
}

fn require_four_samples(adapter: &wgpu::Adapter) -> Result<(), Box<dyn std::error::Error>> {
    for format in [
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureFormat::Depth32Float,
    ] {
        if !adapter
            .get_texture_format_features(format)
            .flags
            .contains(wgpu::TextureFormatFeatureFlags::MULTISAMPLE_X4)
        {
            return Err("four-sample character rendering unsupported".into());
        }
    }
    Ok(())
}

fn complexion_texture(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<voxy_render::SceneTexture, voxy_render::SceneError> {
    renderer.upload_texture_with_sampling(
        device,
        queue,
        female_complexion::WIDTH,
        female_complexion::SIZE,
        female_complexion::atlas(),
        voxy_render::TextureSampling {
            min_filter: voxy_render::TextureFilter::Linear,
            mag_filter: voxy_render::TextureFilter::Linear,
            ..Default::default()
        },
    )
}

/// CPU time of physical steps, solvers and mesh updates in milliseconds.
#[derive(Default)]
struct Timings {
    steps: Vec<f64>,
    solvers: [Vec<f64>; 2],
    meshes: Vec<f64>,
}

impl Timings {
    fn record_step(&mut self, started: std::time::Instant, solver_ms: [f64; 2]) {
        self.steps.push(started.elapsed().as_secs_f64() * 1000.);
        for (samples, elapsed) in self.solvers.iter_mut().zip(solver_ms) {
            samples.push(elapsed);
        }
    }

    fn print(mut self) {
        for (name, samples) in ["Skin", "Hair"].into_iter().zip(&self.solvers) {
            println!(
                "{name} solver CPU: mean {:.2} ms",
                samples.iter().sum::<f64>() / samples.len() as f64
            );
        }
        self.meshes.sort_by(f64::total_cmp);
        let mean_step = self.steps.iter().sum::<f64>() / self.steps.len() as f64;
        self.steps.sort_by(f64::total_cmp);
        println!(
            "Physical step CPU: {} samples, mean {:.2} ms, p95 {:.2} ms, max {:.2} ms",
            self.steps.len(),
            mean_step,
            self.steps[self.steps.len() * 95 / 100],
            self.steps.last().unwrap()
        );
        println!(
            "Mesh update CPU: median {:.2} ms, max {:.2} ms",
            self.meshes[self.meshes.len() / 2],
            self.meshes.last().unwrap()
        );
    }
}

/// Single-sample output with optional four-sample attachments and a CPU readback buffer.
struct Targets {
    color: wgpu::Texture,
    depth: wgpu::Texture,
    multisample: Option<(wgpu::Texture, wgpu::Texture)>,
    readback: wgpu::Buffer,
}

impl Targets {
    fn new(device: &wgpu::Device, msaa: bool) -> Self {
        let color = |samples| {
            target(
                device,
                wgpu::TextureFormat::Rgba8Unorm,
                wgpu::TextureUsages::RENDER_ATTACHMENT
                    | if samples == 1 {
                        wgpu::TextureUsages::COPY_SRC
                    } else {
                        wgpu::TextureUsages::empty()
                    },
                samples,
            )
        };
        let depth = |samples| {
            target(
                device,
                wgpu::TextureFormat::Depth32Float,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
                samples,
            )
        };
        Self {
            color: color(1),
            depth: depth(1),
            multisample: msaa.then(|| (color(4), depth(4))),
            readback: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("model readback"),
                size: (ROW_BYTES * HEIGHT as usize) as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }),
        }
    }

    /// Renders the draws and returns the frame's RGBA pixels.
    fn render(
        &self,
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        draws: &[SceneDraw],
    ) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let output = self
            .color
            .create_view(&wgpu::TextureViewDescriptor::default());
        let clear = wgpu::Color {
            r: 0.08,
            g: 0.10,
            b: 0.14,
            a: 1.,
        };
        if let Some((ms_color, ms_depth)) = &self.multisample {
            renderer.encode_msaa4(
                &mut encoder,
                &ms_color.create_view(&wgpu::TextureViewDescriptor::default()),
                &ms_depth.create_view(&wgpu::TextureViewDescriptor::default()),
                &output,
                clear,
                draws,
            )?;
        } else {
            renderer.encode(
                &mut encoder,
                &output,
                &self
                    .depth
                    .create_view(&wgpu::TextureViewDescriptor::default()),
                clear,
                draws,
            );
        }
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.color,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(ROW_BYTES as u32),
                    rows_per_image: Some(HEIGHT),
                },
            },
            self.color.size(),
        );
        queue.submit([encoder.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        self.readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |r| {
                let _ = tx.send(r);
            });
        device.poll(wgpu::PollType::wait_indefinitely())?;
        rx.recv()??;
        let pixels = self.readback.slice(..).get_mapped_range()?.to_vec();
        self.readback.unmap();
        Ok(pixels)
    }
}

fn target(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
    sample_count: u32,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("model target"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}
