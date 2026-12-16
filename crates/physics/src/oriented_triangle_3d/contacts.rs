//! Exact contacts, proximity, gap and overlap helpers for oriented shapes
//! against triangles and a static triangle mesh.
//!
//! All contact normals point from the dynamic shape toward the triangle mesh.
//! Contact points sit at the midpoint of the overlap along the normal and are
//! ordered lexicographically by position, then penetration (up to four points
//! per shape/triangle pair). The static mesh is material-less; callers pass the
//! tolerance band explicitly or use the size-relative defaults shared with the
//! oriented cores.
use super::{CONTACT_SKIN_FACTOR, CONTACT_TOLERANCE_FACTOR, MIN_TRIANGLE_AREA_FACTOR};
use crate::math::{add, cross, dot, finite3, norm, scale, sub};
use crate::oriented_3d::Obb3;
use crate::oriented_capsule_3d::OrientedCapsule3;
use crate::oriented_composite_3d::{CompositeWorldShape, OrientedCompositeBody3D};
use crate::triangle_3d::{
    StaticTriangle3D, closest_point_on_triangle, closest_point_segment_triangle,
};

/// Tolerance for accepting a triangle as non-degenerate in direct contact
/// queries (matches mesh validation).
const TRIANGLE_AREA_EPSILON: f64 = MIN_TRIANGLE_AREA_FACTOR;
/// Tolerance for parallel edge cross products in the box-triangle SAT.
const CROSS_AXIS_EPSILON: f64 = 1e-9;
/// Segment/triangle distance below which the capsule core touches the triangle.
const TOUCH_DISTANCE: f64 = 1e-12;
/// Bisection steps used to bracket capsule contact-band and flat intervals.
const BISECTION_STEPS: usize = 48;

/// One world-space contact point against a triangle.
///
/// `penetration` is positive for overlap and negative inside the contact
/// tolerance band (a resting gap).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriangleContactPoint {
    pub position: [f64; 3],
    pub penetration: f64,
}

impl Default for TriangleContactPoint {
    fn default() -> Self {
        Self {
            position: [0.0; 3],
            penetration: 0.0,
        }
    }
}

/// Up to four contact points for one shape against one triangle.
///
/// `normal` is a unit vector pointing from the shape toward the triangle, so a
/// positive normal impulse moves the shape along `-normal`. `points[..count]`
/// are ordered lexicographically by position, then penetration (ties keep the
/// lower position).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriangleContactManifold {
    pub normal: [f64; 3],
    pub points: [TriangleContactPoint; 4],
    pub count: usize,
}

impl TriangleContactManifold {
    /// Active contact points in deterministic order.
    #[must_use]
    pub fn points(&self) -> &[TriangleContactPoint] {
        &self.points[..self.count]
    }
}

/// One mesh-level contact: the triangle hit by one shape (or composite part)
/// and its manifold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshContact {
    /// Hit triangle index.
    pub triangle: usize,
    /// Composite part index; `None` for single-shape queries.
    pub part: Option<usize>,
    /// Contact manifold for that triangle.
    pub manifold: TriangleContactManifold,
}

/// One composite part contact against a single triangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartContact {
    /// Part index in the composite's part list.
    pub part: usize,
    /// Contact manifold for that part.
    pub manifold: TriangleContactManifold,
}

/// Validated triangle geometry used by the contact routines.
#[derive(Clone, Copy, Debug)]
pub(super) struct TriGeom {
    pub(super) a: [f64; 3],
    pub(super) b: [f64; 3],
    pub(super) c: [f64; 3],
    /// Unit winding normal `(b - a) x (c - a)`.
    pub(super) normal: [f64; 3],
    /// Triangle edges `a->b`, `b->c`, `c->a`.
    pub(super) edges: [[f64; 3]; 3],
    /// Longest edge length.
    pub(super) extent: f64,
}

pub(super) fn tri_geom(triangle: &StaticTriangle3D) -> Option<TriGeom> {
    let a = triangle.a;
    let b = triangle.b;
    let c = triangle.c;
    if !finite3(a) || !finite3(b) || !finite3(c) {
        return None;
    }
    let e0 = sub(b, a);
    let e1 = sub(c, a);
    let raw = cross(e0, e1);
    let area2 = norm(raw);
    let longest = norm(e0).max(norm(sub(c, b))).max(norm(sub(a, c)));
    if !area2.is_finite() || !longest.is_finite() || longest <= 0.0 {
        return None;
    }
    if area2 <= TRIANGLE_AREA_EPSILON * longest * longest {
        return None;
    }
    let normal = scale(raw, area2.recip());
    if !finite3(normal) {
        return None;
    }
    Some(TriGeom {
        a,
        b,
        c,
        normal,
        edges: [sub(b, a), sub(c, b), sub(a, c)],
        extent: longest,
    })
}

pub(super) fn shape_rotation_radius(shape: CompositeWorldShape) -> f64 {
    match shape {
        CompositeWorldShape::Box(obb) => {
            obb.half_extents[0] + obb.half_extents[1] + obb.half_extents[2]
        }
        CompositeWorldShape::Capsule(capsule) => capsule.half_segment,
        CompositeWorldShape::Sphere { .. } => 0.0,
    }
}

