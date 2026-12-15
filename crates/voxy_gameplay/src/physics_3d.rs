//! Scene binding for the bounded 3D rigid-body solver.
//!
//! A body is a root node; its local translation is the body centre and its
//! X/Y/Z scale multiplies the configured size. Dynamic spheres also carry
//! angular state: their local rotation is the published unit orientation and
//! is written back after a tick when it changed. Axis-aligned boxes, vertical
//! capsules and rigid composites remain translation-only: their local rotation
//! must be identity because their contacts stay axis-aligned, and angular
//! commands do not apply to them. Inactive nodes are excluded at build time;
//! rebuild after changing activity or topology.
mod angular;
mod constraints;
use crate::{GameplayError, body_checkpoint};
use glam::{Quat, Vec3};
use physics::capsule_3d::{CapsuleBody3D, StaticCapsule3D as PhysicsStaticCapsule3D};
use physics::linear_3d;
use physics::rigid_3d::{Body3D, StaticBox3D};
use physics::sphere_3d::{SphereBody3D, StaticSphere3D as PhysicsStaticSphere3D};
use physics::triangle_3d::StaticTriangle3D;
use serde::{Deserialize, Serialize};
use voxy_scene::{NodeId, ObjectId, SceneGraph};

#[cfg(test)]
mod continuation;
pub(crate) mod cross;

pub const MAX_3D_BODIES: usize = physics::rigid_3d::MAX_BODIES_3D;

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
    body: Body3D,
}

#[derive(Debug)]
struct SceneSphere3 {
    owner: NodeId,
    body: SphereBody3D,
}

#[derive(Debug)]
struct SceneCapsule3 {
    owner: NodeId,
    body: CapsuleBody3D,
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
    statics: Vec<StaticBox3D>,
    static_owners: Vec<NodeId>,
    spheres: Vec<SceneSphere3>,
    sphere_statics: Vec<PhysicsStaticSphere3D>,
    sphere_static_owners: Vec<NodeId>,
    capsules: Vec<SceneCapsule3>,
    capsule_statics: Vec<PhysicsStaticCapsule3D>,
    capsule_static_owners: Vec<NodeId>,
    triangles: Vec<StaticTriangle3D>,
    triangle_owners: Vec<NodeId>,
    groups: Vec<CompositeGroup>,
    joints: Vec<constraints::Joint>,
    scene: voxy_scene::SceneId,
    bindings: crate::body_bindings::Bindings,
}

impl Scene3dPhysics {
    /// Samples active root bodies and static boxes, without dynamic joints.
    /// Rebuild after changing the scene topology, activity or authored body sizes.
    /// # Errors
    /// Rejects malformed descriptors, non-root boxes/capsules/composites,
    /// rotated boxes/capsules/composites, capacity overflow and non-finite
    /// transforms. A dynamic sphere's local rotation is read as its orientation.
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
        let mut bodies = dynamic_boxes(scene, max_bodies)?;
        let (mut statics, mut static_owners) = (Vec::new(), Vec::new());
        let mut spheres = Vec::new();
        let (mut sphere_statics, mut sphere_static_owners) = (Vec::new(), Vec::new());
        let mut capsules = Vec::new();
        let (mut capsule_statics, mut capsule_static_owners) = (Vec::new(), Vec::new());
        let (mut triangles, mut triangle_owners) = (Vec::new(), Vec::new());
        let mut groups = Vec::new();
        collect_spheres(
            scene,
            max_bodies,
            bodies.len() + statics.len(),
            &mut spheres,
            &mut sphere_statics,
            &mut sphere_static_owners,
        )?;
        collect_capsules(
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
        collect_rigid_composites(scene, box_limit, &mut bodies, &mut groups)?;
        cross::collect_triangles(scene, &mut triangles, &mut triangle_owners)?;
        for (owner, body) in scene.components::<StaticBody3D>() {
            if !body.valid() {
                return Err("invalid game.static-body-3d.v1 descriptor".into());
            }
            if !scene.active_in_hierarchy(owner)? {
                continue;
            }
            if bodies.len() + statics.len() >= box_limit {
                return Err("3D physics capacity exceeded".into());
            }
            let local = scene.local(owner)?;
            let (center, half_extents) = body_geometry(scene, owner, local, body.size)?;
            statics.push(
                StaticBox3D::new(
                    center,
                    half_extents,
                    f64::from(body.restitution),
                    f64::from(body.friction),
                )
                .map_err(|error| error.to_string())?,
            );
            static_owners.push(owner);
        }
        collect_composite_statics(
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
            scene: scene.identity(),
            bindings: crate::body_bindings::Bindings::spatial(scene, max_bodies)?,
        };
        state.bind(scene, resolve)?;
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
        Ok(Some(next))
    }

