//! Mixed box/sphere/capsule shapes and pair dispatch for the oriented scene
//! step.
//!
//! The box-only solver path is unchanged; these helpers let
//! [`super::step_oriented_scene_3d`] add dynamic and static spheres, and
//! [`super::step_oriented_scene_with_capsules_3d`] add dynamic and static
//! oriented capsules, to the same world. Box-box pairs keep the 15-axis SAT
//! manifold and swept SAT sweep; sphere-OBB, capsule-OBB, capsule-sphere and
//! capsule-capsule pairs use the exact contact manifolds and closest-approach
//! helpers from `oriented_3d`/`oriented_capsule_3d`; sphere-sphere pairs use an
//! exact radial contact. Sphere and capsule sweeps use a conservative closing
//! bound over the relative centre speed and each shape's rotational surface
//! speed; advancing to `gap / closing` cannot tunnel.
use super::body::{ObbBody3D, StaticObb3D};
use super::geometry::{
    ContactManifold3, ContactPoint3, Obb3, sat_best_axis, sat_manifold_with_tolerance,
    sphere_obb_gap, sphere_obb_manifold_with_tolerance,
};
use super::quat::{quat_axes, quat_rotate};
use super::queries::{rotation_rate_bound_3d, swept_entry_3d};
use super::solver::step_world;
use super::{CONTACT_SKIN_FACTOR, CONTACT_TOLERANCE_FACTOR, Oriented3dError};
use crate::math::{add, dot, norm, scale, sub};
use crate::oriented_capsule_3d::{
    ContactManifold3D, OrientedBox3D, OrientedCapsule3, OrientedCapsuleBody3D,
    StaticOrientedCapsule3D, capsule_capsule_contact_with_tolerance, capsule_capsule_gap_3d,
    capsule_obb_contact_with_tolerance, capsule_sphere_contact_with_tolerance,
    closest_point_on_segment_3d, segment_obb_closest_3d,
};
use crate::sphere_3d::{SphereBody3D, StaticSphere3D};

/// Dynamic bodies for [`step_oriented_scene_3d`]: oriented boxes and spheres in
/// one solver world. Boxes are advanced first in `motions`, then spheres, so
/// the deterministic contact ordering of a box-only world is unchanged.
/// Capsules for [`step_oriented_scene_with_capsules_3d`] are passed alongside
/// this view in their own slice.
#[derive(Default, Debug)]
pub struct OrientedBodies3D<'a> {
    pub boxes: &'a mut [ObbBody3D],
    pub spheres: &'a mut [SphereBody3D],
}

/// Static obstacles for [`step_oriented_scene_3d`]: oriented boxes and spheres.
/// Static capsules for [`step_oriented_scene_with_capsules_3d`] are passed
/// alongside this view in their own slice.
#[derive(Default, Debug, Clone, Copy)]
pub struct OrientedStatics3D<'a> {
    pub boxes: &'a [StaticObb3D],
    pub spheres: &'a [StaticSphere3D],
}

/// Collision shape of one solver part. Rectangular extents describe a box; a
/// sphere is centred on its motion/static centre; a capsule core segment runs
/// along the orientation's rotated local `+Y` axis, inflated by `radius`.
#[derive(Clone, Copy, Debug)]
pub(super) enum Shape3 {
    Obb { half_extents: [f64; 3] },
    Sphere { radius: f64 },
    Capsule { half_segment: f64, radius: f64 },
}

impl Shape3 {
    /// Smallest feature half extent: thinnest box half extent, sphere radius or
    /// capsule radius.
    pub(super) fn min_feature(self) -> f64 {
        match self {
            Self::Obb { half_extents } => half_extents[0].min(half_extents[1]).min(half_extents[2]),
            Self::Sphere { radius } => radius,
            Self::Capsule { radius, .. } => radius,
        }
    }

    /// Largest characteristic half extent used for the base tolerance.
    pub(super) fn extent(self) -> f64 {
        match self {
            Self::Obb { half_extents } => half_extents
                .iter()
                .fold(0.0_f64, |best, value| best.max(*value)),
            Self::Sphere { radius } => radius,
            Self::Capsule {
                half_segment,
                radius,
            } => half_segment + radius,
        }
    }

    /// Axes whose projection radius can change as the part rotates. Spheres
    /// are rotation-invariant, so their contribution is zero.
    pub(super) fn rotation_half(self) -> [f64; 3] {
        match self {
            Self::Obb { half_extents } => half_extents,
            Self::Sphere { .. } | Self::Capsule { .. } => [0.0; 3],
        }
    }

