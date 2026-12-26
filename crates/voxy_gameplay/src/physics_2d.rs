//! Scene binding for the bounded oriented 2D rigid-body solver.
//!
//! A body is a root node; its local translation is the box centre, its X/Y scale
//! multiplies the configured size and its Z rotation is the box orientation in
//! radians (counter-clockwise). Only root nodes and rotations about Z are
//! accepted. Inactive nodes are excluded at build time; rebuild after changing
//! activity or topology.
//!
//! Solver orientation and angular velocity are published back to root
//! rotations after each step, preserving the authored f32 rotation when a body
//! does not rotate and the precise f64 translation class of subpixel roots.
//!
//! Queries (`raycast`, `overlap_box`, `overlap_circle`, `sweep_box`,
//! `sweep_circle`) test the same static/dynamic box family and support oriented
//! colliders: raycast uses ray/OBB slabs, overlap queries use exact AABB/OBB and
//! circle/OBB distances, box sweeps use swept SAT against the oriented target
//! (SAT face normals, not radial corner normals) and circle sweeps use a
//! local-frame rounded-box sweep. Query shapes remain axis-aligned boxes or
//! circles; 2D has no circle colliders. Axis-aligned targets (`angle == 0`) use
//! the original AABB paths and tolerance bands unchanged.
//!
//! Pose-sampled triggers live in the `triggers` submodule: [`BoxTrigger2D`] is
//! an oriented rectangle using the same root, scale and Z-rotation
//! conventions, and [`Scene2dTriggerTracker`] reports enter/exit transitions
//! against active dynamic [`RigidBody2D`] bodies only.
use crate::{GameplayError, body_checkpoint};
use glam::{Quat, Vec3};
use physics::oriented_2d::{angle_difference, wrap_angle};
use physics::rigid_2d::{Body2D, StaticBox2D, step_bodies_2d_ccd};
use serde::{Deserialize, Serialize};
use voxy_scene::{NodeId, ObjectId, SceneGraph};

const MAX_2D_BODIES: usize = physics::rigid_2d::MAX_BODIES_2D;
/// Tolerance for matching a body angle to the published f32 scene rotation.
const SCENE_ANGLE_TOLERANCE: f64 = 1e-5;
/// Smallest orientation change worth publishing to the f32 scene rotation.
const ANGLE_PUBLISH_TOLERANCE: f64 = 1e-9;

mod queries;
pub use queries::{Cast2dHit, Overlap2dHit, Ray2dTarget, Raycast2dHit};
mod triggers;
pub use triggers::{
    BoxTrigger2D, MAX_TRIGGER_PAIRS_2D, MAX_TRIGGERS_2D, Scene2dTriggerCheckpoint,
    Scene2dTriggerTracker, validate_box_triggers_2d,
};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RigidBody2D {
    pub size: [f32; 2],
    pub mass: f32,
    pub restitution: f32,
    pub friction: f32,
}

