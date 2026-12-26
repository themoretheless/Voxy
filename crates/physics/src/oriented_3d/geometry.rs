//! Oriented 3D geometry: boxes, inertia tensors, SAT contact manifolds,
//! sphere-OBB contacts and tolerance helpers.
use std::cmp::Ordering;

use super::quat::{
    QUAT_IDENTITY, quat_axes, quat_from_axis_angle, quat_is_unit, quat_normalize, quat_rotate,
    world_to_local,
};
use super::{CONTACT_SKIN_FACTOR, CONTACT_TOLERANCE_FACTOR};
use crate::math::{Matrix, add, cross, dot, finite3, norm, scale, sub};
use crate::rigid_3d::Aabb3;

/// Extra safety epsilon (in length units) for accepting a non-degenerate
/// edge-edge cross axis. Face axes are always candidates.
const CROSS_AXIS_EPSILON: f64 = 1e-9;

/// Oriented 3D box: centre, half extents and a unit orientation quaternion
/// `[x, y, z, w]` (body-to-world).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obb3 {
    pub center: [f64; 3],
    pub half_extents: [f64; 3],
    /// Body-to-world unit quaternion `[x, y, z, w]`.
    pub rotation: [f64; 4],
}

impl Obb3 {
    /// Builds an oriented box. A finite non-zero `rotation` is normalized to a
    /// unit quaternion; invalid input is stored as-is so [`Obb3::valid`] fails.
    #[must_use]
    pub fn new(center: [f64; 3], half_extents: [f64; 3], rotation: [f64; 4]) -> Self {
        Self {
            center,
            half_extents,
            rotation: quat_normalize(rotation).unwrap_or(rotation),
        }
    }

    /// Axis-aligned box (identity rotation). Compatible with the legacy AABB
    /// path: an identity-rotation OBB is an axis-aligned box.
    #[must_use]
    pub const fn identity(center: [f64; 3], half_extents: [f64; 3]) -> Self {
        Self {
            center,
            half_extents,
            rotation: QUAT_IDENTITY,
        }
    }

    /// Axis-aligned box from the legacy [`Aabb3`] bounds.
    #[must_use]
    pub const fn from_aabb(aabb: Aabb3) -> Self {
        Self::identity(aabb.center, aabb.half_extents)
    }

    /// Box rotated by `angle` radians about `axis`.
    #[must_use]
    pub fn from_axis_angle(
        center: [f64; 3],
        half_extents: [f64; 3],
        axis: [f64; 3],
        angle: f64,
    ) -> Option<Self> {
        let rotation = quat_from_axis_angle(axis, angle)?;
        Some(Self::new(center, half_extents, rotation))
    }

    /// Returns true when the centre/extents are finite and positive and the
    /// orientation is a unit quaternion within tolerance.
    #[must_use]
    pub fn valid(self) -> bool {
        finite3(self.center)
            && self
                .half_extents
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
            && quat_is_unit(self.rotation)
    }

    /// World-space local axes (columns of the rotation matrix `R`).
    #[must_use]
    pub fn axes(self) -> [[f64; 3]; 3] {
        quat_axes(self.rotation)
    }

    /// World-space corners in binary order: bit 0 selects `+x`, bit 1 `+y`,
    /// bit 2 `+z` in the box's local frame.
    #[must_use]
    pub fn vertices(self) -> [[f64; 3]; 8] {
        let axes = self.axes();
        let [hx, hy, hz] = self.half_extents;
        let mut out = [[0.0_f64; 3]; 8];
        for (index, vertex) in out.iter_mut().enumerate() {
            let local = [
                if index & 1 != 0 { hx } else { -hx },
                if index & 2 != 0 { hy } else { -hy },
                if index & 4 != 0 { hz } else { -hz },
            ];
            *vertex = add(
                self.center,
                add(
                    add(scale(axes[0], local[0]), scale(axes[1], local[1])),
                    scale(axes[2], local[2]),
                ),
            );
        }
        out
    }

    /// Axis-aligned bounds enclosing the oriented box.
    #[must_use]
    pub fn aabb(self) -> Aabb3 {
        let axes = self.axes();
        let [hx, hy, hz] = self.half_extents;
        Aabb3 {
            center: self.center,
            half_extents: std::array::from_fn(|axis| {
                hx * axes[0][axis].abs() + hy * axes[1][axis].abs() + hz * axes[2][axis].abs()
            }),
        }
    }

