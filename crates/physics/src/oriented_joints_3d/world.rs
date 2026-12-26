//! Unified joint world construction: dynamic poses, part placement, mass
//! properties, static placement, endpoint resolution and broad-phase.
use super::types::{
    HingeLimits, HingeMotor, JointBodyHandle, JointEndpoint, JointStaticHandle, OrientedJoint3D,
};
use super::{
    CONTACT_TOLERANCE_FACTOR, HINGE_ANTIPARALLEL_TOLERANCE, MAX_BODIES_3D, MAX_JOINTS_3D,
    MAX_PARTS_3D, MAX_STATICS_3D, MAX_TOTAL_PARTS_3D, OrientedJoints3dError,
};
use crate::math::{Matrix, add, cross, dot, finite3, norm, sub};
use crate::oriented_3d::{
    ObbBody3D, StaticObb3D, box_inertia_diagonal_3d, quat_conjugate, quat_identity, quat_is_unit,
    quat_mul, quat_normalize, quat_rotate,
};
use crate::oriented_capsule_3d::{
    OrientedCapsuleBody3D, StaticOrientedCapsule3D, capsule_inertia_3d,
};
use crate::oriented_composite_3d::{
    CompositePartShape, CompositeWorldShape, OrientedCompositeBody3D, StaticOrientedComposite3D,
};
use crate::sphere_3d::{
    SphereBody3D, StaticSphere3D, solid_sphere_inertia, solid_sphere_inverse_inertia,
};

/// Broad-phase margin factor applied to both sides of every part AABB.
const BROADPHASE_MARGIN_FACTOR: f64 = 4.0;
/// Motion slot of the static world. Dynamic bodies start at slot one.
pub(crate) const WORLD: usize = 0;

/// Dynamic bodies taking part in one jointed step.
#[derive(Debug, Default)]
pub struct JointBodies3D<'a> {
    /// Dynamic oriented composites (multi-part bodies).
    pub composites: &'a mut [OrientedCompositeBody3D],
    /// Dynamic oriented boxes.
    pub obbs: &'a mut [ObbBody3D],
    /// Dynamic oriented capsules.
    pub capsules: &'a mut [OrientedCapsuleBody3D],
    /// Dynamic spheres.
    pub spheres: &'a mut [SphereBody3D],
}

impl<'a> JointBodies3D<'a> {
    /// Scene with all four dynamic body lists.
    #[must_use]
    pub fn new(
        composites: &'a mut [OrientedCompositeBody3D],
        obbs: &'a mut [ObbBody3D],
        capsules: &'a mut [OrientedCapsuleBody3D],
        spheres: &'a mut [SphereBody3D],
    ) -> Self {
        Self {
            composites,
            obbs,
            capsules,
            spheres,
        }
    }
}

/// Static bodies colliding with and anchoring [`JointBodies3D`].
#[derive(Debug, Default)]
pub struct JointStatics3D<'a> {
    /// Static composites.
    pub composites: &'a [StaticOrientedComposite3D],
    /// Static oriented boxes.
    pub obbs: &'a [StaticObb3D],
    /// Static oriented capsules.
    pub capsules: &'a [StaticOrientedCapsule3D],
    /// Static spheres.
    pub spheres: &'a [StaticSphere3D],
}

impl<'a> JointStatics3D<'a> {
    /// Static scene with all four static body lists.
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

/// Rigid-body motion state used by the joint solver.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Motion3 {
    /// World position of the body-frame origin.
    pub(crate) center: [f64; 3],
    /// World centre of mass.
    pub(crate) com: [f64; 3],
    /// Centre of mass in the body frame.
    pub(crate) com_local: [f64; 3],
    /// Centre-of-mass velocity.
    pub(crate) velocity: [f64; 3],
    /// Body-to-world unit orientation quaternion `[x, y, z, w]`.
    pub(crate) orientation: [f64; 4],
    /// World-frame angular velocity about the centre of mass.
    pub(crate) angular_velocity: [f64; 3],
    pub(crate) inv_mass: f64,
    /// Inverse inertia tensor about the centre of mass in the body frame.
    pub(crate) inv_inertia_local: Matrix,
    /// Rim-speed radius used by the sleep threshold.
    pub(crate) sleep_radius: f64,
    /// Enclosing radius about the centre of mass used by CCD and broad-phase.
    pub(crate) bounding_radius: f64,
    pub(crate) sleeping: bool,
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
    /// Applies the world inverse inertia tensor to a world torque impulse.
    pub(crate) fn apply_inverse_inertia(&self, torque: [f64; 3]) -> [f64; 3] {
        if self.inv_mass == 0.0 {
            return [0.0; 3];
        }
        let local = quat_rotate(quat_conjugate(self.orientation), torque);
        let scaled = std::array::from_fn(|row| dot(self.inv_inertia_local[row], local));
        quat_rotate(self.orientation, scaled)
    }

