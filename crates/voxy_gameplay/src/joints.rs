//! Authoring and fixed-tick constraint joints (`DistanceSpring`, `Hinge`, `Fixed`) between scene objects.
//!
//! Kinematic owners use this projection. Dynamic roots use the mass-weighted
//! pass in [`crate::Scene3dPhysics`] and must never be projected a second time. Constraints are solved in world space, so owner and target
//! may have different parents. Hosts run it as the `joint.step` system of
//! [`crate::gameplay_schedule`], after kinematic movers and before characters.

use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use voxy_scene::{NodeId, ObjectId, SceneGraph};

/// True for the default-valued motor fields so legacy JSON omits them.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero_f32(value: &f32) -> bool {
    *value == 0.0
}

/// Physical joint constraint connecting its owning scene node to a `target` object.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhysicsJoint {
    /// Durable identity of the anchor/parent body this node is constrained to.
    pub target: ObjectId,
    /// Local anchor offset on the `target` node (metres).
    pub target_anchor: [f32; 3],
    /// Local anchor offset on this owning node (metres).
    pub local_anchor: [f32; 3],
    /// Constraint topology and parameters.
    pub kind: PhysicsJointKind,
}

/// Supported joint constraint formulations.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum PhysicsJointKind {
    /// Rigid weld keeping the owner at a fixed relative position and orientation to `target`.
    Fixed { relative_rotation: [f32; 4] },
    /// Revolute hinge joint around `axis` (unit vector in target space) with angular limits `[min_rad, max_rad]` and an optional velocity motor.
    Hinge {
        axis: [f32; 3],
        min_angle_rad: f32,
        max_angle_rad: f32,
        /// Target relative angular velocity of the owner about `axis` (rad/s).
        /// Zero holds the hinge at rest when a torque cap is given; the fields
        /// are `serde` defaults so existing saved scenes and documents keep
        /// their exact serialized form when no motor is authored.
        #[serde(default, skip_serializing_if = "is_zero_f32")]
        motor_target_velocity: f32,
        /// Maximum motor torque magnitude (N m); `0` disables the motor.
        #[serde(default, skip_serializing_if = "is_zero_f32")]
        motor_max_torque: f32,
    },
    /// Compliant distance spring-damper (XPBD / Hooke relaxation) maintaining `rest_length`.
    DistanceSpring {
        rest_length: f32,
        stiffness: f32,
        damping: f32,
    },
}

impl PhysicsJoint {
    /// Validates that all joint parameters are finite and within physical bounds.
    #[must_use]
    pub fn valid(&self) -> bool {
        if self.target.0.is_empty()
            || self
                .target_anchor
                .iter()
                .chain(self.local_anchor.iter())
                .any(|v| !v.is_finite())
        {
            return false;
        }
        match self.kind {
            PhysicsJointKind::Fixed { relative_rotation } => {
                let q = Quat::from_array(relative_rotation);
                q.is_finite() && (q.length_squared() - 1.0).abs() <= 1e-3
            }
            PhysicsJointKind::Hinge {
                axis,
                min_angle_rad,
                max_angle_rad,
                motor_target_velocity,
                motor_max_torque,
            } => {
                let a = Vec3::from_array(axis);
                a.is_finite()
                    && (a.length_squared() - 1.0).abs() <= 1e-3
                    && min_angle_rad.is_finite()
                    && max_angle_rad.is_finite()
                    && min_angle_rad <= max_angle_rad
                    && motor_target_velocity.is_finite()
                    && motor_max_torque.is_finite()
                    && motor_max_torque >= 0.0
            }
            PhysicsJointKind::DistanceSpring {
                rest_length,
                stiffness,
                damping,
            } => {
                rest_length.is_finite()
                    && rest_length >= 0.0
                    && stiffness.is_finite()
                    && stiffness > 0.0
                    && damping.is_finite()
                    && damping >= 0.0
            }
        }
    }
}

/// Solves a single XPBD / Hookean distance-spring positional correction step over `dt` seconds,
/// returning the updated `owner_pos` that relaxes the distance between `owner_pos` and `anchor_pos`
/// toward `rest_length`.
#[must_use]
pub fn solve_distance_spring_position(
    anchor_pos: Vec3,
    owner_pos: Vec3,
    rest_length: f32,
    stiffness: f32,
    damping: f32,
    dt: f32,
) -> Vec3 {
    if !anchor_pos.is_finite()
        || !owner_pos.is_finite()
        || !rest_length.is_finite()
        || !stiffness.is_finite()
        || !damping.is_finite()
        || !dt.is_finite()
        || dt <= 0.0
    {
        return owner_pos;
    }
    let delta = owner_pos - anchor_pos;
    let dist = delta.length();
    let dir = if dist > 1e-6 { delta / dist } else { Vec3::Y };
    let error = dist - rest_length.max(0.0);
    // Implicit first-order relaxation factor in [0, 1]:
    let alpha = ((stiffness.max(0.0) * dt) / (1.0 + (stiffness.max(0.0) + damping.max(0.0)) * dt))
        .clamp(0.0, 1.0);
    owner_pos - dir * (error * alpha)
}

