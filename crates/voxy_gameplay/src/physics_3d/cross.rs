//! Queries and runtime control for the shared 3D solver.
use super::*;
use glam::Vec3;
use physics::math::{add, scale, sub};
use physics::rigid_3d::Aabb3;
use physics::triangle_3d::closest_point_segment_triangle;

/// Closest raycast target category.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RaycastTarget {
    Static,
    Body(NodeId),
    Sphere(NodeId),
    Capsule(NodeId),
}

/// Closest scene-3D ray hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RaycastHit {
    pub target: RaycastTarget,
    /// Scene node for dynamic hits and for static boxes whose owner is known.
    pub owner: Option<NodeId>,
    pub distance: f64,
    pub normal: [f64; 3],
    pub point: [f64; 3],
}

impl Scene3dPhysics {
    /// Cast a ray against the full surface of each dynamic or static
    /// shape. From inside a closed shape, return the first positive exit.
    /// Normals always oppose the incident direction.
    /// # Errors
    /// Rejects nonfinite origin/direction, zero direction or a nonpositive
    /// distance budget.
    pub fn raycast(
        &self,
        origin: [f64; 3],
        direction: [f64; 3],
        max_distance: f64,
    ) -> Result<Option<RaycastHit>, GameplayError> {
        let direction = ray_direction(origin, direction, max_distance)?;
        let mut best: Option<RaycastHit> = None;
        let mut offer = |target, owner, hit: Option<(f64, [f64; 3])>| {
            let Some((distance, mut normal)) = hit else {
                return;
            };
            if !distance.is_finite()
                || distance <= 0.
                || distance > max_distance
                || best.is_some_and(|prev| prev.distance <= distance)
            {
                return;
            }
            if dot3(normal, direction) > 0. {
                normal = normal.map(|v| -v);
            }
            best = Some(RaycastHit {
                target,
                owner: Some(owner),
                distance,
                normal,
                point: std::array::from_fn(|i| direction[i].mul_add(distance, origin[i])),
            });
        };
        let cast = |center, half, radius| {
            physics::linear_3d::raycast_rounded_box(
                origin,
                direction,
                center,
                half,
                radius,
                max_distance,
            )
        };
        for (body, &owner) in self.statics.iter().zip(&self.static_owners) {
            offer(
                RaycastTarget::Static,
                owner,
                cast(body.center, body.half_extents, 0.),
            );
        }
        for (body, &owner) in self.sphere_statics.iter().zip(&self.sphere_static_owners) {
            offer(
                RaycastTarget::Static,
                owner,
                cast(body.center, [0.; 3], body.radius),
            );
        }
        for (body, &owner) in self.capsule_statics.iter().zip(&self.capsule_static_owners) {
            offer(
                RaycastTarget::Static,
                owner,
                cast(body.center, [0., body.half_height, 0.], body.radius),
            );
        }
        for (triangle, &owner) in self.triangles.iter().zip(&self.triangle_owners) {
            offer(
                RaycastTarget::Static,
                owner,
                ray_triangle(origin, direction, triangle),
            );
        }
        for entry in &self.bodies {
            let b = entry.body;
            offer(
                RaycastTarget::Body(entry.owner),
                entry.owner,
                cast(b.center, b.half_extents, 0.),
            );
        }
        for entry in &self.spheres {
            let b = entry.body;
            offer(
                RaycastTarget::Sphere(entry.owner),
                entry.owner,
                cast(b.center, [0.; 3], b.radius),
            );
        }
        for entry in &self.capsules {
            let b = entry.body;
            offer(
                RaycastTarget::Capsule(entry.owner),
                entry.owner,
                cast(b.center, [0., b.half_height, 0.], b.radius),
            );
        }
        Ok(best)
    }
}