    /// World-space velocity of a point at `arm` from the centre of mass:
    /// `velocity + angular_velocity x arm`.
    pub(crate) fn point_velocity(&self, arm: [f64; 3]) -> [f64; 3] {
        add(self.velocity, cross(self.angular_velocity, arm))
    }

    /// World inverse inertia tensor `R I_local^-1 R^T` as columns.
    pub(crate) fn inverse_inertia_world(&self) -> Matrix {
        if self.inv_mass == 0.0 {
            return [[0.0; 3]; 3];
        }
        let columns: [[f64; 3]; 3] = std::array::from_fn(|axis| {
            let mut unit = [0.0; 3];
            unit[axis] = 1.0;
            self.apply_inverse_inertia(unit)
        });
        let matrix: Matrix =
            std::array::from_fn(|row| [columns[0][row], columns[1][row], columns[2][row]]);
        matrix
    }

    pub(crate) fn valid(&self, dynamic: bool) -> bool {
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
pub(crate) struct Part3 {
    pub(crate) owner: usize,
    pub(crate) local_offset: [f64; 3],
    pub(crate) local_orientation: [f64; 4],
    pub(crate) shape: CompositePartShape,
    pub(crate) restitution: f64,
    pub(crate) friction: f64,
}

/// Resolved endpoint: either a dynamic-body attachment (motion index and local
/// anchor/frame) or a fixed world-space anchor/frame (world/static body).
///
/// `fixed_velocity` and `fixed_angular_velocity` are the anchor point linear
/// velocity (world m/s) and reference-frame angular velocity (world rad/s) for
/// a moving world anchor; they are zero for fixed world and static endpoints.
/// The endpoint's pose stays fixed for the step, so position projection never
/// moves the target; only joint velocity constraints and CCD bounds consult
/// these fields.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EndpointBinding {
    pub(crate) motion: usize,
    pub(crate) local_anchor: [f64; 3],
    pub(crate) local_frame: [f64; 4],
    pub(crate) fixed_anchor: [f64; 3],
    pub(crate) fixed_frame: [f64; 4],
    pub(crate) fixed_velocity: [f64; 3],
    pub(crate) fixed_angular_velocity: [f64; 3],
}

/// Resolved joint kind with the joint parameters flattened.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ResolvedKind {
    Distance {
        rest_length: f64,
        stiffness: f64,
        damping: f64,
        max_force: Option<f64>,
    },
    Fixed {
        lock_orientation: bool,
    },
    Hinge {
        axis_a: [f64; 3],
        axis_b: [f64; 3],
        limits: Option<HingeLimits>,
        motor: Option<HingeMotor>,
        reference_angle: f64,
    },
}

/// Joint with both endpoints resolved against the body/static slices.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ResolvedJoint {
    pub(crate) a: EndpointBinding,
    pub(crate) b: EndpointBinding,
    pub(crate) kind: ResolvedKind,
}

/// Body counts per kind, used to publish state back in slice order.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct BodyCounts {
    pub(crate) composites: usize,
    pub(crate) obbs: usize,
    pub(crate) capsules: usize,
    pub(crate) spheres: usize,
}

