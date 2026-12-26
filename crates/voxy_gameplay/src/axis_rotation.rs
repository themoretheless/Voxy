//! Axis rotations built with the pinned math library.
//!
//! `glam` takes sine and cosine from the system library, whose last bit differs
//! between Windows, macOS and Linux. Rotations that reach a saved game must not.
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

#[cfg(test)]
mod tests {
    use super::*;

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