impl RigidBody2D {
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
pub struct StaticBody2D {
    pub size: [f32; 2],
    #[serde(default)]
    pub restitution: f32,
    #[serde(default)]
    pub friction: f32,
}

impl StaticBody2D {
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

#[derive(Debug)]
struct SceneBody {
    owner: NodeId,
    body: Body2D,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene2dBodyCheckpoint {
    pub owner: ObjectId,
    pub velocity: [f32; 2],
    #[serde(default)]
    pub sleeping: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene2dPhysicsCheckpoint {
    version: u32,
    bodies: Vec<body_checkpoint::Record<2>>,
    /// Exact f64 orientation and angular velocity for version 3 checkpoints.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    angular: Vec<Scene2dAngularCheckpoint>,
}

/// Exact f64 angular state for one version 3 dynamic 2D body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Scene2dAngularCheckpoint {
    owner: ObjectId,
    /// `f64::to_bits` of the orientation angle in radians.
    angle: u64,
    /// `f64::to_bits` of the angular velocity in radians per second.
    angular_velocity: u64,
}

fn record_owner(record: &body_checkpoint::Record<2>) -> &ObjectId {
    match record {
        body_checkpoint::SavedBody::Exact { owner, .. }
        | body_checkpoint::SavedBody::Legacy { owner, .. } => owner,
    }
}

/// Owned 2D bodies sampled from one scene generation.
#[derive(Debug)]
pub struct Scene2dPhysics {
    bodies: Vec<SceneBody>,
    statics: Vec<StaticBox2D>,
    static_owners: Vec<NodeId>,
    scene: voxy_scene::SceneId,
    bindings: crate::body_bindings::Bindings,
}

impl Scene2dPhysics {
    /// Samples active root bodies and static boxes, reading each root's Z
    /// rotation as its initial orientation. Rebuild after changing the scene
    /// topology, activity or authored body sizes/rotations.
    /// # Errors
    /// Rejects malformed descriptors, non-root or non-planar rotated nodes,
    /// capacity overflow and non-finite transforms.
    pub fn build(scene: &SceneGraph, max_bodies: usize) -> Result<Self, GameplayError> {
        crate::body_ownership::validate(scene)?;
        let mut bodies = Vec::new();
        let mut statics = Vec::new();
        let mut static_owners = Vec::new();
        for (owner, body) in scene.components::<RigidBody2D>() {
            if !body.valid() {
                return Err("invalid game.rigid-body-2d.v1 descriptor".into());
            }
            if !scene.active_in_hierarchy(owner)? {
                continue;
            }
            if bodies.len() + statics.len() >= max_bodies.min(MAX_2D_BODIES) {
                return Err("2D physics capacity exceeded".into());
            }
            let local = scene.local(owner)?;
            let (center, half_extents, angle) = body_geometry(scene, owner, local, body.size)?;
            let body = Body2D::new_oriented(
                center,
                half_extents,
                angle,
                f64::from(body.mass),
                f64::from(body.restitution),
                f64::from(body.friction),
            )
            .map_err(|error| error.to_string())?;
            bodies.push(SceneBody { owner, body });
        }
        for (owner, body) in scene.components::<StaticBody2D>() {
            if !body.valid() {
                return Err("invalid game.static-body-2d.v1 descriptor".into());
            }
            if !scene.active_in_hierarchy(owner)? {
                continue;
            }
            if bodies.len() + statics.len() >= max_bodies.min(MAX_2D_BODIES) {
                return Err("2D physics capacity exceeded".into());
            }
            let local = scene.local(owner)?;
            let (center, half_extents, angle) = body_geometry(scene, owner, local, body.size)?;
            statics.push(
                StaticBox2D::new_oriented(
                    center,
                    half_extents,
                    angle,
                    f64::from(body.restitution),
                    f64::from(body.friction),
                )
                .map_err(|error| error.to_string())?,
            );
            static_owners.push(owner);
        }
        Ok(Self {
            bodies,
            statics,
            static_owners,
            scene: scene.identity(),
            bindings: crate::body_bindings::Bindings::planar(scene, max_bodies)?,
        })
    }

    #[must_use]
    pub fn body_count(&self) -> usize {
        self.bodies.len()
    }

    #[must_use]
    pub fn static_count(&self) -> usize {
        self.statics.len()
    }

    pub(super) fn prepare_rebind(
        &mut self,
        scene: &SceneGraph,
    ) -> Result<Option<Self>, GameplayError> {
        self.ensure_scene(scene)?;
        if !self.bindings.stale(scene)? {
            return Ok(None);
        }
        let mut next = Self::build(scene, self.bindings.limit)?;
        next.bindings.carry(
            &self.bindings,
            self.bodies.iter().map(|entry| (entry.owner, entry.body)),
            next.bodies
                .iter_mut()
                .map(|entry| (entry.owner, &mut entry.body)),
        );
        Ok(Some(next))
    }