pub(crate) struct World {
    pub(crate) motions: Vec<Motion3>,
    pub(crate) parts: Vec<Part3>,
    pub(crate) joints: Vec<ResolvedJoint>,
    /// `true` for motion slots referenced by a joint; such bodies stay awake.
    pub(crate) jointed: Vec<bool>,
    /// Number of joint endpoints attached to each motion slot, used to pick
    /// the less-constrained body for single-body hinge angle corrections.
    pub(crate) joint_degrees: Vec<usize>,
    /// Sorted pairs of directly jointed dynamic motion slots. Contacts between
    /// directly jointed bodies are disabled (Box2D `collideConnected = false`
    /// semantics), so a hinge or weld never fights contact penetration at its
    /// own anchor.
    pub(crate) connected_pairs: Vec<(usize, usize)>,
    /// Per dynamic motion: CCD anchor-speed hint (m/s) propagated transitively
    /// through the dynamic joint graph. For every moving world anchor reachable
    /// from the motion through a chain of joints, this bounds
    /// `|anchor velocity| + |anchor angular velocity| * distance(body COM,
    /// anchor)`; the motion's own sliding/rotational motion is added by the
    /// adaptive motion bound. A directly jointed body therefore gets the anchor
    /// point speed, and a downstream chain member gets its tangential lever-arm
    /// speed as well, so the whole chain substeps for a fast moving/yawing
    /// platform before it can be projected across a thin obstacle.
    pub(crate) anchor_linear_speed: Vec<f64>,
    /// Per dynamic motion: target-frame angular speed (rad/s) propagated
    /// transitively through the dynamic joint graph from moving world anchors.
    pub(crate) anchor_angular_speed: Vec<f64>,
    pub(crate) tolerance_margin: f64,
    /// Smallest part feature over the whole scene, used by adaptive CCD.
    pub(crate) min_feature: f64,
    pub(crate) counts: BodyCounts,
}

fn diagonal_matrix(diagonal: [f64; 3]) -> Matrix {
    [
        [diagonal[0], 0.0, 0.0],
        [0.0, diagonal[1], 0.0],
        [0.0, 0.0, diagonal[2]],
    ]
}

/// Deterministic unit vector perpendicular to `axis`.
fn canonical_perpendicular(axis: [f64; 3]) -> [f64; 3] {
    let mut best = 0usize;
    let mut best_abs = axis[0].abs();
    for (index, &value) in axis.iter().enumerate().skip(1) {
        if value.abs() < best_abs {
            best_abs = value.abs();
            best = index;
        }
    }
    let mut base = [0.0; 3];
    base[best] = 1.0;
    let projection = dot(base, axis);
    let raw = sub(base, crate::math::scale(axis, projection));
    let length = norm(raw);
    let normal = if length.is_finite() && length > 0.0 {
        crate::math::scale(raw, length.recip())
    } else {
        [1.0, 0.0, 0.0]
    };
    let sign = normal
        .iter()
        .find(|value| **value != 0.0)
        .map_or(1.0, |value| if *value < 0.0 { -1.0 } else { 1.0 });
    crate::math::scale(normal, sign)
}

/// Shortest-arc unit quaternion mapping body-local `+Y` onto `axis`.
fn quat_from_y_axis(axis: [f64; 3]) -> [f64; 4] {
    let up = [0.0, 1.0, 0.0];
    let dot_value = dot(up, axis);
    if dot_value >= 1.0 - 1e-15 {
        return quat_identity();
    }
    if dot_value <= -1.0 + 1e-15 {
        return [1.0, 0.0, 0.0, 0.0];
    }
    let cross_value = cross(up, axis);
    quat_normalize([
        cross_value[0],
        cross_value[1],
        cross_value[2],
        1.0 + dot_value,
    ])
    .unwrap_or_else(quat_identity)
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
    bodies: &JointBodies3D<'_>,
    statics: &JointStatics3D<'_>,
    joints: &[OrientedJoint3D],
) -> Result<(), OrientedJoints3dError> {
    let dynamic_count =
        bodies.composites.len() + bodies.obbs.len() + bodies.capsules.len() + bodies.spheres.len();
    let static_count = statics.composites.len()
        + statics.obbs.len()
        + statics.capsules.len()
        + statics.spheres.len();
    if dynamic_count > MAX_BODIES_3D || static_count > MAX_STATICS_3D {
        return Err(OrientedJoints3dError::Capacity);
    }
    if joints.len() > MAX_JOINTS_3D {
        return Err(OrientedJoints3dError::Capacity);
    }
    let mut total_parts = bodies.obbs.len() + bodies.capsules.len() + bodies.spheres.len();
    for composite in &*bodies.composites {
        if composite.shape.parts.len() > MAX_PARTS_3D {
            return Err(OrientedJoints3dError::Capacity);
        }
        total_parts += composite.shape.parts.len();
    }
    for composite in statics.composites {
        if composite.shape.parts.len() > MAX_PARTS_3D {
            return Err(OrientedJoints3dError::Capacity);
        }
        total_parts += composite.shape.parts.len();
    }
    total_parts += statics.obbs.len() + statics.capsules.len() + statics.spheres.len();
    if total_parts > MAX_TOTAL_PARTS_3D {
        return Err(OrientedJoints3dError::Capacity);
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
        return Err(OrientedJoints3dError::InvalidBody);
    }
    if joints.iter().any(|joint| !joint.valid()) {
        return Err(OrientedJoints3dError::InvalidJoint);
    }
    Ok(())
}

