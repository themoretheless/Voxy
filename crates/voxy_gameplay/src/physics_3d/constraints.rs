//! Resolve scene anchors for the common translation and contact solver, and
//! convert `game.physics-joint.v1` descriptors into oriented joint primitives.
use super::{CompositeGroup, GameplayError, NodeId, ObjectId, Scene3dPhysics, SceneGraph};
use crate::{PhysicsJoint, PhysicsJointKind, PlatformMotion, joints};
use glam::{DVec3, Quat, Vec3};
use physics::linear_3d::{Handle, Link, Spring, Target};
use physics::oriented_3d::{QUAT_IDENTITY, quat_mul, quat_normalize, quat_rotate};
use physics::oriented_joints_3d::{
    DistanceJoint3D, FixedJoint3D, HingeJoint3D, JointBodyHandle, JointEndpoint, OrientedJoint3D,
};
use std::collections::BTreeMap;
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug)]
enum Slot {
    Box(usize),
    Compound(usize),
    Sphere(usize),
    Capsule(usize),
}

#[derive(Debug)]
pub(super) struct Joint {
    owner: NodeId,
    source: Slot,
    target: NodeId,
    other: Option<Slot>,
    descriptor: PhysicsJoint,
}

impl Scene3dPhysics {
    fn active_slots(&self) -> BTreeMap<NodeId, Slot> {
        let mut slots = BTreeMap::new();
        for (i, b) in self.bodies.iter().enumerate().take(self.single_boxes()) {
            slots.insert(b.owner, Slot::Box(i));
        }
        for (i, b) in self.groups.iter().enumerate() {
            slots.insert(b.owner, Slot::Compound(i));
        }
        for (i, b) in self.capsules.iter().enumerate() {
            slots.insert(b.owner, Slot::Capsule(i));
        }
        for (i, b) in self.spheres.iter().enumerate() {
            slots.insert(b.owner, Slot::Sphere(i));
        }
        slots
    }

    pub(super) fn bind(
        &mut self,
        scene: &SceneGraph,
        mut resolve: impl FnMut(&ObjectId) -> Option<NodeId>,
    ) -> Result<(), GameplayError> {
        let mut slots = None;
        for (owner, descriptor) in scene.active_components::<PhysicsJoint>() {
            if !descriptor.valid() {
                return Err("invalid game.physics-joint.v1 descriptor".into());
            }
            let slots = slots.get_or_insert_with(|| self.active_slots());
            let Some(&source) = slots.get(&owner) else {
                continue;
            };
            let target = resolve(&descriptor.target).ok_or_else(|| {
                format!(
                    "game.physics-joint.v1 target {} is not in the scene",
                    descriptor.target.0
                )
            })?;
            if target == owner {
                return Err("physics joint targets its own node".into());
            }
            if self.joints.len() >= 256 {
                return Err("3D physics joint capacity exceeded".into());
            }
            let joint = Joint {
                owner,
                source,
                target,
                other: slots.get(&target).copied(),
                descriptor: descriptor.clone(),
            };
            joint.validate_rotation(scene)?;
            self.joints.push(joint);
        }
        Ok(())
    }
}

impl Joint {
    fn validate_rotation(&self, scene: &SceneGraph) -> Result<(), GameplayError> {
        joints::validate_axis_joint(scene, self.owner, self.target, self.descriptor.kind)?;
        Ok(())
    }
}

impl Slot {
    fn handle(self, groups: &[CompositeGroup]) -> Handle {
        match self {
            Self::Box(i) => Handle::Box(i),
            Self::Sphere(i) => Handle::Sphere(i),
            Self::Capsule(i) => Handle::Capsule(i),
            Self::Compound(i) => Handle::Box(groups[i].body_indices[0]),
        }
    }