    /// Preserve exact centres, velocities, orientation, angular velocity,
    /// sleep, mass and material by owner. Version 3 stores f64 angular state;
    /// empty savings keep the historical version 1 encoding.
    /// # Errors
    /// Rejects unidentifiable bodies, duplicate identities and invalid solver
    /// state.
    pub fn checkpoint(
        &self,
        identify: impl Fn(NodeId) -> Option<ObjectId>,
    ) -> Result<Scene2dPhysicsCheckpoint, GameplayError> {
        let version = if self.bodies.is_empty() { 1 } else { 3 };
        let bodies = body_checkpoint::capture(
            version,
            self.bodies.iter().map(|b| (b.owner, b.body)),
            &identify,
        )?;
        if bodies.is_empty() {
            return Ok(Scene2dPhysicsCheckpoint {
                version: 1,
                bodies,
                angular: Vec::new(),
            });
        }
        let mut angular_by_owner = std::collections::BTreeMap::new();
        for entry in &self.bodies {
            let owner = identify(entry.owner).ok_or("unidentified physics body")?;
            if angular_by_owner
                .insert(owner, (entry.body.angle, entry.body.angular_velocity))
                .is_some()
            {
                return Err("duplicate rigid body identity".into());
            }
        }
        let mut angular = Vec::with_capacity(bodies.len());
        for record in &bodies {
            let owner = record_owner(record).clone();
            let (angle, angular_velocity) = angular_by_owner
                .remove(&owner)
                .ok_or("missing 2D angular state")?;
            angular.push(Scene2dAngularCheckpoint {
                owner,
                angle: angle.to_bits(),
                angular_velocity: angular_velocity.to_bits(),
            });
        }
        if !angular_by_owner.is_empty() {
            return Err("duplicate rigid body identity".into());
        }
        Ok(Scene2dPhysicsCheckpoint {
            version: 3,
            bodies,
            angular,
        })
    }

    /// Stage all owners before committing. Legacy v1 saves use the rebuilt
    /// scene positions and their stored f32 velocity and sleeping state; legacy
    /// v1/v2 saves have no angular records, so they keep the solver's current
    /// orientation (identity/initial scene rotation for a freshly built solver)
    /// and zero angular velocity for new bodies. Version 3 restores exact f64
    /// angle and angular velocity.
    /// # Errors
    /// Rejects invalid versions, values, identities, angular layouts and shape
    /// counts without changing any body.
    pub fn restore(
        &mut self,
        checkpoint: &Scene2dPhysicsCheckpoint,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
    ) -> Result<(), GameplayError> {
        if !matches!(checkpoint.version, 1..=3) {
            return Err("unsupported rigid body checkpoint version".into());
        }
        // body_checkpoint stores exact linear state from version 2 on; the 2D
        // angular state is carried separately in `angular`.
        let body_version = if checkpoint.version >= 2 { 2 } else { 1 };
        let mut bodies = body_checkpoint::prepare(
            body_version,
            &checkpoint.bodies,
            self.bodies.iter().map(|b| (b.owner, b.body)),
            &resolve,
        )?;
        if checkpoint.version == 3 {
            if checkpoint.angular.len() != checkpoint.bodies.len() {
                return Err("rigid body checkpoint layout mismatch".into());
            }
            let mut angular_by_node = std::collections::BTreeMap::new();
            for record in &checkpoint.angular {
                let angle = f64::from_bits(record.angle);
                let angular_velocity = f64::from_bits(record.angular_velocity);
                if !angle.is_finite()
                    || !angular_velocity.is_finite()
                    || !(angle as f32).is_finite()
                    || !(angular_velocity as f32).is_finite()
                {
                    return Err("invalid rigid body checkpoint state".into());
                }
                let node = resolve(&record.owner).ok_or("unresolved physics owner")?;
                if angular_by_node
                    .insert(node, (angle, angular_velocity))
                    .is_some()
                {
                    return Err("rigid body checkpoint layout mismatch".into());
                }
            }
            let nodes: Vec<NodeId> = self.bodies.iter().map(|entry| entry.owner).collect();
            let mut seen = std::collections::BTreeSet::new();
            for record in &checkpoint.bodies {
                let owner = record_owner(record);
                let node = resolve(owner).ok_or("unresolved physics owner")?;
                let Some(&(angle, angular_velocity)) = angular_by_node.get(&node) else {
                    return Err("rigid body checkpoint layout mismatch".into());
                };
                if !seen.insert(node) {
                    return Err("rigid body checkpoint layout mismatch".into());
                }
                let index = nodes
                    .iter()
                    .position(|&candidate| candidate == node)
                    .ok_or("missing or duplicate physics owner")?;
                bodies[index].angle = angle;
                bodies[index].angular_velocity = angular_velocity;
            }
            if seen.len() != nodes.len() || angular_by_node.len() != seen.len() {
                return Err("rigid body checkpoint layout mismatch".into());
            }
        } else if !checkpoint.angular.is_empty() {
            return Err("rigid body checkpoint layout mismatch".into());
        }
        if bodies.iter().any(|body| !body.valid()) {
            return Err("invalid rigid body checkpoint state".into());
        }
        for (target, body) in self.bodies.iter_mut().zip(bodies) {
            target.body = body;
        }
        Ok(())
    }

