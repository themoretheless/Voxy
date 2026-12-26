//! Quaternion helpers for OBB orientations (`[x, y, z, w]`, body-to-world).
//!
//! The integration step reuses [`crate::rotation::advance`], which applies a
//! world-frame angular velocity as `exp(omega * dt / 2) * q` and renormalizes,
//! matching the angular pipeline used by dynamic spheres.
use super::ORIENTATION_UNIT_TOLERANCE;
use crate::math::{add, cross, scale};
use crate::rotation;

/// Identity orientation quaternion.
pub const QUAT_IDENTITY: [f64; 4] = [0.0, 0.0, 0.0, 1.0];

fn norm4(q: [f64; 4]) -> f64 {
    libm::hypot(libm::hypot(libm::hypot(q[0], q[1]), q[2]), q[3])
}

/// Identity orientation quaternion `[0, 0, 0, 1]`.
#[must_use]
pub const fn quat_identity() -> [f64; 4] {
    QUAT_IDENTITY
}

/// Normalizes a finite, non-zero quaternion `[x, y, z, w]` to unit length.
/// Returns `None` for non-finite values or a zero quaternion.
#[must_use]
pub fn quat_normalize(q: [f64; 4]) -> Option<[f64; 4]> {
    if !q.iter().all(|value| value.is_finite()) {
        return None;
    }
    let length = norm4(q);
    if !length.is_finite() || length == 0.0 {
        return None;
    }
    let normalized = q.map(|value| value / length);
    normalized
        .iter()
        .all(|value| value.is_finite())
        .then_some(normalized)
}

/// Returns true for a finite unit quaternion within [`ORIENTATION_UNIT_TOLERANCE`].
#[must_use]
pub fn quat_is_unit(q: [f64; 4]) -> bool {
    q.iter().all(|value| value.is_finite()) && (norm4(q) - 1.0).abs() <= ORIENTATION_UNIT_TOLERANCE
}

/// Conjugate (inverse for a unit quaternion) of `[x, y, z, w]`.
#[must_use]
pub fn quat_conjugate([x, y, z, w]: [f64; 4]) -> [f64; 4] {
    [-x, -y, -z, w]
}

/// Product `a * b` of two quaternions `[x, y, z, w]`.
#[must_use]
pub fn quat_mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let c = cross([a[0], a[1], a[2]], [b[0], b[1], b[2]]);
    [
        a[3] * b[0] + b[3] * a[0] + c[0],
        a[3] * b[1] + b[3] * a[1] + c[1],
        a[3] * b[2] + b[3] * a[2] + c[2],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

/// Rotates a world-space vector by the unit orientation quaternion `q`.
#[must_use]
pub fn quat_rotate(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    rotation::rotate(q, v)
}

/// Rotation of `angle` radians about `axis` (normalized here). Returns `None`
/// for non-finite input or a zero-length axis.
#[must_use]
pub fn quat_from_axis_angle(axis: [f64; 3], angle: f64) -> Option<[f64; 4]> {
    if !axis.iter().all(|value| value.is_finite()) || !angle.is_finite() {
        return None;
    }
    let length = crate::math::norm(axis);
    if !length.is_finite() || length == 0.0 {
        return None;
    }
    let (sin, cos) = libm::sincos(angle * 0.5);
    let unit = scale(axis, 1.0 / length);
    quat_normalize([unit[0] * sin, unit[1] * sin, unit[2] * sin, cos])
}

/// Shortest rotation angle between two unit orientations, in `[0, pi]`.
#[must_use]
pub fn quat_angle_between(a: [f64; 4], b: [f64; 4]) -> f64 {
    let dot = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]).abs();
    let dot = dot.clamp(0.0, 1.0);
    let angle = 2.0 * libm::acos(dot);
    if angle.is_finite() { angle } else { 0.0 }
}

/// Advances unit orientation `q` by world-frame angular velocity `omega` for
/// `dt` seconds (`q' = exp(omega * dt / 2) * q`, renormalized). Returns `None`
/// for non-finite input or an unrepresentable result.
#[must_use]
pub fn advance_orientation(q: [f64; 4], omega: [f64; 3], dt: f64) -> Option<[f64; 4]> {
    if !q.iter().all(|value| value.is_finite())
        || !omega.iter().all(|value| value.is_finite())
        || !dt.is_finite()
    {
        return None;
    }
    if omega == [0.0, 0.0, 0.0] || dt == 0.0 {
        return quat_normalize(q);
    }
    match rotation::advance(q, omega, dt) {
        Ok(next) => quat_normalize(next),
        Err(_) => None,
    }
}

/// World-space axes of an orientation quaternion: columns of the rotation
/// matrix `R` (`axes[k] = R * e_k`). The axes are orthonormal for a unit
/// quaternion.
#[must_use]
pub fn quat_axes(q: [f64; 4]) -> [[f64; 3]; 3] {
    [
        quat_rotate(q, [1.0, 0.0, 0.0]),
        quat_rotate(q, [0.0, 1.0, 0.0]),
        quat_rotate(q, [0.0, 0.0, 1.0]),
    ]
}

/// Rotates `local` by the unit orientation `q` and translates by `center`.
#[must_use]
pub fn local_to_world(center: [f64; 3], q: [f64; 4], local: [f64; 3]) -> [f64; 3] {
    add(center, quat_rotate(q, local))
}

/// Transforms a world-space point into the local frame of `(center, q)`.
#[must_use]
pub fn world_to_local(center: [f64; 3], q: [f64; 4], world: [f64; 3]) -> [f64; 3] {
    quat_rotate(quat_conjugate(q), crate::math::sub(world, center))
}
