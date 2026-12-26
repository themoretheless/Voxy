//! Oriented 3D shapes against a static triangle mesh: bounded validated mesh
//! with a deterministic BVH, exact triangle contacts, sequential-impulse
//! stepping and conservative CCD.
//!
//! This module closes the "arbitrary oriented shapes against a triangle mesh"
//! gap next to [`crate::oriented_3d`] (OBBs), [`crate::oriented_capsule_3d`]
//! (capsules and spheres) and [`crate::oriented_composite_3d`] (multi-part
//! rigid bodies). Those cores remain the source of truth for shape primitives,
//! inertia tensors and pair contacts between oriented shapes; this module adds:
//!
//! 1. [`TriangleMesh3D`] - a bounded static triangle mesh with optional
//!    precomputed normals, geometry validation and a deterministic BVH broad
//!    phase ([`mesh`]).
//! 2. Exact contacts between sphere, capsule, OBB and composite parts and a
//!    triangle, plus mesh-level contact lists, gap and overlap helpers
//!    ([`contacts`]).
//! 3. Stepping dynamic OBBs, capsules, spheres and composites against a static
//!    triangle mesh with sequential impulses, angular terms, Coulomb friction,
//!    restitution, linear position correction, sleeping and wake-up
//!    ([`solver`]); [`step_oriented_bodies_against_mesh_3d`].
//! 4. Conservative continuous collision detection for fast or spinning bodies
//!    against thin triangle meshes ([`sweep`]);
//!    [`step_oriented_bodies_against_mesh_3d_ccd`].
//!
//! # Conventions
//!
//! Every contact normal points **from the dynamic shape toward the triangle
//! mesh**, so a positive normal impulse pushes the shape along `-normal` (away
//! from the mesh), matching the normal convention of the oriented cores. A
//! positive [`TriangleContactPoint::penetration`] is overlap; a negative value
//! inside the contact tolerance band is a resting gap. Contact points sit at
//! the midpoint of the overlap along the normal (matching OBB-OBB and
//! capsule-OBB manifolds); points are ordered lexicographically by position,
//! then penetration.
//!
//! The static mesh is material-less: each body or composite part supplies its
//! own `friction` and `restitution` against the mesh. Contact tolerance follows
//! the oriented cores (`CONTACT_TOLERANCE_FACTOR` of the larger extent); the
//! solver additionally uses the contact skin (`CONTACT_SKIN_FACTOR` of the
//! shape's smallest feature) and treats pairs inside the near-contact band
//! with feature-size-limited substeps in continuous mode.
//!
//! # Scope
//!
//! The solver in this module handles dynamic bodies against the static triangle
//! mesh only: body-body contacts between dynamic shapes and collisions against
//! static OBBs, capsules, spheres or composites remain the responsibility of
//! the existing oriented cores (`step_oriented_scene_with_capsules_3d`,
//! `step_oriented_composites_3d`). Scene-level stepping that combines both is
//! provided by the composite world's static-mesh extension
//! (`oriented_composite_3d::step_oriented_scene_with_mesh_3d[_ccd]`), which
//! reuses this module's triangle contacts, tolerances, sweep bound and sleep
//! speed limit alongside the oriented pair solver. Triangle meshes are static
//! and material-less; they are not integrated as dynamic bodies.
//!
//! # Contact pair matrix
//!
//! | dynamic body | mesh contact | solver | conservative CCD |
//! |---|---|---|---|
//! | sphere | exact closest point (face/edge/vertex) | yes | yes |
//! | oriented capsule | exact segment-triangle closest, face/edge/vertex, up to 2 points | yes | yes |
//! | oriented box (OBB) | 13-axis SAT (3 box faces + triangle plane + 9 edge-edge), face clipping / edge closest points | yes | yes |
//! | oriented composite (box/capsule/sphere parts) | per-part contacts in part order, triangle order | yes | yes |
//!
//! # CCD approximation
//!
//! Continuous mode (`_ccd`) advances to conservative lower bounds of the
//! earliest impact and resolves contacts there before integrating the
//! remaining time, so fast or spinning bodies cannot tunnel through a thin
//! triangle mesh. For a composite part with COM velocity `v_com`, angular
//! velocity `omega` and arm `arm = part_center - com`, the part centre moves as
//! `com + v_com * t + R(t) * arm`; on a fixed candidate axis `n` the projected
//! gap closes at rate at most
//! `|v_com . n| + |omega| * (|arm| + rotation_radius)`. The `|omega| * |arm|`
//! orbit term is required: the instantaneous part-centre velocity
//! `v_com + omega x arm` can be momentarily perpendicular to `n` while the
//! orbit still carries the part into the mesh within the tick. The maximum of
//! `clearance / closing_rate` over the candidate axes is a conservative lower
//! bound on the first contact time. Pure COM translation along the current
//! separating normal reduces to the exact entry time; rotating shapes and
//! orbiting composite parts use the conservative closing rate instead of a
//! closed-form swept volume. The swept broad-phase reach
//! (`|v_com| + |omega| * (|arm| + bounding_radius)`) and the near-contact band
//! substep limit (`|v_com| + |omega| * (|arm| + rotation_radius)`) use the same
//! decomposition, so a part cannot skip the contact band and the mesh cannot
//! pass through a body or an orbiting part within one substep. The sweep is
//! conservative rather than exact for spinning or orbiting parts, and the
//! contact skin / near-contact band are documented approximations.
//!
//! # Sleep approximation
//!
//! A supported body sleeps only when its contact impulses balance its weight
//! (impulse-weighted normal and friction wrench about the centre of mass) and
//! its post-solve sleep speed is at most both [`SLEEP_LINEAR_VELOCITY_3D`] and
//! `0.05 * |gravity| * dt`. For a body on a slope with insufficient friction
//! the post-solve residual is the downhill acceleration `a` times `dt`; if
//! `a <= 0.05 * |gravity|` the body can be put to sleep and stay frozen on the
//! gentle slope (for zero friction that is roughly `2.9` degrees; the 20-degree
//! slope tests exercise both holding and sliding). This is a documented
//! residual of the sleep model rather than a friction solve failure; steep
//! slopes with insufficient friction stay awake and slide.
//!
//! # Limits and atomicity
//!
//! At most [`MAX_MESH_TRIANGLES`] triangles and [`MAX_MESH_VERTICES`]
//! vertices, [`MAX_BODIES_3D`] dynamic bodies, [`MAX_TOTAL_PARTS_3D`] parts
//! across one scene, [`MAX_CONTACTS_3D`] contact constraints and
//! [`MAX_IMPACTS_3D`] impact/advance iterations per continuous tick;
//! [`MAX_BROADPHASE_CANDIDATES_3D`] part-triangle candidates per pass bound
//! the broad-phase work. Exceeding a limit returns
//! [`OrientedTriangle3dError::Capacity`]. Every step validates configuration,
//! capacities, bodies and mesh before touching the caller's slices and runs on
//! private copies, so an error leaves the input bodies and mesh unchanged.

