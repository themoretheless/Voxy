//! Headless Voxy preview of the procedural eye: textured globe plus corneal catchlight.
use glam::{Mat4, Vec3};
use voxy_model::eye::{
    EyeAnimator, EyeConfig, EyeControl, EyePart, EyePose, IrisColor, IrisParams, Rgba8Image,
    generate,
};
use voxy_render::{
    DiffuseEnvironmentConvolution, GgxDfgLut, GgxEnvironmentPrefilter, SceneCamera, SceneDraw,
    SceneProjection, SceneRenderer,
};

const WIDTH: u32 = 1536;
const HEIGHT: u32 = 1536;
const SHADER: &str = include_str!("eye_preview.wgsl");

fn main() -> Result<(), Box<dyn std::error::Error>> {
    pollster::block_on(run())
}

#[expect(
    clippy::too_many_lines,
    reason = "single-pass headless GPU preview setup and readback"
)]
async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let output = arguments
        .next()
        .unwrap_or_else(|| "artifacts/eye-preview".to_owned());
    let animate = arguments.any(|argument| argument == "--animate");
    let directional = std::env::var("VOXY_EYE_LIGHT").as_deref() == Ok("directional");
    let (width, height) = if animate { (768, 768) } else { (WIDTH, HEIGHT) };
    std::fs::create_dir_all(&output)?;
    let color = match std::env::var("VOXY_EYE_COLOR").as_deref() {
        Ok("brown") => IrisColor::Brown,
        Ok("amber") => IrisColor::Amber,
        Ok("hazel") => IrisColor::Hazel,
        Ok("blue") => IrisColor::Blue,
        Ok("gray") => IrisColor::Gray,
        _ => IrisColor::Green,
    };
    let seed = std::env::var("VOXY_EYE_SEED")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(42);
    let config = EyeConfig {
        seed,
        iris: IrisParams::preset(color),
        texture_size: 2048,
        ..EyeConfig::default()
    };
    let mut eye = generate(&config)?;
    if let Ok(path) = std::env::var("VOXY_EYE_PHOTO") {
        let photograph = image::open(path)?.to_rgba8();
        let (width, height) = photograph.dimensions();
        eye.textures.iris_color = Rgba8Image::from_raw(width, height, photograph.into_raw())
            .ok_or("invalid photographic iris texture")?;
    }
    // The preview's opaque pipeline uses alpha zero only as a corneal-material tag.
    // Its shader discards clear areas and emits physical catchlights/Fresnel reflection.
    for mesh in &mut eye.meshes {
        match mesh.part {
            EyePart::Cornea => mesh.material.base_color_factor[3] = 0.0,
            EyePart::Iris => mesh.material.base_color_factor[3] = 0.75,
            _ => {}
        }
    }
    image::save_buffer(
        format!("{output}/iris-detail.png"),
        eye.textures.iris_color.as_raw(),
        eye.textures.iris_color.width(),
        eye.textures.iris_color.height(),
        image::ColorType::Rgba8,
    )?;

    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = instance.request_adapter(&Default::default()).await?;
    let (device, queue) = adapter.request_device(&Default::default()).await?;
    println!("Eye preview GPU: {:?}", adapter.get_info());
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut renderer = SceneRenderer::new_lambert(&device, wgpu::TextureFormat::Rgba8Unorm);
    renderer.enable_msaa4(&device).await?;
    let environment = GgxEnvironmentPrefilter::new(&device, 256)?;
    let diffuse = DiffuseEnvironmentConvolution::new(&device, 256)?;
    let dfg = GgxDfgLut::new(&device, 64)?;
    let studio = studio_cube(256, directional);
    for face in 0..6 {
        for texture in [environment.input(), diffuse.input()] {
            write_cube_face(&queue, texture, 256, face, &studio);
        }
    }
    let mut environment_encoder = device.create_command_encoder(&Default::default());
    environment.encode(&mut environment_encoder);
    diffuse.encode(&mut environment_encoder);
    dfg.encode(&mut environment_encoder);
    queue.submit([environment_encoder.finish()]);
    renderer
        .enable_full_environment_lighting(&device, &environment, &dfg, &diffuse)
        .await?;
    let scene = eye.to_scene_meshes()?;
    let mut sclera = renderer.upload_mesh(&device, &scene[0].geometry)?;
    let mut iris = renderer.upload_mesh(&device, &scene[1].geometry)?;
    let mut pupil = renderer.upload_mesh(&device, &scene[2].geometry)?;
    for geometry in [&mut sclera, &mut iris, &mut pupil] {
        renderer
            .set_geometry_opaque_shader(&device, geometry, SHADER)
            .await?;
    }
    let sclera_texture = renderer.upload_image(
        &device,
        &queue,
        &material_atlas(
            &eye.textures.sclera_color,
            &eye.textures.sclera_normal,
            &eye.textures.sclera_orm,
        )?
        .to_image_asset(voxy_render::ImageLimits::default())?,
        voxy_render::TextureSampling::default(),
    )?;
    let iris_texture = renderer.upload_image(
        &device,
        &queue,
        &material_atlas(
            &eye.textures.iris_color,
            &eye.textures.iris_normal,
            &eye.textures.iris_orm,
        )?
        .to_image_asset(voxy_render::ImageLimits::default())?,
        voxy_render::TextureSampling::default(),
    )?;
    let white = renderer.upload_texture(&device, &queue, 1, 1, &[255; 4])?;

    let camera = SceneCamera {
        eye: Vec3::new(0.003, 0.002, 0.058),
        target: Vec3::new(0.0, 0.0, 0.003),
        up: Vec3::Y,
        projection: SceneProjection::Perspective {
            vertical_fov: 30.0_f32.to_radians(),
            aspect: 1.0,
            near: 0.001,
            far: 0.2,
        },
    };
    let transform = renderer.create_transform(&device, camera.view_projection()?)?;
    transform.update_scene_material(
        &queue,
        Mat4::IDENTITY,
        [0.0, 1.0, 1.0, 1.0],
        [f32::from(directional), 0.0, 1.0, 0.0],
    )?;
    transform.update_view_position(&queue, camera.eye)?;
    let color = target(
        &device,
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        1,
        width,
        height,
    );
    let multisample_color = target(
        &device,
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
        4,
        width,
        height,
    );
    let multisample_depth = target(
        &device,
        wgpu::TextureFormat::Depth32Float,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
        4,
        width,
        height,
    );
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("eye preview readback"),
        size: u64::from(width * height * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let draws = [
        SceneDraw {
            geometry: &sclera,
            texture: &sclera_texture,
            transform: &transform,
            overlay: false,
        },
        SceneDraw {
            geometry: &iris,
            texture: &iris_texture,
            transform: &transform,
            overlay: false,
        },
        SceneDraw {
            geometry: &pupil,
            texture: &white,
            transform: &transform,
            overlay: false,
        },
    ];
    let views = [
        ("eye-3d", camera),
        (
            "iris-macro",
            SceneCamera {
                eye: Vec3::new(0.0006, 0.0004, 0.035),
                target: Vec3::new(0.0, 0.0, 0.0103),
                ..camera
            },
        ),
        (
            "eye-angle",
            SceneCamera {
                eye: Vec3::new(0.026, 0.012, 0.049),
                target: Vec3::new(0.0, 0.0, 0.003),
                ..camera
            },
        ),
        (
            "eye-profile",
            SceneCamera {
                eye: Vec3::new(0.046, 0.004, 0.023),
                target: Vec3::new(0.0, 0.0, 0.004),
                ..camera
            },
        ),
    ];
    for (name, view) in views {
        transform.update(&queue, view.view_projection()?)?;
        transform.update_view_position(&queue, view.eye)?;
        save_view(
            &renderer,
            &device,
            &queue,
            &color,
            &multisample_color,
            &multisample_depth,
            &readback,
            &draws,
            &format!("{output}/{name}.png"),
            width,
            height,
        )?;
    }
    if animate {
        let frames = format!("{output}/frames");
        std::fs::create_dir_all(&frames)?;
        let mut animator = EyeAnimator::new(seed);
        for _ in 0..48 {
            animator.update(1.0 / 24.0, preview_control(0.0))?;
        }
        transform.update(&queue, camera.view_projection()?)?;
        transform.update_view_position(&queue, camera.eye)?;
        for frame in 0..192 {
            let pose = animator.update(1.0 / 24.0, preview_control(frame as f32 / 24.0))?;
            eye.apply_pose(pose)?;
            transform.update_scene_material(
                &queue,
                Mat4::from_quat(pose.gaze_rotation.inverse()),
                [0.0, 1.0, 1.0, 1.0],
                [f32::from(directional), 0.0, 1.0, 0.0],
            )?;
            let posed = eye.to_scene_meshes()?;
            for (geometry, mesh) in [&mut sclera, &mut iris, &mut pupil].into_iter().zip(&posed) {
                geometry.update(&queue, &mesh.geometry)?;
            }
            let draws = [
                SceneDraw {
                    geometry: &sclera,
                    texture: &sclera_texture,
                    transform: &transform,
                    overlay: false,
                },
                SceneDraw {
                    geometry: &iris,
                    texture: &iris_texture,
                    transform: &transform,
                    overlay: false,
                },
                SceneDraw {
                    geometry: &pupil,
                    texture: &white,
                    transform: &transform,
                    overlay: false,
                },
            ];
            save_view(
                &renderer,
                &device,
                &queue,
                &color,
                &multisample_color,
                &multisample_depth,
                &readback,
                &draws,
                &format!("{frames}/frame-{frame:04}.png"),
                width,
                height,
            )?;
        }
    }
    if let Some(error) = scope.pop().await {
        return Err(error.into());
    }
    println!("Eye previews saved in {output}; iris color texture saved as iris-detail.png");
    Ok(())
}

