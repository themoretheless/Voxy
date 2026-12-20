use super::*;
use crate::{CameraView, GraphicsOptions};
use std::num::NonZeroU8;
use voxy_core::ChunkPos;
use voxy_mesher::{LocalAabb, MacroChunkPos, MaterialId, QuadDiagonal, RenderLayer};

fn panel(x: u8, y: u8, z: u8, face: FaceDir, layer: RenderLayer) -> Quad {
    Quad {
        origin: [x, y, z],
        extent_u: NonZeroU8::MIN,
        extent_v: NonZeroU8::MIN,
        face,
        material: MaterialId(1),
        layer,
        ao: [3; 4],
        diagonal: QuadDiagonal::Uv,
    }
}

fn chunk(mesh: &ChunkMesh, origin: [i32; 4], start: u32) -> ChunkLayerDraws {
    super::super::pipelines::ResidentChunkSlot {
        index: 0,
        start,
        end: start + mesh.quad_count() as u32,
        light_word_offset: 0,
    }
    .draw_ranges(mesh, origin)
    .unwrap()
}

fn cube() -> ChunkMesh {
    let mut opaque = Vec::new();
    for face in FaceDir::ALL {
        let code = super::super::pipelines::face_code(face);
        let axis = usize::from(code / 2);
        for u in 8..24 {
            for v in 8..24 {
                let mut p = [if code.is_multiple_of(2) { 8 } else { 24 }; 3];
                p[(axis + 1) % 3] = u;
                p[(axis + 2) % 3] = v;
                let mut q = panel(p[0], p[1], p[2], face, RenderLayer::Opaque);
                if (u + v) % 2 != 0 {
                    q.diagonal = QuadDiagonal::Vu;
                }
                q.ao = [2, 3, 2, 3];
                opaque.push(q);
            }
        }
    }
    ChunkMesh {
        opaque: opaque.into_boxed_slice(),
        cutout: Box::new([]),
        translucent: Box::new([]),
        bounds: LocalAabb::EMPTY,
    }
}

#[test]
fn layer_visibility_keeps_double_sided_foliage_and_sorts_only_translucency() {
    let q = panel(30, 30, 30, FaceDir::NegZ, RenderLayer::Opaque);
    let f = panel(1, 1, 1, FaceDir::NegZ, RenderLayer::Cutout);
    let t = panel(1, 1, 1, FaceDir::PosZ, RenderLayer::Translucent);
    let mesh = ChunkMesh {
        opaque: Box::new([q]),
        cutout: Box::new([f]),
        translucent: Box::new([t]),
        bounds: LocalAabb::EMPTY,
    };
    let mut chunks = [chunk(&mesh, [0; 4], 0), chunk(&mesh, [0, 0, 2, 0], 16)];
    let vp = Mat4::from_scale(Vec3::splat(0.2));
    let visible = |items: &[ChunkLayerDraws]| {
        VisibleChunks::for_mode(items, vp, Vec3::ZERO, VisibilityMode::Full)
    };
    let v = visible(&chunks);
    assert!(v.opaque.is_empty());
    assert_eq!(v.cutout, [1..2, 17..18]);
    assert_eq!(v.translucent[0].1, 18..19);
    assert_eq!(v.translucent[1].1, 2..3);
    assert_eq!(v.stats.submitted_quads, 4);
    chunks[0].origin = [-30, -30, -30, 0];
    chunks[1].cell_size = 8;
    let v = visible(&chunks);
    assert_eq!(v.opaque, vec![0..1]);
    assert!(v.cutout.is_empty() && v.translucent.is_empty());
    assert_eq!(v.stats.visible_chunks, 1);
}