mod contacts;
mod mesh;
mod mesh_contacts;
mod solver;
mod sweep;

pub use contacts::*;
pub use mesh::*;
pub use mesh_contacts::*;
pub use solver::*;
pub use sweep::*;

// Internal helpers shared with the composite-inclusive scene step that
// combines static triangle-mesh contacts with oriented body/static contacts.
pub(crate) use contacts::{shape_bounding_radius, shape_triangle_proximity};
pub(crate) use mesh_contacts::shape_mesh_nearest;
pub(crate) use sweep::swept_lower_bound;

/// Maximum number of triangles in one mesh.
pub const MAX_MESH_TRIANGLES: usize = 65_536;
/// Maximum number of vertices in one mesh (three per triangle).
pub const MAX_MESH_VERTICES: usize = 3 * MAX_MESH_TRIANGLES;
/// Maximum absolute coordinate of a mesh vertex.
pub const MAX_MESH_COORDINATE: f64 = 1.0e6;
/// Maximum axis-aligned span of a mesh (`max - min` per axis).
pub const MAX_MESH_EXTENT: f64 = 1.0e6;
/// Relative area below which a triangle is rejected as degenerate:
/// `|(b - a) x (c - a)| <= factor * longest_edge^2`.
pub const MIN_TRIANGLE_AREA_FACTOR: f64 = 1e-12;

/// Maximum dynamic bodies (boxes, capsules, spheres and composites together)
/// in one bounded step.
pub const MAX_BODIES_3D: usize = 1024;
/// Maximum number of dynamic parts (composite parts plus one part per simple
/// body) in one bounded step.
pub const MAX_TOTAL_PARTS_3D: usize = 4096;
/// Maximum number of contact constraints collected in one solver pass.
pub const MAX_CONTACTS_3D: usize = 65_536;
/// Maximum impact/advance iterations in one continuous tick.
pub const MAX_IMPACTS_3D: usize = 1024;
/// Maximum part-triangle broad-phase candidates examined in one solver pass.
pub const MAX_BROADPHASE_CANDIDATES_3D: usize = 262_144;
/// Linear or rim speed below which a supported body may sleep.
pub const SLEEP_LINEAR_VELOCITY_3D: f64 = 0.05;
/// Relative tolerance factor for contact and query bands.
pub const CONTACT_TOLERANCE_FACTOR: f64 = 64.0 * f64::EPSILON;
/// Impacts slower than this do not bounce, keeping resting contacts stable.
pub const RESTITUTION_VELOCITY_THRESHOLD: f64 = 0.5;
/// Contact skin relative to the thinner participant's smallest feature.
///
/// Pairs inside this band are solved as contacts and, in continuous mode, are
/// advanced in feature-size-limited substeps. This keeps grazing/rolling
/// contacts out of asymptotic conservative-advancement loops and bounds
/// resting gaps by the skin. It is a documented approximation.
pub const CONTACT_SKIN_FACTOR: f64 = 1e-2;
/// Tolerance for accepting an orientation quaternion as unit length.
pub const ORIENTATION_UNIT_TOLERANCE: f64 = 1e-9;
/// Tolerance for accepting a capsule axis as unit length.
pub const AXIS_UNIT_TOLERANCE: f64 = 1e-6;

/// Failure of an oriented-triangle-mesh operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrientedTriangle3dError {
    /// Malformed mesh: non-finite or out-of-range vertex, out-of-range index,
    /// degenerate triangle, non-parallel normal or exceeded mesh budget.
    InvalidMesh,
    /// Malformed body, static data, orientation, impulse or non-finite state.
    InvalidBody,
    /// Bad gravity, timestep or iteration count.
    InvalidConfig,
    /// Body, part, contact, candidate or impact budget exceeded.
    Capacity,
}

impl std::fmt::Display for OrientedTriangle3dError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "oriented triangle-mesh error: {self:?}")
    }
}

impl std::error::Error for OrientedTriangle3dError {}

/// Speed used for sleeping: linear speed or rotational rim speed.
#[must_use]
pub fn sleep_speed_3d(velocity: [f64; 3], angular_velocity: [f64; 3], radius: f64) -> f64 {
    crate::math::norm(velocity).max(radius * crate::math::norm(angular_velocity))
}
