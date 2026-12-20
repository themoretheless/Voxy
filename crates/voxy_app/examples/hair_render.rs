//! Head close-up before and after one second of actual Cosserat hair simulation.
use glam::Vec3;
use voxy_demos::female_complexion;
use voxy_demos::female_demo;
use voxy_demos::female_eyes;
use voxy_demos::full_model_worker;
use voxy_render::{GraphicsOptions, SceneCamera, SceneDraw, SceneProjection, SceneRenderer};
#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<_> = std::env::args().collect();
    let option_path = |name: &str| -> Result<Option<&str>, Box<dyn std::error::Error>> {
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
    };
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
    let camera = SceneCamera {
        eye: Vec3::new(0.20, 0.72, 0.70),
        target: Vec3::new(0., 0.64, 0.03),
        up: Vec3::Y,
        projection: SceneProjection::Perspective {
            vertical_fov: 45f32.to_radians(),
            aspect: 0.75,
            near: 0.01,
            far: 10.,
        },
    };
    let transform = renderer.create_transform(&device, camera.view_projection()?)?;
    transform.update_view_position(&queue, camera.eye)?;
    transform.update_scene_material(
        &queue,
        glam::Mat4::IDENTITY,
        [576., 768., 1., 1.],
        [0., 0., 1., 0.],
    )?;
    pollster::block_on(renderer.reload_shader(&device, female_eyes::MATERIAL_SHADER))?;
    let texture = renderer.upload_texture_with_sampling(
        &device,
        &queue,
        female_complexion::WIDTH,
        female_complexion::SIZE,
        female_complexion::atlas(),
        voxy_render::TextureSampling {
            min_filter: voxy_render::TextureFilter::Linear,
            mag_filter: voxy_render::TextureFilter::Linear,
            ..Default::default()
        },
    )?;
    let color = target(
        &device,
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
    let depth = target(
        &device,
        wgpu::TextureFormat::Depth32Float,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    );
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("hair inspection readback"),
        size: 2304 * 768,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    // Dedicated hair partition with the composed BSDF, like female_render's
    // secondary path: the body keeps the default material, hair uses
    // hair_bsdf.wgsl + female_hair_material.wgsl with injected material
    // constants so `--hair-preset` roughness/cuticle are visible here.
    let initial_mesh = model.mesh_with_hair_ribbons()?;
    let (initial_body, initial_hair) = full_model_worker::partition_hair(&initial_mesh)?;
    let mut partitions = renderer.upload_shared_mesh_partitions(&device, &initial_mesh)?;
    let mut hair_geometry = partitions.pop().ok_or("missing hair partition")?;
    let mut geometry = partitions.pop().ok_or("missing body partition")?;
    geometry.update_index_partition(&queue, &initial_body)?;
    hair_geometry.update_index_partition(&queue, &initial_hair)?;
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
        let (body_indices, hair_indices) = full_model_worker::partition_hair(&mesh)?;
        // The partition handles share one vertex buffer; updating the body
        // handle updates positions/normals/colour/AO for both draws.
        geometry.update(&queue, &mesh)?;
        geometry.update_index_partition(&queue, &body_indices)?;
        hair_geometry.update_index_partition(&queue, &hair_indices)?;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        renderer.encode(
            &mut encoder,
            &color.create_view(&wgpu::TextureViewDescriptor::default()),
            &depth.create_view(&wgpu::TextureViewDescriptor::default()),
            wgpu::Color {
                r: 0.08,
                g: 0.10,
                b: 0.14,
                a: 1.,
            },
            &[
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
            ],
        );
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &color,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(2304),
                    rows_per_image: Some(768),
                },
            },
            color.size(),
        );
        queue.submit([encoder.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        readback.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        device.poll(wgpu::PollType::wait_indefinitely())?;
        rx.recv()??;
        let pixels = readback.slice(..).get_mapped_range()?;
        frames.push(pixels.to_vec());
        drop(pixels);
        readback.unmap();
    }
    if let Some(error) = pollster::block_on(scope.pop()) {
        return Err(error.into());
    }
    let mut pixels = Vec::new();
    for y in 0..768 {
        for frame in &frames {
            pixels.extend_from_slice(&frame[y * 2304..(y + 1) * 2304]);
        }
    }
    image::save_buffer(output, &pixels, 1152, 768, image::ColorType::Rgba8)?;
    println!("HAIR RENDER PASS: {output} (rest / simulated one second)");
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
            width: 576,
            height: 768,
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
