//! Oriented 2D geometry: boxes, SAT contact manifolds, distances and swept
//! queries. Shared by the solver and the gameplay query surface.
use super::{CONTACT_TOLERANCE_FACTOR, dot2, finite2};

/// Wraps a finite angle into `(-pi, pi]`; non-finite values pass through.
#[must_use]
pub fn wrap_angle(angle: f64) -> f64 {
    if !angle.is_finite() {
        return angle;
    }
    let wrapped =
        (angle + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
    if wrapped == -std::f64::consts::PI {
        std::f64::consts::PI
    } else {
        wrapped
    }
}

/// Smallest absolute rotation between two angles, in `[0, pi]`.
#[must_use]
pub fn angle_difference(a: f64, b: f64) -> f64 {
    wrap_angle(a - b).abs()
}

/// Unit local axes `(ux, uy)` for a counter-clockwise Z rotation.
#[must_use]
pub fn rotation_axes(angle: f64) -> ([f64; 2], [f64; 2]) {
    let (sin, cos) = libm::sincos(angle);
    ([cos, sin], [-sin, cos])
}

fn normalize2(vector: [f64; 2]) -> Option<[f64; 2]> {
    let length = libm::hypot(vector[0], vector[1]);
    (length.is_finite() && length > 0.0).then(|| [vector[0] / length, vector[1] / length])
}

/// Rotational inertia of a solid rectangle about its centre.
///
/// For full width `w = 2*hx` and height `h = 2*hy`, `I = m * (w^2 + h^2) / 12`.
#[must_use]
pub fn box_inertia_2d(mass: f64, half_extents: [f64; 2]) -> f64 {
    let width = 2.0 * half_extents[0];
    let height = 2.0 * half_extents[1];
    mass * (width * width + height * height) / 12.0
}

/// Inverse rotational inertia of a solid rectangle about its centre.
#[must_use]
pub fn box_inverse_inertia_2d(mass: f64, half_extents: [f64; 2]) -> f64 {
    box_inertia_2d(mass, half_extents).recip()
}

/// Speed used for sleeping: linear speed or rotational rim speed.
#[must_use]
pub fn sleep_speed_2d(velocity: [f64; 2], angular_velocity: f64, radius: f64) -> f64 {
    libm::hypot(velocity[0], velocity[1]).max(radius * angular_velocity.abs())
}

/// Oriented 2D box: centre, half extents and counter-clockwise Z rotation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obb2 {
    pub center: [f64; 2],
    pub half_extents: [f64; 2],
    pub angle: f64,
}

impl Obb2 {
    #[must_use]
    pub const fn new(center: [f64; 2], half_extents: [f64; 2], angle: f64) -> Self {
        Self {
            center,
            half_extents,
            angle,
        }
    }

    #[must_use]
    pub fn valid(self) -> bool {
        finite2(self.center)
            && self
                .half_extents
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
            && self.angle.is_finite()
    }

    #[must_use]
    pub fn axes(self) -> ([f64; 2], [f64; 2]) {
        rotation_axes(self.angle)
    }

    /// World-space vertices in counter-clockwise order starting at `(-hx, -hy)`.
    #[must_use]
    pub fn vertices(self) -> [[f64; 2]; 4] {
        let (ux, uy) = self.axes();
        let [hx, hy] = self.half_extents;
        [[-hx, -hy], [hx, -hy], [hx, hy], [-hx, hy]].map(|local| {
            [
                self.center[0] + ux[0] * local[0] + uy[0] * local[1],
                self.center[1] + ux[1] * local[0] + uy[1] * local[1],
            ]
        })
    }

    /// Axis-aligned bounds enclosing the oriented box.
    #[must_use]
    pub fn aabb(self) -> crate::rigid_2d::Aabb2 {
        let (ux, uy) = self.axes();
        crate::rigid_2d::Aabb2 {
            center: self.center,
            half_extents: [
                self.half_extents[0] * ux[0].abs() + self.half_extents[1] * uy[0].abs(),
                self.half_extents[0] * ux[1].abs() + self.half_extents[1] * uy[1].abs(),
            ],
        }
    }
}

/// One world-space contact point and its penetration depth (negative inside the
/// border tolerance band).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactPoint2 {
    pub position: [f64; 2],
    pub penetration: f64,
}

/// Deterministic SAT contact manifold between two boxes.
///
/// `normal` is a unit vector pointing from the first box toward the second box.
/// `points[..count]` are ordered deterministically along the manifold tangent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactManifold2 {
    pub normal: [f64; 2],
    pub points: [ContactPoint2; 2],
    pub count: usize,
}