    /// Rotates and translates a box-local point into world space.
    #[must_use]
    pub fn local_to_world(self, local: [f64; 3]) -> [f64; 3] {
        add(self.center, quat_rotate(self.rotation, local))
    }

    /// Transforms a world-space point into the box's local frame.
    #[must_use]
    pub fn world_to_local(self, world: [f64; 3]) -> [f64; 3] {
        world_to_local(self.center, self.rotation, world)
    }

    /// Closest point on the box to a world-space point (clamps in local space).
    #[must_use]
    pub fn closest_point(self, point: [f64; 3]) -> [f64; 3] {
        if !finite3(point) || !self.valid() {
            return [f64::NAN; 3];
        }
        let local = self.world_to_local(point);
        let clamped = [
            local[0].clamp(-self.half_extents[0], self.half_extents[0]),
            local[1].clamp(-self.half_extents[1], self.half_extents[1]),
            local[2].clamp(-self.half_extents[2], self.half_extents[2]),
        ];
        self.local_to_world(clamped)
    }
}

impl From<Aabb3> for Obb3 {
    fn from(aabb: Aabb3) -> Self {
        Self::from_aabb(aabb)
    }
}

/// Diagonal of the solid-cuboid inertia tensor about the centre in the local
/// frame, for half extents `[hx, hy, hz]`:
/// `m/3 * [hy^2 + hz^2, hx^2 + hz^2, hx^2 + hy^2]`.
///
/// This equals the textbook `m/12 * (b^2 + c^2)` for full side lengths
/// `(b, c) = (2*hy, 2*hz)` and matches the 2D rectangle inertia
/// `m * ((2*hx)^2 + (2*hy)^2) / 12`.
#[must_use]
pub fn box_inertia_diagonal_3d(mass: f64, half_extents: [f64; 3]) -> [f64; 3] {
    let [hx, hy, hz] = half_extents;
    let factor = mass / 3.0;
    [
        factor * (hy * hy + hz * hz),
        factor * (hx * hx + hz * hz),
        factor * (hx * hx + hy * hy),
    ]
}

/// Local solid-cuboid inertia tensor `diag(Ix, Iy, Iz)`.
#[must_use]
pub fn box_inertia_tensor_3d(mass: f64, half_extents: [f64; 3]) -> Matrix {
    let diagonal = box_inertia_diagonal_3d(mass, half_extents);
    [
        [diagonal[0], 0.0, 0.0],
        [0.0, diagonal[1], 0.0],
        [0.0, 0.0, diagonal[2]],
    ]
}

/// Inverse of the local solid-cuboid inertia tensor.
#[must_use]
pub fn box_inverse_inertia_tensor_3d(mass: f64, half_extents: [f64; 3]) -> Matrix {
    let diagonal = box_inertia_diagonal_3d(mass, half_extents);
    [
        [diagonal[0].recip(), 0.0, 0.0],
        [0.0, diagonal[1].recip(), 0.0],
        [0.0, 0.0, diagonal[2].recip()],
    ]
}

/// Applies a row-major 3x3 matrix to a vector.
#[must_use]
pub fn mat3_apply(matrix: Matrix, vector: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|row| dot(matrix[row], vector))
}

fn transform_diagonal(diagonal: [f64; 3], rotation: [f64; 4]) -> Matrix {
    let axes = quat_axes(rotation);
    std::array::from_fn(|row| {
        std::array::from_fn(|column| {
            let mut value = 0.0;
            for (axis, weight) in diagonal.iter().enumerate() {
                value += axes[axis][row] * weight * axes[axis][column];
            }
            value
        })
    })
}

/// World-space inertia tensor `R * I_local * R^T` for an orientation.
#[must_use]
pub fn world_inertia_tensor_3d(mass: f64, half_extents: [f64; 3], rotation: [f64; 4]) -> Matrix {
    transform_diagonal(box_inertia_diagonal_3d(mass, half_extents), rotation)
}

/// World-space inverse inertia tensor `R * I_local^-1 * R^T`.
#[must_use]
pub fn world_inverse_inertia_tensor_3d(
    mass: f64,
    half_extents: [f64; 3],
    rotation: [f64; 4],
) -> Matrix {
    let diagonal = box_inertia_diagonal_3d(mass, half_extents);
    transform_diagonal(
        [
            diagonal[0].recip(),
            diagonal[1].recip(),
            diagonal[2].recip(),
        ],
        rotation,
    )
}

