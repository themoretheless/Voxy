//! Query helpers and swept collisions for oriented 3D boxes: closest points,
//! distances, rays, exact translation sweeps and conservative rotating sweeps.
use super::geometry::{
    ContactManifold3, Obb3, candidate_axes_3d, closest_points_segments, project_radius,
    sat_best_axis, sphere_obb_gap, sphere_obb_manifold_with_tolerance, sphere_obb_tolerance,
};
use super::quat::{quat_conjugate, quat_rotate};
use crate::math::{add, dot, finite3, norm, scale, sub};

/// Closest point on an oriented box to a world-space point.
#[must_use]
pub fn closest_point_on_obb(point: [f64; 3], obb: Obb3) -> [f64; 3] {
    obb.closest_point(point)
}

/// Euclidean distance from a point to an oriented box; zero inside.
#[must_use]
pub fn point_obb_distance(point: [f64; 3], obb: Obb3) -> f64 {
    if !finite3(point) || !obb.valid() {
        return f64::INFINITY;
    }
    let closest = obb.closest_point(point);
    norm(sub(point, closest))
}

/// Alias of [`point_obb_distance`] with the 2D naming pattern.
#[must_use]
pub fn point_obb_distance_3d(point: [f64; 3], obb: Obb3) -> f64 {
    point_obb_distance(point, obb)
}

fn box_edges(obb: Obb3) -> [([f64; 3], [f64; 3]); 12] {
    let axes = obb.axes();
    let half = obb.half_extents;
    let mut edges = [([0.0_f64; 3], [0.0_f64; 3]); 12];
    let mut index = 0usize;
    for axis in 0..3 {
        let direction = scale(axes[axis], half[axis]);
        let tangent_1 = (axis + 1) % 3;
        let tangent_2 = (axis + 2) % 3;
        for sign_1 in [-1.0_f64, 1.0] {
            for sign_2 in [-1.0_f64, 1.0] {
                let base = add(
                    obb.center,
                    add(
                        scale(axes[tangent_1], sign_1 * half[tangent_1]),
                        scale(axes[tangent_2], sign_2 * half[tangent_2]),
                    ),
                );
                edges[index] = (sub(base, direction), add(base, direction));
                index += 1;
            }
        }
    }
    edges
}

/// Exact Euclidean distance between two oriented boxes; zero when they overlap
/// or touch.
///
/// For separated convex boxes the minimum is attained at a vertex-face or
/// edge-edge feature, so the minimum over all vertices against the other box
/// and all edge pairs is exact.
#[must_use]
pub fn obb_obb_distance_3d(a: Obb3, b: Obb3) -> f64 {
    if !a.valid() || !b.valid() {
        return f64::INFINITY;
    }
    if sat_best_axis(a, b).overlap >= 0.0 {
        return 0.0;
    }
    let mut best = f64::INFINITY;
    for vertex in a.vertices() {
        best = best.min(point_obb_distance(vertex, b));
    }
    for vertex in b.vertices() {
        best = best.min(point_obb_distance(vertex, a));
    }
    let a_edges = box_edges(a);
    let b_edges = box_edges(b);
    for (a_start, a_end) in a_edges {
        for (b_start, b_end) in b_edges {
            let (p, q) = closest_points_segments(a_start, a_end, b_start, b_end);
            best = best.min(norm(sub(p, q)));
        }
    }
    if best.is_finite() {
        best
    } else {
        f64::INFINITY
    }
}

/// Euclidean distance between an axis-aligned query box and an oriented box;
/// zero when they overlap or touch.
#[must_use]
pub fn aabb_obb_distance(
    a_center: [f64; 3],
    a_half: [f64; 3],
    b_center: [f64; 3],
    b_half: [f64; 3],
    b_rotation: [f64; 4],
) -> f64 {
    let a = Obb3::identity(a_center, a_half);
    let b = Obb3::new(b_center, b_half, b_rotation);
    obb_obb_distance_3d(a, b)
}

