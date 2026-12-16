//! Scene binding for the bounded 3D rigid-body solver.
//!
//! A body is a root node; its local translation is the body centre and its
//! X/Y/Z scale multiplies the configured size. Dynamic spheres, oriented boxes
//! and oriented capsules carry angular state: their local rotation is the
//! published unit orientation and is written back after a tick when it changed.
//! A box reads its root rotation as its initial orientation; a capsule's
//! symmetry axis is the rotated local `+Y` axis of its root rotation. All three
//! may receive torque, angular impulses, off-centre impulses and orientation
//! commands.
//!
//! Boxes, spheres and capsules share one oriented solver pass when a scene
//! consists only of boxes, spheres, capsules (dynamic or static) and static box
//! composites, and oriented mode is active: the scene already ran an oriented
//! tick, accepted a box/capsule angular command (including an orientation reset
//! back to identity) or restored a v4/v5 checkpoint, or a box/capsule carries
//! orientation or angular velocity, or a static box/capsule is rotated. Oriented
//! mode is sticky, so resetting the last rotated body to identity still
//! publishes the scene rotation and keeps the v4/v5 checkpoint layout.
//!
//! Otherwise the legacy mixed solver runs: it covers rigid composites, static
//! triangle meshes and joints, and treats rotated boxes as their conservative
//! world AABB and tilted capsules as a conservative vertical bounding capsule
//! with angular disabled there. Rigid composites remain translation-only
//! everywhere. Inactive nodes are excluded at build time; rebuild after
//! changing activity or topology.
mod angular;
mod build;
mod constraints;
mod oriented;
mod overlap;
use crate::{GameplayError, body_checkpoint};
use glam::{Quat, Vec3};
use physics::capsule_3d::{CapsuleBody3D, StaticCapsule3D as PhysicsStaticCapsule3D};
use physics::linear_3d;
use physics::oriented_3d::{ObbBody3D, QUAT_IDENTITY, StaticObb3D, quat_angle_between};
use physics::oriented_capsule_3d::{OrientedCapsuleBody3D, StaticOrientedCapsule3D};
use physics::rigid_3d::{Body3D, StaticBox3D};
use physics::sphere_3d::{SphereBody3D, StaticSphere3D as PhysicsStaticSphere3D};
use physics::triangle_3d::StaticTriangle3D;
use serde::{Deserialize, Serialize};
use voxy_scene::{NodeId, ObjectId, SceneGraph};

#[cfg(test)]
mod continuation;
pub(crate) mod cross;

pub const MAX_3D_BODIES: usize = physics::rigid_3d::MAX_BODIES_3D;

/// Largest orientation difference between the solver and the published f32
/// scene rotation accepted when a save is validated.
const SCENE_ROTATION_TOLERANCE: f64 = 1e-4;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RigidBody3D {
    pub size: [f32; 3],
    pub mass: f32,
    pub restitution: f32,
    pub friction: f32,
}

