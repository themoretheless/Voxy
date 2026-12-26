//! Exact overlap and distance geometry for scene queries: axis-aligned boxes,
//! oriented boxes, spheres, capsules and static triangles.
//!
//! Query shapes stay axis-aligned boxes, spheres or vertical capsules; targets
//! may be oriented boxes or capsules (static or dynamic), spheres, vertical
//! capsules or world-space triangles. Axis-aligned box and vertical capsule
//! targets keep the historical AABB/vertical-segment paths; oriented targets use
//! exact AABB/OBB, point/OBB, segment/OBB and oriented-capsule distances.
use super::*;
use physics::math::{add, scale, sub};
use physics::oriented_3d::{Obb3, aabb_obb_distance_3d, point_obb_distance_3d};
use physics::rigid_3d::Aabb3;
use physics::triangle_3d::closest_point_segment_triangle;

/// Border tolerance relative to the largest coordinate or extent in a pair.
/// Mirrors the 3D solver's contact tolerance constant so an exact touch is
/// reported as overlapping while f32 quantization residual is not absorbed.
pub(super) const OVERLAP_TOLERANCE: f64 = 64.0 * f64::EPSILON;

pub(super) fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(super) fn capsule_segment(center: [f64; 3], half_height: f64) -> ([f64; 3], [f64; 3]) {
    (
        [center[0], center[1] - half_height, center[2]],
        [center[0], center[1] + half_height, center[2]],
    )
}

/// Finite magnitude helper: non-finite or overflowing scales saturate to
/// `f64::MAX` instead of propagating `inf` or `NaN`.
pub(super) fn finite_scale(scale: f64) -> f64 {
    if scale.is_finite() {
        scale.max(0.0)
    } else {
        f64::MAX
    }
}

/// Finite relative border tolerance for two shape magnitudes. Because the
/// saturated pair scale is at most `f64::MAX`, `64 * f64::EPSILON * scale`
/// stays finite (at most about `2.55e294`) and comparisons can never widen to
/// infinity.
pub(super) fn pair_tolerance(first: f64, second: f64) -> f64 {
    let scale = finite_scale(first).max(finite_scale(second));
    let tolerance = OVERLAP_TOLERANCE * scale;
    if tolerance.is_finite() {
        tolerance
    } else {
        f64::MAX
    }
}

pub(super) fn box_scale(center: [f64; 3], half_extents: [f64; 3]) -> f64 {
    (0..3).fold(0.0_f64, |scale, axis| {
        scale.max(finite_scale(center[axis].abs() + half_extents[axis]))
    })
}

pub(super) fn sphere_scale(center: [f64; 3], radius: f64) -> f64 {
    let radius = finite_scale(radius);
    center.iter().fold(radius, |scale, value| {
        scale.max(finite_scale(value.abs() + radius))
    })
}

pub(super) fn capsule_scale(center: [f64; 3], half_height: f64, radius: f64) -> f64 {
    let reach = [
        finite_scale(radius),
        finite_scale(half_height + radius),
        finite_scale(radius),
    ];
    (0..3).fold(0.0_f64, |scale, axis| {
        scale.max(finite_scale(center[axis].abs() + reach[axis]))
    })
}

pub(super) fn triangle_scale(triangle: &StaticTriangle3D) -> f64 {
    [triangle.a, triangle.b, triangle.c]
        .into_iter()
        .flatten()
        .fold(0.0_f64, |scale, value| scale.max(value.abs()))
}

/// Largest coordinate or extent reached by an oriented box: its enclosing
/// world AABB. For the identity rotation this equals [`box_scale`] exactly.
pub(super) fn oriented_box_scale(
    center: [f64; 3],
    half_extents: [f64; 3],
    rotation: [f64; 4],
) -> f64 {
    if rotation == physics::oriented_3d::QUAT_IDENTITY {
        return box_scale(center, half_extents);
    }
    let axes = physics::oriented_3d::quat_axes(rotation);
    let reach = std::array::from_fn::<f64, 3, _>(|axis| {
        half_extents[0] * axes[0][axis].abs()
            + half_extents[1] * axes[1][axis].abs()
            + half_extents[2] * axes[2][axis].abs()
    });
    (0..3).fold(0.0_f64, |scale, axis| {
        scale.max(finite_scale(center[axis].abs() + reach[axis]))
    })
}

