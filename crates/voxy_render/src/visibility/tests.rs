use super::*;
use crate::{SceneCamera, SceneProjection};
use glam::{Quat, Vec3};

const SIZE: [u32; 2] = [1280, 720];
const UNIT: SceneBounds = SceneBounds {
    min: Vec3::splat(-0.5),
    max: Vec3::splat(0.5),
};

fn perspective() -> Mat4 {
    SceneCamera {
        eye: Vec3::ZERO,
        target: Vec3::NEG_Z,
        up: Vec3::Y,
        projection: SceneProjection::Perspective {
            vertical_fov: 0.93,
            aspect: 1280. / 720.,
            near: 0.1,
            far: 120.,
        },
    }
    .view_projection()
    .unwrap()
}

fn place(x: f32, y: f32, z: f32, s: f32) -> Mat4 {
    Mat4::from_scale_rotation_translation(Vec3::splat(s), Quat::IDENTITY, Vec3::new(x, y, z))
}

#[test]
fn all_clip_planes_and_a_pixel_of_slack() {
    for p in [
        Vec3::X * 2.,
        Vec3::NEG_X * 2.,
        Vec3::Y * 2.,
        Vec3::NEG_Y * 2.,
        Vec3::Z * 2.,
        Vec3::NEG_Z,
    ] {
        assert!(
            UNIT.project(Mat4::from_translation(p), SIZE).is_none(),
            "{p:?}"
        );
    }
    for p in [1.5, 1.5001, -1.5001] {
        assert!(UNIT.project(place(p, 0., 0., 1.), SIZE).is_some());
    }
    let vp = perspective();
    assert!(UNIT.project(vp * place(0., 0., 2., 1.), SIZE).is_none());
    assert!(UNIT.project(vp * place(0., 0., -140., 1.), SIZE).is_none());
    assert!(UNIT.project(vp, SIZE).unwrap().diameter_px().is_infinite());
    assert!(
        UNIT.project(vp * place(0., 0., -0.58, 1.), SIZE)
            .unwrap()
            .diameter_px()
            .is_infinite()
    );
    assert!(UNIT.project(Mat4::NAN, SIZE).is_some());
    assert!(UNIT.project(Mat4::IDENTITY, [0, 0]).is_some());
}

#[test]
fn size_follows_distance_zoom_and_viewport_without_edge_popping() {
    let vp = perspective();
    let size = |depth: f32, resolution| {
        UNIT.project(vp * place(0., 0., -depth, 1.), resolution)
            .unwrap()
            .diameter_px()
    };
    let near = size(5., SIZE);
    let far = size(25., SIZE);
    assert!(near > 4.5 * far && near > size(5., [640, 360]) * 1.95);
    let other = UNIT.project(vp * place(4., 0., -5., 1.), SIZE).unwrap();
    assert!(other.diameter_px() >= near - 1.);
    let ortho = |depth| {
        UNIT.project(place(0., 0., depth, 0.1), SIZE)
            .unwrap()
            .diameter_px()
    };
    assert!((ortho(0.1) - ortho(0.85)).abs() < 0.01);
}

#[test]
fn transformed_bounds_include_visible_samples_even_with_mirroring_and_shear() {
    let vp = perspective();
    for i in 0..197 {
        let phase = i as f32 * 0.17;
        let mut model = Mat4::from_scale_rotation_translation(
            Vec3::new(-0.51, 0.14, 1.62),
            Quat::from_rotation_y(phase),
            Vec3::new(1.6 * phase.sin(), 0.8 * phase.cos(), 0.62 - i as f32 * 0.02),
        );
        model.y_axis.x += 0.34;
        let mvp = vp * model;
        let rect = UNIT.project(mvp, SIZE);
        for x in -3..=3 {
            for y in -3..=3 {
                for z in -3..=3 {
                    let p = mvp * (Vec3::new(x as f32, y as f32, z as f32) / 6.).extend(1.);
                    if p.w <= 0. {
                        continue;
                    }
                    let ndc = p.truncate() / p.w;
                    if ndc.truncate().abs().max_element() > 1. || !(0. ..=1.).contains(&ndc.z) {
                        continue;
                    }
                    let r = rect.expect("a visible sample was rejected");
                    let pixel = (ndc.truncate() + 1.) * glam::Vec2::new(640., 360.);
                    assert!(pixel.cmpge(r.min).all() && pixel.cmple(r.max).all());
                    assert!((r.nearest..=r.farthest).contains(&ndc.z));
                }
            }
        }
    }
}

