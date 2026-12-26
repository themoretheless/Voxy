//! Bounded sequential-impulse solver for dynamic OBBs, capsules, spheres and
//! composites against a static triangle mesh, plus the non-continuous step
//! entry point.
use super::contacts::{shape_triangle_contact_with_tolerance, triangle_contact_tolerance};
use super::mesh::TriangleMesh3D;
use super::mesh_contacts::shape_mesh_nearest;
use super::{
    CONTACT_SKIN_FACTOR, CONTACT_TOLERANCE_FACTOR, MAX_BODIES_3D, MAX_BROADPHASE_CANDIDATES_3D,
    MAX_CONTACTS_3D, MAX_TOTAL_PARTS_3D, OrientedTriangle3dError, RESTITUTION_VELOCITY_THRESHOLD,
    SLEEP_LINEAR_VELOCITY_3D,
};
use crate::math::{Matrix, add, cross, dot, finite3, norm, scale, sub};
use crate::oriented_3d::{
    ObbBody3D, advance_orientation, box_inertia_diagonal_3d, quat_identity, quat_mul,
    quat_normalize, quat_rotate,
};
use crate::oriented_capsule_3d::{OrientedCapsuleBody3D, capsule_inertia_3d};
use crate::oriented_composite_3d::{
    CompositePartShape, CompositeWorldShape, OrientedCompositeBody3D,
};
use crate::sphere_3d::{SphereBody3D, solid_sphere_inertia};

/// Dynamic bodies taking part in one mesh step, in deterministic solver order:
/// boxes, then capsules, then spheres, then composites.
#[derive(Debug, Default)]
pub struct MeshBodies3D<'a> {
    /// Dynamic oriented boxes.
    pub boxes: &'a mut [ObbBody3D],
    /// Dynamic oriented capsules.
    pub capsules: &'a mut [OrientedCapsuleBody3D],
    /// Dynamic spheres.
    pub spheres: &'a mut [SphereBody3D],
    /// Dynamic multi-part composites.
    pub composites: &'a mut [OrientedCompositeBody3D],
}

impl<'a> MeshBodies3D<'a> {
    /// Builds a body view from the four dynamic lists.
    #[must_use]
    pub fn new(
        boxes: &'a mut [ObbBody3D],
        capsules: &'a mut [OrientedCapsuleBody3D],
        spheres: &'a mut [SphereBody3D],
        composites: &'a mut [OrientedCompositeBody3D],
    ) -> Self {
        Self {
            boxes,
            capsules,
            spheres,
            composites,
        }
    }
}

/// Dynamic state of one body. `center` is the authoring frame origin; dynamics
/// integrate the centre of mass (`com`) and impulses use arms relative to it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Motion3 {
    pub(super) center: [f64; 3],
    pub(super) com_local: [f64; 3],
    pub(super) com: [f64; 3],
    pub(super) velocity: [f64; 3],
    pub(super) orientation: [f64; 4],
    pub(super) angular_velocity: [f64; 3],
    pub(super) inv_mass: f64,
    pub(super) inv_inertia_local: Matrix,
    pub(super) sleep_radius: f64,
    pub(super) sleeping: bool,
}

impl Motion3 {
    fn apply_inverse_inertia(&self, vector: [f64; 3]) -> [f64; 3] {
        let local = quat_rotate(crate::oriented_3d::quat_conjugate(self.orientation), vector);
        let scaled = std::array::from_fn(|row| dot(self.inv_inertia_local[row], local));
        quat_rotate(self.orientation, scaled)
    }

    fn point_velocity(&self, arm: [f64; 3]) -> [f64; 3] {
        add(self.velocity, cross(self.angular_velocity, arm))
    }

    fn sleep_speed(&self) -> f64 {
        norm(self.velocity).max(self.sleep_radius * norm(self.angular_velocity))
    }

    fn finite(&self) -> bool {
        finite3(self.center)
            && finite3(self.com)
            && finite3(self.velocity)
            && finite3(self.angular_velocity)
            && self.orientation.iter().all(|value| value.is_finite())
            && (norm(quat_rotate(self.orientation, [1.0, 0.0, 0.0])) - 1.0).abs() <= 1e-6
            && self.inv_mass.is_finite()
            && self.inv_mass > 0.0
            && self.sleep_radius.is_finite()
            && self.sleep_radius > 0.0
    }

    fn update_com(&mut self) {
        self.com = add(self.center, quat_rotate(self.orientation, self.com_local));
    }
}

/// One collision part of a dynamic body: a local box/capsule shape with its
/// local pose in the body frame and per-part materials.
#[derive(Clone, Copy, Debug)]
pub(super) struct Part {
    pub(super) body: usize,
    pub(super) local_offset: [f64; 3],
    pub(super) local_orientation: [f64; 4],
    pub(super) shape: CompositePartShape,
    pub(super) restitution: f64,
    pub(super) friction: f64,
}