#[derive(Clone, Copy)]
pub(super) struct SatAxis {
    normal: [f64; 2],
    overlap: f64,
    from_a: bool,
}

impl SatAxis {
    pub(super) fn gap(self) -> f64 {
        -self.overlap
    }
}

fn project_radius(obb: Obb2, axes: ([f64; 2], [f64; 2]), u: [f64; 2]) -> f64 {
    obb.half_extents[0] * dot2(u, axes.0).abs() + obb.half_extents[1] * dot2(u, axes.1).abs()
}

/// Minimum-overlap separating axis. Ties keep the earlier candidate:
/// first box X, first box Y, second box X, second box Y.
pub(super) fn sat_best_axis(a: Obb2, b: Obb2) -> SatAxis {
    let a_axes = a.axes();
    let b_axes = b.axes();
    let delta = [b.center[0] - a.center[0], b.center[1] - a.center[1]];
    let mut best = SatAxis {
        normal: [1.0, 0.0],
        overlap: f64::INFINITY,
        from_a: true,
    };
    let mut consider = |u: [f64; 2], from_a: bool| {
        let projection = dot2(delta, u);
        let overlap =
            project_radius(a, a_axes, u) + project_radius(b, b_axes, u) - projection.abs();
        if overlap < best.overlap {
            let sign = if projection >= 0.0 { 1.0 } else { -1.0 };
            best = SatAxis {
                normal: [u[0] * sign, u[1] * sign],
                overlap,
                from_a,
            };
        }
    };
    consider(a_axes.0, true);
    consider(a_axes.1, true);
    consider(b_axes.0, false);
    consider(b_axes.1, false);
    best
}

/// Size-relative contact tolerance for a pair of boxes.
#[must_use]
pub fn pair_tolerance_2d(a: Obb2, b: Obb2) -> f64 {
    let extent = a
        .half_extents
        .iter()
        .chain(b.half_extents.iter())
        .fold(0.0_f64, |best, value| best.max(*value));
    CONTACT_TOLERANCE_FACTOR * extent
}

/// Signed separating gap of two oriented boxes: positive when separated,
/// zero for touching and negative when overlapping.
///
/// There are four candidate axes (both boxes' local axes); the gap is the
/// largest of the four axis gaps, so `gap <= 0` means the boxes intersect.
#[must_use]
pub fn sat_gap_2d(a: Obb2, b: Obb2) -> f64 {
    sat_best_axis(a, b).gap()
}

fn edge_intersection(p: [f64; 2], q: [f64; 2], axis: usize, bound: f64) -> [f64; 2] {
    let denominator = q[axis] - p[axis];
    if denominator == 0.0 {
        return p;
    }
    let t = (bound - p[axis]) / denominator;
    [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]
}

/// Clips a two-point segment (in reference local coordinates) to the interval
/// `[lo, hi]` along `axis`.
fn clip_segment_to_range(
    first: [f64; 2],
    second: [f64; 2],
    axis: usize,
    lo: f64,
    hi: f64,
) -> ([[f64; 2]; 2], usize) {
    let mut a = first;
    let mut b = second;
    if a[axis] < lo && b[axis] < lo {
        return ([first, second], 0);
    }
    if a[axis] < lo {
        a = edge_intersection(a, b, axis, lo);
    } else if b[axis] < lo {
        b = edge_intersection(a, b, axis, lo);
    }
    if a[axis] > hi && b[axis] > hi {
        return ([first, second], 0);
    }
    if a[axis] > hi {
        a = edge_intersection(a, b, axis, hi);
    } else if b[axis] > hi {
        b = edge_intersection(a, b, axis, hi);
    }
    ([a, b], 2)
}

