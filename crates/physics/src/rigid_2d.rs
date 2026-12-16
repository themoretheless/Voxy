//! Bounded oriented 2D rigid boxes with gravity, angular dynamics, restitution
//! and Coulomb friction.
//!
//! Every box carries a Z rotation (`angle`, radians), an angular velocity and
//! solid-rectangle inertia. The solver in [`crate::oriented_2d`] generates SAT
//! contact manifolds, resolves normal/tangent impulses with angular terms and
//! supports swept CCD. Zero-angle bodies take the axis-aligned fast paths and
//! the constructors below are source-compatible with the original AABB API;
//! existing AABB tests are preserved, while elastic/material and multi-body
//! trajectories may differ from the former linear adapter (see
//! [`crate::oriented_2d`]).
//!
//! Use continuous steps for fast motion. Both entry points share the contact
//! and friction solver and restrict correction to the XY plane.
use std::fmt;

pub use crate::oriented_2d::{
    ContactManifold2, ContactPoint2, Obb2, SLEEP_LINEAR_VELOCITY_2D, angle_difference,
    box_inertia_2d, box_inverse_inertia_2d, pair_tolerance_2d, rotation_axes, sat_gap_2d,
    sat_manifold, sat_manifold_with_tolerance, sleep_speed_2d, swept_sat_entry, wrap_angle,
};

pub const MAX_BODIES_2D: usize = 4096;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rigid2dError {
    InvalidBody,
    InvalidConfig,
    Capacity,
}

impl fmt::Display for Rigid2dError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "2D rigid-body error: {self:?}")
    }
}
impl std::error::Error for Rigid2dError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body2D {
    pub center: [f64; 2],
    pub velocity: [f64; 2],
    pub half_extents: [f64; 2],
    /// Counter-clockwise Z rotation in radians. Zero keeps the box axis-aligned.
    pub angle: f64,
    /// Angular velocity in radians per second about the centre.
    pub angular_velocity: f64,
    /// Positive finite mass; inverse mass is derived by the solver.
    pub mass: f64,
    pub restitution: f64,
    pub friction: f64,
    /// Resting bodies skip integration until a wake condition is observed.
    pub sleeping: bool,
}

impl Body2D {
    /// Axis-aligned constructor (zero orientation and angular velocity).
    /// # Errors
    /// Rejects nonfinite/empty geometry, nonpositive mass and out-of-range materials.
    pub fn new(
        center: [f64; 2],
        half_extents: [f64; 2],
        mass: f64,
        restitution: f64,
        friction: f64,
    ) -> Result<Self, Rigid2dError> {
        Self::new_oriented(center, half_extents, 0.0, mass, restitution, friction)
    }

    /// Oriented constructor. `angle` is wrapped into `(-pi, pi]`.
    /// # Errors
    /// Rejects nonfinite/empty geometry, nonfinite angle, nonpositive mass and
    /// out-of-range materials.
    pub fn new_oriented(
        center: [f64; 2],
        half_extents: [f64; 2],
        angle: f64,
        mass: f64,
        restitution: f64,
        friction: f64,
    ) -> Result<Self, Rigid2dError> {
        let body = Self {
            center,
            velocity: [0.0; 2],
            half_extents,
            angle: wrap_angle(angle),
            angular_velocity: 0.0,
            mass,
            restitution,
            friction,
            sleeping: false,
        };
        if body.valid() {
            Ok(body)
        } else {
            Err(Rigid2dError::InvalidBody)
        }
    }

    #[must_use]
    pub fn valid(&self) -> bool {
        self.center.iter().all(|value| value.is_finite())
            && self.velocity.iter().all(|value| value.is_finite())
            && self
                .half_extents
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
            && self.angle.is_finite()
            && self.angular_velocity.is_finite()
            && self.mass.is_finite()
            && self.mass > 0.0
            && self.restitution.is_finite()
            && (0.0..=1.0).contains(&self.restitution)
            && self.friction.is_finite()
            && self.friction >= 0.0
    }