impl RigidBody3D {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.size
            .iter()
            .all(|value| value.is_finite() && *value > 0.0)
            && self.mass.is_finite()
            && self.mass > 0.0
            && self.restitution.is_finite()
            && (0.0..=1.0).contains(&self.restitution)
            && self.friction.is_finite()
            && self.friction >= 0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RigidSphere3D {
    pub radius: f32,
    pub mass: f32,
    pub restitution: f32,
    pub friction: f32,
}

impl RigidSphere3D {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.radius.is_finite()
            && self.radius > 0.0
            && self.mass.is_finite()
            && self.mass > 0.0
            && self.restitution.is_finite()
            && (0.0..=1.0).contains(&self.restitution)
            && self.friction.is_finite()
            && self.friction >= 0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StaticSphere3D {
    pub radius: f32,
    #[serde(default)]
    pub restitution: f32,
    #[serde(default)]
    pub friction: f32,
}

impl StaticSphere3D {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.radius.is_finite()
            && self.radius > 0.0
            && self.restitution.is_finite()
            && (0.0..=1.0).contains(&self.restitution)
            && self.friction.is_finite()
            && self.friction >= 0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RigidCapsule3D {
    pub radius: f32,
    pub half_height: f32,
    pub mass: f32,
    pub restitution: f32,
    pub friction: f32,
}

impl RigidCapsule3D {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.radius.is_finite()
            && self.radius > 0.0
            && self.half_height.is_finite()
            && self.half_height >= 0.0
            && self.mass.is_finite()
            && self.mass > 0.0
            && self.restitution.is_finite()
            && (0.0..=1.0).contains(&self.restitution)
            && self.friction.is_finite()
            && self.friction >= 0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StaticCapsule3D {
    pub radius: f32,
    pub half_height: f32,
    #[serde(default)]
    pub restitution: f32,
    #[serde(default)]
    pub friction: f32,
}

impl StaticCapsule3D {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.radius.is_finite()
            && self.radius > 0.0
            && self.half_height.is_finite()
            && self.half_height >= 0.0
            && self.restitution.is_finite()
            && (0.0..=1.0).contains(&self.restitution)
            && self.friction.is_finite()
            && self.friction >= 0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompositePart3D {
    #[serde(default)]
    pub center: [f32; 3],
    pub size: [f32; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompositeCollider3D {
    pub parts: Vec<CompositePart3D>,
}

impl CompositeCollider3D {
    #[must_use]
    pub fn valid(&self) -> bool {
        !self.parts.is_empty()
            && self.parts.len() <= 64
            && self.parts.iter().all(|part| {
                part.center.iter().all(|value| value.is_finite())
                    && part
                        .size
                        .iter()
                        .all(|value| value.is_finite() && *value > 0.0)
            })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RigidComposite3D {
    pub parts: Vec<CompositePart3D>,
    pub mass: f32,
    pub restitution: f32,
    pub friction: f32,
}

impl RigidComposite3D {
    #[must_use]
    pub fn valid(&self) -> bool {
        !self.parts.is_empty()
            && self.parts.len() <= 32
            && self.parts.iter().all(|part| {
                part.center.iter().all(|value| value.is_finite())
                    && part
                        .size
                        .iter()
                        .all(|value| value.is_finite() && *value > 0.0)
            })
            && self.mass.is_finite()
            && self.mass > 0.0
            && self.restitution.is_finite()
            && (0.0..=1.0).contains(&self.restitution)
            && self.friction.is_finite()
            && self.friction >= 0.0
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TriangleMesh3D {
    /// Each entry is one world-space triangle after this node's root transform.
    pub triangles: Vec<[[f32; 3]; 3]>,
}

impl TriangleMesh3D {
    #[must_use]
    pub fn valid(&self) -> bool {
        !self.triangles.is_empty()
            && self.triangles.len() <= 256
            && self
                .triangles
                .iter()
                .flatten()
                .flatten()
                .all(|value| value.is_finite())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StaticBody3D {
    pub size: [f32; 3],
    #[serde(default)]
    pub restitution: f32,
    #[serde(default)]
    pub friction: f32,
}

impl StaticBody3D {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.size
            .iter()
            .all(|value| value.is_finite() && *value > 0.0)
            && self.restitution.is_finite()
            && (0.0..=1.0).contains(&self.restitution)
            && self.friction.is_finite()
            && self.friction >= 0.0
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene3dBodyCheckpoint {
    pub owner: ObjectId,
    pub velocity: [f32; 3],
    #[serde(default)]
    pub sleeping: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene3dSphereCheckpoint {
    pub owner: ObjectId,
    pub velocity: [f32; 3],
    #[serde(default)]
    pub sleeping: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene3dCapsuleCheckpoint {
    pub owner: ObjectId,
    pub velocity: [f32; 3],
    #[serde(default)]
    pub sleeping: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene3dPhysicsCheckpoint {
    version: u32,
    bodies: Vec<body_checkpoint::Record<3>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    spheres: Vec<body_checkpoint::Record<3>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    capsules: Vec<body_checkpoint::Record<3>>,
}

#[derive(Debug)]
struct SceneBody3 {
    owner: NodeId,
    body: ObbBody3D,
}

#[derive(Debug)]
struct SceneSphere3 {
    owner: NodeId,
    body: SphereBody3D,
}

#[derive(Debug)]
struct SceneCapsule3 {
    owner: NodeId,
    body: OrientedCapsuleBody3D,
}

#[derive(Debug)]
struct CompositeGroup {
    owner: NodeId,
    body_indices: Vec<usize>,
    offsets: Vec<[f64; 3]>,
}

/// Owned 3D bodies sampled from one scene generation.
#[derive(Debug)]
pub struct Scene3dPhysics {
    bodies: Vec<SceneBody3>,
    statics: Vec<StaticObb3D>,
    static_owners: Vec<NodeId>,
    spheres: Vec<SceneSphere3>,
    sphere_statics: Vec<PhysicsStaticSphere3D>,
    sphere_static_owners: Vec<NodeId>,
    capsules: Vec<SceneCapsule3>,
    capsule_statics: Vec<StaticOrientedCapsule3D>,
    capsule_static_owners: Vec<NodeId>,
    triangles: Vec<StaticTriangle3D>,
    triangle_owners: Vec<NodeId>,
    groups: Vec<CompositeGroup>,
    joints: Vec<constraints::Joint>,
    /// True when the scene contains only boxes, spheres, capsules and static
    /// box composites (no dynamic composites, triangle meshes or joints), so
    /// the oriented box/sphere/capsule solver can own a tick.
    oriented_capable: bool,
    /// True once the oriented box/sphere/capsule solver has run, a box angular
    /// command succeeded, or a v4/v5 checkpoint was restored. Oriented mode is
    /// sticky: an identity reset still publishes through the oriented path and
    /// checkpoints keep the exact v4/v5 box angular layout even when the current
    /// state is axis-aligned. Carried across rebinds.
    oriented_ever: bool,
    /// True once a capsule angular command succeeded or a v5 checkpoint was
    /// restored. Sticky so a capsule identity reset still publishes through the
    /// oriented path and checkpoints keep the v5 capsule angular layout. Carried
    /// across rebinds.
    capsule_oriented_ever: bool,
    scene: voxy_scene::SceneId,
    bindings: crate::body_bindings::Bindings,
}

impl Scene3dPhysics {
    /// Samples active root bodies and static boxes, without dynamic joints.
    /// Rebuild after changing the scene topology, activity or authored body sizes.
    /// # Errors
    /// Rejects malformed descriptors, non-root boxes/capsules/composites,
    /// rotated composites, capacity overflow, non-finite transforms and
    /// non-finite or zero rotations. A box, sphere or capsule reads its root
    /// rotation as its initial orientation (a capsule's axis is rotated local
    /// `+Y`).
    pub fn build(scene: &SceneGraph, max_bodies: usize) -> Result<Self, GameplayError> {
        Self::build_with_joints(scene, max_bodies, |_| None)
    }

    /// Same as [`Scene3dPhysics::build`], additionally binding active
    /// `game.physics-joint.v1` components whose owner is a dynamic 3D body and
    /// whose target resolves to another 3D body or a scene-space anchor.
    /// # Errors
    /// Adds joint validation errors to the base build failures.
    pub fn build_with_joints(
        scene: &SceneGraph,
        max_bodies: usize,
        resolve: impl FnMut(&ObjectId) -> Option<NodeId>,
    ) -> Result<Self, GameplayError> {
        crate::body_ownership::validate(scene)?;
        let mut bodies = build::dynamic_boxes(scene, max_bodies)?;
        let (mut statics, mut static_owners) = (Vec::new(), Vec::new());
        let mut spheres = Vec::new();
        let (mut sphere_statics, mut sphere_static_owners) = (Vec::new(), Vec::new());
        let mut capsules = Vec::new();
        let (mut capsule_statics, mut capsule_static_owners) = (Vec::new(), Vec::new());
        let (mut triangles, mut triangle_owners) = (Vec::new(), Vec::new());
        let mut groups = Vec::new();
        build::collect_spheres(
            scene,
            max_bodies,
            bodies.len() + statics.len(),
            &mut spheres,
            &mut sphere_statics,
            &mut sphere_static_owners,
        )?;
        build::collect_capsules(
            scene,
            max_bodies,
            bodies.len() + statics.len() + spheres.len() + sphere_statics.len(),
            &mut capsules,
            &mut capsule_statics,
            &mut capsule_static_owners,
        )?;
        let round_bodies =
            spheres.len() + sphere_statics.len() + capsules.len() + capsule_statics.len();
        let box_limit = max_bodies.min(MAX_3D_BODIES).saturating_sub(round_bodies);
        build::collect_rigid_composites(scene, box_limit, &mut bodies, &mut groups)?;
        cross::collect_triangles(scene, &mut triangles, &mut triangle_owners)?;
        build::static_boxes(
            scene,
            box_limit,
            bodies.len(),
            &mut statics,
            &mut static_owners,
        )?;
        build::collect_composite_statics(
            scene,
            box_limit,
            bodies.len(),
            &mut statics,
            &mut static_owners,
        )?;
        let mut state = Self {
            bodies,
            statics,
            static_owners,
            spheres,
            sphere_statics,
            sphere_static_owners,
            capsules,
            capsule_statics,
            capsule_static_owners,
            triangles,
            triangle_owners,
            groups,
            joints: Vec::new(),
            oriented_capable: false,
            oriented_ever: false,
            capsule_oriented_ever: false,
            scene: scene.identity(),
            bindings: crate::body_bindings::Bindings::spatial(scene, max_bodies)?,
        };
        state.bind(scene, resolve)?;
        state.oriented_capable =
            state.groups.is_empty() && state.triangles.is_empty() && state.joints.is_empty();
        Ok(state)
    }

    #[must_use]
    pub fn body_count(&self) -> usize {
        self.bodies.len()
    }

    #[must_use]
    pub fn static_count(&self) -> usize {
        self.statics.len()
    }

    #[must_use]
    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    #[must_use]
    pub fn capsule_count(&self) -> usize {
        self.capsules.len()
    }

    #[must_use]
    pub fn static_capsule_count(&self) -> usize {
        self.capsule_statics.len()
    }

    #[must_use]
    pub fn joint_count(&self) -> usize {
        self.joints.len()
    }

    #[must_use]
    pub fn sphere_count(&self) -> usize {
        self.spheres.len()
    }

    #[must_use]
    pub fn static_sphere_count(&self) -> usize {
        self.sphere_statics.len()
    }

    pub(super) fn prepare_rebind(
        &mut self,
        scene: &SceneGraph,
        resolve: impl FnMut(&ObjectId) -> Option<NodeId>,
    ) -> Result<Option<Self>, GameplayError> {
        self.ensure_scene(scene)?;
        if !self.bindings.stale(scene)? {
            return Ok(None);
        }
        let mut next = Self::build_with_joints(scene, self.bindings.limit, resolve)?;
        next.bindings.carry(
            &self.bindings,
            self.bodies.iter().map(|entry| (entry.owner, entry.body)),
            next.bodies
                .iter_mut()
                .map(|entry| (entry.owner, &mut entry.body)),
        );
        next.bindings.carry(
            &self.bindings,
            self.spheres.iter().map(|entry| (entry.owner, entry.body)),
            next.spheres
                .iter_mut()
                .map(|entry| (entry.owner, &mut entry.body)),
        );
        next.bindings.carry(
            &self.bindings,
            self.capsules.iter().map(|entry| (entry.owner, entry.body)),
            next.capsules
                .iter_mut()
                .map(|entry| (entry.owner, &mut entry.body)),
        );
        // Oriented mode and the v4/v5 checkpoint layouts are solver-lifetime
        // properties, not scene properties: keep them across a topology rebind
        // so an identity-box or identity-capsule scene that already ran oriented
        // ticks does not silently drop to the legacy checkpoint layout.
        next.oriented_ever = self.oriented_ever;
        next.capsule_oriented_ever = self.capsule_oriented_ever;
        Ok(Some(next))
    }

    /// Preserve exact centres, velocities, angular state, sleep, mass and
    /// material by owner.
    ///
    /// Version 5 is written for a scene that entered capsule-oriented mode
    /// (accepted a capsule angular command, restored a v5 save) or carries an
    /// oriented/spinning capsule; it stores angular velocity and exact
    /// orientation bits for capsules as well as boxes and spheres. A scene that
    /// entered box-oriented mode (ran the oriented solver, accepted a box
    /// angular command or restored a v4 save) or carries an oriented/spinning
    /// box is written as version 4 (boxes and spheres; vertical capsules have no
    /// angular records). Otherwise checkpoints containing dynamic spheres are
    /// version 3; box-only or capsule-only checkpoints stay version 2; empty
    /// physics is version 1. Legacy versions 1-4 are still accepted by
    /// [`Scene3dPhysics::restore`].
    /// # Errors
    /// Rejects unidentifiable bodies and invalid solver state.
    pub fn checkpoint(
        &self,
        identify: impl Fn(NodeId) -> Option<ObjectId>,
    ) -> Result<Scene3dPhysicsCheckpoint, GameplayError> {
        let box_angular = self.oriented_ever
            || self.bodies.iter().any(|entry| {
                entry.body.orientation != QUAT_IDENTITY || entry.body.angular_velocity != [0.0; 3]
            });
        let capsule_angular = self.capsule_oriented_ever
            || self.capsules.iter().any(|entry| {
                entry.body.orientation != QUAT_IDENTITY
                    || entry.body.angular_velocity != [0.0; 3]
                    || entry.body.axis != [0.0, 1.0, 0.0]
            });
        let version =
            if self.bodies.is_empty() && self.spheres.is_empty() && self.capsules.is_empty() {
                1
            } else if capsule_angular {
                5
            } else if box_angular {
                4
            } else if self.spheres.is_empty() {
                2
            } else {
                3
            };
        let bodies = body_checkpoint::capture(
            version,
            self.bodies.iter().map(|b| (b.owner, b.body)),
            &identify,
        )?;
        let spheres = body_checkpoint::capture(
            version,
            self.spheres.iter().map(|b| (b.owner, b.body)),
            &identify,
        )?;
        let capsules = body_checkpoint::capture(
            version,
            self.capsules.iter().map(|b| (b.owner, b.body)),
            &identify,
        )?;
        Ok(Scene3dPhysicsCheckpoint {
            version,
            bodies,
            spheres,
            capsules,
        })
    }

    /// Stage all owners before committing. Legacy v1 saves use the rebuilt
    /// scene positions and their stored f32 velocity and sleeping state.
    /// Version 2 exact saves omit angular state and restore spheres with zero
    /// angular velocity and identity orientation. Version 3 restores the exact
    /// angular velocity and orientation bits of every dynamic sphere.
    /// Version 4 additionally restores exact angular velocity and orientation
    /// bits for every dynamic box; v1-v3 records restore boxes with zero
    /// angular velocity and the orientation read from the rebuilt scene.
    /// Version 5 additionally restores exact angular velocity and orientation
    /// bits for every dynamic capsule; v1-v4 records restore capsules with zero
    /// angular velocity and the orientation/axis read from the rebuilt scene.
    /// # Errors
    /// Rejects invalid versions, values, identities and shape counts.
    pub fn restore(
        &mut self,
        checkpoint: &Scene3dPhysicsCheckpoint,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
    ) -> Result<(), GameplayError> {
        let bodies = body_checkpoint::prepare(
            checkpoint.version,
            &checkpoint.bodies,
            self.bodies.iter().map(|b| (b.owner, b.body)),
            &resolve,
        )?;
        let spheres = body_checkpoint::prepare(
            checkpoint.version,
            &checkpoint.spheres,
            self.spheres.iter().map(|b| (b.owner, b.body)),
            &resolve,
        )?;
        let capsules = body_checkpoint::prepare(
            checkpoint.version,
            &checkpoint.capsules,
            self.capsules.iter().map(|b| (b.owner, b.body)),
            &resolve,
        )?;
        for group in &self.groups {
            group.validate_parts(&bodies)?;
        }
        for (target, body) in self.bodies.iter_mut().zip(bodies) {
            target.body = body;
        }
        for (target, body) in self.spheres.iter_mut().zip(spheres) {
            target.body = body;
        }
        for (target, body) in self.capsules.iter_mut().zip(capsules) {
            target.body = body;
        }
        // Keep v4/v5 decoding idempotent: restoring a v4/v5 save means that
        // angular layout is part of this solver's checkpoint contract even when
        // the encoded state is axis-aligned and at rest.
        self.oriented_ever = checkpoint.version >= 4;
        self.capsule_oriented_ever = checkpoint.version >= 5;
        Ok(())
    }

    /// Verify both participants of a scene save after staging solver state.
    /// Standalone solver rollback may legitimately precede a scene rewind.
    /// Box and capsule orientations must match the published scene rotation
    /// within f32 publishing precision.
    /// # Errors
    /// Rejects a missing owner, foreign scene, different published centre or a
    /// box/capsule orientation that does not match the published scene rotation.
    pub fn validate_scene_positions(&self, scene: &SceneGraph) -> Result<(), GameplayError> {
        self.ensure_scene(scene)?;
        let singles = &self.bodies[..self.single_boxes()];
        for entry in singles {
            body_checkpoint::check_position(scene, entry.owner, entry.body.center)?;
            let expected = build::orientation_3d(scene.local(entry.owner)?.rotation)?;
            if quat_angle_between(entry.body.orientation, expected) > SCENE_ROTATION_TOLERANCE {
                return Err("saved body orientation differs from the scene transform".into());
            }
        }
        for entry in &self.capsules {
            body_checkpoint::check_position(scene, entry.owner, entry.body.center)?;
            let expected = build::orientation_3d(scene.local(entry.owner)?.rotation)?;
            if quat_angle_between(entry.body.orientation, expected) > SCENE_ROTATION_TOLERANCE {
                return Err("saved body orientation differs from the scene transform".into());
            }
        }
        let spheres = self.spheres.iter().map(|s| (s.owner, s.body.center));
        for (owner, center) in spheres {
            body_checkpoint::check_position(scene, owner, center)?;
        }
        for group in &self.groups {
            // Before the first step, the scene holds the authored origin.
            // Projection through offset addition and subtraction can round it.
            let origin = scene.local_translation_f64(group.owner)?.to_array();
            if group
                .body_indices
                .iter()
                .zip(&group.offsets)
                .all(|(&i, offset)| {
                    self.bodies[i].body.center
                        == std::array::from_fn(|axis| origin[axis] + offset[axis])
                })
            {
                continue;
            }
            let (center, _, _) = group.state(|i| self.bodies[i].body);
            body_checkpoint::check_position(scene, group.owner, center)?;
        }
        Ok(())
    }

    /// Current centre, velocity and sleeping state for a dynamic body.
    #[must_use]
    pub fn body_state(&self, owner: NodeId) -> Option<([f64; 3], [f64; 3], bool)> {
        self.bodies
            .iter()
            .find(|body| body.owner == owner)
            .map(|body| (body.body.center, body.body.velocity, body.body.sleeping))
    }

    /// Authored origin, mean velocity and sleeping state for a dynamic composite.
    #[must_use]
    pub fn composite_state(&self, owner: NodeId) -> Option<([f64; 3], [f64; 3], bool)> {
        let group = self.groups.iter().find(|group| group.owner == owner)?;
        Some(group.state(|i| self.bodies[i].body))
    }

    /// Current centre, velocity and sleeping state for a dynamic capsule.
    #[must_use]
    pub fn capsule_state(&self, owner: NodeId) -> Option<([f64; 3], [f64; 3], bool)> {
        self.capsules
            .iter()
            .find(|capsule| capsule.owner == owner)
            .map(|capsule| {
                (
                    capsule.body.center,
                    capsule.body.velocity,
                    capsule.body.sleeping,
                )
            })
    }

    /// Current centre, velocity and sleeping state for a dynamic sphere.
    #[must_use]
    pub fn sphere_state(&self, owner: NodeId) -> Option<([f64; 3], [f64; 3], bool)> {
        self.spheres
            .iter()
            .find(|sphere| sphere.owner == owner)
            .map(|sphere| {
                (
                    sphere.body.center,
                    sphere.body.velocity,
                    sphere.body.sleeping,
                )
            })
    }

    /// Copies authored/edited root translations into the solver before a step
    /// and re-reads each box's and capsule's authored rotation as its
    /// orientation (and a capsule's symmetry axis from that rotation) while
    /// keeping its angular velocity. Sphere angular state is owned by the
    /// solver and is not read from the scene here; use the angular commands to
    /// change it.
    /// # Errors
    /// Rejects a scene-generation mismatch, missing owners or non-finite transforms.
    pub fn sync_from_scene(&mut self, scene: &SceneGraph) -> Result<(), GameplayError> {
        self.ensure_scene(scene)?;
        let mut centers =
            Vec::with_capacity(self.bodies.len() + self.spheres.len() + self.capsules.len());
        let mut box_orientations = Vec::with_capacity(self.single_boxes());
        for entry in &self.bodies[..self.single_boxes()] {
            centers.push(scene.local_translation_f64(entry.owner)?);
            box_orientations.push(build::orientation_3d(scene.local(entry.owner)?.rotation)?);
        }
        for group in &self.groups {
            centers.push(scene.local_translation_f64(group.owner)?);
        }
        for entry in &self.spheres {
            centers.push(scene.local_translation_f64(entry.owner)?);
        }
        let mut capsule_orientations = Vec::with_capacity(self.capsules.len());
        for entry in &self.capsules {
            centers.push(scene.local_translation_f64(entry.owner)?);
            capsule_orientations.push(build::orientation_3d(scene.local(entry.owner)?.rotation)?);
        }
        let singles = self.single_boxes();
        let mut positions = centers.into_iter();
        for ((entry, pos), orientation) in self.bodies[..singles]
            .iter_mut()
            .zip(positions.by_ref())
            .zip(box_orientations)
        {
            entry.body.center = pos.to_array();
            entry.body.orientation = orientation;
        }
        for (group, pos) in self.groups.iter().zip(positions.by_ref()) {
            for (&i, &offset) in group.body_indices.iter().zip(&group.offsets) {
                self.bodies[i].body.center = (pos + glam::DVec3::from_array(offset)).to_array();
            }
        }
        for (entry, pos) in self.spheres.iter_mut().zip(positions.by_ref()) {
            entry.body.center = pos.to_array();
        }
        for ((entry, pos), orientation) in self
            .capsules
            .iter_mut()
            .zip(positions)
            .zip(capsule_orientations)
        {
            entry.body.center = pos.to_array();
            entry.body.orientation = orientation;
            entry.body.axis = build::capsule_axis(orientation);
        }
        Ok(())
    }

    fn single_boxes(&self) -> usize {
        self.groups
            .first()
            .map_or(self.bodies.len(), |g| g.body_indices[0])
    }

    pub(super) fn owners(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.bodies[..self.single_boxes()]
            .iter()
            .map(|entry| entry.owner)
            .chain(self.groups.iter().map(|entry| entry.owner))
            .chain(self.spheres.iter().map(|entry| entry.owner))
            .chain(self.capsules.iter().map(|entry| entry.owner))
    }

    /// Advances the solver and writes accepted centres back to the scene.
    /// # Errors
    /// Rejects scene-generation mismatch, invalid timestep/iterations and scene edits.
    pub fn step(
        &mut self,
        scene: &mut SceneGraph,
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
    ) -> Result<(), GameplayError> {
        self.step_with_platform(scene, gravity, dt, iterations, None)
    }

    pub(super) fn step_with_platform(
        &mut self,
        scene: &mut SceneGraph,
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
        platform: Option<&crate::PlatformMotion>,
    ) -> Result<(), GameplayError> {
        self.ensure_scene(scene)?;
        if self.use_oriented_step() {
            return self.step_oriented(scene, gravity, dt, iterations);
        }
        self.step_legacy(scene, gravity, dt, iterations, platform)
    }

    /// Runs the legacy mixed solver: boxes as axis-aligned bodies (conservative
    /// world AABB when rotated), spheres with angular state, vertical capsules
    /// (conservative vertical bounding capsule when tilted), rigid composites,
    /// static triangles and joints. Box/capsule orientation and angular velocity
    /// are preserved but not integrated in this path.
    fn step_legacy(
        &mut self,
        scene: &mut SceneGraph,
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
        platform: Option<&crate::PlatformMotion>,
    ) -> Result<(), GameplayError> {
        let mut bodies: Vec<Body3D> = self
            .bodies
            .iter()
            .map(|entry| build::legacy_box(&entry.body))
            .collect();
        let mut spheres: Vec<_> = self.spheres.iter().map(|entry| entry.body).collect();
        let mut capsules: Vec<_> = self
            .capsules
            .iter()
            .map(|entry| build::legacy_capsule(&entry.body))
            .collect();
        let statics: Vec<StaticBox3D> = self.statics.iter().map(build::legacy_static).collect();
        let capsule_statics: Vec<PhysicsStaticCapsule3D> = self
            .capsule_statics
            .iter()
            .map(build::legacy_static_capsule)
            .collect();
        let compounds: Vec<_> = self
            .groups
            .iter()
            .map(|group| linear_3d::Compound {
                parts: &group.body_indices,
                offsets: &group.offsets,
            })
            .collect();
        let links = self.links(scene, platform)?;
        linear_3d::step_with_links(
            linear_3d::Bodies {
                boxes: &mut bodies,
                spheres: &mut spheres,
                capsules: &mut capsules,
                compounds: &compounds,
            },
            linear_3d::Statics {
                boxes: &statics,
                spheres: &self.sphere_statics,
                capsules: &capsule_statics,
                triangles: &self.triangles,
            },
            gravity,
            dt,
            iterations,
            &links,
        )
        .map_err(|e| e.to_string())?;
        self.publish_legacy(scene, bodies, spheres, capsules)
    }

    fn publish_legacy(
        &mut self,
        scene: &mut SceneGraph,
        bodies: Vec<Body3D>,
        spheres: Vec<SphereBody3D>,
        capsules: Vec<CapsuleBody3D>,
    ) -> Result<(), GameplayError> {
        let mut edits = crate::body_ownership::BodyEdits::default();
        let mut stage =
            |owner, center: [f64; 3], velocity: [f64; 3]| -> Result<(), GameplayError> {
                if !vec3_f32(velocity).is_finite() {
                    return Err("3D body motion overflow".into());
                }
                edits.stage(scene, owner, glam::DVec3::from_array(center))
            };
        // Resolve every sphere orientation before mutating the scene so an
        // invalid quaternion cannot leave a partially published tick.
        let rotations = self
            .spheres
            .iter()
            .zip(&spheres)
            .map(|(entry, body)| {
                let target = body_rotation(body.orientation)?;
                let local = scene.local(entry.owner)?;
                Ok((!same_body_rotation(body.orientation, local.rotation)).then_some(target))
            })
            .collect::<Result<Vec<_>, GameplayError>>()?;
        // The builder appends each compound's parts after the individual boxes.
        let singles = self.single_boxes();
        for (entry, b) in self.bodies.iter().zip(&bodies[..singles]) {
            stage(entry.owner, b.center, b.velocity)?;
        }
        for group in &self.groups {
            let (center, velocity, _) = group.legacy_state(|i| bodies[i]);
            stage(group.owner, center, velocity)?;
        }
        for (entry, b) in self.spheres.iter().zip(&spheres) {
            stage(entry.owner, b.center, b.velocity)?;
        }
        for (entry, b) in self.capsules.iter().zip(&capsules) {
            stage(entry.owner, b.center, b.velocity)?;
        }
        edits.apply(scene)?;
        let mut rotation_edits = Vec::new();
        for (entry, target) in self.spheres.iter().zip(rotations) {
            let Some(target) = target else {
                continue;
            };
            let mut local = scene.local(entry.owner)?;
            local.rotation = target;
            let precise = scene
                .precise_translation_bits(entry.owner)?
                .map(|bits| glam::DVec3::from_array(bits.map(f64::from_bits)));
            rotation_edits.push((entry.owner, local, precise));
        }
        if !rotation_edits.is_empty() {
            scene.set_locals_with_precise_translations(&rotation_edits)?;
        }
        self.bindings.published(scene)?;
        for (entry, b) in self.bodies.iter_mut().zip(bodies) {
            // Legacy boxes are translation-only: keep the stored orientation
            // and angular velocity (identity/zero on the historical path).
            entry.body.center = b.center;
            entry.body.velocity = b.velocity;
            entry.body.mass = b.mass;
            entry.body.friction = b.friction;
            entry.body.restitution = b.restitution;
            entry.body.sleeping = b.sleeping;
        }
        for (entry, b) in self.spheres.iter_mut().zip(spheres) {
            entry.body = b;
        }
        for (entry, b) in self.capsules.iter_mut().zip(capsules) {
            // Legacy capsules are translation-only: keep orientation, axis and
            // angular velocity (identity/zero on the historical path).
            entry.body.center = b.center;
            entry.body.velocity = b.velocity;
            entry.body.mass = b.mass;
            entry.body.friction = b.friction;
            entry.body.restitution = b.restitution;
            entry.body.sleeping = b.sleeping;
        }
        Ok(())
    }

    fn ensure_scene(&self, scene: &SceneGraph) -> Result<(), GameplayError> {
        if self.scene != scene.identity() {
            return Err("3D physics belongs to a different scene".into());
        }
        Ok(())
    }
}

impl CompositeGroup {
    fn validate_parts(&self, bodies: &[ObbBody3D]) -> Result<(), GameplayError> {
        let first = bodies[self.body_indices[0]];
        let (origin, _, _) = self.state(|i| bodies[i]);
        for (&index, offset) in self.body_indices.iter().zip(&self.offsets) {
            let b = bodies[index];
            if b.velocity != first.velocity
                || b.sleeping != first.sleeping
                || b.mass != first.mass
                || b.friction != first.friction
                || b.restitution != first.restitution
            {
                return Err("inconsistent rigid compound state".into());
            }
            if b.orientation != QUAT_IDENTITY || b.angular_velocity != [0.0; 3] {
                return Err("unsupported rigid compound rotation".into());
            }
            for i in 0..3 {
                let scale = origin[i]
                    .abs()
                    .max(offset[i].abs())
                    .max(b.center[i].abs())
                    .max(1.);
                let roundoff = f64::EPSILON * scale * (self.body_indices.len() + 4) as f64;
                if (origin[i] + offset[i] - b.center[i]).abs() > roundoff {
                    return Err("rigid compound shape changed in checkpoint".into());
                }
            }
        }
        Ok(())
    }

    /// Project each member back to the authored root before averaging.
    /// The arithmetic mean of the child centres is not the root of an
    /// asymmetric compound.
    fn state(&self, at: impl Fn(usize) -> ObbBody3D) -> ([f64; 3], [f64; 3], bool) {
        self.aggregate(|index| {
            let body = at(index);
            (body.center, body.velocity, body.sleeping)
        })
    }

    /// Oriented-agnostic aggregate used by the legacy solver's box view.
    fn legacy_state(&self, at: impl Fn(usize) -> Body3D) -> ([f64; 3], [f64; 3], bool) {
        self.aggregate(|index| {
            let body = at(index);
            (body.center, body.velocity, body.sleeping)
        })
    }

    fn aggregate(
        &self,
        at: impl Fn(usize) -> ([f64; 3], [f64; 3], bool),
    ) -> ([f64; 3], [f64; 3], bool) {
        let mut center = [0.; 3];
        let mut velocity = [0.; 3];
        let mut sleeping = true;
        for (&index, offset) in self.body_indices.iter().zip(&self.offsets) {
            let (body_center, body_velocity, body_sleeping) = at(index);
            for axis in 0..3 {
                center[axis] += body_center[axis] - offset[axis];
                velocity[axis] += body_velocity[axis];
            }
            sleeping &= body_sleeping;
        }
        let count = self.body_indices.len() as f64;
        (
            center.map(|c| c / count),
            velocity.map(|v| v / count),
            sleeping,
        )
    }
}

fn vec3_f32(value: [f64; 3]) -> Vec3 {
    Vec3::new(value[0] as f32, value[1] as f32, value[2] as f32)
}

/// Converts a solver orientation to the scene rotation, rejecting non-finite
/// or zero quaternions after the f32 cast.
fn body_rotation(orientation: [f64; 4]) -> Result<Quat, GameplayError> {
    let raw = Quat::from_xyzw(
        orientation[0] as f32,
        orientation[1] as f32,
        orientation[2] as f32,
        orientation[3] as f32,
    );
    if !raw.is_finite() || raw.length_squared() == 0.0 {
        return Err("invalid 3D body orientation".into());
    }
    Ok(raw.normalize())
}

/// f32 scene rotations cannot represent every f64 orientation bit. Treat a
/// difference below the published precision as unchanged so a resting body
/// does not rewrite its scene node every tick.
fn same_body_rotation(orientation: [f64; 4], local: Quat) -> bool {
    // Normalize the scene quaternion in f64: an authored f32 rotation whose
    // squared length is not exactly one must still compare equal to its
    // normalized solver orientation, or a resting body would rewrite its
    // rotation bits. The dot product is taken in f64 because the f32 length can
    // differ from one by an ULP, which would otherwise mask a real rotation.
    let (x, y, z, w) = (
        f64::from(local.x),
        f64::from(local.y),
        f64::from(local.z),
        f64::from(local.w),
    );
    let length = (x * x + y * y + z * z + w * w).sqrt();
    if !length.is_finite() || length <= 0.0 {
        return false;
    }
    let dot = (orientation[0] * x + orientation[1] * y + orientation[2] * z + orientation[3] * w)
        / length;
    (1.0 - dot.abs()).abs() <= 1e-12
}

/// Builds a root transform for an axis-aligned 3D body centre.
#[must_use]
pub fn body_transform_3d(center: [f32; 3]) -> voxy_scene::Transform {
    voxy_scene::Transform {
        translation: Vec3::from_array(center),
        ..voxy_scene::Transform::default()
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod capsule_tests;

#[cfg(test)]
mod oriented_tests;

#[cfg(test)]
mod overlap_tests;

#[cfg(test)]
mod swept;
