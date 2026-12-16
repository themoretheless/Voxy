//! Pair gaps, closest separating directions and conservative sweep bounds for
//! oriented composite CCD.
//!
//! For a part pair, the projected gap on a fixed unit axis `n` is
//! `gap_n(t) = |n.(c_b(t) - c_a(t))| - r_a(n,t) - r_b(n,t)`. Over a horizon
//! `h`, the centre projection can change at most by
//! `|n.(v_b - v_a)| h` plus orbit terms `|omega| |arm| h`, and each part's
//! support radius on a fixed axis can grow no faster than
//! `|omega| * sweep_rotation_radius * h`. Therefore every fixed axis obeys
//! `gap_n(t) >= gap_n(0) - closing_n t`. Any axis whose gap stays above the
//! contact tolerance separates the pair, and at the first true contact every
//! projected gap is at most the tolerance, so the maximum per-axis closing time
//! is a conservative lower bound on the first impact time. Pure translation
//! along the closest direction reduces to the exact entry time; rotating pairs
//! are conservative rather than closed-form.
use super::part::{CompositeWorldShape, normalize3};
use crate::math::{cross, dot, norm, sub};
use crate::oriented_3d::{Obb3, closest_point_on_obb, sat_gap_3d, sphere_obb_gap};
use crate::oriented_capsule_3d::{
    OrientedBox3D, capsule_capsule_gap_3d, closest_point_on_capsule_segment,
    closest_points_segments_3d, segment_obb_closest_3d,
};

/// Constant-velocity kinematics of one world part used by sweeps.
#[derive(Clone, Copy, Debug)]
pub(super) struct PartKinematics {
    pub shape: CompositeWorldShape,
    pub center: [f64; 3],
    /// Centre-of-mass velocity of the owning body (zero for static parts).
    pub velocity: [f64; 3],
    /// Precomputed `|omega| * (|arm| + sweep_radius)`.
    pub spin: f64,
}

impl PartKinematics {
    /// Builds kinematics; `static_part` forces zero motion.
    pub(super) fn new(
        shape: CompositeWorldShape,
        center: [f64; 3],
        velocity: [f64; 3],
        angular_velocity: [f64; 3],
        arm: [f64; 3],
        sweep_radius: f64,
        static_part: bool,
    ) -> Self {
        if static_part {
            return Self {
                shape,
                center,
                velocity: [0.0; 3],
                spin: 0.0,
            };
        }
        let spin = norm(angular_velocity) * (norm(arm) + sweep_radius);
        Self {
            shape,
            center,
            velocity,
            spin,
        }
    }
}

fn box_of(shape: CompositeWorldShape) -> Option<Obb3> {
    match shape {
        CompositeWorldShape::Box(obb) => Some(obb),
        _ => None,
    }
}

fn capsule_of(shape: CompositeWorldShape) -> Option<crate::oriented_capsule_3d::OrientedCapsule3> {
    match shape {
        CompositeWorldShape::Capsule(capsule) => Some(capsule),
        _ => None,
    }
}

fn sphere_of(shape: CompositeWorldShape) -> Option<([f64; 3], f64)> {
    match shape {
        CompositeWorldShape::Sphere { center, radius } => Some((center, radius)),
        _ => None,
    }
}

fn oriented_box(obb: Obb3) -> OrientedBox3D {
    OrientedBox3D {
        center: obb.center,
        half_extents: obb.half_extents,
        orientation: obb.rotation,
    }
}

/// Distance from a capsule's core segment to an oriented box.
fn capsule_core_box_distance(
    capsule: crate::oriented_capsule_3d::OrientedCapsule3,
    obb: Obb3,
) -> f64 {
    let (start, end) = capsule.endpoints();
    segment_obb_closest_3d(start, end, oriented_box(obb)).distance
}

/// Signed separating gap between two world shapes: positive separated, zero
/// touching, negative overlapping.
///
/// Box-box uses the 15-axis SAT gap; capsule-box uses segment-to-box distance
/// minus the capsule radius (equal to the true gap while the core is outside
/// the box and `-radius` when it touches or crosses); capsule-capsule,
/// capsule-sphere and sphere-OBB use the exact closest-distance gaps.
#[must_use]
pub(super) fn shape_pair_gap(a: CompositeWorldShape, b: CompositeWorldShape) -> f64 {
    if !a.valid() || !b.valid() {
        return f64::NAN;
    }
    if let (Some(obb_a), Some(obb_b)) = (box_of(a), box_of(b)) {
        return sat_gap_3d(obb_a, obb_b);
    }
    if let (Some(capsule), Some(obb)) = (capsule_of(a), box_of(b)) {
        return capsule_core_box_distance(capsule, obb) - capsule.radius;
    }
    if let (Some(obb), Some(capsule)) = (box_of(a), capsule_of(b)) {
        return capsule_core_box_distance(capsule, obb) - capsule.radius;
    }
    if let (Some(capsule_a), Some(capsule_b)) = (capsule_of(a), capsule_of(b)) {
        return capsule_capsule_gap_3d(capsule_a, capsule_b);
    }
    if let (Some(obb), Some((center, radius))) = (box_of(a), sphere_of(b)) {
        return sphere_obb_gap(center, radius, obb);
    }
    if let (Some((center, radius)), Some(obb)) = (sphere_of(a), box_of(b)) {
        return sphere_obb_gap(center, radius, obb);
    }
    if let (Some(capsule), Some((center, radius))) = (capsule_of(a), sphere_of(b)) {
        let core = closest_point_on_capsule_segment(center, capsule);
        return norm(sub(center, core)) - capsule.radius - radius;
    }
    if let (Some((center, radius)), Some(capsule)) = (sphere_of(a), capsule_of(b)) {
        let core = closest_point_on_capsule_segment(center, capsule);
        return norm(sub(center, core)) - capsule.radius - radius;
    }
    if let (Some((center_a, radius_a)), Some((center_b, radius_b))) = (sphere_of(a), sphere_of(b)) {
        return norm(sub(center_b, center_a)) - radius_a - radius_b;
    }
    f64::NAN
}

