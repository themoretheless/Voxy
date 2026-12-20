//! Standalone eye-draw diagnostic that does not build the character/application crates.
use glam::Vec3;
use voxy_render::{SceneCamera, SceneDraw, SceneMesh, SceneProjection, SceneRenderer, SceneVertex};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data: serde_json::Value = serde_json::from_slice(&std::fs::read(
        root.join("artifacts/eye-main-renderer/eye-exact-mesh.json"),
    )?)?;
    let positions: Vec<[f32; 3]> = serde_json::from_value(data["positions"].clone())?;
    let uv: Vec<[f32; 2]> = serde_json::from_value(data["uv"].clone())?;
    let indices: Vec<u32> = serde_json::from_value(data["indices"].clone())?;
    let mut vertices: Vec<SceneVertex> = positions
        .iter()
        .zip(&uv)
        .map(|(&position, uv)| SceneVertex {
            position,
            uv: *uv,
            color: [1.0; 4],
        })
        .collect();
    for v in &mut vertices {
        let c = if v.position[0] > 0.0 {
            [0.0328923, 0.712416, 0.121601]
        } else {
            [-0.0328485, 0.712416, 0.121413]
        };
        let n = (Vec3::from_array(v.position) - Vec3::from_array(c)).normalize();
        v.color[..3].copy_from_slice(&(n * 0.5 + Vec3::splat(0.5)).to_array());
    }
    if std::env::args().any(|a| a == "--reverse") {
        let mut indices = indices.clone();
        for t in indices.chunks_exact_mut(3) {
            t.swap(1, 2);
        }
        return render(vertices, indices, root, "eye-diagnostic-reverse.png");
    }
    let name = if std::env::args().any(|a| a == "--simple") {
        "eye-diagnostic-simple.png"
    } else {
        "eye-diagnostic.png"
    };
    render(vertices, indices, root, name)
}

#[allow(
    clippy::too_many_lines,
    reason = "self-contained GPU regression diagnostic"
)]
fn render(
    vertices: Vec<SceneVertex>,
    indices: Vec<u32>,
    root: std::path::PathBuf,
    name: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let instance = wgpu::Instance::default();
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))?;
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))?;
    let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8UnormSrgb);
    let vertex_count = vertices.len();
    let mesh =
        SceneMesh::new(vertices, indices)?
            .with_material_coordinates(vec![[0.0, 0.0, 0.00175]; vertex_count])?;
    println!(
        "DIAGNOSTIC vertices={} indices={}",
        mesh.vertices().len(),
        mesh.indices().len()
    );
    let mut geometry = renderer.upload_mesh(&device, &mesh)?;
    let simple = r"
struct Transform { mvp: mat4x4<f32>, previous_mvp: mat4x4<f32>, camera: vec4<f32>, world: mat4x4<f32>, viewport: vec4<f32> }
@group(0) @binding(0) var<uniform> transform: Transform;
@vertex fn vs_main(@location(0) position: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) color: vec4<f32>, @location(3) normal: vec3<f32>, @location(4) film_optics: vec4<f32>, @location(5) material_point: vec3<f32>) -> @builtin(position) vec4<f32> {
    return transform.mvp * vec4<f32>(position, 1.0);
}
@fragment fn fs_main() -> @location(0) vec4<f32> { return vec4<f32>(1.0, 0.0, 0.5, 1.0); }
";
    let shader = if std::env::args().any(|a| a == "--simple") {
        simple
    } else {
        include_str!("../../voxy_demos/src/female_eye_surface.wgsl")
    };
    pollster::block_on(renderer.set_geometry_opaque_shader(&device, &mut geometry, shader))?;
    let atlas = image::open(root.join("artifacts/eye-main-renderer/eye-atlas.png"))?.to_rgba8();
    let texture = renderer.upload_texture(
        &device,
        &queue,
        atlas.width(),
        atlas.height(),
        atlas.as_raw(),
    )?;
    let camera = SceneCamera {
        eye: Vec3::new(0.052, 0.716, 0.215),
        target: Vec3::new(0.033, 0.712, 0.130),
        up: Vec3::Y,
        projection: SceneProjection::Perspective {
            vertical_fov: 45f32.to_radians(),
            aspect: 0.75,
            near: 0.01,
            far: 10.0,
        },
    };
    let transform = renderer.create_transform(&device, camera.view_projection()?)?;
    transform.update_view_position(&queue, camera.eye)?;
    let texture_desc = |format, usage| wgpu::TextureDescriptor {
        label: None,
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
    };
    let color = device.create_texture(&texture_desc(
        wgpu::TextureFormat::Rgba8UnormSrgb,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    ));
    let depth = device.create_texture(&texture_desc(
        wgpu::TextureFormat::Depth32Float,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    ));
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 576 * 768 * 4,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    renderer.encode(
        &mut encoder,
        &color.create_view(&Default::default()),
        &depth.create_view(&Default::default()),
        wgpu::Color {
            r: 0.08,
            g: 0.10,
            b: 0.14,
            a: 1.0,
        },
        &[SceneDraw {
            geometry: &geometry,
            texture: &texture,
            transform: &transform,
            overlay: false,
        }],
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
    if name == "eye-diagnostic.png" {
        // Regression: the faulty atlas-alpha discard made the right half of
        // the opaque globe transparent. Both fixed-camera sclera probes must
        // remain substantially brighter than the dark background.
        for x in [220_usize, 385] {
            let offset = (380 * 576 + x) * 4;
            let rgb = &pixels[offset..offset + 3];
            assert!(
                rgb.iter().all(|&channel| channel > 70),
                "missing sclera at x={x}: {rgb:?}"
            );
        }
    }
    let output = root.join("artifacts/eye-main-renderer").join(name);
    image::save_buffer(output, &pixels, 576, 768, image::ColorType::Rgba8)?;
    Ok(())
}