    /// Verify both participants of a scene save after staging solver state.
    /// Standalone solver rollback may legitimately precede a scene rewind.
    /// # Errors
    /// Rejects a missing owner, foreign scene, different published centre or
    /// an orientation that does not match the published scene rotation.
    pub fn validate_scene_positions(&self, scene: &SceneGraph) -> Result<(), GameplayError> {
        self.ensure_scene(scene)?;
        for entry in &self.bodies {
            body_checkpoint::check_position(scene, entry.owner, entry.body.center)?;
            let scene_angle = rotation_2d(scene.local(entry.owner)?.rotation)?;
            if angle_difference(entry.body.angle, scene_angle) > SCENE_ANGLE_TOLERANCE {
                return Err("saved body orientation differs from the scene transform".into());
            }
        }
        Ok(())
    }

    /// Current centre and velocity for a dynamic body.
    #[must_use]
    pub fn body_state(&self, owner: NodeId) -> Option<([f64; 2], [f64; 2])> {
        self.bodies
            .iter()
            .find(|body| body.owner == owner)
            .map(|body| (body.body.center, body.body.velocity))
    }

    /// Sets a dynamic body's linear velocity and wakes it.
    /// # Errors
    /// Rejects nonfinite velocity components.
    pub fn set_linear_velocity(
        &mut self,
        owner: NodeId,
        velocity: [f64; 2],
    ) -> Result<bool, GameplayError> {
        if !velocity.iter().all(|value| value.is_finite()) {
            return Err("invalid 2D body velocity".into());
        }
        let Some(body) = self.bodies.iter_mut().find(|body| body.owner == owner) else {
            return Ok(false);
        };
        body.body.velocity = velocity;
        body.body.sleeping = false;
        Ok(true)
    }

    /// Updates a dynamic body material. Returns `false` for unknown owners.
    /// # Errors
    /// Rejects nonfinite/negative friction or restitution outside `[0, 1]`.
    pub fn set_material(
        &mut self,
        owner: NodeId,
        friction: f64,
        restitution: f64,
    ) -> Result<bool, GameplayError> {
        if !friction.is_finite() || friction < 0.0 {
            return Err("invalid 2D body friction".into());
        }
        if !restitution.is_finite() || !(0.0..=1.0).contains(&restitution) {
            return Err("invalid 2D body restitution".into());
        }
        let Some(body) = self.bodies.iter_mut().find(|body| body.owner == owner) else {
            return Ok(false);
        };
        body.body.friction = friction;
        body.body.restitution = restitution;
        Ok(true)
    }

    /// Updates a dynamic body mass. Returns `false` for unknown owners.
    /// # Errors
    /// Rejects nonfinite/nonpositive mass.
    pub fn set_mass(&mut self, owner: NodeId, mass: f64) -> Result<bool, GameplayError> {
        if !mass.is_finite() || mass <= 0.0 || !mass.recip().is_finite() {
            return Err("invalid 2D body mass".into());
        }
        let Some(body) = self.bodies.iter_mut().find(|body| body.owner == owner) else {
            return Ok(false);
        };
        body.body.mass = mass;
        Ok(true)
    }