#[expect(clippy::too_many_arguments, reason = "explicit GPU readback resources")]
fn save_view(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    color: &wgpu::Texture,
    multisample_color: &wgpu::Texture,
    multisample_depth: &wgpu::Texture,
    readback: &wgpu::Buffer,
    draws: &[SceneDraw<'_>],
    path: &str,
    width: u32,
    height: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut encoder = device.create_command_encoder(&Default::default());
    renderer.encode_msaa4(
        &mut encoder,
        &multisample_color.create_view(&Default::default()),
        &multisample_depth.create_view(&Default::default()),
        &color.create_view(&Default::default()),
        wgpu::Color {
            r: 0.012,
            g: 0.016,
            b: 0.022,
            a: 1.0,
        },
        draws,
    )?;
    encoder.copy_texture_to_buffer(
        color.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
        },
        color.size(),
    );
    queue.submit([encoder.finish()]);
    let (sender, receiver) = std::sync::mpsc::channel();
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
    device.poll(wgpu::PollType::wait_indefinitely())?;
    receiver.recv()??;
    let pixels = readback.slice(..).get_mapped_range()?;
    image::save_buffer(path, &pixels, width, height, image::ColorType::Rgba8)?;
    drop(pixels);
    readback.unmap();
    Ok(())
}

