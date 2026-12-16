//! Oriented 3D rigid boxes (OBB): angular dynamics, SAT contact manifolds and
//! swept CCD.
//!
//! The 3D counterpart of [`crate::oriented_2d`]. A box is centred at `center`
//! with half extents `half_extents` and a unit orientation quaternion
//! `[x, y, z, w]` (body-to-world). Every dynamic body carries a world-frame
//! velocity, angular velocity and a solid-cuboid inertia tensor. For full side
//! lengths `(2*hx, 2*hy, 2*hz)` the local inertia about the centre is
//!
//! ```text
//! I = m/12 * diag((2*hy)^2 + (2*hz)^2,
//!                 (2*hx)^2 + (2*hz)^2,
//!                 (2*hx)^2 + (2*hy)^2)
//!   = m/3  * diag(hy^2 + hz^2, hx^2 + hz^2, hx^2 + hy^2)
//! ```
//!
//! in the box's local frame; the solver uses the world tensor
//! `R * I * R^T` and its inverse. The formula matches the 2D rectangle inertia
//! `m*(w^2+h^2)/12` for the full width `w = 2*hx` and height `h = 2*hy`.
//!
//! Collision detection uses the separating axis theorem with 15 candidate
//! axes: the three face normals of each box and the nine edge-edge cross
//! products. The minimum-overlap axis wins, with deterministic tie-breaking in
//! the fixed order A faces, B faces, then edge pairs row-major. The contact
//! normal points from the first box toward the second box, so a positive normal
//! impulse moves the first box along `-normal` and the second along `+normal`.
//! Face contacts clip the incident face against the reference face rectangle
//! and produce up to four contact points sorted lexicographically by position;
//! edge-edge contacts produce one point at the midpoint of the closest points
//! of the two support edges. Penetration depth is the overlap along the winning
//! SAT axis. Axis-aligned boxes are ordinary OBBs with identity rotation, and
//! [`Obb3::from_aabb`], [`ObbBody3D::from`] and [`StaticObb3D::from`] convert
//! from the legacy AABB types.
//!
//! Contact restitution uses the more elastic material; a fixed surface
//! prescribes tangential friction (two dynamic bodies use the larger friction),
//! matching [`crate::oriented_2d`] and the legacy 3D material rule. Contact
//! manifolds are solved with sequential impulses: multi-point normal blocks use
//! a small Cholesky solve with a projected Gauss-Seidel fallback, and each
//! point applies a two-axis Coulomb friction impulse clamped to the friction
//! disk `|j_t| <= friction * j_n`. Normal and friction impulses include the
//! full 3x3 world-space inverse inertia terms. Contacts slower than
//! [`RESTITUTION_VELOCITY_THRESHOLD`] are inelastic so resting bodies can
//! sleep without micro-bouncing. Position correction is linear (moved along the
//! contact normal by the penetration split by inverse mass), mirroring 2D;
//! rotational position correction is intentionally left to the angular
//! dynamics, which resolves tilt through the contact torque.
//!
//! Continuous mode advances bodies to their earliest impact and resolves the
//! contact there before integrating the rest of the tick. Sweeps are exact for
//! pure translation (swept SAT over all 15 axes). When either body rotates the
//! contact time uses a conservative closing bound: the projection radius of an
//! OBB on a fixed axis can grow no faster than `|omega| * (hx + hy + hz)`, so
//! the gap on every one of the 15 current SAT axes (both boxes' face normals
//! and the nine edge-edge cross products) closes at a bounded rate. Any fixed
//! axis whose gap stays positive separates the boxes, and at the first true
//! contact every fixed axis gap must be non-positive; the maximum per-axis
//! closing bound is therefore a lower bound on the first contact time. The
//! loop recomputes after advancing, so a translating or rotating box cannot
//! tunnel through a static OBB. Including the edge-edge axes is required when
//! the only separating axis is an edge-edge cross product: all six face-axis
//! gaps can already be non-positive while the boxes are still apart. The broad
//! phase is sized so every near-contact pair, including edge-edge-separated
//! pairs whose enclosing AABB gap exceeds the SAT gap, reaches the sweep and
//! band logic.
//!
//! As in 2D, a contact skin ([`CONTACT_SKIN_FACTOR`] of the thinner
//! participant's smallest half extent) bounds resting gaps. In addition, pairs
//! whose SAT gap is at most the thinnest participant's smallest half extent are
//! treated as near-contact: they are advanced with the in-contact substep
//! limit, which uses the same closing-rate bound over all 15 axes and keeps any
//! penetration below that half extent. This keeps a fast-spinning box near a
//! thin obstacle out of asymptotic conservative-advancement loops (a corner
//! near the turning point of its projection radius closes far slower than the
//! worst rate bound) without allowing a tunnel through the obstacle. The
//! contact time for spinning boxes is conservative rather than closed-form,
//! and the skin and near-contact band are documented approximations.
//!
//! Limits: at most [`MAX_BODIES_3D`] dynamic bodies and [`MAX_BODIES_3D`]
//! static boxes, [`MAX_CONTACTS_3D`] contact constraints, and
//! [`MAX_IMPACTS_3D`] impact/advance iterations per continuous tick. Exceeding a
//! limit returns [`Oriented3dError::Capacity`]; every error leaves the input
//! slice unchanged.
//!
//! Geometry (primitives, inertia, SAT manifolds, sphere-OBB and tolerance
//! helpers) lives in `geometry`, query helpers and sweeps in `queries`, body
//! types in `body` and the stepping loop in `solver`; all are re-exported here.
//!
//! [`step_oriented_scene_3d`] extends the same world with dynamic and static
//! spheres ([`OrientedBodies3D`]/[`OrientedStatics3D`]) so a box/sphere scene
//! can be simulated in one pass: sphere-OBB and sphere-sphere contacts share
//! the sequential-impulse solver, rolling friction and sleeping. Sphere sweeps
//! use a conservative closing-rate bound (a sphere's rotation does not change
//! its shape). [`step_oriented_scene_with_capsules_3d`] additionally adds
//! dynamic and static oriented capsules from `oriented_capsule_3d`
//! (capsule-capsule, capsule-OBB and capsule-sphere contacts, solid-capsule
//! inertia and conservative closing-bound sweeps). The box-only entry points
//! keep their original behaviour and ordering untouched.

