//! Bounded axis-aligned 2D rigid boxes with gravity, restitution and Coulomb friction.
//!
//! Use continuous steps for fast motion. Both entry points share the
//! contact and friction solver and restrict correction to the XY plane.
use std::fmt;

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
    /// Positive finite mass; inverse mass is derived by the solver.
    pub mass: f64,
    pub restitution: f64,
    pub friction: f64,
    /// Resting bodies skip integration until a wake condition is observed.
    pub sleeping: bool,
}

impl Body2D {
    /// # Errors
    /// Rejects nonfinite/empty geometry, nonpositive mass and out-of-range materials.
    pub fn new(
        center: [f64; 2],
        half_extents: [f64; 2],
        mass: f64,
        restitution: f64,
        friction: f64,
    ) -> Result<Self, Rigid2dError> {
        let body = Self {
            center,
            velocity: [0.0; 2],
            half_extents,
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
            && self.mass.is_finite()
            && self.mass > 0.0
            && self.restitution.is_finite()
            && (0.0..=1.0).contains(&self.restitution)
            && self.friction.is_finite()
            && self.friction >= 0.0
    }

    #[must_use]
    pub fn aabb(&self) -> Aabb2 {
        Aabb2 {
            center: self.center,
            half_extents: self.half_extents,
        }
    }

    pub fn wake(&mut self) {
        self.sleeping = false;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StaticBox2D {
    pub center: [f64; 2],
    pub half_extents: [f64; 2],
    pub restitution: f64,
    pub friction: f64,
}

impl StaticBox2D {
    /// # Errors
    /// Rejects nonfinite/empty geometry and out-of-range materials.
    pub fn new(
        center: [f64; 2],
        half_extents: [f64; 2],
        restitution: f64,
        friction: f64,
    ) -> Result<Self, Rigid2dError> {
        let value = Self {
            center,
            half_extents,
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
            && self.restitution.is_finite()
            && (0.0..=1.0).contains(&self.restitution)
            && self.friction.is_finite()
            && self.friction >= 0.0
    }

    #[must_use]
    pub fn aabb(&self) -> Aabb2 {
        Aabb2 {
            center: self.center,
            half_extents: self.half_extents,
        }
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
    crate::linear_3d::step_planar(bodies, statics, gravity, dt, iterations, false)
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
    crate::linear_3d::step_planar(bodies, statics, gravity, dt, iterations, true)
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