fn obb_support(obb: Obb3, axis: [f64; 3]) -> f64 {
    let axes = obb.axes();
    let half = obb.half_extents;
    half[0] * dot(axes[0], axis).abs()
        + half[1] * dot(axes[1], axis).abs()
        + half[2] * dot(axes[2], axis).abs()
}

fn box_box_proximity(a: Obb3, b: Obb3) -> Option<([f64; 3], f64)> {
    let axes_a = a.axes();
    let axes_b = b.axes();
    let delta = sub(b.center, a.center);
    let mut best: Option<([f64; 3], f64)> = None;
    let mut consider = |axis: [f64; 3]| {
        let Some(axis) = normalize3(axis) else {
            return;
        };
        let offset = dot(delta, axis);
        let radius = obb_support(a, axis) + obb_support(b, axis);
        let gap = offset.abs() - radius;
        if gap > 0.0 && best.is_none_or(|(_, current)| gap > current) {
            let normal = if offset >= 0.0 {
                axis
            } else {
                crate::math::scale(axis, -1.0)
            };
            best = Some((normal, gap));
        }
    };
    for axis in axes_a.iter().chain(axes_b.iter()) {
        consider(*axis);
    }
    for axis_a in &axes_a {
        for axis_b in &axes_b {
            consider(cross(*axis_a, *axis_b));
        }
    }
    best
}

/// Closest separating direction and exact gap for a separated pair.
///
/// Returns `None` when the shapes overlap or touch (gap `<= 0`). For a
/// separated pair the normal is a unit vector from `a` toward `b` and the gap
/// is the true separation distance.
#[must_use]
pub(super) fn shape_pair_proximity(
    a: CompositeWorldShape,
    b: CompositeWorldShape,
) -> Option<([f64; 3], f64)> {
    if !a.valid() || !b.valid() {
        return None;
    }
    if let (Some(obb_a), Some(obb_b)) = (box_of(a), box_of(b)) {
        return box_box_proximity(obb_a, obb_b);
    }
    if let (Some(capsule), Some(obb)) = (capsule_of(a), box_of(b)) {
        let (start, end) = capsule.endpoints();
        let closest = segment_obb_closest_3d(start, end, oriented_box(obb));
        if closest.distance <= 0.0 {
            return None;
        }
        let gap = closest.distance - capsule.radius;
        if gap <= 0.0 {
            return None;
        }
        let normal = normalize3(sub(closest.point_on_segment, closest.point_on_box))?;
        return Some((normal, gap));
    }
    if let (Some(obb), Some(capsule)) = (box_of(a), capsule_of(b)) {
        let (start, end) = capsule.endpoints();
        let closest = segment_obb_closest_3d(start, end, oriented_box(obb));
        if closest.distance <= 0.0 {
            return None;
        }
        let gap = closest.distance - capsule.radius;
        if gap <= 0.0 {
            return None;
        }
        let normal = normalize3(sub(closest.point_on_box, closest.point_on_segment))?;
        return Some((normal, gap));
    }
    if let (Some(capsule_a), Some(capsule_b)) = (capsule_of(a), capsule_of(b)) {
        let (a0, a1) = capsule_a.endpoints();
        let (b0, b1) = capsule_b.endpoints();
        let closest = closest_points_segments_3d(a0, a1, b0, b1);
        let gap = closest.distance - capsule_a.radius - capsule_b.radius;
        if closest.distance <= 0.0 || gap <= 0.0 {
            return None;
        }
        let normal = normalize3(sub(closest.point_b, closest.point_a))?;
        return Some((normal, gap));
    }
    if let (Some(obb), Some((center, radius))) = (box_of(a), sphere_of(b)) {
        let gap = sphere_obb_gap(center, radius, obb);
        if gap <= 0.0 {
            return None;
        }
        let closest = closest_point_on_obb(center, obb);
        let normal = normalize3(sub(closest, center))?;
        return Some((normal, gap));
    }
    if let (Some((center, radius)), Some(obb)) = (sphere_of(a), box_of(b)) {
        let gap = sphere_obb_gap(center, radius, obb);
        if gap <= 0.0 {
            return None;
        }
        let closest = closest_point_on_obb(center, obb);
        let normal = normalize3(sub(center, closest))?;
        return Some((normal, gap));
    }
    if let (Some(capsule), Some((center, radius))) = (capsule_of(a), sphere_of(b)) {
        let core = closest_point_on_capsule_segment(center, capsule);
        let delta = sub(center, core);
        let distance = norm(delta);
        let gap = distance - capsule.radius - radius;
        if distance <= 0.0 || gap <= 0.0 {
            return None;
        }
        let normal = normalize3(delta)?;
        return Some((normal, gap));
    }
    if let (Some((center, radius)), Some(capsule)) = (sphere_of(a), capsule_of(b)) {
        let core = closest_point_on_capsule_segment(center, capsule);
        let delta = sub(core, center);
        let distance = norm(delta);
        let gap = distance - capsule.radius - radius;
        if distance <= 0.0 || gap <= 0.0 {
            return None;
        }
        let normal = normalize3(delta)?;
        return Some((normal, gap));
    }
    if let (Some((center_a, radius_a)), Some((center_b, radius_b))) = (sphere_of(a), sphere_of(b)) {
        let delta = sub(center_b, center_a);
        let distance = norm(delta);
        let gap = distance - radius_a - radius_b;
        if distance <= 0.0 || gap <= 0.0 {
            return None;
        }
        let normal = normalize3(delta)?;
        return Some((normal, gap));
    }
    None
}