/// One contact point constraint: dynamic body against the static mesh.
#[derive(Clone, Copy, Debug)]
pub(super) struct PointState {
    body: usize,
    arm: [f64; 3],
    normal: [f64; 3],
    tangent: [[f64; 3]; 2],
    c_an: [f64; 3],
    c_at: [[f64; 3]; 2],
    k_n: f64,
    k_t: [f64; 2],
    target_vn: f64,
    friction: f64,
    jn: f64,
    jt: [f64; 2],
}

/// Solver world: body geometry, motion state and flattened parts.
pub(super) struct World {
    pub(super) motions: Vec<Motion3>,
    pub(super) parts: Vec<Part>,
}

fn orientation_from_y_axis(axis: [f64; 3]) -> [f64; 4] {
    let up = [0.0, 1.0, 0.0];
    let alignment = dot(up, axis);
    if alignment >= 1.0 - 1e-15 {
        return quat_identity();
    }
    if alignment <= -1.0 + 1e-15 {
        return [1.0, 0.0, 0.0, 0.0];
    }
    let perpendicular = cross(up, axis);
    quat_normalize([
        perpendicular[0],
        perpendicular[1],
        perpendicular[2],
        1.0 + alignment,
    ])
    .unwrap_or_else(quat_identity)
}

fn axis_from_orientation(orientation: [f64; 4]) -> [f64; 3] {
    let axis = quat_rotate(orientation, [0.0, 1.0, 0.0]);
    let length = norm(axis);
    if length > 0.0 {
        scale(axis, length.recip())
    } else {
        [0.0, 1.0, 0.0]
    }
}

fn static_part(
    local_offset: [f64; 3],
    shape: CompositePartShape,
    restitution: f64,
    friction: f64,
) -> Part {
    Part {
        body: 0,
        local_offset,
        local_orientation: quat_identity(),
        shape,
        restitution,
        friction,
    }
}

/// True when the accumulated contact impulses can balance the body's weight:
/// weighted contact torques sum to zero, or they are collinear with both
/// positive and negative directions (so two-point loads on opposite sides of
/// the centre can balance). `torques` are impulse-weighted torques about the
/// centre of mass (normal and friction); `total_weight` is the sum of impulse
/// magnitudes.
fn wrench_balanced(torques: &[[f64; 3]], total_weight: f64, sleep_radius: f64) -> bool {
    let tolerance = 0.05 * total_weight.max(0.0) * sleep_radius.max(1e-9) + 1e-15;
    let mut nonzero: Vec<[f64; 3]> = Vec::with_capacity(torques.len());
    for &torque in torques {
        if norm(torque) > tolerance {
            nonzero.push(torque);
        }
    }
    if nonzero.is_empty() {
        return true;
    }
    let mut sum = [0.0; 3];
    for torque in &nonzero {
        sum = add(sum, *torque);
    }
    if norm(sum) <= tolerance {
        return true;
    }
    let direction = normalize3(nonzero[0]).unwrap_or([0.0, 1.0, 0.0]);
    let mut positive = false;
    let mut negative = false;
    for torque in &nonzero {
        let magnitude = norm(*torque);
        let along = dot(*torque, direction);
        let perpendicular = sub(*torque, scale(direction, along));
        if norm(perpendicular) > 1e-6 * magnitude.max(tolerance) {
            return false;
        }
        if along > 0.0 {
            positive = true;
        } else {
            negative = true;
        }
    }
    positive && negative
}

fn normalize3(vector: [f64; 3]) -> Option<[f64; 3]> {
    let length = norm(vector);
    (length.is_finite() && length > 0.0).then(|| scale(vector, length.recip()))
}

/// Deterministic tangent frame for a contact normal, derived from the part
/// geometry (so the frame follows the body's orientation); world axes are only
/// a fallback when the reference is parallel to the normal.
fn tangent_frame(shape: CompositeWorldShape, normal: [f64; 3]) -> [[f64; 3]; 2] {
    let mut reference = [0.0; 3];
    let mut found = false;
    match shape {
        CompositeWorldShape::Box(obb) => {
            for axis in obb.axes() {
                if norm(cross(normal, axis)) > 1e-9 * norm(axis).max(1e-12) {
                    reference = axis;
                    found = true;
                    break;
                }
            }
        }
        CompositeWorldShape::Capsule(capsule) => {
            if norm(cross(normal, capsule.axis)) > 1e-9 {
                reference = capsule.axis;
                found = true;
            }
        }
        CompositeWorldShape::Sphere { .. } => {}
    }
    if !found {
        reference = if normal[0].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
    }
    let tangent_1 = normalize3(cross(normal, reference)).unwrap_or([1.0, 0.0, 0.0]);
    let tangent_2 = cross(normal, tangent_1);
    [tangent_1, tangent_2]
}

