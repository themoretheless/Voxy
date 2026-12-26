//! The same caster identity and light transform can produce different depths.
use super::{copy, read};
use glam::{Mat4, Vec3};
use std::sync::Arc;
use voxy_render::{SceneMesh, SceneRenderer, SceneSkinner, ShadowMap, SkinnedMesh, SkinnedVertex};

pub(super) fn verify_retained(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &SceneRenderer,
) -> Result<(), Box<dyn std::error::Error>> {
    let map = ShadowMap::new(device, 8, 8)?;
    let quad = SceneMesh::quad([1.; 4]);
    let vertices = quad
        .vertices()
        .iter()
        .map(|v| SkinnedVertex {
            position: v.position,
            normal: [0., 0., 1.],
            uv: [0., 0.],
            joints: [0; 4],
            weights: [65535, 0, 0, 0],
        })
        .collect();
    let skin = SkinnedMesh::new(vertices, quad.indices().to_vec(), 1)?;
    let skinner = SceneSkinner::new(renderer)?;
    let source = skinner.upload_source(Arc::new(skin), 0, 1 << 20)?;
    let instance =
        skinner.create_instance(renderer, source, &[Mat4::IDENTITY], [1.; 4], 0, 1 << 20)?;
    let output = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("retained shadow depth proof"),
        size: 4096,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let light = Mat4::from_scale(Vec3::new(2., 2., 1.));
    let transform = map.prepare_transform(light)?;
    let mut failures = Vec::new();
    for (name, z, batch) in [
        ("initial", 0.25, false),
        ("direct", 0.5, false),
        ("batch", 0.75, true),
    ] {
        let mut encoder = device.create_command_encoder(&Default::default());
        let palette = [Mat4::from_translation(Vec3::Z * z)];
        if batch {
            let pose = skinner.prepare_pose(&instance, &palette)?;
            skinner.encode_prepared_poses_batch(queue, &mut encoder, &[pose])?;
        } else {
            skinner.encode_pose(queue, &mut encoder, &instance, &palette)?;
        }
        let draw = transform.draw(instance.geometry())?;
        map.encode(&mut encoder, &[draw])?;
        copy(&map, &mut encoder, &output, 0);
        queue.submit([encoder.finish()]);
        let bytes = read(device, &output)?;
        check(&bytes, name, z, &mut failures);
    }
    // First make the retained depth unambiguous. Then abandon a recording
    // and repeat it in another encoder using the very same prepared draw.
    let mut encoder = device.create_command_encoder(&Default::default());
    map.encode(&mut encoder, &[])?;
    queue.submit([encoder.finish()]);
    let fixed = renderer.upload_mesh(device, &quad)?;
    let draw = map.prepare(&fixed, Mat4::from_translation(Vec3::Z * 0.375) * light)?;
    let mut discarded = device.create_command_encoder(&Default::default());
    map.encode(&mut discarded, std::slice::from_ref(&draw))?;
    drop(discarded);
    let mut encoder = device.create_command_encoder(&Default::default());
    map.encode(&mut encoder, &[draw])?;
    copy(&map, &mut encoder, &output, 0);
    queue.submit([encoder.finish()]);
    check(&read(device, &output)?, "discarded", 0.375, &mut failures);
    if !failures.is_empty() {
        return Err(format!("stale shadow depth: {failures:?}").into());
    }
    println!(
        "SHADOW RETENTION PASS: 256 depth pixels, direct and batched poses, discarded encoder"
    );
    Ok(())
}
fn check(bytes: &[u8], name: &str, z: f32, failures: &mut Vec<String>) {
    let mut invalid = 0;
    for row in bytes.chunks_exact(256).take(8) {
        for data in row[..32].chunks_exact(4) {
            if data != z.to_le_bytes() {
                invalid += 1;
            }
        }
    }
    if invalid > 0 {
        let first = f32::from_le_bytes(bytes[..4].try_into().unwrap());
        failures.push(format!(
            "{name}: {invalid}/64 invalid, first={first}, expected={z}"
        ));
    }
}