    /// Sleeping state of a dynamic body.
    #[must_use]
    pub fn is_sleeping(&self, owner: NodeId) -> Option<bool> {
        self.bodies
            .iter()
            .find(|body| body.owner == owner)
            .map(|body| body.body.sleeping)
    }

    /// Forces a dynamic body awake or asleep. Returns `false` for unknown owners.
    pub fn set_sleeping(&mut self, owner: NodeId, sleeping: bool) -> bool {
        let Some(body) = self.bodies.iter_mut().find(|body| body.owner == owner) else {
            return false;
        };
        body.body.sleeping = sleeping;
        true
    }

    /// Teleports a dynamic body to `center`, waking it. Returns `false` for
    /// unknown owners.
    /// # Errors
    /// Rejects nonfinite centers.
    pub fn set_translation(
        &mut self,
        owner: NodeId,
        center: [f64; 2],
    ) -> Result<bool, GameplayError> {
        if !center.iter().all(|value| value.is_finite()) {
            return Err("invalid 2D body translation".into());
        }
        let Some(body) = self.bodies.iter_mut().find(|body| body.owner == owner) else {
            return Ok(false);
        };
        body.body.center = center;
        body.body.sleeping = false;
        Ok(true)
    }

    /// Adds a linear impulse to a dynamic body and wakes it.
    /// # Errors
    /// Rejects nonfinite impulse components.
    pub fn apply_impulse(
        &mut self,
        owner: NodeId,
        impulse: [f64; 2],
    ) -> Result<bool, GameplayError> {
        if !impulse.iter().all(|value| value.is_finite()) {
            return Err("invalid 2D body impulse".into());
        }
        let Some(body) = self.bodies.iter_mut().find(|body| body.owner == owner) else {
            return Ok(false);
        };
        let next = std::array::from_fn(|i| body.body.velocity[i] + impulse[i] / body.body.mass);
        if !next.iter().all(|v| v.is_finite()) {
            return Err("2D body impulse overflow".into());
        }
        body.body.velocity = next;
        body.body.sleeping = false;
        Ok(true)
    }

    /// Current angular velocity (radians per second) and orientation angle
    /// (radians) for a dynamic 2D body. Returns `None` for unknown owners and
    /// static bodies (only dynamic bodies have angular state).
    #[must_use]
    pub fn angular_state(&self, owner: NodeId) -> Option<(f64, f64)> {
        self.bodies
            .iter()
            .find(|body| body.owner == owner)
            .map(|body| (body.body.angular_velocity, body.body.angle))
    }

    /// Sets a dynamic body's angular velocity (radians per second) and wakes
    /// it. Returns `Ok(false)` for unknown owners and static bodies.
    /// # Errors
    /// Rejects non-finite angular velocity.
    pub fn set_angular_velocity(
        &mut self,
        owner: NodeId,
        angular_velocity: f64,
    ) -> Result<bool, GameplayError> {
        if !angular_velocity.is_finite() {
            return Err("invalid 2D body angular velocity".into());
        }
        let Some(body) = self.bodies.iter_mut().find(|body| body.owner == owner) else {
            return Ok(false);
        };
        body.body
            .set_angular_velocity(angular_velocity)
            .map_err(|error| error.to_string())?;
        Ok(true)
    }

    /// Adds an angular impulse (kg m^2/s) about the centre of a dynamic 2D
    /// body (`delta omega = impulse / inertia`) and wakes it. Returns
    /// `Ok(false)` for unknown owners and static bodies.
    /// # Errors
    /// Rejects non-finite impulses or unrepresentable resulting state.
    pub fn apply_angular_impulse(
        &mut self,
        owner: NodeId,
        impulse: f64,
    ) -> Result<bool, GameplayError> {
        if !impulse.is_finite() {
            return Err("invalid 2D body angular impulse".into());
        }
        let Some(body) = self.bodies.iter_mut().find(|body| body.owner == owner) else {
            return Ok(false);
        };
        body.body
            .apply_angular_impulse(impulse)
            .map_err(|error| error.to_string())?;
        Ok(true)
    }

