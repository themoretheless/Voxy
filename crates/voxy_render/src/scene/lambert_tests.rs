use super::{
    SceneDraw, SceneGeometry, SceneMesh, SceneRenderer, SceneTexture, SceneTransform, SceneView,
    SceneViewTargets,
};
use crate::{FrameTimestampBatch, ShadowFilter, ShadowMap, ShadowPass, ShadowSettings};
use glam::{Mat4, Vec3};
use std::{sync::Arc, time::Duration};

const MATERIAL: &str = crate::LAMBERT_SCENE_SHADER;
const SIZE: wgpu::Extent3d = wgpu::Extent3d {
    width: 32,
    height: 16,
    depth_or_array_layers: 1,
};

#[derive(Clone, Copy)]
struct Frame {
    filter: Option<ShadowFilter>,
    empty: bool,
    overlay: bool,
    unlit: bool,
    offset: f32,
}

const BASE: Frame = Frame {
    filter: None,
    empty: false,
    overlay: false,
    unlit: false,
    offset: 0.,
};
const ACTIVE: Frame = Frame {
    filter: Some(ShadowFilter::Hard),
    ..BASE
};
const CASES: [Frame; 9] = [
    BASE,
    ACTIVE,
    Frame {
        empty: true,
        ..ACTIVE
    },
    Frame {
        filter: Some(ShadowFilter::Pcf3x3),
        ..ACTIVE
    },
    Frame {
        filter: Some(ShadowFilter::Pcf5x5),
        ..ACTIVE
    },
    Frame {
        overlay: true,
        ..ACTIVE
    },
    Frame {
        unlit: true,
        ..ACTIVE
    },
    Frame {
        offset: 0.4,
        ..ACTIVE
    },
    BASE,
];

fn check_pixels(frame: Frame, data: &[u8]) {
    let radius = match frame.filter {
        Some(ShadowFilter::Pcf5x5) => 2,
        Some(ShadowFilter::Pcf3x3) => 1,
        _ => 0,
    };
    for y in 0..16 {
        for x in 0..32 {
            let expected = if frame.overlay && y < 4 {
                [0, 255, 0, 255]
            } else {
                let mut blocked = 0;
                if frame.filter.is_some()
                    && !frame.empty
                    && !frame.unlit
                    && frame.offset == 0.
                    && x < 16
                {
                    for i in -radius..=radius {
                        for j in -radius..=radius {
                            blocked +=
                                i32::from((0..8).contains(&(x + i)) && (0..16).contains(&(y + j)));
                        }
                    }
                }
                let side = 2 * radius + 1;
                let value = (255. - 204. * blocked as f32 / (side * side) as f32).round() as u8;
                [value, value, value, 255]
            };
            let at = (y * 256 + x * 4) as usize;
            let actual = &data[at..at + 4];
            assert!(
                actual
                    .iter()
                    .zip(expected)
                    .all(|(&a, b)| a.abs_diff(b) <= 1),
                "({x},{y}) {actual:?} expected {expected:?}"
            );
        }
    }
}