/// Largest coordinate or extent reached by an oriented capsule: its enclosing
/// world AABB. For a vertical axis this equals [`capsule_scale`] exactly.
pub(super) fn oriented_capsule_scale(
    center: [f64; 3],
    axis: [f64; 3],
    half_segment: f64,
    radius: f64,
) -> f64 {
    let reach =
        std::array::from_fn::<f64, 3, _>(|component| axis[component].abs() * half_segment + radius);
    (0..3).fold(0.0_f64, |scale, axis_index| {
        scale.max(finite_scale(center[axis_index].abs() + reach[axis_index]))
    })
}

/// Exact minimum distance between a closed vertical capsule core segment
/// `center ± [0, half_height, 0]` and an oriented box. The segment is mapped
/// into the box's local frame, where the box is axis-aligned and the exact
/// segment/AABB distance applies.
pub(super) fn segment_obb_distance(center: [f64; 3], half_height: f64, obb: Obb3) -> f64 {
    let (start, end) = capsule_segment(center, half_height);
    segment_aabb_distance(
        obb.world_to_local(start),
        obb.world_to_local(end),
        Aabb3 {
            center: [0.0; 3],
            half_extents: obb.half_extents,
        },
    )
}

/// Euclidean distance between two closed axis-aligned boxes.
pub(super) fn aabb_distance(
    first_center: [f64; 3],
    first_half: [f64; 3],
    second_center: [f64; 3],
    second_half: [f64; 3],
) -> f64 {
    let mut squared = 0.0;
    for axis in 0..3 {
        let gap =
            (first_center[axis] - second_center[axis]).abs() - first_half[axis] - second_half[axis];
        if gap.is_nan() {
            return f64::INFINITY;
        }
        if gap > 0.0 {
            squared += gap * gap;
        }
    }
    squared.sqrt()
}

fn point_aabb_distance_squared(point: [f64; 3], aabb: Aabb3) -> f64 {
    if !point.iter().all(|value| value.is_finite()) {
        return f64::INFINITY;
    }
    let mut squared = 0.0;
    for axis in 0..3 {
        let min = aabb.center[axis] - aabb.half_extents[axis];
        let max = aabb.center[axis] + aabb.half_extents[axis];
        let delta = if point[axis] < min {
            min - point[axis]
        } else if point[axis] > max {
            point[axis] - max
        } else {
            0.0
        };
        squared += delta * delta;
    }
    squared
}

pub(super) fn sphere_aabb_distance(point: [f64; 3], aabb: Aabb3) -> f64 {
    point_aabb_distance_squared(point, aabb).sqrt()
}

pub(super) fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    let delta = sub(a, b);
    dot3(delta, delta).sqrt()
}

pub(super) fn segment_distance(point: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let ab = sub(b, a);
    let ap = sub(point, a);
    let denominator = dot3(ab, ab);
    let t = if denominator <= 1e-18 {
        0.0
    } else {
        (dot3(ap, ab) / denominator).clamp(0.0, 1.0)
    };
    distance(point, add(a, scale(ab, t)))
}