#[test]
fn exact_axes_and_edited_chunks_keep_the_correct_face_streams() {
    let mesh = cube();
    let draw = chunk(&mesh, [-16, -16, -16, 0], 17);
    for axis in 0..3 {
        for positive in [false, true] {
            let mut camera = CameraView {
                eye: Vec3::ZERO,
                target: Vec3::ZERO,
                ..Default::default()
            };
            camera.eye[axis] = if positive { 40. } else { -40. };
            camera.up = if axis == 1 { Vec3::Z } else { Vec3::Y };
            for perspective in [true, false] {
                let vp = if perspective {
                    super::super::camera_math::perspective_camera_view_projection(720, 720, camera)
                } else {
                    super::super::camera_math::camera_view_projection(720, 720, camera)
                };
                let list = VisibleChunks::for_mode(
                    std::slice::from_ref(&draw),
                    vp,
                    camera.eye,
                    VisibilityMode::Full,
                );
                let first = 17 + 256 * (2 * axis as u32 + u32::from(positive));
                assert_eq!(list.opaque, vec![first..first + 256]);
                assert_eq!(list.stats.submitted_quads, 256);
                let full = VisibleChunks::for_mode(
                    std::slice::from_ref(&draw),
                    vp,
                    camera.eye,
                    VisibilityMode::Off,
                );
                assert_eq!(full.stats.submitted_quads, 1536);
            }
        }
    }
    let mut edited = mesh;
    for pair in edited.opaque.chunks_exact_mut(2) {
        pair[0].face = FaceDir::PosY;
        pair[1].face = FaceDir::NegY;
    }
    let update = chunk(&edited, [-16, -16, -16, 0], 17);
    assert!(update.domain.faces.is_empty());
    let list = VisibleChunks::for_mode(&[update], Mat4::IDENTITY, Vec3::Z, VisibilityMode::Full);
    assert_eq!(list.stats.submitted_quads, 1536);
}

#[test]
#[ignore = "requires a graphics adapter and color readback"]
fn hardware_voxel_culling_matches_full_layers_for_near_far_and_bodycam() {
    const SIZE: [u32; 2] = [448, 320];
    let mut r = pollster::block_on(Renderer::new_offscreen(
        SIZE[0],
        SIZE[1],
        GraphicsOptions::default(),
    ))
    .unwrap();
    let mesh = cube();
    let anchor = ChunkPos { x: 0, y: 0, z: 0 };
    r.upload_chunks(&[(anchor, &mesh)], anchor).unwrap();
    let domain = Domain::new(&mesh);
    let mut unfiltered = domain.clone();
    unfiltered.faces = Box::new([]);
    let mut saved = 0;
    for far in [false, true] {
        if far {
            r.upload_chunks(&[], anchor).unwrap();
            r.upload_far_lod(&[(MacroChunkPos::new(1, 0, 0, 0).unwrap(), &mesh)], anchor)
                .unwrap();
        }
        let k = if far { 2. } else { 1. };
        for bodycam in [false, true] {
            r.set_bodycam_enabled(bodycam);
            let target = Vec3::splat(16. * k);
            for (i, d) in [
                Vec3::Y,
                -Vec3::X,
                Vec3::NEG_Z,
                Vec3::new(1., 0.7, 0.9),
                Vec3::new(-0.5, -0.8, 0.96),
                Vec3::new(0.02, 0.04, -1.),
            ]
            .into_iter()
            .enumerate()
            {
                r.update_camera(CameraView {
                    eye: target + d.normalize() * (36. * k),
                    target,
                    up: if i == 0 { Vec3::NEG_Z } else { Vec3::Y },
                    ..Default::default()
                })
                .unwrap();
                let mut capture = |source: &Domain| {
                    let draws = if far {
                        &mut r.far_draws
                    } else {
                        &mut r.chunk_draws
                    };
                    draws[0].domain = source.clone();
                    let stats = r.voxel_view_stats(SIZE, bodycam)[usize::from(far)];
                    let (_, _, pixels) = r.capture_world_rgba8(i as u64).unwrap();
                    (stats, pixels)
                };
                let (a, all) = capture(&unfiltered);
                let (b, selected) = capture(&domain);
                assert_eq!(a.submitted_quads, a.source_quads);
                assert!(b.submitted_quads > 0);
                saved += a.submitted_quads - b.submitted_quads;
                assert!(all.chunks_exact(4).any(|px| px != &all[..4]));
                let diff = all.iter().zip(&selected).filter(|(a, b)| a != b).count();
                assert_eq!(diff, 0, "view {i}, far {far}, bodycam {bodycam}");
            }
        }
    }
    if VisibilityMode::configured() == VisibilityMode::Full {
        assert!(saved > 0);
    }
}

