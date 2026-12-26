//! Contact manifolds and closest-approach helpers for capsules against
//! capsules, spheres and oriented or axis-aligned boxes.
//!
//! Capsule-OBB contact is computed in the box frame by an exact piecewise
//! quadratic minimization of the segment-to-box distance; points within the
//! contact band `distance <= radius + tolerance` form a minimizing interval
//! whose ends become a two-point manifold when their normals agree.
use super::primitive::*;
use super::{
    CONTACT_TOLERANCE_FACTOR, add3, cross3, dot3, finite3, neg3, norm3, normalize3, scale3, sub3,
    tie_break_normal,
};
use crate::rigid_3d::StaticBox3D;

/// Tolerance for accepting a core segment / box touch as distance zero.
const TOUCH_DISTANCE: f64 = 1e-12;

fn point_aabb_local(point: [f64; 3], half: [f64; 3]) -> [f64; 3] {
    [
        point[0].clamp(-half[0], half[0]),
        point[1].clamp(-half[1], half[1]),
        point[2].clamp(-half[2], half[2]),
    ]
}

fn point_aabb_dist2_local(point: [f64; 3], half: [f64; 3]) -> f64 {
    let clamped = point_aabb_local(point, half);
    let delta = sub3(point, clamped);
    dot3(delta, delta)
}

#[derive(Clone, Copy, Debug)]
struct LocalSegmentAabb {
    distance: f64,
    point: [f64; 3],
    closest: [f64; 3],
    t_best: f64,
    /// Per-interval piecewise-quadratic coefficients `(a, b, c)` for
    /// `f(t) = a t^2 + 2 b t + c` on `[lo, hi]`.
    pieces: [([f64; 3], f64, f64); 8],
    piece_count: usize,
    /// Outward face normal and depth to the face when the core touches/crosses
    /// the box.
    touching: Option<([f64; 3], f64)>,
}

impl LocalSegmentAabb {
    /// Interval of segment parameters where the squared distance to the box is
    /// at most `threshold`, clamped to `[0, 1]`. The set is an interval because
    /// the distance is convex along the segment.
    fn interval_below(&self, threshold: f64) -> (f64, f64) {
        let mut low = f64::INFINITY;
        let mut high = f64::NEG_INFINITY;
        for &([quadratic_a, quadratic_b, quadratic_c], piece_lo, piece_hi) in
            &self.pieces[..self.piece_count]
        {
            let mut qualifying_lo = f64::INFINITY;
            let mut qualifying_hi = f64::NEG_INFINITY;
            if quadratic_a <= 1e-18 {
                if quadratic_c <= threshold {
                    qualifying_lo = piece_lo;
                    qualifying_hi = piece_hi;
                }
            } else {
                let discriminant =
                    quadratic_b * quadratic_b - quadratic_a * (quadratic_c - threshold);
                if discriminant >= 0.0 {
                    let root = discriminant.sqrt();
                    let first = (-quadratic_b - root) / quadratic_a;
                    let second = (-quadratic_b + root) / quadratic_a;
                    let left = piece_lo.max(first);
                    let right = piece_hi.min(second);
                    if left <= right + 1e-15 {
                        qualifying_lo = left.max(piece_lo);
                        qualifying_hi = right.min(piece_hi);
                    }
                }
            }
            if qualifying_lo <= qualifying_hi {
                low = low.min(qualifying_lo);
                high = high.max(qualifying_hi);
            }
        }
        if low <= high {
            (low.clamp(0.0, 1.0), high.clamp(0.0, 1.0))
        } else {
            (self.t_best, self.t_best)
        }
    }
}

