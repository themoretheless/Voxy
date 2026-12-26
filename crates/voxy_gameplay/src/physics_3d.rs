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
//! Dynamic composites are rigid assemblies of local box and capsule parts: the
//! root rotation orients the assembly, the root translation is the body-frame
//! origin, and dynamics track the centre of mass with parallel-axis inertia and
//! off-centre impulse coupling. Static composites are compounds of local box
//! and capsule parts placed by their world transform (translation, rotation and
//! orthogonal positive scale). Static composite parts are oriented static OBBs
//! (or static oriented capsule compounds when a capsule/rotated part is
//! present) in every path.
//!
//! Each composite part may carry a local rotation in the root frame (`center`
//! stays the part's offset in the root frame). A capsule part's symmetry axis
//! is its rotated local `+Y`; `half_height` is the half segment length
//! (matching `RigidCapsule3D`) and `radius` the cap radius. A composite whose
//! parts are all boxes with identity local rotations keeps the historical
//! per-axis root scale and legacy identity-box layout bit for bit. Any capsule
//! part or non-identity part rotation selects the extended composite model: the
//! core oriented composite solver builds every part with its own local
//! offset/orientation, and the scene runs the oriented composite, mesh, or joint
//! path with static extended composites as core static compounds. Root scale is
//! applied componentwise to each part's local dimensions before its local
//! rotation: part centres scale by the root scale (`center * scale`); box half
//! extents scale per axis (`size * |scale| / 2`) and are then rotated by the
//! part's local rotation, so the part stays an exact OBB (this agrees bit for
//! bit with the legacy identity-box layout when the local rotation is identity);
//! a capsule's axis half-length scales with the root scale along local `+Y`
//! (`half_height * |scale.y|`) and its radius scales with the root scale on the
//! two perpendicular axes (`x` and `z`), which must be equal because an unequal
//! perpendicular scale would make the circular cross-section elliptical and is
//! rejected with an explicit error. Legacy-only scenes (an unconvertible
//! triangle mesh) reject capsule/rotated composite parts at build time instead
//! of degrading them.
//!
//! Boxes, spheres, capsules and composites share one oriented solver pass when
//! a scene consists only of dynamic/static boxes, spheres, capsules, composites
//! and (optionally) a representable static triangle mesh, with no joints, and
//! oriented mode is active: the scene already ran an oriented tick, accepted a
//! box/capsule/composite angular command (including an orientation reset back to
//! identity) or restored a v4/v5/v6/v7 checkpoint, or a box/capsule/composite
//! carries orientation or angular velocity, or a static box/capsule/composite is
//! rotated, or the scene has a capsule/rotated composite part (dynamic or
//! static). Composite-free oriented scenes keep the box/sphere/capsule solver;
//! scenes with a dynamic composite use the composite-inclusive oriented solver.
//! Oriented mode is sticky, so resetting the last rotated body to identity
//! still publishes the scene rotation and keeps the v4/v5/v6/v7 (or v8/v9
//! for joint scenes, or v10 when dynamic capsule/rotated composite parts are
//! present) checkpoint layout. Static-only extended composite colliders are
//! scene data: they add no checkpoint records and keep the historical v1
//! (empty) or box/sphere/capsule layout. Triangle-mesh scenes use the
//! mesh-inclusive oriented path (see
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
//! Scenes with `game.physics-joint.v1` components run the oriented joint path
//! once oriented joint mode is active: dynamic boxes, capsules, spheres and
//! composites, static boxes/capsules/spheres, expanded legacy static composite
//! parts or core static oriented composite compounds (capsule/rotated parts)
//! and (when the scene has a representable static triangle mesh) exact
//! per-part mesh contacts share one bounded step with distance/spring, weld and
//! hinge joints (anchors, limits, motor), friction/restitution, sleeping and
//! adaptive CCD (`physics::oriented_joints_3d`). Oriented joint mode is sticky:
//! mesh-free joint scenes checkpoint version 8, joint+mesh scenes version 9
//! (version 10 when dynamic capsule/rotated composite parts are also present;
//! static-only extended colliders add no records and keep the normal layout).
//! Legacy v1-v6 saves of joint scenes restore on the historical legacy-mixed
//! layout (the documented migration route; oriented weld/hinge features are not
//! simulated until an angular command or oriented tick upgrades the layout);
//! v6 on a joint scene is accepted only with an identity/rest layout.
//! A mesh+joint scene enters oriented joint mode when the authored state, a
//! weld frame or a hinge feature requires it (including limits, motors and
//! non-vertical axes, which are now simulated against mesh contacts); an
//! identity/rest mesh+joint scene with legacy-compatible joints keeps the
//! historical legacy-mixed path bit for bit. A mesh whose triangles cannot form
//! a valid bounded mesh stays legacy-only: oriented joint features are rejected
//! at preflight/build there rather than dropped by the legacy point-link.
//!
//! Otherwise the legacy mixed solver runs: it covers joint scenes that have not
//! entered oriented joint mode (identity/rest legacy-compatible joints,
//! including mesh+joint scenes), unconvertible triangle meshes, and moving-
//! support ticks of legacy-safe joint scenes (see `step_with_platform`: also
//! requiring unrotated/non-spinning dynamic bystanders and unrotated joint
//! targets/parents/kinematic anchors, so no oriented state is silently
//! degraded; this round-22 fallback is kept only for exact legacy compatibility
//! of axis-aligned legacy-compatible scenes). Oriented joint scenes with moving
//! kinematic supports instead carry the accepted platform anchor velocity and
//! frame angular velocity into the joint solver as `MovingWorld` endpoints, so
//! hinge/weld/spring anchors both track the platform pose and inherit its
//! motion continuously (see `oriented_joints`). It
//! treats rotated boxes as their conservative world AABB and tilted capsules as
//! a conservative vertical bounding capsule with angular disabled there.
//! Identity box composites keep the historical compound path; a rotated dynamic
//! composite or any capsule/rotated composite part is rejected in a legacy-only
//! scene because that solver cannot rotate a compound or represent those parts.
//! Inactive nodes are excluded at build time; rebuild after changing activity or
//! topology.
//!
//! Any dynamic body owner (box, sphere, capsule or composite; oriented
//! composites and mesh/joint scenes included) may carry a same-owner
//! `game.rigid-damping-3d.v1` descriptor (`RigidDamping3D`,
//! `linear_damping`/`angular_damping` default `0`, finite `0..=100`). Each
//! step applies Unity-style exponential drag exactly once before the selected
//! solver runs: `velocity *= exp(-linear_damping * dt)` and
//! `angular_velocity *= exp(-angular_damping * dt)`. Zero damping is skipped so
//! legacy scenes stay bit-exact; sleeping flags are not changed; and damping
//! is scene-side (read from the graph every step, never stored in a
//! checkpoint).
//!
//! Any dynamic body owner may also carry a same-owner
//! `game.rigid-gravity-scale-3d.v1` descriptor (`RigidGravityScale3D`,
//! `gravity_scale` default `1.0`, finite `-10..=10`). Each step, after damping
//! and before the selected solver runs, every awake dynamic body with a
//! non-unit scale receives the pre-step velocity impulse
//! `(gravity_scale - 1) * gravity * dt`; the solver then adds its usual
//! `gravity * dt` once, so the tick's effective acceleration is
//! `gravity_scale * gravity`. Zero scale cancels gravity, negative values
//! invert it, `1.0` (or no component) is skipped bit for bit, sleeping bodies
//! are skipped so the descriptor never wakes them, and the descriptor is
//! scene-side (never stored in a checkpoint).
mod angular;
mod build;
mod checkpoint;
mod composite;
mod constraints;
mod damping;
mod gravity_scale;
mod oriented;
mod oriented_joints;
mod overlap;
use crate::{GameplayError, body_checkpoint};
pub use damping::{MAX_RIGID_DAMPING_3D, RigidDamping3D};
use glam::{Quat, Vec3};
pub use gravity_scale::{
    MAX_RIGID_GRAVITY_SCALE_3D, MIN_RIGID_GRAVITY_SCALE_3D, RigidGravityScale3D,
};
use physics::capsule_3d::{CapsuleBody3D, StaticCapsule3D as PhysicsStaticCapsule3D};
use physics::linear_3d;
use physics::oriented_3d::{ObbBody3D, QUAT_IDENTITY, StaticObb3D, quat_angle_between};
use physics::oriented_capsule_3d::{OrientedCapsuleBody3D, StaticOrientedCapsule3D};
use physics::oriented_composite_3d::{
    CompositePart, CompositeWorldShape, StaticOrientedComposite3D,
};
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