    /// Applies a constant torque (N m) to a dynamic 2D body for `dt` seconds as
    /// one angular impulse (`delta omega = inertia^-1 * torque * dt`), waking
    /// it. The orientation advances on the next tick. Returns `Ok(false)` for
    /// unknown owners and static bodies.
    /// # Errors
    /// Rejects non-finite torque, non-positive/non-finite `dt` and
    /// unrepresentable impulse magnitudes.
    pub fn apply_torque(
        &mut self,
        owner: NodeId,
        torque: f64,
        dt: f64,
    ) -> Result<bool, GameplayError> {
        if !torque.is_finite() || !dt.is_finite() || dt <= 0.0 || !(torque * dt).is_finite() {
            return Err("invalid 2D body torque or duration".into());
        }
        let Some(body) = self.bodies.iter_mut().find(|body| body.owner == owner) else {
            return Ok(false);
        };
        body.body
            .apply_torque(torque, dt)
            .map_err(|error| error.to_string())?;
        Ok(true)
    }

    /// Sets a dynamic body's orientation angle (radians, wrapped into
    /// `(-pi, pi]`) and wakes it. Returns `Ok(false)` for unknown owners and
    /// static bodies.
    /// # Errors
    /// Rejects a non-finite angle.
    pub fn set_orientation(&mut self, owner: NodeId, angle: f64) -> Result<bool, GameplayError> {
        if !angle.is_finite() {
            return Err("invalid 2D body orientation".into());
        }
        let Some(body) = self.bodies.iter_mut().find(|body| body.owner == owner) else {
            return Ok(false);
        };
        body.body
            .set_angle(angle)
            .map_err(|error| error.to_string())?;
        Ok(true)
    }

    /// Alias of [`Scene2dPhysics::set_orientation`] using the angle field name.
    /// # Errors
    /// Rejects a non-finite angle.
    pub fn set_angle(&mut self, owner: NodeId, angle: f64) -> Result<bool, GameplayError> {
        self.set_orientation(owner, angle)
    }

    /// Copies authored/edited root translations and orientations into the
    /// solver before a step.
    /// # Errors
    /// Rejects a scene-generation mismatch, missing owners, non-planar
    /// rotations or non-finite transforms.
    pub fn sync_from_scene(&mut self, scene: &SceneGraph) -> Result<(), GameplayError> {
        self.ensure_scene(scene)?;
        let mut poses = Vec::with_capacity(self.bodies.len());
        for body in &self.bodies {
            let local = scene.local(body.owner)?;
            poses.push((
                scene
                    .local_translation_f64(body.owner)?
                    .truncate()
                    .to_array(),
                rotation_2d(local.rotation)?,
            ));
        }
        for (body, (center, angle)) in self.bodies.iter_mut().zip(poses) {
            body.body.center = center;
            body.body.angle = angle;
        }
        Ok(())
    }

    /// Advances the solver and writes accepted centres and orientations back to
    /// the scene. A body whose angle did not change keeps the authored
    /// rotation bits untouched; a rotated body publishes its wrapped angle.
    /// # Errors
    /// Rejects scene-generation mismatch, invalid timestep/iterations, scene
    /// edits and motion that cannot be represented in f32 scene transforms.
    pub fn step(
        &mut self,
        scene: &mut SceneGraph,
        gravity: [f64; 2],
        dt: f64,
        iterations: usize,
    ) -> Result<(), GameplayError> {
        self.ensure_scene(scene)?;
        let mut bodies: Vec<Body2D> = self.bodies.iter().map(|body| body.body).collect();
        step_bodies_2d_ccd(&mut bodies, &self.statics, gravity, dt, iterations)
            .map_err(|error| error.to_string())?;
        let mut edits = crate::body_ownership::BodyEdits::default();
        for (entry, body) in self.bodies.iter().zip(&bodies) {
            let local = scene.local(entry.owner)?;
            let z = scene.local_translation_f64(entry.owner)?.z;
            if !body.velocity.iter().all(|&v| (v as f32).is_finite())
                || !(body.angle as f32).is_finite()
                || !(body.angular_velocity as f32).is_finite()
            {
                return Err("2D body motion overflow".into());
            }
            let center = glam::DVec3::new(body.center[0], body.center[1], z);
            let scene_angle = rotation_2d(local.rotation)?;
            if angle_difference(body.angle, scene_angle) > ANGLE_PUBLISH_TOLERANCE {
                edits.stage_pose(
                    scene,
                    entry.owner,
                    center,
                    crate::axis_rotation::quat(Vec3::Z, body.angle as f32),
                )?;
            } else {
                edits.stage(scene, entry.owner, center)?;
            }
        }
        edits.apply(scene)?;
        self.bindings.published(scene)?;
        for (entry, body) in self.bodies.iter_mut().zip(bodies) {
            entry.body = body;
        }
        Ok(())
    }