/// Exact closest approach between a local segment and an axis-aligned box
/// centred at the origin.
///
/// The squared point-to-box distance is convex and piecewise quadratic along
/// the segment; splitting at the at most six face-plane crossings and solving
/// each interval's quadratic gives the exact minimum, the earliest minimizing
/// parameter and the (possibly flat) minimizing interval used for two-point
/// capsule-box manifolds.
#[allow(clippy::too_many_lines)]
fn segment_aabb_local(start: [f64; 3], end: [f64; 3], half: [f64; 3]) -> LocalSegmentAabb {
    let direction = sub3(end, start);
    let mut breaks = [0.0_f64; 8];
    let mut break_count = 0usize;
    breaks[break_count] = 0.0;
    break_count += 1;
    breaks[break_count] = 1.0;
    break_count += 1;
    for axis in 0..3 {
        if direction[axis] != 0.0 {
            for bound in [-half[axis], half[axis]] {
                let t = (bound - start[axis]) / direction[axis];
                if t.is_finite() && t > 0.0 && t < 1.0 {
                    breaks[break_count] = t;
                    break_count += 1;
                }
            }
        }
    }
    breaks[..break_count].sort_by(f64::total_cmp);
    let mut unique = [0.0_f64; 8];
    let mut unique_count = 0usize;
    for &value in &breaks[..break_count] {
        if unique_count == 0 || value > unique[unique_count - 1] + 1e-15 {
            unique[unique_count] = value;
            unique_count += 1;
        }
    }
    let eval = |t: f64| -> [f64; 3] { add3(start, scale3(direction, t)) };
    let mut best_t = unique[0];
    let mut best_squared = point_aabb_dist2_local(eval(best_t), half);
    for &t in &unique[..unique_count] {
        let squared = point_aabb_dist2_local(eval(t), half);
        if squared < best_squared {
            best_squared = squared;
            best_t = t;
        }
    }
    let mut pieces: [([f64; 3], f64, f64); 8] = [([0.0; 3], 0.0, 0.0); 8];
    let mut piece_count = 0usize;
    for interval in 0..unique_count.saturating_sub(1) {
        let lo = unique[interval];
        let hi = unique[interval + 1];
        if hi <= lo {
            continue;
        }
        let mid = 0.5 * (lo + hi);
        let mut quadratic_a = 0.0;
        let mut quadratic_b = 0.0;
        let mut quadratic_c = 0.0;
        for axis in 0..3 {
            let value = start[axis] + direction[axis] * mid;
            if value > half[axis] {
                let alpha = start[axis] - half[axis];
                quadratic_a += direction[axis] * direction[axis];
                quadratic_b += alpha * direction[axis];
                quadratic_c += alpha * alpha;
            } else if value < -half[axis] {
                let alpha = start[axis] + half[axis];
                quadratic_a += direction[axis] * direction[axis];
                quadratic_b += alpha * direction[axis];
                quadratic_c += alpha * alpha;
            }
        }
        let stationary = if quadratic_a > 1e-18 {
            (-quadratic_b / quadratic_a).clamp(lo, hi)
        } else {
            lo
        };
        for t in [stationary, hi] {
            let squared = point_aabb_dist2_local(eval(t), half);
            if squared < best_squared {
                best_squared = squared;
                best_t = t;
            }
        }
        pieces[piece_count] = ([quadratic_a, quadratic_b, quadratic_c], lo, hi);
        piece_count += 1;
    }
    let point = eval(best_t);
    let closest = point_aabb_local(point, half);
    let distance = point_aabb_dist2_local(point, half).sqrt();

    let touching = if distance <= TOUCH_DISTANCE {
        if point
            .iter()
            .enumerate()
            .all(|(axis, value)| value.abs() <= half[axis] + TOUCH_DISTANCE)
        {
            let mut best_axis = 0usize;
            let mut best_depth = f64::INFINITY;
            for (axis, &value) in point.iter().enumerate() {
                let depth = (half[axis] - value.abs()).max(0.0);
                if depth < best_depth {
                    best_depth = depth;
                    best_axis = axis;
                }
            }
            let sign = if point[best_axis] >= 0.0 { 1.0 } else { -1.0 };
            let mut outward = [0.0; 3];
            outward[best_axis] = sign;
            Some((outward, best_depth))
        } else {
            let delta = sub3(point, closest);
            let outward = normalize3(delta).unwrap_or([0.0, 1.0, 0.0]);
            Some((outward, 0.0))
        }
    } else {
        None
    };

    LocalSegmentAabb {
        distance,
        point,
        closest,
        t_best: best_t,
        pieces,
        piece_count,
        touching,
    }
}

/// Closest approach between a core segment and an oriented box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SegmentObbClosest3 {
    /// Closest point on the segment (world space).
    pub point_on_segment: [f64; 3],
    /// Closest point on the box (world space); equals the segment point when
    /// the segment touches or crosses the box.
    pub point_on_box: [f64; 3],
    /// Segment parameter of the closest point, in `[0, 1]`.
    pub segment_parameter: f64,
    pub distance: f64,
}