/// True when the scene has no active static triangle mesh, or its active
/// triangles form a valid bounded oriented mesh. Oriented joint features
/// (non-identity weld frames, non-vertical hinges, limits, motors) require the
/// oriented joint+mesh path in mesh scenes; preflight uses this check so it
/// rejects the same unconvertible-mesh combinations as [`Scene3dPhysics::build`].
pub(crate) fn mesh_supports_oriented_joints(scene: &SceneGraph) -> Result<bool, GameplayError> {
    let (mut triangles, mut owners) = (Vec::new(), Vec::new());
    cross::collect_triangles(scene, &mut triangles, &mut owners)?;
    Ok(triangles.is_empty() || build::oriented_triangle_mesh(&triangles).is_some())
}

/// Validates every `game.rigid-damping-3d.v1` descriptor and its same-owner
/// dynamic 3D body, active or inactive.
pub(crate) fn validate_rigid_damping_descriptors(scene: &SceneGraph) -> Result<(), GameplayError> {
    damping::validate(scene)
}

/// Validates every `game.rigid-gravity-scale-3d.v1` descriptor and its
/// same-owner dynamic 3D body, active or inactive.
pub(crate) fn validate_rigid_gravity_scale_descriptors(
    scene: &SceneGraph,
) -> Result<(), GameplayError> {
    gravity_scale::validate(scene)
}

