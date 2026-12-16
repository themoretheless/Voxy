//! Mixed box/sphere shapes and pair dispatch for the oriented scene step.
//!
//! The box-only solver path is unchanged; these helpers let
//! [`super::step_oriented_scene_3d`] add dynamic and static spheres to the same
//! world. Box-box pairs keep the 15-axis SAT manifold and swept SAT sweep;
//! sphere-OBB pairs use the existing sphere/OBB manifold and gap; sphere-sphere
//! pairs use an exact radial contact. Sphere sweeps use a conservative closing
//! bound because a sphere's rotation does not move its surface.
use super::body::{ObbBody3D, StaticObb3D};
use super::geometry::{
    ContactManifold3, ContactPoint3, Obb3, sat_best_axis, sat_manifold_with_tolerance,
    sphere_obb_gap, sphere_obb_manifold_with_tolerance,
};
use super::quat::quat_axes;
use super::queries::{rotation_rate_bound_3d, swept_entry_3d};
use super::{CONTACT_SKIN_FACTOR, CONTACT_TOLERANCE_FACTOR};
use crate::math::{add, dot, norm, scale, sub};
use crate::sphere_3d::{SphereBody3D, StaticSphere3D};

/// Dynamic bodies for [`step_oriented_scene_3d`]: oriented boxes and spheres in
/// one solver world. Boxes are advanced first in `motions`, then spheres, so
/// the deterministic contact ordering of a box-only world is unchanged.
#[derive(Default, Debug)]
pub struct OrientedBodies3D<'a> {
    pub boxes: &'a mut [ObbBody3D],
    pub spheres: &'a mut [SphereBody3D],
}

/// Static obstacles for [`step_oriented_scene_3d`]: oriented boxes and spheres.
#[derive(Default, Debug, Clone, Copy)]
pub struct OrientedStatics3D<'a> {
    pub boxes: &'a [StaticObb3D],
    pub spheres: &'a [StaticSphere3D],
}

/// Collision shape of one solver part. Rectangular extents describe a box;
/// a sphere is centred on its motion/static centre.
#[derive(Clone, Copy, Debug)]
pub(super) enum Shape3 {
    Obb { half_extents: [f64; 3] },
    Sphere { radius: f64 },
}

impl Shape3 {
    /// Smallest feature half extent: thinnest box half extent or sphere radius.
    pub(super) fn min_feature(self) -> f64 {
        match self {
            Self::Obb { half_extents } => half_extents[0].min(half_extents[1]).min(half_extents[2]),
            Self::Sphere { radius } => radius,
        }
    }

    /// Axes whose projection radius can change as the part rotates. Spheres
    /// are rotation-invariant, so their contribution is zero.
    pub(super) fn rotation_half(self) -> [f64; 3] {
        match self {
            Self::Obb { half_extents } => half_extents,
            Self::Sphere { .. } => [0.0; 3],
        }
    }

    /// Largest distance from the centre to any surface point, used for the
    /// rotating-box broad-phase sweep. Spheres do not grow when rotating.
    pub(super) fn sweep_radius(self) -> f64 {
        match self {
            Self::Obb { half_extents } => norm(half_extents),
            Self::Sphere { .. } => 0.0,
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
        }
    }
}

/// World-space shape of one part at the current solver state.
#[derive(Clone, Copy, Debug)]
pub(super) enum WorldShape3 {
    Obb(Obb3),
    Sphere { center: [f64; 3], radius: f64 },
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
pub(super) fn pair_contact_tolerance(shape_a: Shape3, shape_b: Shape3) -> f64 {
    let (max_extent, min_extent) = match (shape_a, shape_b) {
        (Shape3::Obb { half_extents: a }, Shape3::Obb { half_extents: b }) => (
            a.iter()
                .chain(b.iter())
                .fold(0.0_f64, |best, value| best.max(*value)),
            a.iter()
                .chain(b.iter())
                .fold(f64::INFINITY, |best, value| best.min(*value)),
        ),
        (Shape3::Sphere { radius }, Shape3::Obb { half_extents })
        | (Shape3::Obb { half_extents }, Shape3::Sphere { radius }) => (
            half_extents
                .iter()
                .fold(radius, |best, value| best.max(*value)),
            half_extents
                .iter()
                .fold(radius, |best, value| best.min(*value)),
        ),
        (Shape3::Sphere { radius: a }, Shape3::Sphere { radius: b }) => (a.max(b), a.min(b)),
    };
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
/// for non-box pairs. Spheres are rotation-invariant; only boxes contribute a
/// rotation term.
pub(super) fn mixed_closing_bound(
    shape_a: Shape3,
    velocity_a: [f64; 3],
    omega_a: [f64; 3],
    shape_b: Shape3,
    velocity_b: [f64; 3],
    omega_b: [f64; 3],
) -> f64 {
    norm(sub(velocity_a, velocity_b))
        + rotation_rate_bound_3d(shape_a.rotation_half(), omega_a)
        + rotation_rate_bound_3d(shape_b.rotation_half(), omega_b)
}
