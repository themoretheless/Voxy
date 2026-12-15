//! Scene binding for the bounded AABB 2D rigid-body solver.
//!
//! A body is a root node; its local translation is the box centre, its X/Y scale
//! multiplies the configured size and its rotation must be identity because the
//! solver is axis-aligned. Inactive nodes are excluded at build time; rebuild
//! after changing activity or topology.
//! Queries (`raycast`, `overlap_box`, `overlap_circle`) run against the same
//! static/dynamic AABB family; 2D has no circle colliders, so
//! `overlap_circle` is only a query shape.
use crate::{GameplayError, body_checkpoint};
use glam::{Quat, Vec3};
use physics::rigid_2d::{Body2D, StaticBox2D, step_bodies_2d_ccd};
use serde::{Deserialize, Serialize};
use voxy_scene::{NodeId, ObjectId, SceneGraph};

const MAX_2D_BODIES: usize = physics::rigid_2d::MAX_BODIES_2D;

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
    /// Samples active root bodies and static boxes. Rebuild after changing the
    /// scene topology, activity or authored body sizes.
    /// # Errors
    /// Rejects malformed descriptors, non-root/rotated nodes, capacity overflow
    /// and non-finite transforms.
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

    /// Preserve exact centres, velocities, sleep, mass and material by owner.
    /// # Errors
    /// Rejects unidentifiable bodies and invalid solver state.
    pub fn checkpoint(
        &self,
        identify: impl Fn(NodeId) -> Option<ObjectId>,
    ) -> Result<Scene2dPhysicsCheckpoint, GameplayError> {
        let bodies =
            body_checkpoint::capture(self.bodies.iter().map(|b| (b.owner, b.body)), &identify)?;

        let version = if bodies.is_empty() { 1 } else { 2 };
        Ok(Scene2dPhysicsCheckpoint { version, bodies })
    }

    /// Stage all owners before committing. Legacy v1 saves use the rebuilt
    /// scene positions and their stored f32 velocity and sleeping state.
    /// # Errors
    /// Rejects invalid versions, values, identities and shape counts.
    pub fn restore(
        &mut self,
        checkpoint: &Scene2dPhysicsCheckpoint,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
    ) -> Result<(), GameplayError> {
        let bodies = body_checkpoint::prepare(
            checkpoint.version,
            &checkpoint.bodies,
            self.bodies.iter().map(|b| (b.owner, b.body)),
            &resolve,
        )?;
        for (target, body) in self.bodies.iter_mut().zip(bodies) {
            target.body = body;
        }
        Ok(())
    }

    /// Verify both participants of a scene save after staging solver state.
    /// Standalone solver rollback may legitimately precede a scene rewind.
    /// # Errors
    /// Rejects a missing owner, foreign scene or different published centre.
    pub fn validate_scene_positions(&self, scene: &SceneGraph) -> Result<(), GameplayError> {
        self.ensure_scene(scene)?;
        for entry in &self.bodies {
            body_checkpoint::check_position(scene, entry.owner, entry.body.center)?;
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

    /// Copies authored/edited root translations into the solver before a step.
    /// # Errors
    /// Rejects a scene-generation mismatch, missing owners or non-finite transforms.
    pub fn sync_from_scene(&mut self, scene: &SceneGraph) -> Result<(), GameplayError> {
        self.ensure_scene(scene)?;
        let mut centers = Vec::with_capacity(self.bodies.len());
        for body in &self.bodies {
            centers.push(
                scene
                    .local_translation_f64(body.owner)?
                    .truncate()
                    .to_array(),
            );
        }
        for (body, center) in self.bodies.iter_mut().zip(centers) {
            body.body.center = center;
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
        step_bodies_2d_ccd(&mut bodies, &self.statics, gravity, dt, iterations)
            .map_err(|error| error.to_string())?;
        let mut edits = crate::body_ownership::BodyEdits::default();
        for (entry, body) in self.bodies.iter().zip(&bodies) {
            let z = scene.local_translation_f64(entry.owner)?.z;
            if !body.velocity.iter().all(|&v| (v as f32).is_finite()) {
                return Err("2D body motion overflow".into());
            }
            edits.stage(
                scene,
                entry.owner,
                glam::DVec3::new(body.center[0], body.center[1], z),
            )?;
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
    fn swept_2d_impact_stops_at_a_thin_floor_and_preserves_the_render_layer() {
        let mut scene = SceneGraph::new(2);
        let floor = scene.spawn(None, body_transform_2d([0., 0.])).unwrap();
        scene
            .insert_component(
                floor,
                StaticBody2D {
                    size: [10., 0.03125],
                    restitution: 0.,
                    friction: 0.,
                },
            )
            .unwrap();
        let mut local = body_transform_2d([0., 3.]);
        local.translation.z = 7.;
        let actor = scene.spawn(None, local).unwrap();
        scene.insert_component(actor, body([0.5, 0.5], 1.)).unwrap();
        let mut physics = Scene2dPhysics::build(&scene, 2).unwrap();
        physics.set_linear_velocity(actor, [6., -600.]).unwrap();
        physics.step(&mut scene, [0.; 2], 1. / 60., 8).unwrap();
        let (center, velocity) = physics.body_state(actor).unwrap();
        assert!((center[0] - 0.1).abs() < 1e-12);
        assert_eq!(center[1], 0.265625);
        assert_eq!(velocity, [6., 0.]);
        assert_eq!(scene.local(actor).unwrap().translation.z, 7.);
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

/// 2D raycast target category.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ray2dTarget {
    Static,
    Body(NodeId),
}

/// Closest 2D ray hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Raycast2dHit {
    pub target: Ray2dTarget,
    pub owner: Option<NodeId>,
    pub distance: f64,
    pub normal: [f64; 2],
    pub point: [f64; 2],
}

/// One shape overlapping a 2D overlap query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Overlap2dHit {
    pub target: Ray2dTarget,
    pub owner: Option<NodeId>,
}

/// Earliest hit of a 2D swept shape query.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cast2dHit {
    pub target: Ray2dTarget,
    pub owner: Option<NodeId>,
    /// Earliest contact fraction in `0..=1`; `0` means initial overlap or
    /// contact within the border tolerance band.
    pub fraction: f64,
    /// Unit outward normal of the hit target pointing toward the moving shape.
    pub normal: [f64; 2],
    /// Closest point of the target AABB to the moving shape centre at impact.
    pub point: [f64; 2],
}

/// Relative border tolerance `64 * f64::EPSILON`, scaled by the largest
/// coordinate or extent in a pair. It is the relative constant used by the 3D
/// overlap queries and absorbs f64 rounding at an exact touch. The tolerance
/// is f64-relative only: it does not absorb f32 authoring or scene-transform
/// quantization, and extreme scales saturate to finite values.
const OVERLAP_TOLERANCE: f64 = 64.0 * f64::EPSILON;

/// Absolute fraction tie band for swept casts: positive candidates within
/// `64 * f64::EPSILON` in fraction are treated as tied, keeping the earlier
/// target in static-then-dynamic/storage order. An initial fraction-0 hit
/// always beats a positive fraction.
const FRACTION_TIE_TOLERANCE: f64 = 64.0 * f64::EPSILON;

/// Largest accepted magnitude for a query centre component, a query geometry
/// magnitude (half extent or radius) or a sweep displacement component. It
/// matches the `1e6` bound used by the 3D overlap queries and
/// `support::queries`, keeping the relative tolerance band finite.
const MAX_OVERLAP_MAGNITUDE: f64 = 1e6;

/// Largest number of hits an overlap query may request.
const MAX_OVERLAP_RESULTS: usize = 4096;

fn valid_overlap_center(center: [f64; 2]) -> bool {
    center
        .iter()
        .all(|value| value.is_finite() && value.abs() <= MAX_OVERLAP_MAGNITUDE)
}

fn valid_overlap_request(center: [f64; 2], max_results: usize) -> bool {
    valid_overlap_center(center) && (1..=MAX_OVERLAP_RESULTS).contains(&max_results)
}

fn valid_overlap_extent(value: f64) -> bool {
    value.is_finite() && value > 0.0 && value <= MAX_OVERLAP_MAGNITUDE
}

fn valid_sweep_displacement(displacement: [f64; 2]) -> bool {
    displacement
        .iter()
        .all(|value| value.is_finite() && value.abs() <= MAX_OVERLAP_MAGNITUDE)
}

fn valid_sweep_reach(center: [f64; 2], displacement: [f64; 2]) -> bool {
    center
        .iter()
        .zip(displacement)
        .all(|(position, offset)| (position + offset).is_finite())
}

/// Query shape for the 2D overlap family: an axis-aligned box or a circle
/// tested against the static/dynamic AABB colliders. 2D has no circle
/// colliders.
#[derive(Clone, Copy)]
enum OverlapShape {
    Box {
        center: [f64; 2],
        half_extents: [f64; 2],
    },
    Circle {
        center: [f64; 2],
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
            Self::Circle { center, radius } => circle_scale(center, radius),
        }
    }

    fn overlaps_box(self, center: [f64; 2], half_extents: [f64; 2]) -> bool {
        let tolerance = pair_tolerance(self.scale(), box_scale(center, half_extents));
        match self {
            Self::Box {
                center: query_center,
                half_extents: query_half,
            } => aabb_aabb_distance_2d(query_center, query_half, center, half_extents) <= tolerance,
            Self::Circle {
                center: query_center,
                radius,
            } => circle_aabb_distance_2d(query_center, center, half_extents) <= radius + tolerance,
        }
    }
}

/// Moving shape for the 2D swept cast family. A box sweeps its AABB; a circle
/// sweeps a radius around its centre. Both are tested against the
/// static/dynamic AABB collider family (2D has no circle colliders).
#[derive(Clone, Copy)]
enum SweepShape {
    Box {
        center: [f64; 2],
        half_extents: [f64; 2],
        displacement: [f64; 2],
    },
    Circle {
        center: [f64; 2],
        radius: f64,
        displacement: [f64; 2],
    },
}

impl SweepShape {
    fn center(self) -> [f64; 2] {
        match self {
            Self::Box { center, .. } | Self::Circle { center, .. } => center,
        }
    }

    fn displacement(self) -> [f64; 2] {
        match self {
            Self::Box { displacement, .. } | Self::Circle { displacement, .. } => displacement,
        }
    }

    fn end(self) -> [f64; 2] {
        let center = self.center();
        let displacement = self.displacement();
        [center[0] + displacement[0], center[1] + displacement[1]]
    }

    /// Largest coordinate or extent reached by the moving shape, combined
    /// with the target scale by `pair_tolerance`.
    fn scale(self) -> f64 {
        let start = self.center();
        let end = self.end();
        match self {
            Self::Box { half_extents, .. } => {
                box_scale(start, half_extents).max(box_scale(end, half_extents))
            }
            Self::Circle { radius, .. } => {
                circle_scale(start, radius).max(circle_scale(end, radius))
            }
        }
    }

    /// Minkowski core half extents for a target AABB. A box's sweep core adds
    /// the moving half extents; a circle's core is the target itself and the
    /// circle radius becomes the rounded inflation.
    fn core_half(self, target_half: [f64; 2]) -> [f64; 2] {
        match self {
            Self::Box { half_extents, .. } => [
                half_extents[0] + target_half[0],
                half_extents[1] + target_half[1],
            ],
            Self::Circle { .. } => target_half,
        }
    }

    fn exact_radius(self) -> f64 {
        match self {
            Self::Box { .. } => 0.0,
            Self::Circle { radius, .. } => radius,
        }
    }

    fn tolerance_radius(self, tolerance: f64) -> f64 {
        match self {
            Self::Box { .. } => tolerance,
            Self::Circle { radius, .. } => radius + tolerance,
        }
    }

    fn contact_normal(
        self,
        impact_center: [f64; 2],
        target_center: [f64; 2],
        target_half: [f64; 2],
        tolerance: f64,
    ) -> [f64; 2] {
        match self {
            Self::Box { half_extents, .. } => box_contact_normal(
                impact_center,
                target_center,
                target_half,
                half_extents,
                tolerance,
            ),
            Self::Circle { .. } => circle_contact_normal(impact_center, target_center, target_half),
        }
    }
}

impl Scene2dPhysics {
    /// Casts a 2D ray against static and dynamic AABB bodies.
    /// # Errors
    /// Rejects nonfinite origin/direction, zero direction or a nonpositive budget.
    pub fn raycast(
        &self,
        origin: [f64; 2],
        direction: [f64; 2],
        max_distance: f64,
    ) -> Result<Option<Raycast2dHit>, GameplayError> {
        if !origin
            .iter()
            .chain(direction.iter())
            .all(|value| value.is_finite())
            || !max_distance.is_finite()
            || max_distance <= 0.0
        {
            return Err("invalid 2D ray".into());
        }
        let largest = direction[0].abs().max(direction[1].abs());
        if largest == 0. {
            return Err("invalid 2D ray".into());
        }
        let direction = direction.map(|x| x / largest);
        let length = direction[0].hypot(direction[1]);
        let direction = direction.map(|x| x / length);
        let mut best: Option<Raycast2dHit> = None;
        for (index, floor) in self.statics.iter().enumerate() {
            if let Some((distance, normal)) =
                ray_aabb_2d(origin, direction, floor.center, floor.half_extents)
            {
                consider_2d(
                    &mut best,
                    Ray2dTarget::Static,
                    self.static_owners.get(index).copied(),
                    distance,
                    normal,
                    origin,
                    direction,
                    max_distance,
                );
            }
        }
        for scene_body in &self.bodies {
            if let Some((distance, normal)) = ray_aabb_2d(
                origin,
                direction,
                scene_body.body.center,
                scene_body.body.half_extents,
            ) {
                consider_2d(
                    &mut best,
                    Ray2dTarget::Body(scene_body.owner),
                    Some(scene_body.owner),
                    distance,
                    normal,
                    origin,
                    direction,
                    max_distance,
                );
            }
        }
        Ok(best)
    }

    /// Returns unique AABB bodies whose closed volume overlaps an
    /// axis-aligned query box centred at `center` with `half_extents`.
    ///
    /// The 2D shape family is AABBs only: static floors and dynamic boxes;
    /// circles are query shapes, not colliders. A pair overlaps when the
    /// distance between the two closed boxes is at most the border tolerance
    /// `64 * f64::EPSILON` times the largest coordinate or extent involved,
    /// saturated so the tolerance stays finite. Touching shapes therefore
    /// count, while a positive separation beyond that tolerance does not. The
    /// tolerance is f64-relative: it absorbs f64 rounding at an exact touch,
    /// but it does not absorb f32 authoring or scene-transform quantization,
    /// so an f32-derived gap above the band (for example a 1e-9 gap at unit
    /// scale) is reported as a miss.
    ///
    /// Results are deterministic: static floors first, then dynamic bodies,
    /// each in build/storage order. Each unique `(target, owner)` pair is
    /// reported at its first matching shape, and the list is capped at
    /// `max_results` hits. Geometry is the sampled solver state: dynamic body
    /// centres and stored axis-aligned extents. The query mutates neither
    /// physics nor scene state.
    /// # Errors
    /// Rejects nonfinite or out-of-range inputs: each centre component must
    /// satisfy `|c| <= 1e6`, each half extent `0 < h <= 1e6`, and
    /// `max_results` must be in `1..=4096`.
    pub fn overlap_box(
        &self,
        center: [f64; 2],
        half_extents: [f64; 2],
        max_results: usize,
    ) -> Result<Vec<Overlap2dHit>, GameplayError> {
        if !valid_overlap_request(center, max_results)
            || !half_extents
                .iter()
                .all(|value| valid_overlap_extent(*value))
        {
            return Err("invalid 2D overlap query".into());
        }
        Ok(self.collect_overlaps(
            OverlapShape::Box {
                center,
                half_extents,
            },
            max_results,
        ))
    }

    /// Returns unique AABB bodies whose closed volume overlaps a 2D circle.
    ///
    /// The 2D shape family is AABBs only: circles are query shapes, not
    /// colliders. Contact, containment, tolerance, ordering, deduplication,
    /// cap and state semantics match [`Scene2dPhysics::overlap_box`].
    /// # Errors
    /// Rejects nonfinite or out-of-range inputs: each centre component must
    /// satisfy `|c| <= 1e6`, `0 < radius <= 1e6`, and `max_results` must be
    /// in `1..=4096`.
    pub fn overlap_circle(
        &self,
        center: [f64; 2],
        radius: f64,
        max_results: usize,
    ) -> Result<Vec<Overlap2dHit>, GameplayError> {
        if !valid_overlap_request(center, max_results) || !valid_overlap_extent(radius) {
            return Err("invalid 2D overlap query".into());
        }
        Ok(self.collect_overlaps(OverlapShape::Circle { center, radius }, max_results))
    }

    fn collect_overlaps(&self, query: OverlapShape, max_results: usize) -> Vec<Overlap2dHit> {
        let mut hits = Vec::new();
        for (index, floor) in self.statics.iter().enumerate() {
            if hits.len() >= max_results {
                break;
            }
            push_overlap_2d(
                &mut hits,
                max_results,
                Ray2dTarget::Static,
                self.static_owners.get(index).copied(),
                query.overlaps_box(floor.center, floor.half_extents),
            );
        }
        for scene_body in &self.bodies {
            if hits.len() >= max_results {
                break;
            }
            let body = &scene_body.body;
            push_overlap_2d(
                &mut hits,
                max_results,
                Ray2dTarget::Body(scene_body.owner),
                Some(scene_body.owner),
                query.overlaps_box(body.center, body.half_extents),
            );
        }
        hits
    }

    /// Sweeps an axis-aligned box from `center` by `displacement` against
    /// static floors and dynamic AABB bodies and returns the earliest hit.
    ///
    /// The moving box is centred at `center + t * displacement` for
    /// `t` in `0..=1`. The 2D collider family is AABBs only; circles are
    /// query shapes, not colliders. Contact within the shared border
    /// tolerance `64 * f64::EPSILON` times the largest coordinate or extent
    /// reached (saturated finite) counts as a hit. Exact geometric contact is
    /// reported at its exact fraction; a motion that misses exact contact but
    /// passes within the tolerance band, or ends within it, reports the
    /// earliest band contact instead. `normal` is the unit outward target
    /// normal pointing toward the moving box: an axis face normal for face
    /// contacts, and the radial direction from the target corner to the
    /// moving centre for corner contacts. `point` is the closest point of the
    /// target AABB to the moving centre at impact.
    ///
    /// Initial overlap or contact within the tolerance band at `t = 0`
    /// returns `fraction = 0.0` immediately with a deterministic normal, even
    /// when the displacement moves away: face contacts use the face normal,
    /// corner contacts use the radial direction from the target corner,
    /// interior overlaps use the minimum-penetration axis with ties preferring
    /// `+x`. A zero displacement is a stationary overlap probe: it returns the
    /// first target overlapping within tolerance at `fraction = 0.0`, or
    /// `None` when clear.
    ///
    /// Targets are visited as static floors in build order, then dynamic
    /// bodies in build/storage order. The smallest fraction wins; an initial
    /// fraction-0 hit always beats a positive fraction, and positive fractions
    /// within `64 * f64::EPSILON` are treated as tied and keep the earlier
    /// target. Dynamic geometry is the sampled solver state. The query mutates
    /// neither physics nor scene state.
    /// # Errors
    /// Rejects nonfinite or out-of-range inputs: each centre component must
    /// satisfy `|c| <= 1e6`, each half extent `0 < h <= 1e6`, each displacement
    /// component `|d| <= 1e6`, and the swept reach `center + displacement`
    /// must stay finite (`<= 2e6` per component). Errors never change state.
    pub fn sweep_box(
        &self,
        center: [f64; 2],
        half_extents: [f64; 2],
        displacement: [f64; 2],
    ) -> Result<Option<Cast2dHit>, GameplayError> {
        if !valid_overlap_center(center)
            || !half_extents
                .iter()
                .all(|value| valid_overlap_extent(*value))
            || !valid_sweep_displacement(displacement)
            || !valid_sweep_reach(center, displacement)
        {
            return Err("invalid 2D sweep".into());
        }
        Ok(self.sweep_targets(SweepShape::Box {
            center,
            half_extents,
            displacement,
        }))
    }

    /// Sweeps a circle from `center` by `displacement` against static floors
    /// and dynamic AABB bodies and returns the earliest hit.
    ///
    /// The moving circle is centred at `center + t * displacement` for
    /// `t` in `0..=1`. The 2D collider family is AABBs only: circles are query
    /// shapes, not colliders. Contact, `point`, ordering, tie-break, initial
    /// overlap, zero-displacement, state and tolerance semantics match
    /// [`Scene2dPhysics::sweep_box`]. `normal` is the radial direction from the
    /// target's closest contact feature to the moving circle centre (or the
    /// target's nearest face normal when the centre is inside or on the
    /// target at `t = 0`).
    /// # Errors
    /// Rejects nonfinite or out-of-range inputs: each centre component must
    /// satisfy `|c| <= 1e6`, `0 < radius <= 1e6`, each displacement component
    /// `|d| <= 1e6`, and the swept reach `center + displacement` must stay
    /// finite (`<= 2e6` per component). Errors never change state.
    pub fn sweep_circle(
        &self,
        center: [f64; 2],
        radius: f64,
        displacement: [f64; 2],
    ) -> Result<Option<Cast2dHit>, GameplayError> {
        if !valid_overlap_center(center)
            || !valid_overlap_extent(radius)
            || !valid_sweep_displacement(displacement)
            || !valid_sweep_reach(center, displacement)
        {
            return Err("invalid 2D sweep".into());
        }
        Ok(self.sweep_targets(SweepShape::Circle {
            center,
            radius,
            displacement,
        }))
    }

    fn sweep_targets(&self, query: SweepShape) -> Option<Cast2dHit> {
        let mut best: Option<Cast2dHit> = None;
        for (index, floor) in self.statics.iter().enumerate() {
            if let Some((fraction, normal, point)) =
                sweep_candidate(query, floor.center, floor.half_extents)
            {
                consider_sweep_hit(
                    &mut best,
                    Cast2dHit {
                        target: Ray2dTarget::Static,
                        owner: self.static_owners.get(index).copied(),
                        fraction,
                        normal,
                        point,
                    },
                );
                if best.is_some_and(|hit| hit.fraction == 0.0) {
                    return best;
                }
            }
        }
        for scene_body in &self.bodies {
            let body = &scene_body.body;
            if let Some((fraction, normal, point)) =
                sweep_candidate(query, body.center, body.half_extents)
            {
                consider_sweep_hit(
                    &mut best,
                    Cast2dHit {
                        target: Ray2dTarget::Body(scene_body.owner),
                        owner: Some(scene_body.owner),
                        fraction,
                        normal,
                        point,
                    },
                );
                if best.is_some_and(|hit| hit.fraction == 0.0) {
                    return best;
                }
            }
        }
        best
    }
}

fn push_overlap_2d(
    hits: &mut Vec<Overlap2dHit>,
    max_results: usize,
    target: Ray2dTarget,
    owner: Option<NodeId>,
    overlaps: bool,
) {
    if !overlaps || hits.len() >= max_results {
        return;
    }
    let hit = Overlap2dHit { target, owner };
    if !hits.contains(&hit) {
        hits.push(hit);
    }
}

fn closest_point_on_aabb_2d(point: [f64; 2], center: [f64; 2], half: [f64; 2]) -> [f64; 2] {
    [
        point[0].clamp(center[0] - half[0], center[0] + half[0]),
        point[1].clamp(center[1] - half[1], center[1] + half[1]),
    ]
}

fn normalize_2d(vector: [f64; 2]) -> Option<[f64; 2]> {
    let length = vector[0].hypot(vector[1]);
    (length.is_finite() && length > 0.0).then(|| [vector[0] / length, vector[1] / length])
}

/// Outward contact normal for a box sweep at `impact_center`.
///
/// `tolerance` is the border band: gaps within `-tolerance` of the Minkowski
/// boundary still classify as face/corner contact. Face contacts return the
/// outward face axis, corner contacts return the radial direction from the
/// target corner to the moving centre, and interior overlaps return the
/// minimum-penetration axis with ties preferring `+x`.
fn box_contact_normal(
    impact_center: [f64; 2],
    target_center: [f64; 2],
    target_half: [f64; 2],
    moving_half: [f64; 2],
    tolerance: f64,
) -> [f64; 2] {
    let delta = [
        impact_center[0] - target_center[0],
        impact_center[1] - target_center[1],
    ];
    let core_half = [
        moving_half[0] + target_half[0],
        moving_half[1] + target_half[1],
    ];
    let gaps = [delta[0].abs() - core_half[0], delta[1].abs() - core_half[1]];
    let signs = [
        if delta[0] >= 0.0 { 1.0 } else { -1.0 },
        if delta[1] >= 0.0 { 1.0 } else { -1.0 },
    ];
    let band = -tolerance;
    if gaps[0] >= band && gaps[1] >= band {
        let corner = [
            target_center[0] + signs[0] * target_half[0],
            target_center[1] + signs[1] * target_half[1],
        ];
        let radial = [impact_center[0] - corner[0], impact_center[1] - corner[1]];
        if let Some(normal) = normalize_2d(radial) {
            return normal;
        }
        let fallback = [signs[0] * moving_half[0], signs[1] * moving_half[1]];
        if let Some(normal) = normalize_2d(fallback) {
            return normal;
        }
        return [signs[0], 0.0];
    }
    if gaps[0] >= band {
        return [signs[0], 0.0];
    }
    if gaps[1] >= band {
        return [0.0, signs[1]];
    }
    if gaps[0] >= gaps[1] {
        [signs[0], 0.0]
    } else {
        [0.0, signs[1]]
    }
}

/// Outward contact normal for a circle sweep at `impact_center`.
fn circle_contact_normal(
    impact_center: [f64; 2],
    target_center: [f64; 2],
    target_half: [f64; 2],
) -> [f64; 2] {
    let closest = closest_point_on_aabb_2d(impact_center, target_center, target_half);
    let radial = [impact_center[0] - closest[0], impact_center[1] - closest[1]];
    if let Some(normal) = normalize_2d(radial) {
        return normal;
    }
    let delta = [
        impact_center[0] - target_center[0],
        impact_center[1] - target_center[1],
    ];
    let faces = [
        target_half[0] - delta[0].abs(),
        target_half[1] - delta[1].abs(),
    ];
    let axis = usize::from(faces[1] < faces[0]);
    let sign = if delta[axis] >= 0.0 { 1.0 } else { -1.0 };
    if axis == 0 { [sign, 0.0] } else { [0.0, sign] }
}

/// Returns the earliest entry distance for a unit ray against a rounded
/// rectangle (a 2D AABB core inflated by `radius`). The third dimension only
/// provides the core/tolerance structure of the shared rounded-box helper.
fn raycast_rounded_box_2d(
    origin: [f64; 2],
    direction: [f64; 2],
    center: [f64; 2],
    half: [f64; 2],
    radius: f64,
    max_distance: f64,
) -> Option<f64> {
    let (time, _) = physics::linear_3d::raycast_rounded_box(
        [origin[0], origin[1], 0.0],
        [direction[0], direction[1], 0.0],
        [center[0], center[1], 0.0],
        [half[0], half[1], 1.0],
        radius,
        max_distance,
    )?;
    (time.is_finite() && time >= 0.0).then_some(time)
}

fn sweep_candidate(
    shape: SweepShape,
    target_center: [f64; 2],
    target_half: [f64; 2],
) -> Option<(f64, [f64; 2], [f64; 2])> {
    let center = shape.center();
    let displacement = shape.displacement();
    let core_half = shape.core_half(target_half);
    let tolerance = pair_tolerance(shape.scale(), box_scale(target_center, target_half));
    let tolerance_radius = shape.tolerance_radius(tolerance);
    if circle_aabb_distance_2d(center, target_center, core_half) <= tolerance_radius {
        let normal = shape.contact_normal(center, target_center, target_half, tolerance);
        let point = closest_point_on_aabb_2d(center, target_center, target_half);
        return Some((0.0, normal, point));
    }
    let length = displacement[0].hypot(displacement[1]);
    if !length.is_finite() || length <= 0.0 {
        return None;
    }
    let direction = [displacement[0] / length, displacement[1] / length];
    let cast = |radius: f64| {
        raycast_rounded_box_2d(center, direction, target_center, core_half, radius, length)
    };
    let time = cast(shape.exact_radius()).or_else(|| cast(tolerance_radius))?;
    let fraction = (time / length).clamp(0.0, 1.0);
    let impact = [
        center[0] + displacement[0] * fraction,
        center[1] + displacement[1] * fraction,
    ];
    let normal = shape.contact_normal(impact, target_center, target_half, tolerance);
    let point = closest_point_on_aabb_2d(impact, target_center, target_half);
    Some((fraction, normal, point))
}

fn consider_sweep_hit(best: &mut Option<Cast2dHit>, candidate: Cast2dHit) {
    let replace = match best {
        None => true,
        Some(current) => {
            if candidate.fraction == 0.0 {
                current.fraction > 0.0
            } else if current.fraction == 0.0 {
                false
            } else {
                candidate.fraction + FRACTION_TIE_TOLERANCE < current.fraction
            }
        }
    };
    if replace {
        *best = Some(candidate);
    }
}

fn ray_aabb_2d(
    origin: [f64; 2],
    direction: [f64; 2],
    center: [f64; 2],
    half: [f64; 2],
) -> Option<(f64, [f64; 2])> {
    let xyz = |p: [f64; 2]| [p[0], p[1], 0.];
    let (time, [x, y, _]) = physics::linear_3d::raycast_rounded_box(
        xyz(origin),
        xyz(direction),
        xyz(center),
        [half[0], half[1], 1.],
        0.,
        f64::MAX,
    )?;
    Some((time, [x, y]))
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

fn box_scale(center: [f64; 2], half_extents: [f64; 2]) -> f64 {
    (0..2).fold(0.0_f64, |scale, axis| {
        scale.max(finite_scale(center[axis].abs() + half_extents[axis]))
    })
}

fn circle_scale(center: [f64; 2], radius: f64) -> f64 {
    let radius = finite_scale(radius);
    center.iter().fold(radius, |scale, value| {
        scale.max(finite_scale(value.abs() + radius))
    })
}

/// Exact Euclidean distance between two closed 2D axis-aligned boxes.
fn aabb_aabb_distance_2d(
    first_center: [f64; 2],
    first_half: [f64; 2],
    second_center: [f64; 2],
    second_half: [f64; 2],
) -> f64 {
    let mut squared = 0.0;
    for axis in 0..2 {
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

fn circle_aabb_distance_2d(center: [f64; 2], box_center: [f64; 2], half: [f64; 2]) -> f64 {
    if !center
        .iter()
        .chain(box_center.iter())
        .chain(half.iter())
        .all(|value| value.is_finite())
    {
        return f64::INFINITY;
    }
    let mut squared = 0.0;
    for axis in 0..2 {
        let min = box_center[axis] - half[axis];
        let max = box_center[axis] + half[axis];
        let delta = if center[axis] < min {
            min - center[axis]
        } else if center[axis] > max {
            center[axis] - max
        } else {
            0.0
        };
        squared += delta * delta;
    }
    squared.sqrt()
}

#[allow(clippy::too_many_arguments)]
fn consider_2d(
    best: &mut Option<Raycast2dHit>,
    target: Ray2dTarget,
    owner: Option<NodeId>,
    distance: f64,
    normal: [f64; 2],
    origin: [f64; 2],
    direction: [f64; 2],
    max_distance: f64,
) {
    if distance <= 0.0 || distance > max_distance {
        return;
    }
    let mut normal = normal;
    if normal[0] * direction[0] + normal[1] * direction[1] > 0.0 {
        normal = [-normal[0], -normal[1]];
    }
    if best.is_none_or(|hit| distance < hit.distance) {
        *best = Some(Raycast2dHit {
            target,
            owner,
            distance,
            normal,
            point: [
                origin[0] + direction[0] * distance,
                origin[1] + direction[1] * distance,
            ],
        });
    }
}

#[cfg(test)]
mod query_tests {
    use super::*;
    use voxy_scene::Transform;

    #[test]
    fn raycast_and_overlap_return_2d_owners() {
        let mut scene = SceneGraph::new(3);
        let floor = scene
            .spawn(
                None,
                Transform {
                    translation: glam::Vec3::new(0.0, -0.5, 0.0),
                    ..Default::default()
                },
            )
            .unwrap();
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
        let ball = scene
            .spawn(
                None,
                Transform {
                    translation: glam::Vec3::new(0.0, 2.0, 0.0),
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                ball,
                RigidBody2D {
                    size: [1.0, 1.0],
                    mass: 1.0,
                    restitution: 0.0,
                    friction: 0.6,
                },
            )
            .unwrap();
        let physics = Scene2dPhysics::build(&scene, 8).unwrap();
        let hit = physics
            .raycast([0.0, 5.0], [0.0, -1.0], 100.0)
            .unwrap()
            .unwrap();
        assert_eq!(hit.target, Ray2dTarget::Body(ball));
        assert_eq!(hit.owner, Some(ball));
        assert!((hit.distance - 2.5).abs() < 1e-9);
        let hits = physics.overlap_circle([0.0, 0.0], 0.5, 16).unwrap();
        assert!(hits.iter().any(|hit| hit.owner == Some(floor)));
        assert!(physics.raycast([0.0, 0.0], [0.0, 0.0], 1.0).is_err());
    }
    #[test]
    fn impulses_and_velocity_update_2d_bodies() {
        let mut scene = SceneGraph::new(2);
        let ball = scene
            .spawn(
                None,
                Transform {
                    translation: glam::Vec3::new(0.0, 2.0, 0.0),
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                ball,
                RigidBody2D {
                    size: [1.0, 1.0],
                    mass: 2.0,
                    restitution: 0.0,
                    friction: 0.5,
                },
            )
            .unwrap();
        let mut physics = Scene2dPhysics::build(&scene, 4).unwrap();
        assert!(physics.set_linear_velocity(ball, [1.0, 0.0]).unwrap());
        assert_eq!(physics.body_state(ball).unwrap().1, [1.0, 0.0]);
        assert!(physics.apply_impulse(ball, [0.0, 4.0]).unwrap());
        assert_eq!(physics.body_state(ball).unwrap().1, [1.0, 2.0]);
        assert!(physics.apply_impulse(ball, [f64::NAN, 0.0]).is_err());
    }
    #[test]
    fn teleporting_a_2d_body_updates_center_and_wakes_it() {
        let mut scene = SceneGraph::new(1);
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: glam::Vec3::new(0.0, 2.0, 0.0),
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                RigidBody2D {
                    size: [1.0, 1.0],
                    mass: 1.0,
                    restitution: 0.0,
                    friction: 0.5,
                },
            )
            .unwrap();
        let mut physics = Scene2dPhysics::build(&scene, 2).unwrap();
        assert!(physics.set_translation(owner, [3.0, 4.0]).unwrap());
        assert_eq!(physics.body_state(owner).unwrap().0, [3.0, 4.0]);
        assert!(physics.set_translation(owner, [f64::NAN, 0.0]).is_err());
    }
    #[test]
    fn sleeping_can_be_forced_on_and_off_in_2d() {
        let mut scene = SceneGraph::new(1);
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: glam::Vec3::new(0.0, 2.0, 0.0),
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                RigidBody2D {
                    size: [1.0, 1.0],
                    mass: 1.0,
                    restitution: 0.0,
                    friction: 0.5,
                },
            )
            .unwrap();
        let mut physics = Scene2dPhysics::build(&scene, 2).unwrap();
        assert!(physics.set_sleeping(owner, true));
        assert!(physics.is_sleeping(owner).unwrap());
        assert!(physics.set_sleeping(owner, false));
        assert!(!physics.is_sleeping(owner).unwrap());
    }
    #[test]
    fn material_and_mass_can_be_updated_in_2d() {
        let mut scene = SceneGraph::new(1);
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: glam::Vec3::new(0.0, 2.0, 0.0),
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                RigidBody2D {
                    size: [1.0, 1.0],
                    mass: 1.0,
                    restitution: 0.0,
                    friction: 0.5,
                },
            )
            .unwrap();
        let mut physics = Scene2dPhysics::build(&scene, 2).unwrap();
        assert!(physics.set_material(owner, 0.9, 0.7).unwrap());
        assert!(physics.set_mass(owner, 3.0).unwrap());
        assert!(physics.set_material(owner, -1.0, 0.0).is_err());
        assert!(physics.set_mass(owner, 0.0).is_err());
    }
}

#[cfg(test)]
mod overlap_box_tests {
    use super::*;

    fn add_static_box(scene: &mut SceneGraph, center: [f32; 2], size: [f32; 2]) -> NodeId {
        let owner = scene.spawn(None, body_transform_2d(center)).unwrap();
        scene
            .insert_component(
                owner,
                StaticBody2D {
                    size,
                    restitution: 0.0,
                    friction: 0.6,
                },
            )
            .unwrap();
        owner
    }

    fn add_rigid_box(scene: &mut SceneGraph, center: [f32; 2], size: [f32; 2]) -> NodeId {
        let owner = scene.spawn(None, body_transform_2d(center)).unwrap();
        scene
            .insert_component(
                owner,
                RigidBody2D {
                    size,
                    mass: 1.0,
                    restitution: 0.0,
                    friction: 0.5,
                },
            )
            .unwrap();
        owner
    }

    fn static_hit(owner: NodeId) -> Overlap2dHit {
        Overlap2dHit {
            target: Ray2dTarget::Static,
            owner: Some(owner),
        }
    }

    fn body_hit(owner: NodeId) -> Overlap2dHit {
        Overlap2dHit {
            target: Ray2dTarget::Body(owner),
            owner: Some(owner),
        }
    }

    #[test]
    fn overlap_box_orders_and_caps_static_then_dynamic() {
        let mut scene = SceneGraph::new(8);
        let floor_a = add_static_box(&mut scene, [-20.0, 0.0], [2.0; 2]);
        let floor_b = add_static_box(&mut scene, [0.0, 0.0], [2.0; 2]);
        let body_a = add_rigid_box(&mut scene, [20.0, 0.0], [2.0; 2]);
        let body_b = add_rigid_box(&mut scene, [40.0, 0.0], [2.0; 2]);
        let physics = Scene2dPhysics::build(&scene, 8).unwrap();
        let expected = vec![
            static_hit(floor_a),
            static_hit(floor_b),
            body_hit(body_a),
            body_hit(body_b),
        ];
        let all = physics.overlap_box([10.0, 0.0], [50.0, 5.0], 16).unwrap();
        assert_eq!(all, expected);
        for cap in 1..=expected.len() {
            assert_eq!(
                physics.overlap_box([10.0, 0.0], [50.0, 5.0], cap).unwrap(),
                expected[..cap]
            );
            assert_eq!(
                physics.overlap_circle([10.0, 0.0], 50.0, cap).unwrap(),
                expected[..cap]
            );
        }
        assert_eq!(
            physics.overlap_box([10.0, 0.0], [50.0, 5.0], 4096).unwrap(),
            expected
        );
        assert!(physics.overlap_box([10.0, 0.0], [50.0, 5.0], 4097).is_err());
        assert_eq!(
            physics.overlap_circle([10.0, 0.0], 50.0, 16).unwrap(),
            expected
        );
    }

    #[test]
    fn overlap_box_handles_contact_containment_and_separation() {
        let mut scene = SceneGraph::new(8);
        let floor_a = add_static_box(&mut scene, [-20.0, 0.0], [2.0; 2]);
        let floor_b = add_static_box(&mut scene, [0.0, 0.0], [2.0; 2]);
        let body_a = add_rigid_box(&mut scene, [20.0, 0.0], [2.0; 2]);
        let body_b = add_rigid_box(&mut scene, [40.0, 0.0], [2.0; 2]);
        let _ = (floor_a, body_b);
        let physics = Scene2dPhysics::build(&scene, 8).unwrap();
        let expected_floor = vec![static_hit(floor_b)];
        assert_eq!(
            physics.overlap_box([2.0, 0.0], [1.0; 2], 8).unwrap(),
            expected_floor
        );
        assert!(
            physics
                .overlap_box([2.000_001, 0.0], [1.0; 2], 8)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            physics.overlap_box([2.0, 2.0], [1.0; 2], 8).unwrap(),
            expected_floor
        );
        assert!(
            physics
                .overlap_box([2.000_001, 2.0], [1.0; 2], 8)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            physics.overlap_box([0.0; 2], [0.25; 2], 8).unwrap(),
            expected_floor
        );
        assert_eq!(
            physics.overlap_box([0.0; 2], [3.0; 2], 8).unwrap(),
            expected_floor
        );
        let expected_body = vec![body_hit(body_a)];
        assert_eq!(
            physics.overlap_box([22.0, 0.0], [1.0; 2], 8).unwrap(),
            expected_body
        );
        assert!(
            physics
                .overlap_box([22.000_001, 0.0], [1.0; 2], 8)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            physics.overlap_box([20.0, 0.0], [0.25; 2], 8).unwrap(),
            expected_body
        );
        assert_eq!(
            physics.overlap_box([20.0, 0.0], [3.0; 2], 8).unwrap(),
            expected_body
        );
        assert!(
            physics
                .overlap_box([100.0, 0.0], [1.0; 2], 8)
                .unwrap()
                .is_empty()
        );
        assert!(
            physics
                .overlap_box([-100.0, 0.0], [1.0; 2], 8)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn overlap_tolerance_band_is_pinned_for_box_and_circle_queries() {
        let mut scene = SceneGraph::new(4);
        let target = add_static_box(&mut scene, [0.0; 2], [2.0; 2]);
        let physics = Scene2dPhysics::build(&scene, 4).unwrap();
        let expected = vec![static_hit(target)];
        let sub_gap = 5.0e-15_f64;
        let above_gap = 1.0e-12_f64;
        for center in [2.0, 2.0 + sub_gap] {
            assert_eq!(
                physics.overlap_box([center, 0.0], [1.0; 2], 4).unwrap(),
                expected,
                "box center={center:?}"
            );
            assert_eq!(
                physics.overlap_circle([center, 0.0], 1.0, 4).unwrap(),
                expected,
                "circle center={center:?}"
            );
        }
        assert!(
            physics
                .overlap_box([2.0 + above_gap, 0.0], [1.0; 2], 4)
                .unwrap()
                .is_empty()
        );
        assert!(
            physics
                .overlap_circle([2.0 + above_gap, 0.0], 1.0, 4)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            physics.overlap_box([0.0; 2], [0.25; 2], 4).unwrap(),
            expected
        );
        assert_eq!(
            physics.overlap_box([0.0; 2], [3.0; 2], 4).unwrap(),
            expected
        );
        assert_eq!(physics.overlap_circle([0.0; 2], 0.25, 4).unwrap(), expected);
        assert_eq!(physics.overlap_circle([0.0; 2], 3.0, 4).unwrap(), expected);
        assert!(
            physics
                .overlap_box([50.0, 0.0], [1.0; 2], 4)
                .unwrap()
                .is_empty()
        );
        assert!(
            physics
                .overlap_circle([50.0, 0.0], 1.0, 4)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn overlap_circle_keeps_simple_regression_and_dynamic_targets() {
        let mut scene = SceneGraph::new(4);
        let floor = add_static_box(&mut scene, [0.0, -0.5], [10.0, 1.0]);
        let body = add_rigid_box(&mut scene, [0.0, 2.0], [1.0, 1.0]);
        let physics = Scene2dPhysics::build(&scene, 4).unwrap();
        assert_eq!(
            physics.overlap_circle([0.0, 0.0], 0.5, 16).unwrap(),
            vec![static_hit(floor)]
        );
        assert!(
            physics
                .overlap_circle([0.0, 4.0], 0.5, 16)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            physics.overlap_circle([0.0, 3.0], 0.5, 16).unwrap(),
            vec![body_hit(body)]
        );
        assert!(
            physics
                .overlap_circle([0.0, 3.000_001], 0.5, 16)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn overlap_queries_accept_exact_bound_with_finite_tolerance() {
        let empty = SceneGraph::new(1);
        let empty_physics = Scene2dPhysics::build(&empty, 8).unwrap();
        let bound = 1e6_f64;
        assert!(
            empty_physics
                .overlap_box([bound, -bound], [bound; 2], 4096)
                .unwrap()
                .is_empty()
        );
        assert!(
            empty_physics
                .overlap_circle([bound, -bound], bound, 4096)
                .unwrap()
                .is_empty()
        );
        let mut scene = SceneGraph::new(4);
        let target = add_static_box(&mut scene, [0.0; 2], [2.0; 2]);
        let physics = Scene2dPhysics::build(&scene, 4).unwrap();
        // Far small queries at the bound: finite tolerance (~1.4e-8), not inf.
        assert!(
            physics
                .overlap_box([bound, 0.0], [1.0; 2], 8)
                .unwrap()
                .is_empty()
        );
        assert!(
            physics
                .overlap_circle([bound, 0.0], 1.0, 8)
                .unwrap()
                .is_empty()
        );
        // Boundary queries whose shapes reach the target still hit.
        assert_eq!(
            physics.overlap_box([bound, 0.0], [bound, 1.0], 8).unwrap(),
            vec![static_hit(target)]
        );
        assert_eq!(
            physics.overlap_circle([bound, 0.0], bound, 8).unwrap(),
            vec![static_hit(target)]
        );
    }

    #[test]
    fn overlap_queries_reject_invalid_and_out_of_range_input() {
        let empty = SceneGraph::new(1);
        let physics = Scene2dPhysics::build(&empty, 8).unwrap();
        let above = 1_000_000.000_001_f64;
        for center in [
            [f64::NAN, 0.0],
            [0.0, f64::INFINITY],
            [0.0, f64::NEG_INFINITY],
        ] {
            assert!(physics.overlap_box(center, [1.0; 2], 8).is_err());
            assert!(physics.overlap_circle(center, 1.0, 8).is_err());
        }
        for half_extents in [
            [0.0, 1.0],
            [-1.0, 1.0],
            [1.0, f64::NAN],
            [1.0, f64::INFINITY],
            [f64::NEG_INFINITY, 1.0],
        ] {
            assert!(physics.overlap_box([0.0; 2], half_extents, 8).is_err());
        }
        for radius in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(physics.overlap_circle([0.0; 2], radius, 8).is_err());
        }
        for max_results in [0, 4097, usize::MAX] {
            assert!(
                physics
                    .overlap_box([0.0; 2], [1.0; 2], max_results)
                    .is_err()
            );
            assert!(physics.overlap_circle([0.0; 2], 1.0, max_results).is_err());
        }
        for axis in 0..2 {
            let mut center = [0.0; 2];
            for value in [above, -above, 1e7, 1e300, 1e308, f64::MAX, f64::MIN] {
                center[axis] = value;
                assert!(physics.overlap_box(center, [1.0; 2], 8).is_err());
                assert!(physics.overlap_circle(center, 1.0, 8).is_err());
            }
            let mut half_extents = [1.0; 2];
            for value in [above, 1e308, f64::MAX] {
                half_extents[axis] = value;
                assert!(physics.overlap_box([0.0; 2], half_extents, 8).is_err());
            }
        }
        for value in [above, 1e308, f64::MAX] {
            assert!(physics.overlap_circle([0.0; 2], value, 8).is_err());
        }
        // Reproducer: a centre and half extent near 1e308 used to overflow
        // the tolerance scale to infinity and hit an origin target.
        let mut scene = SceneGraph::new(4);
        let _target = add_static_box(&mut scene, [0.0; 2], [2.0; 2]);
        let physics = Scene2dPhysics::build(&scene, 4).unwrap();
        assert!(physics.overlap_box([1e308, 0.0], [1e308, 1.0], 8).is_err());
        assert!(physics.overlap_circle([1e308, 0.0], 1e308, 8).is_err());
    }

    #[test]
    fn overlap_queries_reject_invalid_input_without_state_change() {
        let mut scene = SceneGraph::new(4);
        let body = add_rigid_box(&mut scene, [0.0; 2], [2.0; 2]);
        let physics = Scene2dPhysics::build(&scene, 4).unwrap();
        let before = physics.body_state(body);
        assert!(physics.overlap_box([f64::NAN, 0.0], [1.0; 2], 8).is_err());
        assert!(physics.overlap_box([0.0; 2], [1e7, 1.0], 8).is_err());
        assert!(physics.overlap_circle([0.0; 2], 1e7, 8).is_err());
        assert!(physics.overlap_box([0.0; 2], [1.0; 2], 0).is_err());
        assert_eq!(physics.body_state(body), before);
        assert_eq!(
            physics.overlap_box([0.0; 2], [0.5; 2], 8).unwrap(),
            vec![body_hit(body)]
        );
    }

    #[test]
    fn overlap_queries_follow_accepted_solver_state() {
        let mut scene = SceneGraph::new(4);
        let body = add_rigid_box(&mut scene, [0.0; 2], [2.0; 2]);
        let mut physics = Scene2dPhysics::build(&scene, 4).unwrap();
        assert_eq!(
            physics.overlap_box([0.0; 2], [0.5; 2], 8).unwrap(),
            vec![body_hit(body)]
        );
        assert_eq!(
            physics.overlap_circle([0.0; 2], 0.5, 8).unwrap(),
            vec![body_hit(body)]
        );
        assert!(physics.set_translation(body, [20.0, 0.0]).unwrap());
        assert!(
            physics
                .overlap_box([0.0; 2], [0.5; 2], 8)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            physics.overlap_box([20.0, 0.0], [0.5; 2], 8).unwrap(),
            vec![body_hit(body)]
        );
        assert_eq!(
            physics.overlap_circle([20.0, 0.0], 0.5, 8).unwrap(),
            vec![body_hit(body)]
        );
        assert!(physics.set_linear_velocity(body, [2.0, 0.0]).unwrap());
        physics.step(&mut scene, [0.0; 2], 1.0, 4).unwrap();
        let (moved, _) = physics.body_state(body).unwrap();
        assert!((moved[0] - 22.0).abs() < 1e-6, "moved={moved:?}");
        assert_eq!(
            physics.overlap_box([moved[0], 0.0], [0.5; 2], 8).unwrap(),
            vec![body_hit(body)]
        );
        assert_eq!(
            physics.overlap_circle([moved[0], 0.0], 0.5, 8).unwrap(),
            vec![body_hit(body)]
        );
        assert!(
            physics
                .overlap_box([20.0, 0.0], [0.5; 2], 8)
                .unwrap()
                .is_empty()
        );
        assert!(
            physics
                .overlap_circle([20.0, 0.0], 0.5, 8)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn overlap_queries_do_not_false_positive_for_extreme_target_coordinates() {
        let mut scene = SceneGraph::new(4);
        let body = add_rigid_box(&mut scene, [0.0; 2], [2.0; 2]);
        let mut physics = Scene2dPhysics::build(&scene, 4).unwrap();
        for coordinate in [1e300_f64, f64::MAX, f64::MIN] {
            assert!(physics.set_translation(body, [coordinate, 0.0]).unwrap());
            assert!(
                physics
                    .overlap_box([0.0; 2], [1.0; 2], 8)
                    .unwrap()
                    .is_empty()
            );
            assert!(physics.overlap_circle([0.0; 2], 1.0, 8).unwrap().is_empty());
            assert!(
                physics
                    .overlap_box([-1e6, 0.0], [1.0; 2], 8)
                    .unwrap()
                    .is_empty()
            );
            assert!(
                physics
                    .overlap_circle([-1e6, 0.0], 1.0, 8)
                    .unwrap()
                    .is_empty()
            );
        }
    }

    #[test]
    fn overlap_helpers_stay_finite_and_dedupe_hits() {
        assert!(pair_tolerance(f64::MAX, f64::MAX).is_finite());
        assert!(pair_tolerance(f64::INFINITY, f64::NEG_INFINITY).is_finite());
        assert!(pair_tolerance(f64::NAN, f64::MAX).is_finite());
        assert!(box_scale([f64::MAX; 2], [f64::MAX; 2]).is_finite());
        assert!(circle_scale([f64::MAX; 2], f64::MAX).is_finite());
        assert_eq!(
            aabb_aabb_distance_2d([0.0; 2], [1.0; 2], [f64::MAX, 0.0], [1.0, 1.0]),
            f64::INFINITY
        );
        assert_eq!(
            aabb_aabb_distance_2d([f64::NAN, 0.0], [1.0; 2], [0.0; 2], [1.0; 2]),
            f64::INFINITY
        );
        assert_eq!(
            circle_aabb_distance_2d([f64::NAN, 0.0], [0.0; 2], [1.0; 2]),
            f64::INFINITY
        );
        let mut scene = SceneGraph::new(2);
        let first = scene.spawn(None, body_transform_2d([0.0; 2])).unwrap();
        let second = scene.spawn(None, body_transform_2d([1.0; 2])).unwrap();
        let mut hits = Vec::new();
        push_overlap_2d(&mut hits, 2, Ray2dTarget::Static, Some(first), true);
        push_overlap_2d(&mut hits, 2, Ray2dTarget::Static, Some(first), true);
        assert_eq!(hits, vec![static_hit(first)]);
        push_overlap_2d(&mut hits, 2, Ray2dTarget::Body(first), Some(first), true);
        push_overlap_2d(&mut hits, 2, Ray2dTarget::Body(first), Some(first), true);
        assert_eq!(hits, vec![static_hit(first), body_hit(first)]);
        // The cap is already reached: a third unique hit is not appended.
        push_overlap_2d(&mut hits, 2, Ray2dTarget::Static, Some(second), true);
        assert_eq!(hits, vec![static_hit(first), body_hit(first)]);
        assert_eq!(hits.len(), 2);
    }
}

#[cfg(test)]
mod sweep_tests {
    use super::*;

    const DIAGONAL: f64 = std::f64::consts::FRAC_1_SQRT_2;

    fn add_static_box(scene: &mut SceneGraph, center: [f32; 2], size: [f32; 2]) -> NodeId {
        let owner = scene.spawn(None, body_transform_2d(center)).unwrap();
        scene
            .insert_component(
                owner,
                StaticBody2D {
                    size,
                    restitution: 0.0,
                    friction: 0.6,
                },
            )
            .unwrap();
        owner
    }

    fn add_rigid_box(scene: &mut SceneGraph, center: [f32; 2], size: [f32; 2]) -> NodeId {
        let owner = scene.spawn(None, body_transform_2d(center)).unwrap();
        scene
            .insert_component(
                owner,
                RigidBody2D {
                    size,
                    mass: 1.0,
                    restitution: 0.0,
                    friction: 0.5,
                },
            )
            .unwrap();
        owner
    }

    fn assert_cast(
        hit: Option<Cast2dHit>,
        target: Ray2dTarget,
        owner: NodeId,
        fraction: f64,
        normal: [f64; 2],
        point: [f64; 2],
    ) -> Cast2dHit {
        let hit = hit.expect("expected a sweep hit");
        assert_eq!(hit.target, target);
        assert_eq!(hit.owner, Some(owner));
        assert!(
            (hit.fraction - fraction).abs() < 1e-9,
            "fraction={} expected={fraction}",
            hit.fraction
        );
        assert!(
            (hit.normal[0].hypot(hit.normal[1]) - 1.0).abs() < 1e-9,
            "normal={:?}",
            hit.normal
        );
        for axis in 0..2 {
            assert!(
                (hit.normal[axis] - normal[axis]).abs() < 1e-9,
                "normal={:?} expected={normal:?}",
                hit.normal
            );
            assert!(
                (hit.point[axis] - point[axis]).abs() < 1e-6,
                "point={:?} expected={point:?}",
                hit.point
            );
        }
        hit
    }

    #[test]
    fn sweep_box_hits_static_and_dynamic_targets() {
        let mut scene = SceneGraph::new(4);
        let static_target = add_static_box(&mut scene, [5.0, 0.0], [2.0; 2]);
        let dynamic_target = add_rigid_box(&mut scene, [20.0, 0.0], [2.0; 2]);
        let physics = Scene2dPhysics::build(&scene, 4).unwrap();

        let hit = assert_cast(
            physics
                .sweep_box([-5.0, 0.0], [1.0; 2], [10.0, 0.0])
                .unwrap(),
            Ray2dTarget::Static,
            static_target,
            0.8,
            [-1.0, 0.0],
            [4.0, 0.0],
        );
        assert_eq!(hit.fraction, 0.8);
        // Approaching diagonally still hits the flat left face of the target.
        assert_cast(
            physics
                .sweep_box([-5.0, -0.5], [1.0; 2], [10.0, 1.0])
                .unwrap(),
            Ray2dTarget::Static,
            static_target,
            0.8,
            [-1.0, 0.0],
            [4.0, 0.3],
        );
        assert_cast(
            physics
                .sweep_box([10.0, 0.0], [1.0; 2], [10.0, 0.0])
                .unwrap(),
            Ray2dTarget::Body(dynamic_target),
            dynamic_target,
            0.8,
            [-1.0, 0.0],
            [19.0, 0.0],
        );
        assert!(
            physics
                .sweep_box([-5.0, 0.0], [1.0; 2], [1.0, 0.0])
                .unwrap()
                .is_none()
        );
        assert!(
            physics
                .sweep_box([100.0, 100.0], [1.0; 2], [1.0, 0.0])
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn sweep_circle_hits_static_and_dynamic_targets() {
        let mut scene = SceneGraph::new(4);
        let static_target = add_static_box(&mut scene, [5.0, 0.0], [2.0; 2]);
        let dynamic_target = add_rigid_box(&mut scene, [20.0, 0.0], [2.0; 2]);
        let physics = Scene2dPhysics::build(&scene, 4).unwrap();

        assert_cast(
            physics.sweep_circle([-5.0, 0.0], 0.5, [10.0, 0.0]).unwrap(),
            Ray2dTarget::Static,
            static_target,
            0.85,
            [-1.0, 0.0],
            [4.0, 0.0],
        );
        assert_cast(
            physics.sweep_circle([10.0, 0.0], 0.5, [10.0, 0.0]).unwrap(),
            Ray2dTarget::Body(dynamic_target),
            dynamic_target,
            0.85,
            [-1.0, 0.0],
            [19.0, 0.0],
        );
        assert!(
            physics
                .sweep_circle([-5.0, 0.0], 0.5, [1.0, 0.0])
                .unwrap()
                .is_none()
        );
        assert!(
            physics
                .sweep_circle([100.0, 100.0], 1.0, [1.0, 0.0])
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn sweep_initial_overlap_and_start_touching_hit_at_zero() {
        let mut scene = SceneGraph::new(4);
        let target = add_static_box(&mut scene, [0.0; 2], [2.0; 2]);
        let physics = Scene2dPhysics::build(&scene, 4).unwrap();

        // Face contact moving away still reports an immediate hit.
        let hit = assert_cast(
            physics.sweep_box([2.0, 0.0], [1.0; 2], [3.0, 0.0]).unwrap(),
            Ray2dTarget::Static,
            target,
            0.0,
            [1.0, 0.0],
            [1.0, 0.0],
        );
        assert_eq!(hit.fraction, 0.0);
        assert_cast(
            physics
                .sweep_box([2.0, 0.0], [1.0; 2], [-3.0, 0.0])
                .unwrap(),
            Ray2dTarget::Static,
            target,
            0.0,
            [1.0, 0.0],
            [1.0, 0.0],
        );
        // Corner contact uses the radial target-corner normal.
        assert_cast(
            physics.sweep_box([2.0, 2.0], [1.0; 2], [1.0, 1.0]).unwrap(),
            Ray2dTarget::Static,
            target,
            0.0,
            [DIAGONAL, DIAGONAL],
            [1.0, 1.0],
        );
        // Circle face and corner contacts.
        assert_cast(
            physics.sweep_circle([1.5, 0.0], 0.5, [3.0, 0.0]).unwrap(),
            Ray2dTarget::Static,
            target,
            0.0,
            [1.0, 0.0],
            [1.0, 0.0],
        );
        assert_cast(
            physics
                .sweep_circle(
                    [1.0 + 0.5 * DIAGONAL, 1.0 + 0.5 * DIAGONAL],
                    0.5,
                    [1.0, 0.0],
                )
                .unwrap(),
            Ray2dTarget::Static,
            target,
            0.0,
            [DIAGONAL, DIAGONAL],
            [1.0, 1.0],
        );
        // Deep interior overlap picks the minimum-penetration axis (+x tie).
        assert_cast(
            physics.sweep_box([0.0; 2], [0.25; 2], [2.0, 0.0]).unwrap(),
            Ray2dTarget::Static,
            target,
            0.0,
            [1.0, 0.0],
            [0.0; 2],
        );
        assert_cast(
            physics.sweep_circle([0.0; 2], 0.25, [2.0, 0.0]).unwrap(),
            Ray2dTarget::Static,
            target,
            0.0,
            [1.0, 0.0],
            [0.0; 2],
        );
    }

    #[test]
    fn sweep_zero_displacement_is_a_stationary_probe() {
        let mut scene = SceneGraph::new(4);
        let target = add_static_box(&mut scene, [0.0; 2], [2.0; 2]);
        let physics = Scene2dPhysics::build(&scene, 4).unwrap();
        assert_eq!(
            physics
                .overlap_box([0.0; 2], [0.25; 2], 8)
                .unwrap()
                .first()
                .copied(),
            Some(Overlap2dHit {
                target: Ray2dTarget::Static,
                owner: Some(target),
            })
        );
        assert_cast(
            physics.sweep_box([0.0; 2], [0.25; 2], [0.0; 2]).unwrap(),
            Ray2dTarget::Static,
            target,
            0.0,
            [1.0, 0.0],
            [0.0; 2],
        );
        assert_cast(
            physics.sweep_circle([0.0; 2], 0.25, [0.0; 2]).unwrap(),
            Ray2dTarget::Static,
            target,
            0.0,
            [1.0, 0.0],
            [0.0; 2],
        );
        assert!(
            physics
                .sweep_box([-10.0, 0.0], [1.0; 2], [0.0; 2])
                .unwrap()
                .is_none()
        );
        assert!(
            physics
                .sweep_circle([-10.0, 0.0], 0.5, [0.0; 2])
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn sweep_box_tolerance_band_is_pinned() {
        let mut scene = SceneGraph::new(4);
        let target = add_static_box(&mut scene, [0.0; 2], [2.0; 2]);
        let physics = Scene2dPhysics::build(&scene, 4).unwrap();
        // Exact contact at the end and at the midpoint keeps exact fractions.
        let hit = assert_cast(
            physics
                .sweep_box([-5.0, 0.0], [1.0; 2], [3.0, 0.0])
                .unwrap(),
            Ray2dTarget::Static,
            target,
            1.0,
            [-1.0, 0.0],
            [-1.0, 0.0],
        );
        assert_eq!(hit.fraction, 1.0);
        let hit = assert_cast(
            physics
                .sweep_box([-5.0, 0.0], [1.0; 2], [6.0, 0.0])
                .unwrap(),
            Ray2dTarget::Static,
            target,
            0.5,
            [-1.0, 0.0],
            [-1.0, 0.0],
        );
        assert_eq!(hit.fraction, 0.5);
        // A sub-tolerance shortfall still counts; an above-band gap misses.
        assert_cast(
            physics
                .sweep_box([-5.0, 0.0], [1.0; 2], [3.0 - 5.0e-15, 0.0])
                .unwrap(),
            Ray2dTarget::Static,
            target,
            1.0,
            [-1.0, 0.0],
            [-1.0, 0.0],
        );
        assert!(
            physics
                .sweep_box([-5.0, 0.0], [1.0; 2], [3.0 - 1.0e-12, 0.0])
                .unwrap()
                .is_none()
        );
        // Initial contact within the band is immediate; above-band is clear.
        assert_cast(
            physics
                .sweep_box([-2.0 - 5.0e-15, 0.0], [1.0; 2], [0.0; 2])
                .unwrap(),
            Ray2dTarget::Static,
            target,
            0.0,
            [-1.0, 0.0],
            [-1.0, 0.0],
        );
        assert!(
            physics
                .sweep_box([-2.0 - 1.0e-12, 0.0], [1.0; 2], [0.0; 2])
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn sweep_circle_tolerance_band_is_pinned() {
        let mut scene = SceneGraph::new(4);
        let target = add_static_box(&mut scene, [0.0; 2], [2.0; 2]);
        let physics = Scene2dPhysics::build(&scene, 4).unwrap();
        let hit = assert_cast(
            physics.sweep_circle([-5.0, 0.0], 0.5, [3.5, 0.0]).unwrap(),
            Ray2dTarget::Static,
            target,
            1.0,
            [-1.0, 0.0],
            [-1.0, 0.0],
        );
        assert_eq!(hit.fraction, 1.0);
        assert_cast(
            physics
                .sweep_circle([-5.0, 0.0], 0.5, [3.5 - 5.0e-15, 0.0])
                .unwrap(),
            Ray2dTarget::Static,
            target,
            1.0,
            [-1.0, 0.0],
            [-1.0, 0.0],
        );
        assert!(
            physics
                .sweep_circle([-5.0, 0.0], 0.5, [3.5 - 1.0e-12, 0.0])
                .unwrap()
                .is_none()
        );
        assert_cast(
            physics
                .sweep_circle([-1.5 - 5.0e-15, 0.0], 0.5, [0.0; 2])
                .unwrap(),
            Ray2dTarget::Static,
            target,
            0.0,
            [-1.0, 0.0],
            [-1.0, 0.0],
        );
        assert!(
            physics
                .sweep_circle([-1.5 - 1.0e-12, 0.0], 0.5, [0.0; 2])
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn sweep_diagonal_and_graze_normals_are_pinned() {
        let mut scene = SceneGraph::new(8);
        let origin_target = add_static_box(&mut scene, [0.0; 2], [2.0; 2]);
        let physics = Scene2dPhysics::build(&scene, 8).unwrap();
        // Box diagonal corner contact: target corner (-1,-1) at t = 0.75.
        let hit = assert_cast(
            physics
                .sweep_box([-5.0, -5.0], [1.0; 2], [4.0, 4.0])
                .unwrap(),
            Ray2dTarget::Static,
            origin_target,
            0.75,
            [-DIAGONAL, -DIAGONAL],
            [-1.0, -1.0],
        );
        assert_eq!(hit.fraction, 0.75);
        // Circle diagonal corner contact: radius 1 touches (-1,-1).
        let fraction = (4.0 - DIAGONAL) / 5.0;
        assert_cast(
            physics.sweep_circle([-5.0, -5.0], 1.0, [5.0, 5.0]).unwrap(),
            Ray2dTarget::Static,
            origin_target,
            fraction,
            [-DIAGONAL, -DIAGONAL],
            [-1.0, -1.0],
        );
        // Above-band corner graze misses; sub-tolerance corner graze hits.
        assert!(
            physics
                .sweep_box([-5.0, 2.0 + 1.0e-12], [1.0; 2], [10.0, 0.0])
                .unwrap()
                .is_none()
        );
        assert_cast(
            physics
                .sweep_box([-5.0, 2.0 + 5.0e-15], [1.0; 2], [10.0, 0.0])
                .unwrap(),
            Ray2dTarget::Static,
            origin_target,
            0.3,
            [-DIAGONAL, DIAGONAL],
            [-1.0, 1.0],
        );

        let mut corner_scene = SceneGraph::new(4);
        let corner_target = add_static_box(&mut corner_scene, [1.0, 1.0], [2.0; 2]);
        let corner_physics = Scene2dPhysics::build(&corner_scene, 4).unwrap();
        // Box grazes the corner (2,2) of the second target at t = 0.5.
        let hit = assert_cast(
            corner_physics
                .sweep_box([4.0, 2.0], [1.0; 2], [-2.0, 2.0])
                .unwrap(),
            Ray2dTarget::Static,
            corner_target,
            0.5,
            [DIAGONAL, DIAGONAL],
            [2.0, 2.0],
        );
        assert_eq!(hit.fraction, 0.5);
        // Circle grazes the same corner (2,2) while approaching along -x.
        assert_cast(
            corner_physics
                .sweep_circle([3.5, 2.0], 1.0, [-2.0, 0.0])
                .unwrap(),
            Ray2dTarget::Static,
            corner_target,
            0.25,
            [1.0, 0.0],
            [2.0, 2.0],
        );
    }

    #[test]
    fn sweep_ordering_and_tie_breaks_are_deterministic() {
        // Nearest target wins even though statics are visited first.
        let mut scene = SceneGraph::new(4);
        let _far_static = add_static_box(&mut scene, [10.0, 0.0], [2.0; 2]);
        let near_dynamic = add_rigid_box(&mut scene, [2.0, 0.0], [2.0; 2]);
        let physics = Scene2dPhysics::build(&scene, 4).unwrap();
        let horizon = physics
            .sweep_box([-5.0, 0.0], [1.0; 2], [20.0, 0.0])
            .unwrap();
        assert_cast(
            horizon,
            Ray2dTarget::Body(near_dynamic),
            near_dynamic,
            0.25,
            [-1.0, 0.0],
            [1.0, 0.0],
        );
        assert_cast(
            physics.sweep_circle([-5.0, 0.0], 0.5, [20.0, 0.0]).unwrap(),
            Ray2dTarget::Body(near_dynamic),
            near_dynamic,
            0.275,
            [-1.0, 0.0],
            [1.0, 0.0],
        );

        // Equal fractions tie-break statics first, then build/storage order.
        let mut tie_scene = SceneGraph::new(8);
        let _dynamic_first = add_rigid_box(&mut tie_scene, [5.0, 0.0], [2.0; 2]);
        let static_first = add_static_box(&mut tie_scene, [5.0, 0.0], [2.0; 2]);
        let _static_second = add_static_box(&mut tie_scene, [5.0, 0.0], [2.0; 2]);
        let _dynamic_second = add_rigid_box(&mut tie_scene, [5.0, 0.0], [2.0; 2]);
        let tie_physics = Scene2dPhysics::build(&tie_scene, 8).unwrap();
        assert_cast(
            tie_physics
                .sweep_box([-5.0, 0.0], [1.0; 2], [10.0, 0.0])
                .unwrap(),
            Ray2dTarget::Static,
            static_first,
            0.8,
            [-1.0, 0.0],
            [4.0, 0.0],
        );
        assert_cast(
            tie_physics
                .sweep_circle([-5.0, 0.0], 0.5, [10.0, 0.0])
                .unwrap(),
            Ray2dTarget::Static,
            static_first,
            0.85,
            [-1.0, 0.0],
            [4.0, 0.0],
        );
        assert_cast(
            tie_physics
                .sweep_box([5.0, 0.0], [1.0; 2], [0.0; 2])
                .unwrap(),
            Ray2dTarget::Static,
            static_first,
            0.0,
            [1.0, 0.0],
            [5.0, 0.0],
        );
    }

    #[test]
    fn sweep_queries_follow_accepted_solver_state() {
        let mut scene = SceneGraph::new(4);
        let body = add_rigid_box(&mut scene, [0.0; 2], [2.0; 2]);
        let mut physics = Scene2dPhysics::build(&scene, 4).unwrap();
        assert_cast(
            physics
                .sweep_box([-5.0, 0.0], [1.0; 2], [10.0, 0.0])
                .unwrap(),
            Ray2dTarget::Body(body),
            body,
            0.3,
            [-1.0, 0.0],
            [-1.0, 0.0],
        );
        assert!(physics.set_translation(body, [20.0, 0.0]).unwrap());
        assert!(
            physics
                .sweep_box([-5.0, 0.0], [1.0; 2], [10.0, 0.0])
                .unwrap()
                .is_none()
        );
        assert_cast(
            physics
                .sweep_box([10.0, 0.0], [1.0; 2], [10.0, 0.0])
                .unwrap(),
            Ray2dTarget::Body(body),
            body,
            0.8,
            [-1.0, 0.0],
            [19.0, 0.0],
        );
        assert_cast(
            physics.sweep_circle([10.0, 0.0], 0.5, [10.0, 0.0]).unwrap(),
            Ray2dTarget::Body(body),
            body,
            0.85,
            [-1.0, 0.0],
            [19.0, 0.0],
        );
        assert!(physics.set_linear_velocity(body, [2.0, 0.0]).unwrap());
        physics.step(&mut scene, [0.0; 2], 1.0, 4).unwrap();
        let (moved, _) = physics.body_state(body).unwrap();
        assert!((moved[0] - 22.0).abs() < 1e-6, "moved={moved:?}");
        assert_cast(
            physics
                .sweep_box([10.0, 0.0], [1.0; 2], [12.0, 0.0])
                .unwrap(),
            Ray2dTarget::Body(body),
            body,
            10.0 / 12.0,
            [-1.0, 0.0],
            [21.0, 0.0],
        );
        assert_cast(
            physics.sweep_circle([10.0, 0.0], 0.5, [12.0, 0.0]).unwrap(),
            Ray2dTarget::Body(body),
            body,
            10.5 / 12.0,
            [-1.0, 0.0],
            [21.0, 0.0],
        );
        assert!(
            physics
                .sweep_box([10.0, 0.0], [1.0; 2], [9.0, 0.0])
                .unwrap()
                .is_none()
        );
    }

    fn assert_rejected_sweeps(physics: &Scene2dPhysics) {
        let above = 1_000_000.000_001_f64;
        for center in [
            [f64::NAN, 0.0],
            [0.0, f64::INFINITY],
            [0.0, f64::NEG_INFINITY],
        ] {
            assert!(physics.sweep_box(center, [1.0; 2], [1.0, 0.0]).is_err());
            assert!(physics.sweep_circle(center, 1.0, [1.0, 0.0]).is_err());
        }
        for half_extents in [
            [0.0, 1.0],
            [-1.0, 1.0],
            [1.0, f64::NAN],
            [1.0, f64::INFINITY],
            [f64::NEG_INFINITY, 1.0],
        ] {
            assert!(
                physics
                    .sweep_box([0.0; 2], half_extents, [1.0, 0.0])
                    .is_err()
            );
        }
        for radius in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(physics.sweep_circle([0.0; 2], radius, [1.0, 0.0]).is_err());
        }
        for axis in 0..2 {
            let mut center = [0.0; 2];
            for value in [above, -above, 1e7, 1e300, 1e308, f64::MAX, f64::MIN] {
                center[axis] = value;
                assert!(physics.sweep_box(center, [1.0; 2], [1.0, 0.0]).is_err());
                assert!(physics.sweep_circle(center, 1.0, [1.0, 0.0]).is_err());
            }
            let mut half_extents = [1.0; 2];
            for value in [above, 1e308, f64::MAX] {
                half_extents[axis] = value;
                assert!(
                    physics
                        .sweep_box([0.0; 2], half_extents, [1.0, 0.0])
                        .is_err()
                );
            }
            let mut displacement = [1.0, 0.0];
            for value in [
                f64::NAN,
                f64::INFINITY,
                f64::NEG_INFINITY,
                above,
                -above,
                1e7,
                1e300,
                1e308,
                f64::MAX,
                f64::MIN,
            ] {
                displacement[axis] = value;
                assert!(physics.sweep_box([0.0; 2], [1.0; 2], displacement).is_err());
                assert!(physics.sweep_circle([0.0; 2], 1.0, displacement).is_err());
            }
        }
        for value in [above, 1e308, f64::MAX] {
            assert!(physics.sweep_circle([0.0; 2], value, [1.0, 0.0]).is_err());
        }
    }

    #[test]
    fn sweep_validation_bounds_and_state() {
        let empty = SceneGraph::new(1);
        let empty_physics = Scene2dPhysics::build(&empty, 8).unwrap();
        assert_rejected_sweeps(&empty_physics);
        let bound = 1e6_f64;
        // Exact bound accepted in every field; zero displacement is allowed.
        assert!(
            empty_physics
                .sweep_box([bound, -bound], [bound; 2], [bound, -bound])
                .unwrap()
                .is_none()
        );
        assert!(
            empty_physics
                .sweep_circle([bound, -bound], bound, [bound, -bound])
                .unwrap()
                .is_none()
        );
        assert!(
            empty_physics
                .sweep_box([0.0; 2], [1.0; 2], [0.0; 2])
                .unwrap()
                .is_none()
        );
        assert!(
            empty_physics
                .sweep_circle([0.0; 2], 1.0, [0.0; 2])
                .unwrap()
                .is_none()
        );

        let mut scene = SceneGraph::new(8);
        let target = add_static_box(&mut scene, [0.0; 2], [2.0; 2]);
        let body = add_rigid_box(&mut scene, [0.0; 2], [2.0; 2]);
        let physics = Scene2dPhysics::build(&scene, 8).unwrap();
        // Far small sweeps at the bound miss: tolerance is finite, not inf.
        assert!(
            physics
                .sweep_box([bound, 0.0], [1.0; 2], [-1.0, 0.0])
                .unwrap()
                .is_none()
        );
        assert!(
            physics
                .sweep_circle([bound, 0.0], 0.5, [-1.0, 0.0])
                .unwrap()
                .is_none()
        );
        // A boundary sweep that reaches the origin target still hits.
        assert_cast(
            physics
                .sweep_box([bound, 0.0], [1.0; 2], [-bound, 0.0])
                .unwrap(),
            Ray2dTarget::Static,
            target,
            0.999_998,
            [1.0, 0.0],
            [1.0, 0.0],
        );
        assert_cast(
            physics
                .sweep_circle([bound, 0.0], 0.5, [-bound, 0.0])
                .unwrap(),
            Ray2dTarget::Static,
            target,
            0.999_998_5,
            [1.0, 0.0],
            [1.0, 0.0],
        );

        let before = physics.body_state(body);
        assert!(
            physics
                .sweep_box([0.0; 2], [1.0; 2], [f64::NAN, 0.0])
                .is_err()
        );
        assert!(physics.sweep_box([1e7, 0.0], [1.0; 2], [1.0, 0.0]).is_err());
        assert!(physics.sweep_circle([0.0; 2], 1e7, [1.0, 0.0]).is_err());
        assert_eq!(physics.body_state(body), before);
    }

    #[test]
    fn sweep_extreme_targets_do_not_false_positive() {
        let mut extreme_scene = SceneGraph::new(4);
        let extreme_body = add_rigid_box(&mut extreme_scene, [0.0; 2], [2.0; 2]);
        let mut extreme_physics = Scene2dPhysics::build(&extreme_scene, 4).unwrap();
        for coordinate in [1e300_f64, f64::MAX, f64::MIN] {
            assert!(
                extreme_physics
                    .set_translation(extreme_body, [coordinate, 0.0])
                    .unwrap()
            );
            assert!(
                extreme_physics
                    .sweep_box([0.0; 2], [1.0; 2], [1.0, 0.0])
                    .unwrap()
                    .is_none()
            );
            assert!(
                extreme_physics
                    .sweep_circle([0.0; 2], 1.0, [1.0, 0.0])
                    .unwrap()
                    .is_none()
            );
        }
    }

    #[test]
    fn sweep_tie_band_and_overlap_raycast_regression() {
        let mut scene = SceneGraph::new(4);
        let owner = scene.spawn(None, body_transform_2d([0.0; 2])).unwrap();
        let mut best = None;
        let base = Cast2dHit {
            target: Ray2dTarget::Static,
            owner: Some(owner),
            fraction: 0.5,
            normal: [1.0, 0.0],
            point: [0.0; 2],
        };
        consider_sweep_hit(&mut best, base);
        // Inside the tie band the earlier target is kept.
        consider_sweep_hit(
            &mut best,
            Cast2dHit {
                fraction: 0.5 + 5.0e-15,
                target: Ray2dTarget::Body(owner),
                ..base
            },
        );
        assert_eq!(best.unwrap().target, Ray2dTarget::Static);
        // A clear improvement replaces the earlier target.
        consider_sweep_hit(
            &mut best,
            Cast2dHit {
                fraction: 0.5 - 1.0e-6,
                target: Ray2dTarget::Body(owner),
                ..base
            },
        );
        assert_eq!(best.unwrap().target, Ray2dTarget::Body(owner));
        assert!((best.unwrap().fraction - (0.5 - 1.0e-6)).abs() < 1e-12);

        let mut regression_scene = SceneGraph::new(4);
        let _floor = add_static_box(&mut regression_scene, [0.0, -0.5], [10.0, 1.0]);
        let body = add_rigid_box(&mut regression_scene, [0.0, 2.0], [1.0, 1.0]);
        let physics = Scene2dPhysics::build(&regression_scene, 4).unwrap();
        let overlap_box = physics.overlap_box([0.0; 2], [0.5; 2], 8).unwrap();
        let overlap_circle = physics.overlap_circle([0.0; 2], 0.5, 8).unwrap();
        let ray = physics.raycast([0.0, 5.0], [0.0, -1.0], 100.0).unwrap();
        let state = physics.body_state(body);
        assert!(
            physics
                .sweep_box([0.0, 5.0], [1.0; 2], [0.0, -10.0])
                .unwrap()
                .is_some()
        );
        assert!(
            physics
                .sweep_circle([0.0, 5.0], 0.5, [0.0, -10.0])
                .unwrap()
                .is_some()
        );
        assert!(
            physics
                .sweep_box([100.0, 100.0], [1.0; 2], [1.0, 0.0])
                .unwrap()
                .is_none()
        );
        assert!(
            physics
                .sweep_box([f64::NAN, 0.0], [1.0; 2], [1.0, 0.0])
                .is_err()
        );
        assert_eq!(
            physics.overlap_box([0.0; 2], [0.5; 2], 8).unwrap(),
            overlap_box
        );
        assert_eq!(
            physics.overlap_circle([0.0; 2], 0.5, 8).unwrap(),
            overlap_circle
        );
        assert_eq!(
            physics.raycast([0.0, 5.0], [0.0, -1.0], 100.0).unwrap(),
            ray
        );
        assert_eq!(physics.body_state(body), state);
    }
}