/// Exact closest approach between a segment and an oriented box.
///
/// Invalid inputs return `NaN` geometry.
#[must_use]
pub fn segment_obb_closest_3d(
    start: [f64; 3],
    end: [f64; 3],
    obb: OrientedBox3D,
) -> SegmentObbClosest3 {
    if !finite3(start) || !finite3(end) || !obb.valid() {
        return SegmentObbClosest3 {
            point_on_segment: [f64::NAN; 3],
            point_on_box: [f64::NAN; 3],
            segment_parameter: f64::NAN,
            distance: f64::NAN,
        };
    }
    let local_start = obb.world_to_local(start);
    let local_end = obb.world_to_local(end);
    let local = segment_aabb_local(local_start, local_end, obb.half_extents);
    let point_on_segment = obb.local_to_world(local.point);
    let point_on_box = obb.local_to_world(local.closest);
    SegmentObbClosest3 {
        point_on_segment,
        point_on_box,
        segment_parameter: local.t_best,
        distance: local.distance,
    }
}

/// One world-space contact point and its penetration depth (negative inside
/// the tolerance band).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactPoint3D {
    pub position: [f64; 3],
    pub penetration: f64,
}

impl Default for ContactPoint3D {
    fn default() -> Self {
        Self {
            position: [0.0; 3],
            penetration: 0.0,
        }
    }
}

/// Deterministic 3D contact manifold of up to two points.
///
/// `normal` is a unit vector pointing from the first shape toward the second
/// shape. Two-point manifolds are ordered along the first shape's axis or
/// segment parameter; the solver derives a deterministic world tangent frame
/// from `normal`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactManifold3D {
    pub normal: [f64; 3],
    pub points: [ContactPoint3D; 2],
    pub count: usize,
}

impl ContactManifold3D {
    fn single(normal: [f64; 3], position: [f64; 3], penetration: f64) -> Option<Self> {
        if !finite3(normal) || !finite3(position) || !penetration.is_finite() {
            return None;
        }
        let normal = normalize3(normal)?;
        Some(Self {
            normal,
            points: [
                ContactPoint3D {
                    position,
                    penetration,
                },
                ContactPoint3D::default(),
            ],
            count: 1,
        })
    }
}

fn shape_tolerance(extent: f64) -> f64 {
    CONTACT_TOLERANCE_FACTOR * extent.max(1.0)
}

/// Size-relative detection tolerance for two capsules.
#[must_use]
pub fn capsule_capsule_tolerance_3d(a: OrientedCapsule3, b: OrientedCapsule3) -> f64 {
    shape_tolerance(
        (a.half_segment + a.radius)
            .max(b.half_segment + b.radius)
            .max(1.0),
    )
}

/// Signed gap between two capsules (positive separated, negative overlapping).
#[must_use]
pub fn capsule_capsule_gap_3d(a: OrientedCapsule3, b: OrientedCapsule3) -> f64 {
    if !a.valid() || !b.valid() {
        return f64::NAN;
    }
    let (a0, a1) = a.endpoints();
    let (b0, b1) = b.endpoints();
    closest_points_segments_3d(a0, a1, b0, b1).distance - a.radius - b.radius
}