    /// Upper bound on the surface speed contributed by rotation on any fixed
    /// axis: `|omega| * (hx + hy + hz)` for a box, `|omega| * (half_segment +
    /// radius)` for a capsule (its farthest surface point) and zero for a
    /// rotation-invariant sphere.
    pub(super) fn rotation_rate_bound(self, omega: [f64; 3]) -> f64 {
        match self {
            Self::Obb { half_extents } => rotation_rate_bound_3d(half_extents, omega),
            Self::Sphere { .. } => 0.0,
            Self::Capsule {
                half_segment,
                radius,
            } => norm(omega) * (half_segment + radius),
        }
    }

    /// Largest distance from the centre to any surface point, used for the
    /// rotating broad-phase sweep. Spheres do not grow when rotating; a
    /// rotating capsule can sweep its whole bounding radius.
    pub(super) fn sweep_radius(self) -> f64 {
        match self {
            Self::Obb { half_extents } => norm(half_extents),
            Self::Sphere { .. } => 0.0,
            Self::Capsule {
                half_segment,
                radius,
            } => half_segment + radius,
        }
    }

    /// World-axis half extents of the shape's enclosing AABB at `orientation`.
    pub(super) fn aabb_half(self, orientation: [f64; 4]) -> [f64; 3] {
        match self {
            Self::Obb { half_extents } => {
                let axes = quat_axes(orientation);
                std::array::from_fn(|axis| {
                    half_extents[0] * axes[0][axis].abs()
                        + half_extents[1] * axes[1][axis].abs()
                        + half_extents[2] * axes[2][axis].abs()
                })
            }
            Self::Sphere { radius } => [radius; 3],
            Self::Capsule {
                half_segment,
                radius,
            } => {
                let axis = quat_rotate(orientation, [0.0, 1.0, 0.0]);
                std::array::from_fn(|component| axis[component].abs() * half_segment + radius)
            }
        }
    }
}

/// World-space shape of one part at the current solver state.
#[derive(Clone, Copy, Debug)]
pub(super) enum WorldShape3 {
    Obb(Obb3),
    Sphere { center: [f64; 3], radius: f64 },
    Capsule(OrientedCapsule3),
}

impl WorldShape3 {
    /// Shape descriptor without world position, for tolerance/sweep helpers.
    pub(super) fn kind(self) -> Shape3 {
        match self {
            Self::Obb(obb) => Shape3::Obb {
                half_extents: obb.half_extents,
            },
            Self::Sphere { radius, .. } => Shape3::Sphere { radius },
            Self::Capsule(capsule) => Shape3::Capsule {
                half_segment: capsule.half_segment,
                radius: capsule.radius,
            },
        }
    }
}

/// Near-contact band for a pair: the smallest feature half extent of the
/// thinner participant (the same allowance used to bound in-contact
/// advancement).
///
/// Pairs inside this band are advanced with the in-contact substep limit
/// instead of the conservative swept bound. The sweep bound alone can be very
/// pessimistic for a fast-spinning box near a thin obstacle (a corner near the
/// turning point of its projection radius closes much slower than the worst
/// rate bound); advancing at most the band keeps any penetration below the
/// thinner half extent, so the near-contact path cannot tunnel either.
pub(super) fn near_contact_band(shape_a: Shape3, shape_b: Shape3) -> f64 {
    shape_a.min_feature().min(shape_b.min_feature())
}

/// Contact tolerance for a mixed pair: the size-relative base tolerance over
/// the largest extent plus the contact skin of the thinner participant's
/// smallest feature. For two boxes this equals [`pair_contact_tolerance_3d`].
/// Pairs involving a capsule use the capsule core's rule: the base tolerance
/// is scaled by at least one metre and combined with the same thinner-feature
/// skin.
pub(super) fn pair_contact_tolerance(shape_a: Shape3, shape_b: Shape3) -> f64 {
    let capsule_pair =
        matches!(shape_a, Shape3::Capsule { .. }) || matches!(shape_b, Shape3::Capsule { .. });
    // `extent` is the largest half extents / radius for boxes and spheres and
    // `half_segment + radius` for capsules; `min_feature` is the thinnest half
    // extent, sphere radius or capsule radius. The base extent is floored at
    // one metre only for capsule pairs, matching the capsule core's tolerance.
    let max_extent = shape_a.extent().max(shape_b.extent());
    let max_extent = if capsule_pair {
        max_extent.max(1.0)
    } else {
        max_extent
    };
    let min_extent = shape_a.min_feature().min(shape_b.min_feature());
    (CONTACT_TOLERANCE_FACTOR * max_extent).max(CONTACT_SKIN_FACTOR * min_extent)
}