/// Exact minimum distance between a closed segment `[start, end]` and a
/// closed axis-aligned box.
///
/// The squared distance from the moving point to the box is a convex
/// piecewise quadratic in the segment parameter. Its pieces are delimited by
/// the at most six parameter values where a coordinate enters or leaves a
/// box slab. Evaluating the quadratic's stationary point and every breakpoint
/// finds the exact minimum in bounded work.
pub(super) fn segment_aabb_distance(start: [f64; 3], end: [f64; 3], aabb: Aabb3) -> f64 {
    if !start
        .iter()
        .chain(end.iter())
        .all(|value| value.is_finite())
    {
        return f64::INFINITY;
    }
    let delta = sub(end, start);
    let mut enter = 0.0_f64;
    let mut exit = 1.0_f64;
    let mut intersects = true;
    for axis in 0..3 {
        let min = aabb.center[axis] - aabb.half_extents[axis];
        let max = aabb.center[axis] + aabb.half_extents[axis];
        if delta[axis] == 0.0 {
            if start[axis] < min || start[axis] > max {
                intersects = false;
                break;
            }
        } else {
            let first = (min - start[axis]) / delta[axis];
            let second = (max - start[axis]) / delta[axis];
            let (low, high) = if first <= second {
                (first, second)
            } else {
                (second, first)
            };
            enter = enter.max(low);
            exit = exit.min(high);
            if enter > exit {
                intersects = false;
                break;
            }
        }
    }
    if intersects {
        return 0.0;
    }
    let mut cuts = [0.0_f64; 8];
    let mut count = 2;
    cuts[1] = 1.0;
    for axis in 0..3 {
        if delta[axis] == 0.0 {
            continue;
        }
        let min = aabb.center[axis] - aabb.half_extents[axis];
        let max = aabb.center[axis] + aabb.half_extents[axis];
        for boundary in [min, max] {
            let time = (boundary - start[axis]) / delta[axis];
            if time > 0.0 && time < 1.0 {
                cuts[count] = time;
                count += 1;
            }
        }
    }
    cuts[..count].sort_unstable_by(f64::total_cmp);
    let squared_at = |time: f64| {
        let point = [
            start[0] + delta[0] * time,
            start[1] + delta[1] * time,
            start[2] + delta[2] * time,
        ];
        point_aabb_distance_squared(point, aabb)
    };
    let mut best = f64::INFINITY;
    for &time in &cuts[..count] {
        best = best.min(squared_at(time));
    }
    for pair in cuts[..count].windows(2) {
        let (low, high) = (pair[0], pair[1]);
        if high <= low {
            continue;
        }
        let middle = low + (high - low) * 0.5;
        let mut numerator = 0.0;
        let mut denominator = 0.0;
        for axis in 0..3 {
            let min = aabb.center[axis] - aabb.half_extents[axis];
            let max = aabb.center[axis] + aabb.half_extents[axis];
            let coordinate = start[axis] + delta[axis] * middle;
            let target = if coordinate < min {
                min
            } else if coordinate > max {
                max
            } else {
                continue;
            };
            numerator += (start[axis] - target) * delta[axis];
            denominator += delta[axis] * delta[axis];
        }
        if denominator > 0.0 && denominator.is_finite() {
            let time = (-numerator / denominator).clamp(low, high);
            if time.is_finite() {
                best = best.min(squared_at(time));
            }
        }
    }
    best.sqrt()
}

/// Exact minimum distance between two closed segments.
///
/// A minimum on the parameter-square boundary is one of the four
/// endpoint-to-segment distances. When the unconstrained stationary point
/// lies inside both segments it is the unique interior minimum.
pub(super) fn segment_segment_distance(
    first_start: [f64; 3],
    first_end: [f64; 3],
    second_start: [f64; 3],
    second_end: [f64; 3],
) -> f64 {
    let first = sub(first_end, first_start);
    let second = sub(second_end, second_start);
    let offset = sub(first_start, second_start);
    let a = dot3(first, first);
    let e = dot3(second, second);
    let b = dot3(first, second);
    let c = dot3(first, offset);
    let f = dot3(second, offset);
    let mut best = segment_distance(first_start, second_start, second_end)
        .min(segment_distance(first_end, second_start, second_end))
        .min(segment_distance(second_start, first_start, first_end))
        .min(segment_distance(second_end, first_start, first_end));
    let determinant = a * e - b * b;
    if determinant > 0.0 && determinant.is_finite() {
        let along_first = (b * f - c * e) / determinant;
        let along_second = (a * f - b * c) / determinant;
        if along_first.is_finite()
            && along_second.is_finite()
            && (0.0..=1.0).contains(&along_first)
            && (0.0..=1.0).contains(&along_second)
        {
            let first_point = add(first_start, scale(first, along_first));
            let second_point = add(second_start, scale(second, along_second));
            best = best.min(distance(first_point, second_point));
        }
    }
    best
}

/// Exact minimum distance between a closed segment and a closed triangle.
pub(super) fn segment_triangle_distance(
    start: [f64; 3],
    end: [f64; 3],
    triangle: &StaticTriangle3D,
) -> f64 {
    let (on_segment, on_triangle) = closest_point_segment_triangle(start, end, triangle);
    distance(on_segment, on_triangle)
}

