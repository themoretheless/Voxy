//! Queries and runtime control for the shared 3D solver.
use super::*;
use glam::Vec3;
use physics::oriented_3d::{Obb3, QUAT_IDENTITY, ray_obb_3d_obb};
use physics::oriented_capsule_3d::{OrientedCapsule3, ray_capsule};

use super::overlap::{OverlapShape, dot3};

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
    /// Normals always oppose the incident direction. Axis-aligned boxes keep
    /// the original AABB slab path; oriented static or dynamic boxes use
    /// ray/OBB slabs against their stored orientation. Vertical capsules keep
    /// the original rounded-segment path; tilted capsules use the exact
    /// ray/capsule sweep against their stored symmetry axis. Capsule and
    /// rotated composite parts are cast with their world part shapes
    /// (capsule/box/OBB) and report the composite owner (dynamic `Body` or
    /// static `Static` target).
    /// # Errors
    /// Rejects nonfinite origin/direction, zero direction or a nonpositive
    /// distance budget.
    #[allow(clippy::too_many_lines)]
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
                cast_oriented(
                    origin,
                    direction,
                    body.center,
                    body.half_extents,
                    body.rotation,
                    max_distance,
                ),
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
                cast_capsule(
                    origin,
                    direction,
                    body.center,
                    body.axis,
                    body.half_segment,
                    body.radius,
                    max_distance,
                ),
            );
        }
        for (triangle, &owner) in self.triangles.iter().zip(&self.triangle_owners) {
            offer(
                RaycastTarget::Static,
                owner,
                ray_triangle(origin, direction, triangle),
            );
        }
        for composite in &self.static_composites {
            let owner = composite.owner;
            for part in composite.body.world_parts() {
                offer(
                    RaycastTarget::Static,
                    owner,
                    cast_world_shape(origin, direction, part, max_distance),
                );
            }
        }
        for entry in &self.bodies {
            let b = entry.body;
            offer(
                RaycastTarget::Body(entry.owner),
                entry.owner,
                cast_oriented(
                    origin,
                    direction,
                    b.center,
                    b.half_extents,
                    b.orientation,
                    max_distance,
                ),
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
                cast_capsule(
                    origin,
                    direction,
                    b.center,
                    b.axis,
                    b.half_segment,
                    b.radius,
                    max_distance,
                ),
            );
        }
        // Extended composite parts (capsules / locally rotated boxes): dynamic
        // groups report the composite owner under the Body target; static
        // extended composites report their owner under Static. Legacy box
        // composites already appear above through `statics`/`bodies`.
        for group in &self.groups {
            for part in group.extended_world_parts() {
                offer(
                    RaycastTarget::Body(group.owner),
                    group.owner,
                    cast_world_shape(origin, direction, part, max_distance),
                );
            }
        }
        Ok(best)
    }
}

/// Raycasts one core world shape (oriented box, capsule or sphere) with the
/// same convention as the single-shape query helpers.
fn cast_world_shape(
    origin: [f64; 3],
    direction: [f64; 3],
    shape: CompositeWorldShape,
    max_distance: f64,
) -> Option<(f64, [f64; 3])> {
    match shape {
        CompositeWorldShape::Box(obb) => physics::oriented_3d::ray_obb_3d(
            origin,
            direction,
            obb.center,
            obb.half_extents,
            obb.rotation,
        )
        .filter(|(distance, _)| *distance <= max_distance),
        CompositeWorldShape::Capsule(capsule) => ray_capsule(origin, direction, capsule)
            .filter(|(distance, _)| *distance <= max_distance),
        CompositeWorldShape::Sphere { center, radius } => physics::linear_3d::raycast_rounded_box(
            origin,
            direction,
            center,
            [0.0; 3],
            radius,
            max_distance,
        ),
    }
}