/// Collects every active `game.physics-joint.v1` binding, resolving durable target identities to
/// live nodes through `resolve` (the host owns the identity index).
/// # Errors
/// Rejects a target that does not resolve or a joint constrained to its own node.
pub fn collect_physics_joints(
    scene: &SceneGraph,
    resolve: impl FnMut(&ObjectId) -> Option<NodeId>,
) -> Result<Vec<(NodeId, NodeId, PhysicsJoint)>, String> {
    bindings(scene, resolve, false)
}

fn bindings(
    scene: &SceneGraph,
    mut resolve: impl FnMut(&ObjectId) -> Option<NodeId>,
    kinematic_only: bool,
) -> Result<Vec<(NodeId, NodeId, PhysicsJoint)>, String> {
    let mut bindings = Vec::new();
    for (owner, joint) in scene.active_components::<PhysicsJoint>() {
        if kinematic_only
            && crate::body_ownership::dynamic_3d(scene, owner).map_err(|e| e.to_string())?
        {
            continue;
        }
        let target = resolve(&joint.target)
            .ok_or_else(|| format!("unresolved physics joint target {}", joint.target.0))?;
        if target == owner {
            return Err("physics joint targets its own node".into());
        }
        bindings.push((owner, target, joint.clone()));
    }
    Ok(bindings)
}

/// Preflight for every `game.physics-joint.v1`, active or not: parameters must pass
/// [`PhysicsJoint::valid`], the target must resolve through `resolve` (the host owns the identity
/// index) and must not be the owning node. Hosts call this when an authoring document changes and
/// before the first fixed tick, so `joint.step` never meets a broken descriptor.
/// # Errors
/// Names the first invalid, unresolved or self-targeting joint without changing the scene.
pub fn validate_physics_joints(
    scene: &SceneGraph,
    mut resolve: impl FnMut(&ObjectId) -> Option<voxy_scene::NodeId>,
) -> Result<(), String> {
    for (owner, joint) in scene.components::<PhysicsJoint>() {
        if !joint.valid() {
            return Err("invalid game.physics-joint.v1 descriptor".into());
        }
        let target = resolve(&joint.target).ok_or_else(|| {
            format!(
                "game.physics-joint.v1 target {} is not in the scene",
                joint.target.0
            )
        })?;
        if target == owner {
            return Err("game.physics-joint.v1 targets its own object".into());
        }
        if crate::body_ownership::dynamic_3d(scene, owner).map_err(|e| e.to_string())? {
            validate_axis_joint(scene, owner, target, joint.kind)?;
        }
    }
    Ok(())
}

// Project the relative quaternion onto the hinge axis. A pure perpendicular half
// turn has no defined twist. Choose zero consistently for q and -q in that case.
fn hinge_twist(relative: Quat, axis: Vec3) -> f32 {
    let projected = relative.xyz().dot(axis);
    if projected.abs().max(relative.w.abs()) <= f32::EPSILON {
        return 0.0;
    }
    let sign = if relative.w.is_sign_negative() {
        -1.0
    } else {
        1.0
    };
    2.0 * libm::atan2f(sign * projected, relative.w.abs())
}

// A non-uniform scale followed by rotation introduces shear. Compose the authored
// rotations independently and use the full affine transform for point positions.
pub(crate) fn world_rotation(scene: &SceneGraph, mut node: NodeId) -> Result<Quat, String> {
    let mut rotation = Quat::IDENTITY;
    loop {
        rotation = crate::axis_rotation::normalized(
            scene.local(node).map_err(|e| e.to_string())?.rotation * rotation,
        );
        let Some(parent) = scene.parent(node).map_err(|e| e.to_string())? else {
            return Ok(rotation);
        };
        node = parent;
    }
}

