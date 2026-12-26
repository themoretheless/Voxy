//! Oriented 3D capsules: angular rigid-body dynamics, 3D contact manifolds,
//! conservative continuous collision detection and query helpers.
//!
//! A capsule is the Minkowski sum of a core segment and a solid sphere: centre
//! `center`, unit symmetry axis `axis`, half segment length `half_segment` and
//! radius `radius`. `half_segment == 0` degenerates to a sphere. Unlike the
//! legacy Y-axis [`crate::capsule_3d`] solver, bodies here carry a full 3D
//! orientation (unit quaternion `[x, y, z, w]`, body-local Y mapped to `axis`),
//! a world-frame angular velocity and the solid-capsule inertia tensor
//! (documented in [`primitive`]).
//!
//! Contacts ([`contacts`]) cover capsule-capsule (up to two points for
//! parallel or nearly parallel overlapping segments), capsule-sphere and
//! capsule-OBB (axis-aligned or oriented boxes, with two-point manifolds when
//! the core segment lies along a box face within the contact band). The normal
//! always points from the first shape toward the second, so a positive normal
//! impulse moves the first body along `-normal` and the second along `+normal`.
//!
//! The solver ([`solver`], with body state in [`body`]) mirrors the 2D
//! oriented-box solver: gravity, sequential normal impulses with full 3D
//! angular terms, two tangent friction directions with a circular Coulomb cone,
//! restitution, positional correction, support-graph sleeping and deterministic
//! ordering. Continuous steps (`step_oriented_capsules_3d_ccd`) advance to
//! conservative lower bounds of the earliest impact, using time-dependent
//! support bounds on fixed candidate axes ([`sweep`]): a pair is skipped only
//! when a candidate axis provably keeps its projected gap above the contact
//! tolerance for the whole remaining horizon. Sweeps are exact for pure
//! translation; rotating capsules use a conservative angular support bound, so
//! fast or spinning capsules cannot tunnel through static boxes, capsules or
//! spheres or through another fast capsule. Pairs inside a near-contact skin
//! are advanced in feature-size-limited substeps so grazing spin cannot cause
//! asymptotic conservative-advancement loops or tunnel.
//!
//! Validity: every step validates configuration, capacities, bodies and
//! statics before touching the input slice and works on private copies, so an
//! error leaves the caller's bodies unchanged.

mod body;
mod contacts;
mod primitive;
mod solver;
mod sweep;

pub use body::*;
pub use contacts::*;
pub use primitive::*;
pub use solver::*;
pub use sweep::*;

/// Maximum contact constraints collected in one solver pass.
pub const MAX_CONTACTS_3D: usize = 65_536;
/// Maximum impact/advance iterations in one continuous tick.
pub const MAX_IMPACTS_3D: usize = 1024;
/// Maximum dynamic bodies or static shapes of one kind in a bounded step.
pub const MAX_BODIES_3D: usize = 2048;
/// Linear or rim speed below which a supported body may sleep.
pub const SLEEP_LINEAR_VELOCITY_3D: f64 = 0.05;
/// Relative tolerance factor for contact queries and the solver base band.
pub const CONTACT_TOLERANCE_FACTOR: f64 = 64.0 * f64::EPSILON;
/// Impacts slower than this do not bounce, keeping resting contacts stable.
pub const RESTITUTION_VELOCITY_THRESHOLD: f64 = 0.5;
/// Contact skin relative to the thinner participant's smallest feature.
///
/// Pairs inside this band are solved as contacts instead of being swept: this
/// keeps grazing/rolling contacts out of asymptotic conservative-advancement
/// loops and bounds resting gaps by the skin. It is a documented approximation.
pub const CONTACT_SKIN_FACTOR: f64 = 1e-2;
/// Tolerance for accepting an orientation quaternion as unit length.
pub const ORIENTATION_UNIT_TOLERANCE: f64 = 1e-9;
/// Tolerance for accepting a capsule axis as unit length.
pub const AXIS_UNIT_TOLERANCE: f64 = 1e-6;