impl World {
    #[allow(clippy::too_many_lines)]
    fn build(bodies: &MeshBodies3D<'_>) -> Result<Self, OrientedTriangle3dError> {
        let body_count = bodies.boxes.len()
            + bodies.capsules.len()
            + bodies.spheres.len()
            + bodies.composites.len();
        let mut world = Self {
            motions: Vec::with_capacity(body_count),
            parts: Vec::new(),
        };

        for body in bodies.boxes.iter() {
            let diagonal = box_inertia_diagonal_3d(body.mass, body.half_extents);
            let inverse = [
                diagonal[0].recip(),
                diagonal[1].recip(),
                diagonal[2].recip(),
            ];
            if inverse
                .iter()
                .any(|value| !value.is_finite() || *value <= 0.0)
            {
                return Err(OrientedTriangle3dError::InvalidBody);
            }
            let index = world.motions.len();
            let mut motion = Motion3 {
                center: body.center,
                com_local: [0.0; 3],
                com: body.center,
                velocity: body.velocity,
                orientation: body.orientation,
                angular_velocity: body.angular_velocity,
                inv_mass: body.mass.recip(),
                inv_inertia_local: [
                    [inverse[0], 0.0, 0.0],
                    [0.0, inverse[1], 0.0],
                    [0.0, 0.0, inverse[2]],
                ],
                sleep_radius: body.half_extents[0]
                    .max(body.half_extents[1])
                    .max(body.half_extents[2]),
                sleeping: body.sleeping,
            };
            motion.update_com();
            world.motions.push(motion);
            let mut part = static_part(
                [0.0; 3],
                CompositePartShape::Box {
                    half_extents: body.half_extents,
                },
                body.restitution,
                body.friction,
            );
            part.body = index;
            world.parts.push(part);
        }

        for body in bodies.capsules.iter() {
            let inertia = capsule_inertia_3d(body.mass, body.half_segment, body.radius);
            let inverse_axial = inertia.axial.recip();
            let inverse_perpendicular = inertia.perpendicular.recip();
            if !inverse_axial.is_finite()
                || inverse_axial <= 0.0
                || !inverse_perpendicular.is_finite()
                || inverse_perpendicular <= 0.0
            {
                return Err(OrientedTriangle3dError::InvalidBody);
            }
            // `body.valid()` already checked that the caller's axis is a unit
            // vector within `AXIS_UNIT_TOLERANCE`; normalize it so geometry uses
            // an exact unit axis (the post-normalization unit check would be
            // redundant and only test floating-point rounding).
            let axis = normalize3(body.axis).ok_or(OrientedTriangle3dError::InvalidBody)?;
            let supplied =
                quat_normalize(body.orientation).ok_or(OrientedTriangle3dError::InvalidBody)?;
            let derived = axis_from_orientation(supplied);
            let orientation = if norm(sub(derived, axis)) > 1e-6 {
                orientation_from_y_axis(axis)
            } else {
                supplied
            };
            let index = world.motions.len();
            let mut motion = Motion3 {
                center: body.center,
                com_local: [0.0; 3],
                com: body.center,
                velocity: body.velocity,
                orientation,
                angular_velocity: body.angular_velocity,
                inv_mass: body.mass.recip(),
                inv_inertia_local: [
                    [inverse_perpendicular, 0.0, 0.0],
                    [0.0, inverse_axial, 0.0],
                    [0.0, 0.0, inverse_perpendicular],
                ],
                sleep_radius: body.half_segment + body.radius,
                sleeping: body.sleeping,
            };
            motion.update_com();
            world.motions.push(motion);
            let mut part = static_part(
                [0.0; 3],
                CompositePartShape::Capsule {
                    half_segment: body.half_segment,
                    radius: body.radius,
                },
                body.restitution,
                body.friction,
            );
            part.body = index;
            world.parts.push(part);
        }

        for body in bodies.spheres.iter() {
            let inertia = solid_sphere_inertia(body.mass, body.radius);
            let inverse = inertia.recip();
            if !inverse.is_finite() || inverse <= 0.0 {
                return Err(OrientedTriangle3dError::InvalidBody);
            }
            let orientation =
                quat_normalize(body.orientation).ok_or(OrientedTriangle3dError::InvalidBody)?;
            let index = world.motions.len();
            let mut motion = Motion3 {
                center: body.center,
                com_local: [0.0; 3],
                com: body.center,
                velocity: body.velocity,
                orientation,
                angular_velocity: body.angular_velocity,
                inv_mass: body.mass.recip(),
                inv_inertia_local: [
                    [inverse, 0.0, 0.0],
                    [0.0, inverse, 0.0],
                    [0.0, 0.0, inverse],
                ],
                sleep_radius: body.radius,
                sleeping: body.sleeping,
            };
            motion.update_com();
            world.motions.push(motion);
            let mut part = static_part(
                [0.0; 3],
                CompositePartShape::Capsule {
                    half_segment: 0.0,
                    radius: body.radius,
                },
                body.restitution,
                body.friction,
            );
            part.body = index;
            world.parts.push(part);
        }

        for body in bodies.composites.iter() {
            let shape = body.shape.clone();
            let Some(inverse_inertia_local) = shape.inverse_inertia_local() else {
                return Err(OrientedTriangle3dError::InvalidBody);
            };
            if inverse_inertia_local
                .iter()
                .flatten()
                .any(|value| !value.is_finite())
            {
                return Err(OrientedTriangle3dError::InvalidBody);
            }
            let total_mass = shape.total_mass();
            if total_mass <= 0.0 || !total_mass.is_finite() {
                return Err(OrientedTriangle3dError::InvalidBody);
            }
            let orientation =
                quat_normalize(body.orientation).ok_or(OrientedTriangle3dError::InvalidBody)?;
            let com_local = shape.center_of_mass_local();
            let index = world.motions.len();
            let parts = shape.parts.clone();
            let sleep_radius = shape.bounding_radius_about_com();
            let mut motion = Motion3 {
                center: body.center,
                com_local,
                com: body.center,
                velocity: body.velocity,
                orientation,
                angular_velocity: body.angular_velocity,
                inv_mass: total_mass.recip(),
                inv_inertia_local: inverse_inertia_local,
                sleep_radius,
                sleeping: body.sleeping,
            };
            motion.update_com();
            world.motions.push(motion);
            for part in &parts {
                world.parts.push(Part {
                    body: index,
                    local_offset: part.local_offset,
                    local_orientation: part.local_orientation,
                    shape: part.shape,
                    restitution: part.restitution,
                    friction: part.friction,
                });
            }
        }
        Ok(world)
    }

