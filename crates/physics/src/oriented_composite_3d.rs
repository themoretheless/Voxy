//! Oriented 3D rigid composites: multi-part rigid bodies with full 3D
//! orientation, mass properties, contact manifolds, sequential-impulse
//! dynamics, conservative CCD and query helpers.
//!
//! The 3D counterpart of [`crate::oriented_2d`] for articulated multi-part
//! assemblies, and the composite companion of [`crate::oriented_3d`] and
//! [`crate::oriented_capsule_3d`]. A composite is an ordered list of local
//! parts ([`CompositePart`]): oriented boxes and oriented capsules, each with a
//! local offset, a local unit orientation quaternion `[x, y, z, w]`, a positive
//! mass and per-part `restitution`/`friction` materials. Parts of one composite
//! move as one rigid body and never collide with each other; their order is the
//! deterministic contact order (`part_a`, then `part_b`), so reordering parts
//! reorders constraints but never changes the geometry.
//!
//! A body frame is the authoring frame of the parts. It is placed in the world
//! by `center` (the world position of the body-frame origin) and the unit
//! body-to-world orientation quaternion. The mass-weighted centre of mass is
//! generally offset from that origin ([`CompositeShape::center_of_mass_local`]);
//! every world part shape is `center + R * local_offset` and the world centre
//! of mass is `center + R * com_local`. Dynamics track the world centre of mass
//! (`velocity` is the centre-of-mass velocity and angular motion is about the
//! centre of mass), while the public body state keeps `center` and
//! `orientation` so the authoring frame stays intuitive. A capsule part's
//! symmetry axis is its local `+Y` axis; a sphere is a capsule with
//! `half_segment == 0` (the same convention as [`crate::oriented_capsule_3d`]).
//!
//! # Mass properties
//!
//! Each box part contributes the solid-cuboid inertia `m/3 * diag(hy^2+hz^2,
//! hx^2+hz^2, hx^2+hy^2)` about its own centre; each capsule part contributes
//! the solid-capsule inertia from [`crate::oriented_capsule_3d::capsule_inertia_3d`]
//! (axial about local `+Y`, perpendicular about the other axes). Part tensors
//! are rotated into the body frame by the part orientation and shifted to the
//! composite centre of mass with the parallel-axis theorem
//! `m * ((d.d) I - d d^T)` where `d = local_offset - com_local`:
//!
//! ```text
//! I_com = sum_i [ R_i I_i R_i^T + m_i ((d_i.d_i) I - d_i d_i^T) ]
//! ```
//!
//! The full 3x3 tensor is generally non-diagonal. Dynamics use the world tensor
//! `I_world = R I_com R^T` and its inverse `R I_com^-1 R^T`, so off-centre
//! impulses, torque and friction all couple through the full tensor. Angular
//! velocity is treated as constant between contacts (no gyroscopic term),
//! matching [`crate::oriented_3d`] and [`crate::oriented_capsule_3d`].
//!
//! # Static triangle-mesh extension
//!
//! [`step_oriented_scene_with_mesh_3d`] / [`step_oriented_scene_with_mesh_3d_ccd`]
//! extend the same world with an optional static
//! [`crate::oriented_triangle_3d::TriangleMesh3D`]: dynamic boxes, capsules,
//! spheres and composites (and composites' parts, including the orbit-aware
//! sweep bound) resolve exact per-triangle contacts and conservative mesh CCD
//! alongside their oriented pair contacts against static composites, boxes,
//! capsules and spheres. Mesh contacts are material-less (each part uses its
//! own friction and restitution), are ordered by part index then ascending
//! triangle index, and mesh scenes use the triangle core's slope-sleep speed
//! limit. The mesh-free entry points keep their original behaviour bit for bit.
//!
//! # Contacts and solver
//!
//! Part-pair contact manifolds reuse the exact helpers of the two round-17
//! cores: SAT OBB-OBB manifolds, capsule-OBB, capsule-capsule, sphere-OBB and
//! capsule-sphere contacts. A composite pair aggregates part pairs in
//! deterministic `(part index)` order. The solver runs the same sequential
//! impulse scheme as [`crate::oriented_3d`] over all dynamic bodies in a scene:
//! composites plus optional dynamic OBBs, capsules and spheres, against optional
//! static composites, OBBs, capsules and spheres. Multi-point normal blocks use
//! a Cholesky solve with a projected Gauss-Seidel fallback; friction is a
//! two-axis Coulomb disk; restitution uses the more elastic material with a
//! resting velocity threshold; a fixed surface prescribes tangential friction
//! and two dynamic surfaces use the larger friction; positional correction is
//! linear along the contact normal split by inverse mass. Sleeping uses a
//! support graph plus a contact-hull balance test around the centre of mass, so
//! an off-centre composite only sleeps when its centre of mass is supported by
//! the hull of its contact points.
//!
//! Continuous mode (`continuous = true`) advances conservatively to a lower
//! bound of the earliest impact and resolves it before advancing the remaining
//! time. The bound uses time-dependent support bounds on fixed candidate axes
//! for every part pair: a part's centre can move with the body centre of mass
//! and orbit it at speed at most `|omega| * |arm|`, and a rotating part's
//! support radius on any fixed axis can grow no faster than `|omega| * r_rot`
//! (`hx + hy + hz` for boxes, `half_segment` for capsules, zero for spheres).
//! Any fixed axis whose projected gap stays larger than tolerance separates the
//! pair, and at the first true contact every projected gap is at most the
//! tolerance, so the maximum per-axis closing bound is a lower bound on the
//! first contact time. Pure translation reduces to the exact entry time along
//! the closest direction; rotation uses this conservative bound. Pairs inside a
//! near-contact band (smallest part feature) advance in band-limited substeps so
//! grazing spin cannot cause asymptotic loops or tunnel. The sweep is
//! conservative rather than closed-form for spinning parts, and the near-contact
//! band and contact skin are documented approximations.
//!
//! # Limits and atomicity
//!
//! At most [`MAX_PARTS_3D`] parts per composite, [`MAX_BODIES_3D`] dynamic
//! bodies and [`MAX_STATICS_3D`] static bodies, [`MAX_TOTAL_PARTS_3D`] parts
//! across one scene, [`MAX_CONTACTS_3D`] contact constraints per pass and
//! [`MAX_IMPACTS_3D`] impact/advance iterations per continuous tick; iteration
//! counts outside `1..=64` are rejected. Exceeding a limit returns
//! [`OrientedComposite3dError::Capacity`]. Every step validates configuration,
//! capacities, bodies and statics before touching the caller's slices and runs
//! on private copies, so any error leaves all inputs unchanged.