    /// Preserve exact centres, velocities, sphere angular state, sleep, mass and
    /// material by owner. Checkpoints containing dynamic spheres are written as
    /// version 3; box-only or capsule-only checkpoints stay version 2. Old
    /// version 1 and 2 saves are still accepted by [`Scene3dPhysics::restore`].
    /// # Errors
    /// Rejects unidentifiable bodies and invalid solver state.
    pub fn checkpoint(
        &self,
        identify: impl Fn(NodeId) -> Option<ObjectId>,
    ) -> Result<Scene3dPhysicsCheckpoint, GameplayError> {
        let bodies =
            body_checkpoint::capture(self.bodies.iter().map(|b| (b.owner, b.body)), &identify)?;
        let spheres =
            body_checkpoint::capture(self.spheres.iter().map(|b| (b.owner, b.body)), &identify)?;
        let capsules =
            body_checkpoint::capture(self.capsules.iter().map(|b| (b.owner, b.body)), &identify)?;

        let version = if bodies.is_empty() && spheres.is_empty() && capsules.is_empty() {
            1
        } else if spheres.is_empty() {
            2
        } else {
            3
        };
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
        Ok(())
    }

    /// Verify both participants of a scene save after staging solver state.
    /// Standalone solver rollback may legitimately precede a scene rewind.
    /// # Errors
    /// Rejects a missing owner, foreign scene or different published centre.
    pub fn validate_scene_positions(&self, scene: &SceneGraph) -> Result<(), GameplayError> {
        self.ensure_scene(scene)?;
        let singles = self.bodies[..self.single_boxes()]
            .iter()
            .map(|b| (b.owner, b.body.center));
        let spheres = self.spheres.iter().map(|s| (s.owner, s.body.center));
        let capsules = self.capsules.iter().map(|c| (c.owner, c.body.center));
        for (owner, center) in singles.chain(spheres).chain(capsules) {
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

    /// Copies authored/edited root translations into the solver before a step.
    /// Sphere angular state is owned by the solver and is not read from the
    /// scene here; use the angular commands to change it.
    /// # Errors
    /// Rejects a scene-generation mismatch, missing owners or non-finite transforms.
    pub fn sync_from_scene(&mut self, scene: &SceneGraph) -> Result<(), GameplayError> {
        self.ensure_scene(scene)?;
        let mut centers =
            Vec::with_capacity(self.bodies.len() + self.spheres.len() + self.capsules.len());
        for owner in self.owners() {
            centers.push(scene.local_translation_f64(owner)?);
        }
        let singles = self.single_boxes();
        let mut positions = centers.into_iter();
        for (entry, pos) in self.bodies[..singles].iter_mut().zip(positions.by_ref()) {
            entry.body.center = pos.to_array();
        }
        for (group, pos) in self.groups.iter().zip(positions.by_ref()) {
            for (&i, &offset) in group.body_indices.iter().zip(&group.offsets) {
                self.bodies[i].body.center = (pos + glam::DVec3::from_array(offset)).to_array();
            }
        }
        for (entry, pos) in self.spheres.iter_mut().zip(positions.by_ref()) {
            entry.body.center = pos.to_array();
        }
        for (entry, pos) in self.capsules.iter_mut().zip(positions) {
            entry.body.center = pos.to_array();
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
        let mut bodies: Vec<Body3D> = self.bodies.iter().map(|body| body.body).collect();
        let mut spheres: Vec<_> = self.spheres.iter().map(|entry| entry.body).collect();
        let mut capsules: Vec<_> = self.capsules.iter().map(|entry| entry.body).collect();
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
                boxes: &self.statics,
                spheres: &self.sphere_statics,
                capsules: &self.capsule_statics,
                triangles: &self.triangles,
            },
            gravity,
            dt,
            iterations,
            &links,
        )
        .map_err(|e| e.to_string())?;
        self.publish(scene, bodies, spheres, capsules)
    }

    fn publish(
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
                let target = sphere_rotation(body.orientation)?;
                let local = scene.local(entry.owner)?;
                Ok((!same_sphere_rotation(body.orientation, local.rotation)).then_some(target))
            })
            .collect::<Result<Vec<_>, GameplayError>>()?;
        // The builder appends each compound's parts after the individual boxes.
        let singles = self.single_boxes();
        for (entry, b) in self.bodies.iter().zip(&bodies[..singles]) {
            stage(entry.owner, b.center, b.velocity)?;
        }
        for group in &self.groups {
            let (center, velocity, _) = group.state(|i| bodies[i]);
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
            entry.body = b;
        }
        for (entry, b) in self.spheres.iter_mut().zip(spheres) {
            entry.body = b;
        }
        for (entry, b) in self.capsules.iter_mut().zip(capsules) {
            entry.body = b;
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
    fn validate_parts(&self, bodies: &[Body3D]) -> Result<(), GameplayError> {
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
    fn state(&self, at: impl Fn(usize) -> Body3D) -> ([f64; 3], [f64; 3], bool) {
        let mut center = [0.; 3];
        let mut velocity = [0.; 3];
        let mut sleeping = true;
        for (&index, offset) in self.body_indices.iter().zip(&self.offsets) {
            let b = at(index);
            for axis in 0..3 {
                center[axis] += b.center[axis] - offset[axis];
                velocity[axis] += b.velocity[axis];
            }
            sleeping &= b.sleeping;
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

fn sphere_rotation(orientation: [f64; 4]) -> Result<Quat, GameplayError> {
    let raw = Quat::from_xyzw(
        orientation[0] as f32,
        orientation[1] as f32,
        orientation[2] as f32,
        orientation[3] as f32,
    );
    if !raw.is_finite() || raw.length_squared() == 0.0 {
        return Err("invalid 3D sphere orientation".into());
    }
    Ok(raw.normalize())
}

/// f32 scene rotations cannot represent every f64 orientation bit. Treat a
/// difference below the published precision as unchanged so a resting sphere
/// does not rewrite its scene node every tick.
fn same_sphere_rotation(orientation: [f64; 4], local: Quat) -> bool {
    let dot = orientation[0] * f64::from(local.x)
        + orientation[1] * f64::from(local.y)
        + orientation[2] * f64::from(local.z)
        + orientation[3] * f64::from(local.w);
    (1.0 - dot.abs()) <= 1e-12
}

fn dynamic_boxes(scene: &SceneGraph, max_bodies: usize) -> Result<Vec<SceneBody3>, GameplayError> {
    let mut bodies = Vec::new();
    for (owner, body) in scene.components::<RigidBody3D>() {
        if !body.valid() {
            return Err("invalid game.rigid-body-3d.v1 descriptor".into());
        }
        if !scene.active_in_hierarchy(owner)? {
            continue;
        }
        if bodies.len() >= max_bodies.min(MAX_3D_BODIES) {
            return Err("3D physics capacity exceeded".into());
        }
        let local = scene.local(owner)?;
        let (center, half_extents) = body_geometry(scene, owner, local, body.size)?;
        let body = Body3D::new(
            center,
            half_extents,
            f64::from(body.mass),
            f64::from(body.restitution),
            f64::from(body.friction),
        )
        .map_err(|error| error.to_string())?;
        bodies.push(SceneBody3 { owner, body });
    }
    Ok(bodies)
}

fn collect_spheres(
    scene: &SceneGraph,
    max_bodies: usize,
    used: usize,
    spheres: &mut Vec<SceneSphere3>,
    sphere_statics: &mut Vec<PhysicsStaticSphere3D>,
    owners: &mut Vec<NodeId>,
) -> Result<(), GameplayError> {
    for (owner, body) in scene.components::<RigidSphere3D>() {
        if !body.valid() {
            return Err("invalid game.rigid-sphere-3d.v1 descriptor".into());
        }
        if !scene.active_in_hierarchy(owner)? {
            continue;
        }
        if used + spheres.len() + sphere_statics.len() >= max_bodies.min(MAX_3D_BODIES) {
            return Err("3D physics capacity exceeded".into());
        }
        let local = scene.local(owner)?;
        let center = sphere_center(scene, owner, local)?;
        let mut body = SphereBody3D::new(
            center,
            f64::from(body.radius) * f64::from(local.scale.x),
            f64::from(body.mass),
            f64::from(body.restitution),
            f64::from(body.friction),
        )
        .map_err(|error| error.to_string())?;
        body.set_orientation(local.rotation.to_array().map(f64::from))
            .map_err(|error| error.to_string())?;
        spheres.push(SceneSphere3 { owner, body });
    }
    for (owner, body) in scene.components::<StaticSphere3D>() {
        if !body.valid() {
            return Err("invalid game.static-sphere-3d.v1 descriptor".into());
        }
        if !scene.active_in_hierarchy(owner)? {
            continue;
        }
        if used + spheres.len() + sphere_statics.len() >= max_bodies.min(MAX_3D_BODIES) {
            return Err("3D physics capacity exceeded".into());
        }
        let local = scene.local(owner)?;
        let center = sphere_center(scene, owner, local)?;
        sphere_statics.push(
            PhysicsStaticSphere3D::new(
                center,
                f64::from(body.radius) * f64::from(local.scale.x),
                f64::from(body.restitution),
                f64::from(body.friction),
            )
            .map_err(|error| error.to_string())?,
        );
        owners.push(owner);
    }
    Ok(())
}

fn collect_rigid_composites(
    scene: &SceneGraph,
    max_bodies: usize,
    bodies: &mut Vec<SceneBody3>,
    groups: &mut Vec<CompositeGroup>,
) -> Result<(), GameplayError> {
    for (owner, composite) in scene.components::<RigidComposite3D>() {
        if !composite.valid() {
            return Err("invalid game.rigid-composite-3d.v1 descriptor".into());
        }
        if !scene.active_in_hierarchy(owner)? {
            continue;
        }
        let local = scene.local(owner)?;
        if local.rotation.angle_between(Quat::IDENTITY).abs() > 1e-3 {
            return Err("3D rigid composites must not be rotated".into());
        }
        if scene.parent(owner)?.is_some()
            || !local.translation.is_finite()
            || !local.scale.is_finite()
            || local.scale.min_element() <= 0.
        {
            return Err("invalid 3D rigid composite transform".into());
        }
        if bodies.len() + composite.parts.len() > max_bodies.min(MAX_3D_BODIES) {
            return Err("3D physics capacity exceeded".into());
        }
        let mut body_indices = Vec::with_capacity(composite.parts.len());
        let mut offsets = Vec::with_capacity(composite.parts.len());
        let origin = scene.local_translation_f64(owner)?.to_array();
        let part_mass = f64::from(composite.mass) / composite.parts.len() as f64;
        for part in &composite.parts {
            let offset = [
                f64::from(part.center[0] * local.scale.x),
                f64::from(part.center[1] * local.scale.y),
                f64::from(part.center[2] * local.scale.z),
            ];
            let center = std::array::from_fn(|i| origin[i] + offset[i]);
            let half = [
                f64::from(part.size[0] * local.scale.x) * 0.5,
                f64::from(part.size[1] * local.scale.y) * 0.5,
                f64::from(part.size[2] * local.scale.z) * 0.5,
            ];
            let body = Body3D::new(
                center,
                half,
                part_mass,
                f64::from(composite.restitution),
                f64::from(composite.friction),
            )
            .map_err(|error| error.to_string())?;
            body_indices.push(bodies.len());
            offsets.push(offset);
            bodies.push(SceneBody3 { owner, body });
        }
        groups.push(CompositeGroup {
            owner,
            body_indices,
            offsets,
        });
    }
    Ok(())
}

fn collect_composite_statics(
    scene: &SceneGraph,
    max_bodies: usize,
    used: usize,
    statics: &mut Vec<StaticBox3D>,
    owners: &mut Vec<NodeId>,
) -> Result<(), GameplayError> {
    for (owner, composite) in scene.components::<CompositeCollider3D>() {
        if !composite.valid() {
            return Err("invalid game.composite-collider-3d.v1 descriptor".into());
        }
        if !scene.active_in_hierarchy(owner)? {
            continue;
        }
        let world = scene.precise_world_matrix(owner)?;
        let scale = glam::DVec3::new(world.x_axis.x, world.y_axis.y, world.z_axis.z);
        if world.x_axis.truncate() != glam::DVec3::X * scale.x
            || world.y_axis.truncate() != glam::DVec3::Y * scale.y
            || world.z_axis.truncate() != glam::DVec3::Z * scale.z
            || !world.is_finite()
            || scale.min_element() <= 0.
        {
            return Err("a static composite requires axis-aligned positive world scale".into());
        }
        for part in &composite.parts {
            if used + statics.len() >= max_bodies.min(MAX_3D_BODIES) {
                return Err("3D physics capacity exceeded".into());
            }
            let center = world
                .transform_point3(Vec3::from_array(part.center).as_dvec3())
                .to_array();
            let half = (Vec3::from_array(part.size).as_dvec3() * scale * 0.5).to_array();
            statics
                .push(StaticBox3D::new(center, half, 0.0, 0.7).map_err(|error| error.to_string())?);
            owners.push(owner);
        }
    }
    Ok(())
}

fn collect_capsules(
    scene: &SceneGraph,
    max_bodies: usize,
    used: usize,
    capsules: &mut Vec<SceneCapsule3>,
    capsule_statics: &mut Vec<PhysicsStaticCapsule3D>,
    owners: &mut Vec<NodeId>,
) -> Result<(), GameplayError> {
    for (owner, body) in scene.components::<RigidCapsule3D>() {
        if !body.valid() {
            return Err("invalid game.rigid-capsule-3d.v1 descriptor".into());
        }
        if !scene.active_in_hierarchy(owner)? {
            continue;
        }
        if used + capsules.len() + capsule_statics.len() >= max_bodies.min(MAX_3D_BODIES) {
            return Err("3D physics capacity exceeded".into());
        }
        let local = scene.local(owner)?;
        let center = capsule_center(scene, owner, local)?;
        capsules.push(SceneCapsule3 {
            owner,
            body: CapsuleBody3D::new(
                center,
                f64::from(body.radius) * f64::from(local.scale.x),
                f64::from(body.half_height) * f64::from(local.scale.y),
                f64::from(body.mass),
                f64::from(body.restitution),
                f64::from(body.friction),
            )
            .map_err(|error| error.to_string())?,
        });
    }
    for (owner, body) in scene.components::<StaticCapsule3D>() {
        if !body.valid() {
            return Err("invalid game.static-capsule-3d.v1 descriptor".into());
        }
        if !scene.active_in_hierarchy(owner)? {
            continue;
        }
        if used + capsules.len() + capsule_statics.len() >= max_bodies.min(MAX_3D_BODIES) {
            return Err("3D physics capacity exceeded".into());
        }
        let local = scene.local(owner)?;
        let center = capsule_center(scene, owner, local)?;
        capsule_statics.push(
            PhysicsStaticCapsule3D::new(
                center,
                f64::from(body.radius) * f64::from(local.scale.x),
                f64::from(body.half_height) * f64::from(local.scale.y),
                f64::from(body.restitution),
                f64::from(body.friction),
            )
            .map_err(|error| error.to_string())?,
        );
        owners.push(owner);
    }
    Ok(())
}

fn sphere_center(
    scene: &SceneGraph,
    owner: NodeId,
    local: voxy_scene::Transform,
) -> Result<[f64; 3], GameplayError> {
    if scene.parent(owner)?.is_some() {
        return Err("3D physics spheres must be root nodes".into());
    }
    if !local.translation.is_finite() {
        return Err("invalid 3D sphere transform".into());
    }
    if !local.rotation.is_finite() {
        return Err("invalid 3D sphere rotation".into());
    }
    if !local.scale.is_finite()
        || local.scale.x <= 0.0
        || local.scale.x != local.scale.y
        || local.scale.x != local.scale.z
    {
        return Err("spheres and capsules require positive uniform scale".into());
    }
    Ok(scene.local_translation_f64(owner)?.to_array())
}

fn capsule_center(
    scene: &SceneGraph,
    owner: NodeId,
    local: voxy_scene::Transform,
) -> Result<[f64; 3], GameplayError> {
    if local.rotation.angle_between(Quat::IDENTITY).abs() > 1e-3 {
        return Err("3D physics capsules must not be rotated".into());
    }
    sphere_center(scene, owner, local)
}

fn body_geometry(
    scene: &SceneGraph,
    owner: NodeId,
    local: voxy_scene::Transform,
    size: [f32; 3],
) -> Result<([f64; 3], [f64; 3]), GameplayError> {
    if scene.parent(owner)?.is_some() {
        return Err("3D physics bodies must be root nodes".into());
    }
    if local.rotation.angle_between(Quat::IDENTITY).abs() > 1e-3 {
        return Err("3D physics bodies must not be rotated".into());
    }
    if !local.translation.is_finite()
        || !local.scale.is_finite()
        || local.scale.x <= 0.0
        || local.scale.y <= 0.0
        || local.scale.z <= 0.0
    {
        return Err("invalid 3D physics transform".into());
    }
    let center = scene.local_translation_f64(owner)?.to_array();
    let half_extents = [
        f64::from(size[0] * local.scale.x) * 0.5,
        f64::from(size[1] * local.scale.y) * 0.5,
        f64::from(size[2] * local.scale.z) * 0.5,
    ];
    if !half_extents
        .iter()
        .all(|value| value.is_finite() && *value > 0.0)
    {
        return Err("invalid 3D physics extents".into());
    }
    Ok((center, half_extents))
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
mod overlap_tests;

#[cfg(test)]
mod swept;
