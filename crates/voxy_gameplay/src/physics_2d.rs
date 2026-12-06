//! Scene binding for the bounded AABB 2D rigid-body solver.
//!
//! A body is a root node; its local translation is the box centre, its X/Y scale
//! multiplies the configured size and its rotation must be identity because the
//! solver is axis-aligned. Inactive nodes are excluded at build time; rebuild
//! after changing activity or topology.
use crate::GameplayError;
use glam::{Quat, Vec3};
use physics::rigid_2d::{Body2D, StaticBox2D, step_bodies_2d};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use voxy_scene::{NodeId, ObjectId, SceneGraph};

const MAX_2D_BODIES: usize = 4096;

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
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene2dPhysicsCheckpoint {
    version: u32,
    bodies: Vec<Scene2dBodyCheckpoint>,
}

/// Owned 2D bodies sampled from one scene generation.
#[derive(Debug)]
pub struct Scene2dPhysics {
    bodies: Vec<SceneBody>,
    statics: Vec<StaticBox2D>,
    scene: voxy_scene::SceneId,
}

impl Scene2dPhysics {
    /// Samples active root bodies and static boxes. Rebuild after changing the
    /// scene topology, activity or authored body sizes.
    /// # Errors
    /// Rejects malformed descriptors, non-root/rotated nodes, capacity overflow
    /// and non-finite transforms.
    pub fn build(scene: &SceneGraph, max_bodies: usize) -> Result<Self, GameplayError> {
        let mut bodies = Vec::new();
        let mut statics = Vec::new();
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
            let (center, half_extents) = body_geometry(scene, owner, local, body.size)?;
            let body = Body2D::new(
                center,
                half_extents,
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
            let (center, half_extents) = body_geometry(scene, owner, local, body.size)?;
            statics.push(
                StaticBox2D::new(
                    center,
                    half_extents,
                    f64::from(body.restitution),
                    f64::from(body.friction),
                )
                .map_err(|error| error.to_string())?,
            );
        }
        Ok(Self {
            bodies,
            statics,
            scene: scene.identity(),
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

    /// Captures velocities by durable owner identity. Centres live in the scene
    /// checkpoint; this participant only restores solver state that the graph
    /// cannot represent.
    /// # Errors
    /// Rejects unidentified bodies, nonfinite velocities and excessive counts.
    pub fn checkpoint(
        &self,
        identify: impl Fn(NodeId) -> Option<ObjectId>,
    ) -> Result<Scene2dPhysicsCheckpoint, GameplayError> {
        let mut bodies = Vec::with_capacity(self.bodies.len());
        for body in &self.bodies {
            let owner = identify(body.owner).ok_or("unidentified 2D physics body")?;
            let velocity = [body.body.velocity[0] as f32, body.body.velocity[1] as f32];
            if !velocity.iter().all(|value| value.is_finite()) {
                return Err("non-finite 2D body velocity".into());
            }
            bodies.push(Scene2dBodyCheckpoint { owner, velocity });
        }
        Ok(Scene2dPhysicsCheckpoint { version: 1, bodies })
    }

    /// Restores velocities after a scene checkpoint has rebuilt the scene. The
    /// saved and current body sets must match exactly.
    /// # Errors
    /// Rejects unsupported versions, missing/duplicate owners, count mismatch
    /// and nonfinite velocities.
    pub fn restore(
        &mut self,
        checkpoint: &Scene2dPhysicsCheckpoint,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
    ) -> Result<(), GameplayError> {
        if checkpoint.version != 1 || checkpoint.bodies.len() != self.bodies.len() {
            return Err("2D physics checkpoint mismatch".into());
        }
        let mut seen = BTreeSet::new();
        let mut updates = Vec::with_capacity(checkpoint.bodies.len());
        for saved in &checkpoint.bodies {
            let owner = resolve(&saved.owner).ok_or("unresolved 2D physics owner")?;
            if !seen.insert(owner) {
                return Err("duplicate 2D physics checkpoint owner".into());
            }
            let index = self
                .bodies
                .iter()
                .position(|body| body.owner == owner)
                .ok_or("2D physics checkpoint body mismatch")?;
            if !saved.velocity.iter().all(|value| value.is_finite()) {
                return Err("non-finite 2D body velocity".into());
            }
            updates.push((
                index,
                [f64::from(saved.velocity[0]), f64::from(saved.velocity[1])],
            ));
        }
        for (index, velocity) in updates {
            self.bodies[index].body.velocity = velocity;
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

    /// Copies authored/edited root translations into the solver before a step.
    /// # Errors
    /// Rejects a scene-generation mismatch, missing owners or non-finite transforms.
    pub fn sync_from_scene(&mut self, scene: &SceneGraph) -> Result<(), GameplayError> {
        self.ensure_scene(scene)?;
        for body in &mut self.bodies {
            let local = scene.local(body.owner)?;
            if !local.translation.is_finite() {
                return Err("non-finite 2D body translation".into());
            }
            body.body.center = [
                f64::from(local.translation.x),
                f64::from(local.translation.y),
            ];
        }
        Ok(())
    }

    /// Advances the solver and writes accepted centres back to the scene.
    /// # Errors
    /// Rejects scene-generation mismatch, invalid timestep/iterations and scene edits.
    pub fn step(
        &mut self,
        scene: &mut SceneGraph,
        gravity: [f64; 2],
        dt: f64,
        iterations: usize,
    ) -> Result<(), GameplayError> {
        self.ensure_scene(scene)?;
        let mut bodies: Vec<Body2D> = self.bodies.iter().map(|body| body.body).collect();
        step_bodies_2d(&mut bodies, &self.statics, gravity, dt, iterations)
            .map_err(|error| error.to_string())?;
        for (scene_body, body) in self.bodies.iter_mut().zip(&bodies) {
            let mut local = scene.local(scene_body.owner)?;
            local.translation.x = body.center[0] as f32;
            local.translation.y = body.center[1] as f32;
            if !local.translation.is_finite() {
                return Err("2D body position overflow".into());
            }
            scene_body.body = *body;
            scene.set_local(scene_body.owner, local)?;
        }
        Ok(())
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
) -> Result<([f64; 2], [f64; 2]), GameplayError> {
    if scene.parent(owner)?.is_some() {
        return Err("2D physics bodies must be root nodes".into());
    }
    if local.rotation.angle_between(Quat::IDENTITY).abs() > 1e-3 {
        return Err("2D physics bodies must not be rotated".into());
    }
    if !local.translation.is_finite()
        || !local.scale.is_finite()
        || local.scale.x <= 0.0
        || local.scale.y <= 0.0
    {
        return Err("invalid 2D physics transform".into());
    }
    let center = [
        f64::from(local.translation.x),
        f64::from(local.translation.y),
    ];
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
    Ok((center, half_extents))
}

/// Builds a root transform for an axis-aligned 2D body centre.
#[must_use]
pub fn body_transform_2d(center: [f32; 2]) -> voxy_scene::Transform {
    voxy_scene::Transform {
        translation: Vec3::new(center[0], center[1], 0.0),
        ..voxy_scene::Transform::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_scene::{ObjectId, Transform};

    fn body(size: [f32; 2], mass: f32) -> RigidBody2D {
        RigidBody2D {
            size,
            mass,
            restitution: 0.0,
            friction: 0.6,
        }
    }

    #[test]
    fn falling_body_writes_back_to_the_scene_and_rests() {
        let mut scene = SceneGraph::new(2);
        let floor = scene.spawn(None, body_transform_2d([0.0, -0.5])).unwrap();
        scene
            .insert_component(
                floor,
                StaticBody2D {
                    size: [10.0, 1.0],
                    restitution: 0.0,
                    friction: 0.8,
                },
            )
            .unwrap();
        let body_node = scene.spawn(None, body_transform_2d([0.0, 4.0])).unwrap();
        scene
            .insert_component(body_node, body([1.0, 1.0], 1.0))
            .unwrap();
        let mut physics = Scene2dPhysics::build(&scene, 8).unwrap();
        for _ in 0..180 {
            physics
                .step(&mut scene, [0.0, -9.81], 1.0 / 60.0, 8)
                .unwrap();
        }
        assert!((scene.local(body_node).unwrap().translation.y - 0.5).abs() < 0.02);
        assert_eq!(physics.body_count(), 1);
        assert_eq!(physics.static_count(), 1);
        let (_, velocity) = physics.body_state(body_node).unwrap();
        assert!(velocity[1].abs() < 0.1);
    }

    #[test]
    fn checkpoint_restores_velocity_by_durable_identity() {
        let mut scene = SceneGraph::new(1);
        let node = scene.spawn(None, body_transform_2d([0.0, 4.0])).unwrap();
        scene.insert_component(node, body([1.0, 1.0], 1.0)).unwrap();
        let mut physics = Scene2dPhysics::build(&scene, 8).unwrap();
        physics
            .step(&mut scene, [0.0, -9.81], 1.0 / 60.0, 4)
            .unwrap();
        let saved = physics
            .checkpoint(|owner| (owner == node).then(|| ObjectId("faller".into())))
            .unwrap();
        let mut restored = Scene2dPhysics::build(&scene, 8).unwrap();
        restored
            .restore(&saved, |id| {
                (id == &ObjectId("faller".into())).then_some(node)
            })
            .unwrap();
        let restored_velocity = restored.body_state(node).unwrap().1;
        let saved_velocity = physics.body_state(node).unwrap().1;
        assert!((restored_velocity[0] - saved_velocity[0]).abs() < 1e-6);
        assert!((restored_velocity[1] - saved_velocity[1]).abs() < 1e-6);
        let empty = Scene2dPhysicsCheckpoint {
            version: 1,
            bodies: Vec::new(),
        };
        assert!(restored.restore(&empty, |_| None).is_err());
    }

    #[test]
    fn rejects_rotated_parented_or_inactive_capacity() {
        let mut scene = SceneGraph::new(3);
        let parent = scene.spawn(None, Transform::default()).unwrap();
        let child = scene
            .spawn(Some(parent), body_transform_2d([0.0; 2]))
            .unwrap();
        scene
            .insert_component(child, body([1.0, 1.0], 1.0))
            .unwrap();
        assert!(Scene2dPhysics::build(&scene, 8).is_err());

        let root = scene.spawn(None, body_transform_2d([0.0; 2])).unwrap();
        let mut local = body_transform_2d([0.0; 2]);
        local.rotation = Quat::from_rotation_z(0.5);
        scene.set_local(root, local).unwrap();
        scene.insert_component(root, body([1.0, 1.0], 1.0)).unwrap();
        assert!(Scene2dPhysics::build(&scene, 8).is_err());
        assert!(Scene2dPhysics::build(&scene, 0).is_err());
    }

    #[test]
    fn inactive_bodies_are_not_sampled() {
        let mut scene = SceneGraph::new(1);
        let node = scene.spawn(None, body_transform_2d([0.0; 2])).unwrap();
        scene.insert_component(node, body([1.0, 1.0], 1.0)).unwrap();
        scene.set_active(node, false).unwrap();
        let physics = Scene2dPhysics::build(&scene, 1).unwrap();
        assert_eq!(physics.body_count(), 0);
    }

    #[test]
    fn transform_and_scene_mismatch_are_rejected() {
        let mut scene = SceneGraph::new(1);
        let node = scene.spawn(None, body_transform_2d([0.0; 2])).unwrap();
        scene.insert_component(node, body([1.0, 1.0], 1.0)).unwrap();
        let mut physics = Scene2dPhysics::build(&scene, 1).unwrap();
        let mut foreign = SceneGraph::new(1);
        assert!(physics.sync_from_scene(&foreign).is_err());
        assert!(
            physics
                .step(&mut foreign, [0.0, -9.81], 1.0 / 60.0, 8)
                .is_err()
        );
        assert!(physics.step(&mut scene, [0.0, -9.81], 0.0, 8).is_err());
        assert!(physics.body_state(node).is_some());
    }
}