fn target(d: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::TextureView {
    d.create_texture(&wgpu::TextureDescriptor {
        size: SIZE,
        format,
        sample_count: 1,
        mip_level_count: 1,
        label: None,
        dimension: wgpu::TextureDimension::D2,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
    .create_view(&Default::default())
}

fn passes<'a>(
    maps: &'a [Arc<ShadowMap>],
    mesh: &'a super::SceneGeometry,
    frame: Frame,
    projection: Mat4,
) -> Vec<ShadowPass<'a>> {
    let blocker =
        Mat4::from_translation(Vec3::new(-0.5, 0., 0.2)) * Mat4::from_scale(Vec3::new(1., 2., 1.));
    if frame.filter.is_none() {
        return Vec::new();
    }
    maps.iter()
        .enumerate()
        .map(|(index, map)| ShadowPass {
            map,
            draws: if index == 0 && !frame.empty {
                vec![map.prepare(mesh, projection * blocker).unwrap()]
            } else {
                vec![]
            },
        })
        .collect()
}

fn readback(d: &wgpu::Device, q: &wgpu::Queue, enc: wgpu::CommandEncoder, buffer: &wgpu::Buffer) {
    let submitted = q.submit([enc.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |r| tx.send(r).unwrap());
    d.poll(wgpu::PollType::Wait {
        submission_index: Some(submitted),
        timeout: Some(Duration::from_secs(5)),
    })
    .unwrap();
    rx.recv_timeout(Duration::from_secs(1)).unwrap().unwrap();
    let bytes = buffer.slice(..).get_mapped_range().unwrap();
    for (frame, data) in CASES.into_iter().zip(bytes.chunks_exact(4096)) {
        check_pixels(frame, data);
    }
    drop(bytes);
    buffer.unmap();
}

fn record_shadows<'t>(
    renderer: &mut SceneRenderer,
    mesh: &super::SceneGeometry,
    maps: &[Arc<ShadowMap>; 2],
    index: usize,
    revision: u64,
    enc: &mut wgpu::CommandEncoder,
    batch: &'t FrameTimestampBatch,
) -> Option<crate::FrameTimestamps<'t>> {
    let frame = CASES[index];
    let projection = Mat4::from_translation(Vec3::new(0., 0., frame.offset));
    let shadow = frame.filter.map(|filter| {
        (
            maps.as_slice(),
            ShadowSettings {
                light_from_world: projection,
                filter,
                bias: 0.,
                enabled: true,
            },
        )
    });
    pollster::block_on(renderer.set_lambert_shadows(MATERIAL, shadow)).unwrap();
    assert_eq!(
        renderer.shader_revision(),
        revision + u64::from(index > 0) + u64::from(index == CASES.len() - 1)
    );
    let layers = passes(maps, mesh, frame, projection);
    let timing =
        crate::shadow_map::encode_shadow_passes(enc, &layers, batch.frame(index as u32)).unwrap();
    let writes = timing.unwrap().writes(true, true).unwrap();
    assert_eq!(
        writes.beginning_of_pass_write_index,
        layers.is_empty().then_some(2 * index as u32)
    );
    assert_eq!(writes.end_of_pass_write_index, Some(2 * index as u32 + 1));
    timing
}