/// Dot product of two 3-vectors.
#[inline]
pub(super) fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Cross product of two 3-vectors.
#[inline]
pub(super) fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
pub(super) fn add3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
pub(super) fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub(super) fn scale3(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

#[inline]
pub(super) fn neg3(a: [f64; 3]) -> [f64; 3] {
    [-a[0], -a[1], -a[2]]
}

#[inline]
pub(super) fn norm3(a: [f64; 3]) -> f64 {
    dot3(a, a).sqrt()
}

#[inline]
pub(super) fn finite3(a: [f64; 3]) -> bool {
    a[0].is_finite() && a[1].is_finite() && a[2].is_finite()
}

/// Normalizes a finite non-zero 3-vector, or returns `None`.
#[inline]
pub(super) fn normalize3(a: [f64; 3]) -> Option<[f64; 3]> {
    if !finite3(a) {
        return None;
    }
    let length = norm3(a);
    (length.is_finite() && length > 0.0).then(|| scale3(a, length.recip()))
}

/// Deterministic unit vector perpendicular to `axis`.
///
/// Picks the world coordinate axis least aligned with `axis` (ties prefer X,
/// then Y, then Z), projects `axis` out and normalizes. The result's first
/// non-zero component is positive, so coincident parallel shapes have a stable
/// separation direction.
pub(super) fn canonical_perpendicular(axis: [f64; 3]) -> [f64; 3] {
    let mut best = 0usize;
    let mut best_abs = axis[0].abs();
    for (index, &value) in axis.iter().enumerate().skip(1) {
        let candidate = value.abs();
        if candidate < best_abs {
            best_abs = candidate;
            best = index;
        }
    }
    let mut base = [0.0; 3];
    base[best] = 1.0;
    let projection = dot3(base, axis);
    let perpendicular = sub3(base, scale3(axis, projection));
    let normal = normalize3(perpendicular).unwrap_or([1.0, 0.0, 0.0]);
    let mut sign = 0.0;
    for &component in &normal {
        if component != 0.0 {
            sign = if component > 0.0 { 1.0 } else { -1.0 };
            break;
        }
    }
    if sign < 0.0 { neg3(normal) } else { normal }
}

/// Deterministic tie-break normal for coincident or intersecting shapes.
///
/// Uses [`canonical_perpendicular`] of `axis`, oriented so it agrees with
/// `reference` when that has a non-zero perpendicular component, and otherwise
/// keeps the canonical positive-first-non-zero sign.
pub(super) fn tie_break_normal(axis: [f64; 3], reference: [f64; 3]) -> [f64; 3] {
    let normal = canonical_perpendicular(axis);
    let projection = dot3(normal, reference);
    if projection < 0.0 {
        neg3(normal)
    } else {
        normal
    }
}

fn quaternion_length(q: [f64; 4]) -> f64 {
    let [x, y, z, w] = q;
    (x * x + y * y + z * z + w * w).sqrt()
}

/// Normalizes a finite non-zero `[x, y, z, w]` quaternion, or returns `None`.
pub(super) fn normalize_quaternion(q: [f64; 4]) -> Option<[f64; 4]> {
    if !q.iter().all(|value| value.is_finite()) {
        return None;
    }
    let length = quaternion_length(q);
    if !length.is_finite() || length == 0.0 {
        return None;
    }
    let normalized = q.map(|value| value / length);
    normalized
        .iter()
        .all(|value| value.is_finite())
        .then_some(normalized)
}

/// True for a finite unit `[x, y, z, w]` quaternion within
/// [`ORIENTATION_UNIT_TOLERANCE`].
#[must_use]
pub(super) fn is_unit_quaternion(q: [f64; 4]) -> bool {
    q.iter().all(|value| value.is_finite())
        && (quaternion_length(q) - 1.0).abs() <= ORIENTATION_UNIT_TOLERANCE
}

/// Hamilton product `a * b` for `[x, y, z, w]` quaternions.
pub(super) fn quaternion_mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// Rotates a 3-vector by a unit `[x, y, z, w]` quaternion.
pub(super) fn quaternion_rotate(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let [qx, qy, qz, qw] = q;
    let u = [qx, qy, qz];
    let t = scale3(cross3(u, v), 2.0);
    add3(add3(v, scale3(t, qw)), cross3(u, t))
}

/// Shortest-arc unit quaternion mapping body-local `+Y` onto `axis`.
///
/// The degenerate antiparallel case uses a half turn about `+X`, keeping the
/// mapping deterministic.
pub(super) fn quaternion_from_y_axis(axis: [f64; 3]) -> [f64; 4] {
    let up = [0.0, 1.0, 0.0];
    let dot = dot3(up, axis);
    if dot >= 1.0 - 1e-15 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    if dot <= -1.0 + 1e-15 {
        return [1.0, 0.0, 0.0, 0.0];
    }
    let cross = cross3(up, axis);
    normalize_quaternion([cross[0], cross[1], cross[2], 1.0 + dot]).unwrap_or([0.0, 0.0, 0.0, 1.0])
}

/// World axis of a capsule with unit orientation: rotates local `+Y`.
pub(super) fn quaternion_axis(q: [f64; 4]) -> [f64; 3] {
    normalize3(quaternion_rotate(q, [0.0, 1.0, 0.0])).unwrap_or([0.0, 1.0, 0.0])
}

/// Advances an orientation quaternion by world-frame `angular_velocity` for
/// `dt` seconds using the exact rotation exponential and renormalizes.
pub(super) fn integrate_quaternion(
    orientation: [f64; 4],
    angular_velocity: [f64; 3],
    dt: f64,
) -> Option<[f64; 4]> {
    let speed = norm3(angular_velocity);
    if speed == 0.0 || dt == 0.0 {
        return normalize_quaternion(orientation);
    }
    let angle = speed * dt;
    if !angle.is_finite() {
        return None;
    }
    let half = 0.5 * angle;
    let (sin, cos) = libm::sincos(half);
    let axis = scale3(angular_velocity, speed.recip());
    let delta = [axis[0] * sin, axis[1] * sin, axis[2] * sin, cos];
    normalize_quaternion(quaternion_mul(delta, orientation))
}

#[cfg(test)]
mod tests_ccd;
#[cfg(test)]
mod tests_dynamics;
#[cfg(test)]
mod tests_geometry;
#[cfg(test)]
mod tests_solver;
