//! Compare the browser-compatible pass with the compute path on one GPU.
//! Both see the same front occluder, textured background and camera.
use voxy_render::{
    DirectionalScatteringOptions, ExtinctionGridView, LAMBERT_SCENE_SHADER, SceneCamera, SceneDraw,
    SceneProjection,
    scene_fog::{FogSampling, FogView, RasterFogPass, RasterFogView, SceneFogPass},
};

type Failure = Box<dyn std::error::Error>;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

fn read_pair(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    mut encoder: wgpu::CommandEncoder,
    outputs: &[wgpu::TextureView; 2],
) -> Result<Vec<u8>, Failure> {
    let extent = outputs[0].texture().size();
    let row = extent.width * 4;
    let offset = u64::from(row) * u64::from(extent.height);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("paired fog frames"),
        size: offset * 2,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    for (i, color) in outputs.iter().enumerate() {
        encoder.copy_texture_to_buffer(
            color.texture().as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: i as u64 * offset,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(extent.height),
                },
            },
            extent,
        );
    }
    queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
    device.poll(wgpu::PollType::wait_indefinitely())?;
    rx.recv()??;
    let pixels = buffer.slice(..).get_mapped_range()?.to_vec();
    buffer.unmap();
    let (a, b) = pixels.split_at(pixels.len() / 2);
    let changed = a
        .iter()
        .zip(b)
        .filter(|(left, right)| left != right)
        .count();
    let max = a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap();
    if changed != 0 {
        for (index, (compute, raster)) in a
            .iter()
            .zip(b)
            .enumerate()
            .filter(|(_, (x, y))| x != y)
            .take(8)
        {
            eprintln!(
                "sample {} {} channel {} compute={compute} fragment={raster}",
                index / 4 % extent.width as usize,
                index / 4 / extent.width as usize,
                index % 4
            );
        }
    }
    assert_eq!(changed, 0, "compute/fragment mismatch, maximum delta {max}");
    Ok(a.to_vec())
}

pub(super) fn compare(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    camera: SceneCamera,
    depth: &wgpu::Texture,
    draws: &[SceneDraw<'_>],
) -> Result<(), Failure> {
    let mut compute = pollster::block_on(SceneFogPass::new(device, FORMAT, LAMBERT_SCENE_SHADER))?;
    let mut raster = RasterFogPass::new(device, FORMAT, None)?;
    let sampling = FogSampling {
        msaa4: false,
        xray: false,
    };
    let size = [depth.width(), depth.height()];
    let targets = pollster::block_on(compute.targets(device, size, sampling))?;
    let depth = depth.create_view(&Default::default());
    let outputs = std::array::from_fn(|_| {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("fog regression"),
                size: depth.texture().size(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            })
            .create_view(&Default::default())
    });
    let parallel = SceneCamera {
        projection: SceneProjection::Orthographic {
            left: -1.,
            right: 1.,
            bottom: -1.,
            top: 1.,
            near: 0.1,
            far: 10.,
        },
        ..camera
    };
    for camera in [camera, parallel] {
        for draw in draws {
            draw.transform.update(queue, camera.view_projection()?)?;
        }
        let mut previous = Vec::new();
        for (sigma, samples) in [(0., 0), (0.7, 0), (0.7, 1), (0.7, 24), (1.1, 128)] {
            println!(
                "FOG COMPARISON {:?} sigma={sigma} samples={samples}",
                camera.projection
            );
            let grid = ExtinctionGridView {
                origin: [0.; 3],
                spacing: [2., 1., 1.],
                shape: [1; 3],
                extinction_m_inverse: &[sigma],
            };
            let scattering = (samples != 0).then_some(DirectionalScatteringOptions {
                direction_to_light: [-0.45, 0.84, 0.6],
                irradiance_rgb: [1.11; 3],
                albedo: 0.75,
                asymmetry: 0.15,
                samples,
            });
            let mut encoder = device.create_command_encoder(&Default::default());
            let _frame = pollster::block_on(compute.encode(
                device,
                &mut encoder,
                &outputs[0],
                &targets,
                FogView {
                    region: [0, 0, size[0], size[1]],
                    camera,
                    draws,
                    grid,
                    scattering,
                    shadow_transport: None,
                },
            ))?;
            raster.encode(
                &mut encoder,
                &outputs[1],
                &depth,
                RasterFogView {
                    camera,
                    draws,
                    grid,
                    scattering,
                },
            )?;
            let current = read_pair(device, queue, encoder, &outputs)?;
            assert!(current.iter().any(|&v| v > 0 && v < 255));
            assert!(
                previous != current,
                "unchanged fog response at {samples} samples"
            );
            previous = current;
        }
    }
    println!(
        "FOG FRAGMENT PASS frames=10 pixels={} changed_bytes=0",
        size[0] * size[1] * 10
    );
    Ok(())
}