fn copy_frame(
    enc: &mut wgpu::CommandEncoder,
    color: &wgpu::TextureView,
    buffer: &wgpu::Buffer,
    index: usize,
) {
    enc.copy_texture_to_buffer(
        color.texture().as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: index as u64 * 4096,
                bytes_per_row: Some(256),
                rows_per_image: Some(16),
            },
        },
        SIZE,
    );
}
#[test]
#[ignore = "requires a physical GPU with pass timestamps"]
fn directional_lambert_uses_current_view_and_whole_frame_timestamps() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: wgpu::Features::TIMESTAMP_QUERY,
        ..Default::default()
    }))
    .unwrap();
    let d = &device;
    let q = &queue;
    let scope = d.push_error_scope(wgpu::ErrorFilter::Validation);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut renderer = SceneRenderer::new(d, format);
    pollster::block_on(renderer.reload_shader(d, MATERIAL)).unwrap();
    let revision = renderer.shader_revision();
    let mesh = renderer.upload_mesh(d, &SceneMesh::quad([1.; 4])).unwrap();
    let white = renderer.upload_texture(d, q, 1, 1, &[255; 4]).unwrap();
    let green = renderer
        .upload_texture(d, q, 1, 1, &[0, 255, 0, 255])
        .unwrap();
    let world =
        Mat4::from_translation(Vec3::new(0., 0., 0.7)) * Mat4::from_scale(Vec3::new(2., 2., 1.));
    let lit = renderer.create_transform(d, world).unwrap();
    lit.update_scene_material(q, world, [1.; 4], [0., 0., 1., 0.8])
        .unwrap();
    let unlit = renderer.create_transform(d, world).unwrap();
    let ui = renderer
        .create_transform(
            d,
            Mat4::from_translation(Vec3::new(0., 0.75, 0.))
                * Mat4::from_scale(Vec3::new(2., 0.5, 1.)),
        )
        .unwrap();
    let overlays = [SceneDraw {
        geometry: &mesh,
        texture: &green,
        transform: &ui,
        overlay: true,
    }];
    let maps = [0, 1].map(|_| Arc::new(ShadowMap::new(d, 16, 16).unwrap()));
    let color = target(d, format);
    let depth = target(d, wgpu::TextureFormat::Depth32Float);
    let buffer = d.create_buffer(&wgpu::BufferDescriptor {
        size: 4096 * CASES.len() as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        label: None,
        mapped_at_creation: false,
    });
    let batch = FrameTimestampBatch::new(d, q, CASES.len() as u32).unwrap();
    let mut enc = d.create_command_encoder(&Default::default());
    for (index, frame) in CASES.into_iter().enumerate() {
        let timing = record_shadows(
            &mut renderer,
            &mesh,
            &maps,
            index,
            revision,
            &mut enc,
            &batch,
        );
        let draws = [SceneDraw {
            geometry: &mesh,
            texture: &white,
            transform: if frame.unlit { &unlit } else { &lit },
            overlay: false,
        }];
        let views = [0, 16].map(|x| SceneView {
            viewport: [x, 0, 16, 16],
            draws: &draws,
        });
        renderer
            .encode_view_frame_timed(
                &mut enc,
                SceneViewTargets {
                    color: &color,
                    depth: &depth,
                    xray_depth: None,
                    resolve: None,
                    overlay_depth: &depth,
                },
                wgpu::Color::BLACK,
                &views,
                if frame.overlay { &overlays } else { &[] },
                timing,
            )
            .unwrap();
        copy_frame(&mut enc, &color, &buffer, index);
    }
    readback(d, q, enc, &buffer);
    let times = batch.read_ms().unwrap();
    assert_eq!(times.len(), CASES.len());
    assert!(times.iter().all(|t| *t > 0. && t.is_finite()));
    assert!(pollster::block_on(scope.pop()).is_none());
    eprintln!(
        "directional Lambert: {} timed frames, {} pixels, GPU ms {times:?}",
        CASES.len(),
        CASES.len() * 512
    );
}