/// Radius of a sphere centred on the shape's reference centre that encloses
/// the shape.
pub(super) fn shape_bounding_radius(shape: CompositeWorldShape) -> f64 {
    match shape {
        CompositeWorldShape::Box(obb) => norm(obb.half_extents),
        CompositeWorldShape::Capsule(capsule) => capsule.half_segment + capsule.radius,
        CompositeWorldShape::Sphere { radius, .. } => radius,
    }
}

/// Size-relative base tolerance for a shape/triangle pair:
/// `CONTACT_TOLERANCE_FACTOR * max(shape extent, longest triangle edge, 1)`.
///
/// Returns `f64::INFINITY` for invalid geometry.
#[must_use]
pub fn triangle_tolerance(shape: CompositeWorldShape, triangle: &StaticTriangle3D) -> f64 {
    if !shape.valid() {
        return f64::INFINITY;
    }
    let Some(geom) = tri_geom(triangle) else {
        return f64::INFINITY;
    };
    CONTACT_TOLERANCE_FACTOR * shape.max_extent().max(geom.extent).max(1.0)
}

/// Solver contact tolerance for a shape/triangle pair: the size-relative base
/// tolerance, widened to the contact skin `CONTACT_SKIN_FACTOR * min_feature`.
///
/// Returns `f64::INFINITY` for invalid geometry.
#[must_use]
pub fn triangle_contact_tolerance(shape: CompositeWorldShape, triangle: &StaticTriangle3D) -> f64 {
    let base = triangle_tolerance(shape, triangle);
    if !base.is_finite() {
        return base;
    }
    base.max(CONTACT_SKIN_FACTOR * shape.min_feature())
}

/// Near-contact band used by continuous stepping: the contact tolerance plus
/// one contact skin (`CONTACT_SKIN_FACTOR * min_feature`).
///
/// Returns `f64::INFINITY` for invalid geometry.
#[must_use]
pub fn triangle_contact_band(shape: CompositeWorldShape, triangle: &StaticTriangle3D) -> f64 {
    let tolerance = triangle_contact_tolerance(shape, triangle);
    if !tolerance.is_finite() {
        return tolerance;
    }
    tolerance + CONTACT_SKIN_FACTOR * shape.min_feature()
}

fn point_order(a: &TriangleContactPoint, b: &TriangleContactPoint) -> std::cmp::Ordering {
    a.position[0]
        .total_cmp(&b.position[0])
        .then_with(|| a.position[1].total_cmp(&b.position[1]))
        .then_with(|| a.position[2].total_cmp(&b.position[2]))
        .then_with(|| a.penetration.total_cmp(&b.penetration))
}

/// Merges near-duplicate candidates, keeps at most four deepest points and
/// orders them deterministically by position.
fn finish_manifold(
    normal: [f64; 3],
    candidates: &[TriangleContactPoint],
    extent: f64,
) -> Option<TriangleContactManifold> {
    if !finite3(normal) {
        return None;
    }
    let merge = 1e-9 * extent.max(1.0);
    let mut merged: Vec<TriangleContactPoint> = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        if !finite3(candidate.position) || !candidate.penetration.is_finite() {
            continue;
        }
        if merged.iter().any(|existing| {
            let delta = sub(existing.position, candidate.position);
            dot(delta, delta) <= merge * merge
        }) {
            continue;
        }
        merged.push(*candidate);
        if merged.len() == 16 {
            break;
        }
    }
    if merged.is_empty() {
        return None;
    }
    if merged.len() > 4 {
        merged.sort_by(|left, right| {
            right
                .penetration
                .total_cmp(&left.penetration)
                .then_with(|| point_order(left, right))
        });
        merged.truncate(4);
    }
    merged.sort_by(point_order);
    let mut points = [TriangleContactPoint::default(); 4];
    let count = merged.len();
    points[..count].copy_from_slice(&merged);
    Some(TriangleContactManifold {
        normal,
        points,
        count,
    })
}

fn single_manifold(
    normal: [f64; 3],
    position: [f64; 3],
    penetration: f64,
    extent: f64,
) -> Option<TriangleContactManifold> {
    finish_manifold(
        normal,
        &[TriangleContactPoint {
            position,
            penetration,
        }],
        extent,
    )
}

fn closest_point_on_segment_3d(point: [f64; 3], start: [f64; 3], end: [f64; 3]) -> [f64; 3] {
    let direction = sub(end, start);
    let length_squared = dot(direction, direction);
    if length_squared == 0.0 {
        return start;
    }
    let t = (dot(sub(point, start), direction) / length_squared).clamp(0.0, 1.0);
    add(start, scale(direction, t))
}