    fn body_handle(self) -> JointBodyHandle {
        match self {
            Self::Box(i) => JointBodyHandle::Obb(i),
            Self::Sphere(i) => JointBodyHandle::Sphere(i),
            Self::Capsule(i) => JointBodyHandle::Capsule(i),
            Self::Compound(i) => JointBodyHandle::Composite(i),
        }
    }
}

impl Scene3dPhysics {
    pub(super) fn links(
        &self,
        scene: &SceneGraph,
        platform: Option<&PlatformMotion>,
    ) -> Result<Vec<Link>, GameplayError> {
        let mut links = Vec::with_capacity(self.joints.len());
        for joint in &self.joints {
            if !scene.active_in_hierarchy(joint.owner)?
                || !scene.active_in_hierarchy(joint.target)?
            {
                continue;
            }
            joint.validate_rotation(scene)?;
            let descriptor = &joint.descriptor;
            let local = Vec3::from_array(descriptor.local_anchor).as_dvec3()
                * scene.local(joint.owner)?.scale.as_dvec3();
            let matrix = scene.precise_world_matrix(joint.target)?;
            let external =
                matrix.transform_vector3(Vec3::from_array(descriptor.target_anchor).as_dvec3());
            let target = if let Some(other) = joint.other {
                Target::Body(other.handle(&self.groups))
            } else {
                let center = matrix.w_axis.truncate();
                let velocity = match platform {
                    Some(motion) => {
                        motion.anchor_velocity(scene, joint.target, center + external)?
                    }
                    None => DVec3::ZERO,
                };
                Target::Support {
                    center: center.to_array(),
                    velocity: velocity.to_array(),
                }
            };
            let spring = match descriptor.kind {
                PhysicsJointKind::DistanceSpring {
                    rest_length,
                    stiffness,
                    damping,
                } => Some(Spring {
                    rest_length: f64::from(rest_length),
                    stiffness: f64::from(stiffness),
                    damping: f64::from(damping),
                }),
                PhysicsJointKind::Hinge { .. } | PhysicsJointKind::Fixed { .. } => None,
            };
            links.push(Link {
                source: joint.source.handle(&self.groups),
                target,
                offset: (external - local).to_array(),
                spring,
            });
        }
        Ok(links)
    }