fn preview_control(time: f32) -> EyeControl {
    let (yaw, pitch, luminance_cd_m2) = if time < 1.2 {
        (0.0, 0.0, 1_000.0)
    } else if time < 2.4 {
        (18.0, 4.0, 1_000.0)
    } else if time < 3.6 {
        (-16.0, -6.0, 12_000.0)
    } else if time < 4.8 {
        (8.0, 10.0, 12_000.0)
    } else if time < 6.4 {
        (0.0, 0.0, 400.0)
    } else {
        (0.0, 0.0, 1_000.0)
    };
    EyeControl {
        gaze_direction: Some(EyePose::from_gaze_angles(yaw, pitch, 4.0).gaze_direction()),
        luminance_cd_m2,
        micro_movements: true,
    }
}

fn material_atlas(
    color: &Rgba8Image,
    normal: &Rgba8Image,
    orm: &Rgba8Image,
) -> Result<Rgba8Image, Box<dyn std::error::Error>> {
    let width = color.width();
    let height = color.height();
    if normal.width() != width
        || normal.height() != height
        || orm.width() != width
        || orm.height() != height
    {
        return Err("material atlas dimensions differ".into());
    }
    let row_bytes = width as usize * 4;
    let atlas_row_bytes = row_bytes * 3;
    let mut pixels = vec![0; atlas_row_bytes * height as usize];
    for y in 0..height as usize {
        for (panel, image) in [color, normal, orm].into_iter().enumerate() {
            let source = y * row_bytes;
            let destination = y * atlas_row_bytes + panel * row_bytes;
            pixels[destination..destination + row_bytes]
                .copy_from_slice(&image.as_raw()[source..source + row_bytes]);
        }
    }
    Ok(Rgba8Image::from_raw(width * 3, height, pixels).ok_or("invalid material atlas")?)
}