/// One world-space contact point and its penetration depth (negative inside the
/// border tolerance band).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactPoint3 {
    pub position: [f64; 3],
    pub penetration: f64,
}

/// Deterministic SAT contact manifold between two boxes.
///
/// `normal` is a unit vector pointing from the first box toward the second box.
/// `points[..count]` are ordered deterministically (lexicographically by
/// position, then penetration).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactManifold3 {
    pub normal: [f64; 3],
    pub points: [ContactPoint3; 4],
    pub count: usize,
}

/// Which feature produced the winning SAT axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SatFeature3 {
    FaceA(usize),
    FaceB(usize),
    Edge(usize, usize),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SatAxis3 {
    pub normal: [f64; 3],
    pub overlap: f64,
    pub feature: SatFeature3,
}

impl SatAxis3 {
    pub(crate) fn gap(self) -> f64 {
        -self.overlap
    }
}

pub(crate) fn project_radius(axes: &[[f64; 3]; 3], half_extents: [f64; 3], axis: [f64; 3]) -> f64 {
    half_extents[0] * dot(axis, axes[0]).abs()
        + half_extents[1] * dot(axis, axes[1]).abs()
        + half_extents[2] * dot(axis, axes[2]).abs()
}

#[allow(clippy::too_many_arguments)]
fn consider_axis(
    best: &mut SatAxis3,
    axis: [f64; 3],
    delta: [f64; 3],
    a_axes: &[[f64; 3]; 3],
    b_axes: &[[f64; 3]; 3],
    a_half: [f64; 3],
    b_half: [f64; 3],
    feature: SatFeature3,
) {
    let offset = dot(delta, axis);
    let radius = project_radius(a_axes, a_half, axis) + project_radius(b_axes, b_half, axis);
    let overlap = radius - offset.abs();
    if overlap < best.overlap {
        let sign = if offset >= 0.0 { 1.0 } else { -1.0 };
        *best = SatAxis3 {
            normal: scale(axis, sign),
            overlap,
            feature,
        };
    }
}

fn cross_axes(a_axes: &[[f64; 3]; 3], b_axes: &[[f64; 3]; 3]) -> Vec<[f64; 3]> {
    let mut axes = Vec::with_capacity(9);
    for a_axis in a_axes {
        for b_axis in b_axes {
            let raw = cross(*a_axis, *b_axis);
            let length = norm(raw);
            if length.is_finite() && length > CROSS_AXIS_EPSILON {
                axes.push(scale(raw, 1.0 / length));
            }
        }
    }
    axes
}

/// Candidate axes for translation sweeps: both boxes' face normals and the
/// non-degenerate edge-edge cross products, in deterministic order.
pub(crate) fn candidate_axes_3d(a_axes: &[[f64; 3]; 3], b_axes: &[[f64; 3]; 3]) -> Vec<[f64; 3]> {
    let mut axes = Vec::with_capacity(15);
    axes.extend_from_slice(a_axes);
    axes.extend_from_slice(b_axes);
    axes.extend(cross_axes(a_axes, b_axes));
    axes
}

/// Minimum-overlap separating axis. Ties keep the earlier candidate in the
/// fixed order: A faces (x, y, z), B faces (x, y, z), then edge pairs
/// `(i, j)` row-major.
pub(crate) fn sat_best_axis(a: Obb3, b: Obb3) -> SatAxis3 {
    let a_axes = a.axes();
    let b_axes = b.axes();
    let delta = sub(b.center, a.center);
    let mut best = SatAxis3 {
        normal: [1.0, 0.0, 0.0],
        overlap: f64::INFINITY,
        feature: SatFeature3::FaceA(0),
    };
    for (index, axis) in a_axes.iter().enumerate() {
        consider_axis(
            &mut best,
            *axis,
            delta,
            &a_axes,
            &b_axes,
            a.half_extents,
            b.half_extents,
            SatFeature3::FaceA(index),
        );
    }
    for (index, axis) in b_axes.iter().enumerate() {
        consider_axis(
            &mut best,
            *axis,
            delta,
            &a_axes,
            &b_axes,
            a.half_extents,
            b.half_extents,
            SatFeature3::FaceB(index),
        );
    }
    for (i, a_axis) in a_axes.iter().enumerate() {
        for (j, b_axis) in b_axes.iter().enumerate() {
            let raw = cross(*a_axis, *b_axis);
            let length = norm(raw);
            if !length.is_finite() || length <= CROSS_AXIS_EPSILON {
                continue;
            }
            consider_axis(
                &mut best,
                scale(raw, 1.0 / length),
                delta,
                &a_axes,
                &b_axes,
                a.half_extents,
                b.half_extents,
                SatFeature3::Edge(i, j),
            );
        }
    }
    best
}