/// Exact overlap test between a closed axis-aligned box and a closed
/// triangle, including contact.
///
/// The distance between two disjoint convex shapes is attained on their
/// boundaries. For a box and a triangle, the closest pair is therefore
/// captured by a triangle vertex against the box (point to AABB), a triangle
/// edge against the box (segment to AABB) or a box edge against the triangle
/// (closest segment–triangle pair). Their minimum is the exact set distance,
/// so the shapes overlap when it is at most `tolerance`.
pub(super) fn box_triangle_overlap(
    center: [f64; 3],
    half: [f64; 3],
    triangle: &StaticTriangle3D,
    tolerance: f64,
) -> bool {
    let box_aabb = Aabb3 {
        center,
        half_extents: half,
    };
    let vertices = [triangle.a, triangle.b, triangle.c];
    for axis in 0..3 {
        let triangle_min = vertices
            .iter()
            .map(|vertex| vertex[axis])
            .fold(f64::INFINITY, f64::min);
        let triangle_max = vertices
            .iter()
            .map(|vertex| vertex[axis])
            .fold(f64::NEG_INFINITY, f64::max);
        let box_min = center[axis] - half[axis];
        let box_max = center[axis] + half[axis];
        let gap = (triangle_min - box_max).max(box_min - triangle_max);
        if gap.is_nan() || gap > tolerance {
            return false;
        }
    }
    if vertices
        .iter()
        .any(|vertex| sphere_aabb_distance(*vertex, box_aabb) <= tolerance)
    {
        return true;
    }
    for (start, end) in [
        (triangle.a, triangle.b),
        (triangle.b, triangle.c),
        (triangle.c, triangle.a),
    ] {
        if segment_aabb_distance(start, end, box_aabb) <= tolerance {
            return true;
        }
    }
    for axis in 0..3 {
        let (first_axis, second_axis) = ((axis + 1) % 3, (axis + 2) % 3);
        for first_sign in [-1.0_f64, 1.0] {
            for second_sign in [-1.0_f64, 1.0] {
                let mut start = center;
                let mut end = center;
                start[axis] -= half[axis];
                end[axis] += half[axis];
                start[first_axis] += first_sign * half[first_axis];
                end[first_axis] += first_sign * half[first_axis];
                start[second_axis] += second_sign * half[second_axis];
                end[second_axis] += second_sign * half[second_axis];
                if segment_triangle_distance(start, end, triangle) <= tolerance {
                    return true;
                }
            }
        }
    }
    false
}
/// Shape participating in an overlap query. A capsule is the vertical
/// segment `center ± [0, half_height, 0]` inflated by `radius`, so
/// `half_height == 0` is a sphere.
#[derive(Clone, Copy)]
pub(super) enum OverlapShape {
    Box {
        center: [f64; 3],
        half_extents: [f64; 3],
    },
    Sphere {
        center: [f64; 3],
        radius: f64,
    },
    Capsule {
        center: [f64; 3],
        half_height: f64,
        radius: f64,
    },
}

impl OverlapShape {
    pub(super) fn scale(self) -> f64 {
        match self {
            Self::Box {
                center,
                half_extents,
            } => box_scale(center, half_extents),
            Self::Sphere { center, radius } => sphere_scale(center, radius),
            Self::Capsule {
                center,
                half_height,
                radius,
            } => capsule_scale(center, half_height, radius),
        }
    }

    pub(super) fn overlaps_box(self, center: [f64; 3], half_extents: [f64; 3]) -> bool {
        let tolerance = pair_tolerance(self.scale(), box_scale(center, half_extents));
        match self {
            Self::Box {
                center: query_center,
                half_extents: query_half,
            } => aabb_distance(query_center, query_half, center, half_extents) <= tolerance,
            Self::Sphere {
                center: query_center,
                radius,
            } => {
                let aabb = Aabb3 {
                    center,
                    half_extents,
                };
                sphere_aabb_distance(query_center, aabb) <= radius + tolerance
            }
            Self::Capsule {
                center: query_center,
                half_height,
                radius,
            } => {
                let (start, end) = capsule_segment(query_center, half_height);
                let aabb = Aabb3 {
                    center,
                    half_extents,
                };
                segment_aabb_distance(start, end, aabb) <= radius + tolerance
            }
        }
    }

    /// Overlap against a static or dynamic box target. Axis-aligned targets
    /// keep the historical AABB path and tolerance; oriented targets use exact
    /// AABB/OBB, point/OBB and segment/OBB distances with the same relative
    /// border tolerance over the oriented target's enclosing extent.
    pub(super) fn overlaps_oriented_box(
        self,
        center: [f64; 3],
        half_extents: [f64; 3],
        rotation: [f64; 4],
    ) -> bool {
        if rotation == QUAT_IDENTITY {
            return self.overlaps_box(center, half_extents);
        }
        let tolerance = pair_tolerance(
            self.scale(),
            oriented_box_scale(center, half_extents, rotation),
        );
        match self {
            Self::Box {
                center: query_center,
                half_extents: query_half,
            } => {
                aabb_obb_distance_3d(query_center, query_half, center, half_extents, rotation)
                    <= tolerance
            }
            Self::Sphere {
                center: query_center,
                radius,
            } => {
                let target = Obb3::new(center, half_extents, rotation);
                point_obb_distance_3d(query_center, target) <= radius + tolerance
            }
            Self::Capsule {
                center: query_center,
                half_height,
                radius,
            } => {
                let target = Obb3::new(center, half_extents, rotation);
                segment_obb_distance(query_center, half_height, target) <= radius + tolerance
            }
        }
    }