/// Signed separating gap between two world-space shapes: positive when
/// separated, zero when touching and negative when overlapping.
pub(super) fn pair_gap(shape_a: WorldShape3, shape_b: WorldShape3) -> f64 {
    match (shape_a, shape_b) {
        (WorldShape3::Obb(a), WorldShape3::Obb(b)) => sat_best_axis(a, b).gap(),
        (WorldShape3::Sphere { center, radius }, WorldShape3::Obb(obb))
        | (WorldShape3::Obb(obb), WorldShape3::Sphere { center, radius }) => {
            sphere_obb_gap(center, radius, obb)
        }
        (
            WorldShape3::Sphere {
                center: a,
                radius: ra,
            },
            WorldShape3::Sphere {
                center: b,
                radius: rb,
            },
        ) => norm(sub(b, a)) - ra - rb,
        (WorldShape3::Capsule(capsule), WorldShape3::Capsule(other)) => {
            capsule_capsule_gap_3d(capsule, other)
        }
        (WorldShape3::Capsule(capsule), WorldShape3::Sphere { center, radius })
        | (WorldShape3::Sphere { center, radius }, WorldShape3::Capsule(capsule)) => {
            capsule_sphere_gap(capsule, center, radius)
        }
        (WorldShape3::Capsule(capsule), WorldShape3::Obb(obb))
        | (WorldShape3::Obb(obb), WorldShape3::Capsule(capsule)) => capsule_obb_gap(capsule, obb),
    }
}

/// Signed gap between a capsule and a sphere: `segment-distance - radii`.
fn capsule_sphere_gap(capsule: OrientedCapsule3, center: [f64; 3], radius: f64) -> f64 {
    let (start, end) = capsule.endpoints();
    let closest = closest_point_on_segment_3d(center, start, end);
    norm(sub(center, closest)) - capsule.radius - radius
}

/// Signed gap between a capsule and an OBB: `segment-to-box distance - radius`.
fn capsule_obb_gap(capsule: OrientedCapsule3, obb: Obb3) -> f64 {
    let (start, end) = capsule.endpoints();
    segment_obb_closest_3d(start, end, capsule_obb_view(obb)).distance - capsule.radius
}

/// Views an `oriented_3d` box through the capsule core's box primitive.
fn capsule_obb_view(obb: Obb3) -> OrientedBox3D {
    OrientedBox3D {
        center: obb.center,
        half_extents: obb.half_extents,
        orientation: obb.rotation,
    }
}

/// Converts a capsule-core manifold (up to two points) to the solver manifold.
fn capsule_manifold(manifold: ContactManifold3D, flip_normal: bool) -> ContactManifold3 {
    let mut points = [ContactPoint3 {
        position: [0.0; 3],
        penetration: 0.0,
    }; 4];
    let count = manifold.count.min(4);
    for (target, source) in points.iter_mut().zip(&manifold.points).take(count) {
        *target = ContactPoint3 {
            position: source.position,
            penetration: source.penetration,
        };
    }
    ContactManifold3 {
        normal: if flip_normal {
            scale(manifold.normal, -1.0)
        } else {
            manifold.normal
        },
        points,
        count,
    }
}