fn closest_points_segments(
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

fn plane_side_normal(center: [f64; 3], geom: &TriGeom) -> [f64; 3] {
    let signed = dot(sub(center, geom.a), geom.normal);
    if signed >= 0.0 {
        scale(geom.normal, -1.0)
    } else {
        geom.normal
    }
}

// ---------------------------------------------------------------------------
// Sphere
// ---------------------------------------------------------------------------

fn sphere_proximity_geom(center: [f64; 3], radius: f64, geom: &TriGeom) -> ([f64; 3], f64) {
    let closest = closest_point_on_triangle(center, geom.a, geom.b, geom.c);
    let delta = sub(closest, center);
    let distance = norm(delta);
    if distance > 0.0 {
        (scale(delta, distance.recip()), distance - radius)
    } else {
        (plane_side_normal(center, geom), -radius)
    }
}

fn sphere_contact_geom(
    center: [f64; 3],
    radius: f64,
    geom: &TriGeom,
    tolerance: f64,
) -> Option<TriangleContactManifold> {
    let closest = closest_point_on_triangle(center, geom.a, geom.b, geom.c);
    let delta = sub(closest, center);
    let distance = norm(delta);
    if distance > radius + tolerance {
        return None;
    }
    let extent = radius.max(geom.extent).max(1.0);
    let (normal, position) = if distance > 0.0 {
        let normal = scale(delta, distance.recip());
        (
            normal,
            add(center, scale(normal, 0.5 * (radius + distance))),
        )
    } else {
        let normal = plane_side_normal(center, geom);
        (normal, add(center, scale(normal, 0.5 * radius)))
    };
    single_manifold(normal, position, radius - distance, extent)
}

/// Signed separating gap between a sphere and a triangle: positive separated,
/// zero touching, negative overlapping (`-radius` when the centre lies on the
/// triangle). Invalid geometry or a non-positive radius returns `f64::INFINITY`.
#[must_use]
pub fn sphere_triangle_gap(center: [f64; 3], radius: f64, triangle: &StaticTriangle3D) -> f64 {
    if !finite3(center) || !radius.is_finite() || radius <= 0.0 {
        return f64::INFINITY;
    }
    let Some(geom) = tri_geom(triangle) else {
        return f64::INFINITY;
    };
    sphere_proximity_geom(center, radius, &geom).1
}

/// Sphere/triangle contact manifold with an explicit tolerance band. The
/// normal points from the sphere toward the triangle; the single point lies at
/// the midpoint of the overlap along the normal.
#[must_use]
pub fn sphere_triangle_contact_with_tolerance(
    center: [f64; 3],
    radius: f64,
    triangle: &StaticTriangle3D,
    tolerance: f64,
) -> Option<TriangleContactManifold> {
    if !finite3(center)
        || !radius.is_finite()
        || radius <= 0.0
        || !tolerance.is_finite()
        || tolerance < 0.0
    {
        return None;
    }
    let geom = tri_geom(triangle)?;
    sphere_contact_geom(center, radius, &geom, tolerance)
}

/// Sphere/triangle contact using the size-relative base tolerance from
/// [`triangle_tolerance`].
#[must_use]
pub fn sphere_triangle_contact(
    center: [f64; 3],
    radius: f64,
    triangle: &StaticTriangle3D,
) -> Option<TriangleContactManifold> {
    if !finite3(center) || !radius.is_finite() || radius <= 0.0 {
        return None;
    }
    let tolerance = triangle_tolerance(CompositeWorldShape::Sphere { center, radius }, triangle);
    sphere_triangle_contact_with_tolerance(center, radius, triangle, tolerance)
}

/// True when a sphere overlaps or touches a triangle (`gap <= 0`).
#[must_use]
pub fn sphere_overlaps_triangle(
    center: [f64; 3],
    radius: f64,
    triangle: &StaticTriangle3D,
) -> bool {
    sphere_triangle_gap(center, radius, triangle) <= 0.0
}

// ---------------------------------------------------------------------------
// Capsule
// ---------------------------------------------------------------------------

fn capsule_proximity_geom(
    capsule: OrientedCapsule3,
    triangle: &StaticTriangle3D,
    geom: &TriGeom,
) -> ([f64; 3], f64) {
    let (start, end) = capsule.endpoints();
    let (on_segment, on_triangle) = closest_point_segment_triangle(start, end, triangle);
    let delta = sub(on_triangle, on_segment);
    let distance = norm(delta);
    if distance > TOUCH_DISTANCE {
        (scale(delta, distance.recip()), distance - capsule.radius)
    } else {
        (plane_side_normal(capsule.center, geom), -capsule.radius)
    }
}

/// Signed separating gap between an oriented capsule and a triangle: the core
/// segment-triangle distance minus the capsule radius. Valid for a capsule
/// whose core touches or crosses the triangle (`-radius` when the core
/// intersects the triangle).
#[must_use]
pub fn capsule_triangle_gap(capsule: OrientedCapsule3, triangle: &StaticTriangle3D) -> f64 {
    if !capsule.valid() {
        return f64::INFINITY;
    }
    let Some(geom) = tri_geom(triangle) else {
        return f64::INFINITY;
    };
    capsule_proximity_geom(capsule, triangle, &geom).1
}

/// Bisects the boundary of `dist2(t) <= threshold` between a known inside
/// parameter and an outside endpoint.
fn bracket_interval(dist2: impl Fn(f64) -> f64, seed: f64, threshold: f64) -> (f64, f64) {
    let left = if dist2(0.0) <= threshold {
        0.0
    } else {
        let mut outside = 0.0;
        let mut inside = seed;
        for _ in 0..BISECTION_STEPS {
            let middle = 0.5 * (outside + inside);
            if dist2(middle) <= threshold {
                inside = middle;
            } else {
                outside = middle;
            }
        }
        inside
    };
    let right = if dist2(1.0) <= threshold {
        1.0
    } else {
        let mut inside = seed;
        let mut outside = 1.0;
        for _ in 0..BISECTION_STEPS {
            let middle = 0.5 * (inside + outside);
            if dist2(middle) <= threshold {
                inside = middle;
            } else {
                outside = middle;
            }
        }
        inside
    };
    (left.min(seed).max(0.0), right.max(seed).min(1.0))
}

/// Capsule/triangle contact manifold with an explicit tolerance band.
///
/// The capsule core is treated as a segment; the closest segment-triangle pair
/// covers face, edge and vertex features. A core that touches or crosses the
/// triangle emits one point along the triangle normal on the capsule centre's
/// side with penetration `radius`. Otherwise up to two points are emitted at
/// the ends of the flat minimizing interval (a capsule resting along a face or
/// edge), or at the closest core point plus the far contact-band end so a
/// slightly tilted capsule settles flat; points are ordered by position.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn capsule_triangle_contact_with_tolerance(
    capsule: OrientedCapsule3,
    triangle: &StaticTriangle3D,
    tolerance: f64,
) -> Option<TriangleContactManifold> {
    if !capsule.valid() || !tolerance.is_finite() || tolerance < 0.0 {
        return None;
    }
    let geom = tri_geom(triangle)?;
    if capsule.half_segment == 0.0 {
        return sphere_contact_geom(capsule.center, capsule.radius, &geom, tolerance);
    }
    let (start, end) = capsule.endpoints();
    let direction = sub(end, start);
    let segment_length = norm(direction);
    if segment_length <= 0.0 || !segment_length.is_finite() {
        return sphere_contact_geom(capsule.center, capsule.radius, &geom, tolerance);
    }
    let extent = (capsule.half_segment + capsule.radius)
        .max(geom.extent)
        .max(1.0);
    let merge = 1e-9 * extent;
    let touch_eps = TOUCH_DISTANCE * extent;
    let (on_segment, on_triangle) = closest_point_segment_triangle(start, end, triangle);
    let seed_t = (dot(sub(on_segment, start), direction) / (segment_length * segment_length))
        .clamp(0.0, 1.0);
    let seed_delta = sub(on_triangle, on_segment);
    let seed_distance = norm(seed_delta);
    if seed_distance > capsule.radius + tolerance {
        return None;
    }
    if seed_distance <= touch_eps {
        let normal = plane_side_normal(capsule.center, &geom);
        let position = add(on_segment, scale(normal, 0.5 * capsule.radius));
        return single_manifold(normal, position, capsule.radius, extent);
    }

    let point_at = |t: f64| -> [f64; 3] { add(start, scale(direction, t)) };
    let distance_squared = |t: f64| -> f64 {
        let point = point_at(t);
        let closest = closest_point_on_triangle(point, geom.a, geom.b, geom.c);
        let delta = sub(point, closest);
        dot(delta, delta)
    };
    let contact_at = |t: f64| -> Option<([f64; 3], [f64; 3], f64)> {
        let point = point_at(t);
        let closest = closest_point_on_triangle(point, geom.a, geom.b, geom.c);
        let delta = sub(closest, point);
        let distance = norm(delta);
        if distance <= touch_eps {
            return None;
        }
        let normal = scale(delta, distance.recip());
        let penetration = capsule.radius - distance;
        if penetration < -tolerance - 1e-9 * extent {
            return None;
        }
        let position = add(point, scale(normal, 0.5 * (capsule.radius + distance)));
        if !finite3(position) || !finite3(normal) || !penetration.is_finite() {
            return None;
        }
        Some((position, normal, penetration))
    };

    let seed_squared = distance_squared(seed_t);
    let band_radius = capsule.radius + tolerance;
    let band_threshold = band_radius * band_radius * (1.0 + 1e-12) + 1e-15 * extent * extent;
    if seed_squared > band_threshold {
        // The closest-pair helper can land a hair outside the band after
        // rounding; fall back to the seed contact.
        let (position, normal, penetration) = contact_at(seed_t)?;
        return single_manifold(normal, position, penetration, extent);
    }
    let band = bracket_interval(distance_squared, seed_t, band_threshold);
    let flat_threshold = seed_squared + 1e-12 * extent * extent;
    let flat = bracket_interval(distance_squared, seed_t, flat_threshold);
    let (first_t, second_t) = if (flat.1 - flat.0) * segment_length > merge {
        (flat.0, flat.1)
    } else {
        let far_t = if seed_t - band.0 >= band.1 - seed_t {
            band.0
        } else {
            band.1
        };
        if seed_t <= far_t {
            (seed_t, far_t)
        } else {
            (far_t, seed_t)
        }
    };
    if (second_t - first_t) * segment_length > merge
        && let (
            Some((first_position, first_normal, first_penetration)),
            Some((second_position, second_normal, second_penetration)),
        ) = (contact_at(first_t), contact_at(second_t))
        && dot(first_normal, second_normal) > 1.0 - 1e-4
        && let Some(normal) = normalize3(add(first_normal, second_normal))
    {
        let manifold = finish_manifold(
            normal,
            &[
                TriangleContactPoint {
                    position: first_position,
                    penetration: first_penetration,
                },
                TriangleContactPoint {
                    position: second_position,
                    penetration: second_penetration,
                },
            ],
            extent,
        );
        if manifold.is_some() {
            return manifold;
        }
    }
    let (position, normal, penetration) = contact_at(seed_t).or_else(|| {
        let normal = scale(seed_delta, seed_distance.recip());
        let penetration = capsule.radius - seed_distance;
        let position = add(
            on_segment,
            scale(normal, 0.5 * (capsule.radius + seed_distance)),
        );
        Some((position, normal, penetration))
    })?;
    single_manifold(normal, position, penetration, extent)
}

