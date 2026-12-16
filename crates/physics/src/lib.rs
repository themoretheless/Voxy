//! Geometry-independent mechanics. No renderer, voxel world or ECS dependencies.
//!
//! Module map (plan step B3). Paths are stable; the groups below are the
//! responsibility boundaries the crate graph test and the refactoring plan
//! refer to:
//!
//! - **Shared math**: [`math`] (`[f64; 3]` helpers every domain uses).
//! - **Rigid bodies and contact**: [`contact`], [`rigid_motion`], [`spin_path`],
//!   [`mass_properties`], [`friction`], [`cohesive`], [`planar`], the character
//!   controller re-exported at the root, the oriented 2D box solver
//!   ([`oriented_2d`], re-exported by [`rigid_2d`]) and the [`CollisionWorld`]
//!   port.
//! - **Gravity**: [`gravity`] (field, spheres, character).
//! - **Deformable solids and strands**: [`constitutive`], [`soft_body`],
//!   [`plasticity`], [`strand`], [`hair`].
//! - **Fluids and films**: [`liquid`], [`surface_film`], [`suspension`],
//!   [`moisture`], [`wear`], [`debris`].
pub mod capsule_3d;
mod character;
pub mod constitutive;
pub mod contact;
pub mod debris;
pub mod gravity;
#[doc(hidden)]
pub mod heat_exchange;
pub mod linear_3d;
pub mod mass_properties;
pub mod medium;
pub mod moisture;
pub mod oriented_2d;
pub mod oriented_3d;
pub mod oriented_capsule_3d;
pub mod oriented_composite_3d;
pub mod oriented_joints_3d;
pub mod oriented_triangle_3d;
pub mod planar;
#[doc(hidden)]
pub mod positive_transport;
pub mod rigid_2d;
pub mod rigid_3d;
pub mod rigid_motion;
pub mod rotation;
pub mod sphere_3d;
pub mod spin_path;
pub mod strand;
mod symmetric_eigen;
pub mod triangle_3d;
#[doc(hidden)]
pub mod triangle_index;
pub mod wear;
pub use character::*;

/// Integer origin plus local floating-point bounds preserve precision in large worlds.
/// Units are chosen by the application, not tied to a voxel size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Origin {
    pub x: i64,
    pub y: i64,
    pub z: i64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnchoredAabb {
    pub anchor: Origin,
    pub min: [f64; 3],
    pub max: [f64; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SweepResult<O> {
    pub fraction: f64,
    /// Axis-aligned unit normal; zero denotes initial overlap.
    pub normal: [i8; 3],
    pub obstacle: Option<O>,
}

/// Backend contract for continuous AABB collision queries.
/// Return the earliest hit, fraction in [0,1], in the body's local frame.
/// Missing geometry must be represented as an obstacle or an error, never as empty space.
pub trait CollisionWorld {
    type Obstacle;
    type Error;
    /// # Errors
    /// Backend-specific failures, including exhausted query budgets.
    fn sweep_aabb(
        &self,
        body: AnchoredAabb,
        displacement: [f64; 3],
        max_candidates: usize,
    ) -> Result<SweepResult<Self::Obstacle>, Self::Error>;
}

/// Sweeps against a static box in the same local frame (the anchor is not used).
/// Bounds and displacement must be finite, and each minimum must be below its maximum.
/// Equal contact times prefer X, then Y, then Z. Initial overlaps return a zero normal.
#[must_use]
pub fn sweep_box(
    aabb: AnchoredAabb,
    displacement: [f64; 3],
    min: [f64; 3],
    max: [f64; 3],
) -> Option<(f64, [i8; 3])> {
    let mut enter = f64::NEG_INFINITY;
    let mut exit = f64::INFINITY;
    let mut normal = [0_i8; 3];
    for (axis, &axis_displacement) in displacement.iter().enumerate() {
        let voxel_min = min[axis];
        let voxel_max = max[axis];
        let velocity = axis_displacement;
        if velocity == 0.0 {
            if aabb.max[axis] <= voxel_min || aabb.min[axis] >= voxel_max {
                return None;
            }
            continue;
        }
        let first = (voxel_min - aabb.max[axis]) / velocity;
        let second = (voxel_max - aabb.min[axis]) / velocity;
        let axis_enter = first.min(second);
        let axis_exit = first.max(second);
        if axis_enter > enter {
            enter = axis_enter;
            normal = [0; 3];
            normal[axis] = if velocity > 0.0 { -1 } else { 1 };
        }
        exit = exit.min(axis_exit);
        if enter > exit {
            return None;
        }
    }
    if exit < 0.0 || enter > 1.0 {
        None
    } else if enter < 0.0 {
        Some((0.0, [0; 3]))
    } else {
        Some((enter, normal))
    }
}

pub mod liquid;

pub mod soft_body;

pub mod cohesive;
pub mod friction;
pub mod plasticity;

pub mod hair;

pub mod surface_film;

pub mod suspension;

pub mod math;

pub mod static_triangle_world;
