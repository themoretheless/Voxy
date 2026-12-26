use super::*;

#[test]
fn reject_device_limits_before_allocating_pair_streams() {
    assert_eq!(SAMPLE_SIZE, 60);
    let mut limits = wgpu::Limits::default();
    assert_eq!(input_size(&limits, 128), Some(4 + 60 * 64));
    assert_eq!(input_size(&limits, 127), None);
    assert_eq!(input_size(&limits, 0), None);
    assert_eq!(input_size(&limits, usize::MAX - 1), None);
    limits.max_compute_workgroups_per_dimension = 1;
    assert_eq!(input_size(&limits, 130), None);
    limits.max_storage_buffer_binding_size = 4607;
    assert_eq!(input_size(&limits, 128), None);
    limits.max_storage_buffers_per_shader_stage = 3;
    assert_eq!(input_size(&limits, 4), None);
}

fn read(device: &wgpu::Device, queue: &wgpu::Queue, src: &wgpu::Buffer) -> Vec<u8> {
    let size = src.size();
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ribbon verification"),
        size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(src, 0, &buffer, 0, size);
    queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            tx.send(result).unwrap();
        });
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    rx.recv().unwrap().unwrap();
    buffer.slice(..).get_mapped_range().unwrap().to_vec()
}

fn station(i: u32) -> SceneRibbonSample {
    let t = i as f32 / 64.;
    let centre = SceneVertex {
        position: [t, -t, 0.001],
        uv: [-7., t],
        color: [0.125, 0.5, 0.75, t],
    };
    let tangent = [1., 0., -t];
    let profile = [0.00004 * t, 0.64, t];
    SceneRibbonSample {
        centre,
        tangent,
        profile,
    }
}

#[test]
#[ignore = "requires a compute-capable adapter"]
fn paired_attributes_are_bit_exact_across_workgroups_and_fallback() {
    let instance = crate::GraphicsOptions::default().create_instance();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    let v = SceneMesh::quad([0.5; 4]).vertices()[0];
    let mesh = SceneMesh::new(vec![v; 130], vec![0, 1, 128, 1, 128, 129]).unwrap();
    let (mut geometry, transfer) =
        pollster::block_on(renderer.upload_paired_ribbons(&device, &mesh)).unwrap();
    let mut transfer = transfer.unwrap();
    let samples: Vec<_> = (0..65).map(station).collect();
    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    let mut coords = Vec::new();
    for sample in &samples {
        let profile = sample.profile;
        vertices.extend([sample.centre; 2]);
        normals.extend([sample.tangent; 2]);
        coords.extend([[-profile[0], -profile[1], profile[2]], profile]);
    }
    let before = geometry.shadow_key();
    assert_eq!(
        transfer.update(&queue, &mut geometry, &samples[..64]),
        Err(SceneError::InvalidGeometry)
    );
    let mut bad = samples.clone();
    bad[64].tangent[1] = f32::NAN;
    assert_eq!(
        transfer.update(&queue, &mut geometry, &bad),
        Err(SceneError::NonFiniteVertex)
    );
    let mut other = renderer.upload_mesh(&device, &mesh).unwrap();
    assert_eq!(
        transfer.update(&queue, &mut other, &samples),
        Err(SceneError::InvalidGeometry)
    );
    assert_eq!(before, geometry.shadow_key());
    transfer.update(&queue, &mut geometry, &samples).unwrap();
    assert_ne!(before, geometry.shadow_key());
    let mut encoder = device.create_command_encoder(&Default::default());
    transfer.encode(&mut encoder);
    queue.submit([encoder.finish()]);
    assert_eq!(
        read(&device, &queue, &geometry.vertices),
        bytemuck::cast_slice::<_, u8>(&vertices)
    );
    assert_eq!(
        read(&device, &queue, &geometry.normals),
        bytemuck::cast_slice::<_, u8>(&normals)
    );
    assert_eq!(
        read(&device, &queue, &geometry.material_coordinates),
        bytemuck::cast_slice::<_, u8>(&coords)
    );
    let rev = geometry.shadow_key();
    for invalid in [vec![0, 1, 128], vec![0, 1], vec![], vec![0; 9]] {
        assert_eq!(
            transfer.update_level(&queue, &mut geometry, &samples[..64], invalid),
            Err(SceneError::InvalidGeometry)
        );
        assert_eq!(geometry.shadow_key(), rev);
        assert_eq!(geometry.index_count(), 6);
    }
    transfer
        .update_level(&queue, &mut geometry, &samples[..64], vec![0, 1, 127])
        .unwrap();
    assert_eq!(geometry.index_count(), 3);
    assert_eq!(transfer.groups, 1);
    assert_eq!(
        transfer.update(&queue, &mut geometry, &samples),
        Err(SceneError::InvalidGeometry)
    );
    transfer
        .update(&queue, &mut geometry, &samples[..64])
        .unwrap();
    transfer
        .update_level(&queue, &mut geometry, &samples, mesh.indices().to_vec())
        .unwrap();
    assert_eq!(geometry.index_count(), 6);
    assert_eq!(transfer.groups, 2);
    geometry.update(&queue, &mesh).unwrap();
    let old: Vec<_> = mesh.vertices().iter().map(|v| v.position).collect();
    assert_eq!(
        read(&device, &queue, &geometry.material_coordinates),
        bytemuck::cast_slice::<_, u8>(&old)
    );
    assert_eq!(
        read(&device, &queue, &geometry.vertices),
        bytemuck::cast_slice::<_, u8>(mesh.vertices())
    );
    geometry
        .update_index_partition(&queue, &[127, 128, 129])
        .unwrap();
    assert_eq!(
        transfer.update(&queue, &mut geometry, &samples),
        Err(SceneError::InvalidGeometry)
    );
    assert!(pollster::block_on(scope.pop()).is_none());
}