fn wall(face: FaceDir, layer: RenderLayer, opening: bool) -> ChunkMesh {
    let mut panel = panel(0, 0, 24, face, layer);
    panel.extent_u = NonZeroU8::new(if opening { 15 } else { 32 }).unwrap();
    panel.extent_v = NonZeroU8::new(32).unwrap();
    panel.material = MaterialId(2);
    let mut panels = vec![panel];
    if opening {
        panel.origin[0] = 17;
        panels.push(panel);
    }
    let mut mesh = ChunkMesh {
        opaque: Box::default(),
        cutout: Box::default(),
        translucent: Box::default(),
        bounds: LocalAabb::EMPTY,
    };
    *match layer {
        RenderLayer::Opaque => &mut mesh.opaque,
        RenderLayer::Cutout => &mut mesh.cutout,
        RenderLayer::Translucent => &mut mesh.translucent,
    } = panels.into_boxed_slice();
    mesh
}

#[test]
fn only_proven_solid_panels_cull_with_current_reverse_depth() {
    const SIZE: [u32; 2] = [960, 720];
    let camera = CameraView {
        eye: Vec3::new(16., 16., 48.),
        target: Vec3::new(16., 16., 8.),
        up: Vec3::Y,
        ..Default::default()
    };
    let block = cube();
    let mut rear = chunk(&block, [0, 0, -32, 0], 0);
    let check = |rear: &ChunkLayerDraws, face, layer, gap, mode, perspective| {
        let front = chunk(&wall(face, layer, gap), [0; 4], 2000);
        let vp = if perspective {
            super::super::camera_math::perspective_camera_view_projection(SIZE[0], SIZE[1], camera)
        } else {
            super::super::camera_math::camera_view_projection(SIZE[0], SIZE[1], camera)
        };
        let [near, far] = VisibleChunks::pair(
            [&[front], std::slice::from_ref(rear)],
            vp,
            camera.eye,
            SIZE,
            mode,
        );
        assert_eq!(near.stats.visible_chunks, 1);
        far.stats
    };
    let full = VisibilityMode::Full;
    let solid = RenderLayer::Opaque;
    for perspective in [false, true] {
        let face = FaceDir::PosZ;
        let hidden = check(&rear, face, solid, false, full, perspective);
        assert_eq!(hidden.occluded_chunks, 1);
        assert_eq!(hidden.submitted_quads, 0);
        for (dir, layer, gap, mode) in [
            (face, solid, false, VisibilityMode::Frustum),
            (face, solid, true, full),
            (FaceDir::NegZ, solid, false, full),
            (face, RenderLayer::Cutout, false, full),
            (face, RenderLayer::Translucent, false, full),
        ] {
            assert!(check(&rear, dir, layer, gap, mode, perspective).submitted_quads > 0);
        }
    }
    rear.origin = [-16, -16, -64, 0];
    rear.cell_size = 2;
    assert_eq!(
        check(&rear, FaceDir::PosZ, solid, false, full, true).occluded_chunks,
        1
    );
    rear.origin[2] = -8; // Front at z=40 between the wall and the near plane.
    assert!(check(&rear, FaceDir::PosZ, solid, false, full, true).submitted_quads > 0);
}