fn normalize3(vector: [f64; 3]) -> Option<[f64; 3]> {
    let length = norm(vector);
    (length.is_finite() && length > 0.0).then(|| scale(vector, length.recip()))
}

/// Capsule/triangle contact using the size-relative base tolerance.
#[must_use]
pub fn capsule_triangle_contact(
    capsule: OrientedCapsule3,
    triangle: &StaticTriangle3D,
) -> Option<TriangleContactManifold> {
    if !capsule.valid() {
        return None;
    }
    let tolerance = triangle_tolerance(CompositeWorldShape::Capsule(capsule), triangle);
    capsule_triangle_contact_with_tolerance(capsule, triangle, tolerance)
}

/// True when an oriented capsule overlaps or touches a triangle
/// (`gap <= 0`).
#[must_use]
pub fn capsule_overlaps_triangle(capsule: OrientedCapsule3, triangle: &StaticTriangle3D) -> bool {
    capsule_triangle_gap(capsule, triangle) <= 0.0
}

// ---------------------------------------------------------------------------
// Oriented box (OBB) vs triangle: 13-axis SAT and feature manifolds
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
enum TriSatFeature {
    BoxFace(usize),
    TriangleFace,
    Edge(usize, usize),
}

#[derive(Clone, Copy, Debug)]
struct TriSatAxis {
    normal: [f64; 3],
    overlap: f64,
    feature: TriSatFeature,
}