    pub(super) fn overlaps_sphere(self, center: [f64; 3], radius: f64) -> bool {
        let tolerance = pair_tolerance(self.scale(), sphere_scale(center, radius));
        match self {
            Self::Box {
                center: query_center,
                half_extents,
            } => {
                let aabb = Aabb3 {
                    center: query_center,
                    half_extents,
                };
                sphere_aabb_distance(center, aabb) <= radius + tolerance
            }
            Self::Sphere {
                center: query_center,
                radius: query_radius,
            } => distance(query_center, center) <= query_radius + radius + tolerance,
            Self::Capsule {
                center: query_center,
                half_height,
                radius: query_radius,
            } => {
                let (start, end) = capsule_segment(query_center, half_height);
                segment_distance(center, start, end) <= query_radius + radius + tolerance
            }
        }
    }

    pub(super) fn overlaps_capsule(self, center: [f64; 3], half_height: f64, radius: f64) -> bool {
        let tolerance = pair_tolerance(self.scale(), capsule_scale(center, half_height, radius));
        let (start, end) = capsule_segment(center, half_height);
        match self {
            Self::Box {
                center: query_center,
                half_extents,
            } => {
                let aabb = Aabb3 {
                    center: query_center,
                    half_extents,
                };
                segment_aabb_distance(start, end, aabb) <= radius + tolerance
            }
            Self::Sphere {
                center: query_center,
                radius: query_radius,
            } => segment_distance(query_center, start, end) <= query_radius + radius + tolerance,
            Self::Capsule {
                center: query_center,
                half_height: query_half_height,
                radius: query_radius,
            } => {
                let (query_start, query_end) = capsule_segment(query_center, query_half_height);
                segment_segment_distance(query_start, query_end, start, end)
                    <= query_radius + radius + tolerance
            }
        }
    }

    /// Overlap against a static or dynamic capsule target. A vertical target
    /// (`axis == +Y`, including yaw-rotated capsules whose geometry is the
    /// historical vertical capsule) keeps the original vertical-capsule path
    /// and tolerance; a tilted target uses exact segment/AABB, segment/point
    /// and segment/segment distances with the relative border tolerance over
    /// the capsule's enclosing extent.
    pub(super) fn overlaps_oriented_capsule(
        self,
        center: [f64; 3],
        axis: [f64; 3],
        half_segment: f64,
        radius: f64,
    ) -> bool {
        if axis == [0.0, 1.0, 0.0] {
            return self.overlaps_capsule(center, half_segment, radius);
        }
        let offset = scale(axis, half_segment);
        let start = sub(center, offset);
        let end = add(center, offset);
        let tolerance = pair_tolerance(
            self.scale(),
            oriented_capsule_scale(center, axis, half_segment, radius),
        );
        match self {
            Self::Box {
                center: query_center,
                half_extents,
            } => {
                segment_aabb_distance(
                    start,
                    end,
                    Aabb3 {
                        center: query_center,
                        half_extents,
                    },
                ) <= radius + tolerance
            }
            Self::Sphere {
                center: query_center,
                radius: query_radius,
            } => segment_distance(query_center, start, end) <= query_radius + radius + tolerance,
            Self::Capsule {
                center: query_center,
                half_height,
                radius: query_radius,
            } => {
                let (query_start, query_end) = capsule_segment(query_center, half_height);
                segment_segment_distance(query_start, query_end, start, end)
                    <= query_radius + radius + tolerance
            }
        }
    }

    pub(super) fn overlaps_triangle(self, triangle: &StaticTriangle3D) -> bool {
        let tolerance = pair_tolerance(self.scale(), triangle_scale(triangle));
        match self {
            Self::Box {
                center,
                half_extents,
            } => box_triangle_overlap(center, half_extents, triangle, tolerance),
            Self::Sphere { center, radius } => {
                distance(center, triangle.closest_point(center)) <= radius + tolerance
            }
            Self::Capsule {
                center,
                half_height,
                radius,
            } => {
                let (start, end) = capsule_segment(center, half_height);
                segment_triangle_distance(start, end, triangle) <= radius + tolerance
            }
        }
    }
}