/// Candidate fixed axes for a part pair: closest direction, centre difference,
/// shape axes and axis cross products. Any unit axis is a valid separating axis,
/// so extra axes only tighten the conservative bound.
fn candidate_axes(
    a: CompositeWorldShape,
    b: CompositeWorldShape,
    proximity: Option<[f64; 3]>,
    center_delta: [f64; 3],
) -> Vec<[f64; 3]> {
    let mut axes = Vec::with_capacity(24);
    let mut push = |vector: [f64; 3]| {
        if let Some(unit) = normalize3(vector) {
            axes.push(unit);
        }
    };
    if let Some(normal) = proximity {
        push(normal);
    }
    push(center_delta);
    let axes_a = a.axes();
    let axes_b = b.axes();
    let count_a = a.axis_count();
    let count_b = b.axis_count();
    for axis in axes_a.iter().take(count_a) {
        push(*axis);
    }
    for axis in axes_b.iter().take(count_b) {
        push(*axis);
    }
    for axis_a in axes_a.iter().take(count_a) {
        for axis_b in axes_b.iter().take(count_b) {
            push(cross(*axis_a, *axis_b));
        }
    }
    if axes.is_empty() {
        axes.extend([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
    }
    axes
}

/// Conservative lower bound on the first contact time of two moving parts, or
/// `None` when a fixed axis proves the pair stays separated for the whole
/// horizon.
///
/// The returned time is in `[0, horizon]`; `Some(0.0)` means no candidate axis
/// has a positive projected gap (already touching/overlapping on every axis).
pub(super) fn pair_sweep_lower_bound(
    a: &PartKinematics,
    b: &PartKinematics,
    horizon: f64,
    tolerance: f64,
) -> Option<f64> {
    if !horizon.is_finite() || horizon <= 0.0 || !tolerance.is_finite() || tolerance < 0.0 {
        return None;
    }
    let proximity = shape_pair_proximity(a.shape, b.shape);
    let center_delta = sub(b.center, a.center);
    let axes = candidate_axes(
        a.shape,
        b.shape,
        proximity.map(|(normal, _)| normal),
        center_delta,
    );
    let relative_velocity = sub(b.velocity, a.velocity);
    let spin = a.spin + b.spin;
    let mut lower = 0.0_f64;
    let mut any_positive = false;
    for axis in axes {
        let offset = dot(center_delta, axis);
        let gap = offset.abs() - a.shape.support(axis) - b.shape.support(axis) - tolerance;
        if gap <= 0.0 {
            continue;
        }
        any_positive = true;
        let sign = if offset >= 0.0 { 1.0 } else { -1.0 };
        let linear_closing = (-sign * dot(relative_velocity, axis)).max(0.0);
        let closing = linear_closing + spin;
        if !closing.is_finite() || closing <= 0.0 {
            // This axis never closes: it separates the pair for the whole
            // horizon.
            return None;
        }
        let time = gap / closing;
        if !time.is_finite() || time > horizon {
            return None;
        }
        lower = lower.max(time);
    }
    if any_positive { Some(lower) } else { Some(0.0) }
}

/// Upper bound on the rate at which the distance between two parts can
/// decrease: relative centre-of-mass speed plus rotational orbit and support
/// growth of both parts.
pub(super) fn pair_closing_bound(a: &PartKinematics, b: &PartKinematics) -> f64 {
    let relative = norm(sub(b.velocity, a.velocity));
    if !relative.is_finite() {
        return f64::NAN;
    }
    relative + a.spin + b.spin
}
