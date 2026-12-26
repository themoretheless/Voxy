//! Rotations whose bits are the same on every platform.
//!
//! `glam` takes sine and cosine from the system library, whose last bit differs
//! between Windows, macOS and Linux, and its SIMD code rounds differently on x86
//! and ARM. Rotations that reach a saved game must not.
use glam::{DQuat, DVec3, Quat, Vec3};

/// Same as [`Quat::from_axis_angle`] for a unit axis, with portable bits.
pub(crate) fn quat(axis: Vec3, angle: f32) -> Quat {
    let (sin, cos) = libm::sincosf(angle * 0.5);
    Quat::from_vec4((axis * sin).extend(cos))
}

/// Same as [`DQuat::from_axis_angle`] for a unit axis, with portable bits.
pub(crate) fn dquat(axis: DVec3, angle: f64) -> DQuat {
    let (sin, cos) = libm::sincos(angle * 0.5);
    DQuat::from_vec4((axis * sin).extend(cos))
}

/// Same as [`Quat::normalize`] on x86, with portable bits.
///
/// On ARM `glam` multiplies by the reciprocal length instead of dividing by the
/// length, and sums the squares in another order.
pub(crate) fn normalized(rotation: Quat) -> Quat {
    let [x, y, z, w] = rotation.to_array();
    let length = ((x * x + z * z) + (y * y + w * w)).sqrt();
    Quat::from_array([x / length, y / length, z / length, w / length])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Taken from a save that differed between Windows and macOS.
    #[test]
    fn normalized_bits_do_not_depend_on_the_platform() {
        let raw = Quat::from_xyzw(
            0.0,
            0.0,
            f32::from_bits(3_211_319_319),
            f32::from_bits(1_054_132_628),
        );
        assert_eq!(
            normalized(raw).to_array().map(f32::to_bits),
            [0, 0, 3_211_319_320, 1_054_132_629]
        );
    }

    #[test]
    fn normalized_matches_glam() {
        for step in 1..=2000 {
            let v = step as f32;
            let raw = Quat::from_xyzw(v.sin(), (v * 1.7).cos(), (v * 0.3).sin(), v.cos());
            let expected = raw.normalize();
            assert!((normalized(raw) - expected).length() < 1e-6, "{raw}");
            #[cfg(target_arch = "x86_64")]
            assert_eq!(
                normalized(raw).to_array().map(f32::to_bits),
                expected.to_array().map(f32::to_bits)
            );
        }
    }

    #[test]
    fn matches_glam() {
        let axis = Vec3::new(0.6, 0.0, 0.8);
        let wide_axis = DVec3::new(0.6, 0.0, 0.8);
        for step in -40..=40 {
            let angle = step as f32 * 0.157;
            let expected = Quat::from_axis_angle(axis, angle);
            assert!((quat(axis, angle) - expected).length() < 1e-6, "{angle}");
            let angle = f64::from(angle);
            let expected = DQuat::from_axis_angle(wide_axis, angle);
            assert!(
                (dquat(wide_axis, angle) - expected).length() < 1e-14,
                "{angle}"
            );
        }
    }
}