    pub(super) fn part_shape_at(&self, part_index: usize) -> CompositeWorldShape {
        let part = self.parts[part_index];
        let motion = self.motions[part.body];
        let center = add(
            motion.center,
            quat_rotate(motion.orientation, part.local_offset),
        );
        let orientation = quat_mul(motion.orientation, part.local_orientation);
        part.shape.world_shape(center, orientation)
    }

    /// `(part centre, COM velocity, angular velocity, arm from COM)` for one
    /// part.
    ///
    /// The instantaneous velocity of the part centre is
    /// `com_velocity + angular_velocity x arm`, but the centre also orbits the
    /// centre of mass: over any interval its displacement relative to the COM
    /// can be as large as `|omega| * |arm| * t`. Conservative sweeps must use
    /// `com_velocity` plus `|omega| * (|arm| + rotation_radius)` rather than the
    /// instantaneous part-centre velocity, otherwise a rotor whose orbit is
    /// momentarily perpendicular to the swept axis under-estimates the closing
    /// rate and can tunnel.
    pub(super) fn part_kinematics(
        &self,
        part_index: usize,
    ) -> ([f64; 3], [f64; 3], [f64; 3], [f64; 3]) {
        let shape = self.part_shape_at(part_index);
        let center = match shape {
            CompositeWorldShape::Box(obb) => obb.center,
            CompositeWorldShape::Capsule(capsule) => capsule.center,
            CompositeWorldShape::Sphere { center, .. } => center,
        };
        let motion = self.motions[self.parts[part_index].body];
        let arm = sub(center, motion.com);
        (center, motion.velocity, motion.angular_velocity, arm)
    }

    /// Conservative broad-phase margin for a part: the largest contact
    /// tolerance plus the near-contact band it can have against any mesh
    /// triangle. Both the contact pass and the continuous sweeps need the band
    /// (a pair just outside the contact tolerance must still be found so it can
    /// be advanced in band-limited substeps).
    pub(super) fn broadphase_margin(&self, part_index: usize, mesh: &TriangleMesh3D) -> f64 {
        let shape = self.part_shape_at(part_index);
        let skin = CONTACT_SKIN_FACTOR * shape.min_feature();
        let base =
            CONTACT_TOLERANCE_FACTOR * shape.max_extent().max(mesh.max_triangle_extent()).max(1.0);
        base.max(skin) + skin + 1e-12
    }