/// Contact manifold for a mixed pair. The normal points from `shape_a`
/// toward `shape_b`, matching the solver's impulse convention.
pub(super) fn pair_manifold(
    shape_a: WorldShape3,
    shape_b: WorldShape3,
    tolerance: f64,
) -> Option<ContactManifold3> {
    match (shape_a, shape_b) {
        (WorldShape3::Obb(a), WorldShape3::Obb(b)) => sat_manifold_with_tolerance(a, b, tolerance),
        (WorldShape3::Sphere { center, radius }, WorldShape3::Obb(obb)) => {
            sphere_obb_manifold_with_tolerance(center, radius, obb, tolerance)
        }
        (WorldShape3::Obb(obb), WorldShape3::Sphere { center, radius }) => {
            let mut manifold = sphere_obb_manifold_with_tolerance(center, radius, obb, tolerance)?;
            manifold.normal = scale(manifold.normal, -1.0);
            Some(manifold)
        }
        (WorldShape3::Capsule(a), WorldShape3::Capsule(b)) => Some(capsule_manifold(
            capsule_capsule_contact_with_tolerance(a, b, tolerance)?,
            false,
        )),
        (WorldShape3::Capsule(capsule), WorldShape3::Sphere { center, radius }) => {
            Some(capsule_manifold(
                capsule_sphere_contact_with_tolerance(capsule, center, radius, tolerance)?,
                false,
            ))
        }
        (WorldShape3::Sphere { center, radius }, WorldShape3::Capsule(capsule)) => {
            Some(capsule_manifold(
                capsule_sphere_contact_with_tolerance(capsule, center, radius, tolerance)?,
                true,
            ))
        }
        (WorldShape3::Capsule(capsule), WorldShape3::Obb(obb)) => Some(capsule_manifold(
            capsule_obb_contact_with_tolerance(capsule, capsule_obb_view(obb), tolerance)?,
            false,
        )),
        (WorldShape3::Obb(obb), WorldShape3::Capsule(capsule)) => Some(capsule_manifold(
            capsule_obb_contact_with_tolerance(capsule, capsule_obb_view(obb), tolerance)?,
            true,
        )),
        (
            WorldShape3::Sphere {
                center: a,
                radius: ra,
            },
            WorldShape3::Sphere {
                center: b,
                radius: rb,
            },
        ) => {
            let delta = sub(b, a);
            let distance = norm(delta);
            if distance > ra + rb + tolerance {
                return None;
            }
            let normal = if distance > 1e-12 {
                scale(delta, 1.0 / distance)
            } else {
                // Coincident centres: deterministic separation axis.
                [0.0, 1.0, 0.0]
            };
            let penetration = ra + rb - distance;
            let mut points = [ContactPoint3 {
                position: [0.0; 3],
                penetration: 0.0,
            }; 4];
            points[0] = ContactPoint3 {
                position: add(a, scale(normal, ra - 0.5 * penetration)),
                penetration,
            };
            Some(ContactManifold3 {
                normal,
                points,
                count: 1,
            })
        }
    }
}