/// Validates the scene-side per-step velocity hooks (damping and gravity
/// scale) before a build samples dynamic bodies.
fn validate_step_descriptors(scene: &SceneGraph) -> Result<(), GameplayError> {
    damping::validate(scene)?;
    gravity_scale::validate(scene)
}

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

/// Geometric shape of one 3D composite part. Missing fields in old scene
/// files default to `Box`, so existing box-only composites deserialize and
/// serialize byte-for-byte unchanged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompositePartShape3D {
    #[default]
    Box,
    Capsule,
}

impl CompositePartShape3D {
    #[must_use]
    pub fn is_box(&self) -> bool {
        matches!(self, Self::Box)
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn part_zero_f32(value: &f32) -> bool {
    *value == 0.0
}

fn part_zero_size(value: &[f32; 3]) -> bool {
    *value == [0.0; 3]
}

fn part_identity_rotation() -> [f32; 4] {
    [0.0, 0.0, 0.0, 1.0]
}

fn part_is_identity_rotation(value: &[f32; 4]) -> bool {
    *value == [0.0, 0.0, 0.0, 1.0]
}

/// One part of a 3D composite component.
///
/// `center` is the part centre in the composite root frame (scaled by the root
/// scale). For a `box` part `size` is the full box extent along each **part**
/// axis (scaled); for a `capsule` part `radius` and `half_height` (the half
/// segment length, matching `RigidCapsule3D`) describe a capsule whose symmetry
/// axis is the part's local `+Y`. `local_rotation` is the part orientation in
/// the root frame; a capsule's world axis is
/// `root_rotation * local_rotation * +Y`. Missing `shape`, `radius`,
/// `half_height` and `local_rotation` default to `box`, `0`, `0` and identity,
/// and the box-part default layout serializes exactly like the historical
/// `{center, size}` records.
///
/// Root scale acts componentwise on the part's local dimensions before its
/// local rotation (`center * scale`; box extents `size * |scale| / 2`; capsule
/// axis `half_height * |scale.y|` and radius scaled by the equal perpendicular
/// `x`/`z` scale). Capsule parts under unequal perpendicular root scale are
/// rejected with a clear error. Capsule parts and non-identity local rotations
/// select the extended composite layout, and their scenes are oriented-only.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompositePart3D {
    #[serde(default)]
    pub center: [f32; 3],
    #[serde(default, skip_serializing_if = "part_zero_size")]
    pub size: [f32; 3],
    #[serde(default, skip_serializing_if = "CompositePartShape3D::is_box")]
    pub shape: CompositePartShape3D,
    #[serde(default, skip_serializing_if = "part_zero_f32")]
    pub radius: f32,
    #[serde(default, skip_serializing_if = "part_zero_f32")]
    pub half_height: f32,
    #[serde(
        default = "part_identity_rotation",
        skip_serializing_if = "part_is_identity_rotation"
    )]
    pub local_rotation: [f32; 4],
}