    /// Solid-rectangle inertia `m * (w^2 + h^2) / 12`.
    #[must_use]
    pub fn inertia(&self) -> f64 {
        box_inertia_2d(self.mass, self.half_extents)
    }

    /// Reciprocal of [`Body2D::inertia`].
    #[must_use]
    pub fn inverse_inertia(&self) -> f64 {
        box_inverse_inertia_2d(self.mass, self.half_extents)
    }

    /// Unit local X axis `[cos(angle), sin(angle)]`.
    #[must_use]
    pub fn rotation(&self) -> [f64; 2] {
        rotation_axes(self.angle).0
    }

    /// Rotational rim-speed radius used for sleeping: the largest half extent.
    /// The corner diagonal is deliberately not included so slow rocking of a
    /// nearly flat box can still fall below the sleep threshold.
    #[must_use]
    pub fn sleep_radius(&self) -> f64 {
        self.half_extents[0].max(self.half_extents[1])
    }

    /// Axis-aligned bounds enclosing the (possibly rotated) box. For zero
    /// orientation this equals the stored half extents.
    #[must_use]
    pub fn aabb(&self) -> Aabb2 {
        Obb2::new(self.center, self.half_extents, self.angle).aabb()
    }

    pub fn wake(&mut self) {
        self.sleeping = false;
    }

    /// Sets the orientation angle (radians, wrapped) and wakes the body.
    /// # Errors
    /// Rejects a non-finite angle.
    pub fn set_angle(&mut self, angle: f64) -> Result<(), Rigid2dError> {
        if !angle.is_finite() {
            return Err(Rigid2dError::InvalidBody);
        }
        self.angle = wrap_angle(angle);
        self.sleeping = false;
        Ok(())
    }

    /// Sets the angular velocity (radians per second) and wakes the body.
    /// # Errors
    /// Rejects a non-finite angular velocity.
    pub fn set_angular_velocity(&mut self, angular_velocity: f64) -> Result<(), Rigid2dError> {
        if !angular_velocity.is_finite() {
            return Err(Rigid2dError::InvalidBody);
        }
        self.angular_velocity = angular_velocity;
        self.sleeping = false;
        Ok(())
    }

    /// Adds a linear impulse `[kg m/s]` through the centre of mass and wakes the
    /// body.
    /// # Errors
    /// Rejects non-finite impulses or non-finite resulting velocity.
    pub fn apply_impulse(&mut self, impulse: [f64; 2]) -> Result<(), Rigid2dError> {
        if !impulse.iter().all(|value| value.is_finite()) {
            return Err(Rigid2dError::InvalidBody);
        }
        let next = std::array::from_fn(|axis| self.velocity[axis] + impulse[axis] / self.mass);
        if !next.iter().all(|value| value.is_finite()) {
            return Err(Rigid2dError::InvalidBody);
        }
        self.velocity = next;
        self.sleeping = false;
        Ok(())
    }

    /// Adds an impulse `[kg m/s]` at world-space `point`, producing both a
    /// linear velocity change and a torque `r x impulse` about the centre.
    /// # Errors
    /// Rejects non-finite impulses/points, non-finite inertia or overflow.
    pub fn apply_impulse_at_point(
        &mut self,
        impulse: [f64; 2],
        point: [f64; 2],
    ) -> Result<(), Rigid2dError> {
        if !impulse.iter().all(|value| value.is_finite())
            || !point.iter().all(|value| value.is_finite())
        {
            return Err(Rigid2dError::InvalidBody);
        }
        let arm = [point[0] - self.center[0], point[1] - self.center[1]];
        let torque = arm[0] * impulse[1] - arm[1] * impulse[0];
        let inverse_inertia = self.inverse_inertia();
        if !inverse_inertia.is_finite() || inverse_inertia <= 0.0 {
            return Err(Rigid2dError::InvalidBody);
        }
        let next_velocity =
            std::array::from_fn(|axis| self.velocity[axis] + impulse[axis] / self.mass);
        let next_angular = self.angular_velocity + torque * inverse_inertia;
        if !next_velocity.iter().all(|value| value.is_finite()) || !next_angular.is_finite() {
            return Err(Rigid2dError::InvalidBody);
        }
        self.velocity = next_velocity;
        self.angular_velocity = next_angular;
        self.sleeping = false;
        Ok(())
    }