    fn prepare(
        &mut self,
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
    ) -> Result<(), OrientedTriangle3dError> {
        if !finite3(gravity)
            || !dt.is_finite()
            || dt <= 0.0
            || dt > 1.0
            || !(1..=64).contains(&iterations)
        {
            return Err(OrientedTriangle3dError::InvalidConfig);
        }
        for motion in &mut self.motions {
            let orientation =
                quat_normalize(motion.orientation).ok_or(OrientedTriangle3dError::InvalidBody)?;
            if (norm(quat_rotate(orientation, [1.0, 0.0, 0.0])) - 1.0).abs() > 1e-6 {
                return Err(OrientedTriangle3dError::InvalidBody);
            }
            motion.orientation = orientation;
            let speed = motion.sleep_speed();
            if motion.sleeping && speed <= SLEEP_LINEAR_VELOCITY_3D {
                motion.velocity = [0.0; 3];
                motion.angular_velocity = [0.0; 3];
            } else {
                motion.sleeping = false;
                motion.velocity = add(motion.velocity, scale(gravity, dt));
            }
            motion.update_com();
            if !motion.finite() {
                return Err(OrientedTriangle3dError::InvalidBody);
            }
        }
        Ok(())
    }

    pub(super) fn advance(&mut self, time: f64) -> Result<(), OrientedTriangle3dError> {
        for motion in &mut self.motions {
            // Dynamics integrate the centre of mass; the authoring frame origin
            // is recovered from it so an off-centre composite rotates about its
            // centre of mass instead of its origin.
            let com = add(motion.com, scale(motion.velocity, time));
            if time != 0.0 && norm(motion.angular_velocity) > 0.0 {
                motion.orientation =
                    advance_orientation(motion.orientation, motion.angular_velocity, time)
                        .ok_or(OrientedTriangle3dError::InvalidBody)?;
            }
            motion.com = com;
            motion.center = sub(com, quat_rotate(motion.orientation, motion.com_local));
            if !motion.finite() {
                return Err(OrientedTriangle3dError::InvalidBody);
            }
        }
        Ok(())
    }