impl Default for CompositePart3D {
    fn default() -> Self {
        Self {
            center: [0.0; 3],
            size: [0.0; 3],
            shape: CompositePartShape3D::Box,
            radius: 0.0,
            half_height: 0.0,
            local_rotation: part_identity_rotation(),
        }
    }
}

impl CompositePart3D {
    /// True for a valid part: finite centre, positive box extents or a
    /// positive-radius/non-negative-half-height capsule, and a finite non-zero
    /// local rotation quaternion.
    #[must_use]
    pub fn valid(&self) -> bool {
        if !self.center.iter().all(|value| value.is_finite())
            || !self.local_rotation.iter().all(|value| value.is_finite())
            || self
                .local_rotation
                .iter()
                .map(|value| f64::from(*value) * f64::from(*value))
                .sum::<f64>()
                <= 1e-12
        {
            return false;
        }
        match self.shape {
            CompositePartShape3D::Box => self
                .size
                .iter()
                .all(|value| value.is_finite() && *value > 0.0),
            CompositePartShape3D::Capsule => {
                self.radius.is_finite()
                    && self.radius > 0.0
                    && self.half_height.is_finite()
                    && self.half_height >= 0.0
                    && self.size.iter().all(|value| value.is_finite())
            }
        }
    }

    /// True when this part needs the extended composite model: a capsule shape
    /// or a non-identity local rotation. Plain box parts with identity rotation
    /// keep the historical box-only layout bit for bit.
    #[must_use]
    pub fn is_extended(&self) -> bool {
        self.shape == CompositePartShape3D::Capsule
            || !part_is_identity_rotation(&self.local_rotation)
    }

    /// Unit local rotation quaternion as a `glam::Quat`.
    #[must_use]
    pub fn rotation_quat(&self) -> Quat {
        let raw = Quat::from_array(self.local_rotation);
        if raw.length_squared() > 0.0 && raw.length_squared().is_finite() {
            crate::axis_rotation::normalized(raw)
        } else {
            Quat::IDENTITY
        }
    }
}

/// True when any part of a composite uses a capsule shape or a non-identity
/// local rotation (the extended composite layout).
#[must_use]
pub fn composite_parts_extended(parts: &[CompositePart3D]) -> bool {
    parts.iter().any(CompositePart3D::is_extended)
}

/// Static compound collider: part centres are placed by the node's world
/// transform; each part is a box or capsule with an optional local rotation in
/// the root frame (the root transform supplies root translation, rotation and
/// orthogonal positive per-axis scale). Root scale acts componentwise on each
/// part's local dimensions before its local rotation: centres scale by the root
/// scale, box extents scale per axis, and a capsule scales its axis half-length
/// with the local `y` scale and its radius with the equal `x`/`z` perpendicular
/// scale (unequal perpendicular scale is rejected).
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
            && self.parts.iter().all(CompositePart3D::valid)
    }
}

/// Dynamic rigid composite: local box and capsule parts that move as one rigid
/// assembly.
///
/// The node's root translation is the body-frame origin, the root rotation is
/// the assembly orientation, and the root scale acts componentwise on each
/// part's local dimensions before its local rotation: part centres scale by the
/// root scale, box extents scale per axis (then `local_rotation` orients the
/// scaled box in the root frame), and a capsule scales its axis half-length
/// with the local `y` scale and its radius with the equal `x`/`z` perpendicular
/// scale (unequal perpendicular scale is rejected with a clear error). `mass`
/// is the total mass, split equally across parts;
/// `restitution` and `friction` apply to every part. The mass-weighted centre
/// of mass is generally offset from the root origin, and dynamics (linear
/// impulse, torque, off-centre impulse and inertia) act about that centre of
/// mass. Capsule/rotated parts always run an oriented composite path and, when
/// the checkpoint carries this dynamic composite, checkpoint version 10 (static
/// composite colliders alone are scene data and never select v10). Dynamic
/// composites require an oriented-capable scene (no triangle meshes or joints);
/// identity box composites in legacy mixed scenes keep the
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
            && self.parts.iter().all(CompositePart3D::valid)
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
/// survive without offset-reconstruction roundoff. Version 10 adds the exact
/// root orientation (`orientation`) for extended composite groups.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene3dCompositeRootCheckpoint {
    pub owner: ObjectId,
    pub root: [u64; 3],
    /// Exact f64 body orientation bits for extended composite groups (v10):
    /// keeping the root orientation in the wire makes v10 restore idempotent
    /// (part world orientations are `R * local_orientation`). Absent for
    /// v6-v9 wires and legacy box composite groups.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orientation: Option<[u64; 4]>,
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