/// Alias of [`aabb_obb_distance`] with the 2D naming pattern.
#[must_use]
pub fn aabb_obb_distance_3d(
    a_center: [f64; 3],
    a_half: [f64; 3],
    b_center: [f64; 3],
    b_half: [f64; 3],
    b_rotation: [f64; 4],
) -> f64 {
    aabb_obb_distance(a_center, a_half, b_center, b_half, b_rotation)
}

/// Ray against an oriented box. Returns the entry distance and the outward face
/// normal; a ray that starts inside returns the exit distance with the outward
/// exit face normal.
///
/// `direction` **must be a unit vector** (`|direction| == 1`) and is not
/// normalized internally, matching [`crate::oriented_2d::ray_obb_2d`]. A
/// non-unit direction scales the returned distance by `|direction|` and is not
/// validated; normalize the direction first, or use a sweep helper.
#[must_use]
pub fn ray_obb_3d(
    origin: [f64; 3],
    direction: [f64; 3],
    center: [f64; 3],
    half_extents: [f64; 3],
    rotation: [f64; 4],
) -> Option<(f64, [f64; 3])> {
    ray_obb_3d_obb(origin, direction, Obb3::new(center, half_extents, rotation))
}

/// [`ray_obb_3d`] taking an [`Obb3`] directly. `direction` must be a unit
/// vector and is not normalized internally (see [`ray_obb_3d`]).
#[must_use]
pub fn ray_obb_3d_obb(origin: [f64; 3], direction: [f64; 3], obb: Obb3) -> Option<(f64, [f64; 3])> {
    if !obb.valid() || !finite3(origin) || !finite3(direction) {
        return None;
    }
    let inverse = quat_conjugate(obb.rotation);
    let local_origin = quat_rotate(inverse, sub(origin, obb.center));
    let local_direction = quat_rotate(inverse, direction);
    let axes = obb.axes();
    let mut enter = f64::NEG_INFINITY;
    let mut exit = f64::INFINITY;
    let mut enter_axis = 0usize;
    let mut enter_sign = 1.0_f64;
    let mut exit_axis = 0usize;
    let mut exit_sign = 1.0_f64;
    for axis in 0..3 {
        let half = obb.half_extents[axis];
        let direction_axis = local_direction[axis];
        if direction_axis == 0.0 {
            if local_origin[axis].abs() > half {
                return None;
            }
            continue;
        }
        let first = (-half - local_origin[axis]) / direction_axis;
        let second = (half - local_origin[axis]) / direction_axis;
        let (near, far, near_sign, far_sign) = if direction_axis > 0.0 {
            (first, second, -1.0, 1.0)
        } else {
            (second, first, 1.0, -1.0)
        };
        if near > enter {
            enter = near;
            enter_axis = axis;
            enter_sign = near_sign;
        }
        if far < exit {
            exit = far;
            exit_axis = axis;
            exit_sign = far_sign;
        }
        if enter > exit {
            return None;
        }
    }
    if exit < 0.0 {
        return None;
    }
    let (time, local_axis, local_sign) = if enter > 0.0 {
        (enter, enter_axis, enter_sign)
    } else {
        (exit, exit_axis, exit_sign)
    };
    if !time.is_finite() {
        return None;
    }
    Some((time, scale(axes[local_axis], local_sign)))
}

