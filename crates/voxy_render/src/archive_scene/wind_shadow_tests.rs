use super::*;
use crate::archive_hdr_diagnostics::native_output;

fn canopy(device: &wgpu::Device, queue: &wgpu::Queue) -> ArchiveSceneRenderer {
    let mut material = ArchiveMaterialSource {
        parameters: ArchiveMaterial::metallic_roughness([1.; 4], 0., 0.5, 0., -1.),
        images: [None; 4],
        double_sided: true,
    };
    material.parameters.workflow[2] = -2.;
    let vertices = [[-1., 4., 0.], [1., 4., 0.], [0., 6., 0.]].map(|position| ArchiveVertex {
        position,
        normal: [0., 0., 1.],
        tangent: [1., 0., 0., 1.],
        uv: [0.5, 0.5],
    });
    let mesh = ArchiveMeshSource {
        vertices: vertices.to_vec(),
        indices: vec![0, 1, 2, 2, 1, 0],
        instances: vec![ArchiveInstance::new(Mat4::IDENTITY)],
        material: 0,
        center: Vec3::new(0., 5., 0.),
    };
    ArchiveSceneRenderer::new_with_images(
        device,
        queue,
        wgpu::TextureFormat::Rgba16Float,
        16,
        16,
        vec![],
        vec![material],
        vec![mesh],
        &[],
        Vec3::new(-0.25, 0.2, 1.).normalize(),
        [1., 0.9, 0.8, 100_000.],
        (Vec3::splat(-8.), Vec3::splat(8.)),
    )
    .unwrap()
}

#[test]
#[ignore = "reads back complete directional depth on a physical GPU"]
fn first_render_after_bake_uses_the_live_tree_pose() {
    let instance = crate::GraphicsOptions::default().create_instance();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    assert_ne!(adapter.get_info().device_type, wgpu::DeviceType::Cpu);
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("wind shadow reference"),
        size: wgpu::Extent3d {
            width: 16,
            height: 16,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let mut r = canopy(&device, &queue);
    let mut bake = r
        .begin_irradiance_probe_bake(Vec3::ZERO, Vec3::ONE, 1.)
        .unwrap();
    while !r.advance_irradiance_probe_bake(&mut bake).unwrap() {}
    let shadow = |r: &ArchiveSceneRenderer| {
        blake3::hash(&native_output(&device, &queue, &r.shadow).unwrap())
    };
    let old = shadow(&r);
    let draw = |r: &mut ArchiveSceneRenderer| {
        let _ = r.draw(&view, Vec3::new(0., 5., 5.), Vec3::NEG_Z);
        shadow(r)
    };
    r.set_weather_time(0.25);
    let live = draw(&mut r);
    r.shadow_ready = false;
    let forced = draw(&mut r);
    assert_ne!(old, forced, "fixture failed to displace a shadow caster");
    assert_eq!(live, forced, "probe shadow leaked into the live scene");
    r.set_weather(crate::weather::Weather {
        wind: [0.; 2],
        ..Default::default()
    })
    .unwrap();
    let still = draw(&mut r);
    r.shadow_ready = false;
    assert_eq!(
        still,
        draw(&mut r),
        "stopping the wind left a moving shadow"
    );
    assert_ne!(live, still);
    r.set_weather_time(11.);
    assert_eq!(still, draw(&mut r));
}