/// Contact manifold between two capsules with an explicit tolerance band.
///
/// The normal points from `a` toward `b`. Parallel overlapping core segments
/// produce up to two contact points ordered from low to high coordinate along
/// `a.axis`; intersecting/coincident cores use a deterministic canonical
/// perpendicular tie-break.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn capsule_capsule_contact_with_tolerance(
    a: OrientedCapsule3,
    b: OrientedCapsule3,
    tolerance: f64,
) -> Option<ContactManifold3D> {
    if !a.valid() || !b.valid() || !tolerance.is_finite() || tolerance < 0.0 {
        return None;
    }
    let (a0, a1) = a.endpoints();
    let (b0, b1) = b.endpoints();
    let closest = closest_points_segments_3d(a0, a1, b0, b1);
    let radius_sum = a.radius + b.radius;
    if closest.distance > radius_sum + tolerance {
        return None;
    }
    let scale = (a.half_segment + b.half_segment + radius_sum).max(1.0);
    let merge = 1e-9 * scale;
    let tie_eps = 1e-12 * scale;
    let penetration = radius_sum - closest.distance;
    if closest.distance > tie_eps {
        let normal = scale3(
            sub3(closest.point_b, closest.point_a),
            closest.distance.recip(),
        );
        let contact_point = |point_a: [f64; 3], point_b: [f64; 3], normal: [f64; 3]| -> [f64; 3] {
            add3(
                scale3(add3(point_a, point_b), 0.5),
                scale3(normal, 0.5 * (a.radius - b.radius)),
            )
        };
        // Nearly parallel overlapping core segments: emit both ends of the
        // overlap when both lie inside the contact band with matching normals.
        // This keeps a slightly tilted capsule resting on another supported by
        // two points while it settles flat; larger tilts fall back to a single
        // point because one overlap end leaves the band.
        let parallel =
            norm3(cross3(a.axis, b.axis)) <= 0.05 && a.half_segment > 0.0 && b.half_segment > 0.0;
        if parallel {
            let direction = a.axis;
            let a0p = dot3(a0, direction);
            let a1p = dot3(a1, direction);
            let b0p = dot3(b0, direction);
            let b1p = dot3(b1, direction);
            let a_min = a0p.min(a1p);
            let a_max = a0p.max(a1p);
            let b_min = b0p.min(b1p);
            let b_max = b0p.max(b1p);
            let overlap_lo = a_min.max(b_min);
            let overlap_hi = a_max.min(b_max);
            if overlap_hi - overlap_lo > merge {
                let point_at = |coordinate: f64| -> Option<([f64; 3], [f64; 3], f64)> {
                    let ta = ((coordinate - a0p) / (a1p - a0p)).clamp(0.0, 1.0);
                    let tb = ((coordinate - b0p) / (b1p - b0p)).clamp(0.0, 1.0);
                    let pa = add3(a0, scale3(sub3(a1, a0), ta));
                    let pb = add3(b0, scale3(sub3(b1, b0), tb));
                    let delta = sub3(pb, pa);
                    let distance = norm3(delta);
                    let (normal_i, penetration_i) = if distance > tie_eps {
                        (scale3(delta, distance.recip()), radius_sum - distance)
                    } else {
                        (normal, radius_sum)
                    };
                    if penetration_i < -tolerance - 1e-9 * scale {
                        return None;
                    }
                    Some((contact_point(pa, pb, normal_i), normal_i, penetration_i))
                };
                if let (
                    Some((first, first_normal, penetration_first)),
                    Some((second, second_normal, penetration_second)),
                ) = (point_at(overlap_lo), point_at(overlap_hi))
                    && dot3(first_normal, second_normal) > 1.0 - 1e-4
                    && penetration_first.is_finite()
                    && penetration_second.is_finite()
                {
                    let normal_out = normalize3(add3(first_normal, second_normal))?;
                    return Some(ContactManifold3D {
                        normal: normal_out,
                        points: [
                            ContactPoint3D {
                                position: first,
                                penetration: penetration_first,
                            },
                            ContactPoint3D {
                                position: second,
                                penetration: penetration_second,
                            },
                        ],
                        count: 2,
                    });
                }
            }
        }
        let position = contact_point(closest.point_a, closest.point_b, normal);
        return ContactManifold3D::single(normal, position, penetration);
    }
    let axis = if a.half_segment > 0.0 {
        a.axis
    } else if b.half_segment > 0.0 {
        b.axis
    } else {
        [0.0, 1.0, 0.0]
    };
    let normal = tie_break_normal(axis, sub3(b.center, a.center));
    let base = scale3(add3(closest.point_a, closest.point_b), 0.5);
    let position = add3(base, scale3(normal, 0.5 * (a.radius - b.radius)));
    ContactManifold3D::single(normal, position, radius_sum)
}

/// Contact manifold between two capsules using the size-relative tolerance.
#[must_use]
pub fn capsule_capsule_contact(
    a: OrientedCapsule3,
    b: OrientedCapsule3,
) -> Option<ContactManifold3D> {
    capsule_capsule_contact_with_tolerance(a, b, capsule_capsule_tolerance_3d(a, b))
}