fn ray_direction(
    origin: [f64; 3],
    direction: [f64; 3],
    max_distance: f64,
) -> Result<[f64; 3], GameplayError> {
    if !origin
        .iter()
        .chain(direction.iter())
        .all(|value| value.is_finite())
        || !max_distance.is_finite()
        || max_distance <= 0.0
    {
        return Err("invalid 3D ray".into());
    }
    let largest = direction.map(f64::abs).into_iter().fold(0., f64::max);
    if largest == 0. {
        return Err("invalid 3D ray".into());
    }
    let direction = direction.map(|x| x / largest);
    let length = physics::math::norm(direction);
    let direction = direction.map(|x| x / length);
    Ok(direction)
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn ray_triangle(
    origin: [f64; 3],
    direction: [f64; 3],
    triangle: &StaticTriangle3D,
) -> Option<(f64, [f64; 3])> {
    let edge1 = [
        triangle.b[0] - triangle.a[0],
        triangle.b[1] - triangle.a[1],
        triangle.b[2] - triangle.a[2],
    ];
    let edge2 = [
        triangle.c[0] - triangle.a[0],
        triangle.c[1] - triangle.a[1],
        triangle.c[2] - triangle.a[2],
    ];
    let p = [
        direction[1] * edge2[2] - direction[2] * edge2[1],
        direction[2] * edge2[0] - direction[0] * edge2[2],
        direction[0] * edge2[1] - direction[1] * edge2[0],
    ];
    let determinant = dot3(edge1, p);
    if determinant.abs() < 1e-12 {
        return None;
    }
    let inverse = 1.0 / determinant;
    let t = [
        origin[0] - triangle.a[0],
        origin[1] - triangle.a[1],
        origin[2] - triangle.a[2],
    ];
    let u = dot3(t, p) * inverse;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = [
        t[1] * edge1[2] - t[2] * edge1[1],
        t[2] * edge1[0] - t[0] * edge1[2],
        t[0] * edge1[1] - t[1] * edge1[0],
    ];
    let v = dot3(direction, q) * inverse;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let distance = dot3(edge2, q) * inverse;
    (distance > 1e-9).then_some((distance, triangle.normal()))
}

pub(super) fn collect_triangles(
    scene: &SceneGraph,
    out: &mut Vec<StaticTriangle3D>,
    owners: &mut Vec<NodeId>,
) -> Result<(), GameplayError> {
    for (owner, mesh) in scene.components::<TriangleMesh3D>() {
        if !mesh.valid() {
            return Err("invalid game.triangle-mesh-3d.v1 descriptor".into());
        }
        if !scene.active_in_hierarchy(owner)? {
            continue;
        }
        let world = scene.precise_world_matrix(owner)?;
        for triangle in &mesh.triangles {
            if out.len() >= 16_384 {
                return Err("3D triangle capacity exceeded".into());
            }
            let mut vertices = [[0.0_f64; 3]; 3];
            for (index, vertex) in triangle.iter().enumerate() {
                let point = world.transform_point3(Vec3::from_array(*vertex).as_dvec3());
                if !point.is_finite() {
                    return Err("non-finite 3D triangle transform".into());
                }
                vertices[index] = point.to_array();
            }
            out.push(
                StaticTriangle3D::new(vertices[0], vertices[1], vertices[2])
                    .map_err(str::to_owned)?,
            );
            owners.push(owner);
        }
    }
    Ok(())
}

/// One shape overlapping an overlap query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlapHit {
    pub target: RaycastTarget,
    pub owner: Option<NodeId>,
}

/// Relative border tolerance `64 * f64::EPSILON`, scaled by the largest
/// coordinate or extent in a pair. It is the relative constant used by the
/// 3D solver's contact tolerance and absorbs f64 rounding at an exact touch.
/// The tolerance is f64-relative only: it does not absorb f32 authoring or
/// scene-transform quantization, and extreme scales saturate to finite
/// values.
const OVERLAP_TOLERANCE: f64 = 64.0 * f64::EPSILON;