/// Exact swept SAT for two OBBs translating at fixed orientations.
///
/// Returns the earliest entry time in `(0, max_time]` and the unit normal from
/// the first box toward the second box at entry. Pairs that already overlap at
/// `t = 0` return `None` (the discrete/contact path handles them).
#[must_use]
pub fn swept_sat_entry_3d(
    a: Obb3,
    a_velocity: [f64; 3],
    b: Obb3,
    b_velocity: [f64; 3],
    max_time: f64,
) -> Option<(f64, [f64; 3])> {
    if !a.valid()
        || !b.valid()
        || !finite3(a_velocity)
        || !finite3(b_velocity)
        || !max_time.is_finite()
        || max_time <= 0.0
    {
        return None;
    }
    let a_axes = a.axes();
    let b_axes = b.axes();
    let axes = candidate_axes_3d(&a_axes, &b_axes);
    let start = sub(b.center, a.center);
    let relative_velocity = sub(a_velocity, b_velocity);
    let mut enter = 0.0_f64;
    let mut exit = max_time;
    let mut hit: Option<([f64; 3], f64, f64)> = None;
    for axis in axes {
        let offset = dot(start, axis);
        let speed = dot(relative_velocity, axis);
        let radius = project_radius(&a_axes, a.half_extents, axis)
            + project_radius(&b_axes, b.half_extents, axis);
        if speed == 0.0 {
            if offset.abs() > radius {
                return None;
            }
            continue;
        }
        let first = (offset - radius) / speed;
        let second = (offset + radius) / speed;
        let (axis_enter, axis_exit) = if first <= second {
            (first, second)
        } else {
            (second, first)
        };
        if axis_enter > enter {
            enter = axis_enter;
            hit = Some((axis, offset, speed));
        }
        if axis_exit < exit {
            exit = axis_exit;
        }
        if enter > exit {
            return None;
        }
    }
    if enter <= 0.0 || enter > max_time || enter > exit {
        return None;
    }
    let (axis, offset, speed) = hit?;
    let projection = offset - speed * enter;
    let sign = if projection >= 0.0 { 1.0 } else { -1.0 };
    Some((enter, scale(axis, sign)))
}

/// Upper bound on the rate at which a rotating box's projection radius on any
/// fixed axis can grow: `|dr/dt| <= |omega| * (hx + hy + hz)`.
#[must_use]
pub fn rotation_rate_bound_3d(half_extents: [f64; 3], angular_velocity: [f64; 3]) -> f64 {
    norm(angular_velocity) * (half_extents[0] + half_extents[1] + half_extents[2])
}

/// Conservative swept entry for two boxes with linear and angular velocity.
///
/// Exact when both angular velocities are zero (delegates to
/// [`swept_sat_entry_3d`]). With rotation, all 15 current SAT axes (both boxes'
/// face normals and the non-degenerate edge-edge cross products) are held fixed
/// and the gap on each is bounded with [`rotation_rate_bound_3d`]. Any fixed
/// axis whose gap stays positive separates the boxes, and at the first true
/// contact every fixed axis gap must be non-positive, so the maximum over the
/// 15 per-axis closing bounds is a lower bound on the first contact time:
/// advancing to it and recomputing cannot tunnel. Including the edge-edge axes
/// is required when the only separating axis is an edge-edge cross product
/// (all face-axis gaps can already be non-positive while the boxes are still
/// apart). The normal is the oriented winning fixed axis and is only a witness
/// for the bound while rotation dominates. In the solver, pairs inside the
/// near-contact band are advanced with the contact substep limit instead of
/// this sweep; pairs beyond the band use this sweep.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn swept_entry_3d(
    a: Obb3,
    a_velocity: [f64; 3],
    a_omega: [f64; 3],
    b: Obb3,
    b_velocity: [f64; 3],
    b_omega: [f64; 3],
    max_time: f64,
) -> Option<(f64, [f64; 3])> {
    if a_omega == [0.0, 0.0, 0.0] && b_omega == [0.0, 0.0, 0.0] {
        return swept_sat_entry_3d(a, a_velocity, b, b_velocity, max_time);
    }
    if !a.valid()
        || !b.valid()
        || !finite3(a_velocity)
        || !finite3(a_omega)
        || !finite3(b_velocity)
        || !finite3(b_omega)
        || !max_time.is_finite()
        || max_time <= 0.0
    {
        return None;
    }
    let a_axes = a.axes();
    let b_axes = b.axes();
    // All 15 SAT axes take part in the conservative bound: the six face axes
    // and the nine non-degenerate edge-edge cross axes. Every fixed axis whose
    // gap stays positive separates the boxes, and at the first true contact all
    // gaps must be non-positive, so the maximum per-axis closing bound is a
    // lower bound on the contact time. Omitting cross axes would treat an
    // edge-edge-separated pair (all face gaps non-positive) as already
    // overlapping and skip the sweep entirely.
    let axes = candidate_axes_3d(&a_axes, &b_axes);
    let start = sub(b.center, a.center);
    let relative_velocity = sub(a_velocity, b_velocity);
    let rotation_rate = rotation_rate_bound_3d(a.half_extents, a_omega)
        + rotation_rate_bound_3d(b.half_extents, b_omega);
    let mut enter = 0.0_f64;
    let mut hit: Option<([f64; 3], f64, f64)> = None;
    let mut any_positive = false;
    for axis in axes {
        let offset = dot(start, axis);
        let speed = dot(relative_velocity, axis);
        let radius = project_radius(&a_axes, a.half_extents, axis)
            + project_radius(&b_axes, b.half_extents, axis);
        let gap = offset.abs() - radius;
        if gap <= 0.0 {
            continue;
        }
        any_positive = true;
        let sign = if offset >= 0.0 { 1.0 } else { -1.0 };
        let linear_closing = (sign * speed).max(0.0);
        let closing = linear_closing + rotation_rate;
        // A fixed axis whose gap cannot close separates the boxes for the whole
        // horizon, so no contact can happen inside it.
        if !closing.is_finite() || closing <= 0.0 {
            return None;
        }
        let time = gap / closing;
        if time > enter {
            enter = time;
            hit = Some((axis, offset, speed));
        }
    }
    if !any_positive {
        return None;
    }
    let (axis, offset, speed) = hit?;
    if enter <= 0.0 || enter > max_time || !enter.is_finite() {
        return None;
    }
    let projection = offset - speed * enter;
    let sign = if projection >= 0.0 { 1.0 } else { -1.0 };
    Some((enter, scale(axis, sign)))
}

