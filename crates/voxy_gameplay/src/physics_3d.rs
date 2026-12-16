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
//! Dynamic composites are rigid assemblies of local box parts: the root
//! rotation orients the assembly, the root translation is the body-frame
//! origin, and dynamics track the centre of mass with parallel-axis inertia and
//! off-centre impulse coupling. Static composites are compounds of local boxes
//! placed by their world transform (translation, rotation and orthogonal
//! positive scale). Static composite parts are oriented static OBBs in every
//! path.
//!
//! Boxes, spheres, capsules and composites share one oriented solver pass when
//! a scene consists only of dynamic/static boxes, spheres, capsules, composites
//! and (optionally) a representable static triangle mesh, with no joints, and
//! oriented mode is active: the scene already ran an oriented tick, accepted a
//! box/capsule/composite angular command (including an orientation reset back to
//! identity) or restored a v4/v5/v6/v7 checkpoint, or a box/capsule/composite
//! carries orientation or angular velocity, or a static box/capsule/composite is
//! rotated. Composite-free oriented scenes keep the box/sphere/capsule solver;
//! scenes with a dynamic composite use the composite-inclusive oriented solver.
//! Oriented mode is sticky, so resetting the last rotated body to identity
//! still publishes the scene rotation and keeps the v4/v5/v6/v7 checkpoint
//! layout. Triangle-mesh scenes use the mesh-inclusive oriented path (see
//! below); identity mesh scenes without any oriented state keep the historical
//! legacy path bit for bit.
//!
//! Scenes with a static triangle mesh component additionally run the oriented
//! mesh path when oriented mode is active and the scene has no joints: the
//! scene triangles are converted to the bounded
//! [`physics::oriented_triangle_3d::TriangleMesh3D`] (world-space, in component
//! and triangle order) and dynamic boxes, capsules, spheres and composites
//! resolve exact triangle-mesh contacts and conservative CCD alongside their
//! oriented pair contacts (`step_oriented_scene_with_mesh_3d_ccd`). Oriented
//! mesh mode is sticky and checkpoints use version 7; legacy v1-v5 saves of
//! mesh scenes restore on the historical legacy-mixed layout, while v6 requires
//! a mesh-free scene. A triangle mesh whose descriptors cannot form a valid
//! bounded mesh (degenerate triangles, or coordinates/extent beyond the mesh
//! limits) keeps the scene on the legacy path.
//!
//! Otherwise the legacy mixed solver runs: it covers joints (and unconvertible
//! triangle meshes), and treats rotated boxes as their conservative world AABB
//! and tilted capsules as a conservative vertical bounding capsule with angular
//! disabled there. Identity composites keep the historical compound path; a
//! rotated dynamic composite is rejected in a legacy-only scene because that
//! solver cannot rotate a compound. Inactive nodes are excluded at build time;
//! rebuild after changing activity or topology.
mod angular;
mod build;
mod composite;
mod constraints;
mod oriented;
mod overlap;
use crate::{GameplayError, body_checkpoint};
use glam::{Quat, Vec3};
use physics::capsule_3d::{CapsuleBody3D, StaticCapsule3D as PhysicsStaticCapsule3D};
use physics::linear_3d;
use physics::oriented_3d::{ObbBody3D, QUAT_IDENTITY, StaticObb3D, quat_angle_between};
use physics::oriented_capsule_3d::{OrientedCapsuleBody3D, StaticOrientedCapsule3D};
use physics::oriented_triangle_3d::TriangleMesh3D as OrientedTriangleMesh3D;
use physics::rigid_3d::{Body3D, StaticBox3D};
use physics::sphere_3d::{SphereBody3D, StaticSphere3D as PhysicsStaticSphere3D};
use physics::triangle_3d::StaticTriangle3D;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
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