fn gpu_target_texture(d: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::Texture {
    d.create_texture(&wgpu::TextureDescriptor {
        size: SIZE,
        format,
        sample_count: 1,
        mip_level_count: 1,
        label: Some("lambert light color target"),
        dimension: wgpu::TextureDimension::D2,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

fn read_frames(
    d: &wgpu::Device,
    q: &wgpu::Queue,
    enc: wgpu::CommandEncoder,
    buffer: &wgpu::Buffer,
    frames: usize,
) -> Vec<u8> {
    let submitted = q.submit([enc.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |r| tx.send(r).unwrap());
    d.poll(wgpu::PollType::Wait {
        submission_index: Some(submitted),
        timeout: Some(Duration::from_secs(5)),
    })
    .unwrap();
    rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
    let bytes = {
        let mapped = buffer.slice(..).get_mapped_range().unwrap();
        mapped.to_vec()
    };
    buffer.unmap();
    assert_eq!(bytes.len(), frames * 4096);
    bytes
}

fn pixel(frame: &[u8], x: usize, y: usize) -> [u8; 4] {
    let at = y * 256 + x * 4;
    frame[at..at + 4].try_into().unwrap()
}

fn assert_rgba(actual: [u8; 4], expected: [u8; 4], tolerance: u8, label: &str) {
    assert!(
        actual
            .iter()
            .zip(expected)
            .all(|(&a, b)| a.abs_diff(b) <= tolerance),
        "{label}: {actual:?} expected {expected:?} within {tolerance}"
    );
}

fn headless_gpu() -> (wgpu::Device, wgpu::Queue) {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    assert_ne!(adapter.get_info().device_type, wgpu::DeviceType::Cpu);
    pollster::block_on(adapter.request_device(&Default::default())).unwrap()
}

struct FrameTargets {
    color: wgpu::Texture,
    color_view: wgpu::TextureView,
    depth: wgpu::TextureView,
    buffer: wgpu::Buffer,
    _depth_texture: wgpu::Texture,
}

fn frame_targets(d: &wgpu::Device, format: wgpu::TextureFormat, frames: usize) -> FrameTargets {
    let color = gpu_target_texture(d, format);
    let depth_texture = gpu_target_texture(d, wgpu::TextureFormat::Depth32Float);
    FrameTargets {
        color_view: color.create_view(&Default::default()),
        depth: depth_texture.create_view(&Default::default()),
        color,
        buffer: d.create_buffer(&wgpu::BufferDescriptor {
            size: 4096 * frames as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            label: None,
            mapped_at_creation: false,
        }),
        _depth_texture: depth_texture,
    }
}

fn encode_and_copy(
    renderer: &SceneRenderer,
    enc: &mut wgpu::CommandEncoder,
    targets: &FrameTargets,
    mesh: &SceneGeometry,
    texture: &SceneTexture,
    transform: &SceneTransform,
    index: usize,
) {
    let draws = [SceneDraw {
        geometry: mesh,
        texture,
        transform,
        overlay: false,
    }];
    let views = [SceneView {
        viewport: [0, 0, 32, 16],
        draws: &draws,
    }];
    renderer
        .encode_view_frame(
            enc,
            &targets.color_view,
            &targets.depth,
            wgpu::Color::BLACK,
            &views,
            &[],
        )
        .unwrap();
    enc.copy_texture_to_buffer(
        targets.color.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &targets.buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: index as u64 * 4096,
                bytes_per_row: Some(256),
                rows_per_image: Some(16),
            },
        },
        SIZE,
    );
}

#[test]
#[ignore = "requires a physical GPU; offscreen Lambert light color pixels"]
fn colored_lambert_light_tints_white_material_and_default_white_is_exact() {
    let (d, q) = headless_gpu();
    let scope = d.push_error_scope(wgpu::ErrorFilter::Validation);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let renderer = SceneRenderer::new_lambert(&d, format);
    let mesh = renderer.upload_mesh(&d, &SceneMesh::quad([1.; 4])).unwrap();
    let white = renderer.upload_texture(&d, &q, 1, 1, &[255; 4]).unwrap();
    let world =
        Mat4::from_translation(Vec3::new(0., 0., 0.7)) * Mat4::from_scale(Vec3::new(2., 2., 1.));
    struct Case {
        color: Option<[f32; 3]>,
        lit: bool,
        expected: [u8; 4],
    }
    let cases = [
        // Default-created transform: white light matches the old scalar output.
        Case {
            color: None,
            lit: true,
            expected: [179, 179, 179, 255],
        },
        Case {
            color: Some([1.; 3]),
            lit: true,
            expected: [179, 179, 179, 255],
        },
        Case {
            color: Some([1., 0., 0.]),
            lit: true,
            expected: [179, 0, 0, 255],
        },
        Case {
            color: Some([0.5, 0.25, 0.75]),
            lit: true,
            expected: [89, 45, 134, 255],
        },
        // Unlit receivers never take the directional color or illumination.
        Case {
            color: Some([1., 0., 0.]),
            lit: false,
            expected: [255, 255, 255, 255],
        },
        Case {
            color: None,
            lit: false,
            expected: [255, 255, 255, 255],
        },
    ];
    let transforms: Vec<_> = cases
        .iter()
        .map(|case| {
            let transform = renderer.create_transform(&d, world).unwrap();
            let light = if case.lit {
                [0., 0., 1., 0.5]
            } else {
                [0., 0., 1., 0.]
            };
            transform
                .update_scene_material(&q, world, [1.; 4], light)
                .unwrap();
            if let Some(color) = case.color {
                transform.update_scene_light_color(&q, color).unwrap();
            }
            transform
        })
        .collect();
    let targets = frame_targets(&d, format, cases.len());
    let mut enc = d.create_command_encoder(&Default::default());
    for (index, transform) in transforms.iter().enumerate() {
        encode_and_copy(
            &renderer, &mut enc, &targets, &mesh, &white, transform, index,
        );
    }
    let bytes = read_frames(&d, &q, enc, &targets.buffer, cases.len());
    let frames: Vec<&[u8]> = bytes.chunks_exact(4096).collect();
    for (case, frame) in cases.iter().zip(&frames) {
        for (x, y) in [(0, 0), (16, 8), (31, 15)] {
            assert_rgba(
                pixel(frame, x, y),
                case.expected,
                2,
                &format!("{:?} at ({x},{y})", case.color),
            );
        }
    }
    // The untouched default transform and an explicit white color are
    // bit-identical across every visible pixel of the frame.
    for y in 0..16 {
        for x in 0..32 {
            assert_eq!(
                pixel(frames[0], x, y),
                pixel(frames[1], x, y),
                "white default differs at ({x},{y})"
            );
        }
    }
    assert!(pollster::block_on(scope.pop()).is_none());
}

#[test]
#[ignore = "requires a physical GPU; offscreen Lambert shadow and light color pixels"]
fn colored_lambert_shadow_preserves_visibility_but_tints_illumination() {
    let (d, q) = headless_gpu();
    let scope = d.push_error_scope(wgpu::ErrorFilter::Validation);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let map = Arc::new(ShadowMap::new(&d, 16, 16).unwrap());
    let projection = Mat4::IDENTITY;
    let settings = ShadowSettings {
        light_from_world: projection,
        filter: ShadowFilter::Hard,
        bias: 0.,
        enabled: true,
    };
    let renderer = SceneRenderer::new_shadowed_lambert(&d, format, &map, settings).unwrap();
    let mesh = renderer.upload_mesh(&d, &SceneMesh::quad([1.; 4])).unwrap();
    let white = renderer.upload_texture(&d, &q, 1, 1, &[255; 4]).unwrap();
    let world =
        Mat4::from_translation(Vec3::new(0., 0., 0.7)) * Mat4::from_scale(Vec3::new(2., 2., 1.));
    let blocker =
        Mat4::from_translation(Vec3::new(-0.5, 0., 0.2)) * Mat4::from_scale(Vec3::new(1., 2., 1.));
    let shadow_draw = map.prepare(&mesh, projection * blocker).unwrap();
    let white_transform = renderer.create_transform(&d, world).unwrap();
    white_transform
        .update_scene_material(&q, world, [1.; 4], [0., 0., 1., 0.5])
        .unwrap();
    let red_transform = renderer.create_transform(&d, world).unwrap();
    red_transform
        .update_scene_material(&q, world, [1.; 4], [0., 0., 1., 0.5])
        .unwrap();
    red_transform
        .update_scene_light_color(&q, [1., 0., 0.])
        .unwrap();
    let targets = frame_targets(&d, format, 2);
    let mut enc = d.create_command_encoder(&Default::default());
    for (index, transform) in [&white_transform, &red_transform].into_iter().enumerate() {
        map.encode(&mut enc, std::slice::from_ref(&shadow_draw))
            .unwrap();
        encode_and_copy(
            &renderer, &mut enc, &targets, &mesh, &white, transform, index,
        );
    }
    let bytes = read_frames(&d, &q, enc, &targets.buffer, 2);
    let frames: Vec<&[u8]> = bytes.chunks_exact(4096).collect();
    // Shadow visibility stays scalar: the blocker covers the left half.
    assert_rgba(
        pixel(frames[0], 4, 8),
        [51, 51, 51, 255],
        2,
        "white shadowed",
    );
    assert_rgba(
        pixel(frames[0], 28, 8),
        [179, 179, 179, 255],
        2,
        "white lit",
    );
    assert_rgba(pixel(frames[1], 4, 8), [51, 0, 0, 255], 2, "red shadowed");
    assert_rgba(pixel(frames[1], 28, 8), [179, 0, 0, 255], 2, "red lit");
    assert!(pollster::block_on(scope.pop()).is_none());
}

#[test]
#[ignore = "requires a physical GPU"]
fn an_attached_lambert_shadow_moves_without_compiling() {
    let (d, q) = headless_gpu();
    let scope = d.push_error_scope(wgpu::ErrorFilter::Validation);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let maps = [16, 32].map(|size| Arc::new(ShadowMap::new(&d, size, size).unwrap()));
    let settings = |offset: f32| ShadowSettings {
        light_from_world: Mat4::from_translation(Vec3::new(offset, 0., 0.)),
        filter: ShadowFilter::Hard,
        bias: 0.,
        enabled: true,
    };
    let mut renderer =
        SceneRenderer::new_shadowed_lambert(&d, format, &maps[0], settings(0.)).unwrap();
    let mesh = renderer.upload_mesh(&d, &SceneMesh::quad([1.; 4])).unwrap();
    let white = renderer.upload_texture(&d, &q, 1, 1, &[255; 4]).unwrap();
    let world =
        Mat4::from_translation(Vec3::new(0., 0., 0.7)) * Mat4::from_scale(Vec3::new(2., 2., 1.));
    let blocker =
        Mat4::from_translation(Vec3::new(-0.5, 0., 0.2)) * Mat4::from_scale(Vec3::new(1., 2., 1.));
    let transform = renderer.create_transform(&d, world).unwrap();
    transform
        .update_scene_material(&q, world, [1.; 4], [0., 0., 1., 0.5])
        .unwrap();
    let shot = |renderer: &SceneRenderer, map: &ShadowMap, caster: Mat4| {
        let targets = frame_targets(&d, format, 1);
        let mut enc = d.create_command_encoder(&Default::default());
        let draw = map.prepare(&mesh, caster * blocker).unwrap();
        map.encode(&mut enc, &[draw]).unwrap();
        encode_and_copy(renderer, &mut enc, &targets, &mesh, &white, &transform, 0);
        read_frames(&d, &q, enc, &targets.buffer, 1)
    };
    // The map is drawn without the offset, so moving the receiver projection
    // moves the shadow on screen.
    for (map, offset) in [(&maps[0], -0.5), (&maps[1], -0.5), (&maps[0], 0.)] {
        let before = crate::scene_pipelines_compiled();
        let revision = renderer.lighting_revision();
        renderer
            .update_lambert_shadow(map, settings(offset))
            .unwrap();
        assert_eq!(renderer.lighting_revision(), revision + 1);
        // Repeating the request through either entry point is free.
        renderer
            .update_lambert_shadow(map, settings(offset))
            .unwrap();
        let shared = Some((std::slice::from_ref(map), settings(offset)));
        pollster::block_on(renderer.set_lambert_shadows(MATERIAL, shared)).unwrap();
        assert_eq!(renderer.lighting_revision(), revision + 1);
        let moved = shot(&renderer, map, Mat4::IDENTITY);
        assert_eq!(crate::scene_pipelines_compiled(), before);
        let fresh = SceneRenderer::new_shadowed_lambert(&d, format, map, settings(offset)).unwrap();
        assert_eq!(moved, shot(&fresh, map, Mat4::IDENTITY));
        // Lit at the left edge once the shadow has moved away from it.
        let left = if offset == 0. { 51 } else { 179 };
        assert_rgba(pixel(&moved, 2, 8), [left, left, left, 255], 2, "moved");
    }
    // A uniform rewritten in place is never mistaken for the old snapshot.
    renderer.update_shadow_settings(&q, settings(0.5)).unwrap();
    let revision = renderer.lighting_revision();
    renderer
        .update_lambert_shadow(&maps[0], settings(0.))
        .unwrap();
    assert_eq!(renderer.lighting_revision(), revision + 1);
    assert!(
        SceneRenderer::new_lambert(&d, format)
            .update_lambert_shadow(&maps[0], settings(0.))
            .is_err()
    );
    assert!(pollster::block_on(scope.pop()).is_none());
}