/// World orientation of an endpoint's attachment frame.
fn binding_attachment_frame(motions: &[Motion3], binding: &EndpointBinding) -> [f64; 4] {
    if binding.motion == WORLD {
        binding.fixed_frame
    } else {
        quat_mul(motions[binding.motion].orientation, binding.local_frame)
    }
}

/// True when two unit hinge axes point nearly opposite (dot negative and cross
/// magnitude within [`HINGE_ANTIPARALLEL_TOLERANCE`]). Such a hinge can never
/// be aligned by the cross-product error and has an ambiguous angle sign, so
/// the joint is rejected instead of silently misbehaving.
pub(crate) fn hinge_axes_antiparallel(axis_a: [f64; 3], axis_b: [f64; 3]) -> bool {
    dot(axis_a, axis_b) < 0.0 && norm(cross(axis_a, axis_b)) <= HINGE_ANTIPARALLEL_TOLERANCE
}

/// Static body pose `(center, body-to-world orientation)` used to attach
/// static endpoints.
type StaticPose = ([f64; 3], [f64; 4]);

struct StaticPoses {
    obbs: Vec<StaticPose>,
    capsules: Vec<StaticPose>,
    spheres: Vec<StaticPose>,
    composites: Vec<StaticPose>,
}

fn resolve_endpoint(
    endpoint: JointEndpoint,
    composite_motions: &[usize],
    obb_motions: &[usize],
    capsule_motions: &[usize],
    sphere_motions: &[usize],
    static_poses: &StaticPoses,
) -> Result<EndpointBinding, OrientedJoints3dError> {
    let fixed = [0.0; 3];
    let identity = quat_identity();
    match endpoint {
        JointEndpoint::World { anchor, frame } => Ok(EndpointBinding {
            motion: WORLD,
            local_anchor: fixed,
            local_frame: identity,
            fixed_anchor: anchor,
            fixed_frame: frame,
            fixed_velocity: fixed,
            fixed_angular_velocity: fixed,
        }),
        JointEndpoint::MovingWorld {
            anchor,
            frame,
            velocity,
            angular_velocity,
        } => Ok(EndpointBinding {
            motion: WORLD,
            local_anchor: fixed,
            local_frame: identity,
            fixed_anchor: anchor,
            fixed_frame: frame,
            fixed_velocity: velocity,
            fixed_angular_velocity: angular_velocity,
        }),
        JointEndpoint::Dynamic {
            body,
            local_anchor,
            local_frame,
        } => {
            let motion = match body {
                JointBodyHandle::Composite(index) => composite_motions.get(index),
                JointBodyHandle::Obb(index) => obb_motions.get(index),
                JointBodyHandle::Capsule(index) => capsule_motions.get(index),
                JointBodyHandle::Sphere(index) => sphere_motions.get(index),
            }
            .copied()
            .ok_or(OrientedJoints3dError::InvalidJoint)?;
            Ok(EndpointBinding {
                motion,
                local_anchor,
                local_frame,
                fixed_anchor: fixed,
                fixed_frame: identity,
                fixed_velocity: fixed,
                fixed_angular_velocity: fixed,
            })
        }
        JointEndpoint::Static {
            body,
            local_anchor,
            local_frame,
        } => {
            let pose = match body {
                JointStaticHandle::Composite(index) => static_poses.composites.get(index),
                JointStaticHandle::Obb(index) => static_poses.obbs.get(index),
                JointStaticHandle::Capsule(index) => static_poses.capsules.get(index),
                JointStaticHandle::Sphere(index) => static_poses.spheres.get(index),
            }
            .copied()
            .ok_or(OrientedJoints3dError::InvalidJoint)?;
            let fixed_anchor = add(pose.0, quat_rotate(pose.1, local_anchor));
            let fixed_frame = quat_mul(pose.1, local_frame);
            Ok(EndpointBinding {
                motion: WORLD,
                local_anchor: fixed,
                local_frame: identity,
                fixed_anchor,
                fixed_frame,
                fixed_velocity: fixed,
                fixed_angular_velocity: fixed,
            })
        }
    }
}