/// One box part of a 3D composite component. `center` is the part centre in
/// the composite root frame (scaled by the root scale) and `size` is the full
/// box extent along each root-frame axis (also scaled); parts are axis-aligned
/// in the root frame, so the root rotation rotates the whole assembly without
/// needing per-part orientations in scene data.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompositePart3D {
    #[serde(default)]
    pub center: [f32; 3],
    pub size: [f32; 3],
}

/// Static compound collider: local box parts placed and rotated by the node's
/// world transform. There is no per-part rotation field; the root transform
/// supplies translation, rotation and orthogonal positive scale.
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

/// Dynamic rigid composite: local box parts that move as one rigid assembly.
///
/// The node's root translation is the body-frame origin, the root rotation is
/// the assembly orientation, and the root scale scales part centres and sizes
/// in the root frame. `mass` is the total mass, split equally across parts;
/// `restitution` and `friction` apply to every part. The mass-weighted centre
/// of mass is generally offset from the root origin, and dynamics (linear
/// impulse, torque, off-centre impulse and inertia) act about that centre of
/// mass. Dynamic composites require an oriented-capable scene (no triangle
/// meshes or joints); identity composites in legacy mixed scenes keep the
/// historical compound path.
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

/// Exact f64 root origin of one dynamic composite, stored in version 6
/// checkpoints so precise root translations and deterministic continuation
/// survive without offset-reconstruction roundoff.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene3dCompositeRootCheckpoint {
    pub owner: ObjectId,
    pub root: [u64; 3],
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    composite_roots: Vec<Scene3dCompositeRootCheckpoint>,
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

/// One dynamic rigid composite: its owner and the oriented part boxes that
/// mirror the composite body state (centres at `root + R * local_offset` and a
/// shared orientation/angular velocity/velocity/sleeping state). `offsets` are
/// the scaled part centres in the root frame; `root` is the authoritative
/// body-frame origin (the scene root translation), kept separately from the
/// part centres so precise f64 root translations do not lose bits to offset
/// reconstruction.
#[derive(Debug)]
struct CompositeGroup {
    owner: NodeId,
    body_indices: Vec<usize>,
    offsets: Vec<[f64; 3]>,
    root: [f64; 3],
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
    /// Bounded oriented triangle mesh built from `triangles` (same order).
    /// `None` when the scene has no triangles or they cannot form a valid
    /// bounded mesh.
    oriented_mesh: Option<OrientedTriangleMesh3D>,
    groups: Vec<CompositeGroup>,
    joints: Vec<constraints::Joint>,
    /// True when the scene has no joints and either no triangle mesh or a
    /// representable one, so the oriented solver (box/sphere/capsule,
    /// composite-inclusive, and mesh-inclusive when triangles exist) can own a
    /// tick.
    oriented_capable: bool,
    /// True once the oriented solver has run, a box angular command succeeded,
    /// or a v4/v5/v6 checkpoint was restored. Oriented mode is sticky: an
    /// identity reset still publishes through the oriented path and checkpoints
    /// keep the exact box angular layout even when the current state is
    /// axis-aligned. Carried across rebinds.
    oriented_ever: bool,
    /// True once a capsule angular command succeeded or a v5/v6 checkpoint was
    /// restored. Sticky so a capsule identity reset still publishes through the
    /// oriented path and checkpoints keep the capsule angular layout. Carried
    /// across rebinds.
    capsule_oriented_ever: bool,
    /// True once a composite angular command succeeded or a v6 checkpoint was
    /// restored. Sticky so a composite identity reset still publishes through
    /// the oriented path and checkpoints keep the v6 composite angular layout.
    /// Carried across rebinds.
    composite_oriented_ever: bool,
    /// True when a scene with a representable triangle mesh entered oriented
    /// mesh mode: an oriented mesh tick ran, a box/capsule/composite angular
    /// command or orientation edit was accepted, the authored state is already
    /// oriented, or a v7 checkpoint was restored. Sticky so an identity reset
    /// still publishes through the oriented mesh solver and keeps the v7
    /// layout. Legacy v1-v5 saves of mesh scenes restore on the historical
    /// legacy-mixed path and leave this false. Carried across rebinds.
    mesh_oriented_ever: bool,
    scene: voxy_scene::SceneId,
    bindings: crate::body_bindings::Bindings,
}