fn project_box_radius(box_axes: &[[f64; 3]; 3], half_extents: [f64; 3], axis: [f64; 3]) -> f64 {
    half_extents[0] * dot(box_axes[0], axis).abs()
        + half_extents[1] * dot(box_axes[1], axis).abs()
        + half_extents[2] * dot(box_axes[2], axis).abs()
}

#[allow(clippy::too_many_arguments)]
fn consider_tri_axis(
    best: &mut TriSatAxis,
    axis: [f64; 3],
    box_center: [f64; 3],
    box_axes: &[[f64; 3]; 3],
    half_extents: [f64; 3],
    geom: &TriGeom,
    feature: TriSatFeature,
) {
    let first = dot(geom.a, axis);
    let second = dot(geom.b, axis);
    let third = dot(geom.c, axis);
    let minimum = first.min(second).min(third);
    let maximum = first.max(second).max(third);
    let tri_center = 0.5 * (minimum + maximum);
    let tri_half = 0.5 * (maximum - minimum);
    let offset = tri_center - dot(box_center, axis);
    let radius = project_box_radius(box_axes, half_extents, axis);
    let overlap = radius + tri_half - offset.abs();
    if !overlap.is_finite() {
        return;
    }
    if overlap < best.overlap {
        let sign = if offset >= 0.0 { 1.0 } else { -1.0 };
        *best = TriSatAxis {
            normal: scale(axis, sign),
            overlap,
            feature,
        };
    }
}

/// Minimum-overlap 13-axis SAT between an OBB and a triangle: three box face
/// axes, the triangle plane normal and the nine box-edge/triangle-edge cross
/// products, in that deterministic order (ties keep the earlier axis).
fn obb_triangle_sat(obb: Obb3, geom: &TriGeom) -> TriSatAxis {
    let box_axes = obb.axes();
    let half = obb.half_extents;
    let mut best = TriSatAxis {
        normal: [1.0, 0.0, 0.0],
        overlap: f64::INFINITY,
        feature: TriSatFeature::BoxFace(0),
    };
    for (index, axis) in box_axes.iter().enumerate() {
        consider_tri_axis(
            &mut best,
            *axis,
            obb.center,
            &box_axes,
            half,
            geom,
            TriSatFeature::BoxFace(index),
        );
    }
    consider_tri_axis(
        &mut best,
        geom.normal,
        obb.center,
        &box_axes,
        half,
        geom,
        TriSatFeature::TriangleFace,
    );
    for (box_index, box_axis) in box_axes.iter().enumerate() {
        for (edge_index, edge) in geom.edges.iter().enumerate() {
            let raw = cross(*box_axis, *edge);
            let length = norm(raw);
            if !length.is_finite() || length <= CROSS_AXIS_EPSILON {
                continue;
            }
            consider_tri_axis(
                &mut best,
                scale(raw, length.recip()),
                obb.center,
                &box_axes,
                half,
                geom,
                TriSatFeature::Edge(box_index, edge_index),
            );
        }
    }
    best
}

fn obb_triangle_proximity_geom(obb: Obb3, geom: &TriGeom) -> ([f64; 3], f64) {
    let sat = obb_triangle_sat(obb, geom);
    (sat.normal, -sat.overlap)
}

/// Signed separating gap between an OBB and a triangle: the negated 13-axis
/// SAT minimum overlap. Positive separated, zero touching, negative
/// overlapping. Invalid geometry returns `f64::INFINITY`.
#[must_use]
pub fn obb_triangle_gap(obb: Obb3, triangle: &StaticTriangle3D) -> f64 {
    if !obb.valid() {
        return f64::INFINITY;
    }
    let Some(geom) = tri_geom(triangle) else {
        return f64::INFINITY;
    };
    obb_triangle_proximity_geom(obb, &geom).1
}

