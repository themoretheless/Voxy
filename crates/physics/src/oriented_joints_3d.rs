//! Standalone oriented 3D joints and constraints for boxes, capsules, spheres
//! and oriented composites.
//!
//! This module is the joint companion of [`crate::oriented_3d`],
//! [`crate::oriented_capsule_3d`] and [`crate::oriented_composite_3d`]: one
//! bounded step integrates gravity, part-pair contacts, friction, restitution,
//! sleeping and rigid joints with full 3D angular dynamics. It works on the
//! same body types as the three cores and never requires the caller to convert
//! between them.
//!
//! # Joint matrix
//!
//! Jointed bodies can also collide with a static triangle mesh through
//! [`step_oriented_scene_with_mesh_and_joints_3d`] and its CCD variant
//! (`TriangleMesh3D` from [`crate::oriented_triangle_3d`]): every dynamic part
//! (composite parts included) resolves exact triangle contacts in the same
//! sequential-impulse pass as pair contacts and joints, using the triangle
//! core's per-shape manifolds, tolerances and material-less mesh rules (each
//! part's own friction and restitution). Mesh contacts participate in the
//! support-graph/hull sleep test and mesh scenes use the triangle core's
//! slope-sleep speed limit. Jointed bodies sleep through the joint/contact
//! island rule and a static-load probe (equilibrium under gravity, springs,
//! contacts and joints), so chains, pendulums and limit-loaded bodies freeze
//! only when they are actually supported and wake on commands, moving anchors,
//! motors, limit violations, spring imbalance or contact with an awake body.
//! The CCD variant
//! shares the bounded adaptive movement limit (linear and rotational rim
//! displacement, including joint anchor arms) with mesh contacts: crossing a
//! thin triangle, wall or floor cannot skip from one side to the other without
//! an overlapping substep endpoint, so no separate mesh sweep is needed. The
//! joint-only entry points above pass no mesh and keep their exact behaviour.
//! Moving world targets are supported directly: a [`JointEndpoint::MovingWorld`]
//! carries the current anchor pose plus its anchor point velocity and frame
//! angular velocity, and joint velocity constraints (spring damping, distance,
//! weld, hinge alignment/limits/motor) inherit that motion while position
//! projection keeps the target pose fixed and never moves it. The adaptive CCD
//! movement bound adds each moving anchor's point/frame speed as a constant
//! velocity term, so a body following a fast platform substeps before it can be
//! projected across a thin obstacle.
//!
//! Every joint connects two [`JointEndpoint`]s. An endpoint is a fixed world
//! anchor ([`JointEndpoint::World`]), a moving world anchor
//! ([`JointEndpoint::MovingWorld`], e.g. a kinematic platform or marker), an
//! anchor rigidly attached to a dynamic body ([`JointEndpoint::Dynamic`]) or an
//! anchor attached to a static body ([`JointEndpoint::Static`]). Dynamic bodies are addressed by
//! [`JointBodyHandle`] (`Obb`, `Capsule`, `Sphere` or `Composite`); static
//! bodies by [`JointStaticHandle`]. Each endpoint carries a local anchor point
//! and a local reference frame; the frame is the body-local identity by
//! default, so a local anchor is simply a body-local position and a hinge axis
//! is a body-local axis. For a composite the body frame is the authored part
//! frame (`center`/`orientation`), not the centre of mass: off-centre anchors
//! and anchors at the centre of mass therefore both resolve correctly.
//!
//! | Joint | Degrees of freedom | Primitives |
//! | --- | --- | --- |
//! | [`DistanceJoint3D`] | radial only | rest length, stiffness (`0` = rigid), damping, force cap (`None` = unlimited, `Some(0.0)` = no force) |
//! | [`FixedJoint3D`] | point coincident; orientation locked when `lock_orientation` | anchor coincidence, optional relative-orientation lock |
//! | [`HingeJoint3D`] | rotation about the hinge axis | anchor + axis alignment, optional angular limits, optional velocity motor with torque cap |
//!
//! A distance joint with `stiffness == 0` is a hard distance equality; with
//! `stiffness > 0` it is a Hookean spring-damper. Fixed joints always enforce
//! anchor coincidence (point-to-point); setting `lock_orientation` additionally
//! locks the endpoints' reference frames. Hinge joints align the two axes and
//! measure the hinge angle from the canonical perpendicular of each endpoint
//! frame, so at `reference_angle == 0` bodies with identical frames have angle
//! zero; the angle is wrapped to `(-pi, pi]` and limits must lie in `[-pi, pi]`.
//! Hinge axes whose resolved world directions are nearly antiparallel (negative
//! dot product with cross-product magnitude at most
//! [`HINGE_ANTIPARALLEL_TOLERANCE`]) are rejected with
//! [`OrientedJoints3dError::InvalidJoint`] at build time and during projection:
//! the alignment cross product vanishes and the hinge-angle sign is ambiguous,
//! so such a hinge could never align silently.
//!
//! # Solver
//!
//! The step mirrors the composite core: spring forces are applied as impulses
//! at the start pose and then gravity is added to awake bodies (so a resting
//! spring has no gravity-induced damping bias), then poses advance, position
//! projection removes contact penetration and joint position error, and
//! sequential impulses solve contact and joint velocity constraints
//! with the full 3x3 world inverse inertia (so off-centre anchors, composite
//! centre of mass offsets and non-diagonal composite inertia couple linear and
//! angular motion). Contact normal blocks use a Cholesky solve with a projected
//! Gauss-Seidel fallback; friction is a two-axis Coulomb disk; restitution uses
//! the more elastic material with a resting threshold.
//!
//! Joint velocity constraints are solved as projected Gauss-Seidel rows with
//! exact two-body effective masses: a 3x3 point block, a coupled 6x6 block for
//! a locked weld (linear impulse at the anchors plus angular impulse about the
//! centres of mass, so weld and orientation lock are one exact projection), and
//! angular rows for hinge axis alignment, motor and limits. Hinge limits and
//! motors are accumulated projected Gauss-Seidel constraints with one-sided
//! and symmetric impulse clamps.
//!
//! Joint position projection policy differs by constraint so that chains stay
//! convergent without giving up mass-weighted point/distance corrections:
//!
//! - A **rigid weld** (`FixedJoint3D` with `lock_orientation`) and a **hinge**
//!   move only the less-connected dynamic body of the joint (a fixed world or
//!   static endpoint never moves). A weld rotates that body onto the other and
//!   translates it to close the anchor offset; a hinge translates it to the
//!   shared anchor and rotates it about that anchor for axis alignment and
//!   angle limits. The other body, and any joint or world anchor attached to
//!   it, is left untouched, so alternating projection with other joints on the
//!   other body converges even for chains with large inertia ratios.
//! - A **fixed point-to-point** joint projects both bodies with the full 3x3
//!   mass-metric point block split by inverse mass and inverse inertia, so an
//!   off-centre anchor still produces the angular response; a **hard distance**
//!   constraint moves both bodies along the anchor line split by radial
//!   effective mass (the mass-weighted centre of mass is preserved by the
//!   correction). Springs apply forces only and are not position-projected.
//!
//! Contacts project both participants in every case.
//!
//! Contacts between two dynamic bodies directly connected by a joint are
//! disabled (the Box2D `collideConnected = false` default), so a weld or hinge
//! never fights contact penetration at its own anchor; a jointed body still
//! collides with every other dynamic or static body. All loops run in
//! deterministic order: bodies in slice order (composites, boxes, capsules,
//! spheres), contacts in sorted part-pair order and joints in slice order. No
//! warm starting is used, so a step is a pure function of its inputs.
//!
//! Jointed bodies sleep with combined joint and dynamic-contact islands: an
//! island may sleep when every member is below the sleep speed, every touching
//! joint is settled (anchors, alignment, weld orientation, hinge limits, no
//! moving target and no active motor target), the island is held by a fixed
//! anchor or by supported and balanced contacts, soft springs are at
//! equilibrium, and a static-load probe from rest under gravity, springs,
//! contacts and joints does not induce motion. Unjointed bodies keep the
//! support-graph and contact-hull test shared with the composite core. Sleeping
//! is immediate (no timer), so continuation from a checkpoint is bit-exact;
//! jointed bodies wake transitively on commands, moving world anchors, active
//! motors, violated limits, spring imbalance and contact with an awake body.
//!
//! [`step_oriented_bodies_with_joints_3d_ccd`] adds bounded adaptive
//! substepping. Before each substep the gravity and spring forces for that
//! substep are evaluated and the movement bound is computed from the resulting
//! acceleration-inclusive velocities, including rotational rim motion of parts
//! and joint anchors; the substep duration is shortened until each body's
//! linear and rotational rim displacement stays at most a quarter of the
//! smallest part feature (`CCD_MOTION_FRACTION`), and the bound is verified on
//! the prepared substep before any pose advances. Velocity changes left by the
//! previous substep's contact/joint/motor/limit solve are therefore also
//! included before the next advance, so a body starting at rest under gravity
//! or a spring/motor cannot tunnel a thin obstacle. Every substep runs the full
//! contact/joint solve. This is a conservative movement-limited continuous
//! approximation rather than a closed-form sweep. Total work is bounded: a
//! full-tick acceleration-inclusive displacement estimate above
//! [`MAX_SUBSTEPS_3D`] substeps, or an adaptive loop that needs more substeps,
//! returns [`OrientedJoints3dError::Capacity`] and publishes nothing.
//!
//! # Limits and atomicity
//!
//! At most [`MAX_BODIES_3D`] dynamic bodies, [`MAX_STATICS_3D`] static bodies,
//! [`MAX_PARTS_3D`] parts per composite, [`MAX_TOTAL_PARTS_3D`] parts per
//! scene, [`MAX_JOINTS_3D`] joints, [`MAX_CONTACTS_3D`] contact constraints and
//! [`MAX_ITERATIONS`] solver iterations (at least one). Errors are returned
//! before any caller slice is written: the step builds a private world, runs
//! entirely on it and publishes body state only after success, so an error
//! leaves every input unchanged.