/// Overlap test for one core world shape against the query shape.
fn overlaps_world_shape(query: OverlapShape, shape: CompositeWorldShape) -> bool {
    match shape {
        CompositeWorldShape::Box(obb) => {
            query.overlaps_oriented_box(obb.center, obb.half_extents, obb.rotation)
        }
        CompositeWorldShape::Capsule(capsule) => query.overlaps_oriented_capsule(
            capsule.center,
            capsule.axis,
            capsule.half_segment,
            capsule.radius,
        ),
        CompositeWorldShape::Sphere { center, radius } => query.overlaps_sphere(center, radius),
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

/// Ray against a static or dynamic box. Axis-aligned boxes keep the original
/// AABB slab path; oriented boxes use ray/OBB slabs returning the entry (or
/// exit when starting inside) and its outward face normal.
fn cast_oriented(
    origin: [f64; 3],
    direction: [f64; 3],
    center: [f64; 3],
    half_extents: [f64; 3],
    rotation: [f64; 4],
    max_distance: f64,
) -> Option<(f64, [f64; 3])> {
    if rotation == QUAT_IDENTITY {
        return physics::linear_3d::raycast_rounded_box(
            origin,
            direction,
            center,
            half_extents,
            0.0,
            max_distance,
        );
    }
    ray_obb_3d_obb(origin, direction, Obb3::new(center, half_extents, rotation))
        .filter(|(distance, _)| *distance > 0.0 && *distance <= max_distance)
}

/// Ray against a static or dynamic capsule. A vertical capsule (`axis == +Y`,
/// including yaw-rotated capsules) keeps the original rounded-box/segment
/// path and normals; a tilted capsule uses the capsule core's exact ray sweep
/// returning the entry (or exit when starting inside) and its outward normal.
#[allow(clippy::too_many_arguments)]
fn cast_capsule(
    origin: [f64; 3],
    direction: [f64; 3],
    center: [f64; 3],
    axis: [f64; 3],
    half_segment: f64,
    radius: f64,
    max_distance: f64,
) -> Option<(f64, [f64; 3])> {
    if axis == [0.0, 1.0, 0.0] {
        return physics::linear_3d::raycast_rounded_box(
            origin,
            direction,
            center,
            [0.0, half_segment, 0.0],
            radius,
            max_distance,
        );
    }
    ray_capsule(
        origin,
        direction,
        OrientedCapsule3 {
            center,
            axis,
            half_segment,
            radius,
        },
    )
    .filter(|(distance, _)| *distance > 0.0 && *distance <= max_distance)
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
    /// sampled solver state: dynamic body centres, half extents, capsule axes
    /// and stored orientations, and world-space static triangles. Axis-aligned
    /// box targets and vertical capsule targets keep the historical paths and
    /// tolerances; oriented box targets use exact AABB/OBB, point/OBB and
    /// segment/OBB distances and tilted capsule targets use exact
    /// segment/AABB, segment/point and segment/segment distances, with the
    /// relative border tolerance over the target's enclosing world extent. The
    /// query mutates neither physics nor scene state.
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

    #[allow(clippy::too_many_lines)]
    fn collect_overlaps(&self, query: OverlapShape, max_results: usize) -> Vec<OverlapHit> {
        let mut hits = Vec::new();
        for (index, floor) in self.statics.iter().enumerate() {
            if hits.len() >= max_results {
                break;
            }
            push_overlap(
                &mut hits,
                max_results,
                RaycastTarget::Static,
                self.static_owners.get(index).copied(),
                query.overlaps_oriented_box(floor.center, floor.half_extents, floor.rotation),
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
                query.overlaps_oriented_capsule(
                    capsule.center,
                    capsule.axis,
                    capsule.half_segment,
                    capsule.radius,
                ),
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
        for composite in &self.static_composites {
            if hits.len() >= max_results {
                break;
            }
            for part in composite.body.world_parts() {
                push_overlap(
                    &mut hits,
                    max_results,
                    RaycastTarget::Static,
                    Some(composite.owner),
                    overlaps_world_shape(query, part),
                );
            }
        }
        for scene_body in &self.bodies {
            if hits.len() >= max_results {
                break;
            }
            push_overlap(
                &mut hits,
                max_results,
                RaycastTarget::Body(scene_body.owner),
                Some(scene_body.owner),
                query.overlaps_oriented_box(
                    scene_body.body.center,
                    scene_body.body.half_extents,
                    scene_body.body.orientation,
                ),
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
                query.overlaps_oriented_capsule(
                    body.center,
                    body.axis,
                    body.half_segment,
                    body.radius,
                ),
            );
        }
        for group in &self.groups {
            if hits.len() >= max_results || !group.is_extended() {
                if !group.is_extended() {
                    continue;
                }
                break;
            }
            for part in group.extended_world_parts() {
                push_overlap(
                    &mut hits,
                    max_results,
                    RaycastTarget::Body(group.owner),
                    Some(group.owner),
                    overlaps_world_shape(query, part),
                );
            }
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

impl Scene3dPhysics {
    /// Dispatch owner commands to all members of a compound. The scene
    /// transform is the root; each part retains its scaled local offset rotated
    /// by the current assembly orientation (the local offset itself for the
    /// identity orientation, keeping legacy composites exact).
    fn edit_boxes(
        &mut self,
        owner: NodeId,
        mut edit: impl FnMut(&mut ObbBody3D, [f64; 3]),
    ) -> bool {
        if let Some(group) = self.groups.iter().find(|g| g.owner == owner) {
            if group.is_extended() {
                return false;
            }
            for (&index, &offset) in group.body_indices.iter().zip(&group.offsets) {
                let body = &mut self.bodies[index].body;
                let rotated = physics::oriented_3d::quat_rotate(body.orientation, offset);
                edit(body, rotated);
            }
            true
        } else if let Some(body) = self.bodies.iter_mut().find(|b| b.owner == owner) {
            edit(&mut body.body, [0.; 3]);
            true
        } else {
            false
        }
    }

    /// Sets the centre-of-mass linear velocity of a dynamic box, sphere,
    /// capsule or composite by owner. Sleeping bodies are woken. Returns
    /// `false` for unknown owners. For a composite every part shares the new
    /// centre-of-mass velocity.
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
        if let Some(group) = self
            .groups
            .iter_mut()
            .find(|group| group.owner == owner && group.is_extended())
        {
            group.velocity = velocity;
            group.sleeping = false;
            return Ok(true);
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

    /// Adds a linear impulse through the centre of mass of a dynamic box,
    /// sphere, capsule or composite by owner. Sleeping bodies are woken.
    /// Returns `false` for unknown owners.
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
            let mass = if group.is_extended() {
                group.extended_parts.iter().map(|part| part.mass).sum()
            } else {
                group
                    .body_indices
                    .iter()
                    .map(|&i| self.bodies[i].body.mass)
                    .sum()
            };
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
    /// Teleports a dynamic box, sphere, capsule or composite to `center`,
    /// waking it. For a composite `center` is the root origin and part centres
    /// follow `center + R * offset` at the current assembly orientation.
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
        if let Some(index) = self.groups.iter().position(|group| group.owner == owner) {
            if self.groups[index].is_extended() {
                let group = &mut self.groups[index];
                group.root = center;
                group.sleeping = false;
                return Ok(true);
            }
            // A composite moves as one assembly: the root origin is the
            // requested centre and part centres follow `centre + R * offset`.
            let orientation = self.bodies[self.groups[index].body_indices[0]]
                .body
                .orientation;
            let group = &mut self.groups[index];
            group.root = center;
            let offsets: Vec<[f64; 3]> = group
                .offsets
                .iter()
                .map(|&offset| physics::oriented_3d::quat_rotate(orientation, offset))
                .collect();
            for (&i, &offset) in group.body_indices.iter().zip(&offsets) {
                let part = &mut self.bodies[i].body;
                part.center = std::array::from_fn(|axis| center[axis] + offset[axis]);
                part.sleeping = false;
            }
            return Ok(true);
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
    /// Forces a dynamic box, sphere, capsule or composite awake or asleep.
    /// For an extended composite the group's sleeping flag is set (legacy
    /// composites set every part box); static colliders are not dynamic and
    /// return `false`. Returns `false` for unknown owners.
    pub fn set_sleeping(&mut self, owner: voxy_scene::NodeId, sleeping: bool) -> bool {
        if let Some(group) = self
            .groups
            .iter_mut()
            .find(|group| group.owner == owner && group.is_extended())
        {
            group.sleeping = sleeping;
            return true;
        }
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
    /// Sleeping state of a dynamic box, sphere, capsule or composite.
    ///
    /// Legacy composites report their part boxes (all parts share one sleeping
    /// flag); extended composites keep no part boxes and report their group
    /// flag, matching [`Scene3dPhysics::set_sleeping`] and the sleeping field
    /// of [`Scene3dPhysics::composite_state`] / [`Scene3dPhysics::body_state`].
    /// Static colliders and unknown owners return `None`.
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
            .or_else(|| {
                self.groups
                    .iter()
                    .find(|group| group.owner == owner && group.is_extended())
                    .map(|group| group.sleeping)
            })
    }
}

impl Scene3dPhysics {
    /// Updates a dynamic box, sphere, capsule or composite material. For a
    /// composite the material is applied to every part. Returns `false` for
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
        if let Some(group) = self
            .groups
            .iter_mut()
            .find(|group| group.owner == owner && group.is_extended())
        {
            for part in &mut group.extended_parts {
                part.friction = friction;
                part.restitution = restitution;
            }
            return Ok(true);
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

    /// Updates a dynamic box, sphere, capsule or composite mass. For a
    /// composite the total mass is split equally across its parts, so its
    /// centre of mass and parallel-axis inertia follow the new mass. Returns
    /// `false` for unknown owners.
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
        if let Some(group) = self
            .groups
            .iter_mut()
            .find(|group| group.owner == owner && group.is_extended())
        {
            let share = mass / group.extended_parts.len() as f64;
            if share <= 0. || !share.recip().is_finite() {
                return Err("invalid 3D part mass".into());
            }
            for part in &mut group.extended_parts {
                part.mass = share;
            }
            return Ok(true);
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