#[test]
#[ignore = "requires a graphics adapter and color readback"]
fn hardware_voxel_culling_wall_pass_matches_unoccluded_submission_through_motion() {
    let mut r = pollster::block_on(Renderer::new_offscreen(
        538,
        370,
        GraphicsOptions::default(),
    ))
    .unwrap();
    let a = ChunkPos { x: 0, y: 0, z: 0 };
    let b = ChunkPos { x: 0, y: 0, z: -1 };
    let rear = cube();
    let mut skipped = 0;
    for gap in [false, true] {
        let front = wall(FaceDir::PosZ, RenderLayer::Opaque, gap);
        r.upload_chunks(&[(b, &rear), (a, &front)], a).unwrap();
        for perspective in [false, true] {
            r.set_bodycam_enabled(perspective);
            for (i, x) in [16., 17., 30., 35., 41., 45., 49., 56., 40., 24., 16.]
                .into_iter()
                .enumerate()
            {
                r.update_camera(CameraView {
                    eye: Vec3::new(x, 16., 48.),
                    target: Vec3::new(16., 16., -16.),
                    up: Vec3::Y,
                    ..Default::default()
                })
                .unwrap();
                let stats = r.voxel_view_stats([538, 370], perspective)[0];
                if gap && i == 0 {
                    assert_eq!(stats.occluded_chunks, 0);
                }
                skipped += stats.occluded_chunks;
                let (_, _, pixels) = r.capture_world_rgba8(i as u64).unwrap();
                let saved = std::mem::take(&mut r.chunk_draws[1].domain.walls);
                let (_, _, reference) = r.capture_world_rgba8(i as u64).unwrap();
                r.chunk_draws[1].domain.walls = saved;
                let diff = reference
                    .iter()
                    .zip(&pixels)
                    .filter(|(a, b)| a != b)
                    .count();
                assert_eq!(
                    diff, 0,
                    "x={x} gap={gap} perspective={perspective} {stats:?}"
                );
            }
        }
    }
    if VisibilityMode::configured() == VisibilityMode::Full {
        assert!(skipped > 0);
    }
}

#[test]
#[ignore = "native GPU, varying viewport size and greedy terrain T-junctions"]
fn fixed_point_raster_does_not_expose_clear_color_at_greedy_edges() {
    let mut r = pollster::block_on(Renderer::new_offscreen(
        640,
        360,
        GraphicsOptions::default(),
    ))
    .unwrap();
    let (_, _, blank) = r.capture_world_rgba8(0).unwrap();
    let anchor = ChunkPos { x: 0, y: 0, z: 0 };
    // Alternate intact rows and 32-way splits on a continuous plane.
    let mut mesh = cube();
    mesh.opaque = (0..32)
        .flat_map(|z| {
            let n = if z % 2 == 0 { 32 } else { 1 };
            (0..32 / n).map(move |i| {
                let mut q = panel(i * n, 5, z, FaceDir::PosY, RenderLayer::Opaque);
                q.extent_u = NonZeroU8::new(n).unwrap();
                q
            })
        })
        .collect();
    r.upload_chunks(&[(anchor, &mesh)], anchor).unwrap();
    for k in [1., 2.] {
        if k > 1. {
            r.upload_chunks(&[], anchor).unwrap();
            r.upload_far_lod(&[(MacroChunkPos::new(1, 0, 0, 0).unwrap(), &mesh)], anchor)
                .unwrap();
        }
        for (w, h) in [(640, 360), (977, 677), (1280, 720)] {
            r.resize(w, h);
            for i in 0..5 {
                let t = i as f32;
                let target = Vec3::new(16. + t * 0.0317, 5., 16. - t * 0.0371) * k;
                let dir = Vec3::new(1., 0.95 + t * 0.12, 0.78 + t * 0.08).normalize();
                r.update_camera(CameraView {
                    target,
                    eye: target + dir * (7.41 * k),
                    ..Default::default()
                })
                .unwrap();
                let (_, _, image) = r.capture_world_rgba8(i).unwrap();
                let holes = image
                    .chunks_exact(4)
                    .filter(|p| p[..3] == blank[..3])
                    .count();
                assert_eq!(holes, 0, "{w}x{h}, scale {k}, view {i}");
            }
        }
    }
}