/// Size-relative contact tolerance for a pair of boxes.
#[must_use]
pub fn pair_tolerance_3d(a: Obb3, b: Obb3) -> f64 {
    let extent = a
        .half_extents
        .iter()
        .chain(b.half_extents.iter())
        .fold(0.0_f64, |best, value| best.max(*value));
    CONTACT_TOLERANCE_FACTOR * extent
}

/// Solver contact tolerance: size-relative base tolerance plus the contact skin
/// of the thinner participant's smallest half extent.
#[must_use]
pub fn pair_contact_tolerance_3d(a: Obb3, b: Obb3) -> f64 {
    let min_extent = a
        .half_extents
        .iter()
        .chain(b.half_extents.iter())
        .fold(f64::INFINITY, |best, value| best.min(*value));
    pair_tolerance_3d(a, b).max(CONTACT_SKIN_FACTOR * min_extent)
}

/// Signed separating gap of two oriented boxes: positive when separated,
/// zero for touching and negative when overlapping.
///
/// The gap is the largest of the 15 SAT axis gaps, so `gap <= 0` means the
/// boxes intersect or touch.
#[must_use]
pub fn sat_gap_3d(a: Obb3, b: Obb3) -> f64 {
    if !a.valid() || !b.valid() {
        return f64::INFINITY;
    }
    sat_best_axis(a, b).gap()
}

/// Returns true when two OBBs overlap or touch (`sat_gap_3d <= 0`).
#[must_use]
pub fn overlap_obb_3d(a: Obb3, b: Obb3) -> bool {
    sat_gap_3d(a, b) <= 0.0
}

#[derive(Clone, Copy)]
struct Polygon3 {
    points: [[f64; 3]; 8],
    count: usize,
}

impl Polygon3 {
    fn empty() -> Self {
        Self {
            points: [[0.0; 3]; 8],
            count: 0,
        }
    }

    fn from_quad(points: [[f64; 3]; 4]) -> Self {
        let mut polygon = Self::empty();
        for point in points {
            polygon.push(point);
        }
        polygon
    }

    fn push(&mut self, point: [f64; 3]) {
        if self.count < self.points.len() {
            self.points[self.count] = point;
            self.count += 1;
        }
    }

    fn push_unique(&mut self, point: [f64; 3], epsilon: f64) {
        if self.count > 0 {
            let delta = sub(self.points[self.count - 1], point);
            if dot(delta, delta) <= epsilon * epsilon {
                return;
            }
        }
        self.push(point);
    }
}

/// Clips a convex polygon to the half-space `dot(p - origin, axis) <= bound`
/// (Sutherland-Hodgman). The vertex count never exceeds 8 for a quad clipped
/// by four planes. `epsilon` keeps vertices lying on a plane (whose coordinates
/// may round just outside after rotation) inside and collapses duplicate
/// crossings, so a face in exact contact keeps all four corners.
fn clip_polygon(
    polygon: Polygon3,
    axis: [f64; 3],
    origin: [f64; 3],
    bound: f64,
    epsilon: f64,
) -> Polygon3 {
    let mut out = Polygon3::empty();
    if polygon.count == 0 {
        return out;
    }
    let mut previous = polygon.points[polygon.count - 1];
    let mut previous_distance = dot(sub(previous, origin), axis) - bound;
    for index in 0..polygon.count {
        let current = polygon.points[index];
        let current_distance = dot(sub(current, origin), axis) - bound;
        let previous_inside = previous_distance <= epsilon;
        let current_inside = current_distance <= epsilon;
        if previous_inside != current_inside {
            let denominator = previous_distance - current_distance;
            let t = if denominator != 0.0 {
                (previous_distance / denominator).clamp(0.0, 1.0)
            } else {
                0.0
            };
            out.push_unique(add(previous, scale(sub(current, previous), t)), epsilon);
        }
        if current_inside {
            out.push_unique(current, epsilon);
        }
        previous = current;
        previous_distance = current_distance;
    }
    if out.count > 1 {
        let delta = sub(out.points[0], out.points[out.count - 1]);
        if dot(delta, delta) <= epsilon * epsilon {
            out.count -= 1;
        }
    }
    out
}