    /// Adds an angular impulse `[kg m^2/s]` about the centre (`delta omega =
    /// impulse / inertia`) and wakes the body.
    /// # Errors
    /// Rejects non-finite impulses or non-finite inertia/resulting velocity.
    pub fn apply_angular_impulse(&mut self, impulse: f64) -> Result<(), Rigid2dError> {
        if !impulse.is_finite() {
            return Err(Rigid2dError::InvalidBody);
        }
        let inverse_inertia = self.inverse_inertia();
        if !inverse_inertia.is_finite() || inverse_inertia <= 0.0 {
            return Err(Rigid2dError::InvalidBody);
        }
        let next = self.angular_velocity + impulse * inverse_inertia;
        if !next.is_finite() {
            return Err(Rigid2dError::InvalidBody);
        }
        self.angular_velocity = next;
        self.sleeping = false;
        Ok(())
    }

    /// Applies a constant torque (N m) for `dt` seconds as one angular impulse
    /// (`delta omega = inertia^-1 * torque * dt`) and wakes the body. The
    /// orientation advances on the next step.
    /// # Errors
    /// Rejects non-finite torque, non-positive/non-finite `dt`, non-finite
    /// torque*dt, invalid inertia or overflow.
    pub fn apply_torque(&mut self, torque: f64, dt: f64) -> Result<(), Rigid2dError> {
        if !torque.is_finite() || !dt.is_finite() || dt <= 0.0 || !(torque * dt).is_finite() {
            return Err(Rigid2dError::InvalidConfig);
        }
        self.apply_angular_impulse(torque * dt)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StaticBox2D {
    pub center: [f64; 2],
    pub half_extents: [f64; 2],
    /// Counter-clockwise Z rotation in radians. Zero keeps the box axis-aligned.
    pub angle: f64,
    pub restitution: f64,
    pub friction: f64,
}

impl StaticBox2D {
    /// Axis-aligned static box constructor.
    /// # Errors
    /// Rejects nonfinite/empty geometry and out-of-range materials.
    pub fn new(
        center: [f64; 2],
        half_extents: [f64; 2],
        restitution: f64,
        friction: f64,
    ) -> Result<Self, Rigid2dError> {
        Self::new_oriented(center, half_extents, 0.0, restitution, friction)
    }

    /// Oriented static box constructor. `angle` is wrapped into `(-pi, pi]`.
    /// # Errors
    /// Rejects nonfinite/empty geometry, nonfinite angle and out-of-range materials.
    pub fn new_oriented(
        center: [f64; 2],
        half_extents: [f64; 2],
        angle: f64,
        restitution: f64,
        friction: f64,
    ) -> Result<Self, Rigid2dError> {
        let value = Self {
            center,
            half_extents,
            angle: wrap_angle(angle),
            restitution,
            friction,
        };
        if value.valid() {
            Ok(value)
        } else {
            Err(Rigid2dError::InvalidBody)
        }
    }

    #[must_use]
    pub fn valid(&self) -> bool {
        self.center.iter().all(|value| value.is_finite())
            && self
                .half_extents
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
            && self.angle.is_finite()
            && self.restitution.is_finite()
            && (0.0..=1.0).contains(&self.restitution)
            && self.friction.is_finite()
            && self.friction >= 0.0
    }

    /// Axis-aligned bounds enclosing the (possibly rotated) box.
    #[must_use]
    pub fn aabb(&self) -> Aabb2 {
        Obb2::new(self.center, self.half_extents, self.angle).aabb()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb2 {
    pub center: [f64; 2],
    pub half_extents: [f64; 2],
}

/// Advances all bodies by one discrete step against static boxes and each other.
/// # Errors
/// Rejects invalid bodies, statics, gravity, timestep, iteration count or capacity.
pub fn step_bodies_2d(
    bodies: &mut [Body2D],
    statics: &[StaticBox2D],
    gravity: [f64; 2],
    dt: f64,
    iterations: usize,
) -> Result<(), Rigid2dError> {
    crate::oriented_2d::step_oriented_2d(bodies, statics, gravity, dt, iterations, false)
}

/// Sweep dynamic pairs and fixed obstacles until the end of this tick.
/// # Errors
/// Invalid inputs, overflows and exhausted collision budgets leave all
/// bodies unchanged.
pub fn step_bodies_2d_ccd(
    bodies: &mut [Body2D],
    statics: &[StaticBox2D],
    gravity: [f64; 2],
    dt: f64,
    iterations: usize,
) -> Result<(), Rigid2dError> {
    crate::oriented_2d::step_oriented_2d(bodies, statics, gravity, dt, iterations, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floor() -> StaticBox2D {
        StaticBox2D::new([0.0, -0.5], [10.0, 0.5], 0.0, 0.8).unwrap()
    }

    #[test]
    fn falling_box_lands_and_rests_on_the_floor() {
        let mut bodies = [Body2D::new([0.0, 4.0], [0.5, 0.5], 1.0, 0.0, 0.6).unwrap()];
        for _ in 0..180 {
            step_bodies_2d(&mut bodies, &[floor()], [0.0, -9.81], 1.0 / 60.0, 8).unwrap();
        }
        assert!((bodies[0].center[1] - 0.5).abs() < 0.01);
        assert!(bodies[0].velocity[1].abs() < 0.05);
    }

    #[test]
    fn friction_slows_a_sliding_box() {
        let mut bodies = [Body2D::new([0.0, 0.5], [0.5, 0.5], 1.0, 0.0, 0.7).unwrap()];
        bodies[0].velocity[0] = 5.0;
        let before = bodies[0].velocity[0];
        for _ in 0..30 {
            step_bodies_2d(&mut bodies, &[floor()], [0.0, -9.81], 1.0 / 60.0, 8).unwrap();
        }
        assert!(bodies[0].velocity[0] < before);
        assert!(bodies[0].velocity[0] > 0.0);
    }

    #[test]
    fn stacked_boxes_stay_separated() {
        let mut bodies = [
            Body2D::new([0.0, 0.5], [0.5, 0.5], 1.0, 0.0, 0.6).unwrap(),
            Body2D::new([0.0, 2.5], [0.5, 0.5], 1.0, 0.0, 0.6).unwrap(),
        ];
        for _ in 0..240 {
            step_bodies_2d(&mut bodies, &[floor()], [0.0, -9.81], 1.0 / 60.0, 12).unwrap();
        }
        assert!((bodies[0].center[1] - 0.5).abs() < 0.02);
        assert!((bodies[1].center[1] - 1.5).abs() < 0.05);
        assert!(bodies[1].center[1] > bodies[0].center[1] + 0.9);
    }

    #[test]
    fn resting_body_sleeps_until_velocity_or_contact_wakes_it() {
        let mut bodies = [Body2D::new([0.0, 4.0], [0.5, 0.5], 1.0, 0.0, 0.6).unwrap()];
        for _ in 0..240 {
            step_bodies_2d(&mut bodies, &[floor()], [0.0, -9.81], 1.0 / 60.0, 8).unwrap();
        }
        assert!(bodies[0].sleeping);
        let resting_y = bodies[0].center[1];
        for _ in 0..30 {
            step_bodies_2d(&mut bodies, &[floor()], [0.0, -9.81], 1.0 / 60.0, 8).unwrap();
        }
        assert!((bodies[0].center[1] - resting_y).abs() < 1e-9);
        bodies[0].velocity[0] = 1.0;
        step_bodies_2d(&mut bodies, &[floor()], [0.0, -9.81], 1.0 / 60.0, 8).unwrap();
        assert!(!bodies[0].sleeping);
        assert!(bodies[0].center[0] > 0.0);
    }

    #[test]
    fn sleeping_body_wakes_when_its_support_disappears() {
        let mut bodies = [Body2D::new([0.0, 4.0], [0.5, 0.5], 1.0, 0.0, 0.6).unwrap()];
        for _ in 0..240 {
            step_bodies_2d(&mut bodies, &[floor()], [0.0, -9.81], 1.0 / 60.0, 8).unwrap();
        }
        assert!(bodies[0].sleeping);
        step_bodies_2d(&mut bodies, &[], [0.0, -9.81], 1.0 / 60.0, 8).unwrap();
        assert!(!bodies[0].sleeping);
        let before = bodies[0].center[1];
        step_bodies_2d(&mut bodies, &[], [0.0, -9.81], 1.0 / 60.0, 8).unwrap();
        assert!(bodies[0].center[1] < before);
    }

    #[test]
    fn invalid_inputs_are_rejected() {
        assert!(Body2D::new([0.0; 2], [0.0, 1.0], 1.0, 0.0, 0.0).is_err());
        assert!(Body2D::new([0.0; 2], [1.0; 2], -1.0, 0.0, 0.0).is_err());
        assert!(StaticBox2D::new([0.0; 2], [1.0; 2], 1.5, 0.0).is_err());
        let mut bodies = [Body2D::new([0.0; 2], [1.0; 2], 1.0, 0.0, 0.0).unwrap()];
        assert_eq!(
            step_bodies_2d(&mut bodies, &[], [0.0, -1.0], 0.0, 1),
            Err(Rigid2dError::InvalidConfig)
        );
        assert_eq!(
            step_bodies_2d(&mut bodies, &[], [0.0, -1.0], 1.0 / 60.0, 0),
            Err(Rigid2dError::InvalidConfig)
        );
    }

    #[test]
    fn fast_boxes_rebound_without_crossing() {
        let mut moving = [-2., 2.].map(|x| {
            let mut body = Body2D::new([x, 0.], [0.5; 2], 1., 1., 0.).unwrap();
            body.velocity[0] = -180. * x;
            body
        });
        step_bodies_2d_ccd(&mut moving, &[], [0.; 2], 1. / 60., 8).unwrap();
        assert_eq!(moving[0].velocity, [-360., 0.]);
        assert_eq!(moving[1].velocity, [360., 0.]);
        assert!((moving[0].center[0] + 5.).abs() < 1e-12);
        assert!((moving[1].center[0] - 5.).abs() < 1e-12);
    }

    #[test]
    fn falling_through_a_thin_platform_is_only_possible_in_discrete_mode() {
        let thin = StaticBox2D::new([0.; 2], [5., 0.015625], 0., 0.).unwrap();
        let mut moving = [Body2D::new([0., 3.], [0.25; 2], 1., 0., 0.).unwrap()];
        moving[0].velocity = [6., -600.];
        let mut discrete = moving;
        step_bodies_2d(&mut discrete, &[thin], [0.; 2], 1. / 60., 8).unwrap();
        assert!(discrete[0].center[1] < -6.);
        step_bodies_2d_ccd(&mut moving, &[thin], [0.; 2], 1. / 60., 8).unwrap();
        assert!((moving[0].center[0] - 0.1).abs() < 1e-12);
        assert_eq!(moving[0].center[1], 0.265625);
        assert_eq!(moving[0].velocity, [6., 0.]);
    }
}