    pub(super) fn project_positions(
        &mut self,
        mesh: &TriangleMesh3D,
        iterations: usize,
    ) -> Result<(), OrientedTriangle3dError> {
        for _ in 0..iterations {
            let mut corrected = false;
            for part_index in 0..self.parts.len() {
                let shape = self.part_shape_at(part_index);
                let Some((gap, normal, _)) = shape_mesh_nearest(shape, mesh) else {
                    continue;
                };
                if !gap.is_finite() || !finite3(normal) {
                    return Err(OrientedTriangle3dError::InvalidBody);
                }
                if gap >= 0.0 {
                    continue;
                }
                let penetration = -gap;
                let body = self.parts[part_index].body;
                let motion = &mut self.motions[body];
                motion.center = sub(motion.center, scale(normal, penetration));
                motion.update_com();
                corrected = true;
            }
            if !corrected {
                break;
            }
        }
        for motion in &mut self.motions {
            if !motion.finite() {
                return Err(OrientedTriangle3dError::InvalidBody);
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn collect_contacts(
        &self,
        mesh: &TriangleMesh3D,
    ) -> Result<Vec<PointState>, OrientedTriangle3dError> {
        let mut contacts = Vec::new();
        let mut candidates: Vec<u32> = Vec::new();
        let mut examined = 0usize;
        for part_index in 0..self.parts.len() {
            let part = self.parts[part_index];
            let shape = self.part_shape_at(part_index);
            let margin = self.broadphase_margin(part_index, mesh);
            let aabb = shape.aabb();
            let min = [
                aabb.center[0] - aabb.half_extents[0] - margin,
                aabb.center[1] - aabb.half_extents[1] - margin,
                aabb.center[2] - aabb.half_extents[2] - margin,
            ];
            let max = [
                aabb.center[0] + aabb.half_extents[0] + margin,
                aabb.center[1] + aabb.half_extents[1] + margin,
                aabb.center[2] + aabb.half_extents[2] + margin,
            ];
            mesh.query_aabb_raw(min, max, &mut candidates);
            examined += candidates.len();
            if examined > MAX_BROADPHASE_CANDIDATES_3D {
                return Err(OrientedTriangle3dError::Capacity);
            }
            let motion = self.motions[part.body];
            for &triangle_index in &candidates {
                let triangle = mesh.triangle(triangle_index as usize);
                let tolerance = triangle_contact_tolerance(shape, &triangle);
                let Some(manifold) =
                    shape_triangle_contact_with_tolerance(shape, &triangle, tolerance)
                else {
                    continue;
                };
                for point in manifold.points() {
                    if contacts.len() >= MAX_CONTACTS_3D {
                        return Err(OrientedTriangle3dError::Capacity);
                    }
                    if !finite3(point.position) || !point.penetration.is_finite() {
                        return Err(OrientedTriangle3dError::InvalidBody);
                    }
                    let normal = manifold.normal;
                    if !finite3(normal) || (norm(normal) - 1.0).abs() > 1e-6 {
                        return Err(OrientedTriangle3dError::InvalidBody);
                    }
                    let arm = sub(point.position, motion.com);
                    let tangent = tangent_frame(shape, normal);
                    let c_an = cross(arm, normal);
                    let k_n = motion.inv_mass + dot(c_an, motion.apply_inverse_inertia(c_an));
                    let c_at = [cross(arm, tangent[0]), cross(arm, tangent[1])];
                    let k_t = [
                        motion.inv_mass + dot(c_at[0], motion.apply_inverse_inertia(c_at[0])),
                        motion.inv_mass + dot(c_at[1], motion.apply_inverse_inertia(c_at[1])),
                    ];
                    if !k_n.is_finite()
                        || k_n <= 0.0
                        || k_t.iter().any(|value| !value.is_finite() || *value <= 0.0)
                    {
                        return Err(OrientedTriangle3dError::InvalidBody);
                    }
                    let normal_speed = dot(motion.point_velocity(arm), normal);
                    let target_vn = if normal_speed > RESTITUTION_VELOCITY_THRESHOLD {
                        -part.restitution * normal_speed
                    } else {
                        0.0
                    };
                    contacts.push(PointState {
                        body: part.body,
                        arm,
                        normal,
                        tangent,
                        c_an,
                        c_at,
                        k_n,
                        k_t,
                        target_vn,
                        friction: part.friction,
                        jn: 0.0,
                        jt: [0.0; 2],
                    });
                }
            }
        }
        Ok(contacts)
    }

    fn normal_velocity(&self, contact: &PointState) -> f64 {
        let motion = &self.motions[contact.body];
        dot(motion.point_velocity(contact.arm), contact.normal)
    }

    fn tangent_velocity(&self, contact: &PointState, tangent: usize) -> f64 {
        let motion = &self.motions[contact.body];
        dot(motion.point_velocity(contact.arm), contact.tangent[tangent])
    }

    fn apply_normal(&mut self, contact: &mut PointState, impulse: f64) {
        let motion = &mut self.motions[contact.body];
        motion.velocity = sub(
            motion.velocity,
            scale(contact.normal, impulse * motion.inv_mass),
        );
        motion.angular_velocity = sub(
            motion.angular_velocity,
            scale(motion.apply_inverse_inertia(contact.c_an), impulse),
        );
        contact.jn += impulse;
    }

    fn apply_tangent(&mut self, contact: &mut PointState, tangent: usize, impulse: f64) {
        let motion = &mut self.motions[contact.body];
        motion.velocity = sub(
            motion.velocity,
            scale(contact.tangent[tangent], impulse * motion.inv_mass),
        );
        motion.angular_velocity = sub(
            motion.angular_velocity,
            scale(motion.apply_inverse_inertia(contact.c_at[tangent]), impulse),
        );
        contact.jt[tangent] += impulse;
    }

    fn solve_point(&mut self, contact: &mut PointState) -> bool {
        let mut changed = false;
        let normal_speed = self.normal_velocity(contact);
        let delta = (normal_speed - contact.target_vn) / contact.k_n;
        let next = (contact.jn + delta).max(0.0);
        let apply = next - contact.jn;
        if apply != 0.0 {
            self.apply_normal(contact, apply);
            changed = true;
        }
        if contact.friction > 0.0 {
            let slip_0 = self.tangent_velocity(contact, 0);
            let slip_1 = self.tangent_velocity(contact, 1);
            let candidate_0 = contact.jt[0] + slip_0 / contact.k_t[0];
            let candidate_1 = contact.jt[1] + slip_1 / contact.k_t[1];
            let limit = contact.friction * contact.jn;
            let magnitude = libm::hypot(candidate_0, candidate_1);
            let (next_0, next_1) = if magnitude > limit && magnitude > 0.0 {
                let factor = limit / magnitude;
                (candidate_0 * factor, candidate_1 * factor)
            } else {
                (candidate_0, candidate_1)
            };
            let apply_0 = next_0 - contact.jt[0];
            let apply_1 = next_1 - contact.jt[1];
            if apply_0 != 0.0 {
                self.apply_tangent(contact, 0, apply_0);
                changed = true;
            }
            if apply_1 != 0.0 {
                self.apply_tangent(contact, 1, apply_1);
                changed = true;
            }
        }
        changed
    }

    pub(super) fn solve_contacts(&mut self, contacts: &mut [PointState], iterations: usize) {
        for _ in 0..iterations {
            let mut changed = false;
            for contact in contacts.iter_mut() {
                changed |= self.solve_point(contact);
            }
            if !changed {
                break;
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn settle(&mut self, contacts: &[PointState], gravity: [f64; 3], dt: f64) {
        let count = self.motions.len();
        if contacts.is_empty() {
            for motion in &mut self.motions {
                motion.sleeping = false;
            }
            return;
        }
        let zero_gravity = gravity == [0.0; 3];
        let mut supported = vec![false; count];
        let mut contact_points = vec![0usize; count];
        let mut torques: Vec<Vec<[f64; 3]>> = vec![Vec::new(); count];
        let mut weights = vec![0.0_f64; count];
        for contact in contacts {
            // The mesh supports a body when it lies on the gravity side of the
            // contact normal; a zero-gravity world treats any contact as support.
            if dot(contact.normal, gravity) > 0.0 || zero_gravity {
                supported[contact.body] = true;
            }
            contact_points[contact.body] += 1;
            let normal_impulse = contact.jn.max(0.0);
            let mut torque = scale(cross(contact.arm, contact.normal), -normal_impulse);
            let mut weight = normal_impulse;
            for tangent in 0..2 {
                let tangent_impulse = contact.jt[tangent];
                torque = add(
                    torque,
                    scale(
                        cross(contact.arm, contact.tangent[tangent]),
                        -tangent_impulse,
                    ),
                );
                weight += tangent_impulse.abs();
            }
            if weight > 0.0 {
                torques[contact.body].push(torque);
                weights[contact.body] += weight;
            }
        }
        // A supported body may sleep only when contact impulses bring it
        // (nearly) to rest within the tick. On a slope with insufficient
        // friction the post-solve residual is the downhill acceleration times
        // `dt`; comparing it against a small fraction of the gravity impulse
        // keeps such a body awake instead of freezing it on the slope. Residual:
        // a gentle slope whose residual acceleration is at most 5% of |gravity|
        // (for zero friction, below about 2.9 degrees) still satisfies the
        // limit and can sleep; steeper low-friction slopes stay awake.
        let equilibrium_limit = {
            let gravity_impulse = norm(gravity) * dt;
            if gravity_impulse > 0.0 {
                (0.05 * gravity_impulse).min(SLEEP_LINEAR_VELOCITY_3D)
            } else {
                SLEEP_LINEAR_VELOCITY_3D
            }
        };
        for (index, motion) in self.motions.iter_mut().enumerate() {
            let balanced = contact_points[index] >= 1
                && wrench_balanced(&torques[index], weights[index], motion.sleep_radius);
            let speed = motion.sleep_speed();
            motion.sleeping = supported[index]
                && balanced
                && speed <= SLEEP_LINEAR_VELOCITY_3D
                && speed <= equilibrium_limit;
            if motion.sleeping {
                motion.velocity = [0.0; 3];
                motion.angular_velocity = [0.0; 3];
            }
        }
    }

    fn run_discrete(
        &mut self,
        mesh: &TriangleMesh3D,
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
    ) -> Result<(), OrientedTriangle3dError> {
        self.advance(dt)?;
        self.project_positions(mesh, iterations)?;
        let mut contacts = self.collect_contacts(mesh)?;
        self.solve_contacts(&mut contacts, iterations);
        self.settle(&contacts, gravity, dt);
        Ok(())
    }

    fn publish(&self, bodies: MeshBodies3D<'_>) -> Result<(), OrientedTriangle3dError> {
        let mut box_index = 0usize;
        let mut capsule_index = 0usize;
        let mut sphere_index = 0usize;
        let mut composite_index = 0usize;
        // Validate every motion before writing anything so a failure cannot
        // leave a partially updated caller slice.
        for motion in &self.motions {
            if !motion.finite() {
                return Err(OrientedTriangle3dError::InvalidBody);
            }
        }
        for body in bodies.boxes.iter_mut() {
            let motion = self.motions[box_index];
            body.center = motion.center;
            body.velocity = motion.velocity;
            body.orientation = motion.orientation;
            body.angular_velocity = motion.angular_velocity;
            body.sleeping = motion.sleeping;
            box_index += 1;
        }
        for body in bodies.capsules.iter_mut() {
            let motion = self.motions[capsule_index + bodies.boxes.len()];
            body.center = motion.center;
            body.velocity = motion.velocity;
            body.orientation = motion.orientation;
            body.axis = axis_from_orientation(motion.orientation);
            body.angular_velocity = motion.angular_velocity;
            body.sleeping = motion.sleeping;
            capsule_index += 1;
        }
        for body in bodies.spheres.iter_mut() {
            let motion = self.motions[sphere_index + bodies.boxes.len() + bodies.capsules.len()];
            body.center = motion.center;
            body.velocity = motion.velocity;
            body.orientation = motion.orientation;
            body.angular_velocity = motion.angular_velocity;
            body.sleeping = motion.sleeping;
            sphere_index += 1;
        }
        for body in bodies.composites.iter_mut() {
            let motion = self.motions[composite_index
                + bodies.boxes.len()
                + bodies.capsules.len()
                + bodies.spheres.len()];
            body.center = motion.center;
            body.velocity = motion.velocity;
            body.orientation = motion.orientation;
            body.angular_velocity = motion.angular_velocity;
            body.sleeping = motion.sleeping;
            composite_index += 1;
        }
        Ok(())
    }
}

fn validate_inputs(
    bodies: &MeshBodies3D<'_>,
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), OrientedTriangle3dError> {
    let body_count =
        bodies.boxes.len() + bodies.capsules.len() + bodies.spheres.len() + bodies.composites.len();
    if body_count > MAX_BODIES_3D {
        return Err(OrientedTriangle3dError::Capacity);
    }
    let mut part_count = bodies.boxes.len() + bodies.capsules.len() + bodies.spheres.len();
    for composite in bodies.composites.iter() {
        part_count = part_count.saturating_add(composite.shape.parts.len());
    }
    if part_count > MAX_TOTAL_PARTS_3D {
        return Err(OrientedTriangle3dError::Capacity);
    }
    if !finite3(gravity)
        || !dt.is_finite()
        || dt <= 0.0
        || dt > 1.0
        || !(1..=64).contains(&iterations)
    {
        return Err(OrientedTriangle3dError::InvalidConfig);
    }
    if bodies.boxes.iter().any(|body| !body.valid())
        || bodies.capsules.iter().any(|body| !body.valid())
        || bodies.spheres.iter().any(|body| !body.valid())
        || bodies.composites.iter().any(|body| !body.valid())
    {
        return Err(OrientedTriangle3dError::InvalidBody);
    }
    Ok(())
}

pub(super) fn validate_and_step(
    bodies: MeshBodies3D<'_>,
    mesh: &TriangleMesh3D,
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
    continuous: bool,
) -> Result<(), OrientedTriangle3dError> {
    validate_inputs(&bodies, gravity, dt, iterations)?;
    let mut world = World::build(&bodies)?;
    world.prepare(gravity, dt, iterations)?;
    if continuous {
        world.run_continuous(mesh, gravity, dt, iterations)?;
    } else {
        world.run_discrete(mesh, gravity, dt, iterations)?;
    }
    world.publish(bodies)
}

/// Advances dynamic OBBs, capsules, spheres and composites against a static
/// triangle mesh, resolving contacts at the final pose of each tick.
///
/// The world is bounded by [`MAX_BODIES_3D`] dynamic bodies,
/// [`MAX_TOTAL_PARTS_3D`] parts, [`MAX_CONTACTS_3D`] contact constraints and
/// [`MAX_BROADPHASE_CANDIDATES_3D`] part-triangle candidates. The static mesh
/// is material-less: each body or composite part's `friction` and `restitution`
/// are used against it. Contacts are solved in deterministic body order
/// (boxes, capsules, spheres, composites), part order, then triangle order;
/// each contact point is a sequential-impulse constraint with full 3D angular
/// terms, a two-direction Coulomb friction disk, restitution above
/// [`RESTITUTION_VELOCITY_THRESHOLD`], linear position projection and
/// support-graph sleeping with a contact-wrench balance check. Sleep requires
/// the post-solve sleep speed to be at most both [`SLEEP_LINEAR_VELOCITY_3D`]
/// and `0.05 * |gravity| * dt`; a supported body on a gentle slope with
/// insufficient friction whose residual acceleration is at most 5% of
/// `|gravity|` (below about 2.9 degrees for zero friction) can therefore sleep
/// and stay frozen, a documented residual of the sleep model.
///
/// This entry point integrates the whole tick and resolves contacts at the
/// final pose; use [`step_oriented_bodies_against_mesh_3d_ccd`] for fast or
/// spinning bodies against thin meshes.
///
/// # Errors
/// Returns [`OrientedTriangle3dError::InvalidBody`] for a malformed body or
/// non-finite state, [`OrientedTriangle3dError::InvalidConfig`] for a bad
/// gravity, timestep or iteration count outside `1..=64`, and
/// [`OrientedTriangle3dError::Capacity`] when a budget is exceeded. Inputs are
/// validated before any body is modified; every error leaves the caller's
/// slices unchanged.
pub fn step_oriented_bodies_against_mesh_3d(
    bodies: MeshBodies3D<'_>,
    mesh: &TriangleMesh3D,
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), OrientedTriangle3dError> {
    validate_and_step(bodies, mesh, gravity, dt, iterations, false)
}