impl World {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn build(
        bodies: &JointBodies3D<'_>,
        statics: &JointStatics3D<'_>,
        joints: &[OrientedJoint3D],
    ) -> Result<Self, OrientedJoints3dError> {
        validate_counts(bodies, statics, joints)?;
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
        let mut composite_motions = Vec::with_capacity(bodies.composites.len());
        let mut obb_motions = Vec::with_capacity(bodies.obbs.len());
        let mut capsule_motions = Vec::with_capacity(bodies.capsules.len());
        let mut sphere_motions = Vec::with_capacity(bodies.spheres.len());
        let mut extent = 0.0_f64;
        let mut min_feature = f64::INFINITY;

        for body in &*bodies.composites {
            let shape = &body.shape;
            let com_local = shape.center_of_mass_local();
            let mass = shape.total_mass();
            let inv_mass = mass.recip();
            let inv_inertia_local = shape
                .inverse_inertia_local()
                .ok_or(OrientedJoints3dError::InvalidBody)?;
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
            composite_motions.push(motion_index);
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
                min_feature = min_feature.min(part.shape.min_feature());
            }
        }

        for body in &*bodies.obbs {
            let diagonal = box_inertia_diagonal_3d(body.mass, body.half_extents);
            if !diagonal
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
            {
                return Err(OrientedJoints3dError::InvalidBody);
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
            obb_motions.push(motion_index);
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
            min_feature = min_feature.min(
                body.half_extents
                    .iter()
                    .fold(f64::INFINITY, |best, value| best.min(*value)),
            );
        }

        for body in &*bodies.capsules {
            // Capsules follow the `oriented_capsule_3d` contract: a directly
            // mutated `axis` is authoritative and a stale `orientation` is
            // resynchronised from it before geometry and motion are built.
            let mut body = *body;
            if !body.sync_orientation_from_axis() {
                return Err(OrientedJoints3dError::InvalidBody);
            }
            let inertia = capsule_inertia_3d(body.mass, body.half_segment, body.radius);
            if !(inertia.axial.is_finite()
                && inertia.axial > 0.0
                && inertia.perpendicular.is_finite()
                && inertia.perpendicular > 0.0
                && inertia.axial.recip().is_finite()
                && inertia.perpendicular.recip().is_finite())
            {
                return Err(OrientedJoints3dError::InvalidBody);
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
            capsule_motions.push(motion_index);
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
            min_feature = min_feature.min(body.radius);
        }

        for body in &*bodies.spheres {
            let inertia = solid_sphere_inertia(body.mass, body.radius);
            let inverse = solid_sphere_inverse_inertia(body.mass, body.radius);
            if !(inertia.is_finite() && inertia > 0.0 && inverse.is_finite() && inverse > 0.0) {
                return Err(OrientedJoints3dError::InvalidBody);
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
            sphere_motions.push(motion_index);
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
            min_feature = min_feature.min(body.radius);
        }

        // Static parts are placed in world space with the world owner, so the
        // same world-pose formula applies with an identity owner motion.
        let mut static_poses = StaticPoses {
            obbs: Vec::with_capacity(statics.obbs.len()),
            capsules: Vec::with_capacity(statics.capsules.len()),
            spheres: Vec::with_capacity(statics.spheres.len()),
            composites: Vec::with_capacity(statics.composites.len()),
        };

        for fixed in statics.composites {
            static_poses
                .composites
                .push((fixed.center, fixed.orientation));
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
                min_feature = min_feature.min(part.shape.min_feature());
            }
        }

        for fixed in statics.obbs {
            static_poses.obbs.push((fixed.center, fixed.rotation));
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
            min_feature = min_feature.min(
                fixed
                    .half_extents
                    .iter()
                    .fold(f64::INFINITY, |best, value| best.min(*value)),
            );
        }

        for fixed in statics.capsules {
            let orientation = quat_from_y_axis(fixed.axis);
            static_poses.capsules.push((fixed.center, orientation));
            parts.push(Part3 {
                owner: WORLD,
                local_offset: fixed.center,
                local_orientation: orientation,
                shape: CompositePartShape::Capsule {
                    half_segment: fixed.half_segment,
                    radius: fixed.radius,
                },
                restitution: fixed.restitution,
                friction: fixed.friction,
            });
            extent = extent.max(fixed.half_segment + fixed.radius);
            min_feature = min_feature.min(fixed.radius);
        }

        for fixed in statics.spheres {
            static_poses.spheres.push((fixed.center, quat_identity()));
            parts.push(Part3 {
                owner: WORLD,
                local_offset: fixed.center,
                local_orientation: quat_identity(),
                shape: CompositePartShape::Capsule {
                    half_segment: 0.0,
                    radius: fixed.radius,
                },
                restitution: fixed.restitution,
                friction: fixed.friction,
            });
            extent = extent.max(fixed.radius);
            min_feature = min_feature.min(fixed.radius);
        }

        let mut resolved = Vec::with_capacity(joints.len());
        let mut jointed = vec![false; motions.len()];
        let mut joint_degrees = vec![0usize; motions.len()];
        let mut connected_pairs = Vec::new();
        for joint in joints {
            let (a, b) = joint.endpoints();
            let a = resolve_endpoint(
                a,
                &composite_motions,
                &obb_motions,
                &capsule_motions,
                &sphere_motions,
                &static_poses,
            )?;
            let b = resolve_endpoint(
                b,
                &composite_motions,
                &obb_motions,
                &capsule_motions,
                &sphere_motions,
                &static_poses,
            )?;
            // A world/static anchor counts as two constraints so the welded
            // projection moves the free side of a chain rather than pulling a
            // world-anchored body off its anchor (for example a body welded to a
            // moving platform with a second body welded to it).
            if a.motion != WORLD {
                jointed[a.motion] = true;
                joint_degrees[a.motion] += if b.motion == WORLD { 2 } else { 1 };
            }
            if b.motion != WORLD {
                jointed[b.motion] = true;
                joint_degrees[b.motion] += if a.motion == WORLD { 2 } else { 1 };
            }
            if a.motion != WORLD && b.motion != WORLD {
                connected_pairs.push(if a.motion < b.motion {
                    (a.motion, b.motion)
                } else {
                    (b.motion, a.motion)
                });
            }
            let kind = match *joint {
                OrientedJoint3D::Distance(distance) => ResolvedKind::Distance {
                    rest_length: distance.rest_length,
                    stiffness: distance.stiffness,
                    damping: distance.damping,
                    max_force: distance.max_force,
                },
                OrientedJoint3D::Fixed(fixed) => ResolvedKind::Fixed {
                    lock_orientation: fixed.lock_orientation,
                },
                OrientedJoint3D::Hinge(hinge) => {
                    let frame_a = binding_attachment_frame(&motions, &a);
                    let frame_b = binding_attachment_frame(&motions, &b);
                    let axis_world_a = quat_rotate(frame_a, hinge.axis_a);
                    let axis_world_b = quat_rotate(frame_b, hinge.axis_b);
                    if hinge_axes_antiparallel(axis_world_a, axis_world_b) {
                        return Err(OrientedJoints3dError::InvalidJoint);
                    }
                    ResolvedKind::Hinge {
                        axis_a: hinge.axis_a,
                        axis_b: hinge.axis_b,
                        limits: hinge.limits,
                        motor: hinge.motor,
                        reference_angle: hinge.reference_angle,
                    }
                }
            };
            resolved.push(ResolvedJoint { a, b, kind });
        }

        // Anchor-speed CCD hints propagate transitively over the dynamic joint
        // graph: a moving platform target seeds its directly jointed body, and
        // every body connected through dynamic-dynamic joints inherits the
        // anchor point speed plus the frame angular speed times its lever arm
        // from the anchor. For rotational motion this is a conservative upper
        // bound on the body's inherited tangential speed; translation chains
        // inherit the anchor point speed directly. Contact-mediated velocity
        // transfer (awake body pushing a sleeping body) is not part of this
        // graph and relies on the contact solve waking and integrating the body.
        let mut joint_adjacency = vec![Vec::new(); motions.len()];
        let mut anchor_seeds: Vec<Vec<([f64; 3], [f64; 3], [f64; 3])>> =
            vec![Vec::new(); motions.len()];
        for joint in &resolved {
            let (a, b) = (joint.a.motion, joint.b.motion);
            if a != WORLD && b != WORLD {
                joint_adjacency[a].push(b);
                joint_adjacency[b].push(a);
            }
            for (dynamic, target) in [(&joint.a, &joint.b), (&joint.b, &joint.a)] {
                if dynamic.motion != WORLD
                    && target.motion == WORLD
                    && (target.fixed_velocity != [0.0; 3]
                        || target.fixed_angular_velocity != [0.0; 3])
                {
                    anchor_seeds[dynamic.motion].push((
                        target.fixed_anchor,
                        target.fixed_velocity,
                        target.fixed_angular_velocity,
                    ));
                }
            }
        }
        let mut anchor_linear_speed = vec![0.0_f64; motions.len()];
        let mut anchor_angular_speed = vec![0.0_f64; motions.len()];
        let mut visited = vec![false; motions.len()];
        for start in 1..motions.len() {
            if visited[start] || anchor_seeds[start].is_empty() && joint_adjacency[start].is_empty()
            {
                continue;
            }
            let mut component = Vec::new();
            let mut queue = vec![start];
            visited[start] = true;
            let mut cursor = 0usize;
            while cursor < queue.len() {
                let current = queue[cursor];
                cursor += 1;
                component.push(current);
                for &next in &joint_adjacency[current] {
                    if next != WORLD && !visited[next] {
                        visited[next] = true;
                        queue.push(next);
                    }
                }
            }
            let mut seeds = Vec::new();
            for &member in &component {
                seeds.extend_from_slice(&anchor_seeds[member]);
            }
            if seeds.is_empty() {
                continue;
            }
            for &member in &component {
                let com = motions[member].com;
                let mut linear = 0.0_f64;
                let mut angular = 0.0_f64;
                for &(anchor, velocity, omega) in &seeds {
                    let lever = norm(sub(com, anchor));
                    linear = linear.max(norm(velocity) + norm(omega) * lever);
                    angular = angular.max(norm(omega));
                }
                anchor_linear_speed[member] = linear;
                anchor_angular_speed[member] = angular;
            }
        }
        connected_pairs.sort_unstable();
        connected_pairs.dedup();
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
            joints: resolved,
            jointed,
            joint_degrees,
            connected_pairs,
            anchor_linear_speed,
            anchor_angular_speed,
            tolerance_margin: margin,
            min_feature: if min_feature.is_finite() && min_feature > 0.0 {
                min_feature
            } else {
                1.0
            },
            counts,
        };
        if !world.motions.iter().all(|motion| motion.valid(false)) {
            return Err(OrientedJoints3dError::InvalidBody);
        }
        if world.parts.iter().any(|part| !part.shape.valid()) {
            return Err(OrientedJoints3dError::InvalidBody);
        }
        Ok(world)
    }