/// SAT manifold generator with an explicit border tolerance. Returns `None`
/// when the boxes are separated by more than `tolerance`.
#[allow(clippy::too_many_lines)]
pub fn sat_manifold_with_tolerance(a: Obb2, b: Obb2, tolerance: f64) -> Option<ContactManifold2> {
    if !a.valid() || !b.valid() || !tolerance.is_finite() || tolerance < 0.0 {
        return None;
    }
    let best = sat_best_axis(a, b);
    if best.overlap < -tolerance {
        return None;
    }
    let normal = best.normal;
    let (reference, incident, reference_normal) = if best.from_a {
        (a, b, normal)
    } else {
        (b, a, [-normal[0], -normal[1]])
    };
    let (rux, ruy) = reference.axes();
    let rn_local = [dot2(reference_normal, rux), dot2(reference_normal, ruy)];
    let (k, s, side_axis) = if rn_local[0].abs() >= rn_local[1].abs() {
        (0usize, if rn_local[0] >= 0.0 { 1.0 } else { -1.0 }, 1usize)
    } else {
        (1usize, if rn_local[1] >= 0.0 { 1.0 } else { -1.0 }, 0usize)
    };
    let reference_half = reference.half_extents;
    let (iux, iuy) = incident.axes();
    let mut incident_axis = 0usize;
    let mut incident_sign = 1.0_f64;
    let mut best_score = f64::INFINITY;
    for (axis, u) in [(0usize, iux), (1usize, iuy)] {
        for sign in [1.0_f64, -1.0_f64] {
            let score = sign * dot2(u, reference_normal);
            if score < best_score {
                best_score = score;
                incident_axis = axis;
                incident_sign = sign;
            }
        }
    }
    let incident_half = incident.half_extents;
    let (incident_a, incident_b) = if incident_axis == 0 {
        (
            [incident_sign * incident_half[0], -incident_half[1]],
            [incident_sign * incident_half[0], incident_half[1]],
        )
    } else {
        (
            [-incident_half[0], incident_sign * incident_half[1]],
            [incident_half[0], incident_sign * incident_half[1]],
        )
    };
    let incident_world = |local: [f64; 2]| -> [f64; 2] {
        [
            incident.center[0] + iux[0] * local[0] + iuy[0] * local[1],
            incident.center[1] + iux[1] * local[0] + iuy[1] * local[1],
        ]
    };
    let to_reference_local = |point: [f64; 2]| -> [f64; 2] {
        let relative = [
            point[0] - reference.center[0],
            point[1] - reference.center[1],
        ];
        [dot2(relative, rux), dot2(relative, ruy)]
    };
    let local_a = to_reference_local(incident_world(incident_a));
    let local_b = to_reference_local(incident_world(incident_b));
    let (clipped, clipped_count) = clip_segment_to_range(
        local_a,
        local_b,
        side_axis,
        -reference_half[side_axis],
        reference_half[side_axis],
    );
    let mut points = [ContactPoint2 {
        position: [0.0; 2],
        penetration: 0.0,
    }; 2];
    let mut count = 0usize;
    for &local in clipped.iter().take(clipped_count) {
        let penetration = reference_half[k] - s * local[k];
        if !penetration.is_finite() || penetration < -tolerance {
            continue;
        }
        let on_incident = [
            reference.center[0] + rux[0] * local[0] + ruy[0] * local[1],
            reference.center[1] + rux[1] * local[0] + ruy[1] * local[1],
        ];
        let on_reference = [
            on_incident[0] + reference_normal[0] * penetration,
            on_incident[1] + reference_normal[1] * penetration,
        ];
        let position = [
            0.5 * (on_incident[0] + on_reference[0]),
            0.5 * (on_incident[1] + on_reference[1]),
        ];
        if !finite2(position) || count >= 2 {
            continue;
        }
        points[count] = ContactPoint2 {
            position,
            penetration,
        };
        count += 1;
    }
    if count == 0 {
        return None;
    }
    if count == 2 {
        let extent = reference_half
            .iter()
            .chain(incident_half.iter())
            .fold(0.0_f64, |best, value| best.max(*value));
        let merge = 1e-9 * extent;
        let delta = [
            points[0].position[0] - points[1].position[0],
            points[0].position[1] - points[1].position[1],
        ];
        if dot2(delta, delta) <= merge * merge {
            count = 1;
        }
    }
    if count == 2 {
        let tangent = [-normal[1], normal[0]];
        if dot2(points[1].position, tangent) < dot2(points[0].position, tangent) {
            points.swap(0, 1);
        }
    }
    Some(ContactManifold2 {
        normal,
        points,
        count,
    })
}

/// Exact SAT manifold when the boxes overlap or touch within the size-relative
/// tolerance.
#[must_use]
pub fn sat_manifold(a: Obb2, b: Obb2) -> Option<ContactManifold2> {
    if !a.valid() || !b.valid() {
        return None;
    }
    sat_manifold_with_tolerance(a, b, pair_tolerance_2d(a, b))
}