fn point_order(a: &ContactPoint3, b: &ContactPoint3) -> Ordering {
    a.position[0]
        .total_cmp(&b.position[0])
        .then_with(|| a.position[1].total_cmp(&b.position[1]))
        .then_with(|| a.position[2].total_cmp(&b.position[2]))
        .then_with(|| a.penetration.total_cmp(&b.penetration))
}

/// Reduces candidate contact points to at most four deterministic points.
///
/// Near-duplicate points (within `1e-9` of the larger extent) merge into the
/// first occurrence. More than four candidates keep the four deepest, then all
/// points are ordered lexicographically by position.
fn finish_manifold(
    normal: [f64; 3],
    candidates: &[ContactPoint3],
    extent: f64,
) -> Option<ContactManifold3> {
    let merge = 1e-9 * extent.max(1.0);
    let mut merged: [ContactPoint3; 8] = [ContactPoint3 {
        position: [0.0; 3],
        penetration: 0.0,
    }; 8];
    let mut merged_count = 0usize;
    for candidate in candidates {
        if !finite3(candidate.position) || !candidate.penetration.is_finite() {
            continue;
        }
        let duplicate = merged[..merged_count].iter().any(|existing| {
            let delta = sub(existing.position, candidate.position);
            dot(delta, delta) <= merge * merge
        });
        if duplicate {
            continue;
        }
        if merged_count < merged.len() {
            merged[merged_count] = *candidate;
            merged_count += 1;
        }
    }
    if merged_count == 0 {
        return None;
    }
    let mut selected: [ContactPoint3; 4] = [ContactPoint3 {
        position: [0.0; 3],
        penetration: 0.0,
    }; 4];
    let count;
    if merged_count <= 4 {
        count = merged_count;
        selected[..count].copy_from_slice(&merged[..count]);
    } else {
        let mut order: [usize; 8] = [0, 1, 2, 3, 4, 5, 6, 7];
        order[..merged_count].sort_by(|&left, &right| {
            merged[right]
                .penetration
                .total_cmp(&merged[left].penetration)
                .then_with(|| point_order(&merged[left], &merged[right]))
        });
        count = 4;
        for (slot, index) in order[..count].iter().enumerate() {
            selected[slot] = merged[*index];
        }
    }
    selected[..count].sort_by(point_order);
    Some(ContactManifold3 {
        normal,
        points: selected,
        count,
    })
}