#[allow(clippy::too_many_arguments)]
fn swept_fraction(
    moving: Obb3,
    displacement: [f64; 3],
    target: Obb3,
    tolerance: f64,
) -> Option<f64> {
    let a_axes = moving.axes();
    let b_axes = target.axes();
    let axes = candidate_axes_3d(&a_axes, &b_axes);
    let start = sub(target.center, moving.center);
    let extra = tolerance;
    let mut enter = 0.0_f64;
    let mut exit = 1.0_f64;
    for axis in axes {
        let offset = dot(start, axis);
        let speed = dot(displacement, axis);
        let radius = project_radius(&a_axes, moving.half_extents, axis)
            + project_radius(&b_axes, target.half_extents, axis)
            + extra;
        if speed == 0.0 {
            if offset.abs() > radius {
                return None;
            }
            continue;
        }
        let first = (offset - radius) / speed;
        let second = (offset + radius) / speed;
        let (axis_enter, axis_exit) = if first <= second {
            (first, second)
        } else {
            (second, first)
        };
        if axis_enter > enter {
            enter = axis_enter;
        }
        if axis_exit < exit {
            exit = axis_exit;
        }
        if enter > exit {
            return None;
        }
    }
    if enter > exit || enter > 1.0 {
        None
    } else {
        Some(enter.max(0.0))
    }
}

/// Sweeps a moving oriented box against a fixed oriented target box (both
/// orientations fixed during the sweep) and returns `(fraction, normal, point)`.
///
/// `fraction` is in `0..=1`; `normal` is the unit outward target normal pointing
/// toward the moving box; `point` is the closest point of the target box to the
/// moving centre at impact. `tolerance` widens the contact band (initial
/// contact, tolerance-band graze and end contact within tolerance).
#[must_use]
pub fn sweep_obb_3d(
    moving: Obb3,
    displacement: [f64; 3],
    target: Obb3,
    tolerance: f64,
) -> Option<(f64, [f64; 3], [f64; 3])> {
    if !moving.valid()
        || !target.valid()
        || !finite3(displacement)
        || !tolerance.is_finite()
        || tolerance < 0.0
    {
        return None;
    }
    let tolerance = tolerance.max(0.0);
    let initial = sat_best_axis(moving, target);
    if initial.gap() <= tolerance {
        let normal = scale(initial.normal, -1.0);
        let point = closest_point_on_obb(moving.center, target);
        return Some((0.0, normal, point));
    }
    if displacement == [0.0, 0.0, 0.0] {
        return None;
    }
    let fraction = swept_fraction(moving, displacement, target, 0.0)
        .or_else(|| swept_fraction(moving, displacement, target, tolerance))?;
    let impact_center = add(moving.center, scale(displacement, fraction));
    let impact = Obb3 {
        center: impact_center,
        half_extents: moving.half_extents,
        rotation: moving.rotation,
    };
    let best = sat_best_axis(impact, target);
    let normal = scale(best.normal, -1.0);
    let point = closest_point_on_obb(impact_center, target);
    Some((fraction, normal, point))
}