/// Contact manifold between a capsule and a static sphere (centre + radius)
/// with an explicit tolerance band.
#[must_use]
pub fn capsule_sphere_contact_with_tolerance(
    capsule: OrientedCapsule3,
    sphere_center: [f64; 3],
    sphere_radius: f64,
    tolerance: f64,
) -> Option<ContactManifold3D> {
    if !capsule.valid()
        || !finite3(sphere_center)
        || !sphere_radius.is_finite()
        || sphere_radius <= 0.0
        || !tolerance.is_finite()
        || tolerance < 0.0
    {
        return None;
    }
    let (start, end) = capsule.endpoints();
    let core = closest_point_on_segment_3d(sphere_center, start, end);
    let delta = sub3(sphere_center, core);
    let distance = norm3(delta);
    let radius_sum = capsule.radius + sphere_radius;
    if distance > radius_sum + tolerance {
        return None;
    }
    let scale = (capsule.half_segment + radius_sum).max(1.0);
    let tie_eps = 1e-12 * scale;
    let normal = if distance > tie_eps {
        scale3(delta, distance.recip())
    } else {
        tie_break_normal(capsule.axis, sub3(sphere_center, capsule.center))
    };
    let penetration = radius_sum - distance;
    let position = add3(
        scale3(add3(core, sphere_center), 0.5),
        scale3(normal, 0.5 * (capsule.radius - sphere_radius)),
    );
    ContactManifold3D::single(normal, position, penetration)
}

/// Contact manifold between a capsule and a static sphere using the
/// size-relative tolerance.
#[must_use]
pub fn capsule_sphere_contact(
    capsule: OrientedCapsule3,
    sphere_center: [f64; 3],
    sphere_radius: f64,
) -> Option<ContactManifold3D> {
    let extent = (capsule.half_segment + capsule.radius).max(sphere_radius);
    capsule_sphere_contact_with_tolerance(
        capsule,
        sphere_center,
        sphere_radius,
        shape_tolerance(extent),
    )
}