/// One dynamic rigid composite: its owner and its parts.
///
/// Legacy box-only composites keep the historical layout: each part is an
/// oriented part box in `bodies` (`body_indices`), its scaled root-frame
/// centre is in `offsets`, and all part boxes mirror the shared body state
/// (state authoritative on the part boxes).
///
/// Extended composites (any capsule part or non-identity part local rotation)
/// keep no part boxes in `bodies`; their `extended_parts` store core composite
/// parts (oriented boxes/capsules with local offsets and orientations) and the
/// group itself carries the authoritative dynamic state (`root`, `orientation`,
/// `velocity`, `angular_velocity`, `sleeping`). `body_indices`/`offsets` stay
/// empty for extended groups. `root` is the authoritative body-frame origin
/// (the scene root translation), kept separately so precise f64 root
/// translations do not lose bits to offset reconstruction.
#[derive(Debug)]
struct CompositeGroup {
    owner: NodeId,
    body_indices: Vec<usize>,
    offsets: Vec<[f64; 3]>,
    root: [f64; 3],
    extended_parts: Vec<CompositePart>,
    orientation: [f64; 4],
    velocity: [f64; 3],
    angular_velocity: [f64; 3],
    sleeping: bool,
}

/// One extended static composite (capsule or locally rotated parts) kept as a
/// core static composite compound instead of expanded box statics.
#[derive(Clone, Debug)]
struct StaticCompositeScene {
    owner: NodeId,
    body: StaticOrientedComposite3D,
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
    /// Static composites with capsule or locally rotated parts; identity
    /// box-only static composites stay expanded into `statics` bit for bit.
    static_composites: Vec<StaticCompositeScene>,
    /// Bounded oriented triangle mesh built from `triangles` (same order).
    /// `None` when the scene has no triangles or they cannot form a valid
    /// bounded mesh.
    oriented_mesh: Option<OrientedTriangleMesh3D>,
    groups: Vec<CompositeGroup>,
    /// True when any active dynamic or static composite uses a capsule part or
    /// a non-identity local part rotation (the extended composite layout).
    /// Static-only extended colliders are scene data: checkpoints carry v10
    /// only when extended dynamic composite state is present (`groups`), and a
    /// static-only scene otherwise keeps the historical v1/box/sphere/capsule
    /// layout.
    composite_parts_extended: bool,
    joints: Vec<constraints::Joint>,
    /// True when the scene has no triangle mesh or its triangles form a
    /// representable oriented mesh (with or without joints), so an oriented
    /// solver (box/sphere/capsule, composite-inclusive, mesh-inclusive, or
    /// joint-inclusive including joint+mesh) can own a tick. Unconvertible
    /// meshes keep the legacy mixed fallback; identity/rest joint scenes keep
    /// it until oriented joint mode becomes active.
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
    /// True when a joint scene (mesh-free or mesh+joint) entered oriented
    /// joint mode: an oriented-joint tick ran, a box/capsule/composite angular
    /// or orientation command was accepted, the authored state or joint frames
    /// require oriented stepping, or a v8/v9 checkpoint was restored. Sticky so
    /// an identity reset still publishes through the oriented joint solver and
    /// keeps the v8/v9 layout. Legacy v1-v6 saves of joint scenes restore on
    /// the historical legacy-mixed path and leave this false. Carried across
    /// rebinds; mesh-free scenes checkpoint v8, joint+mesh scenes v9.
    joint_oriented_ever: bool,
    /// True when the current state came from restoring a historical legacy
    /// save on the migration layout (joint scenes that did not restore into
    /// sticky oriented joint mode). Such a scene stays on the legacy mixed path
    /// until an angular/orientation command, an oriented tick or a rebind
    /// upgrade it; a moving support tick does not silently opt it into the
    /// oriented solver even if the authored scene carries oriented joint
    /// features (the documented v1-v6 migration route). Built legacy scenes
    /// have this false, so a moving platform that starts rotating can enter
    /// oriented joint mode on demand.
    legacy_migration: bool,
    scene: voxy_scene::SceneId,
    bindings: crate::body_bindings::Bindings,
}