mod body;
mod contacts;
mod part;
mod queries;
mod solver;
mod sweep;
mod world;

pub use body::*;
pub use contacts::*;
pub use part::*;
pub use queries::*;
pub use solver::*;
pub use world::*;

/// Maximum number of local parts in one composite.
pub const MAX_PARTS_3D: usize = 64;
/// Maximum number of dynamic bodies (composites plus OBBs, capsules and
/// spheres) in one bounded step.
pub const MAX_BODIES_3D: usize = 1024;
/// Maximum number of static bodies (composites plus OBBs, capsules and
/// spheres) in one bounded step.
pub const MAX_STATICS_3D: usize = 1024;
/// Maximum number of parts (dynamic plus static) in one bounded step.
pub const MAX_TOTAL_PARTS_3D: usize = 4096;
/// Maximum number of contact constraints collected in one solver pass.
pub const MAX_CONTACTS_3D: usize = 65_536;
/// Maximum impact/advance iterations in one continuous tick.
pub const MAX_IMPACTS_3D: usize = 1024;
/// Linear or rim speed below which a supported body may sleep.
pub const SLEEP_LINEAR_VELOCITY_3D: f64 = 0.05;
/// Relative tolerance factor for contact bands and queries.
pub const CONTACT_TOLERANCE_FACTOR: f64 = 64.0 * f64::EPSILON;
/// Impacts slower than this do not bounce, keeping resting contacts stable.
pub const RESTITUTION_VELOCITY_THRESHOLD: f64 = 0.5;
/// Contact skin relative to the thinner participant's smallest feature.
///
/// Pairs inside this band are solved as contacts instead of being swept; this
/// keeps grazing/rolling contacts out of asymptotic conservative-advancement
/// loops and bounds resting gaps by the skin. It is a documented approximation.
pub const CONTACT_SKIN_FACTOR: f64 = 1e-2;
/// Tolerance for accepting an orientation quaternion as unit length.
pub const ORIENTATION_UNIT_TOLERANCE: f64 = 1e-9;
/// Maximum solver iterations accepted by a step.
pub const MAX_ITERATIONS: usize = 64;

/// Failure of an oriented composite operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrientedComposite3dError {
    /// Malformed part, composite, body, static, orientation, impulse or
    /// non-finite state.
    InvalidBody,
    /// Bad gravity, timestep, iteration count or torque duration.
    InvalidConfig,
    /// Body, static, part, contact or impact budget exceeded.
    Capacity,
}

impl std::fmt::Display for OrientedComposite3dError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "oriented 3D composite error: {self:?}")
    }
}

impl std::error::Error for OrientedComposite3dError {}

/// Speed used for sleeping: linear speed or rotational rim speed.
#[must_use]
pub fn sleep_speed_3d(velocity: [f64; 3], angular_velocity: [f64; 3], radius: f64) -> f64 {
    crate::math::norm(velocity).max(radius * crate::math::norm(angular_velocity))
}