/// Contact manifold between a capsule and an oriented box with an explicit
/// tolerance band.
///
/// The normal points from the capsule toward the box. When the core segment is
/// outside the box, the normal points from the closest core point toward the
/// box and penetration is `radius - distance`; two points are emitted at the
/// ends of a flat minimizing interval (for example a capsule lying along a box
/// face). When the core touches or crosses the box, the capsule is pushed out
/// through the nearest box face with penetration `radius + depth` and a single
/// contact point on that face.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn capsule_obb_contact_with_tolerance(
    capsule: OrientedCapsule3,
    obb: OrientedBox3D,
    tolerance: f64,
) -> Option<ContactManifold3D> {
    if !capsule.valid() || !obb.valid() || !tolerance.is_finite() || tolerance < 0.0 {
        return None;
    }
    let axes = obb.axes();
    let to_local = |point: [f64; 3]| -> [f64; 3] {
        let relative = sub3(point, obb.center);
        [
            dot3(relative, axes[0]),
            dot3(relative, axes[1]),
            dot3(relative, axes[2]),
        ]
    };
    let to_world_vec = |local: [f64; 3]| -> [f64; 3] {
        [
            axes[0][0] * local[0] + axes[1][0] * local[1] + axes[2][0] * local[2],
            axes[0][1] * local[0] + axes[1][1] * local[1] + axes[2][1] * local[2],
            axes[0][2] * local[0] + axes[1][2] * local[1] + axes[2][2] * local[2],
        ]
    };
    let to_world_point = |local: [f64; 3]| -> [f64; 3] { add3(obb.center, to_world_vec(local)) };
    let (start, end) = capsule.endpoints();
    let local_start = to_local(start);
    let local_end = to_local(end);
    let local = segment_aabb_local(local_start, local_end, obb.half_extents);
    if local.distance > capsule.radius + tolerance {
        return None;
    }
    let half_max = obb.half_extents[0]
        .max(obb.half_extents[1])
        .max(obb.half_extents[2]);
    let extent = capsule
        .half_segment
        .max(capsule.radius)
        .max(half_max)
        .max(1.0);
    let merge = 1e-9 * extent;

    if local.distance <= TOUCH_DISTANCE {
        let (outward, depth) = local.touching.unwrap_or(([0.0, 1.0, 0.0], 0.0));
        let normal = to_world_vec(neg3(outward));
        let face_local = add3(local.point, scale3(outward, depth));
        let position = to_world_point(face_local);
        let penetration = capsule.radius + depth;
        return ContactManifold3D::single(normal, position, penetration);
    }

    let local_point =
        |t: f64| -> [f64; 3] { add3(local_start, scale3(sub3(local_end, local_start), t)) };
    let point_at = |t: f64| -> Option<(ContactPoint3D, [f64; 3])> {
        let point = local_point(t);
        let closest = point_aabb_local(point, obb.half_extents);
        let delta = sub3(closest, point);
        let distance = norm3(delta);
        if distance <= TOUCH_DISTANCE {
            return None;
        }
        let normal_local = scale3(delta, distance.recip());
        let penetration = capsule.radius - distance;
        if penetration < -tolerance - 1e-12 * extent {
            return None;
        }
        let contact_local = add3(
            scale3(add3(point, closest), 0.5),
            scale3(normal_local, 0.5 * capsule.radius),
        );
        let position = to_world_point(contact_local);
        let normal = normalize3(to_world_vec(normal_local))?;
        if !finite3(position) || !penetration.is_finite() {
            return None;
        }
        Some((
            ContactPoint3D {
                position,
                penetration,
            },
            normal,
        ))
    };

    // Two-point manifold. First prefer the exact flat minimizing interval (a
    // capsule lying along a box face, possibly extending past the box edges);
    // otherwise take the closest core point plus the far end of the contact
    // band `distance <= radius + tolerance`, which keeps a slightly tilted
    // capsule supported by two points while it settles flat. Points are ordered
    // by increasing segment parameter and only emitted when the normals agree.
    let segment_length = norm3(sub3(local_end, local_start));
    let flat_squared = local.distance * local.distance;
    let flat_threshold = flat_squared + 1e-14 * (flat_squared + 1.0);
    let (flat_lo, flat_hi) = local.interval_below(flat_threshold);
    let band_radius = capsule.radius + tolerance;
    let band_threshold = band_radius * band_radius * (1.0 + 1e-12);
    let (band_lo, band_hi) = local.interval_below(band_threshold);
    let (first_t, second_t) = if (flat_hi - flat_lo) * segment_length > merge {
        (flat_lo, flat_hi)
    } else {
        let far_t = if local.t_best - band_lo >= band_hi - local.t_best {
            band_lo
        } else {
            band_hi
        };
        if local.t_best <= far_t {
            (local.t_best, far_t)
        } else {
            (far_t, local.t_best)
        }
    };
    if (second_t - first_t) * segment_length > merge
        && let (Some((first, first_normal)), Some((second, second_normal))) =
            (point_at(first_t), point_at(second_t))
        && dot3(first_normal, second_normal) > 1.0 - 1e-4
        && let Some(normal) = normalize3(add3(first_normal, second_normal))
    {
        return Some(ContactManifold3D {
            normal,
            points: [first, second],
            count: 2,
        });
    }

    let (point, normal) = point_at(local.t_best)?;
    Some(ContactManifold3D {
        normal,
        points: [point, ContactPoint3D::default()],
        count: 1,
    })
}

/// Contact manifold between a capsule and an oriented box using the
/// size-relative tolerance.
#[must_use]
pub fn capsule_obb_contact(
    capsule: OrientedCapsule3,
    obb: OrientedBox3D,
) -> Option<ContactManifold3D> {
    let extent = (capsule.half_segment + capsule.radius)
        .max(obb.half_extents[0])
        .max(obb.half_extents[1])
        .max(obb.half_extents[2]);
    capsule_obb_contact_with_tolerance(capsule, obb, shape_tolerance(extent))
}

/// Contact manifold between a capsule and an axis-aligned static box with an
/// explicit tolerance band.
#[must_use]
pub fn capsule_box_contact_with_tolerance(
    capsule: OrientedCapsule3,
    center: [f64; 3],
    half_extents: [f64; 3],
    tolerance: f64,
) -> Option<ContactManifold3D> {
    if !finite3(center)
        || !half_extents
            .iter()
            .all(|value| value.is_finite() && *value > 0.0)
    {
        return None;
    }
    let obb = OrientedBox3D {
        center,
        half_extents,
        orientation: [0.0, 0.0, 0.0, 1.0],
    };
    capsule_obb_contact_with_tolerance(capsule, obb, tolerance)
}