/// Whether a hinge carries features the legacy rigid-link fallback cannot
/// simulate: a non-vertical world hinge axis (the fallback only point-locks
/// translation and locks sphere rotation), a rotated owner or target frame
/// (world axes and the free twist differ from the axis-aligned point-link),
/// restrictive angular limits, or an authored motor. The authored axis is in
/// target space, so it is rotated by the target's world rotation before the
/// vertical check; the owner's world rotation is applied to its local copy as
/// well. Free vertical-axis hinges with identity owner/target frames, no limits
/// and no motor keep the legacy point-link behavior in identity/rest scenes and
/// the legacy mesh fallback.
fn hinge_needs_oriented(
    axis: [f32; 3],
    target_rotation: Quat,
    owner_rotation: Quat,
    min_angle_rad: f32,
    max_angle_rad: f32,
    motor_target_velocity: f32,
    motor_max_torque: f32,
) -> bool {
    let axis = Vec3::from_array(axis).normalize();
    let target_axis = target_rotation * axis;
    let owner_axis = owner_rotation * axis;
    let non_vertical = (target_axis - Vec3::Y).length() > 1e-3
        && (target_axis + Vec3::Y).length() > 1e-3
        || (owner_axis - Vec3::Y).length() > 1e-3 && (owner_axis + Vec3::Y).length() > 1e-3;
    let rotated_frame = target_rotation.angle_between(Quat::IDENTITY).abs() > 1e-3
        || owner_rotation.angle_between(Quat::IDENTITY).abs() > 1e-3;
    let limited =
        min_angle_rad > -std::f32::consts::PI + 1e-4 || max_angle_rad < std::f32::consts::PI - 1e-4;
    let motor = motor_max_torque > 0.0 || motor_target_velocity != 0.0;
    non_vertical || rotated_frame || limited || motor
}

/// Validates that a dynamic joint can be simulated by the path its scene will
/// run. Mesh-free scenes and scenes whose active triangles form a convertible
/// oriented mesh support every joint form (the oriented joint solver handles
/// weld frames, hinge axes, limits and motors, with or without triangle-mesh
/// contacts). A mesh scene whose triangles cannot form a valid bounded mesh
/// stays on the legacy mixed path, which can only point-lock translation and
/// would silently ignore oriented weld/hinge features — those are rejected here
/// at preflight and build time instead.
pub(crate) fn validate_axis_joint(
    scene: &SceneGraph,
    owner: NodeId,
    target: NodeId,
    kind: PhysicsJointKind,
) -> Result<(), String> {
    if matches!(kind, PhysicsJointKind::DistanceSpring { .. }) {
        return Ok(());
    }
    if oriented_joint_required(scene, owner, target, kind)? {
        let convertible = crate::physics_3d::mesh_supports_oriented_joints(scene)
            .map_err(|error| error.to_string())?;
        if !convertible {
            return Err(
                "oriented joint features require a convertible triangle mesh in a mesh scene"
                    .into(),
            );
        }
    }
    Ok(())
}

/// Whether a joint needs the oriented joint solver even when every body is
/// axis-aligned: a weld whose authored relative rotation is non-identity, a
/// hinge whose world axis (target-space axis rotated by the target's world
/// rotation) or owner frame is non-vertical/misaligned, restrictive angular
/// limits, or an active motor. Mesh-free joint scenes and mesh+joint scenes
/// with a convertible triangle mesh run the oriented solver (the latter through
/// the oriented joint+mesh path); only an unconvertible mesh scene rejects such
/// features through [`validate_axis_joint`].
pub(crate) fn oriented_joint_required(
    scene: &SceneGraph,
    owner: NodeId,
    target: NodeId,
    kind: PhysicsJointKind,
) -> Result<bool, String> {
    Ok(match kind {
        PhysicsJointKind::DistanceSpring { .. } => false,
        PhysicsJointKind::Fixed { .. } => {
            let rotation = constrained_rotation(scene, owner, target, kind)?;
            !rotation.is_finite() || rotation.angle_between(Quat::IDENTITY).abs() > 1e-3
        }
        PhysicsJointKind::Hinge {
            axis,
            min_angle_rad,
            max_angle_rad,
            motor_target_velocity,
            motor_max_torque,
        } => hinge_needs_oriented(
            axis,
            world_rotation(scene, target)?,
            world_rotation(scene, owner)?,
            min_angle_rad,
            max_angle_rad,
            motor_target_velocity,
            motor_max_torque,
        ),
    })
}

fn constrained_rotation(
    scene: &SceneGraph,
    owner: NodeId,
    target: NodeId,
    kind: PhysicsJointKind,
) -> Result<Quat, String> {
    let target_rotation = world_rotation(scene, target)?;
    let rotation = match kind {
        PhysicsJointKind::Fixed { relative_rotation } => {
            target_rotation * crate::axis_rotation::normalized(Quat::from_array(relative_rotation))
        }
        PhysicsJointKind::Hinge {
            axis,
            min_angle_rad,
            max_angle_rad,
            ..
        } => {
            let axis = Vec3::from_array(axis).normalize();
            let relative = target_rotation.inverse() * world_rotation(scene, owner)?;
            let angle = hinge_twist(relative, axis).clamp(min_angle_rad, max_angle_rad);
            target_rotation * crate::axis_rotation::quat(axis, angle)
        }
        PhysicsJointKind::DistanceSpring { .. } => world_rotation(scene, owner)?,
    };
    Ok(rotation)
}