#[cfg(test)]
mod overlap_geometry_tests {
    use super::*;

    fn next_coordinate(state: &mut u64) -> f64 {
        *state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let high = (*state >> 33) as u32;
        f64::from(high) / f64::from(u32::MAX) * 2.0 - 1.0
    }

    fn convex_search(mut evaluate: impl FnMut(f64) -> f64) -> f64 {
        let mut low = 0.0_f64;
        let mut high = 1.0_f64;
        for _ in 0..200 {
            let first = low + (high - low) / 3.0;
            let second = high - (high - low) / 3.0;
            if evaluate(first) <= evaluate(second) {
                high = second;
            } else {
                low = first;
            }
        }
        evaluate((low + high) * 0.5)
    }

    fn segment_point(start: [f64; 3], end: [f64; 3], time: f64) -> [f64; 3] {
        [
            start[0] + (end[0] - start[0]) * time,
            start[1] + (end[1] - start[1]) * time,
            start[2] + (end[2] - start[2]) * time,
        ]
    }

    fn searched_segment_aabb_distance(start: [f64; 3], end: [f64; 3], aabb: Aabb3) -> f64 {
        convex_search(|time| point_aabb_distance_squared(segment_point(start, end, time), aabb))
            .sqrt()
    }

    fn searched_segment_segment_distance(
        first_start: [f64; 3],
        first_end: [f64; 3],
        second_start: [f64; 3],
        second_end: [f64; 3],
    ) -> f64 {
        let direction = sub(first_end, first_start);
        let second_direction = sub(second_end, second_start);
        let second_squared = dot3(second_direction, second_direction);
        convex_search(|time| {
            let point = add(first_start, scale(direction, time));
            let along = if second_squared <= 0.0 {
                0.0
            } else {
                (dot3(sub(point, second_start), second_direction) / second_squared).clamp(0.0, 1.0)
            };
            distance(point, add(second_start, scale(second_direction, along)))
        })
    }

    #[test]
    fn segment_aabb_distance_covers_known_contact_and_corner_cases() {
        let unit = Aabb3 {
            center: [0.0; 3],
            half_extents: [1.0; 3],
        };
        assert_eq!(
            segment_aabb_distance([2.0, 0.0, 0.0], [2.0, 1.0, 0.0], unit),
            1.0
        );
        assert_eq!(
            segment_aabb_distance([0.0, 2.0, 0.0], [0.0, 3.0, 0.0], unit),
            1.0
        );
        assert_eq!(
            segment_aabb_distance([-2.0, 0.0, 0.0], [2.0, 0.0, 0.0], unit),
            0.0
        );
        assert_eq!(
            segment_aabb_distance([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], unit),
            0.0
        );
        assert_eq!(
            segment_aabb_distance([1.0, 0.0, 0.0], [1.0, 1.0, 0.0], unit),
            0.0
        );
        assert!(
            (segment_aabb_distance([2.0, 2.0, 0.0], [2.0, 2.0, 1.0], unit) - 2.0_f64.sqrt()).abs()
                < 1e-12
        );
        assert_eq!(
            segment_aabb_distance([2.0, 0.0, 0.0], [2.0, 0.0, 0.0], unit),
            1.0
        );
        assert!(
            (segment_aabb_distance([2.0, 2.0, 2.0], [2.0, 2.0, 2.0], unit) - 3.0_f64.sqrt()).abs()
                < 1e-12
        );
    }

    #[test]
    fn segment_aabb_distance_matches_convex_search_for_random_segments() {
        let mut state = 0x1234_5678_9abc_def0_u64;
        for _ in 0..300 {
            let aabb = Aabb3 {
                center: [
                    next_coordinate(&mut state) * 2.0,
                    next_coordinate(&mut state) * 2.0,
                    next_coordinate(&mut state) * 2.0,
                ],
                half_extents: [
                    0.05 + next_coordinate(&mut state).abs() * 1.5,
                    0.05 + next_coordinate(&mut state).abs() * 1.5,
                    0.05 + next_coordinate(&mut state).abs() * 1.5,
                ],
            };
            let start = [
                next_coordinate(&mut state) * 4.0,
                next_coordinate(&mut state) * 4.0,
                next_coordinate(&mut state) * 4.0,
            ];
            let end = [
                next_coordinate(&mut state) * 4.0,
                next_coordinate(&mut state) * 4.0,
                next_coordinate(&mut state) * 4.0,
            ];
            let exact = segment_aabb_distance(start, end, aabb);
            let searched = searched_segment_aabb_distance(start, end, aabb);
            assert!(
                (exact - searched).abs() < 1e-8,
                "exact={exact} searched={searched} start={start:?} end={end:?} aabb={aabb:?}"
            );
        }
    }