/// Alias of [`sweep_obb_3d`] with the 2D naming pattern.
#[must_use]
pub fn sweep_box_against_obb_3d(
    moving: Obb3,
    displacement: [f64; 3],
    target: Obb3,
    tolerance: f64,
) -> Option<(f64, [f64; 3], [f64; 3])> {
    sweep_obb_3d(moving, displacement, target, tolerance)
}

/// Sweeps a sphere `(center, radius)` against a fixed oriented target box and
/// returns `(fraction, normal, point)`.
///
/// Semantics match [`sweep_obb_3d`]: `normal` is the unit outward target normal
/// pointing toward the moving sphere and `point` is the closest point of the
/// target box to the sphere centre at impact.
#[must_use]
pub fn sweep_sphere_obb_3d(
    center: [f64; 3],
    radius: f64,
    displacement: [f64; 3],
    target: Obb3,
    tolerance: f64,
) -> Option<(f64, [f64; 3], [f64; 3])> {
    if !target.valid()
        || !finite3(center)
        || !finite3(displacement)
        || !radius.is_finite()
        || radius <= 0.0
        || !tolerance.is_finite()
        || tolerance < 0.0
    {
        return None;
    }
    let tolerance = tolerance.max(0.0);
    if sphere_obb_gap(center, radius, target) <= tolerance {
        let initial: ContactManifold3 =
            sphere_obb_manifold_with_tolerance(center, radius, target, tolerance)?;
        return Some((0.0, scale(initial.normal, -1.0), initial.points[0].position));
    }
    if displacement == [0.0, 0.0, 0.0] {
        return None;
    }
    let inverse = quat_conjugate(target.rotation);
    let local_center = quat_rotate(inverse, sub(center, target.center));
    let local_displacement = quat_rotate(inverse, displacement);
    let length = norm(local_displacement);
    if !length.is_finite() || length <= 0.0 {
        return None;
    }
    let local_direction = scale(local_displacement, 1.0 / length);
    let cast = |inflate: f64| -> Option<f64> {
        crate::linear_3d::raycast_rounded_box(
            local_center,
            local_direction,
            [0.0; 3],
            target.half_extents,
            radius + inflate,
            length,
        )
        .map(|(time, _)| time)
    };
    let time = cast(0.0).or_else(|| cast(tolerance))?;
    let fraction = (time / length).clamp(0.0, 1.0);
    let impact_center = add(center, scale(displacement, fraction));
    let manifold = sphere_obb_manifold_with_tolerance(
        impact_center,
        radius,
        target,
        tolerance.max(sphere_obb_tolerance(radius, target)),
    )?;
    Some((
        fraction,
        scale(manifold.normal, -1.0),
        manifold.points[0].position,
    ))
}

/// Alias of [`sweep_sphere_obb_3d`] with the 2D naming pattern.
#[must_use]
pub fn sweep_circle_against_obb_3d(
    center: [f64; 3],
    radius: f64,
    displacement: [f64; 3],
    target: Obb3,
    tolerance: f64,
) -> Option<(f64, [f64; 3], [f64; 3])> {
    sweep_sphere_obb_3d(center, radius, displacement, target, tolerance)
}