impl Scene3dPhysics {
    /// Samples active root bodies and static boxes, without dynamic joints.
    /// Rebuild after changing the scene topology, activity or authored body sizes.
    /// # Errors
    /// Rejects malformed descriptors, non-root boxes/capsules/composites,
    /// rotated dynamic composites in a legacy-only scene (a triangle mesh that
    /// cannot form a valid bounded mesh), capacity overflow, non-finite
    /// transforms, non-finite or zero rotations and (for oriented-capable joint
    /// scenes) invalid oriented joint endpoints, frames, anchors or
    /// near-antiparallel hinge axes. A box, sphere or capsule reads its root
    /// rotation as its initial orientation (a capsule's axis is rotated local
    /// `+Y`); a dynamic composite reads its root rotation as the assembly
    /// orientation and a static composite's world transform places and rotates
    /// its parts. Static triangle meshes are converted to a bounded oriented
    /// mesh (in component/triangle order); scenes with a valid mesh and any
    /// authored oriented state start in oriented mesh mode (or oriented
    /// joint+mesh mode when joints are present), and mesh-free joint scenes
    /// start in oriented joint mode when the authored state or a weld/hinge
    /// frame requires oriented stepping. Oriented joint features in a scene
    /// with an unconvertible mesh are rejected.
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
        validate_step_descriptors(scene)?;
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
        let oriented_mesh = build::oriented_triangle_mesh(&triangles);
        let mut static_composites = Vec::new();
        build::collect_composite_statics(
            scene,
            box_limit,
            bodies.len(),
            &mut statics,
            &mut static_owners,
            &mut static_composites,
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
            static_composites,
            oriented_mesh,
            groups,
            composite_parts_extended: false,
            joints: Vec::new(),
            oriented_capable: false,
            oriented_ever: false,
            capsule_oriented_ever: false,
            composite_oriented_ever: false,
            mesh_oriented_ever: false,
            joint_oriented_ever: false,
            legacy_migration: false,
            scene: scene.identity(),
            bindings: crate::body_bindings::Bindings::spatial(scene, max_bodies)?,
        };
        state.bind(scene, resolve)?;
        // A scene is oriented-capable when it has no triangle mesh or its
        // static triangles form a valid bounded mesh — with or without joints.
        // Mesh+joint scenes enter the joint+mesh oriented path when the authored
        // state or a joint frame/feature requires oriented stepping; identity/
        // rest mesh+joint scenes keep the historical legacy-mixed path bit for
        // bit. Unconvertible meshes stay legacy-only.
        state.oriented_capable = state.triangles.is_empty() || state.oriented_mesh.is_some();
        state.composite_parts_extended = state.groups.iter().any(CompositeGroup::is_extended)
            || !state.static_composites.is_empty();
        let joint_features_oriented =
            !state.joints.is_empty() && state.joints_need_oriented(scene)?;
        let joints_want_oriented = joint_features_oriented
            || (!state.joints.is_empty() && state.has_initial_oriented_state());
        state.mesh_oriented_ever = state.oriented_capable
            && state.joints.is_empty()
            && state.mesh_available()
            && state.has_initial_oriented_state();
        state.joint_oriented_ever =
            state.oriented_capable && !state.joints.is_empty() && joints_want_oriented;
        // Oriented joint features need the oriented joint solver; an
        // unconvertible mesh scene can only run the legacy point-link, which
        // would silently ignore them. Legacy-compatible joints with rotated
        // unqueued bodies keep the historical conservative mesh fallback.
        if joint_features_oriented && !state.oriented_capable {
            return Err(
                "oriented joint features require a convertible triangle mesh in a mesh scene"
                    .into(),
            );
        }
        if state.oriented_capable && !state.joints.is_empty() {
            // Validate the oriented joint conversion (anchors, world frames,
            // handles, near-antiparallel hinge axes) before accepting the scene.
            state.validate_oriented_joints(scene)?;
        }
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
            || (self.mesh_oriented_ever
                && next.oriented_capable
                && next.joints.is_empty()
                && next.mesh_available());
        next.joint_oriented_ever = next.joint_oriented_ever
            || (self.joint_oriented_ever && next.oriented_capable && !next.joints.is_empty());
        next.legacy_migration = self.legacy_migration && !next.use_oriented_step();
        Ok(Some(next))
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
        // Unity `Rigidbody.drag` / `angularDrag` parity: damp the dynamic state
        // exactly once, before the selected solver snapshots its bodies. Zero
        // damping is a no-op; a failed step restores the pre-damping
        // velocities so a rejected tick leaves solver state untouched.
        // Unity `Rigidbody.gravityScale` parity runs next: after damping and
        // before the solver, add the per-body `(scale - 1) * gravity * dt`
        // impulse so the solver's own `gravity * dt` yields `scale * gravity`.
        // Both plans are built before either hook mutates any velocity.
        let damping = damping::DampingStep::from_scene(scene, dt)?;
        let gravity_scale = gravity_scale::GravityScaleStep::from_scene(scene, gravity, dt)?;
        let damping_undo = self.apply_rigid_damping(&damping);
        let gravity_undo = self.apply_rigid_gravity_scale(&gravity_scale);
        let result = self.step_selected(scene, gravity, dt, iterations, platform);
        if result.is_err() {
            // Restore in reverse order: gravity impulse (applied after damping)
            // first, then the pre-damping velocities.
            if let Some(undo) = gravity_undo {
                undo.restore(self);
            }
            if let Some(undo) = damping_undo {
                undo.restore(self);
            }
        }
        result
    }

    /// Dispatches one step to the solver branch selected by the current scene
    /// state. Velocities have already been damped by
    /// [`Scene3dPhysics::apply_rigid_damping`] and scaled by
    /// [`Scene3dPhysics::apply_rigid_gravity_scale`].
    fn step_selected(
        &mut self,
        scene: &mut SceneGraph,
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
        platform: Option<&crate::PlatformMotion>,
    ) -> Result<(), GameplayError> {
        if self.oriented_capable
            && !self.joints.is_empty()
            && self.has_moving_support(scene, platform)?
        {
            // Moving kinematic supports: a fully legacy-safe joint scene
            // (axis-aligned jointed owners/targets, legacy-compatible joints,
            // no rotated/spinning dynamic bodies, composites or statics, and
            // identity joint-target world frames including parents/kinematic
            // anchors) keeps the round-22 legacy link fallback for exact legacy
            // compatibility; it carries the platform anchor velocity. Any
            // oriented state or feature runs the oriented joint(+mesh) solver,
            // whose moving world anchors carry the accepted anchor point
            // velocity and frame angular velocity so oriented joints inherit
            // platform motion continuously. A joint scene that was built on the
            // legacy layout but whose moving support is not legacy-safe (for
            // example a platform that starts yawing after build) enters sticky
            // oriented joint mode on that tick instead of silently dropping the
            // rotated target frame.
            let legacy_safe = self.legacy_safe_for_moving_support(scene)?;
            if legacy_safe {
                return self.step_legacy(scene, gravity, dt, iterations, platform);
            }
            if self.use_oriented_step() {
                return self.step_oriented(scene, gravity, dt, iterations, platform);
            }
            // A built legacy-layout joint scene whose moving support becomes
            // oriented after build (e.g. a platform that starts yawing) enters
            // sticky oriented joint mode on this tick instead of silently
            // dropping the rotated target frame. Historical legacy saves on the
            // migration route keep the legacy path until an angular command or
            // oriented tick upgrades them.
            if !self.legacy_migration && self.has_rotated_moving_support(scene, platform)? {
                self.oriented_ever = true;
                self.joint_oriented_ever = true;
                return self.step_oriented(scene, gravity, dt, iterations, platform);
            }
            return self.step_legacy(scene, gravity, dt, iterations, platform);
        }
        if self.use_oriented_step() {
            return self.step_oriented(scene, gravity, dt, iterations, platform);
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

    pub(super) fn owners(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.bodies[..self.single_boxes()]
            .iter()
            .map(|entry| entry.owner)
            .chain(self.groups.iter().map(|entry| entry.owner))
            .chain(self.spheres.iter().map(|entry| entry.owner))
            .chain(self.capsules.iter().map(|entry| entry.owner))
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
    Ok(crate::axis_rotation::normalized(raw))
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
mod damping_tests;

#[cfg(test)]
mod gravity_scale_tests;

#[cfg(test)]
mod composite_tests;

#[cfg(test)]
mod mesh_tests;

#[cfg(test)]
mod extended_composite_tests;

#[cfg(test)]
mod oriented_joint_mesh_tests;

#[cfg(test)]
mod oriented_joint_tests;

#[cfg(test)]
mod oriented_tests;

#[cfg(test)]
mod overlap_tests;

#[cfg(test)]
mod swept;