/// Contact manifold between a capsule and an axis-aligned static box using the
/// size-relative tolerance.
#[must_use]
pub fn capsule_box_contact(
    capsule: OrientedCapsule3,
    center: [f64; 3],
    half_extents: [f64; 3],
) -> Option<ContactManifold3D> {
    let extent = (capsule.half_segment + capsule.radius)
        .max(half_extents[0])
        .max(half_extents[1])
        .max(half_extents[2]);
    capsule_box_contact_with_tolerance(capsule, center, half_extents, shape_tolerance(extent))
}

/// Contact manifold between a capsule and a static [`StaticBox3D`].
#[must_use]
pub fn capsule_static_box_contact(
    capsule: OrientedCapsule3,
    fixed: &StaticBox3D,
) -> Option<ContactManifold3D> {
    let extent = (capsule.half_segment + capsule.radius)
        .max(fixed.half_extents[0])
        .max(fixed.half_extents[1])
        .max(fixed.half_extents[2]);
    capsule_static_box_contact_with_tolerance(capsule, fixed, shape_tolerance(extent))
}

/// Contact manifold between a capsule and a static [`StaticBox3D`] with an
/// explicit tolerance band.
#[must_use]
pub fn capsule_static_box_contact_with_tolerance(
    capsule: OrientedCapsule3,
    fixed: &StaticBox3D,
    tolerance: f64,
) -> Option<ContactManifold3D> {
    let obb = OrientedBox3D {
        center: fixed.center,
        half_extents: fixed.half_extents,
        orientation: [0.0, 0.0, 0.0, 1.0],
    };
    capsule_obb_contact_with_tolerance(capsule, obb, tolerance)
}

/// Internal shape view used by the solver and proximity helpers.
#[derive(Clone, Copy, Debug)]
pub(super) enum Shape {
    Capsule(OrientedCapsule3),
    Sphere { center: [f64; 3], radius: f64 },
    Box(OrientedBox3D),
}

impl Shape {
    pub(super) fn valid(self) -> bool {
        match self {
            Self::Capsule(capsule) => capsule.valid(),
            Self::Sphere { center, radius } => {
                finite3(center) && radius.is_finite() && radius > 0.0
            }
            Self::Box(obb) => obb.valid(),
        }
    }

    pub(super) fn as_capsule(self) -> Option<OrientedCapsule3> {
        match self {
            Self::Capsule(capsule) => Some(capsule),
            _ => None,
        }
    }

    pub(super) fn center(self) -> [f64; 3] {
        match self {
            Self::Capsule(capsule) => capsule.center,
            Self::Sphere { center, .. } => center,
            Self::Box(obb) => obb.center,
        }
    }

    /// Largest characteristic half extent used for the base tolerance.
    pub(super) fn extent(self) -> f64 {
        match self {
            Self::Capsule(capsule) => capsule.half_segment + capsule.radius,
            Self::Sphere { radius, .. } => radius,
            Self::Box(obb) => obb
                .half_extents
                .iter()
                .fold(0.0_f64, |best, value| best.max(*value)),
        }
    }

    /// Smallest feature size used for the contact skin.
    pub(super) fn min_feature(self) -> f64 {
        match self {
            Self::Capsule(capsule) => capsule.radius,
            Self::Sphere { radius, .. } => radius,
            Self::Box(obb) => obb
                .half_extents
                .iter()
                .fold(f64::INFINITY, |best, value| best.min(*value)),
        }
    }

    pub(super) fn bounding_radius(self) -> f64 {
        match self {
            Self::Capsule(capsule) => capsule.half_segment + capsule.radius,
            Self::Sphere { radius, .. } => radius,
            Self::Box(obb) => norm3(obb.half_extents),
        }
    }

    pub(super) fn aabb(self) -> ([f64; 3], [f64; 3]) {
        match self {
            Self::Capsule(capsule) => capsule.aabb(),
            Self::Sphere { center, radius } => (center, [radius; 3]),
            Self::Box(obb) => obb.aabb(),
        }
    }
}

/// Signed proximity between a capsule and a target shape.
#[derive(Clone, Copy, Debug)]
pub(super) struct CapsuleProximity {
    /// Signed surface gap: positive separated, negative overlapping.
    pub(super) gap: f64,
    /// Unit normal pointing from the capsule toward the target.
    pub(super) normal: [f64; 3],
    /// Representative contact point (midway between the surfaces).
    pub(super) point: [f64; 3],
}