/// Conservative impact time for a pair with `gap > 0`.
///
/// Box-box pairs use the exact/rotating SAT sweep. A sphere's own rotation
/// does not move its surface, so a sphere/OBB or sphere/sphere pair closes at
/// most at the relative centre speed plus any rotating box's surface speed
/// bound; `gap / closing` is a lower bound on the first contact time and
/// advancing to it cannot tunnel.
#[allow(clippy::too_many_arguments)]
pub(super) fn pair_sweep_time(
    shape_a: WorldShape3,
    velocity_a: [f64; 3],
    omega_a: [f64; 3],
    shape_b: WorldShape3,
    velocity_b: [f64; 3],
    omega_b: [f64; 3],
    gap: f64,
    remaining: f64,
) -> Option<f64> {
    // Pairs involving a capsule use a conservative closing bound: relative
    // centre speed plus each shape's rotational surface-speed bound. The gap
    // can close no faster than that, so `gap / closing` is a lower bound on
    // the first contact time and advancing to it cannot tunnel.
    if matches!(shape_a, WorldShape3::Capsule(_)) || matches!(shape_b, WorldShape3::Capsule(_)) {
        let closing = mixed_closing_bound(
            shape_a.kind(),
            velocity_a,
            omega_a,
            shape_b.kind(),
            velocity_b,
            omega_b,
        );
        if !closing.is_finite() || closing <= 0.0 {
            return None;
        }
        let time = gap / closing;
        return (time > 0.0 && time <= remaining).then_some(time);
    }
    match (shape_a, shape_b) {
        (WorldShape3::Obb(a), WorldShape3::Obb(b)) => {
            swept_entry_3d(a, velocity_a, omega_a, b, velocity_b, omega_b, remaining)
                .map(|(time, _)| time)
        }
        (WorldShape3::Sphere { .. }, WorldShape3::Obb(obb)) => {
            sphere_obb_sweep_time(velocity_a, obb, velocity_b, omega_b, gap, remaining)
        }
        (WorldShape3::Obb(obb), WorldShape3::Sphere { .. }) => {
            sphere_obb_sweep_time(velocity_b, obb, velocity_a, omega_a, gap, remaining)
        }
        (WorldShape3::Sphere { center: a, .. }, WorldShape3::Sphere { center: b, .. }) => {
            let delta = sub(b, a);
            let distance = norm(delta);
            if distance <= 0.0 {
                return None;
            }
            let normal = scale(delta, 1.0 / distance);
            let closing = dot(sub(velocity_a, velocity_b), normal);
            if !closing.is_finite() || closing <= 0.0 {
                return None;
            }
            let time = gap / closing;
            (time > 0.0 && time <= remaining).then_some(time)
        }
        (WorldShape3::Capsule(_), _) | (_, WorldShape3::Capsule(_)) => None,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn sphere_obb_sweep_time(
    sphere_velocity: [f64; 3],
    obb: Obb3,
    obb_velocity: [f64; 3],
    obb_omega: [f64; 3],
    gap: f64,
    remaining: f64,
) -> Option<f64> {
    let closing = norm(sub(sphere_velocity, obb_velocity))
        + rotation_rate_bound_3d(obb.half_extents, obb_omega);
    if !closing.is_finite() || closing <= 0.0 {
        return None;
    }
    let time = gap / closing;
    (time > 0.0 && time <= remaining).then_some(time)
}

/// Upper bound on the rate at which the distance between two shapes can close
/// for non-box pairs: relative centre speed plus each shape's rotational
/// surface-speed bound. Spheres are rotation-invariant; boxes and capsules
/// contribute their surface-speed bounds.
pub(super) fn mixed_closing_bound(
    shape_a: Shape3,
    velocity_a: [f64; 3],
    omega_a: [f64; 3],
    shape_b: Shape3,
    velocity_b: [f64; 3],
    omega_b: [f64; 3],
) -> f64 {
    norm(sub(velocity_a, velocity_b))
        + shape_a.rotation_rate_bound(omega_a)
        + shape_b.rotation_rate_bound(omega_b)
}

/// Advances an oriented box/sphere/capsule scene: dynamic boxes in
/// `bodies.boxes`, dynamic spheres in `bodies.spheres`, dynamic capsules in
/// `capsules`, static boxes in `statics.boxes`, static spheres in
/// `statics.spheres` and static capsules in `static_capsules`.
///
/// All six shape families share one contact solve (box-box SAT manifolds,
/// box-sphere, sphere-sphere, capsule-capsule, capsule-box and capsule-sphere
/// contacts), one sleep pass and one continuous-advance timeline. Capsule
/// bodies carry solid-capsule inertia (`CapsuleInertia3`) and full angular
/// state; capsule sweeps use a conservative closing bound over relative centre
/// speed and each shape's rotational surface-speed bound.
///
/// Capsule orientation precedence matches `oriented_capsule_3d`: the stored
/// unit `axis` is authoritative for geometry. Before the step, the axis is
/// normalized and an `orientation` whose rotated local `+Y` differs from it by
/// more than `1e-6` is resynchronised from `axis` (the deterministic
/// shortest-arc quaternion), exactly as in `step_oriented_capsules_3d`. Direct
/// `axis` mutation is therefore honoured, while mutating `orientation` alone is
/// ignored unless `axis` is updated too. Both fields are republished
/// consistently on output; prefer the capsule body helpers
/// (`set_axis`/`set_orientation`/`sync_orientation_from_axis`) after direct
/// field writes.
///
/// `continuous = false` integrates the whole tick and resolves the contacts
/// found at the end pose. `continuous = true` advances to each earliest impact
/// (exact SAT sweep for box pairs, conservative closing bound for sphere and
/// capsule pairs), resolves it and continues with the remaining time. Inputs
/// are validated before any body is modified; an error leaves all inputs
/// unchanged.
///
/// # Errors
/// Returns [`Oriented3dError::Capacity`] when the dynamic/static/contact/impact
/// budget is exceeded, [`Oriented3dError::InvalidBody`] for malformed bodies,
/// statics or non-finite motion, and [`Oriented3dError::InvalidConfig`] for a
/// bad timestep, gravity or iteration count.
#[allow(clippy::too_many_arguments)]
pub fn step_oriented_scene_with_capsules_3d(
    bodies: &mut OrientedBodies3D<'_>,
    capsules: &mut [OrientedCapsuleBody3D],
    statics: &OrientedStatics3D<'_>,
    static_capsules: &[StaticOrientedCapsule3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
    continuous: bool,
) -> Result<(), Oriented3dError> {
    step_world(
        bodies,
        capsules,
        statics,
        static_capsules,
        gravity,
        dt,
        iterations,
        continuous,
    )
}

/// Continuous oriented box/sphere/capsule scene step; see
/// [`step_oriented_scene_with_capsules_3d`].
///
/// # Errors
/// Same validation and capacity errors as
/// [`step_oriented_scene_with_capsules_3d`].
#[allow(clippy::too_many_arguments)]
pub fn step_oriented_scene_with_capsules_3d_ccd(
    bodies: &mut OrientedBodies3D<'_>,
    capsules: &mut [OrientedCapsuleBody3D],
    statics: &OrientedStatics3D<'_>,
    static_capsules: &[StaticOrientedCapsule3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), Oriented3dError> {
    step_world(
        bodies,
        capsules,
        statics,
        static_capsules,
        gravity,
        dt,
        iterations,
        true,
    )
}