mod body;
mod geometry;
mod mixed;
mod quat;
mod queries;
mod solver;

pub use body::*;
pub use geometry::*;
pub use mixed::{
    OrientedBodies3D, OrientedStatics3D, step_oriented_scene_with_capsules_3d,
    step_oriented_scene_with_capsules_3d_ccd,
};
pub use quat::*;
pub use queries::*;
pub use solver::*;

/// Maximum dynamic bodies or static OBBs in one solver world.
pub const MAX_BODIES_3D: usize = 2048;
/// Maximum contact constraints collected in one solver pass.
pub const MAX_CONTACTS_3D: usize = 65_536;
/// Maximum impact/advance iterations in one continuous tick.
pub const MAX_IMPACTS_3D: usize = 1024;
/// Linear or rim speed below which a supported body is allowed to sleep.
pub const SLEEP_LINEAR_VELOCITY_3D: f64 = 0.05;
/// Relative tolerance factor for contact and query bands, shared with 2D.
pub const CONTACT_TOLERANCE_FACTOR: f64 = 64.0 * f64::EPSILON;
/// Impacts slower than this do not bounce, keeping resting contacts stable.
pub const RESTITUTION_VELOCITY_THRESHOLD: f64 = 0.5;
/// Contact skin relative to the thinner participant's smallest half extent.
///
/// Pairs inside this band are solved as contacts instead of being swept; this
/// keeps grazing/rolling contacts out of asymptotic conservative-advancement
/// loops and bounds resting gaps by the skin. It is a documented approximation.
pub const CONTACT_SKIN_FACTOR: f64 = 1e-2;
/// Tolerance for accepting an orientation quaternion as unit length.
pub const ORIENTATION_UNIT_TOLERANCE: f64 = 1e-9;

/// Speed used for sleeping: linear speed or rotational rim speed.
#[must_use]
pub fn sleep_speed_3d(velocity: [f64; 3], angular_velocity: [f64; 3], radius: f64) -> f64 {
    crate::math::norm(velocity).max(radius * crate::math::norm(angular_velocity))
}

#[cfg(test)]
mod tests;