#[test]
fn vegetation_wall_filter_keeps_openings_and_original_instance_numbers() {
    use crate::native_vegetation::fixture::retained;
    let camera = CameraView {
        eye: Vec3::new(16., 16., 48.),
        target: Vec3::new(16., 16., 8.),
        up: Vec3::Y,
        ..Default::default()
    };
    let check = |layer, gap, mode, perspective| {
        let front = chunk(&wall(FaceDir::PosZ, layer, gap), [0; 4], 0);
        let vp = if perspective {
            super::super::camera_math::perspective_camera_view_projection(800, 600, camera)
        } else {
            super::super::camera_math::camera_view_projection(800, 600, camera)
        };
        let (_, _, walls) =
            VisibleChunks::prepare([&[front], &[]], vp, camera.eye, [800, 600], mode, None);
        let mut points = vec![Vec3::new(12., 16., 1.); 35];
        points[17] = Vec3::new(16., 16., 37.);
        points[29] = Vec3::new(16., 16., 1.);
        points[34] = Vec3::new(16., 16., 37.);
        retained(vp, walls.as_ref(), &points)
    };
    for perspective in [false, true] {
        let solid = RenderLayer::Opaque;
        let full = VisibilityMode::Full;
        assert_eq!(check(solid, false, full, perspective), [17, 34]);
        assert_eq!(check(solid, true, full, perspective), [17, 29, 34]);
        for (layer, mode) in [
            (solid, VisibilityMode::Frustum),
            (solid, VisibilityMode::Off),
            (RenderLayer::Cutout, full),
            (RenderLayer::Translucent, full),
        ] {
            assert_eq!(
                check(layer, false, mode, perspective),
                (0..35).collect::<Vec<_>>()
            );
        }
    }
}

#[test]
#[ignore = "requires a graphics adapter and color readback"]
fn hardware_vegetation_behind_wall_has_same_coverage_and_shadows() {
    use crate::{archive_scene::ArchiveInstance, native_vegetation::fixture};
    let mut r = pollster::block_on(Renderer::new_offscreen(
        538,
        370,
        GraphicsOptions::default(),
    ))
    .unwrap();
    let a = ChunkPos { x: 0, y: 0, z: 0 };
    let transforms = (0..41)
        .map(|i| {
            let p = Vec3::new(
                7. + (i % 10) as f32 * 2.,
                9. + (i / 10) as f32 * 3.,
                if i == 23 { 30. } else { 2. },
            );
            ArchiveInstance::new(Mat4::from_translation(p) * Mat4::from_scale(Vec3::splat(5.)))
        })
        .collect::<Vec<_>>();
    let mut plants = fixture::cards(&r.device, &r.queue, transforms.len(), r.config.format);
    let window = crate::native_vegetation::NativeVegetationWindow {
        instances: vec![transforms],
        bounds: (Vec3::splat(-1.), Vec3::splat(33.)),
    };
    plants.publish_window(plants.prepare_window(&r.device, window).unwrap());
    r.set_native_vegetation(Some(plants));
    for gap in [false, true] {
        r.upload_chunks(&[(a, &wall(FaceDir::PosZ, RenderLayer::Opaque, gap))], a)
            .unwrap();
        for perspective in [false, true] {
            r.set_bodycam_enabled(perspective);
            for (i, x) in [16., 24., 36., 43., 49., 61., 16.].into_iter().enumerate() {
                r.update_camera(CameraView {
                    eye: Vec3::new(x, 16., 48.),
                    target: Vec3::new(16., 16., 0.),
                    up: Vec3::Y,
                    ..Default::default()
                })
                .unwrap();
                r.native_vegetation
                    .as_mut()
                    .unwrap()
                    .set_shadow_capture_override(Some((true, i as f32 * 0.37)));
                let (_, _, selected) = r.capture_world_rgba8(i as u64).unwrap();
                let walls = std::mem::take(&mut r.chunk_draws[0].domain.walls);
                let (_, _, reference) = r.capture_world_rgba8(i as u64).unwrap();
                r.chunk_draws[0].domain.walls = walls;
                let changed = selected
                    .iter()
                    .zip(&reference)
                    .filter(|(x, y)| x != y)
                    .count();
                assert_eq!(changed, 0, "gap={gap} bodycam={perspective} x={x}");
                if i == 0 && !gap {
                    let (_, _, empty) = r.capture_world_without_vegetation_rgba8(i as u64).unwrap();
                    assert!(selected != empty, "visible plant missing");
                }
            }
        }
    }
}