fn invertible(matrix: glam::Mat4) -> bool {
    let det = matrix.determinant();
    det.is_finite() && det != 0.0
}

struct JointGoal {
    rotation: Quat,
    anchor: Vec3,
    local_anchor: Vec3,
}

// Resolve ancestor edits before converting world goals to local space. A single
// batch commit keeps the result independent of binding order and failure-atomic.
fn commit_goals(scene: &mut SceneGraph, goals: &BTreeMap<NodeId, JointGoal>) -> Result<(), String> {
    let mut edits = Vec::with_capacity(goals.len());
    let mut resolved = BTreeMap::new();
    let mut path = Vec::new();
    for &owner in goals.keys() {
        let mut cursor = Some(owner);
        let (mut parent_world, mut parent_rotation) = (glam::Mat4::IDENTITY, Quat::IDENTITY);
        while let Some(node) = cursor {
            if let Some(&pose) = resolved.get(&node) {
                (parent_world, parent_rotation) = pose;
                break;
            }
            path.push(node);
            cursor = scene.parent(node).map_err(|e| e.to_string())?;
        }
        while let Some(node) = path.pop() {
            let mut local = scene.local(node).map_err(|e| e.to_string())?;
            if let Some(goal) = goals.get(&node) {
                local.rotation =
                    crate::axis_rotation::normalized(parent_rotation.inverse() * goal.rotation);
                local.translation = parent_world.inverse().transform_point3(goal.anchor)
                    - local.rotation * (local.scale * goal.local_anchor);
                edits.push((node, local));
            }
            let world = parent_world * local.matrix().map_err(|e| e.to_string())?;
            if !world.is_finite() || !invertible(world) {
                return Err("physics joint node has a degenerate world transform".into());
            }
            parent_world = world;
            parent_rotation = crate::axis_rotation::normalized(parent_rotation * local.rotation);
            resolved.insert(node, (parent_world, parent_rotation));
        }
    }
    scene.set_locals(&edits).map_err(|e| e.to_string())
}

/// Applies one fixed-step constraint projection pass for all active `(owner_node, target_node, PhysicsJoint)`
/// bindings in `scene`. Constraints are solved in world space against the poses at the start of the
/// pass and written back as owner-local transforms, so owners and targets may sit anywhere in the
/// hierarchy. The owner's local scale is preserved.
/// # Errors
/// Rejects invalid node handles, invalid joint parameters, or non-finite resulting transforms.
pub fn step_physics_joints(
    scene: &mut SceneGraph,
    bindings: &[(voxy_scene::NodeId, voxy_scene::NodeId, PhysicsJoint)],
    dt: f32,
) -> Result<(), String> {
    if !dt.is_finite() || dt <= 0.0 {
        return Err("invalid joint timestep".into());
    }
    let mut goals = BTreeMap::new();
    for (owner, target, joint) in bindings {
        if !joint.valid() {
            return Err("invalid game.physics-joint.v1 parameters".into());
        }
        if !scene
            .active_in_hierarchy(*owner)
            .map_err(|e| e.to_string())?
            || !scene
                .active_in_hierarchy(*target)
                .map_err(|e| e.to_string())?
        {
            continue;
        }
        let target_world = scene.world_matrix(*target).map_err(|e| e.to_string())?;
        let owner_world = scene.world_matrix(*owner).map_err(|e| e.to_string())?;
        if !invertible(target_world) || !invertible(owner_world) {
            return Err("physics joint node has a degenerate world transform".into());
        }
        let mut anchor = target_world.transform_point3(Vec3::from_array(joint.target_anchor));
        let local_anchor = Vec3::from_array(joint.local_anchor);
        let rotation = constrained_rotation(scene, *owner, *target, joint.kind)?;
        if let PhysicsJointKind::DistanceSpring {
            rest_length,
            stiffness,
            damping,
        } = joint.kind
        {
            anchor = solve_distance_spring_position(
                anchor,
                owner_world.transform_point3(local_anchor),
                rest_length,
                stiffness,
                damping,
                dt,
            );
        }
        goals.insert(
            *owner,
            JointGoal {
                rotation,
                anchor,
                local_anchor,
            },
        );
    }
    commit_goals(scene, &goals)
}