    /// World pose `(center, orientation)` of a part after its owner pose.
    pub(crate) fn part_pose(&self, index: usize) -> ([f64; 3], [f64; 4]) {
        let part = self.parts[index];
        let motion = self.motions[part.owner];
        let center = add(
            motion.center,
            quat_rotate(motion.orientation, part.local_offset),
        );
        let orientation = quat_mul(motion.orientation, part.local_orientation);
        (center, orientation)
    }

    /// World shape of part `index` at the current owner poses.
    pub(crate) fn world_shape(&self, index: usize) -> CompositeWorldShape {
        let part = self.parts[index];
        let (center, orientation) = self.part_pose(index);
        part.shape.world_shape(center, orientation)
    }

    /// Broad-phase pairs of parts whose expanded AABBs overlap, excluding
    /// same-owner pairs (parts of one composite) and static-static pairs.
    pub(crate) fn broadphase(&self, margin: f64) -> Vec<(usize, usize)> {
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
                let owner_a = self.parts[other].owner;
                let owner_b = self.parts[index].owner;
                if owner_a != WORLD
                    && owner_b != WORLD
                    && self
                        .connected_pairs
                        .binary_search(&(owner_a.min(owner_b), owner_a.max(owner_b)))
                        .is_ok()
                {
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

    /// Contact candidate pairs with the size-relative broad-phase margin.
    pub(crate) fn contact_pairs(&self) -> Vec<(usize, usize)> {
        self.broadphase(self.tolerance_margin)
    }

    /// Canonical perpendicular used by hinge angle measurement.
    pub(crate) fn canonical_perpendicular(axis: [f64; 3]) -> [f64; 3] {
        canonical_perpendicular(axis)
    }
}