    #[test]
    fn segment_segment_distance_covers_parallel_crossing_and_degenerate_cases() {
        let parallel = segment_segment_distance(
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [2.0, 5.0, 0.0],
            [8.0, 5.0, 0.0],
        );
        assert!((parallel - 5.0).abs() < 1e-12, "parallel={parallel}");
        assert_eq!(
            segment_segment_distance(
                [-1.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, -1.0, 0.0],
                [0.0, 1.0, 0.0],
            ),
            0.0
        );
        assert_eq!(
            segment_segment_distance(
                [-1.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, -1.0, 1.0],
                [0.0, 1.0, 1.0],
            ),
            1.0
        );
        assert_eq!(
            segment_segment_distance(
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 1.0],
                [3.0, 4.0, 0.0],
                [3.0, 4.0, 1.0],
            ),
            5.0
        );
        assert_eq!(
            segment_segment_distance(
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
            ),
            0.0
        );
        assert_eq!(
            segment_segment_distance(
                [0.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
            ),
            1.0
        );
    }

    #[test]
    fn segment_segment_distance_matches_convex_search_for_random_segments() {
        let mut state = 0xfeed_face_dead_beef_u64;
        for _ in 0..300 {
            let first_start = [
                next_coordinate(&mut state) * 3.0,
                next_coordinate(&mut state) * 3.0,
                next_coordinate(&mut state) * 3.0,
            ];
            let first_end = [
                next_coordinate(&mut state) * 3.0,
                next_coordinate(&mut state) * 3.0,
                next_coordinate(&mut state) * 3.0,
            ];
            let second_start = [
                next_coordinate(&mut state) * 3.0,
                next_coordinate(&mut state) * 3.0,
                next_coordinate(&mut state) * 3.0,
            ];
            let second_end = [
                next_coordinate(&mut state) * 3.0,
                next_coordinate(&mut state) * 3.0,
                next_coordinate(&mut state) * 3.0,
            ];
            let exact = segment_segment_distance(first_start, first_end, second_start, second_end);
            let searched =
                searched_segment_segment_distance(first_start, first_end, second_start, second_end);
            assert!(
                (exact - searched).abs() < 1e-8,
                "exact={exact} searched={searched} first=({first_start:?}, {first_end:?}) second=({second_start:?}, {second_end:?})"
            );
        }
    }

    #[test]
    fn box_triangle_overlap_handles_contact_crossing_containment_and_degeneracy() {
        let face =
            StaticTriangle3D::new([1.0, -4.0, -4.0], [1.0, 4.0, -4.0], [1.0, 0.0, 4.0]).unwrap();
        assert!(box_triangle_overlap([0.0; 3], [1.0; 3], &face, 0.0));
        assert!(!box_triangle_overlap(
            [-1e-6, 0.0, 0.0],
            [1.0; 3],
            &face,
            1e-12
        ));

        let vertex =
            StaticTriangle3D::new([2.0, 1.0, 0.0], [3.0, 2.0, 1.0], [3.0, 0.0, -1.0]).unwrap();
        assert!(box_triangle_overlap(
            [1.0, 0.0, 0.0],
            [1.0; 3],
            &vertex,
            0.0
        ));
        assert!(!box_triangle_overlap(
            [1.0 - 1e-6, 0.0, 0.0],
            [1.0; 3],
            &vertex,
            1e-12
        ));

        let edge =
            StaticTriangle3D::new([2.0, 1.0, -2.0], [2.0, 1.0, 2.0], [2.5, 1.5, 0.0]).unwrap();
        assert!(box_triangle_overlap([1.0, 0.0, 0.0], [1.0; 3], &edge, 0.0));
        assert!(!box_triangle_overlap(
            [1.0 - 1e-6, 0.0, 0.0],
            [1.0; 3],
            &edge,
            1e-12
        ));

        let crossing =
            StaticTriangle3D::new([-2.0, 0.0, -2.0], [2.0, 0.0, -2.0], [2.0, 0.0, 2.0]).unwrap();
        assert!(box_triangle_overlap([0.0; 3], [0.5; 3], &crossing, 0.0));

        let inside =
            StaticTriangle3D::new([-0.2, 0.0, -0.2], [0.2, 0.0, -0.2], [0.0, 0.1, 0.2]).unwrap();
        assert!(box_triangle_overlap([0.0; 3], [0.5; 3], &inside, 0.0));

        let point = StaticTriangle3D::new([0.0; 3], [0.0; 3], [0.0; 3]).unwrap();
        assert!(box_triangle_overlap([0.5, 0.0, 0.0], [0.5; 3], &point, 0.0));
        assert!(!box_triangle_overlap(
            [0.5 + 1e-6, 0.0, 0.0],
            [0.5; 3],
            &point,
            1e-12
        ));

        let segment =
            StaticTriangle3D::new([-1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 0.0]).unwrap();
        assert!(box_triangle_overlap(
            [0.0, 0.5, 0.0],
            [0.5; 3],
            &segment,
            0.0
        ));
        assert!(!box_triangle_overlap(
            [0.0, 0.5 + 1e-6, 0.0],
            [0.5; 3],
            &segment,
            1e-12
        ));
    }

