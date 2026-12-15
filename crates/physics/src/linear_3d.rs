//! Constant-velocity sweeps between impulses for boxes, spheres and vertical
//! capsules. The same time line covers all moving parts and fixed triangles.
//! Axis-aligned boxes and vertical capsules keep fixed orientation. Dynamic
//! spheres carry a unit orientation and angular velocity integrated along the
//! same time line; contact friction acts at the sphere surface and induces
//! rolling, while radial normal impulses leave the normal solver unchanged.
//! Gravity updates linear velocity once per tick.
mod broad_phase;
mod contacts;
mod input;
mod joints;
pub use joints::{Handle, Link, Spring, Target, step_with_links};
mod planar;
pub(crate) use planar::step_planar;
mod rounded;
mod triangle;
pub use rounded::raycast_rounded_box;

use crate::{
    capsule_3d::{CapsuleBody3D, StaticCapsule3D},
    math::{add, dot, finite3, norm, scale, sub},
    rigid_3d::{Body3D, MAX_BODIES_3D, StaticBox3D},
    sphere_3d::{SphereBody3D, StaticSphere3D},
    triangle_3d::StaticTriangle3D,
};
use rounded::Shape;

type V = [f64; 3];

/// One rigid translation shared by several box parts.
#[derive(Clone, Copy, Debug)]
pub struct Compound<'a> {
    pub parts: &'a [usize],
    pub offsets: &'a [V],
}

/// Dynamic parts. Part masses of a compound add to its inertial mass.
#[derive(Default, Debug)]
pub struct Bodies<'a> {
    pub boxes: &'a mut [Body3D],
    pub spheres: &'a mut [SphereBody3D],
    pub capsules: &'a mut [CapsuleBody3D],
    pub compounds: &'a [Compound<'a>],
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Statics<'a> {
    pub boxes: &'a [StaticBox3D],
    pub spheres: &'a [StaticSphere3D],
    pub capsules: &'a [StaticCapsule3D],
    pub triangles: &'a [StaticTriangle3D],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    InvalidStep,
    InvalidBody,
    ContactLimit,
    ImpactLimit,
    InvalidLink,
    BlockedLink,
    Overflow,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidStep => "invalid 3D step",
            Self::InvalidBody => "invalid 3D body or compound",
            Self::ContactLimit => "3D contact budget exhausted",
            Self::ImpactLimit => "3D impact budget exhausted",
            Self::InvalidLink => "invalid or inconsistent body attachment",
            Self::BlockedLink => "obstructed path for body attachment",
            Self::Overflow => "non-finite 3D motion",
        })
    }
}

impl std::error::Error for Error {}

#[derive(Clone, Copy)]
struct Motion {
    center: V,
    velocity: V,
    angular_velocity: V,
    orientation: [f64; 4],
    inv_mass: f64,
    inv_inertia: f64,
    angular_radius: f64,
    sleeping: bool,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            center: [0.; 3],
            velocity: [0.; 3],
            angular_velocity: [0.; 3],
            orientation: [0., 0., 0., 1.],
            inv_mass: 0.,
            inv_inertia: 0.,
            angular_radius: 0.,
            sleeping: false,
        }
    }
}

#[derive(Clone, Copy)]
struct Part {
    owner: usize, // Index zero is the fixed world.
    offset: V,
    shape: Shape,
    rebound: f64,
    friction: f64,
}

struct World<'a> {
    motions: Vec<Motion>,
    parts: Vec<Part>,
    triangles: &'a [StaticTriangle3D],
    dynamic: usize,
}

/// Resolve contacts chronologically and integrate the remainder after each
/// impact. An error leaves every input body unchanged.
///
/// # Errors
/// Rejects invalid geometry, groups or time steps, arithmetic overflow and
/// exhaustion of the finite pair, contact or impact budgets.
pub fn step(
    bodies: Bodies<'_>,
    statics: Statics<'_>,
    gravity: V,
    dt: f64,
    iterations: usize,
) -> Result<(), Error> {
    integrate(bodies, statics, gravity, dt, iterations, true)
}

pub(crate) fn discrete(
    bodies: Bodies<'_>,
    statics: Statics<'_>,
    gravity: V,
    dt: f64,
    iterations: usize,
) -> Result<(), Error> {
    integrate(bodies, statics, gravity, dt, iterations, false)
}

fn integrate(
    bodies: Bodies<'_>,
    statics: Statics<'_>,
    gravity: V,
    dt: f64,
    iterations: usize,
    continuous: bool,
) -> Result<(), Error> {
    let mut world = World::build(&bodies, statics)?;
    world.run(gravity, dt, iterations, continuous)?;
    world.publish(bodies)
}

impl World<'_> {
    fn prepare(&mut self, gravity: V, dt: f64, iterations: usize) -> Result<(), Error> {
        if !finite3(gravity)
            || !dt.is_finite()
            || dt <= 0.
            || dt > 1.
            || !(1..=64).contains(&iterations)
        {
            return Err(Error::InvalidStep);
        }
        if self.dynamic == 0 {
            return Ok(());
        }
        for body in &mut self.motions[1..] {
            if body.sleeping
                && crate::sphere_3d::sleep_speed(
                    body.velocity,
                    body.angular_velocity,
                    body.angular_radius,
                ) <= crate::sphere_3d::SLEEP_LINEAR_VELOCITY
            {
                body.velocity = [0.; 3];
                body.angular_velocity = [0.; 3];
            } else {
                body.velocity = add(body.velocity, scale(gravity, dt));
            }
        }
        Ok(())
    }
    fn run(
        &mut self,
        gravity: V,
        dt: f64,
        iterations: usize,
        continuous: bool,
    ) -> Result<(), Error> {
        self.prepare(gravity, dt, iterations)?;
        if self.dynamic == 0 {
            return Ok(());
        }
        if !continuous {
            self.advance(dt)?;
        }
        self.integrate(if continuous { dt } else { 0. }, iterations, gravity)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests;
