//! Head close-up before and after one second of actual Cosserat hair simulation.
use glam::Vec3;
use voxy_demos::female_complexion;
use voxy_demos::female_demo;
use voxy_demos::female_eyes;
use voxy_demos::full_model_worker;
use voxy_render::{GraphicsOptions, SceneCamera, SceneDraw, SceneProjection, SceneRenderer};
const WIDTH: u32 = 576;
const HEIGHT: u32 = 768;
const ROW_BYTES: usize = WIDTH as usize * 4;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<_> = std::env::args().collect();
    let option_path = |name| option_path(&arguments, name);
    let mut model = female_demo::FemaleDemo::new()?;
    model.animation_only = true;
    if let Some(path) = option_path("--hair-preset")? {
        let parameters = voxy_demos::hair_parameters::HairParameters::from_json(
            &std::fs::read_to_string(path)?,
        )?;
        model.set_hair_parameters(parameters)?;
    }
    let output = option_path("--output")?.unwrap_or("/tmp/voxy-cosserat-hair.png");
    // Compose the hair BSDF from the active preset's HairSurfaceMaterial
    // (roughness/cuticle), matching the female_render secondary path.
    let hair_material_shader = voxy_demos::female_hair::ribbon_shader(
        &voxy_demos::HairMaterial::from_surface_material(&model.hair_surface_material()),
    );
    let instance = GraphicsOptions::default().create_instance();
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))?;
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))?;
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    let camera = camera();
    let transform = renderer.create_transform(&device, camera.view_projection()?)?;
    transform.update_view_position(&queue, camera.eye)?;
    transform.update_scene_material(
        &queue,
        glam::Mat4::IDENTITY,
        [WIDTH as f32, HEIGHT as f32, 1., 1.],
        [0., 0., 1., 0.],
    )?;
    pollster::block_on(renderer.reload_shader(&device, female_eyes::MATERIAL_SHADER))?;
    let texture = complexion_texture(&renderer, &device, &queue)?;
    let targets = Targets::new(&device);
    // Dedicated hair partition with the composed BSDF, like female_render's
    // secondary path: the body keeps the default material, hair uses
    // hair_bsdf.wgsl + female_hair_material.wgsl with injected material
    // constants so `--hair-preset` roughness/cuticle are visible here.
    let initial_mesh = model.mesh_with_hair_ribbons()?;
    // Generated eyes replace the legacy globes, as in female_render.
    let mut eye = voxy_demos::female_eye_surface::FemaleEyeSurface::new(
        &renderer,
        &device,
        &queue,
        &model.eye_frame(),
        false,
    )?;
    let mut partitions = renderer.upload_shared_mesh_partitions(&device, &initial_mesh)?;
    let mut hair_geometry = partitions.pop().ok_or("missing hair partition")?;
    let mut geometry = partitions.pop().ok_or("missing body partition")?;
    update_partitions(&queue, &initial_mesh, &mut geometry, &mut hair_geometry)?;
    pollster::block_on(renderer.set_geometry_opaque_shader(
        &device,
        &mut hair_geometry,
        &hair_material_shader,
    ))?;
    let mut frames = Vec::new();
    for frame in 0..2 {
        if frame == 1 {
            for _ in 0..60 {
                model.advance(1. / 60.)?;
            }
        }
        let mesh = model.mesh_with_hair_ribbons()?;
        update_partitions(&queue, &mesh, &mut geometry, &mut hair_geometry)?;
        eye.update(&queue, &model.eye_frame(), &mesh)?;
        let mut draws = vec![
            SceneDraw {
                geometry: &geometry,
                texture: &texture,
                transform: &transform,
                overlay: false,
            },
            SceneDraw {
                geometry: &hair_geometry,
                texture: &texture,
                transform: &transform,
                overlay: false,
            },
        ];
        eye.append_draws(&transform, &mut draws);
        frames.push(targets.render(&renderer, &device, &queue, &draws)?);
    }
    if let Some(error) = pollster::block_on(scope.pop()) {
        return Err(error.into());
    }
    let mut pixels = Vec::new();
    for y in 0..HEIGHT as usize {
        for frame in &frames {
            pixels.extend_from_slice(&frame[y * ROW_BYTES..(y + 1) * ROW_BYTES]);
        }
    }
    image::save_buffer(output, &pixels, WIDTH * 2, HEIGHT, image::ColorType::Rgba8)?;
    println!("HAIR RENDER PASS: {output} (rest / simulated one second)");
    Ok(())
}
fn option_path<'a>(
    arguments: &'a [String],
    name: &str,
) -> Result<Option<&'a str>, Box<dyn std::error::Error>> {
    arguments
        .iter()
        .position(|a| a == name)
        .map(|i| {
            arguments
                .get(i + 1)
                .map(String::as_str)
                .ok_or_else(|| format!("{name} requires a path").into())
        })
        .transpose()
}
fn camera() -> SceneCamera {
    SceneCamera {
        eye: Vec3::new(0.20, 0.72, 0.70),
        target: Vec3::new(0., 0.64, 0.03),
        up: Vec3::Y,
        projection: SceneProjection::Perspective {
            vertical_fov: 45f32.to_radians(),
            aspect: WIDTH as f32 / HEIGHT as f32,
            near: 0.01,
            far: 10.,
        },
    }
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
/// Offscreen colour and depth targets with a CPU readback buffer.
struct Targets {
    color: wgpu::Texture,
    depth: wgpu::Texture,
    readback: wgpu::Buffer,
}
impl Targets {
    fn new(device: &wgpu::Device) -> Self {
        Self {
            color: target(
                device,
                wgpu::TextureFormat::Rgba8Unorm,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            ),
            depth: target(
                device,
                wgpu::TextureFormat::Depth32Float,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
            ),
            readback: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("hair inspection readback"),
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
        renderer.encode(
            &mut encoder,
            &self
                .color
                .create_view(&wgpu::TextureViewDescriptor::default()),
            &self
                .depth
                .create_view(&wgpu::TextureViewDescriptor::default()),
            wgpu::Color {
                r: 0.08,
                g: 0.10,
                b: 0.14,
                a: 1.,
            },
            draws,
        );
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
/// Uploads the posed mesh and splits it into body and hair draws.
///
/// The partition handles share one vertex buffer; updating the body handle
/// updates positions/normals/colour/AO for both draws.
fn update_partitions(
    queue: &wgpu::Queue,
    mesh: &voxy_render::SceneMesh,
    body: &mut voxy_render::SceneGeometry,
    hair: &mut voxy_render::SceneGeometry,
) -> Result<(), Box<dyn std::error::Error>> {
    let (body_indices, hair_indices) = full_model_worker::partition_hair(mesh)?;
    body.update(queue, mesh)?;
    body.update_index_partition(queue, &female_eyes::without_globes(mesh, &body_indices))?;
    hair.update_index_partition(queue, &hair_indices)?;
    Ok(())
}
fn target(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("hair inspection target"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}
