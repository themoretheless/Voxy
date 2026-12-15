use glam::Vec3;
use std::time::Instant;
use voxy_render::{scene_fog::*, *};
fn main() {
    let instance = GraphicsOptions::default().create_instance();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    println!(
        "adapter {} {:?}",
        adapter.get_info().name,
        adapter.get_info().backend
    );
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut pass = pollster::block_on(SceneFogPass::new(
        &device,
        format,
        include_str!("../../../crates/voxy_render/src/scene/material.wgsl"),
    ))
    .unwrap();
    let ordinary = SceneRenderer::new(&device, format);
    let cam = SceneCamera {
        eye: Vec3::Z * 3.,
        target: Vec3::ZERO,
        up: Vec3::Y,
        projection: SceneProjection::Perspective {
            vertical_fov: 1.1,
            aspect: 16. / 9.,
            near: 0.1,
            far: 1000.,
        },
    };
    let quad = SceneMesh::new(
        [
            [-1., -1., 0.],
            [1., -1., 1.],
            [0.7, 1., 0.],
            [-0.95, 0.6, 1.],
        ]
        .into_iter()
        .map(|position| SceneVertex {
            position,
            uv: [0.; 2],
            color: [0.73, 0.4, 0.1, 1.],
        })
        .collect(),
        vec![0, 2, 1, 0, 3, 2],
    )
    .unwrap();
    let geometry = ordinary.upload_mesh(&device, &quad).unwrap();
    let tex = ordinary
        .upload_texture(&device, &queue, 1, 1, &[255; 4])
        .unwrap();
    let transform = ordinary
        .create_transform(&device, cam.view_projection().unwrap())
        .unwrap();
    let draws = [SceneDraw {
        geometry: &geometry,
        texture: &tex,
        transform: &transform,
        overlay: false,
    }];
    let grid = ExtinctionGridView {
        shape: [1; 3],
        origin: [-6., -3., -6.],
        spacing: [12., 6., 12.],
        extinction_m_inverse: &[0.08],
    };
    let light = DirectionalScatteringOptions {
        direction_to_light: [-0.45, 0.84, 0.6],
        irradiance_rgb: [1.11; 3],
        albedo: 0.75,
        asymmetry: 0.15,
        samples: 24,
    };
    for (w, h, n, msaa4) in [
        (1920, 1080, 31, true),
        (640, 360, 101, true),
        (640, 360, 101, false),
    ] {
        let targets =
            pollster::block_on(pass.targets(&device, [w, h], FogSampling { msaa4, xray: false }))
                .unwrap();
        let output = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = output.create_view(&Default::default());
        for i in 0..(n + 5) {
            let start = Instant::now();
            let mut encoder = device.create_command_encoder(&Default::default());
            let frame = pollster::block_on(pass.encode(
                &device,
                &mut encoder,
                &view,
                &targets,
                FogView {
                    region: [0, 0, w, h],
                    camera: cam,
                    draws: &draws,
                    grid,
                    scattering: Some(light),
                    shadow_transport: None,
                },
            ))
            .unwrap();
            queue.submit([encoder.finish()]);
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            let us = start.elapsed().as_secs_f64() * 1e6;
            if i == 0 {
                println!("frame {w}-{msaa4} {}", frame.allocation_bytes());
            }
            if i >= 5 {
                println!("{w}-{msaa4} {us}");
            }
        }
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(w * h * 4),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            output.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * w),
                    rows_per_image: None,
                },
            },
            output.size(),
        );
        queue.submit([encoder.finish()]);
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let bytes = buffer.slice(..).get_mapped_range().unwrap();
        std::fs::write(
            format!("{}-{w}-{msaa4}.rgba", std::env::args().next().unwrap()),
            &*bytes,
        )
        .unwrap();
    }
}