    pub(super) fn owners(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.bodies.iter().map(|entry| entry.owner)
    }

    fn ensure_scene(&self, scene: &SceneGraph) -> Result<(), GameplayError> {
        if self.scene != scene.identity() {
            return Err("2D physics belongs to a different scene".into());
        }
        Ok(())
    }
}

fn body_geometry(
    scene: &SceneGraph,
    owner: NodeId,
    local: voxy_scene::Transform,
    size: [f32; 2],
) -> Result<([f64; 2], [f64; 2], f64), GameplayError> {
    if scene.parent(owner)?.is_some() {
        return Err("2D physics bodies must be root nodes".into());
    }
    if !local.translation.is_finite()
        || !local.scale.is_finite()
        || local.scale.x <= 0.0
        || local.scale.y <= 0.0
    {
        return Err("invalid 2D physics transform".into());
    }
    let angle = rotation_2d(local.rotation)?;
    let center = scene.local_translation_f64(owner)?.truncate().to_array();
    let half_extents = [
        f64::from(size[0] * local.scale.x) * 0.5,
        f64::from(size[1] * local.scale.y) * 0.5,
    ];
    if !half_extents
        .iter()
        .all(|value| value.is_finite() && *value > 0.0)
    {
        return Err("invalid 2D physics extents".into());
    }
    Ok((center, half_extents, angle))
}

/// Reads a planar body's counter-clockwise Z angle from a scene rotation.
/// Non-finite quaternions and rotations with an X/Y component are rejected.
fn rotation_2d(rotation: Quat) -> Result<f64, GameplayError> {
    if !rotation.is_finite() {
        return Err("invalid 2D physics transform".into());
    }
    // q and -q describe the same rotation; normalize the sign so atan2 reads a
    // continuous angle around identity.
    let q = if rotation.w < 0.0 {
        -rotation
    } else {
        rotation
    };
    let planar_length = libm::hypotf(q.z, q.w);
    if planar_length <= 0.5 || q.x.abs() > 1e-4 || q.y.abs() > 1e-4 {
        return Err("2D physics bodies must rotate only about the Z axis".into());
    }
    Ok(wrap_angle(
        2.0 * libm::atan2(f64::from(q.z), f64::from(q.w)),
    ))
}

/// Builds a root transform for an axis-aligned 2D body centre.
#[must_use]
pub fn body_transform_2d(center: [f32; 2]) -> voxy_scene::Transform {
    voxy_scene::Transform {
        translation: Vec3::new(center[0], center[1], 0.0),
        ..voxy_scene::Transform::default()
    }
}

/// Builds a root transform for a 2D body centre and Z orientation angle in
/// radians (counter-clockwise).
#[must_use]
pub fn body_transform_2d_oriented(center: [f32; 2], angle: f32) -> voxy_scene::Transform {
    voxy_scene::Transform {
        translation: Vec3::new(center[0], center[1], 0.0),
        rotation: crate::axis_rotation::quat(Vec3::Z, angle),
        ..voxy_scene::Transform::default()
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod triggers_tests;