/// Closest point on an oriented box to a world-space point.
#[must_use]
pub fn closest_point_on_obb(point: [f64; 2], obb: Obb2) -> [f64; 2] {
    let (ux, uy) = obb.axes();
    let relative = [point[0] - obb.center[0], point[1] - obb.center[1]];
    let local_x = dot2(relative, ux).clamp(-obb.half_extents[0], obb.half_extents[0]);
    let local_y = dot2(relative, uy).clamp(-obb.half_extents[1], obb.half_extents[1]);
    [
        obb.center[0] + ux[0] * local_x + uy[0] * local_y,
        obb.center[1] + ux[1] * local_x + uy[1] * local_y,
    ]
}

/// Euclidean distance from a point to an oriented box; zero inside.
#[must_use]
pub fn point_obb_distance_2d(point: [f64; 2], obb: Obb2) -> f64 {
    if !finite2(point) || !obb.valid() {
        return f64::INFINITY;
    }
    let closest = closest_point_on_obb(point, obb);
    libm::hypot(point[0] - closest[0], point[1] - closest[1])
}

fn point_segment_distance(point: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let edge = [b[0] - a[0], b[1] - a[1]];
    let length_squared = dot2(edge, edge);
    let t = if length_squared > 0.0 {
        (dot2([point[0] - a[0], point[1] - a[1]], edge) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let closest = [a[0] + edge[0] * t, a[1] + edge[1] * t];
    libm::hypot(point[0] - closest[0], point[1] - closest[1])
}

/// Euclidean distance between an axis-aligned query box and an oriented box;
/// zero when they overlap or touch.
#[must_use]
pub fn aabb_obb_distance_2d(
    a_center: [f64; 2],
    a_half: [f64; 2],
    b_center: [f64; 2],
    b_half: [f64; 2],
    b_angle: f64,
) -> f64 {
    let a = Obb2::new(a_center, a_half, 0.0);
    let b = Obb2::new(b_center, b_half, b_angle);
    if !a.valid() || !b.valid() {
        return f64::INFINITY;
    }
    if sat_best_axis(a, b).overlap >= 0.0 {
        return 0.0;
    }
    let a_vertices = a.vertices();
    let b_vertices = b.vertices();
    let mut best = f64::INFINITY;
    for point in a_vertices {
        for edge in 0..4 {
            best = best.min(point_segment_distance(
                point,
                b_vertices[edge],
                b_vertices[(edge + 1) % 4],
            ));
        }
    }
    for point in b_vertices {
        for edge in 0..4 {
            best = best.min(point_segment_distance(
                point,
                a_vertices[edge],
                a_vertices[(edge + 1) % 4],
            ));
        }
    }
    if best.is_finite() {
        best
    } else {
        f64::INFINITY
    }
}

/// Ray against an oriented box. Direction must be unit length; returns the
/// entry distance and the outward face normal. A ray that starts inside returns
/// the exit distance with the outward exit face normal.
#[must_use]
pub fn ray_obb_2d(
    origin: [f64; 2],
    direction: [f64; 2],
    center: [f64; 2],
    half_extents: [f64; 2],
    angle: f64,
) -> Option<(f64, [f64; 2])> {
    let obb = Obb2::new(center, half_extents, angle);
    if !obb.valid() || !finite2(origin) || !finite2(direction) {
        return None;
    }
    let (ux, uy) = obb.axes();
    let relative = [origin[0] - center[0], origin[1] - center[1]];
    let local_origin = [dot2(relative, ux), dot2(relative, uy)];
    let local_direction = [dot2(direction, ux), dot2(direction, uy)];
    let mut enter = f64::NEG_INFINITY;
    let mut exit = f64::INFINITY;
    let mut enter_axis = 0usize;
    let mut enter_sign = 1.0_f64;
    let mut exit_axis = 0usize;
    let mut exit_sign = 1.0_f64;
    for axis in 0..2 {
        let half = half_extents[axis];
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
    let axis_vector = if local_axis == 0 { ux } else { uy };
    Some((
        time,
        [axis_vector[0] * local_sign, axis_vector[1] * local_sign],
    ))
}

/// Exact swept SAT for two boxes translating at fixed orientations.
///
/// Returns the earliest entry time in `(0, max_time]` and the unit normal from
/// the first box toward the second box at entry. Pairs that already overlap at
/// `t = 0` return `None` (the discrete/contact path handles them).
#[must_use]
pub fn swept_sat_entry(
    a: Obb2,
    a_velocity: [f64; 2],
    b: Obb2,
    b_velocity: [f64; 2],
    max_time: f64,
) -> Option<(f64, [f64; 2])> {
    if !a.valid()
        || !b.valid()
        || !finite2(a_velocity)
        || !finite2(b_velocity)
        || !max_time.is_finite()
        || max_time <= 0.0
    {
        return None;
    }
    let a_axes = a.axes();
    let b_axes = b.axes();
    let start = [b.center[0] - a.center[0], b.center[1] - a.center[1]];
    let relative_velocity = [a_velocity[0] - b_velocity[0], a_velocity[1] - b_velocity[1]];
    let mut enter = 0.0_f64;
    let mut exit = max_time;
    let mut hit: Option<([f64; 2], f64, f64)> = None;
    for u in [a_axes.0, a_axes.1, b_axes.0, b_axes.1] {
        let offset = dot2(start, u);
        let speed = dot2(relative_velocity, u);
        let radius = project_radius(a, a_axes, u) + project_radius(b, b_axes, u);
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
            hit = Some((u, offset, speed));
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
    let (u, offset, speed) = hit?;
    let projection = offset - speed * enter;
    let sign = if projection >= 0.0 { 1.0 } else { -1.0 };
    Some((enter, [u[0] * sign, u[1] * sign]))
}

/// Upper bound on the rate at which a rotating box's projection radius on a
/// fixed axis `u` can grow over `horizon` seconds.
///
/// `r(theta) = hx*|cos(theta - phi)| + hy*|sin(theta - phi)|` has a derivative
/// that is monotonic inside each quadrant, so the maximum over an interval is
/// attained at an endpoint or one-sided at a quadrant crossing (`+-max(hx,hy)`).
pub(super) fn rotation_closing_bound(
    half_extents: [f64; 2],
    angle: f64,
    omega: f64,
    axis: [f64; 2],
    horizon: f64,
) -> f64 {
    if omega == 0.0 || horizon <= 0.0 {
        return 0.0;
    }
    let phi = libm::atan2(axis[1], axis[0]);
    let start = angle - phi;
    let end = start + omega * horizon;
    let (low, high) = if start <= end {
        (start, end)
    } else {
        (end, start)
    };
    let derivative = |delta: f64| -> f64 {
        let (sin, cos) = libm::sincos(delta);
        let sign_cos = if cos >= 0.0 { 1.0 } else { -1.0 };
        let sign_sin = if sin >= 0.0 { 1.0 } else { -1.0 };
        -half_extents[0] * sin * sign_cos + half_extents[1] * cos * sign_sin
    };
    let mut max_derivative = derivative(start).max(derivative(end));
    let mut min_derivative = derivative(start).min(derivative(end));
    let quarter = std::f64::consts::FRAC_PI_2;
    let first_crossing = (low / quarter).ceil();
    let last_crossing = (high / quarter).floor();
    if first_crossing.is_finite() && last_crossing.is_finite() && first_crossing <= last_crossing {
        let cap = half_extents[0].max(half_extents[1]);
        max_derivative = max_derivative.max(cap);
        min_derivative = min_derivative.min(-cap);
    }
    if omega >= 0.0 {
        omega * max_derivative
    } else {
        omega * min_derivative
    }
}

/// Derivative `r'(delta)` of `hx*|cos(delta)| + hy*|sin(delta)|` inside one
/// quadrant. The derivative decreases monotonically from the quadrant start
/// value to the quadrant end value.
fn projection_radius_derivative(delta: f64, half_extents: [f64; 2]) -> f64 {
    let (sin, cos) = libm::sincos(delta);
    let sign_cos = if cos >= 0.0 { 1.0 } else { -1.0 };
    let sign_sin = if sin >= 0.0 { 1.0 } else { -1.0 };
    -half_extents[0] * sin * sign_cos + half_extents[1] * cos * sign_sin
}

/// `(start, end)` values of `r'` on quadrant `q = floor(delta / pi/2)`.
fn quadrant_derivative_bounds(q: i64, half_extents: [f64; 2]) -> (f64, f64) {
    if q.rem_euclid(2) == 0 {
        (half_extents[1], -half_extents[0])
    } else {
        (half_extents[0], -half_extents[1])
    }
}

/// Maximum and minimum of `r'` on `[low, high]`, which must lie inside one
/// quadrant (a single axis crossing is allowed at either endpoint).
fn derivative_range(low: f64, high: f64, half_extents: [f64; 2]) -> (f64, f64) {
    let quarter = std::f64::consts::FRAC_PI_2;
    let q = (0.5 * (low + high) / quarter).floor() as i64;
    let (start, end) = quadrant_derivative_bounds(q, half_extents);
    let boundary_tolerance = 1e-9;
    let left = if (low - q as f64 * quarter).abs() < boundary_tolerance {
        start
    } else {
        projection_radius_derivative(low, half_extents)
    };
    let right = if (high - (q as f64 + 1.0) * quarter).abs() < boundary_tolerance {
        end
    } else {
        projection_radius_derivative(high, half_extents)
    };
    (left, right)
}

const MAX_AXIS_CROSSINGS: usize = 32;

/// Appends the times in `(0, horizon)` where `angle + omega*t - phi` crosses a
/// multiple of `pi/2`. Returns `false` when the sweep crosses too many
/// quadrants and the caller should use the coarse bound instead.
fn push_quadrant_crossings(
    angle: f64,
    omega: f64,
    phi: f64,
    horizon: f64,
    out: &mut Vec<f64>,
) -> bool {
    if omega == 0.0 {
        return true;
    }
    let start = angle - phi;
    let end = start + omega * horizon;
    let (low, high) = if start <= end {
        (start, end)
    } else {
        (end, start)
    };
    let quarter = std::f64::consts::FRAC_PI_2;
    let first = (low / quarter).ceil();
    let last = (high / quarter).floor();
    if !first.is_finite() || !last.is_finite() {
        return false;
    }
    if last - first + 1.0 > MAX_AXIS_CROSSINGS as f64 {
        return false;
    }
    let mut k = first;
    while k <= last {
        let delta = k * quarter;
        let time = (delta - start) / omega;
        if time > 0.0 && time < horizon {
            out.push(time);
        }
        k += 1.0;
    }
    true
}

/// Closing-rate contribution of one rotating box's projection radius on a fixed
/// axis during `[start, end]`, assuming the interval stays inside one quadrant.
fn segment_rotation_closing(
    half_extents: [f64; 2],
    angle: f64,
    omega: f64,
    phi: f64,
    start: f64,
    end: f64,
) -> f64 {
    if omega == 0.0 {
        return 0.0;
    }
    let delta_start = angle - phi + omega * start;
    let delta_end = angle - phi + omega * end;
    let (low, high) = if delta_start <= delta_end {
        (delta_start, delta_end)
    } else {
        (delta_end, delta_start)
    };
    let (left, right) = derivative_range(low, high, half_extents);
    if omega >= 0.0 {
        omega * left
    } else {
        omega * right
    }
}

/// Earliest time in `(0, horizon]` at which the per-axis gap
/// `|offset - speed*t| - r_a(t) - r_b(t)` can reach zero, or `None` when the
/// gap stays positive for the whole horizon.
#[allow(clippy::too_many_arguments)]
fn axis_contact_time(
    offset: f64,
    speed: f64,
    a: Obb2,
    a_omega: f64,
    b: Obb2,
    b_omega: f64,
    axis: [f64; 2],
    gap: f64,
    horizon: f64,
) -> Option<f64> {
    let sign = if offset >= 0.0 { 1.0 } else { -1.0 };
    let linear_closing = (sign * speed).max(0.0);
    let phi = libm::atan2(axis[1], axis[0]);
    let mut crossings = Vec::new();
    let coarse = !push_quadrant_crossings(a.angle, a_omega, phi, horizon, &mut crossings)
        || !push_quadrant_crossings(b.angle, b_omega, phi, horizon, &mut crossings);
    if coarse {
        let closing = linear_closing
            + rotation_closing_bound(a.half_extents, a.angle, a_omega, axis, horizon)
            + rotation_closing_bound(b.half_extents, b.angle, b_omega, axis, horizon);
        if closing <= 0.0 {
            return None;
        }
        let time = gap / closing;
        return (time > 0.0 && time <= horizon).then_some(time);
    }
    crossings.sort_by(f64::total_cmp);
    let mut boundaries = Vec::with_capacity(crossings.len() + 2);
    boundaries.push(0.0);
    let mut last = 0.0;
    for time in crossings {
        if time > last + 1e-12 * horizon {
            boundaries.push(time);
            last = time;
        }
    }
    boundaries.push(horizon);
    let mut remaining_gap = gap;
    for pair in boundaries.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        let closing = linear_closing
            + segment_rotation_closing(a.half_extents, a.angle, a_omega, phi, start, end)
            + segment_rotation_closing(b.half_extents, b.angle, b_omega, phi, start, end);
        if closing <= 0.0 {
            continue;
        }
        let decrease = closing * (end - start);
        if remaining_gap <= decrease {
            let time = start + remaining_gap / closing;
            return (time > 0.0 && time <= horizon).then_some(time);
        }
        remaining_gap -= decrease;
    }
    None
}

/// Conservative swept entry using fixed current orientations and an
/// interval-valid angular closing bound. Exact when both angular velocities are
/// zero.
pub(super) fn swept_entry(
    a: Obb2,
    a_velocity: [f64; 2],
    a_omega: f64,
    b: Obb2,
    b_velocity: [f64; 2],
    b_omega: f64,
    max_time: f64,
) -> Option<(f64, [f64; 2])> {
    if a_omega == 0.0 && b_omega == 0.0 {
        return swept_sat_entry(a, a_velocity, b, b_velocity, max_time);
    }
    if !a.valid() || !b.valid() || !max_time.is_finite() || max_time <= 0.0 {
        return None;
    }
    let a_axes = a.axes();
    let b_axes = b.axes();
    let start = [b.center[0] - a.center[0], b.center[1] - a.center[1]];
    let relative_velocity = [a_velocity[0] - b_velocity[0], a_velocity[1] - b_velocity[1]];
    let mut enter = 0.0_f64;
    let mut hit: Option<([f64; 2], f64, f64)> = None;
    let mut any_positive = false;
    for u in [a_axes.0, a_axes.1, b_axes.0, b_axes.1] {
        let offset = dot2(start, u);
        let speed = dot2(relative_velocity, u);
        let radius = project_radius(a, a_axes, u) + project_radius(b, b_axes, u);
        let gap = offset.abs() - radius;
        if gap <= 0.0 {
            continue;
        }
        any_positive = true;
        // A fixed axis is always a valid separating witness, so bounding the
        // gap on these four axes is sound even while the boxes rotate.
        let time = axis_contact_time(offset, speed, a, a_omega, b, b_omega, u, gap, max_time)?;
        if time > enter {
            enter = time;
            hit = Some((u, offset, speed));
        }
    }
    if !any_positive {
        return None;
    }
    let (u, offset, speed) = hit?;
    if enter <= 0.0 || enter > max_time {
        return None;
    }
    let projection = offset - speed * enter;
    let sign = if projection >= 0.0 { 1.0 } else { -1.0 };
    Some((enter, [u[0] * sign, u[1] * sign]))
}

/// Sweeps an axis-aligned query box against an oriented target box and returns
/// `(fraction, normal, point)`.
///
/// `fraction` is in `0..=1`; `normal` is the unit outward target normal pointing
/// toward the moving box; `point` is the closest point of the target box to the
/// moving centre at impact. `tolerance` widens the contact band (initial
/// contact, tolerance-band graze and end contact within tolerance).
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn sweep_box_against_obb(
    center: [f64; 2],
    half_extents: [f64; 2],
    displacement: [f64; 2],
    target_center: [f64; 2],
    target_half: [f64; 2],
    target_angle: f64,
    tolerance: f64,
) -> Option<(f64, [f64; 2], [f64; 2])> {
    let target = Obb2::new(target_center, target_half, target_angle);
    let moving = Obb2::new(center, half_extents, 0.0);
    if !target.valid()
        || !moving.valid()
        || !finite2(displacement)
        || !tolerance.is_finite()
        || tolerance < 0.0
    {
        return None;
    }
    let tolerance = tolerance.max(0.0);
    let initial = sat_best_axis(moving, target);
    if initial.gap() <= tolerance {
        let normal = [-initial.normal[0], -initial.normal[1]];
        let point = closest_point_on_obb(center, target);
        return Some((0.0, normal, point));
    }
    if displacement[0] == 0.0 && displacement[1] == 0.0 {
        return None;
    }
    let (tux, tuy) = target.axes();
    let axes = [[1.0, 0.0], [0.0, 1.0], tux, tuy];
    let run = |extra: f64| -> Option<f64> {
        let mut enter = 0.0_f64;
        let mut exit = 1.0_f64;
        for u in axes {
            let offset = dot2(
                [target.center[0] - center[0], target.center[1] - center[1]],
                u,
            );
            let speed = dot2(displacement, u);
            let moving_radius = half_extents[0] * u[0].abs() + half_extents[1] * u[1].abs();
            let target_radius =
                target_half[0] * dot2(u, tux).abs() + target_half[1] * dot2(u, tuy).abs();
            let radius = moving_radius + target_radius + extra;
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
    };
    let fraction = run(0.0).or_else(|| run(tolerance))?;
    let impact_center = [
        center[0] + displacement[0] * fraction,
        center[1] + displacement[1] * fraction,
    ];
    let impact = Obb2::new(impact_center, half_extents, 0.0);
    let best = sat_best_axis(impact, target);
    let normal = [-best.normal[0], -best.normal[1]];
    let point = closest_point_on_obb(impact_center, target);
    Some((fraction, normal, point))
}

fn raycast_rounded_box_local(
    origin: [f64; 2],
    direction: [f64; 2],
    half: [f64; 2],
    radius: f64,
    max_distance: f64,
) -> Option<f64> {
    let (time, _) = crate::linear_3d::raycast_rounded_box(
        [origin[0], origin[1], 0.0],
        [direction[0], direction[1], 0.0],
        [0.0, 0.0, 0.0],
        [half[0], half[1], 1.0],
        radius,
        max_distance,
    )?;
    (time.is_finite() && time >= 0.0).then_some(time)
}

/// Sweeps a query circle against an oriented target box and returns
/// `(fraction, normal, point)`.
///
/// Semantics match [`sweep_box_against_obb`]; the moving shape is a circle of
/// radius `radius` centred at `center`.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn sweep_circle_against_obb(
    center: [f64; 2],
    radius: f64,
    displacement: [f64; 2],
    target_center: [f64; 2],
    target_half: [f64; 2],
    target_angle: f64,
    tolerance: f64,
) -> Option<(f64, [f64; 2], [f64; 2])> {
    let target = Obb2::new(target_center, target_half, target_angle);
    if !target.valid()
        || !finite2(center)
        || !finite2(displacement)
        || !radius.is_finite()
        || radius <= 0.0
        || !tolerance.is_finite()
        || tolerance < 0.0
    {
        return None;
    }
    let tolerance = tolerance.max(0.0);
    let (ux, uy) = target.axes();
    let to_local = |point: [f64; 2]| -> [f64; 2] {
        let relative = [point[0] - target.center[0], point[1] - target.center[1]];
        [dot2(relative, ux), dot2(relative, uy)]
    };
    let vector_to_local = |vector: [f64; 2]| -> [f64; 2] { [dot2(vector, ux), dot2(vector, uy)] };
    let vector_to_world = |vector: [f64; 2]| -> [f64; 2] {
        [
            ux[0] * vector[0] + uy[0] * vector[1],
            ux[1] * vector[0] + uy[1] * vector[1],
        ]
    };
    let closest_local = |point: [f64; 2]| -> [f64; 2] {
        [
            point[0].clamp(-target_half[0], target_half[0]),
            point[1].clamp(-target_half[1], target_half[1]),
        ]
    };
    let local_normal = |point: [f64; 2]| -> [f64; 2] {
        let closest = closest_local(point);
        let radial = [point[0] - closest[0], point[1] - closest[1]];
        if let Some(normal) = normalize2(radial) {
            return normal;
        }
        let face_x = target_half[0] - point[0].abs();
        let face_y = target_half[1] - point[1].abs();
        if face_x <= face_y {
            [if point[0] >= 0.0 { 1.0 } else { -1.0 }, 0.0]
        } else {
            [0.0, if point[1] >= 0.0 { 1.0 } else { -1.0 }]
        }
    };
    let world_point = |point: [f64; 2]| -> [f64; 2] {
        let closest = closest_local(point);
        [
            target.center[0] + ux[0] * closest[0] + uy[0] * closest[1],
            target.center[1] + ux[1] * closest[0] + uy[1] * closest[1],
        ]
    };
    let local_center = to_local(center);
    let closest = closest_local(local_center);
    let initial_distance = libm::hypot(local_center[0] - closest[0], local_center[1] - closest[1]);
    if initial_distance <= radius + tolerance {
        let normal = vector_to_world(local_normal(local_center));
        return Some((0.0, normal, world_point(local_center)));
    }
    let local_displacement = vector_to_local(displacement);
    let length = libm::hypot(local_displacement[0], local_displacement[1]);
    if !length.is_finite() || length <= 0.0 {
        return None;
    }
    let direction = [
        local_displacement[0] / length,
        local_displacement[1] / length,
    ];
    let time = raycast_rounded_box_local(local_center, direction, target_half, radius, length)
        .or_else(|| {
            raycast_rounded_box_local(
                local_center,
                direction,
                target_half,
                radius + tolerance,
                length,
            )
        })?;
    let fraction = (time / length).clamp(0.0, 1.0);
    let impact_local = [
        local_center[0] + local_displacement[0] * fraction,
        local_center[1] + local_displacement[1] * fraction,
    ];
    let normal = vector_to_world(local_normal(impact_local));
    Some((fraction, normal, world_point(impact_local)))
}