    /// True when any active joint follows a support whose anchor point or
    /// reference frame moves in this platform tick. A fully legacy-safe joint
    /// scene (see [`Self::legacy_safe_for_moving_support`]: axis-aligned jointed
    /// owners, legacy-compatible joints, no rotated/spinning dynamic bystanders,
    /// composites or statics, identity target world frames) keeps the round-22
    /// legacy link fallback, which carries the platform anchor velocity. Any
    /// oriented state or feature runs the oriented joint(+mesh) solver with
    /// [`JointEndpoint::MovingWorld`] targets carrying the accepted anchor
    /// velocity and frame angular velocity, so the joint inherits the platform
    /// motion continuously while the anchor tracks the platform pose.
    pub(super) fn has_moving_support(
        &self,
        scene: &SceneGraph,
        platform: Option<&PlatformMotion>,
    ) -> Result<bool, GameplayError> {
        let Some(platform) = platform else {
            return Ok(false);
        };
        for joint in &self.joints {
            if joint.other.is_some() {
                continue;
            }
            if !scene.active_in_hierarchy(joint.owner)?
                || !scene.active_in_hierarchy(joint.target)?
            {
                continue;
            }
            let descriptor = &joint.descriptor;
            let matrix = scene.precise_world_matrix(joint.target)?;
            let external =
                matrix.transform_vector3(Vec3::from_array(descriptor.target_anchor).as_dvec3());
            let center = matrix.w_axis.truncate();
            let velocity = platform.anchor_velocity(scene, joint.target, center + external)?;
            let angular = platform.frame_angular_velocity(scene, joint.target)?;
            if velocity.length_squared() > 0.0 || angular.length_squared() > 0.0 {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// True when any active joint follows a moving support whose target world
    /// frame is rotated or rotating in this platform tick. Used to let a built
    /// legacy-layout joint scene enter oriented joint mode when a moving
    /// platform becomes oriented after build (for example a platform that
    /// starts yawing); translation-only moving supports keep their legacy
    /// fallback/migration path.
    pub(super) fn has_rotated_moving_support(
        &self,
        scene: &SceneGraph,
        platform: Option<&PlatformMotion>,
    ) -> Result<bool, GameplayError> {
        let Some(platform) = platform else {
            return Ok(false);
        };
        for joint in &self.joints {
            if joint.other.is_some() {
                continue;
            }
            if !scene.active_in_hierarchy(joint.owner)?
                || !scene.active_in_hierarchy(joint.target)?
            {
                continue;
            }
            let matrix = scene.precise_world_matrix(joint.target)?;
            let (_, rotation, _) = matrix.to_scale_rotation_translation();
            let rotated = rotation.angle_between(glam::DQuat::IDENTITY).abs() > 1e-3;
            let target = {
                let external = matrix
                    .transform_vector3(Vec3::from_array(joint.descriptor.target_anchor).as_dvec3());
                let center = matrix.w_axis.truncate();
                platform.anchor_velocity(scene, joint.target, center + external)?
            };
            let angular = platform.frame_angular_velocity(scene, joint.target)?;
            let moving = target.length_squared() > 0.0 || angular.length_squared() > 0.0;
            if moving && (rotated || angular.length_squared() > 0.0) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// True when every active joint and every dynamic/static body is
    /// representable by the legacy link solver, so a moving-support tick may
    /// use the round-22 legacy fallback (which carries the platform anchor
    /// velocity) without silently degrading oriented state.
    ///
    /// The legacy link tick treats boxes/capsules/composites as
    /// translation-only, capsules as vertical bounding capsules, static boxes
    /// as conservative AABBs and hinges/welds as axis-aligned point links.
    /// Accordingly this predicate requires:
    /// - every static box/composite part axis-aligned and every static capsule
    ///   vertical (no rotated statics);
    /// - every dynamic box, capsule, sphere and composite particle
    ///   orientation-free with zero angular velocity (including non-jointed
    ///   bodies: a rotated or spinning bystander would be frozen/AABB-degraded
    ///   by a legacy tick);
    /// - every active joint to be legacy-compatible (no oriented weld/hinge
    ///   frame, limits, motor or non-vertical/rotated hinge frame);
    /// - every jointed owner/target slot axis-aligned and unrotated;
    /// - every active joint target's world rotation (including parent and
    ///   kinematic/anchor transforms) to be identity, because the legacy link
    ///   ignores target frames while the oriented solver honours them.
    ///
    /// Any violation keeps the oriented joint(+mesh) tick, where moving world
    /// anchors carry the accepted platform anchor velocity and frame angular
    /// velocity into the joint solver (position and velocity both follow).
    pub(super) fn legacy_safe_for_moving_support(
        &self,
        scene: &SceneGraph,
    ) -> Result<bool, GameplayError> {
        if self
            .statics
            .iter()
            .any(|fixed| fixed.rotation != QUAT_IDENTITY)
            || self
                .capsule_statics
                .iter()
                .any(|fixed| fixed.axis != [0.0, 1.0, 0.0])
            || !self.static_composites.is_empty()
            || self
                .groups
                .iter()
                .any(|group| group.is_extended() || group.has_orientation(&self.bodies))
            || self.bodies[..self.single_boxes()].iter().any(|entry| {
                entry.body.orientation != QUAT_IDENTITY || entry.body.angular_velocity != [0.0; 3]
            })
            || self.capsules.iter().any(|entry| {
                entry.body.orientation != QUAT_IDENTITY
                    || entry.body.angular_velocity != [0.0; 3]
                    || entry.body.axis != [0.0, 1.0, 0.0]
            })
            || self.spheres.iter().any(|entry| {
                entry.body.orientation != QUAT_IDENTITY || entry.body.angular_velocity != [0.0; 3]
            })
        {
            return Ok(false);
        }
        for joint in &self.joints {
            if !scene.active_in_hierarchy(joint.owner)?
                || !scene.active_in_hierarchy(joint.target)?
            {
                continue;
            }
            if joint.requires_oriented(scene)? {
                return Ok(false);
            }
            let target_rotation =
                joints::world_rotation(scene, joint.target).map_err(GameplayError::from)?;
            if target_rotation.angle_between(Quat::IDENTITY).abs() > 1e-3 {
                return Ok(false);
            }
            if !self.legacy_slot_axis_aligned(joint.source) {
                return Ok(false);
            }
            if let Some(slot) = joint.other
                && !self.legacy_slot_axis_aligned(slot)
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn legacy_slot_axis_aligned(&self, slot: Slot) -> bool {
        match slot {
            Slot::Box(index) => {
                let body = self.bodies[index].body;
                body.orientation == QUAT_IDENTITY && body.angular_velocity == [0.0; 3]
            }
            Slot::Capsule(index) => {
                let body = self.capsules[index].body;
                body.orientation == QUAT_IDENTITY
                    && body.angular_velocity == [0.0; 3]
                    && body.axis == [0.0, 1.0, 0.0]
            }
            Slot::Sphere(index) => {
                let body = self.spheres[index].body;
                body.orientation == QUAT_IDENTITY && body.angular_velocity == [0.0; 3]
            }
            // Composite links are not legacy-representable on a moving-support
            // fallback tick (their anchors/COM live in the composite frame).
            Slot::Compound(_) => false,
        }
    }

    /// Converts every active joint whose owner and target are active into an
    /// oriented joint primitive. Inactive owner/target joints are skipped like
    /// the legacy link solver. World and static targets become world anchors
    /// placed by the target's world transform; when `platform` is present and
    /// the target follows a moving platform/marker, the anchor carries the
    /// platform's anchor-point velocity and frame angular velocity as a
    /// [`JointEndpoint::MovingWorld`] so the oriented solver inherits the
    /// platform motion continuously (fixed targets stay plain
    /// [`JointEndpoint::World`] anchors). Dynamic targets become body-local
    /// anchors in the target's body frame.
    pub(super) fn oriented_joints(
        &self,
        scene: &SceneGraph,
        platform: Option<&PlatformMotion>,
    ) -> Result<Vec<OrientedJoint3D>, GameplayError> {
        let mut joints = Vec::with_capacity(self.joints.len());
        for joint in &self.joints {
            if !scene.active_in_hierarchy(joint.owner)?
                || !scene.active_in_hierarchy(joint.target)?
            {
                continue;
            }
            let primitive = joint.oriented(self, scene, platform)?;
            if !primitive.valid() {
                return Err("invalid game.physics-joint.v1 descriptor".into());
            }
            validate_hinge_axes(self, primitive)?;
            joints.push(primitive);
        }
        Ok(joints)
    }

    /// Whether any bound joint needs the oriented joint solver in an
    /// axis-aligned scene (non-identity weld frame, non-vertical hinge axis,
    /// restrictive hinge limits or an active motor).
    pub(super) fn joints_need_oriented(&self, scene: &SceneGraph) -> Result<bool, GameplayError> {
        for joint in &self.joints {
            if joint.requires_oriented(scene)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Rejects an oriented joint conversion that cannot be simulated: invalid
    /// handles/frames or near-antiparallel hinge axes at the current pose.
    /// Returns the number of converted joints.
    pub(super) fn validate_oriented_joints(
        &self,
        scene: &SceneGraph,
    ) -> Result<usize, GameplayError> {
        Ok(self.oriented_joints(scene, None)?.len())
    }
}

impl Scene3dPhysics {
    fn bodies_owner(&self, index: usize) -> Result<NodeId, GameplayError> {
        if index >= self.bodies.len() {
            return Err("invalid game.physics-joint.v1 owner".into());
        }
        Ok(self.bodies[index].owner)
    }

    fn group_owner(&self, index: usize) -> Result<NodeId, GameplayError> {
        if index >= self.groups.len() {
            return Err("invalid game.physics-joint.v1 owner".into());
        }
        Ok(self.groups[index].owner)
    }

    fn sphere_owner(&self, index: usize) -> Result<NodeId, GameplayError> {
        if index >= self.spheres.len() {
            return Err("invalid game.physics-joint.v1 owner".into());
        }
        Ok(self.spheres[index].owner)
    }

    fn capsule_owner(&self, index: usize) -> Result<NodeId, GameplayError> {
        if index >= self.capsules.len() {
            return Err("invalid game.physics-joint.v1 owner".into());
        }
        Ok(self.capsules[index].owner)
    }
}

impl Joint {
    fn body_endpoint(
        &self,
        physics: &Scene3dPhysics,
        scene: &SceneGraph,
        slot: Slot,
        anchor: [f32; 3],
    ) -> Result<JointEndpoint, GameplayError> {
        let owner = match slot {
            Slot::Box(i) => physics.bodies_owner(i)?,
            Slot::Compound(i) => physics.group_owner(i)?,
            Slot::Sphere(i) => physics.sphere_owner(i)?,
            Slot::Capsule(i) => physics.capsule_owner(i)?,
        };
        let local = scene.local(owner)?;
        let local_anchor = [
            f64::from(anchor[0]) * f64::from(local.scale.x),
            f64::from(anchor[1]) * f64::from(local.scale.y),
            f64::from(anchor[2]) * f64::from(local.scale.z),
        ];
        if !local_anchor.iter().all(|value| value.is_finite()) {
            return Err("invalid game.physics-joint.v1 anchor".into());
        }
        Ok(JointEndpoint::dynamic(slot.body_handle(), local_anchor))
    }

    fn requires_oriented(&self, scene: &SceneGraph) -> Result<bool, GameplayError> {
        joints::oriented_joint_required(scene, self.owner, self.target, self.descriptor.kind)
            .map_err(Into::into)
    }

    fn oriented(
        &self,
        physics: &Scene3dPhysics,
        scene: &SceneGraph,
        platform: Option<&PlatformMotion>,
    ) -> Result<OrientedJoint3D, GameplayError> {
        let owner =
            self.body_endpoint(physics, scene, self.source, self.descriptor.local_anchor)?;
        match self.descriptor.kind {
            PhysicsJointKind::DistanceSpring {
                rest_length,
                stiffness,
                damping,
            } => {
                let target = match self.other {
                    Some(slot) => {
                        self.body_endpoint(physics, scene, slot, self.descriptor.target_anchor)?
                    }
                    None => {
                        let (anchor, frame) =
                            world_anchor_frame(scene, self.target, self.descriptor.target_anchor)?;
                        world_joint_endpoint(scene, self.target, anchor, frame, platform)?
                    }
                };
                Ok(DistanceJoint3D::spring(
                    owner,
                    target,
                    f64::from(rest_length),
                    f64::from(stiffness),
                    f64::from(damping),
                )
                .into())
            }
            PhysicsJointKind::Fixed { relative_rotation } => {
                let raw = crate::axis_rotation::normalized(Quat::from_array(relative_rotation));
                let relative = quat_normalize([
                    f64::from(raw.x),
                    f64::from(raw.y),
                    f64::from(raw.z),
                    f64::from(raw.w),
                ])
                .ok_or("invalid game.physics-joint.v1 relative rotation")?;
                // Weld frame: target frame composed with the authored relative
                // rotation; the owner attachment frame stays identity.
                let target = match self.other {
                    Some(slot) => self
                        .body_endpoint(physics, scene, slot, self.descriptor.target_anchor)?
                        .with_frame(relative),
                    None => {
                        let (anchor, frame) =
                            world_anchor_frame(scene, self.target, self.descriptor.target_anchor)?;
                        world_joint_endpoint(
                            scene,
                            self.target,
                            anchor,
                            quat_mul(frame, relative),
                            platform,
                        )?
                    }
                };
                Ok(FixedJoint3D::locked(owner, target).into())
            }
            PhysicsJointKind::Hinge {
                axis,
                min_angle_rad,
                max_angle_rad,
                motor_target_velocity,
                motor_max_torque,
            } => {
                let axis = Vec3::from_array(axis).normalize();
                let axis = [f64::from(axis.x), f64::from(axis.y), f64::from(axis.z)];
                // `PhysicsJoint` measures the hinge angle as the owner's twist
                // relative to the target about the target-space axis, with
                // limits applied to that absolute angle and the motor driving
                // the owner relative to the target. The oriented hinge measures
                // the angle from endpoint `a` to endpoint `b` and drives `b`
                // relative to `a`, so `a` is the target and `b` the owner;
                // reference angle zero makes limits absolute.
                let target = match self.other {
                    Some(slot) => {
                        self.body_endpoint(physics, scene, slot, self.descriptor.target_anchor)?
                    }
                    None => {
                        let (anchor, frame) =
                            world_anchor_frame(scene, self.target, self.descriptor.target_anchor)?;
                        world_joint_endpoint(scene, self.target, anchor, frame, platform)?
                    }
                };
                let min = f64::from(min_angle_rad).clamp(-PI, PI);
                let max = f64::from(max_angle_rad).clamp(-PI, PI).max(min);
                let mut hinge = HingeJoint3D::new(target, owner, axis, axis)
                    .with_limits(min, max)
                    .with_reference_angle(0.0);
                if motor_max_torque > 0.0 {
                    hinge = hinge.with_motor(
                        f64::from(motor_target_velocity),
                        f64::from(motor_max_torque),
                    );
                }
                Ok(hinge.into())
            }
        }
    }
}

/// World-space anchor point and frame of a non-dynamic target: the target's
/// world transform places the authored local anchor and rotates its frame.
///
/// When `platform` is present and the target follows a moved platform root, the
/// returned endpoint is a [`JointEndpoint::MovingWorld`] carrying the accepted
/// anchor point velocity ([`PlatformMotion::anchor_velocity`]) and frame
/// angular velocity ([`PlatformMotion::frame_angular_velocity`]). A target off
/// the platform (both velocities zero) stays a fixed [`JointEndpoint::World`]
/// anchor, preserving the historical fixed-target bit-exact path.
fn world_joint_endpoint(
    scene: &SceneGraph,
    target: NodeId,
    anchor: [f64; 3],
    frame: [f64; 4],
    platform: Option<&PlatformMotion>,
) -> Result<JointEndpoint, GameplayError> {
    let Some(motion) = platform else {
        return Ok(JointEndpoint::world_with_frame(anchor, frame));
    };
    let velocity = motion
        .anchor_velocity(scene, target, DVec3::from_array(anchor))?
        .to_array();
    let angular_velocity = motion.frame_angular_velocity(scene, target)?.to_array();
    if velocity == [0.0; 3] && angular_velocity == [0.0; 3] {
        return Ok(JointEndpoint::world_with_frame(anchor, frame));
    }
    Ok(JointEndpoint::moving_world_with_frame(
        anchor,
        frame,
        velocity,
        angular_velocity,
    ))
}

/// World-space anchor point and frame of a non-dynamic target: the target's
/// world transform places the authored local anchor and rotates its frame.
fn world_anchor_frame(
    scene: &SceneGraph,
    target: NodeId,
    anchor: [f32; 3],
) -> Result<([f64; 3], [f64; 4]), GameplayError> {
    let matrix = scene.precise_world_matrix(target)?;
    let point = matrix.transform_point3(DVec3::from_array(anchor.map(f64::from)));
    let (_, rotation, _) = matrix.to_scale_rotation_translation();
    let frame = quat_normalize([rotation.x, rotation.y, rotation.z, rotation.w])
        .ok_or("invalid physics joint target frame")?;
    let anchor = point.to_array();
    if !anchor.iter().all(|value| value.is_finite()) {
        return Err("invalid game.physics-joint.v1 anchor".into());
    }
    Ok((anchor, frame))
}

/// World orientation of an endpoint's attachment frame for the current body
/// poses (used for build-time hinge-axis validation).
fn endpoint_world_frame(
    physics: &Scene3dPhysics,
    endpoint: JointEndpoint,
) -> Result<[f64; 4], GameplayError> {
    let identity = [0.0, 0.0, 0.0, 1.0];
    let (orientation, local_frame) = match endpoint {
        JointEndpoint::World { frame, .. } | JointEndpoint::MovingWorld { frame, .. } => {
            return Ok(frame);
        }
        JointEndpoint::Static { .. } => return Err("unsupported static joint endpoint".into()),
        JointEndpoint::Dynamic {
            body, local_frame, ..
        } => {
            let orientation = match body {
                JointBodyHandle::Obb(index) => physics
                    .bodies
                    .get(index)
                    .map(|entry| entry.body.orientation)
                    .ok_or("invalid game.physics-joint.v1 owner")?,
                JointBodyHandle::Capsule(index) => physics
                    .capsules
                    .get(index)
                    .map(|entry| entry.body.orientation)
                    .ok_or("invalid game.physics-joint.v1 owner")?,
                JointBodyHandle::Sphere(index) => physics
                    .spheres
                    .get(index)
                    .map(|entry| entry.body.orientation)
                    .ok_or("invalid game.physics-joint.v1 owner")?,
                JointBodyHandle::Composite(index) => physics
                    .groups
                    .get(index)
                    .map(|group| {
                        let first = group.body_indices[0];
                        physics.bodies[first].body.orientation
                    })
                    .ok_or("invalid game.physics-joint.v1 owner")?,
            };
            (orientation, local_frame)
        }
    };
    if local_frame == identity {
        Ok(orientation)
    } else {
        quat_normalize(quat_mul(orientation, local_frame))
            .ok_or("invalid game.physics-joint.v1 frame".into())
    }
}

/// Rejects a hinge whose resolved world axes are near-antiparallel at the
/// current pose; the oriented solver would reject it on the first step, so
/// build rejects it with the same layout reason instead of failing later.
fn validate_hinge_axes(
    physics: &Scene3dPhysics,
    primitive: OrientedJoint3D,
) -> Result<(), GameplayError> {
    let OrientedJoint3D::Hinge(hinge) = primitive else {
        return Ok(());
    };
    let axis_a = quat_rotate(endpoint_world_frame(physics, hinge.a)?, hinge.axis_a);
    let axis_b = quat_rotate(endpoint_world_frame(physics, hinge.b)?, hinge.axis_b);
    let dot = axis_a[0] * axis_b[0] + axis_a[1] * axis_b[1] + axis_a[2] * axis_b[2];
    let cross = [
        axis_a[1] * axis_b[2] - axis_a[2] * axis_b[1],
        axis_a[2] * axis_b[0] - axis_a[0] * axis_b[2],
        axis_a[0] * axis_b[1] - axis_a[1] * axis_b[0],
    ];
    let cross_length = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
    if dot < 0.0 && cross_length <= physics::oriented_joints_3d::HINGE_ANTIPARALLEL_TOLERANCE {
        return Err("invalid game.physics-joint.v1 descriptor: hinge axes are antiparallel".into());
    }
    Ok(())
}