/// Largest accepted magnitude for a query centre component or a query
/// geometry magnitude (half extent, capsule half height or radius). It
/// matches the `1e6` coordinate bound used by `support::queries` and keeps
/// the relative tolerance band finite.
const MAX_OVERLAP_MAGNITUDE: f64 = 1e6;

/// Largest number of hits an overlap query may request.
const MAX_OVERLAP_RESULTS: usize = 4096;

fn valid_overlap_request(center: [f64; 3], max_results: usize) -> bool {
    center
        .iter()
        .all(|value| value.is_finite() && value.abs() <= MAX_OVERLAP_MAGNITUDE)
        && (1..=MAX_OVERLAP_RESULTS).contains(&max_results)
}

fn valid_overlap_extent(value: f64) -> bool {
    value.is_finite() && value > 0.0 && value <= MAX_OVERLAP_MAGNITUDE
}

fn valid_overlap_half_height(value: f64) -> bool {
    value.is_finite() && (0.0..=MAX_OVERLAP_MAGNITUDE).contains(&value)
}

/// Shape participating in an overlap query. A capsule is the vertical
/// segment `center ± [0, half_height, 0]` inflated by `radius`, so
/// `half_height == 0` is a sphere.
#[derive(Clone, Copy)]
enum OverlapShape {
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
    fn scale(self) -> f64 {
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

    fn overlaps_box(self, center: [f64; 3], half_extents: [f64; 3]) -> bool {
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

    fn overlaps_sphere(self, center: [f64; 3], radius: f64) -> bool {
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

    fn overlaps_capsule(self, center: [f64; 3], half_height: f64, radius: f64) -> bool {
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

    fn overlaps_triangle(self, triangle: &StaticTriangle3D) -> bool {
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

impl Scene3dPhysics {
    /// Returns unique shapes overlapping an axis-aligned query box centred at
    /// `center` with `half_extents`.
    ///
    /// A pair overlaps when the distance between the two closed shapes is at
    /// most the border tolerance `64 * f64::EPSILON` times the largest
    /// coordinate or extent involved, saturated so the tolerance stays
    /// finite. Touching shapes therefore count, while a positive separation
    /// beyond that tolerance does not. The tolerance is f64-relative: it
    /// absorbs f64 rounding at an exact touch, but it does not absorb f32
    /// authoring or scene-transform quantization, so an f32-derived gap above
    /// the band (for example a 1e-9 gap at unit scale) is reported as a miss.
    /// Results use the same deterministic family order as
    /// [`Scene3dPhysics::overlap_sphere`]: static boxes, static spheres,
    /// static capsules, static triangles, dynamic boxes, dynamic spheres and
    /// dynamic capsules. Within a family, the build's storage order is kept.
    /// Each unique `(target, owner)` pair is reported at its first matching
    /// shape, and the list is capped at `max_results` hits. Geometry is the
    /// sampled solver state: dynamic body centres and stored axis-aligned
    /// extents, vertical capsules centred on their body centres, and
    /// world-space static triangles. The query mutates neither physics nor
    /// scene state.
    /// # Errors
    /// Rejects nonfinite or out-of-range inputs: each centre component must
    /// satisfy `|c| <= 1e6`, each half extent `0 < h <= 1e6`, and
    /// `max_results` must be in `1..=4096`.
    pub fn overlap_box(
        &self,
        center: [f64; 3],
        half_extents: [f64; 3],
        max_results: usize,
    ) -> Result<Vec<OverlapHit>, GameplayError> {
        if !valid_overlap_request(center, max_results)
            || !half_extents
                .iter()
                .all(|value| valid_overlap_extent(*value))
        {
            return Err("invalid overlap query".into());
        }
        Ok(self.collect_overlaps(
            OverlapShape::Box {
                center,
                half_extents,
            },
            max_results,
        ))
    }

    /// Returns unique shapes overlapping a vertical (Y-axis) capsule centred
    /// at `center`. Its axis segment runs from
    /// `center - [0, half_height, 0]` to `center + [0, half_height, 0]` and
    /// is inflated by `radius`; `half_height == 0` is a sphere. Contact,
    /// containment, ordering, deduplication, state and tolerance semantics
    /// match [`Scene3dPhysics::overlap_box`].
    /// # Errors
    /// Rejects nonfinite or out-of-range inputs: each centre component must
    /// satisfy `|c| <= 1e6`, `0 <= half_height <= 1e6`,
    /// `0 < radius <= 1e6`, and `max_results` must be in `1..=4096`.
    pub fn overlap_capsule(
        &self,
        center: [f64; 3],
        half_height: f64,
        radius: f64,
        max_results: usize,
    ) -> Result<Vec<OverlapHit>, GameplayError> {
        if !valid_overlap_request(center, max_results)
            || !valid_overlap_half_height(half_height)
            || !valid_overlap_extent(radius)
        {
            return Err("invalid overlap query".into());
        }
        Ok(self.collect_overlaps(
            OverlapShape::Capsule {
                center,
                half_height,
                radius,
            },
            max_results,
        ))
    }

    /// Returns unique shapes overlapping a query sphere in the same family
    /// order, with the same contact, deduplication and cap semantics as
    /// [`Scene3dPhysics::overlap_box`].
    /// # Errors
    /// Rejects nonfinite or out-of-range inputs: each centre component must
    /// satisfy `|c| <= 1e6`, `0 < radius <= 1e6`, and `max_results` must be
    /// in `1..=4096`.
    pub fn overlap_sphere(
        &self,
        center: [f64; 3],
        radius: f64,
        max_results: usize,
    ) -> Result<Vec<OverlapHit>, GameplayError> {
        if !valid_overlap_request(center, max_results) || !valid_overlap_extent(radius) {
            return Err("invalid overlap query".into());
        }
        Ok(self.collect_overlaps(OverlapShape::Sphere { center, radius }, max_results))
    }

    fn collect_overlaps(&self, query: OverlapShape, max_results: usize) -> Vec<OverlapHit> {
        let mut hits = Vec::new();
        for (index, floor) in self.statics.iter().enumerate() {
            if hits.len() >= max_results {
                break;
            }
            let aabb = floor.aabb();
            push_overlap(
                &mut hits,
                max_results,
                RaycastTarget::Static,
                self.static_owners.get(index).copied(),
                query.overlaps_box(aabb.center, aabb.half_extents),
            );
        }
        for (index, sphere) in self.sphere_statics.iter().enumerate() {
            if hits.len() >= max_results {
                break;
            }
            push_overlap(
                &mut hits,
                max_results,
                RaycastTarget::Static,
                self.sphere_static_owners.get(index).copied(),
                query.overlaps_sphere(sphere.center, sphere.radius),
            );
        }
        for (index, capsule) in self.capsule_statics.iter().enumerate() {
            if hits.len() >= max_results {
                break;
            }
            push_overlap(
                &mut hits,
                max_results,
                RaycastTarget::Static,
                self.capsule_static_owners.get(index).copied(),
                query.overlaps_capsule(capsule.center, capsule.half_height, capsule.radius),
            );
        }
        for (index, triangle) in self.triangles.iter().enumerate() {
            if hits.len() >= max_results {
                break;
            }
            push_overlap(
                &mut hits,
                max_results,
                RaycastTarget::Static,
                self.triangle_owners.get(index).copied(),
                query.overlaps_triangle(triangle),
            );
        }
        for scene_body in &self.bodies {
            if hits.len() >= max_results {
                break;
            }
            let aabb = scene_body.body.aabb();
            push_overlap(
                &mut hits,
                max_results,
                RaycastTarget::Body(scene_body.owner),
                Some(scene_body.owner),
                query.overlaps_box(aabb.center, aabb.half_extents),
            );
        }
        for scene_sphere in &self.spheres {
            if hits.len() >= max_results {
                break;
            }
            let body = &scene_sphere.body;
            push_overlap(
                &mut hits,
                max_results,
                RaycastTarget::Sphere(scene_sphere.owner),
                Some(scene_sphere.owner),
                query.overlaps_sphere(body.center, body.radius),
            );
        }
        for scene_capsule in &self.capsules {
            if hits.len() >= max_results {
                break;
            }
            let body = &scene_capsule.body;
            push_overlap(
                &mut hits,
                max_results,
                RaycastTarget::Capsule(scene_capsule.owner),
                Some(scene_capsule.owner),
                query.overlaps_capsule(body.center, body.half_height, body.radius),
            );
        }
        hits
    }
}

fn push_overlap(
    hits: &mut Vec<OverlapHit>,
    max_results: usize,
    target: RaycastTarget,
    owner: Option<NodeId>,
    overlaps: bool,
) {
    if !overlaps || hits.len() >= max_results {
        return;
    }
    let hit = OverlapHit { target, owner };
    if !hits.contains(&hit) {
        hits.push(hit);
    }
}

fn capsule_segment(center: [f64; 3], half_height: f64) -> ([f64; 3], [f64; 3]) {
    (
        [center[0], center[1] - half_height, center[2]],
        [center[0], center[1] + half_height, center[2]],
    )
}

/// Finite magnitude helper: non-finite or overflowing scales saturate to
/// `f64::MAX` instead of propagating `inf` or `NaN`.
fn finite_scale(scale: f64) -> f64 {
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
fn pair_tolerance(first: f64, second: f64) -> f64 {
    let scale = finite_scale(first).max(finite_scale(second));
    let tolerance = OVERLAP_TOLERANCE * scale;
    if tolerance.is_finite() {
        tolerance
    } else {
        f64::MAX
    }
}

fn box_scale(center: [f64; 3], half_extents: [f64; 3]) -> f64 {
    (0..3).fold(0.0_f64, |scale, axis| {
        scale.max(finite_scale(center[axis].abs() + half_extents[axis]))
    })
}

fn sphere_scale(center: [f64; 3], radius: f64) -> f64 {
    let radius = finite_scale(radius);
    center.iter().fold(radius, |scale, value| {
        scale.max(finite_scale(value.abs() + radius))
    })
}

fn capsule_scale(center: [f64; 3], half_height: f64, radius: f64) -> f64 {
    let reach = [
        finite_scale(radius),
        finite_scale(half_height + radius),
        finite_scale(radius),
    ];
    (0..3).fold(0.0_f64, |scale, axis| {
        scale.max(finite_scale(center[axis].abs() + reach[axis]))
    })
}

fn triangle_scale(triangle: &StaticTriangle3D) -> f64 {
    [triangle.a, triangle.b, triangle.c]
        .into_iter()
        .flatten()
        .fold(0.0_f64, |scale, value| scale.max(value.abs()))
}

/// Euclidean distance between two closed axis-aligned boxes.
fn aabb_distance(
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

fn sphere_aabb_distance(point: [f64; 3], aabb: Aabb3) -> f64 {
    point_aabb_distance_squared(point, aabb).sqrt()
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    let delta = sub(a, b);
    dot3(delta, delta).sqrt()
}

fn segment_distance(point: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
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
fn segment_aabb_distance(start: [f64; 3], end: [f64; 3], aabb: Aabb3) -> f64 {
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
fn segment_segment_distance(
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
fn segment_triangle_distance(start: [f64; 3], end: [f64; 3], triangle: &StaticTriangle3D) -> f64 {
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
fn box_triangle_overlap(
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

impl Scene3dPhysics {
    /// Dispatch owner commands to all members of a compound. The scene
    /// transform is the root, and each box retains its scaled local offset.
    fn edit_boxes(&mut self, owner: NodeId, mut edit: impl FnMut(&mut Body3D, [f64; 3])) -> bool {
        if let Some(group) = self.groups.iter().find(|g| g.owner == owner) {
            for (&index, &offset) in group.body_indices.iter().zip(&group.offsets) {
                edit(&mut self.bodies[index].body, offset);
            }
            true
        } else if let Some(body) = self.bodies.iter_mut().find(|b| b.owner == owner) {
            edit(&mut body.body, [0.; 3]);
            true
        } else {
            false
        }
    }

    /// Sets the linear velocity of a dynamic box, sphere or capsule by owner.
    /// Sleeping bodies are woken. Returns `false` for unknown owners.
    /// # Errors
    /// Rejects nonfinite velocity components.
    pub fn set_linear_velocity(
        &mut self,
        owner: voxy_scene::NodeId,
        velocity: [f64; 3],
    ) -> Result<bool, crate::GameplayError> {
        if !velocity.iter().all(|value| value.is_finite()) {
            return Err("invalid 3D body velocity".into());
        }
        if self.edit_boxes(owner, |body, _| {
            body.velocity = velocity;
            body.sleeping = false;
        }) {
            return Ok(true);
        }
        if let Some(body) = self.spheres.iter_mut().find(|body| body.owner == owner) {
            body.body.velocity = velocity;
            body.body.sleeping = false;
            return Ok(true);
        }
        if let Some(body) = self.capsules.iter_mut().find(|body| body.owner == owner) {
            body.body.velocity = velocity;
            body.body.sleeping = false;
            return Ok(true);
        }
        Ok(false)
    }

    /// Adds a linear impulse to a dynamic box, sphere or capsule by owner.
    /// Sleeping bodies are woken. Returns `false` for unknown owners.
    /// # Errors
    /// Rejects nonfinite impulse components.
    pub fn apply_impulse(
        &mut self,
        owner: voxy_scene::NodeId,
        impulse: [f64; 3],
    ) -> Result<bool, crate::GameplayError> {
        if !impulse.iter().all(|value| value.is_finite()) {
            return Err("invalid 3D body impulse".into());
        }
        let (velocity, mass) = if let Some(group) = self.groups.iter().find(|g| g.owner == owner) {
            let (_, velocity, _) = group.state(|i| self.bodies[i].body);
            let mass = group
                .body_indices
                .iter()
                .map(|&i| self.bodies[i].body.mass)
                .sum();
            (velocity, mass)
        } else if let Some(b) = self.bodies.iter().find(|b| b.owner == owner) {
            (b.body.velocity, b.body.mass)
        } else if let Some(b) = self.spheres.iter().find(|b| b.owner == owner) {
            (b.body.velocity, b.body.mass)
        } else if let Some(b) = self.capsules.iter().find(|b| b.owner == owner) {
            (b.body.velocity, b.body.mass)
        } else {
            return Ok(false);
        };
        let next = std::array::from_fn(|axis| velocity[axis] + impulse[axis] / mass);
        self.set_linear_velocity(owner, next)
    }
}

impl Scene3dPhysics {
    /// Teleports a dynamic box, sphere or capsule to `center`, waking it.
    /// Returns `false` for unknown owners.
    /// # Errors
    /// Rejects nonfinite centers.
    pub fn set_translation(
        &mut self,
        owner: voxy_scene::NodeId,
        center: [f64; 3],
    ) -> Result<bool, crate::GameplayError> {
        if !center.iter().all(|value| value.is_finite()) {
            return Err("invalid 3D body translation".into());
        }
        if self.edit_boxes(owner, |body, offset| {
            body.center = std::array::from_fn(|i| center[i] + offset[i]);
            body.sleeping = false;
        }) {
            return Ok(true);
        }
        if let Some(body) = self.spheres.iter_mut().find(|body| body.owner == owner) {
            body.body.center = center;
            body.body.sleeping = false;
            return Ok(true);
        }
        if let Some(body) = self.capsules.iter_mut().find(|body| body.owner == owner) {
            body.body.center = center;
            body.body.sleeping = false;
            return Ok(true);
        }
        Ok(false)
    }
}

impl Scene3dPhysics {
    /// Forces a dynamic box, sphere or capsule awake or asleep. Returns `false`
    /// for unknown owners.
    pub fn set_sleeping(&mut self, owner: voxy_scene::NodeId, sleeping: bool) -> bool {
        if self.edit_boxes(owner, |body, _| body.sleeping = sleeping) {
            return true;
        }
        if let Some(body) = self.spheres.iter_mut().find(|body| body.owner == owner) {
            body.body.sleeping = sleeping;
            return true;
        }
        if let Some(body) = self.capsules.iter_mut().find(|body| body.owner == owner) {
            body.body.sleeping = sleeping;
            return true;
        }
        false
    }
}

impl Scene3dPhysics {
    /// Sleeping state of a dynamic box, sphere or capsule.
    #[must_use]
    pub fn is_sleeping(&self, owner: voxy_scene::NodeId) -> Option<bool> {
        self.bodies
            .iter()
            .find(|body| body.owner == owner)
            .map(|body| body.body.sleeping)
            .or_else(|| {
                self.spheres
                    .iter()
                    .find(|body| body.owner == owner)
                    .map(|body| body.body.sleeping)
            })
            .or_else(|| {
                self.capsules
                    .iter()
                    .find(|body| body.owner == owner)
                    .map(|body| body.body.sleeping)
            })
    }
}

impl Scene3dPhysics {
    /// Updates a dynamic box, sphere or capsule material. Returns `false` for
    /// unknown owners.
    /// # Errors
    /// Rejects nonfinite/negative friction or restitution outside `[0, 1]`.
    pub fn set_material(
        &mut self,
        owner: voxy_scene::NodeId,
        friction: f64,
        restitution: f64,
    ) -> Result<bool, crate::GameplayError> {
        if !friction.is_finite() || friction < 0.0 {
            return Err("invalid 3D body friction".into());
        }
        if !restitution.is_finite() || !(0.0..=1.0).contains(&restitution) {
            return Err("invalid 3D body restitution".into());
        }
        if self.edit_boxes(owner, |body, _| {
            body.friction = friction;
            body.restitution = restitution;
        }) {
            return Ok(true);
        }
        if let Some(body) = self.spheres.iter_mut().find(|body| body.owner == owner) {
            body.body.friction = friction;
            body.body.restitution = restitution;
            return Ok(true);
        }
        if let Some(body) = self.capsules.iter_mut().find(|body| body.owner == owner) {
            body.body.friction = friction;
            body.body.restitution = restitution;
            return Ok(true);
        }
        Ok(false)
    }

    /// Updates a dynamic box, sphere or capsule mass. Returns `false` for
    /// unknown owners.
    /// # Errors
    /// Rejects nonfinite/nonpositive mass.
    pub fn set_mass(
        &mut self,
        owner: voxy_scene::NodeId,
        mass: f64,
    ) -> Result<bool, crate::GameplayError> {
        if !mass.is_finite() || mass <= 0.0 {
            return Err("invalid 3D body mass".into());
        }
        let parts = self
            .groups
            .iter()
            .find(|g| g.owner == owner)
            .map_or(1, |g| g.body_indices.len());
        let share = mass / parts as f64;
        if share <= 0. || !share.recip().is_finite() {
            return Err("invalid 3D part mass".into());
        }
        if self.edit_boxes(owner, |body, _| body.mass = share) {
            return Ok(true);
        }
        if let Some(body) = self.spheres.iter_mut().find(|body| body.owner == owner) {
            body.body.mass = mass;
            return Ok(true);
        }
        if let Some(body) = self.capsules.iter_mut().find(|body| body.owner == owner) {
            body.body.mass = mass;
            return Ok(true);
        }
        Ok(false)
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