#[test]
fn current_view_only_real_opaque_faces_and_strict_depth() {
    let mesh = SceneVisibilityMesh::new(&SceneMesh::quad([1.; 4]));
    for mode in [
        VisibilityMode::Full,
        VisibilityMode::Frustum,
        VisibilityMode::Off,
    ] {
        let mut pass = SceneVisibility::new(SIZE, mode);
        let back = pass.add(&mesh, place(0., 0., 0.8, 0.3), true);
        let wall = pass.add(&mesh, place(0., 0., 0.2, 1.), true);
        let front = pass.add(&mesh, place(0., 0., 0.1, 0.1), true);
        let offset = pass.add(&mesh, place(0.5, 0., 0.8, 0.2), true);
        let coplanar = pass.add(&mesh, place(0., 0., 0.2, 0.1), true);
        let outside = pass.add(&mesh, place(-3., 0., 0.8, 0.1), true);
        let mask = pass.finish();
        assert_eq!(mask.visible(back), mode != VisibilityMode::Full);
        assert_eq!(mask.visible(outside), mode == VisibilityMode::Off);
        assert!(
            [front, wall, offset, coplanar]
                .iter()
                .all(|&i| mask.visible(i))
        );
    }
    let mut moved = SceneVisibility::new(SIZE, VisibilityMode::Full);
    moved.add(&mesh, place(1., 0., 0.1, 1.), true);
    moved.add(&mesh, place(0., 0., 0.8, 0.3), true);
    assert!(moved.finish().visible(1));
}

#[test]
fn cutouts_transparency_and_unknown_poses_are_safe() {
    let quad = SceneMesh::quad([1.; 4]);
    let mesh = SceneVisibilityMesh::new(&quad);
    let hole =
        SceneVisibilityMesh::new(&SceneMesh::new(quad.vertices().to_vec(), vec![0, 1, 2]).unwrap());
    let glass = SceneVisibilityMesh::new(&SceneMesh::quad([0.5; 4]));
    for (source, opaque) in [(&hole, true), (&glass, true), (&mesh, false)] {
        let mut pass = SceneVisibility::new(SIZE, VisibilityMode::Full);
        pass.add(source, place(0., 0., 0.2, 1.), opaque);
        pass.add(&mesh, place(-0.23, 0.24, 0.8, 0.1), true);
        pass.add_bounds(None, Mat4::IDENTITY, 10);
        assert_eq!(pass.finish().stats.occluded, 0);
    }
    // Earlier backdrop may contribute through a depth-writing blended layer.
    let mut pass = SceneVisibility::new(SIZE, VisibilityMode::Full);
    pass.add(&mesh, place(0., 0., 0.8, 0.2), true);
    pass.add(&glass, place(0., 0., 0.1, 0.2), false);
    pass.add(&mesh, place(0., 0., 0.3, 1.), true);
    pass.add(&mesh, place(0., 0., 0.7, 0.2), true);
    let mask = pass.finish();
    assert!(mask.visible(0) && mask.visible(1) && mask.visible(2) && !mask.visible(3));
}

