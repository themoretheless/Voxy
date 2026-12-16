//! Unified composite world construction: dynamic poses, part placement, mass
//! properties, broad-phase and static placement for one solver step.
use super::body::{OrientedCompositeBody3D, StaticOrientedComposite3D};
use super::part::{CompositePartShape, CompositeWorldShape, quat_from_y_axis};
use super::sweep::PartKinematics;
use super::{
    CONTACT_TOLERANCE_FACTOR, MAX_BODIES_3D, MAX_PARTS_3D, MAX_STATICS_3D, MAX_TOTAL_PARTS_3D,
    OrientedComposite3dError,
};
use crate::math::{Matrix, add, cross, dot, finite3, norm, sub};
use crate::oriented_3d::{
    ObbBody3D, StaticObb3D, box_inertia_diagonal_3d, quat_conjugate, quat_identity, quat_is_unit,
    quat_mul, quat_rotate,
};
use crate::oriented_capsule_3d::{
    OrientedCapsuleBody3D, StaticOrientedCapsule3D, capsule_inertia_3d,
};
use crate::sphere_3d::{
    SphereBody3D, StaticSphere3D, solid_sphere_inertia, solid_sphere_inverse_inertia,
};

/// Broad-phase margin factor applied to both sides of every part AABB.
///
/// A near-contact box pair can have an enclosing AABB gap up to
/// `3 + 2*sqrt(3)` times the largest half extent while its SAT gap is inside
/// the near-contact band; expanding both participants by `4 * extent` keeps
/// every near-contact pair in the broad phase.
const BROADPHASE_MARGIN_FACTOR: f64 = 4.0;
pub(super) const WORLD: usize = 0;

/// Dynamic bodies taking part in one composite scene step.
#[derive(Debug, Default)]
pub struct CompositeBodies3D<'a> {
    /// Dynamic composites (multi-part oriented bodies).
    pub composites: &'a mut [OrientedCompositeBody3D],
    /// Dynamic oriented boxes.
    pub obbs: &'a mut [ObbBody3D],
    /// Dynamic oriented capsules.
    pub capsules: &'a mut [OrientedCapsuleBody3D],
    /// Dynamic spheres.
    pub spheres: &'a mut [SphereBody3D],
}

impl<'a> CompositeBodies3D<'a> {
    /// Scene with only dynamic composites; the other body lists are empty.
    #[must_use]
    pub fn new(composites: &'a mut [OrientedCompositeBody3D]) -> Self {
        Self {
            composites,
            obbs: &mut [],
            capsules: &mut [],
            spheres: &mut [],
        }
    }
}

/// Static bodies colliding with [`CompositeBodies3D`] in one step.
#[derive(Debug, Default)]
pub struct CompositeStatics3D<'a> {
    /// Static composites.
    pub composites: &'a [StaticOrientedComposite3D],
    /// Static oriented boxes.
    pub obbs: &'a [StaticObb3D],
    /// Static oriented capsules.
    pub capsules: &'a [StaticOrientedCapsule3D],
    /// Static spheres.
    pub spheres: &'a [StaticSphere3D],
}