/// Face contact: clips the incident face (the face of the non-reference box
/// most anti-parallel to the reference face normal) against the four side
/// planes of the reference face rectangle.
#[allow(clippy::too_many_lines)]
fn face_manifold(a: Obb3, b: Obb3, best: SatAxis3, tolerance: f64) -> Option<ContactManifold3> {
    let a_axes = a.axes();
    let b_axes = b.axes();
    let (reference, incident, reference_normal, reference_axis, ref_axes, inc_axes) =
        match best.feature {
            SatFeature3::FaceA(index) => (a, b, best.normal, index, a_axes, b_axes),
            SatFeature3::FaceB(index) => (b, a, scale(best.normal, -1.0), index, b_axes, a_axes),
            SatFeature3::Edge(_, _) => return None,
        };
    let ref_half = reference.half_extents;
    let inc_half = incident.half_extents;
    // Incident face: the face whose outward normal is most anti-parallel to the
    // reference face normal. Ties keep the earlier axis/sign (deterministic).
    let mut incident_axis = 0usize;
    let mut incident_sign = 1.0_f64;
    let mut best_score = f64::INFINITY;
    for axis in 0..3 {
        for sign in [1.0_f64, -1.0] {
            let score = sign * dot(inc_axes[axis], reference_normal);
            if score < best_score {
                best_score = score;
                incident_axis = axis;
                incident_sign = sign;
            }
        }
    }
    let incident_t1 = (incident_axis + 1) % 3;
    let incident_t2 = (incident_axis + 2) % 3;
    let face_center = add(
        incident.center,
        scale(
            inc_axes[incident_axis],
            incident_sign * inc_half[incident_axis],
        ),
    );
    let u1 = inc_axes[incident_t1];
    let u2 = inc_axes[incident_t2];
    let h1 = inc_half[incident_t1];
    let h2 = inc_half[incident_t2];
    let incident_vertices = [
        add(face_center, add(scale(u1, -h1), scale(u2, -h2))),
        add(face_center, add(scale(u1, h1), scale(u2, -h2))),
        add(face_center, add(scale(u1, h1), scale(u2, h2))),
        add(face_center, add(scale(u1, -h1), scale(u2, h2))),
    ];
    // Reference face rectangle: side planes parallel to the reference normal.
    let ref_t1 = (reference_axis + 1) % 3;
    let ref_t2 = (reference_axis + 2) % 3;
    let extent = a
        .half_extents
        .iter()
        .chain(b.half_extents.iter())
        .fold(0.0_f64, |best, value| best.max(*value));
    let clip_epsilon = 1e-9 * extent;
    let planes = [
        (ref_axes[ref_t1], ref_half[ref_t1]),
        (scale(ref_axes[ref_t1], -1.0), ref_half[ref_t1]),
        (ref_axes[ref_t2], ref_half[ref_t2]),
        (scale(ref_axes[ref_t2], -1.0), ref_half[ref_t2]),
    ];
    let mut polygon = Polygon3::from_quad(incident_vertices);
    for (axis, bound) in planes {
        polygon = clip_polygon(polygon, axis, reference.center, bound, clip_epsilon);
        if polygon.count == 0 {
            break;
        }
    }
    let reference_half = ref_half[reference_axis];
    let penetration_at = |point: [f64; 3]| -> f64 {
        reference_half - dot(sub(point, reference.center), reference_normal)
    };
    let contact_at = |point: [f64; 3], penetration: f64| -> ContactPoint3 {
        ContactPoint3 {
            position: add(point, scale(reference_normal, 0.5 * penetration)),
            penetration,
        }
    };
    let mut candidates: Vec<ContactPoint3> = Vec::with_capacity(8);
    for point in polygon.points.iter().take(polygon.count) {
        let penetration = penetration_at(*point);
        if penetration.is_finite() && penetration >= -tolerance {
            candidates.push(contact_at(*point, penetration));
        }
    }
    // Fallback for deep overlaps where the reference face rectangle clips the
    // whole incident face away: keep incident vertices within tolerance.
    if candidates.is_empty() {
        for point in incident_vertices {
            let penetration = penetration_at(point);
            if penetration.is_finite() && penetration >= -tolerance {
                candidates.push(contact_at(point, penetration));
            }
        }
        if candidates.is_empty() {
            let point = incident_vertices
                .iter()
                .copied()
                .max_by(|left, right| penetration_at(*left).total_cmp(&penetration_at(*right)))?;
            let penetration = penetration_at(point);
            if penetration < -tolerance {
                return None;
            }
            candidates.push(contact_at(point, penetration));
        }
    }
    finish_manifold(best.normal, &candidates, extent)
}

/// Closest points between two 3D segments `[p1, q1]` and `[p2, q2]`, using the
/// standard clamped-parameter solution.
pub(crate) fn closest_points_segments(
    p1: [f64; 3],
    q1: [f64; 3],
    p2: [f64; 3],
    q2: [f64; 3],
) -> ([f64; 3], [f64; 3]) {
    let d1 = sub(q1, p1);
    let d2 = sub(q2, p2);
    let r = sub(p1, p2);
    let a = dot(d1, d1);
    let e = dot(d2, d2);
    let f = dot(d2, r);
    let epsilon = f64::EPSILON;
    let (mut s, mut t);
    if a <= epsilon && e <= epsilon {
        s = 0.0;
        t = 0.0;
    } else if a <= epsilon {
        s = 0.0;
        t = (f / e).clamp(0.0, 1.0);
    } else {
        let c = dot(d1, r);
        if e <= epsilon {
            t = 0.0;
            s = (-c / a).clamp(0.0, 1.0);
        } else {
            let b = dot(d1, d2);
            let denominator = a * e - b * b;
            s = if denominator != 0.0 {
                ((b * f - c * e) / denominator).clamp(0.0, 1.0)
            } else {
                0.0
            };
            t = (b * s + f) / e;
            if t < 0.0 {
                t = 0.0;
                s = (-c / a).clamp(0.0, 1.0);
            } else if t > 1.0 {
                t = 1.0;
                s = ((b - c) / a).clamp(0.0, 1.0);
            }
        }
    }
    (add(p1, scale(d1, s)), add(p2, scale(d2, t)))
}