/// Body of the `joint.step` system. It solves active kinematic joints, then
/// keeps the platform phase of this tick admissible when the joints moved nothing it carries
/// (see [`crate::PlatformMotion::adopt_unrelated_moves`]).
/// # Errors
/// Same as [`collect_physics_joints`] and [`step_physics_joints`].
pub fn step_scene_physics_joints(
    scene: &mut SceneGraph,
    resolve: impl FnMut(&ObjectId) -> Option<voxy_scene::NodeId>,
    dt: f32,
    platform: &mut crate::PlatformMotion,
) -> Result<(), String> {
    let bindings = bindings(scene, resolve, true)?;
    if bindings.is_empty() {
        return Ok(());
    }
    let before = scene.change_token();
    step_physics_joints(scene, &bindings, dt)?;
    let owners: Vec<_> = bindings.iter().map(|(owner, _, _)| *owner).collect();
    platform
        .adopt_unrelated_moves(scene, before, &owners)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_scene::Transform;

    #[test]
    fn nested_welds_survive_scene_save_and_follow_one_post_in_one_tick() {
        use voxy_scene::{ComponentRegistry, SceneDocument};
        let mut registry = ComponentRegistry::default();
        crate::register_components(&mut registry).unwrap();
        let doc = SceneDocument::from_json(r#"{"version":1,"objects":[
          {"id":"post","parent":null,"name":"Post","active":true,"translation":[10,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{}},
          {"id":"frame","parent":null,"name":"Frame","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{}},
          {"id":"door","parent":"frame","name":"Door","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{}}
        ]}"#).unwrap();
        let mut authored = doc.load(&registry, 4).unwrap();
        for (id, offset) in [("frame", 0.0), ("door", 1.0)] {
            let node = authored.resolve(&ObjectId(id.into())).unwrap();
            authored
                .graph
                .insert_component(
                    node,
                    PhysicsJoint {
                        target: ObjectId("post".into()),
                        target_anchor: [offset, 0.0, 0.0],
                        local_anchor: [0.0; 3],
                        kind: PhysicsJointKind::Fixed {
                            relative_rotation: Quat::IDENTITY.to_array(),
                        },
                    },
                )
                .unwrap();
        }
        let saved = authored.capture(&registry).unwrap().to_json().unwrap();
        let mut loaded = SceneDocument::from_json(&saved)
            .unwrap()
            .load(&registry, 4)
            .unwrap();
        let post = loaded.resolve(&ObjectId("post".into())).unwrap();
        let door = loaded.resolve(&ObjectId("door".into())).unwrap();
        let dt = 1.0_f32 / 60.0;
        let mut motion =
            crate::step_kinematic_bodies(&mut loaded.graph, None, f64::from(dt)).unwrap();
        step_scene_physics_joints(
            &mut loaded.graph,
            |id| (id.0 == "post").then_some(post),
            dt,
            &mut motion,
        )
        .unwrap();
        let point = loaded
            .graph
            .world_matrix(door)
            .unwrap()
            .transform_point3(Vec3::ZERO);
        assert!(
            point.distance(Vec3::new(11.0, 0.0, 0.0)) < 1e-5,
            "{point:?}"
        );
        let saved = loaded.capture(&registry).unwrap().to_json().unwrap();
        let again = SceneDocument::from_json(&saved)
            .unwrap()
            .load(&registry, 4)
            .unwrap();
        let door = again.resolve(&ObjectId("door".into())).unwrap();
        assert_eq!(
            again
                .graph
                .world_matrix(door)
                .unwrap()
                .transform_point3(Vec3::ZERO),
            point
        );
    }

    #[test]
    fn loaded_hinge_rejects_swing_and_keeps_only_signed_twist() {
        for twist in [0.0, -0.2, 0.3] {
            let mut scene = SceneGraph::new(3);
            let target = scene.spawn(None, Transform::default()).unwrap();
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        rotation: Quat::from_rotation_x(1.0) * Quat::from_rotation_y(twist),
                        ..Transform::default()
                    },
                )
                .unwrap();
            let hinge = PhysicsJoint {
                target: ObjectId("post".into()),
                target_anchor: [0.0; 3],
                local_anchor: [0.0; 3],
                kind: PhysicsJointKind::Hinge {
                    axis: [0.0, 1.0, 0.0],
                    min_angle_rad: -0.5,
                    max_angle_rad: 0.5,
                    motor_target_velocity: 0.0,
                    motor_max_torque: 0.0,
                },
            };
            let saved = serde_json::to_vec(&hinge).unwrap();
            scene
                .insert_component(
                    owner,
                    serde_json::from_slice::<PhysicsJoint>(&saved).unwrap(),
                )
                .unwrap();
            let dt = 1.0_f32 / 60.0;
            let mut motion = crate::step_kinematic_bodies(&mut scene, None, f64::from(dt)).unwrap();
            step_scene_physics_joints(
                &mut scene,
                |id| (id.0 == "post").then_some(target),
                dt,
                &mut motion,
            )
            .unwrap();
            let actual = scene.local(owner).unwrap().rotation * Vec3::X;
            assert!(
                actual.distance(Quat::from_rotation_y(twist) * Vec3::X) < 1e-5,
                "{actual:?} for {twist}"
            );
        }
    }

    #[test]
    fn weld_places_offset_anchor_under_nonuniform_parent_scale() {
        let mut scene = SceneGraph::new(3);
        let parent = scene
            .spawn(
                None,
                Transform {
                    scale: Vec3::new(3.0, 1.0, 2.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let owner = scene.spawn(Some(parent), Transform::default()).unwrap();
        let target = scene
            .spawn(
                None,
                Transform {
                    rotation: Quat::from_rotation_z(0.8),
                    ..Transform::default()
                },
            )
            .unwrap();
        let weld = PhysicsJoint {
            target: ObjectId("post".into()),
            target_anchor: [0.0; 3],
            local_anchor: Vec3::X.to_array(),
            kind: PhysicsJointKind::Fixed {
                relative_rotation: Quat::IDENTITY.to_array(),
            },
        };
        step_physics_joints(&mut scene, &[(owner, target, weld)], 1.0 / 60.0).unwrap();
        let point = scene.world_matrix(owner).unwrap().transform_point3(Vec3::X);
        assert!(point.length() < 1e-5, "{point:?}");
    }

    #[test]
    fn distance_spring_joint_relaxes_toward_rest_length() {
        let mut scene = SceneGraph::new(4);
        let anchor = scene.spawn(None, Transform::default()).unwrap();
        let bob = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(0.0, -3.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let spring = PhysicsJoint {
            target: ObjectId("anchor".into()),
            target_anchor: [0.0, 0.0, 0.0],
            local_anchor: [0.0, 0.0, 0.0],
            kind: PhysicsJointKind::DistanceSpring {
                rest_length: 1.0,
                stiffness: 50.0,
                damping: 2.0,
            },
        };
        assert!(spring.valid());
        step_physics_joints(&mut scene, &[(bob, anchor, spring)], 1.0 / 60.0).unwrap();
        let updated = scene.local(bob).unwrap().translation;
        assert!(updated.y > -3.0 && updated.y < -1.0);
    }

    #[test]
    fn fixed_and_hinge_joints_follow_targets_across_different_parents() {
        let mut scene = SceneGraph::new(8);
        let at = |x: f32, y: f32, z: f32| Transform {
            translation: Vec3::new(x, y, z),
            ..Transform::default()
        };
        // Target lives under a moved, rotated parent; owner under a differently placed one.
        let target_parent = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(10.0, 0.0, 0.0),
                    rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
                    ..Transform::default()
                },
            )
            .unwrap();
        let target = scene.spawn(Some(target_parent), at(0.0, 2.0, 0.0)).unwrap();
        let owner_parent = scene.spawn(None, at(-4.0, 1.0, 3.0)).unwrap();
        let owner = scene.spawn(Some(owner_parent), at(0.0, 0.0, 0.0)).unwrap();

        let fixed = PhysicsJoint {
            target: ObjectId("target".into()),
            target_anchor: [0.0, 0.0, 1.0],
            local_anchor: [0.0, 0.5, 0.0],
            kind: PhysicsJointKind::Fixed {
                relative_rotation: [0.0, 0.0, 0.0, 1.0],
            },
        };
        step_physics_joints(&mut scene, &[(owner, target, fixed.clone())], 1.0 / 60.0).unwrap();
        let target_world = scene.world_matrix(target).unwrap();
        let owner_world = scene.world_matrix(owner).unwrap();
        let anchor = target_world.transform_point3(Vec3::new(0.0, 0.0, 1.0));
        let attach = owner_world.transform_point3(Vec3::new(0.0, 0.5, 0.0));
        assert!(anchor.distance(attach) < 1e-4, "{anchor} vs {attach}");
        let (_, owner_rotation, _) = owner_world.to_scale_rotation_translation();
        let (_, target_rotation, _) = target_world.to_scale_rotation_translation();
        // acos near 1 loses half the mantissa, so compare the quaternion dot instead of the angle.
        assert!(owner_rotation.dot(target_rotation).abs() > 1.0 - 1e-6);

        // Hinge: owner twisted 2 rad about the target's Y axis is clamped to the 0.5 rad limit.
        let twisted = target_rotation * Quat::from_rotation_y(2.0);
        let parent_rotation = scene
            .world_matrix(owner_parent)
            .unwrap()
            .to_scale_rotation_translation()
            .1;
        let mut local = scene.local(owner).unwrap();
        local.rotation = parent_rotation.inverse() * twisted;
        scene.set_local(owner, local).unwrap();
        let hinge = PhysicsJoint {
            kind: PhysicsJointKind::Hinge {
                axis: [0.0, 1.0, 0.0],
                min_angle_rad: -0.5,
                max_angle_rad: 0.5,
                motor_target_velocity: 0.0,
                motor_max_torque: 0.0,
            },
            ..fixed
        };
        step_physics_joints(&mut scene, &[(owner, target, hinge)], 1.0 / 60.0).unwrap();
        let owner_world = scene.world_matrix(owner).unwrap();
        let (_, owner_rotation, _) = owner_world.to_scale_rotation_translation();
        let relative = target_rotation.inverse() * owner_rotation;
        let (axis, angle) = relative.to_axis_angle();
        assert!(
            (angle - 0.5).abs() < 1e-4 && axis.dot(Vec3::Y) > 0.999,
            "{axis} {angle}"
        );
        let attach = owner_world.transform_point3(Vec3::new(0.0, 0.5, 0.0));
        assert!(anchor.distance(attach) < 1e-4);
    }

    #[test]
    fn collect_resolves_targets_and_rejects_missing_or_self_references() {
        let mut scene = SceneGraph::new(4);
        let anchor = scene.spawn(None, Transform::default()).unwrap();
        let bob = scene.spawn(None, Transform::default()).unwrap();
        let joint = PhysicsJoint {
            target: ObjectId("anchor".into()),
            target_anchor: [0.0; 3],
            local_anchor: [0.0; 3],
            kind: PhysicsJointKind::DistanceSpring {
                rest_length: 1.0,
                stiffness: 10.0,
                damping: 0.0,
            },
        };
        scene.insert_component(bob, joint.clone()).unwrap();
        let bindings =
            collect_physics_joints(&scene, |id| (id.0 == "anchor").then_some(anchor)).unwrap();
        assert_eq!(bindings, vec![(bob, anchor, joint)]);
        assert!(collect_physics_joints(&scene, |_| None).is_err());
        assert!(collect_physics_joints(&scene, |_| Some(bob)).is_err());
    }

    #[test]
    fn joint_step_keeps_a_moving_platform_phase_admissible_unless_it_moves_the_platform() {
        let mut scene = SceneGraph::new(8);
        let at = |x: f32| Transform {
            translation: Vec3::new(x, 0.0, 0.0),
            ..Transform::default()
        };
        let platform = scene.spawn(None, at(0.0)).unwrap();
        let follower = scene.spawn(None, at(0.0)).unwrap();
        let post = scene.spawn(None, at(5.0)).unwrap();
        scene
            .insert_component(platform, crate::BoxCollider::default())
            .unwrap();
        scene
            .insert_component(
                platform,
                crate::KinematicBody {
                    velocity_m_s: [0.6, 0.0, 0.0],
                },
            )
            .unwrap();
        let weld = |target: &str| PhysicsJoint {
            target: ObjectId(target.into()),
            target_anchor: [0.0, 1.0, 0.0],
            local_anchor: [0.0; 3],
            kind: PhysicsJointKind::Fixed {
                relative_rotation: [0.0, 0.0, 0.0, 1.0],
            },
        };
        scene.insert_component(follower, weld("platform")).unwrap();
        let resolve = |id: &ObjectId| match id.0.as_str() {
            "platform" => Some(platform),
            "post" => Some(post),
            _ => None,
        };
        let mut motion = crate::step_kinematic_bodies(&mut scene, None, 0.1).unwrap();
        step_scene_physics_joints(&mut scene, resolve, 0.1, &mut motion).unwrap();
        let moved = scene.local(platform).unwrap().translation.x;
        assert!((moved - 0.06).abs() < 1e-6, "{moved}");
        assert_eq!(
            scene.local(follower).unwrap().translation,
            Vec3::new(moved, 1.0, 0.0)
        );
        // The follower is not part of the platform phase, so its receipt is still current.
        motion.rollback(&mut scene).unwrap();
        assert_eq!(scene.local(platform).unwrap().translation.x, 0.0);

        // A joint that drags the platform itself invalidates the receipt, as before.
        scene.insert_component(platform, weld("post")).unwrap();
        let mut motion = crate::step_kinematic_bodies(&mut scene, None, 0.1).unwrap();
        step_scene_physics_joints(&mut scene, resolve, 0.1, &mut motion).unwrap();
        assert!(motion.rollback(&mut scene).is_err());
    }

    #[test]
    fn preflight_rejects_invalid_unresolved_and_self_targeting_joints_even_when_inactive() {
        let mut scene = SceneGraph::new(4);
        let anchor = scene.spawn(None, Transform::default()).unwrap();
        let bob = scene.spawn(None, Transform::default()).unwrap();
        let mut joint = PhysicsJoint {
            target: ObjectId("anchor".into()),
            target_anchor: [0.0; 3],
            local_anchor: [0.0; 3],
            kind: PhysicsJointKind::Hinge {
                axis: [0.0, 1.0, 0.0],
                min_angle_rad: -1.0,
                max_angle_rad: 1.0,
                motor_target_velocity: 0.0,
                motor_max_torque: 0.0,
            },
        };
        scene.insert_component(bob, joint.clone()).unwrap();
        scene.set_active(bob, false).unwrap();
        let resolve = |id: &ObjectId| (id.0 == "anchor").then_some(anchor);
        validate_physics_joints(&scene, resolve).unwrap();
        crate::validate_game_descriptors(&scene, 4).unwrap();
        assert!(
            validate_physics_joints(&scene, |_| None)
                .unwrap_err()
                .contains("target anchor is not in the scene")
        );
        assert!(
            validate_physics_joints(&scene, |_| Some(bob))
                .unwrap_err()
                .contains("targets its own object")
        );
        joint.kind = PhysicsJointKind::Hinge {
            axis: [0.0, 2.0, 0.0],
            min_angle_rad: -1.0,
            max_angle_rad: 1.0,
            motor_target_velocity: 0.0,
            motor_max_torque: 0.0,
        };
        scene.insert_component(bob, joint).unwrap();
        assert!(validate_physics_joints(&scene, resolve).is_err());
        assert!(
            crate::validate_game_descriptors(&scene, 4)
                .unwrap_err()
                .to_string()
                .contains("invalid game.physics-joint.v1 descriptor")
        );
    }

    #[test]
    fn hinge_motor_fields_default_serialize_compactly_and_validate() {
        let legacy: PhysicsJointKind = serde_json::from_value(serde_json::json!({
            "type": "hinge",
            "axis": [0.0, 1.0, 0.0],
            "min_angle_rad": -0.5,
            "max_angle_rad": 0.5,
        }))
        .unwrap();
        assert_eq!(
            legacy,
            PhysicsJointKind::Hinge {
                axis: [0.0, 1.0, 0.0],
                min_angle_rad: -0.5,
                max_angle_rad: 0.5,
                motor_target_velocity: 0.0,
                motor_max_torque: 0.0,
            }
        );
        // Defaults are omitted, keeping legacy saved scenes byte-identical.
        assert_eq!(
            serde_json::to_value(legacy).unwrap(),
            serde_json::json!({
                "type": "hinge",
                "axis": [0.0, 1.0, 0.0],
                "min_angle_rad": -0.5,
                "max_angle_rad": 0.5,
            })
        );
        let joint = PhysicsJoint {
            target: ObjectId("post".into()),
            target_anchor: [0.0; 3],
            local_anchor: [0.0; 3],
            kind: PhysicsJointKind::Hinge {
                axis: [0.0, 1.0, 0.0],
                min_angle_rad: -0.5,
                max_angle_rad: 0.5,
                motor_target_velocity: 2.0,
                motor_max_torque: 4.0,
            },
        };
        assert!(joint.valid());
        let encoded = serde_json::to_value(&joint).unwrap();
        assert_eq!(encoded["kind"]["motor_target_velocity"], 2.0);
        assert_eq!(encoded["kind"]["motor_max_torque"], 4.0);
        assert_eq!(
            serde_json::from_value::<PhysicsJoint>(encoded).unwrap(),
            joint
        );
        let mut bad = joint.clone();
        bad.kind = PhysicsJointKind::Hinge {
            axis: [0.0, 1.0, 0.0],
            min_angle_rad: -0.5,
            max_angle_rad: 0.5,
            motor_target_velocity: 0.0,
            motor_max_torque: -1.0,
        };
        assert!(!bad.valid());
        bad.kind = PhysicsJointKind::Hinge {
            axis: [0.0, 1.0, 0.0],
            min_angle_rad: -0.5,
            max_angle_rad: 0.5,
            motor_target_velocity: f32::NAN,
            motor_max_torque: 1.0,
        };
        assert!(!bad.valid());
    }
}
