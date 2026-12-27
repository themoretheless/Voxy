//! Self-written math primitives, camera-relative transforms, geometry, and safe GPU byte encoding.

mod affine;
mod bytes;
mod geom;
mod mat;
mod quat;
mod vec;

pub use affine::Affine;
pub use bytes::ByteBuf;
pub use geom::{Aabb, Color, Frustum, Ray, Transform};
pub use mat::{Mat3, Mat4};
pub use quat::Quat;
pub use vec::{DVec3, IVec3, Vec2, Vec3, Vec4};

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f32 = 1e-4;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < EPS
    }

    #[test]
    fn perspective_z01_maps_near_and_far() {
        let proj = Mat4::perspective_rh_z01(std::f32::consts::FRAC_PI_2, 16.0 / 9.0, 0.1, 100.0);
        let near = proj.project_point(Vec3::new(0.0, 0.0, -0.1));
        let far = proj.project_point(Vec3::new(0.0, 0.0, -100.0));
        assert!(approx(near.z, 0.0), "near.z = {}", near.z);
        assert!(approx(far.z, 1.0), "far.z = {}", far.z);
    }

    #[test]
    fn ortho_z01_maps_near_and_far() {
        let ortho = Mat4::orthographic_rh_z01(-10.0, 10.0, -10.0, 10.0, 1.0, 50.0);
        let near = ortho.project_point(Vec3::new(0.0, 0.0, -1.0));
        let far = ortho.project_point(Vec3::new(0.0, 0.0, -50.0));
        assert!(approx(near.z, 0.0), "near.z = {}", near.z);
        assert!(approx(far.z, 1.0), "far.z = {}", far.z);
    }

    #[test]
    fn mat4_mul_vec4_matches_composition() {
        let t = Mat4::from_translation(Vec3::new(3.0, 4.0, 5.0));
        let r = Mat4::from_quat(Quat::from_axis_angle(Vec3::Y, std::f32::consts::FRAC_PI_2));
        let s = Mat4::from_scale(Vec3::new(2.0, 2.0, 2.0));
        let m = t * r * s;
        let p = Vec3::new(1.0, 0.0, 0.0);
        let out = m.transform_point(p);
        assert!(approx(out.x, 3.0));
        assert!(approx(out.y, 4.0));
        assert!(approx(out.z, 3.0));
    }

    #[test]
    fn quat_euler_rotate_and_slerp() {
        let q = Quat::from_euler_yxz(std::f32::consts::FRAC_PI_2, 0.0, 0.0);
        let v = q.rotate_vec3(Vec3::Z);
        assert!(approx(v.x, 1.0) && approx(v.y, 0.0) && approx(v.z, 0.0));

        let mid = Quat::IDENTITY.slerp(q, 0.5);
        let vm = mid.rotate_vec3(Vec3::Z);
        let s = std::f32::consts::FRAC_1_SQRT_2;
        assert!(approx(vm.x, s) && approx(vm.z, s));
    }

    #[test]
    fn aabb_ray_intersection_hits_and_misses() {
        let aabb = Aabb::from_center_half(Vec3::new(0.0, 0.0, -5.0), Vec3::ONE);
        let hit_ray = Ray::new(DVec3::ZERO, Vec3::NEG_Z);
        let t = aabb.intersect_ray(hit_ray, 20.0).expect("should hit");
        assert!(approx(t, 4.0), "t = {t}");

        let miss_ray = Ray::new(DVec3::ZERO, Vec3::Y);
        assert!(aabb.intersect_ray(miss_ray, 20.0).is_none());
    }

    #[test]
    fn camera_relative_preserves_precision_at_large_world_coords() {
        let origin = DVec3::new(1_000_000.0, 500_000.0, -1_000_000.0);
        let tr = Transform::from_translation(origin + DVec3::new(1.25, -0.5, 2.75));
        let m = tr.to_camera_relative_mat4(origin);
        let p = m.transform_point(Vec3::ZERO);
        assert!(approx(p.x, 1.25));
        assert!(approx(p.y, -0.5));
        assert!(approx(p.z, 2.75));
    }

    #[test]
    fn byte_buf_encodes_aligned_data() {
        let mut buf = ByteBuf::with_capacity(64);
        buf.push_f32(1.0);
        buf.pad_to(16);
        assert_eq!(buf.len(), 16);
        buf.push_vec3(Vec3::new(2.0, 3.0, 4.0));
        assert_eq!(buf.len(), 28);
    }

    #[test]
    fn a_frustum_sees_what_reaches_into_it() {
        let quarter = std::f32::consts::FRAC_PI_2;
        let proj = Mat4::perspective_rh_z01(quarter, 1.0, 0.1, 100.0);
        let turned = Mat4::from_quat(Quat::from_rotation_y(-quarter));
        let (ahead, to_the_left) = (Frustum::new(&proj), Frustum::new(&(proj * turned)));
        let unit = Aabb::from_center_half(Vec3::ZERO, Vec3::splat(0.5));
        let at = |x, y, z| Mat4::from_translation(Vec3::new(x, y, z));
        assert!(ahead.sees(&at(0.0, 0.0, -5.0), unit));
        assert!(!ahead.sees(&at(0.0, 0.0, 5.0), unit));
        assert!(to_the_left.sees(&at(-5.0, 0.0, 0.0), unit));
        assert!(!to_the_left.sees(&at(5.0, 0.0, 0.0), unit));
        assert!(
            !ahead.sees(&at(0.0, 0.0, -101.0), unit),
            "behind the far plane"
        );
        // At 5 m the edge is 5 m to the side, and a corner of the box half a metre behind counts.
        assert!(ahead.sees(&at(5.9, 0.0, -5.0), unit));
        assert!(!ahead.sees(&at(6.1, 0.0, -5.0), unit));
        for y in [-6.1, 6.1] {
            assert!(!ahead.sees(&at(0.0, y, -5.0), unit), "{y}");
        }
        // A long box counts as it lies.
        let long = Aabb::from_center_half(Vec3::ZERO, Vec3::new(4.0, 0.1, 0.1));
        let place = |yaw| Mat4::from_trs(Vec3::new(8.0, 0.0, -5.0), yaw, Vec3::ONE);
        assert!(ahead.sees(&place(Quat::IDENTITY), long));
        assert!(!ahead.sees(&place(Quat::from_rotation_z(quarter)), long));
        assert!(ahead.sees_ball(Vec3::new(7.0, 0.0, -5.0), 1.5));
        assert!(!ahead.sees_ball(Vec3::new(7.0, 0.0, -5.0), 1.4));
        assert!(ahead.sees_ball(Vec3::ZERO, 0.2), "around the camera");
    }

    #[test]
    fn affine_composes_and_inverts_like_a_matrix() {
        let (t, r) = (
            Vec3::new(3.0, -4.0, 5.0),
            Quat::from_euler_yxz(0.7, -1.1, 0.4),
        );
        let s = Vec3::new(2.0, 0.5, -1.5);
        let (a, m) = (Affine::from_trs(t, r, s), Mat4::from_trs(t, r, s));
        let p = Vec3::new(0.3, 0.9, -2.0);
        assert!((a.point(p) - m.transform_point(p)).length() < EPS);
        assert!((Affine::from(&(m * m)).point(p) - (a * a).point(p)).length() < 1e-3);
        assert!(((a.inverse() * a).point(p) - p).length() < EPS);
        assert!(approx(a.determinant(), -1.5));
    }

    #[test]
    fn quat_between_turns_one_direction_into_the_other() {
        let dirs = [
            Vec3::X,
            Vec3::NEG_X,
            Vec3::Y,
            Vec3::new(1.0, 2.0, -3.0).normalize(),
        ];
        for from in dirs {
            for to in dirs {
                let turned = Quat::between(from, to).rotate_vec3(from);
                assert!((turned - to).length() < EPS, "{from:?} {to:?} {turned:?}");
            }
        }
    }
}