mod contacts;
mod joints;
mod sleep;
mod solver;
mod types;
mod world;

#[cfg(test)]
mod mesh_tests;

#[cfg(test)]
mod moving_tests;

#[cfg(test)]
mod chain_tests;

#[cfg(test)]
mod sleep_tests;

pub use solver::{
    step_oriented_bodies_with_joints_3d, step_oriented_bodies_with_joints_3d_ccd,
    step_oriented_scene_with_mesh_and_joints_3d, step_oriented_scene_with_mesh_and_joints_3d_ccd,
};
pub use types::{
    DistanceJoint3D, FixedJoint3D, HingeJoint3D, HingeLimits, HingeMotor, JointBodyHandle,
    JointEndpoint, JointStaticHandle, OrientedJoint3D,
};
pub use world::{JointBodies3D, JointStatics3D};

/// Maximum number of dynamic bodies (composites plus boxes, capsules and
/// spheres) in one bounded step.
pub const MAX_BODIES_3D: usize = 1024;
/// Maximum number of static bodies (composites plus boxes, capsules and
/// spheres) in one bounded step.
pub const MAX_STATICS_3D: usize = 1024;
/// Maximum number of local parts in one composite.
pub const MAX_PARTS_3D: usize = 64;
/// Maximum number of parts (dynamic plus static) in one bounded step.
pub const MAX_TOTAL_PARTS_3D: usize = 4096;
/// Maximum number of joints in one bounded step.
pub const MAX_JOINTS_3D: usize = 1024;
/// Maximum number of contact constraints collected in one solver pass.
pub const MAX_CONTACTS_3D: usize = 65_536;
/// Maximum solver iterations accepted by a step.
pub const MAX_ITERATIONS: usize = 64;
/// Maximum adaptive substeps used by the continuous step, including the
/// acceleration-inclusive full-tick displacement estimate.
pub const MAX_SUBSTEPS_3D: usize = 256;
/// Linear or rim speed below which a supported body may sleep. Jointed
/// islands additionally require settled joints, spring equilibrium and a
/// static-load probe within a tighter balance tolerance.
pub const SLEEP_LINEAR_VELOCITY_3D: f64 = 0.05;
/// Relative tolerance factor for contact bands and queries.
pub const CONTACT_TOLERANCE_FACTOR: f64 = 64.0 * f64::EPSILON;
/// Impacts slower than this do not bounce, keeping resting contacts stable.
pub const RESTITUTION_VELOCITY_THRESHOLD: f64 = 0.5;
/// Contact skin relative to the thinner participant's smallest feature.
pub const CONTACT_SKIN_FACTOR: f64 = 1e-2;
/// Tolerance for accepting an orientation quaternion as unit length.
pub const ORIENTATION_UNIT_TOLERANCE: f64 = 1e-9;
/// Tolerance for accepting a hinge axis as unit length.
pub const AXIS_UNIT_TOLERANCE: f64 = 1e-6;
/// Near-antiparallel hinge axes are rejected: when the resolved world axes have
/// a negative dot product and their cross-product magnitude is at most this
/// tolerance, the alignment error vanishes and the hinge-angle sign is
/// ambiguous.
pub const HINGE_ANTIPARALLEL_TOLERANCE: f64 = 1e-3;

/// Fraction of the smallest part feature a body may travel in one adaptive CCD
/// substep.
const CCD_MOTION_FRACTION: f64 = 0.25;
/// Baumgarte velocity bias factor for joint position/orientation error.
const JOINT_BAUMGARTE: f64 = 0.2;
/// Baumgarte velocity bias factor for hinge angular limits.
const LIMIT_BAUMGARTE: f64 = 0.2;
/// Angular tolerance used to decide whether a hinge limit is active.
const LIMIT_SLOP: f64 = 1e-9;

/// Failure of an oriented joints step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrientedJoints3dError {
    /// Malformed body, static, orientation, anchor or non-finite state.
    InvalidBody,
    /// Malformed joint: non-finite parameter, non-unit axis, bad limits or
    /// motor, identical/static-only endpoints or an out-of-range body handle.
    InvalidJoint,
    /// Bad gravity, timestep, iteration count or substep requirement.
    InvalidConfig,
    /// Body, static, part, joint, contact or substep budget exceeded.
    Capacity,
}

impl std::fmt::Display for OrientedJoints3dError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "oriented 3D joints error: {self:?}")
    }
}

impl std::error::Error for OrientedJoints3dError {}