#[test]
fn adjacent_blockers_must_leave_no_uncovered_sliver() {
    let mesh = SceneVisibilityMesh::new(&SceneMesh::quad([1.; 4]));
    let hide = |offset: f32, depth: f32| {
        let mut pass = SceneVisibility::new(SIZE, VisibilityMode::Full);
        pass.add(&mesh, place(-offset, 0., 0.2, 0.6), true);
        pass.add(&mesh, place(offset, 0., depth, 0.6), true);
        let behind = pass.add(&mesh, place(0., 0., 0.7, 0.45), true);
        !pass.finish().visible(behind)
    };
    assert!(hide(0.25, 0.4));
    assert!(!hide(0.25, 0.8));
    assert!(!hide(0.3001, 0.4));
    let mut pass = SceneVisibility::new(SIZE, VisibilityMode::Full);
    for (x, y) in [(0., 0.30), (0., -0.30), (0.30, 0.), (-0.30, 0.)] {
        pass.add(&mesh, place(x, y, 0.2, 0.57), true);
    }
    // The four corners are hidden, the centre is visible.
    pass.add(&mesh, place(0., 0., 0.7, 0.46), true);
    assert!(pass.finish().visible(4));
}

#[test]
fn guard_enormous_worlds_unknown_domains_and_rigid_skin_motion() {
    let mut m = Mat4::IDENTITY;
    m.x_axis.x = f32::MAX;
    m.x_axis.w = f32::MAX;
    m.w_axis.x = -100.;
    let line = SceneBounds {
        min: Vec3::ZERO,
        max: Vec3::Y,
    };
    assert!(line.project(m, SIZE).unwrap().diameter_px().is_infinite());
    let m = Mat4::from_scale_rotation_translation(
        Vec3::new(3., 0.1, -0.7),
        Quat::from_rotation_y(1.1),
        Vec3::new(0.25, -1.2, 5.),
    );
    let world = UNIT.transformed(m).unwrap();
    for x in [-0.5, 0.5] {
        for y in [-0.5, 0.5] {
            for z in [-0.5, 0.5] {
                let p = m.transform_point3(Vec3::new(x, y, z));
                assert!(world.min.cmple(p).all() && world.max.cmpge(p).all());
            }
        }
    }
    assert!(UNIT.transformed(perspective()).is_none());
}

#[test]
fn opaque_lod_can_be_rejected_by_a_later_wall_but_never_cover_itself() {
    let mesh = SceneVisibilityMesh::new(&SceneMesh::quad([1.; 4]));
    for (first, second, expected) in [(0.8, 0.2, 1), (0.2, 0.8, 0)] {
        let mut pass = SceneVisibility::new(SIZE, VisibilityMode::Full);
        let scale = if first > second { 0.2 } else { 1. };
        pass.add_static(&mesh, place(0., 0., first, scale), true, false);
        pass.add(&mesh, place(0., 0., second, 1.2 - scale), true);
        assert_eq!(pass.finish().stats.occluded, expected);
    }
}

#[test]
fn opacity_requires_every_texel_of_every_immutable_mip_and_survives_aliasing() {
    use crate::{ImageAsset, ImageLimits, SceneRenderer, TextureSampling};
    let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    let renderer = SceneRenderer::new_lambert(&device, wgpu::TextureFormat::Rgba8Unorm);
    let sampling = TextureSampling::default();
    let image = |size: usize, alpha| {
        let mut data = vec![255; size * size * 4];
        data[3] = alpha;
        ImageAsset::from_rgba(size as u32, size as u32, data, ImageLimits::default()).unwrap()
    };
    for (base, tail, opaque) in [(255, 255, true), (254, 255, false), (255, 0, false)] {
        let levels = [image(2, base), image(1, tail)];
        let original = renderer
            .upload_image_mips(&device, &queue, &levels, sampling)
            .unwrap();
        assert_eq!(original.opaque_at_upload(), opaque);
        assert_eq!(
            renderer
                .texture_binding(&device, &original, sampling, 2)
                .unwrap()
                .opaque_at_upload(),
            opaque
        );
        let single = renderer
            .upload_image(&device, &queue, &levels[0], sampling)
            .unwrap();
        assert_eq!(single.opaque_at_upload(), base == 255);
    }
}