#[derive(Clone, Copy)]
struct Polygon {
    points: [[f64; 3]; 10],
    count: usize,
}

impl Polygon {
    fn from_points(points: &[[f64; 3]]) -> Self {
        let mut polygon = Self {
            points: [[0.0; 3]; 10],
            count: 0,
        };
        for &point in points {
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

/// Clips a convex polygon to `dot(p - origin, axis) <= bound`.
fn clip_polygon(
    polygon: Polygon,
    axis: [f64; 3],
    origin: [f64; 3],
    bound: f64,
    epsilon: f64,
) -> Polygon {
    let mut out = Polygon {
        points: [[0.0; 3]; 10],
        count: 0,
    };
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

/// Reference face is a box face: clips the triangle against the four side
/// planes of the reference face rectangle.
fn box_face_candidates(
    obb: Obb3,
    geom: &TriGeom,
    sat: &TriSatAxis,
    face_axis: usize,
    tolerance: f64,
    extent: f64,
) -> Vec<TriangleContactPoint> {
    let axes = obb.axes();
    let half = obb.half_extents;
    let ref_normal = sat.normal;
    let sign = if dot(axes[face_axis], ref_normal) >= 0.0 {
        1.0
    } else {
        -1.0
    };
    let ref_half = half[face_axis];
    let tangent_1 = (face_axis + 1) % 3;
    let tangent_2 = (face_axis + 2) % 3;
    let epsilon = 1e-9 * extent;
    let mut polygon = Polygon::from_points(&[geom.a, geom.b, geom.c]);
    let planes = [
        (axes[tangent_1], half[tangent_1]),
        (scale(axes[tangent_1], -1.0), half[tangent_1]),
        (axes[tangent_2], half[tangent_2]),
        (scale(axes[tangent_2], -1.0), half[tangent_2]),
    ];
    for (plane_axis, bound) in planes {
        polygon = clip_polygon(polygon, plane_axis, obb.center, bound, epsilon);
        if polygon.count == 0 {
            break;
        }
    }
    let mut candidates = Vec::new();
    for point in polygon.points.iter().take(polygon.count) {
        let penetration = ref_half - sign * dot(sub(*point, obb.center), axes[face_axis]);
        if penetration.is_finite() && penetration >= -tolerance {
            let position = add(*point, scale(ref_normal, 0.5 * penetration));
            candidates.push(TriangleContactPoint {
                position,
                penetration,
            });
        }
    }
    candidates
}

/// Reference face is the triangle: clips the box's support face against the
/// three side planes of the triangle (an infinite triangular prism).
fn triangle_face_candidates(
    obb: Obb3,
    geom: &TriGeom,
    sat: &TriSatAxis,
    tolerance: f64,
    extent: f64,
) -> Vec<TriangleContactPoint> {
    let axes = obb.axes();
    let half = obb.half_extents;
    let normal = sat.normal;
    let mut face_axis = 0usize;
    let mut face_sign = 1.0_f64;
    let mut best_alignment = -1.0_f64;
    for (index, axis) in axes.iter().enumerate() {
        let alignment = dot(*axis, normal);
        if alignment.abs() > best_alignment {
            best_alignment = alignment.abs();
            face_axis = index;
            face_sign = if alignment >= 0.0 { 1.0 } else { -1.0 };
        }
    }
    let face_center = add(
        obb.center,
        scale(axes[face_axis], face_sign * half[face_axis]),
    );
    let tangent_1 = (face_axis + 1) % 3;
    let tangent_2 = (face_axis + 2) % 3;
    let u1 = scale(axes[tangent_1], half[tangent_1]);
    let u2 = scale(axes[tangent_2], half[tangent_2]);
    let quad = [
        sub(sub(face_center, u1), u2),
        add(sub(face_center, u2), u1),
        add(add(face_center, u1), u2),
        add(sub(face_center, u1), u2),
    ];
    let epsilon = 1e-9 * extent;
    let mut polygon = Polygon::from_points(&quad);
    let edge_starts = [geom.a, geom.b, geom.c];
    for (edge_index, start) in edge_starts.iter().enumerate() {
        let outward = cross(geom.edges[edge_index], geom.normal);
        polygon = clip_polygon(polygon, outward, *start, 0.0, epsilon);
        if polygon.count == 0 {
            break;
        }
    }
    let mut candidates = Vec::new();
    for point in polygon.points.iter().take(polygon.count) {
        let penetration = dot(sub(*point, geom.a), normal);
        if penetration.is_finite() && penetration >= -tolerance {
            let position = sub(*point, scale(normal, 0.5 * penetration));
            candidates.push(TriangleContactPoint {
                position,
                penetration,
            });
        }
    }
    candidates
}

/// Edge-edge feature: closest points between the box support edge and the
/// triangle support edge (or vertex).
fn edge_candidates(
    obb: Obb3,
    geom: &TriGeom,
    sat: &TriSatAxis,
    box_axis: usize,
    tri_edge: usize,
    extent: f64,
) -> Vec<TriangleContactPoint> {
    let axes = obb.axes();
    let normal = sat.normal;
    let mut center = obb.center;
    for axis in 0..3 {
        if axis == box_axis {
            continue;
        }
        let sign = if dot(axes[axis], normal) >= 0.0 {
            1.0
        } else {
            -1.0
        };
        center = add(center, scale(axes[axis], sign * obb.half_extents[axis]));
    }
    let half_direction = scale(axes[box_axis], obb.half_extents[box_axis]);
    let box_start = sub(center, half_direction);
    let box_end = add(center, half_direction);
    let (first, second, third) = match tri_edge {
        0 => (geom.a, geom.b, geom.c),
        1 => (geom.b, geom.c, geom.a),
        _ => (geom.c, geom.a, geom.b),
    };
    let epsilon = 1e-12 * extent;
    let edge_projection = dot(first, normal);
    let third_projection = dot(third, normal);
    let position = if third_projection < edge_projection - epsilon {
        let on_box = closest_point_on_segment_3d(third, box_start, box_end);
        scale(add(third, on_box), 0.5)
    } else {
        let (on_box, on_triangle) = closest_points_segments(box_start, box_end, first, second);
        scale(add(on_box, on_triangle), 0.5)
    };
    vec![TriangleContactPoint {
        position,
        penetration: sat.overlap,
    }]
}

/// Feature-independent fallback candidates: triangle vertices inside the box,
/// box vertices whose projection lies inside the triangle and box-edge /
/// triangle-plane crossings inside the triangle.
#[allow(clippy::too_many_lines)]
fn fallback_candidates(
    obb: Obb3,
    geom: &TriGeom,
    sat: &TriSatAxis,
    tolerance: f64,
    extent: f64,
) -> Vec<TriangleContactPoint> {
    let epsilon = 1e-9 * extent;
    let mut candidates = Vec::new();
    for vertex in [geom.a, geom.b, geom.c] {
        let local = obb.world_to_local(vertex);
        let clamped = [
            local[0].clamp(-obb.half_extents[0], obb.half_extents[0]),
            local[1].clamp(-obb.half_extents[1], obb.half_extents[1]),
            local[2].clamp(-obb.half_extents[2], obb.half_extents[2]),
        ];
        let delta = sub(local, clamped);
        if dot(delta, delta) <= tolerance * tolerance {
            candidates.push(TriangleContactPoint {
                position: vertex,
                penetration: sat.overlap,
            });
        }
    }
    let side_planes = [
        (geom.a, cross(geom.edges[0], geom.normal)),
        (geom.b, cross(geom.edges[1], geom.normal)),
        (geom.c, cross(geom.edges[2], geom.normal)),
    ];
    let projection_inside = |point: [f64; 3]| -> bool {
        side_planes
            .iter()
            .all(|(origin, outward)| dot(sub(point, *origin), *outward) <= epsilon)
    };
    for vertex in obb.vertices() {
        let signed = dot(sub(vertex, geom.a), geom.normal);
        let projected = sub(vertex, scale(geom.normal, signed));
        if projection_inside(projected) {
            candidates.push(TriangleContactPoint {
                position: projected,
                penetration: sat.overlap,
            });
        }
    }
    let vertices = obb.vertices();
    let edges = [
        (0, 1),
        (2, 3),
        (4, 5),
        (6, 7), // along local X
        (0, 2),
        (1, 3),
        (4, 6),
        (5, 7), // along local Y
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7), // along local Z
    ];
    for (first, second) in edges {
        let start = vertices[first];
        let end = vertices[second];
        let start_distance = dot(sub(start, geom.a), geom.normal);
        let end_distance = dot(sub(end, geom.a), geom.normal);
        if (start_distance > 0.0 && end_distance > 0.0)
            || (start_distance < 0.0 && end_distance < 0.0)
            || start_distance == end_distance
        {
            continue;
        }
        let t = start_distance / (start_distance - end_distance);
        let intersection = add(start, scale(sub(end, start), t));
        if projection_inside(intersection) {
            candidates.push(TriangleContactPoint {
                position: intersection,
                penetration: sat.overlap,
            });
        }
    }
    candidates
}

/// OBB/triangle contact manifold with an explicit tolerance band.
///
/// Uses the 13-axis SAT winning feature: a reference box face clips the
/// triangle against the face rectangle; a reference triangle plane clips the
/// box support face against the triangular prism; an edge-edge axis takes the
/// closest points of the support edges. A feature-independent fallback covers
/// deep overlaps where clipping produces no candidate. Returns `None` when the
/// SAT gap exceeds `tolerance`.
#[must_use]
pub fn obb_triangle_contact_with_tolerance(
    obb: Obb3,
    triangle: &StaticTriangle3D,
    tolerance: f64,
) -> Option<TriangleContactManifold> {
    if !obb.valid() || !tolerance.is_finite() || tolerance < 0.0 {
        return None;
    }
    let geom = tri_geom(triangle)?;
    let sat = obb_triangle_sat(obb, &geom);
    if sat.overlap < -tolerance {
        return None;
    }
    let extent = obb.half_extents[0]
        .max(obb.half_extents[1])
        .max(obb.half_extents[2])
        .max(geom.extent)
        .max(1.0);
    let candidates = match sat.feature {
        TriSatFeature::BoxFace(axis) => {
            box_face_candidates(obb, &geom, &sat, axis, tolerance, extent)
        }
        TriSatFeature::TriangleFace => {
            triangle_face_candidates(obb, &geom, &sat, tolerance, extent)
        }
        TriSatFeature::Edge(box_axis, tri_edge) => {
            edge_candidates(obb, &geom, &sat, box_axis, tri_edge, extent)
        }
    };
    if let Some(manifold) = finish_manifold(sat.normal, &candidates, extent) {
        return Some(manifold);
    }
    let fallback = fallback_candidates(obb, &geom, &sat, tolerance, extent);
    finish_manifold(sat.normal, &fallback, extent)
}

/// OBB/triangle contact using the size-relative base tolerance.
#[must_use]
pub fn obb_triangle_contact(
    obb: Obb3,
    triangle: &StaticTriangle3D,
) -> Option<TriangleContactManifold> {
    if !obb.valid() {
        return None;
    }
    let tolerance = triangle_tolerance(CompositeWorldShape::Box(obb), triangle);
    obb_triangle_contact_with_tolerance(obb, triangle, tolerance)
}

/// True when an OBB overlaps or touches a triangle (`gap <= 0`).
#[must_use]
pub fn obb_overlaps_triangle(obb: Obb3, triangle: &StaticTriangle3D) -> bool {
    obb_triangle_gap(obb, triangle) <= 0.0
}

// ---------------------------------------------------------------------------
// Unified shape dispatch and composite contacts
// ---------------------------------------------------------------------------

/// Signed separating gap between a world shape (box, capsule or sphere) and a
/// triangle. Positive separated, zero touching, negative overlapping. Invalid
/// geometry returns `f64::INFINITY`.
#[must_use]
pub fn shape_triangle_gap(shape: CompositeWorldShape, triangle: &StaticTriangle3D) -> f64 {
    match shape {
        CompositeWorldShape::Box(obb) => obb_triangle_gap(obb, triangle),
        CompositeWorldShape::Capsule(capsule) => capsule_triangle_gap(capsule, triangle),
        CompositeWorldShape::Sphere { center, radius } => {
            sphere_triangle_gap(center, radius, triangle)
        }
    }
}

/// Contact manifold between a world shape (box, capsule or sphere) and a
/// triangle with an explicit tolerance band.
#[must_use]
pub fn shape_triangle_contact_with_tolerance(
    shape: CompositeWorldShape,
    triangle: &StaticTriangle3D,
    tolerance: f64,
) -> Option<TriangleContactManifold> {
    match shape {
        CompositeWorldShape::Box(obb) => {
            obb_triangle_contact_with_tolerance(obb, triangle, tolerance)
        }
        CompositeWorldShape::Capsule(capsule) => {
            capsule_triangle_contact_with_tolerance(capsule, triangle, tolerance)
        }
        CompositeWorldShape::Sphere { center, radius } => {
            sphere_triangle_contact_with_tolerance(center, radius, triangle, tolerance)
        }
    }
}

/// Contact manifold between a world shape and a triangle using the
/// size-relative base tolerance.
#[must_use]
pub fn shape_triangle_contact(
    shape: CompositeWorldShape,
    triangle: &StaticTriangle3D,
) -> Option<TriangleContactManifold> {
    if !shape.valid() {
        return None;
    }
    let tolerance = triangle_tolerance(shape, triangle);
    shape_triangle_contact_with_tolerance(shape, triangle, tolerance)
}

/// True when a world shape overlaps or touches a triangle (`gap <= 0`).
#[must_use]
pub fn shape_overlaps_triangle(shape: CompositeWorldShape, triangle: &StaticTriangle3D) -> bool {
    shape_triangle_gap(shape, triangle) <= 0.0
}

/// `(gap, normal)` between a world shape and a triangle, where `normal` points
/// from the shape toward the triangle. `None` for invalid geometry.
pub(super) fn shape_triangle_proximity(
    shape: CompositeWorldShape,
    triangle: &StaticTriangle3D,
) -> Option<(f64, [f64; 3])> {
    if !shape.valid() {
        return None;
    }
    let geom = tri_geom(triangle)?;
    match shape {
        CompositeWorldShape::Box(obb) => {
            let (normal, gap) = obb_triangle_proximity_geom(obb, &geom);
            Some((gap, normal))
        }
        CompositeWorldShape::Capsule(capsule) => {
            let (normal, gap) = capsule_proximity_geom(capsule, triangle, &geom);
            Some((gap, normal))
        }
        CompositeWorldShape::Sphere { center, radius } => {
            let (normal, gap) = sphere_proximity_geom(center, radius, &geom);
            Some((gap, normal))
        }
    }
}

/// Contacts between every part of a dynamic composite and one triangle, in
/// ascending part order.
#[must_use]
pub fn composite_triangle_contacts(
    body: &OrientedCompositeBody3D,
    triangle: &StaticTriangle3D,
    tolerance: f64,
) -> Vec<PartContact> {
    let mut contacts = Vec::new();
    if !body.valid() || !tolerance.is_finite() || tolerance < 0.0 || tri_geom(triangle).is_none() {
        return contacts;
    }
    for (part_index, part) in body.shape.parts.iter().enumerate() {
        let shape = part.world_shape(body.center, body.orientation);
        if let Some(manifold) = shape_triangle_contact_with_tolerance(shape, triangle, tolerance) {
            contacts.push(PartContact {
                part: part_index,
                manifold,
            });
        }
    }
    contacts
}