/// Closest approach between a capsule and a target shape with a deterministic
/// tie-break for intersecting/coincident inputs.
#[allow(clippy::too_many_lines)]
pub(super) fn capsule_shape_proximity(
    capsule: OrientedCapsule3,
    target: Shape,
) -> CapsuleProximity {
    match target {
        Shape::Capsule(other) => {
            let (a0, a1) = capsule.endpoints();
            let (b0, b1) = other.endpoints();
            let closest = closest_points_segments_3d(a0, a1, b0, b1);
            let radius_sum = capsule.radius + other.radius;
            let scale = (capsule.half_segment + other.half_segment + radius_sum).max(1.0);
            let tie_eps = 1e-12 * scale;
            let normal = if closest.distance > tie_eps {
                scale3(
                    sub3(closest.point_b, closest.point_a),
                    closest.distance.recip(),
                )
            } else {
                let axis = if capsule.half_segment > 0.0 {
                    capsule.axis
                } else if other.half_segment > 0.0 {
                    other.axis
                } else {
                    [0.0, 1.0, 0.0]
                };
                tie_break_normal(axis, sub3(other.center, capsule.center))
            };
            let point = add3(
                scale3(add3(closest.point_a, closest.point_b), 0.5),
                scale3(normal, 0.5 * (capsule.radius - other.radius)),
            );
            CapsuleProximity {
                gap: closest.distance - radius_sum,
                normal,
                point,
            }
        }
        Shape::Sphere { center, radius } => {
            let (start, end) = capsule.endpoints();
            let core = closest_point_on_segment_3d(center, start, end);
            let delta = sub3(center, core);
            let distance = norm3(delta);
            let radius_sum = capsule.radius + radius;
            let scale = (capsule.half_segment + radius_sum).max(1.0);
            let tie_eps = 1e-12 * scale;
            let normal = if distance > tie_eps {
                scale3(delta, distance.recip())
            } else {
                tie_break_normal(capsule.axis, sub3(center, capsule.center))
            };
            let point = add3(
                scale3(add3(core, center), 0.5),
                scale3(normal, 0.5 * (capsule.radius - radius)),
            );
            CapsuleProximity {
                gap: distance - radius_sum,
                normal,
                point,
            }
        }
        Shape::Box(obb) => {
            let axes = obb.axes();
            let to_local = |point: [f64; 3]| -> [f64; 3] {
                let relative = sub3(point, obb.center);
                [
                    dot3(relative, axes[0]),
                    dot3(relative, axes[1]),
                    dot3(relative, axes[2]),
                ]
            };
            let to_world_vec = |local: [f64; 3]| -> [f64; 3] {
                [
                    axes[0][0] * local[0] + axes[1][0] * local[1] + axes[2][0] * local[2],
                    axes[0][1] * local[0] + axes[1][1] * local[1] + axes[2][1] * local[2],
                    axes[0][2] * local[0] + axes[1][2] * local[1] + axes[2][2] * local[2],
                ]
            };
            let to_world_point =
                |local: [f64; 3]| -> [f64; 3] { add3(obb.center, to_world_vec(local)) };
            let (start, end) = capsule.endpoints();
            let local = segment_aabb_local(to_local(start), to_local(end), obb.half_extents);
            if local.distance <= TOUCH_DISTANCE {
                let (outward, depth) = local.touching.unwrap_or(([0.0, 1.0, 0.0], 0.0));
                let normal = normalize3(to_world_vec(neg3(outward))).unwrap_or([0.0, 1.0, 0.0]);
                let face_local = add3(local.point, scale3(outward, depth));
                return CapsuleProximity {
                    gap: -(capsule.radius + depth),
                    normal,
                    point: to_world_point(face_local),
                };
            }
            let delta = sub3(local.closest, local.point);
            let normal_local = scale3(delta, local.distance.recip());
            let normal = normalize3(to_world_vec(normal_local)).unwrap_or([0.0, 1.0, 0.0]);
            let contact_local = add3(
                scale3(add3(local.point, local.closest), 0.5),
                scale3(normal_local, 0.5 * capsule.radius),
            );
            CapsuleProximity {
                gap: local.distance - capsule.radius,
                normal,
                point: to_world_point(contact_local),
            }
        }
    }
}