fn edge_center(
    box_value: Obb3,
    axes: &[[f64; 3]; 3],
    edge_axis: usize,
    direction: [f64; 3],
) -> [f64; 3] {
    let mut center = box_value.center;
    for axis in 0..3 {
        if axis == edge_axis {
            continue;
        }
        let sign = if dot(direction, axes[axis]) >= 0.0 {
            1.0
        } else {
            -1.0
        };
        center = add(
            center,
            scale(axes[axis], sign * box_value.half_extents[axis]),
        );
    }
    center
}

/// Edge-edge contact: one point at the midpoint of the closest points between
/// the two support edges; penetration is the SAT overlap along the cross axis.
fn edge_manifold(a: Obb3, b: Obb3, best: SatAxis3, tolerance: f64) -> Option<ContactManifold3> {
    let SatFeature3::Edge(a_axis, b_axis) = best.feature else {
        return None;
    };
    if best.overlap < -tolerance {
        return None;
    }
    let a_axes = a.axes();
    let b_axes = b.axes();
    let normal = best.normal;
    let a_center = edge_center(a, &a_axes, a_axis, normal);
    let b_center = edge_center(b, &b_axes, b_axis, scale(normal, -1.0));
    let a_dir = scale(a_axes[a_axis], a.half_extents[a_axis]);
    let b_dir = scale(b_axes[b_axis], b.half_extents[b_axis]);
    let (a_point, b_point) = closest_points_segments(
        sub(a_center, a_dir),
        add(a_center, a_dir),
        sub(b_center, b_dir),
        add(b_center, b_dir),
    );
    let position = scale(add(a_point, b_point), 0.5);
    if !finite3(position) || !best.overlap.is_finite() {
        return None;
    }
    let mut points = [ContactPoint3 {
        position: [0.0; 3],
        penetration: 0.0,
    }; 4];
    points[0] = ContactPoint3 {
        position,
        penetration: best.overlap,
    };
    Some(ContactManifold3 {
        normal,
        points,
        count: 1,
    })
}

/// SAT manifold generator with an explicit border tolerance. Returns `None`
/// when the boxes are separated by more than `tolerance`.
#[must_use]
pub fn sat_manifold_with_tolerance(a: Obb3, b: Obb3, tolerance: f64) -> Option<ContactManifold3> {
    if !a.valid() || !b.valid() || !tolerance.is_finite() || tolerance < 0.0 {
        return None;
    }
    let best = sat_best_axis(a, b);
    if best.overlap < -tolerance {
        return None;
    }
    match best.feature {
        SatFeature3::FaceA(_) | SatFeature3::FaceB(_) => face_manifold(a, b, best, tolerance),
        SatFeature3::Edge(_, _) => edge_manifold(a, b, best, tolerance),
    }
}

/// SAT manifold when the boxes overlap or touch within the size-relative
/// tolerance.
#[must_use]
pub fn sat_manifold(a: Obb3, b: Obb3) -> Option<ContactManifold3> {
    if !a.valid() || !b.valid() {
        return None;
    }
    sat_manifold_with_tolerance(a, b, pair_tolerance_3d(a, b))
}

/// Size-relative contact tolerance for a sphere and an OBB.
#[must_use]
pub fn sphere_obb_tolerance(radius: f64, obb: Obb3) -> f64 {
    let extent = obb
        .half_extents
        .iter()
        .fold(radius.max(0.0), |best, value| best.max(*value));
    CONTACT_TOLERANCE_FACTOR * extent
}