fn studio_cube(size: u32, directional: bool) -> Vec<[u16; 4]> {
    let mut pixels = Vec::with_capacity((size * size * 6) as usize);
    let key = Vec3::new(-0.46, 0.63, 0.72).normalize();
    let strip = Vec3::new(0.68, 0.28, 0.68).normalize();
    let key_size = if directional {
        [0.045, 0.035]
    } else {
        [0.135, 0.080]
    };
    let fill_size = if directional {
        [0.014, 0.050]
    } else {
        [0.028, 0.115]
    };
    let key_intensity = if directional { 28.0 } else { 18.0 };
    let fill_intensity = if directional { 2.5 } else { 9.0 };
    for face in 0..6 {
        for y in 0..size {
            for x in 0..size {
                let u = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                let v = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                let direction = match face {
                    0 => Vec3::new(1.0, -v, -u),
                    1 => Vec3::new(-1.0, -v, u),
                    2 => Vec3::new(u, 1.0, v),
                    3 => Vec3::new(u, -1.0, -v),
                    4 => Vec3::new(u, -v, 1.0),
                    _ => Vec3::new(-u, -v, -1.0),
                }
                .normalize();
                let sky = ((direction.y + 0.25) / 1.1).clamp(0.0, 1.0);
                let mut rgb = Vec3::new(0.018, 0.023, 0.032).lerp(Vec3::new(0.20, 0.24, 0.30), sky);
                let main = studio_softbox(direction, key, key_size);
                let secondary = studio_softbox(direction, strip, fill_size);
                rgb += Vec3::new(1.0, 0.975, 0.93) * main * key_intensity;
                rgb += Vec3::new(0.80, 0.88, 1.0) * secondary * fill_intensity;
                pixels.push([
                    half::f16::from_f32(rgb.x).to_bits(),
                    half::f16::from_f32(rgb.y).to_bits(),
                    half::f16::from_f32(rgb.z).to_bits(),
                    half::f16::ONE.to_bits(),
                ]);
            }
        }
    }
    pixels
}

fn studio_softbox(direction: Vec3, light: Vec3, half_size: [f32; 2]) -> f32 {
    let forward = direction.dot(light);
    if forward <= 0.0 {
        return 0.0;
    }
    let right = Vec3::Y.cross(light).normalize();
    let up = light.cross(right);
    let local = [direction.dot(right) / forward, direction.dot(up) / forward];
    let edge = |value: f32, half: f32| {
        let t = ((value.abs() - half * 0.86) / (half * 0.28)).clamp(0.0, 1.0);
        1.0 - t * t * (3.0 - 2.0 * t)
    };
    edge(local[0], half_size[0]) * edge(local[1], half_size[1])
}

fn write_cube_face(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    size: u32,
    face: u32,
    pixels: &[[u16; 4]],
) {
    let face_pixels = &pixels[(face * size * size) as usize..((face + 1) * size * size) as usize];
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d {
                x: 0,
                y: 0,
                z: face,
            },
            aspect: wgpu::TextureAspect::All,
        },
        bytemuck::cast_slice(face_pixels),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size * 8),
            rows_per_image: Some(size),
        },
        wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
    );
}

fn target(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
    sample_count: u32,
    width: u32,
    height: u32,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("eye preview target"),
        size: wgpu::Extent3d {
            width,
            height,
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