impl Scene3dPhysics {
    /// Samples active root bodies and static boxes, without dynamic joints.
    /// Rebuild after changing the scene topology, activity or authored body sizes.
    /// # Errors
    /// Rejects malformed descriptors, non-root boxes/capsules/composites,
    /// rotated dynamic composites in a legacy-only scene (joint, or a triangle
    /// mesh that cannot form a valid bounded mesh), capacity overflow,
    /// non-finite transforms and non-finite or zero rotations. A box, sphere or
    /// capsule reads its root rotation as its initial orientation (a capsule's
    /// axis is rotated local `+Y`); a dynamic composite reads its root rotation
    /// as the assembly orientation and a static composite's world transform
    /// places and rotates its parts. Static triangle meshes are converted to a
    /// bounded oriented mesh (in component/triangle order); scenes with a valid
    /// mesh and any authored oriented state start in oriented mesh mode.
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
        let oriented_mesh = build::oriented_triangle_mesh(&triangles);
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
            oriented_mesh,
            groups,
            joints: Vec::new(),
            oriented_capable: false,
            oriented_ever: false,
            capsule_oriented_ever: false,
            composite_oriented_ever: false,
            mesh_oriented_ever: false,
            scene: scene.identity(),
            bindings: crate::body_bindings::Bindings::spatial(scene, max_bodies)?,
        };
        state.bind(scene, resolve)?;
        state.oriented_capable = state.joints.is_empty()
            && (state.triangles.is_empty() || state.oriented_mesh.is_some());
        state.mesh_oriented_ever =
            state.oriented_capable && state.mesh_available() && state.has_initial_oriented_state();
        state.check_rotated_composites_supported()?;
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
        // A carried composite may hold pre-publish part state (for example
        // after `set_translation` or an orientation command): recover its root
        // origin from the carried parts unless the scene still matches the
        // authored/synchronised pose exactly, in which case keep the exact
        // scene translation (preserving precise roots).
        let roots = next
            .groups
            .iter()
            .map(|group| {
                let (derived, _, _) = group.state(|index| next.bodies[index].body);
                let expected = scene.local_translation_f64(group.owner)?.to_array();
                let scale = expected
                    .iter()
                    .chain(derived.iter())
                    .fold(1.0_f64, |best, value| best.max(value.abs()));
                let tolerance = f64::EPSILON * scale * 64.0;
                let matches =
                    (0..3).all(|axis| (derived[axis] - expected[axis]).abs() <= tolerance);
                Ok::<_, GameplayError>(if matches { expected } else { derived })
            })
            .collect::<Result<Vec<_>, _>>()?;
        for (group, root) in next.groups.iter_mut().zip(roots) {
            group.root = root;
        }
        next.oriented_ever = self.oriented_ever;
        next.capsule_oriented_ever = self.capsule_oriented_ever;
        next.composite_oriented_ever = self.composite_oriented_ever;
        next.mesh_oriented_ever = next.mesh_oriented_ever
            || (self.mesh_oriented_ever && next.oriented_capable && next.mesh_available());
        Ok(Some(next))
    }

    /// Preserve exact centres, velocities, angular state, sleep, mass and
    /// material by owner.
    ///
    /// Version 7 is written for a scene with a representable static triangle
    /// mesh that entered oriented mesh mode (an oriented mesh tick ran, an
    /// angular/orientation command was accepted, the authored state is oriented
    /// or a v7 save was restored). It stores the same dynamic records as v6
    /// (angular velocity and exact orientation bits for boxes, spheres,
    /// capsules and composite parts plus exact `composite_roots`); the static
    /// triangle mesh has no checkpoint records because it is scene data. Legacy
    /// v1-v5 saves of mesh scenes restore on the historical legacy-mixed layout
    /// instead, and v6 requires a mesh-free scene.
    /// Version 6 is written for a mesh-free scene with dynamic composites that
    /// entered composite-oriented mode (accepted a composite angular command,
    /// restored a v6 save) or carries an oriented/spinning composite; it stores
    /// angular velocity and exact orientation bits for composite parts as well
    /// as boxes, spheres and capsules, plus the exact f64 root origin of every
    /// dynamic composite in `composite_roots`. Version 5 is written for a composite-free
    /// scene that entered capsule-oriented mode (accepted a capsule angular
    /// command, restored a v5 save) or carries an oriented/spinning capsule; it
    /// stores angular velocity and exact orientation bits for capsules as well
    /// as boxes and spheres. A scene that entered box-oriented mode (ran the
    /// oriented solver, accepted a box angular command or restored a v4 save) or
    /// carries an oriented/spinning box is written as version 4 (boxes and
    /// spheres; identity composites and vertical capsules have no composite/
    /// capsule angular records, though composite part records carry the legacy
    /// identity/zero angular fields required for box records). Otherwise
    /// checkpoints containing dynamic spheres are version 3; box-only,
    /// capsule-only or identity-composite-only checkpoints stay version 2; empty
    /// physics is version 1. Legacy versions 1-5 are still accepted by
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
        let composite_angular = !self.groups.is_empty()
            && (self.composite_oriented_ever
                || self
                    .groups
                    .iter()
                    .any(|group| group.has_orientation(&self.bodies)));
        let mesh_oriented = self.mesh_available() && self.mesh_oriented_ever;
        let version =
            if self.bodies.is_empty() && self.spheres.is_empty() && self.capsules.is_empty() {
                1
            } else if mesh_oriented {
                7
            } else if composite_angular {
                6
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
        let mut composite_roots = Vec::new();
        if matches!(version, 6 | 7) {
            // Composite part centres are `root + R * offset`; storing the exact
            // root bits keeps precise f64 roots and deterministic continuation
            // free of reconstruction roundoff.
            let mut roots = BTreeMap::new();
            for group in &self.groups {
                let owner = identify(group.owner).ok_or("unidentified physics body")?;
                if roots
                    .insert(owner.clone(), group.root.map(f64::to_bits))
                    .is_some()
                {
                    return Err("duplicate rigid body identity".into());
                }
            }
            composite_roots = roots
                .into_iter()
                .map(|(owner, root)| Scene3dCompositeRootCheckpoint { owner, root })
                .collect();
        }
        Ok(Scene3dPhysicsCheckpoint {
            version,
            bodies,
            spheres,
            capsules,
            composite_roots,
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
    /// Version 6 additionally restores exact angular velocity and orientation
    /// bits for every dynamic composite part and the exact root origin from
    /// `composite_roots`; those roots must be finite, unique, cover every
    /// composite owner and be consistent with the restored part centres, and a
    /// v6 restore into a scene without composites is rejected. v1-v5 records
    /// keep composites on the legacy translation-only layout (identity
    /// orientation, zero angular velocity, unrotated part offsets) and reject
    /// stray `composite_roots`; their root origin is reconstructed from the
    /// part centres. Version 7 is the oriented triangle-mesh layout: it requires
    /// a scene with a convertible triangle mesh, no joints and oriented mesh
    /// capability, carries the same dynamic records and `composite_roots` rules
    /// as v6 (empty composite roots are allowed when the scene has no dynamic
    /// composites), and enters sticky oriented-mesh mode. v1-v5 saves of mesh
    /// scenes restore on the historical legacy-mixed layout (v6 is rejected for
    /// mesh scenes because round-20 mesh scenes were legacy-mixed and could
    /// never produce v6). Rotated dynamic composites are rejected when the
    /// rebuilt scene is legacy-only (joint, or unconvertible triangle mesh).
    /// # Errors
    /// Rejects invalid versions, values, identities and shape counts.
    /// Version/mesh layout mismatches (v7 without an oriented mesh scene, v6
    /// with a triangle-mesh scene) are rejected before owner resolution.
    #[allow(clippy::too_many_lines)]
    pub fn restore(
        &mut self,
        checkpoint: &Scene3dPhysicsCheckpoint,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
    ) -> Result<(), GameplayError> {
        // Reject version/layout mismatches before resolving owners: a v7 wire
        // restored into a mesh-free (or joint/unconvertible-mesh) scene must
        // fail for the layout reason even when the resolve mapping is stale or
        // the records do not match the rebuilt scene.
        let version = checkpoint.version;
        let has_mesh = !self.triangles.is_empty();
        if version == 7 && (!self.oriented_capable || !self.mesh_available()) {
            return Err("oriented triangle-mesh checkpoint requires an oriented mesh scene".into());
        }
        if version == 6 && has_mesh {
            return Err("rigid body checkpoint layout mismatch".into());
        }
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
            group.validate_parts(&bodies, version)?;
        }
        if !self.oriented_capable
            && self.groups.iter().any(|group| {
                group.body_indices.iter().any(|&index| {
                    bodies[index].orientation != QUAT_IDENTITY
                        || bodies[index].angular_velocity != [0.0; 3]
                })
            })
        {
            return Err(
                "rotated 3D rigid composites require an oriented scene (no joints and a representable triangle mesh)"
                    .into(),
            );
        }
        // Versions 6 and 7 store the exact composite root origin; versions 1-5
        // keep the historical reconstruction from part centres.
        let mut restored_roots: Vec<[f64; 3]> = Vec::with_capacity(self.groups.len());
        if matches!(version, 6 | 7) {
            if version == 6 && self.groups.is_empty() {
                return Err("rigid body checkpoint layout mismatch".into());
            }
            let mut roots = BTreeMap::new();
            for record in &checkpoint.composite_roots {
                let node = resolve(&record.owner).ok_or("unresolved physics owner")?;
                let root = record.root.map(f64::from_bits);
                if !root
                    .iter()
                    .all(|value| value.is_finite() && (*value as f32).is_finite())
                {
                    return Err("invalid rigid body checkpoint state".into());
                }
                if roots.insert(node, root).is_some() {
                    return Err("missing or duplicate physics owner".into());
                }
            }
            if roots.len() != self.groups.len() {
                return Err("rigid body checkpoint count mismatch".into());
            }
            for group in &self.groups {
                let root = *roots
                    .get(&group.owner)
                    .ok_or("missing or duplicate physics owner")?;
                let scale = root
                    .iter()
                    .chain(group.offsets.iter().flatten())
                    .fold(1.0_f64, |best, value| best.max(value.abs()));
                let tolerance = f64::EPSILON * scale * (group.body_indices.len() + 8) as f64 * 64.0;
                for (&index, &offset) in group.body_indices.iter().zip(&group.offsets) {
                    let part = bodies[index];
                    let rotated = physics::oriented_3d::quat_rotate(part.orientation, offset);
                    for axis in 0..3 {
                        let expected = root[axis] + rotated[axis];
                        if (part.center[axis] - expected).abs() > tolerance {
                            return Err("rigid compound shape changed in checkpoint".into());
                        }
                    }
                }
                restored_roots.push(root);
            }
        } else if !checkpoint.composite_roots.is_empty() {
            return Err("rigid body checkpoint layout mismatch".into());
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
        if matches!(version, 6 | 7) {
            for (group, root) in self.groups.iter_mut().zip(restored_roots) {
                group.root = root;
            }
        } else {
            let roots = self
                .groups
                .iter()
                .map(|group| group.state(|index| self.bodies[index].body).0)
                .collect::<Vec<_>>();
            for (group, root) in self.groups.iter_mut().zip(roots) {
                group.root = root;
            }
        }
        self.oriented_ever = checkpoint.version >= 4;
        if version == 7 {
            // v7 enters sticky oriented-mesh mode. Only families present in the
            // mesh save keep their sticky layout flags, so removing the mesh on
            // a later rebind does not invent an empty capsule/composite layout.
            self.capsule_oriented_ever = !self.capsules.is_empty();
            self.composite_oriented_ever = !self.groups.is_empty();
            self.mesh_oriented_ever = true;
        } else {
            self.capsule_oriented_ever = checkpoint.version >= 5;
            self.composite_oriented_ever = checkpoint.version >= 6;
            // Legacy v1-v5 mesh saves and mesh-free saves stay off the oriented
            // mesh path.
            self.mesh_oriented_ever = false;
        }
        Ok(())
    }

    /// Verify both participants of a scene save after staging solver state.
    /// Standalone solver rollback may legitimately precede a scene rewind.
    /// Box, capsule and composite-part orientations must match the published
    /// scene rotation within f32 publishing precision; a composite root origin
    /// is reconstructed from its part centres and checked like a body centre.
    /// # Errors
    /// Rejects a missing owner, foreign scene, different published centre or an
    /// orientation that does not match the published scene rotation.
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
            let expected_orientation = build::orientation_3d(scene.local(group.owner)?.rotation)?;
            for &index in &group.body_indices {
                if quat_angle_between(self.bodies[index].body.orientation, expected_orientation)
                    > SCENE_ROTATION_TOLERANCE
                {
                    return Err(
                        "saved composite orientation differs from the scene transform".into(),
                    );
                }
            }
            // The root origin is authoritative. Ordinary scene roots are f32;
            // precise roots keep f64 bits (a restore reconstructs the root from
            // part centres, so a small roundoff band is accepted for them).
            let expected_origin = scene.local_translation_f64(group.owner)?.to_array();
            let scale = expected_origin
                .iter()
                .chain(group.root.iter())
                .fold(1.0_f64, |best, value| best.max(value.abs()));
            let tolerance = if scene.precise_translation_bits(group.owner)?.is_some() {
                f64::EPSILON * scale * (group.body_indices.len() + 8) as f64 * 64.0
            } else {
                f64::from(f32::EPSILON) * scale * 2.0
            };
            if (0..3).any(|axis| (group.root[axis] - expected_origin[axis]).abs() > tolerance) {
                return Err("saved body position differs from the scene transform".into());
            }
            let center_tolerance =
                f64::EPSILON * scale * (group.body_indices.len() + 8) as f64 * 64.0;
            for (&index, &offset) in group.body_indices.iter().zip(&group.offsets) {
                let part = self.bodies[index].body;
                let rotated = physics::oriented_3d::quat_rotate(part.orientation, offset);
                for axis in 0..3 {
                    let expected = group.root[axis] + rotated[axis];
                    if (part.center[axis] - expected).abs() > center_tolerance {
                        return Err(
                            "saved rigid compound shape differs from the scene transform".into(),
                        );
                    }
                }
            }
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

    /// Root origin, centre-of-mass velocity and sleeping state for a dynamic
    /// composite. The root origin is the authoritative body-frame origin: the
    /// scene root translation for built/synchronised composites, the published
    /// root after a step or restore, and the current root after `set_translation`
    /// or an orientation command (part offsets rotate around it).
    #[must_use]
    pub fn composite_state(&self, owner: NodeId) -> Option<([f64; 3], [f64; 3], bool)> {
        let group = self.groups.iter().find(|group| group.owner == owner)?;
        let (_, velocity, sleeping) = group.state(|i| self.bodies[i].body);
        Some((group.root, velocity, sleeping))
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
    /// and re-reads each box's, capsule's and dynamic composite's authored
    /// rotation as its orientation (and a capsule's symmetry axis from that
    /// rotation) while keeping angular velocity. Composite part centres follow
    /// the new root rotation and offsets; rotating a composite in a legacy-only
    /// scene (joint, or unconvertible triangle mesh) is rejected because that
    /// solver cannot rotate a compound. In a mesh scene a non-identity authored
    /// orientation enters sticky oriented-mesh mode. Sphere angular state is
    /// owned by the solver and is not read from the scene here; use the angular
    /// commands to change it.
    /// # Errors
    /// Rejects a scene-generation mismatch, missing owners, non-finite
    /// transforms or a rotated dynamic composite in a legacy-only scene.
    pub fn sync_from_scene(&mut self, scene: &SceneGraph) -> Result<(), GameplayError> {
        self.ensure_scene(scene)?;
        let mut centers =
            Vec::with_capacity(self.bodies.len() + self.spheres.len() + self.capsules.len());
        let mut box_orientations = Vec::with_capacity(self.single_boxes());
        for entry in &self.bodies[..self.single_boxes()] {
            centers.push(scene.local_translation_f64(entry.owner)?);
            box_orientations.push(build::orientation_3d(scene.local(entry.owner)?.rotation)?);
        }
        let mut group_origins = Vec::with_capacity(self.groups.len());
        let mut group_orientations = Vec::with_capacity(self.groups.len());
        for group in &self.groups {
            let origin = scene.local_translation_f64(group.owner)?;
            centers.push(origin);
            group_origins.push(origin.to_array());
            let orientation = build::orientation_3d(scene.local(group.owner)?.rotation)?;
            if !self.oriented_capable && orientation != QUAT_IDENTITY {
                return Err(
                    "rotated 3D rigid composites require an oriented scene (no joints and a representable triangle mesh)"
                        .into(),
                );
            }
            group_orientations.push(orientation);
        }
        for entry in &self.spheres {
            centers.push(scene.local_translation_f64(entry.owner)?);
        }
        let mut capsule_orientations = Vec::with_capacity(self.capsules.len());
        for entry in &self.capsules {
            centers.push(scene.local_translation_f64(entry.owner)?);
            capsule_orientations.push(build::orientation_3d(scene.local(entry.owner)?.rotation)?);
        }
        let oriented_edit = box_orientations
            .iter()
            .chain(&group_orientations)
            .chain(&capsule_orientations)
            .any(|orientation| *orientation != QUAT_IDENTITY);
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
        for ((group, origin), orientation) in self
            .groups
            .iter_mut()
            .zip(group_origins)
            .zip(group_orientations)
        {
            let _ = positions.next();
            group.root = origin;
            let rotated_offsets: Vec<[f64; 3]> = group
                .offsets
                .iter()
                .map(|&offset| physics::oriented_3d::quat_rotate(orientation, offset))
                .collect();
            for (&i, &offset) in group.body_indices.iter().zip(&rotated_offsets) {
                let part = &mut self.bodies[i].body;
                part.center = std::array::from_fn(|axis| origin[axis] + offset[axis]);
                part.orientation = orientation;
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
        if oriented_edit {
            self.enter_mesh_oriented();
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
    /// (conservative vertical bounding capsule when tilted), identity rigid
    /// composites as compounds, static triangles and joints. Box/capsule
    /// orientation and angular velocity are preserved but not integrated in this
    /// path; static composite parts use conservative AABBs and rotated dynamic
    /// composites are rejected before this path is reached.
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
        let mut group_centers = Vec::with_capacity(self.groups.len());
        for group in &self.groups {
            let (center, velocity, _) = group.legacy_state(|i| bodies[i]);
            stage(group.owner, center, velocity)?;
            group_centers.push(center);
        }
        for (entry, b) in self.spheres.iter().zip(&spheres) {
            stage(entry.owner, b.center, b.velocity)?;
        }
        for (entry, b) in self.capsules.iter().zip(&capsules) {
            stage(entry.owner, b.center, b.velocity)?;
        }
        edits.apply(scene)?;
        for (group, center) in self.groups.iter_mut().zip(group_centers) {
            group.root = center;
        }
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
mod composite_tests;

#[cfg(test)]
mod mesh_tests;

#[cfg(test)]
mod oriented_tests;

#[cfg(test)]
mod overlap_tests;

#[cfg(test)]
mod swept;