/// Signed separating gap between a sphere (centre, radius) and an OBB: positive
/// when separated, negative when overlapping. A sphere centre inside the box
/// reports `-(radius + distance to the nearest face)`.
#[must_use]
pub fn sphere_obb_gap(center: [f64; 3], radius: f64, obb: Obb3) -> f64 {
    if !finite3(center) || !radius.is_finite() || radius <= 0.0 || !obb.valid() {
        return f64::INFINITY;
    }
    let local = obb.world_to_local(center);
    let clamped = [
        local[0].clamp(-obb.half_extents[0], obb.half_extents[0]),
        local[1].clamp(-obb.half_extents[1], obb.half_extents[1]),
        local[2].clamp(-obb.half_extents[2], obb.half_extents[2]),
    ];
    let distance = norm(sub(local, clamped));
    if distance > 0.0 {
        distance - radius
    } else {
        let face = (0..3)
            .map(|axis| obb.half_extents[axis] - local[axis].abs())
            .fold(f64::INFINITY, f64::min);
        -(radius + face)
    }
}

fn sphere_obb_contact(
    center: [f64; 3],
    radius: f64,
    obb: Obb3,
    tolerance: f64,
) -> Option<ContactManifold3> {
    let local = obb.world_to_local(center);
    let clamped = [
        local[0].clamp(-obb.half_extents[0], obb.half_extents[0]),
        local[1].clamp(-obb.half_extents[1], obb.half_extents[1]),
        local[2].clamp(-obb.half_extents[2], obb.half_extents[2]),
    ];
    let delta = sub(local, clamped);
    let distance = norm(delta);
    let mut points = [ContactPoint3 {
        position: [0.0; 3],
        penetration: 0.0,
    }; 4];
    if distance > 0.0 {
        if distance > radius + tolerance {
            return None;
        }
        // Normal from the sphere toward the box: `-(center - closest)`.
        let local_normal = scale(delta, -1.0 / distance);
        let world_normal = quat_rotate(obb.rotation, local_normal);
        let closest_world = obb.local_to_world(clamped);
        points[0] = ContactPoint3 {
            position: closest_world,
            penetration: radius - distance,
        };
        return Some(ContactManifold3 {
            normal: world_normal,
            points,
            count: 1,
        });
    }
    // Sphere centre inside the box: push out through the nearest face.
    let mut face_axis = 0usize;
    let mut face_distance = f64::INFINITY;
    for axis in 0..3 {
        let distance = obb.half_extents[axis] - local[axis].abs();
        if distance < face_distance {
            face_distance = distance;
            face_axis = axis;
        }
    }
    let sign = if local[face_axis] >= 0.0 { 1.0 } else { -1.0 };
    let mut surface_local = local;
    surface_local[face_axis] = sign * obb.half_extents[face_axis];
    let surface_world = obb.local_to_world(surface_local);
    let axes = obb.axes();
    let outward = scale(axes[face_axis], sign);
    let normal = scale(outward, -1.0);
    points[0] = ContactPoint3 {
        position: surface_world,
        penetration: radius + face_distance,
    };
    Some(ContactManifold3 {
        normal,
        points,
        count: 1,
    })
}

/// Sphere-OBB contact manifold with an explicit border tolerance. The normal
/// points from the sphere toward the box; the single contact point lies on the
/// box surface.
#[must_use]
pub fn sphere_obb_manifold_with_tolerance(
    center: [f64; 3],
    radius: f64,
    obb: Obb3,
    tolerance: f64,
) -> Option<ContactManifold3> {
    if !finite3(center)
        || !radius.is_finite()
        || radius <= 0.0
        || !obb.valid()
        || !tolerance.is_finite()
        || tolerance < 0.0
    {
        return None;
    }
    sphere_obb_contact(center, radius, obb, tolerance)
}

/// Sphere-OBB contact manifold when the shapes overlap or touch within the
/// size-relative tolerance.
#[must_use]
pub fn sphere_obb_manifold(center: [f64; 3], radius: f64, obb: Obb3) -> Option<ContactManifold3> {
    if !finite3(center) || !radius.is_finite() || radius <= 0.0 || !obb.valid() {
        return None;
    }
    sphere_obb_manifold_with_tolerance(center, radius, obb, sphere_obb_tolerance(radius, obb))
}

/// Returns true when a sphere overlaps or touches an OBB
/// (`sphere_obb_gap <= 0`).
#[must_use]
pub fn overlap_sphere_obb_3d(center: [f64; 3], radius: f64, obb: Obb3) -> bool {
    sphere_obb_gap(center, radius, obb) <= 0.0
}