    #[test]
    fn box_triangle_overlap_agrees_with_sat_away_from_tolerance() {
        let mut state = 0x0bad_f00d_cafe_babe_u64;
        for _ in 0..2000 {
            let center = [
                next_coordinate(&mut state) * 2.0,
                next_coordinate(&mut state) * 2.0,
                next_coordinate(&mut state) * 2.0,
            ];
            let half = [
                0.1 + next_coordinate(&mut state).abs() * 1.5,
                0.1 + next_coordinate(&mut state).abs() * 1.5,
                0.1 + next_coordinate(&mut state).abs() * 1.5,
            ];
            let triangle = StaticTriangle3D::new(
                [
                    next_coordinate(&mut state) * 3.0,
                    next_coordinate(&mut state) * 3.0,
                    next_coordinate(&mut state) * 3.0,
                ],
                [
                    next_coordinate(&mut state) * 3.0,
                    next_coordinate(&mut state) * 3.0,
                    next_coordinate(&mut state) * 3.0,
                ],
                [
                    next_coordinate(&mut state) * 3.0,
                    next_coordinate(&mut state) * 3.0,
                    next_coordinate(&mut state) * 3.0,
                ],
            )
            .unwrap();
            let overlapping = box_triangle_overlap(center, half, &triangle, 1e-12);
            if physics::triangle_3d::box_triangle_penetration(center, half, &triangle).is_some() {
                assert!(
                    overlapping,
                    "penetration implies overlap: center={center:?} half={half:?} triangle={triangle:?}"
                );
            }
            let expanded_half = [half[0] + 1e-6, half[1] + 1e-6, half[2] + 1e-6];
            if physics::triangle_3d::box_triangle_penetration(center, expanded_half, &triangle)
                .is_none()
            {
                assert!(
                    !overlapping,
                    "separated beyond margin: center={center:?} half={half:?} triangle={triangle:?}"
                );
            }
        }
    }

    #[test]
    fn overlap_tolerance_stays_finite_for_extreme_scales() {
        assert!(pair_tolerance(f64::MAX, f64::MAX).is_finite());
        assert!(pair_tolerance(f64::INFINITY, f64::NEG_INFINITY).is_finite());
        assert!(pair_tolerance(f64::NAN, f64::MAX).is_finite());
        assert!(pair_tolerance(1e6, 3e6).is_finite());
        assert!(box_scale([f64::MAX; 3], [f64::MAX; 3]).is_finite());
        assert!(sphere_scale([f64::MAX; 3], f64::MAX).is_finite());
        assert!(capsule_scale([f64::MAX; 3], f64::MAX, f64::MAX).is_finite());
        let query = OverlapShape::Box {
            center: [0.0; 3],
            half_extents: [1.0; 3],
        };
        assert!(!query.overlaps_box([f64::MAX, 0.0, 0.0], [f64::MAX * 0.5, 1.0, 1.0]));
        assert!(!query.overlaps_sphere([f64::MAX, 0.0, 0.0], f64::MAX * 0.5));
        assert!(!query.overlaps_capsule([f64::MAX, 0.0, 0.0], f64::MAX * 0.5, f64::MAX * 0.5));
        assert!(!query.overlaps_box([f64::NEG_INFINITY, 0.0, 0.0], [1.0; 3]));
        assert!(!query.overlaps_sphere([f64::NAN, 0.0, 0.0], 1.0));
    }
}
