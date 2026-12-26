//! Self-written math primitives, camera-relative transforms, geometry, and safe GPU byte encoding.

mod bytes;
mod geom;
mod mat;
mod quat;
mod vec;

pub use bytes::ByteBuf;
pub use geom::{Aabb, Color, Ray, Transform};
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
}