impl<'a> CompositeStatics3D<'a> {
    /// Static scene with the four static shape lists.
    #[must_use]
    pub fn new(
        composites: &'a [StaticOrientedComposite3D],
        obbs: &'a [StaticObb3D],
        capsules: &'a [StaticOrientedCapsule3D],
        spheres: &'a [StaticSphere3D],
    ) -> Self {
        Self {
            composites,
            obbs,
            capsules,
            spheres,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Motion3 {
    /// World position of the body-frame origin.
    pub(super) center: [f64; 3],
    /// World centre of mass.
    pub(super) com: [f64; 3],
    /// Centre of mass in the body frame.
    pub(super) com_local: [f64; 3],
    /// Centre-of-mass velocity.
    pub(super) velocity: [f64; 3],
    pub(super) orientation: [f64; 4],
    pub(super) angular_velocity: [f64; 3],
    pub(super) inv_mass: f64,
    /// Inverse inertia tensor about the centre of mass in the body frame.
    pub(super) inv_inertia_local: Matrix,
    /// Rim-speed radius used by the sleep threshold.
    pub(super) sleep_radius: f64,
    /// Enclosing radius about the centre of mass used by broad-phase culling.
    pub(super) bounding_radius: f64,
    pub(super) sleeping: bool,
}

impl Default for Motion3 {
    fn default() -> Self {
        Self {
            center: [0.0; 3],
            com: [0.0; 3],
            com_local: [0.0; 3],
            velocity: [0.0; 3],
            orientation: quat_identity(),
            angular_velocity: [0.0; 3],
            inv_mass: 0.0,
            inv_inertia_local: [[0.0; 3]; 3],
            sleep_radius: 0.0,
            bounding_radius: 0.0,
            sleeping: false,
        }
    }
}

impl Motion3 {
    pub(super) fn apply_inverse_inertia(&self, torque: [f64; 3]) -> [f64; 3] {
        if self.inv_mass == 0.0 {
            return [0.0; 3];
        }
        let local = quat_rotate(quat_conjugate(self.orientation), torque);
        let scaled = std::array::from_fn(|row| dot(self.inv_inertia_local[row], local));
        quat_rotate(self.orientation, scaled)
    }

    pub(super) fn point_velocity(&self, arm: [f64; 3]) -> [f64; 3] {
        add(self.velocity, cross(self.angular_velocity, arm))
    }

    pub(super) fn valid(&self, dynamic: bool) -> bool {
        finite3(self.center)
            && finite3(self.com)
            && finite3(self.com_local)
            && finite3(self.velocity)
            && finite3(self.angular_velocity)
            && quat_is_unit(self.orientation)
            && self.inv_mass.is_finite()
            && self.inv_mass >= 0.0
            && (!dynamic || self.inv_mass > 0.0)
            && self
                .inv_inertia_local
                .iter()
                .flatten()
                .all(|value| value.is_finite())
            && self.sleep_radius.is_finite()
            && self.sleep_radius >= 0.0
            && self.bounding_radius.is_finite()
            && self.bounding_radius >= 0.0
    }
}

/// One local part placed in the world through its owner motion.
///
/// For `owner == WORLD`, `local_offset` and `local_orientation` are the static
/// world pose directly. Otherwise the world pose is the owner pose composed
/// with the local part pose.
#[derive(Clone, Copy, Debug)]
pub(super) struct Part3 {
    pub(super) owner: usize,
    pub(super) local_offset: [f64; 3],
    pub(super) local_orientation: [f64; 4],
    pub(super) shape: CompositePartShape,
    pub(super) restitution: f64,
    pub(super) friction: f64,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct DynamicRange {
    pub(super) motion: usize,
    pub(super) start: usize,
    pub(super) end: usize,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct StaticRange {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) center: [f64; 3],
    pub(super) radius: f64,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct BodyCounts {
    pub(super) composites: usize,
    pub(super) obbs: usize,
    pub(super) capsules: usize,
    pub(super) spheres: usize,
}

pub(super) struct World {
    pub(super) motions: Vec<Motion3>,
    pub(super) parts: Vec<Part3>,
    pub(super) dynamic_ranges: Vec<DynamicRange>,
    pub(super) static_ranges: Vec<StaticRange>,
    pub(super) counts: BodyCounts,
    pub(super) tolerance_margin: f64,
}

fn diagonal_matrix(diagonal: [f64; 3]) -> Matrix {
    [
        [diagonal[0], 0.0, 0.0],
        [0.0, diagonal[1], 0.0],
        [0.0, 0.0, diagonal[2]],
    ]
}

fn static_sphere_valid(fixed: &StaticSphere3D) -> bool {
    fixed.center.iter().all(|value| value.is_finite())
        && fixed.radius.is_finite()
        && fixed.radius > 0.0
        && fixed.restitution.is_finite()
        && (0.0..=1.0).contains(&fixed.restitution)
        && fixed.friction.is_finite()
        && fixed.friction >= 0.0
}

fn validate_counts(
    bodies: &CompositeBodies3D<'_>,
    statics: &CompositeStatics3D<'_>,
) -> Result<(), OrientedComposite3dError> {
    let dynamic_count =
        bodies.composites.len() + bodies.obbs.len() + bodies.capsules.len() + bodies.spheres.len();
    let static_count = statics.composites.len()
        + statics.obbs.len()
        + statics.capsules.len()
        + statics.spheres.len();
    if dynamic_count > MAX_BODIES_3D || static_count > MAX_STATICS_3D {
        return Err(OrientedComposite3dError::Capacity);
    }
    let mut total_parts = bodies.obbs.len() + bodies.capsules.len() + bodies.spheres.len();
    for composite in &*bodies.composites {
        if composite.shape.parts.len() > MAX_PARTS_3D {
            return Err(OrientedComposite3dError::Capacity);
        }
        total_parts += composite.shape.parts.len();
    }
    for composite in statics.composites {
        if composite.shape.parts.len() > MAX_PARTS_3D {
            return Err(OrientedComposite3dError::Capacity);
        }
        total_parts += composite.shape.parts.len();
    }
    total_parts += statics.obbs.len() + statics.capsules.len() + statics.spheres.len();
    if total_parts > MAX_TOTAL_PARTS_3D {
        return Err(OrientedComposite3dError::Capacity);
    }
    if bodies.composites.iter().any(|body| !body.valid())
        || bodies.obbs.iter().any(|body| !body.valid())
        || bodies.capsules.iter().any(|body| !body.valid())
        || bodies.spheres.iter().any(|body| !body.valid())
        || statics.composites.iter().any(|fixed| !fixed.valid())
        || statics.obbs.iter().any(|fixed| !fixed.valid())
        || statics.capsules.iter().any(|fixed| !fixed.valid())
        || statics
            .spheres
            .iter()
            .any(|fixed| !static_sphere_valid(fixed))
    {
        return Err(OrientedComposite3dError::InvalidBody);
    }
    Ok(())
}

impl World {
    #[allow(clippy::too_many_lines)]
    pub(super) fn build(
        bodies: &CompositeBodies3D<'_>,
        statics: &CompositeStatics3D<'_>,
    ) -> Result<Self, OrientedComposite3dError> {
        validate_counts(bodies, statics)?;
        let dynamic_count = bodies.composites.len()
            + bodies.obbs.len()
            + bodies.capsules.len()
            + bodies.spheres.len();
        let static_count = statics.composites.len()
            + statics.obbs.len()
            + statics.capsules.len()
            + statics.spheres.len();
        let mut motions = Vec::with_capacity(dynamic_count + 1);
        motions.push(Motion3::default());
        let mut parts: Vec<Part3> = Vec::with_capacity(dynamic_count + static_count);
        let mut dynamic_ranges = Vec::with_capacity(dynamic_count);
        let mut static_ranges = Vec::with_capacity(static_count);
        let mut extent = 0.0_f64;

        for body in &*bodies.composites {
            let shape = &body.shape;
            let com_local = shape.center_of_mass_local();
            let mass = shape.total_mass();
            let inv_mass = mass.recip();
            let inv_inertia_local = shape
                .inverse_inertia_local()
                .ok_or(OrientedComposite3dError::InvalidBody)?;
            let sleep_radius = shape.bounding_radius_about_com();
            let motion_index = motions.len();
            let center = body.center;
            let orientation = body.orientation;
            let com = add(center, quat_rotate(orientation, com_local));
            motions.push(Motion3 {
                center,
                com,
                com_local,
                velocity: body.velocity,
                orientation,
                angular_velocity: body.angular_velocity,
                inv_mass,
                inv_inertia_local,
                sleep_radius,
                bounding_radius: sleep_radius,
                sleeping: body.sleeping,
            });
            let start = parts.len();
            for part in &shape.parts {
                parts.push(Part3 {
                    owner: motion_index,
                    local_offset: part.local_offset,
                    local_orientation: part.local_orientation,
                    shape: part.shape,
                    restitution: part.restitution,
                    friction: part.friction,
                });
                extent = extent.max(part.shape.max_extent());
            }
            dynamic_ranges.push(DynamicRange {
                motion: motion_index,
                start,
                end: parts.len(),
            });
        }

        for body in &*bodies.obbs {
            let diagonal = box_inertia_diagonal_3d(body.mass, body.half_extents);
            if !diagonal
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
            {
                return Err(OrientedComposite3dError::InvalidBody);
            }
            let inv_inertia_local = diagonal_matrix([
                diagonal[0].recip(),
                diagonal[1].recip(),
                diagonal[2].recip(),
            ]);
            let sleep_radius = body
                .half_extents
                .iter()
                .fold(0.0_f64, |best, value| best.max(*value));
            let bounding_radius = norm(body.half_extents);
            let motion_index = motions.len();
            motions.push(Motion3 {
                center: body.center,
                com: body.center,
                com_local: [0.0; 3],
                velocity: body.velocity,
                orientation: body.orientation,
                angular_velocity: body.angular_velocity,
                inv_mass: body.mass.recip(),
                inv_inertia_local,
                sleep_radius,
                bounding_radius,
                sleeping: body.sleeping,
            });
            let start = parts.len();
            parts.push(Part3 {
                owner: motion_index,
                local_offset: [0.0; 3],
                local_orientation: quat_identity(),
                shape: CompositePartShape::Box {
                    half_extents: body.half_extents,
                },
                restitution: body.restitution,
                friction: body.friction,
            });
            extent = extent.max(
                body.half_extents
                    .iter()
                    .fold(0.0_f64, |best, value| best.max(*value)),
            );
            dynamic_ranges.push(DynamicRange {
                motion: motion_index,
                start,
                end: parts.len(),
            });
        }

        for body in &*bodies.capsules {
            // Capsules follow the `oriented_capsule_3d` contract: a directly
            // mutated `axis` is authoritative and a stale `orientation` is
            // resynchronised from it before geometry and motion are built.
            let mut body = *body;
            if !body.sync_orientation_from_axis() {
                return Err(OrientedComposite3dError::InvalidBody);
            }
            let inertia = capsule_inertia_3d(body.mass, body.half_segment, body.radius);
            if !(inertia.axial.is_finite()
                && inertia.axial > 0.0
                && inertia.perpendicular.is_finite()
                && inertia.perpendicular > 0.0
                && inertia.axial.recip().is_finite()
                && inertia.perpendicular.recip().is_finite())
            {
                return Err(OrientedComposite3dError::InvalidBody);
            }
            let inv_inertia_local = diagonal_matrix([
                inertia.perpendicular.recip(),
                inertia.axial.recip(),
                inertia.perpendicular.recip(),
            ]);
            let sleep_radius = body.half_segment + body.radius;
            let motion_index = motions.len();
            motions.push(Motion3 {
                center: body.center,
                com: body.center,
                com_local: [0.0; 3],
                velocity: body.velocity,
                orientation: body.orientation,
                angular_velocity: body.angular_velocity,
                inv_mass: body.mass.recip(),
                inv_inertia_local,
                sleep_radius,
                bounding_radius: sleep_radius,
                sleeping: body.sleeping,
            });
            let start = parts.len();
            parts.push(Part3 {
                owner: motion_index,
                local_offset: [0.0; 3],
                local_orientation: quat_identity(),
                shape: CompositePartShape::Capsule {
                    half_segment: body.half_segment,
                    radius: body.radius,
                },
                restitution: body.restitution,
                friction: body.friction,
            });
            extent = extent.max(body.half_segment + body.radius);
            dynamic_ranges.push(DynamicRange {
                motion: motion_index,
                start,
                end: parts.len(),
            });
        }

        for body in &*bodies.spheres {
            let inertia = solid_sphere_inertia(body.mass, body.radius);
            let inverse = solid_sphere_inverse_inertia(body.mass, body.radius);
            if !(inertia.is_finite() && inertia > 0.0 && inverse.is_finite() && inverse > 0.0) {
                return Err(OrientedComposite3dError::InvalidBody);
            }
            let motion_index = motions.len();
            motions.push(Motion3 {
                center: body.center,
                com: body.center,
                com_local: [0.0; 3],
                velocity: body.velocity,
                orientation: body.orientation,
                angular_velocity: body.angular_velocity,
                inv_mass: body.mass.recip(),
                inv_inertia_local: diagonal_matrix([inverse; 3]),
                sleep_radius: body.radius,
                bounding_radius: body.radius,
                sleeping: body.sleeping,
            });
            let start = parts.len();
            parts.push(Part3 {
                owner: motion_index,
                local_offset: [0.0; 3],
                local_orientation: quat_identity(),
                shape: CompositePartShape::Capsule {
                    half_segment: 0.0,
                    radius: body.radius,
                },
                restitution: body.restitution,
                friction: body.friction,
            });
            extent = extent.max(body.radius);
            dynamic_ranges.push(DynamicRange {
                motion: motion_index,
                start,
                end: parts.len(),
            });
        }

        // Static parts are placed in world space with the world owner, so the
        // same world-pose formula applies with an identity owner motion.
        for fixed in statics.composites {
            let start = parts.len();
            for part in &fixed.shape.parts {
                let world_center = add(
                    fixed.center,
                    quat_rotate(fixed.orientation, part.local_offset),
                );
                let world_orientation = quat_mul(fixed.orientation, part.local_orientation);
                parts.push(Part3 {
                    owner: WORLD,
                    local_offset: world_center,
                    local_orientation: world_orientation,
                    shape: part.shape,
                    restitution: part.restitution,
                    friction: part.friction,
                });
                extent = extent.max(part.shape.max_extent());
            }
            static_ranges.push(StaticRange {
                start,
                end: parts.len(),
                center: fixed.center,
                radius: fixed.bounding_radius(),
            });
        }

        let static_sphere =
            |center: [f64; 3], radius: f64, restitution: f64, friction: f64| Part3 {
                owner: WORLD,
                local_offset: center,
                local_orientation: quat_identity(),
                shape: CompositePartShape::Capsule {
                    half_segment: 0.0,
                    radius,
                },
                restitution,
                friction,
            };

        for fixed in statics.obbs {
            let start = parts.len();
            parts.push(Part3 {
                owner: WORLD,
                local_offset: fixed.center,
                local_orientation: fixed.rotation,
                shape: CompositePartShape::Box {
                    half_extents: fixed.half_extents,
                },
                restitution: fixed.restitution,
                friction: fixed.friction,
            });
            extent = extent.max(
                fixed
                    .half_extents
                    .iter()
                    .fold(0.0_f64, |best, value| best.max(*value)),
            );
            static_ranges.push(StaticRange {
                start,
                end: parts.len(),
                center: fixed.center,
                radius: norm(fixed.half_extents),
            });
        }

        for fixed in statics.capsules {
            let start = parts.len();
            parts.push(Part3 {
                owner: WORLD,
                local_offset: fixed.center,
                local_orientation: quat_from_y_axis(fixed.axis),
                shape: CompositePartShape::Capsule {
                    half_segment: fixed.half_segment,
                    radius: fixed.radius,
                },
                restitution: fixed.restitution,
                friction: fixed.friction,
            });
            extent = extent.max(fixed.half_segment + fixed.radius);
            static_ranges.push(StaticRange {
                start,
                end: parts.len(),
                center: fixed.center,
                radius: fixed.half_segment + fixed.radius,
            });
        }

        for fixed in statics.spheres {
            let start = parts.len();
            parts.push(static_sphere(
                fixed.center,
                fixed.radius,
                fixed.restitution,
                fixed.friction,
            ));
            extent = extent.max(fixed.radius);
            static_ranges.push(StaticRange {
                start,
                end: parts.len(),
                center: fixed.center,
                radius: fixed.radius,
            });
        }

        let margin = (BROADPHASE_MARGIN_FACTOR * extent)
            .max((CONTACT_TOLERANCE_FACTOR + 1e-2) * extent.max(1.0))
            .max(1e-12);
        let counts = BodyCounts {
            composites: bodies.composites.len(),
            obbs: bodies.obbs.len(),
            capsules: bodies.capsules.len(),
            spheres: bodies.spheres.len(),
        };
        let world = Self {
            motions,
            parts,
            dynamic_ranges,
            static_ranges,
            counts,
            tolerance_margin: margin,
        };
        if !world.motions.iter().all(|motion| motion.valid(false)) {
            return Err(OrientedComposite3dError::InvalidBody);
        }
        if world.parts.iter().any(|part| !part.shape.valid()) {
            return Err(OrientedComposite3dError::InvalidBody);
        }
        Ok(world)
    }

    pub(super) fn part_pose(&self, index: usize) -> ([f64; 3], [f64; 4]) {
        let part = self.parts[index];
        let motion = self.motions[part.owner];
        let center = add(
            motion.center,
            quat_rotate(motion.orientation, part.local_offset),
        );
        let orientation = quat_mul(motion.orientation, part.local_orientation);
        (center, orientation)
    }

    pub(super) fn world_shape(&self, index: usize) -> CompositeWorldShape {
        let part = self.parts[index];
        let (center, orientation) = self.part_pose(index);
        part.shape.world_shape(center, orientation)
    }

    pub(super) fn part_kinematics(&self, index: usize) -> PartKinematics {
        let part = self.parts[index];
        let motion = self.motions[part.owner];
        let shape = self.world_shape(index);
        let (center, _) = self.part_pose(index);
        if part.owner == WORLD {
            return PartKinematics::new(shape, center, [0.0; 3], [0.0; 3], [0.0; 3], 0.0, true);
        }
        let arm = sub(center, motion.com);
        let sweep_radius = shape.sweep_rotation_radius();
        PartKinematics::new(
            shape,
            center,
            motion.velocity,
            motion.angular_velocity,
            arm,
            sweep_radius,
            false,
        )
    }

    pub(super) fn broadphase(&self, margin: f64) -> Vec<(usize, usize)> {
        let count = self.parts.len();
        if count < 2 {
            return Vec::new();
        }
        let mut min_x = vec![0.0_f64; count];
        let mut max_x = vec![0.0_f64; count];
        let mut min_y = vec![0.0_f64; count];
        let mut max_y = vec![0.0_f64; count];
        let mut min_z = vec![0.0_f64; count];
        let mut max_z = vec![0.0_f64; count];
        for index in 0..count {
            let aabb = self.world_shape(index).aabb();
            min_x[index] = aabb.center[0] - aabb.half_extents[0] - margin;
            max_x[index] = aabb.center[0] + aabb.half_extents[0] + margin;
            min_y[index] = aabb.center[1] - aabb.half_extents[1] - margin;
            max_y[index] = aabb.center[1] + aabb.half_extents[1] + margin;
            min_z[index] = aabb.center[2] - aabb.half_extents[2] - margin;
            max_z[index] = aabb.center[2] + aabb.half_extents[2] + margin;
        }
        let mut order: Vec<usize> = (0..count).collect();
        order.sort_by(|&a, &b| min_x[a].total_cmp(&min_x[b]).then(a.cmp(&b)));
        let mut active: Vec<usize> = Vec::new();
        let mut pairs = Vec::new();
        for &index in &order {
            active.retain(|&other| max_x[other] >= min_x[index]);
            for &other in &active {
                if self.parts[other].owner == self.parts[index].owner {
                    continue;
                }
                if self.parts[other].owner == WORLD && self.parts[index].owner == WORLD {
                    continue;
                }
                if min_y[other] > max_y[index] || min_y[index] > max_y[other] {
                    continue;
                }
                if min_z[other] > max_z[index] || min_z[index] > max_z[other] {
                    continue;
                }
                let pair = if other < index {
                    (other, index)
                } else {
                    (index, other)
                };
                pairs.push(pair);
            }
            active.push(index);
        }
        pairs.sort_unstable();
        pairs
    }

    pub(super) fn contact_pairs(&self) -> Vec<(usize, usize)> {
        self.broadphase(self.tolerance_margin)
    }
}
