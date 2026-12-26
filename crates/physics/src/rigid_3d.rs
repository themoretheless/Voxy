//! Bounded axis-aligned 3D rigid boxes with gravity, restitution, friction and sleeping.
//! Discrete and continuous entry points share the mixed-shape solver.
//! Only continuous steps advance to each impact before resolving it.
//! Boxes remain axis-aligned: they carry no angular state and contacts stay
//! axis-aligned. Spheres are the only shape family with angular dynamics; see
//! [`crate::sphere_3d`].
use crate::linear_3d::{self, Bodies, Statics};
use crate::triangle_3d::StaticTriangle3D;
use std::fmt;

pub const MAX_BODIES_3D: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rigid3dError {
    InvalidBody,
    InvalidConfig,
    Capacity,
}

impl fmt::Display for Rigid3dError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "3D rigid-box error: {self:?}")
    }
}
impl std::error::Error for Rigid3dError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body3D {
    pub center: [f64; 3],
    pub velocity: [f64; 3],
    pub half_extents: [f64; 3],
    pub mass: f64,
    pub restitution: f64,
    pub friction: f64,
    pub sleeping: bool,
}

impl Body3D {
    /// # Errors
    /// Rejects nonfinite/empty geometry, nonpositive mass and out-of-range materials.
    pub fn new(
        center: [f64; 3],
        half_extents: [f64; 3],
        mass: f64,
        restitution: f64,
        friction: f64,
    ) -> Result<Self, Rigid3dError> {
        let body = Self {
            center,
            velocity: [0.0; 3],
            half_extents,
            mass,
            restitution,
            friction,
            sleeping: false,
        };
        if body.valid() {
            Ok(body)
        } else {
            Err(Rigid3dError::InvalidBody)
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
    pub fn aabb(&self) -> Aabb3 {
        Aabb3 {
            center: self.center,
            half_extents: self.half_extents,
        }
    }

    pub fn wake(&mut self) {
        self.sleeping = false;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StaticBox3D {
    pub center: [f64; 3],
    pub half_extents: [f64; 3],
    pub restitution: f64,
    pub friction: f64,
}

impl StaticBox3D {
    /// # Errors
    /// Rejects nonfinite/empty geometry and out-of-range materials.
    pub fn new(
        center: [f64; 3],
        half_extents: [f64; 3],
        restitution: f64,
        friction: f64,
    ) -> Result<Self, Rigid3dError> {
        let box_value = Self {
            center,
            half_extents,
            restitution,
            friction,
        };
        if box_value.center.iter().all(|value| value.is_finite())
            && box_value
                .half_extents
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
            && box_value.restitution.is_finite()
            && (0.0..=1.0).contains(&box_value.restitution)
            && box_value.friction.is_finite()
            && box_value.friction >= 0.0
        {
            Ok(box_value)
        } else {
            Err(Rigid3dError::InvalidBody)
        }
    }

    #[must_use]
    pub fn aabb(&self) -> Aabb3 {
        Aabb3 {
            center: self.center,
            half_extents: self.half_extents,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb3 {
    pub center: [f64; 3],
    pub half_extents: [f64; 3],
}

/// Advances all bodies by one discrete step against static boxes and each other.
/// # Errors
/// Rejects invalid bodies/statics, gravity, timestep, iteration count or capacity.
pub fn step_bodies_3d(
    bodies: &mut [Body3D],
    statics: &[StaticBox3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), Rigid3dError> {
    linear_3d::discrete(
        Bodies {
            boxes: bodies,
            ..Bodies::default()
        },
        Statics {
            boxes: statics,
            ..Statics::default()
        },
        gravity,
        dt,
        iterations,
    )
    .map_err(|_| Rigid3dError::InvalidConfig)
}

/// Same as [`step_bodies_3d`], but dynamic bodies sweep against static boxes
/// before integration so a fast box cannot tunnel through a thin floor/wall.
/// Resolves box pairs on the same time line. Rotations stay fixed.
/// # Errors
/// Same validation as [`step_bodies_3d`].
pub fn step_bodies_3d_ccd(
    bodies: &mut [Body3D],
    statics: &[StaticBox3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), Rigid3dError> {
    linear_3d::step(
        Bodies {
            boxes: bodies,
            ..Bodies::default()
        },
        Statics {
            boxes: statics,
            ..Statics::default()
        },
        gravity,
        dt,
        iterations,
    )
    .map_err(|_| Rigid3dError::InvalidConfig)
}

/// Same as [`step_bodies_3d_ccd`], additionally resolving dynamic AABBs
/// against static triangles, including their edges and vertices.
/// # Errors
/// Same validation as [`step_bodies_3d`].
pub fn step_bodies_3d_with_triangles(
    bodies: &mut [Body3D],
    statics: &[StaticBox3D],
    triangles: &[StaticTriangle3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), Rigid3dError> {
    linear_3d::step(
        Bodies {
            boxes: bodies,
            ..Bodies::default()
        },
        Statics {
            boxes: statics,
            triangles,
            ..Statics::default()
        },
        gravity,
        dt,
        iterations,
    )
    .map_err(|_| Rigid3dError::InvalidConfig)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floor() -> StaticBox3D {
        StaticBox3D::new([0.0, -0.5, 0.0], [10.0, 0.5, 10.0], 0.0, 0.8).unwrap()
    }

    #[test]
    fn falling_box_lands_and_sleeps() {
        let mut bodies = [Body3D::new([0.0; 3], [0.5; 3], 1.0, 0.0, 0.6).unwrap()];
        bodies[0].center[1] = 4.0;
        for _ in 0..180 {
            step_bodies_3d(&mut bodies, &[floor()], [0.0, -9.81, 0.0], 1.0 / 60.0, 8).unwrap();
        }
        assert!((bodies[0].center[1] - 0.5).abs() < 0.02);
        assert!(bodies[0].sleeping);
    }

    #[test]
    fn friction_slows_a_sliding_box() {
        let mut bodies = [Body3D::new([0.0, 0.5, 0.0], [0.5; 3], 1.0, 0.0, 0.7).unwrap()];
        bodies[0].velocity[0] = 5.0;
        for _ in 0..30 {
            step_bodies_3d(&mut bodies, &[floor()], [0.0, -9.81, 0.0], 1.0 / 60.0, 8).unwrap();
        }
        assert!(bodies[0].velocity[0] < 5.0);
    }

    #[test]
    fn stacked_boxes_stay_separated() {
        let mut bodies = [
            Body3D::new([0.0, 0.5, 0.0], [0.5; 3], 1.0, 0.0, 0.6).unwrap(),
            Body3D::new([0.0, 2.5, 0.0], [0.5; 3], 1.0, 0.0, 0.6).unwrap(),
        ];
        for _ in 0..240 {
            step_bodies_3d(&mut bodies, &[floor()], [0.0, -9.81, 0.0], 1.0 / 60.0, 12).unwrap();
        }
        assert!((bodies[0].center[1] - 0.5).abs() < 0.03);
        assert!(bodies[1].center[1] > bodies[0].center[1] + 0.9);
    }

    #[test]
    fn sleeping_body_wakes_when_support_disappears() {
        let mut bodies = [Body3D::new([0.0, 4.0, 0.0], [0.5; 3], 1.0, 0.0, 0.6).unwrap()];
        for _ in 0..180 {
            step_bodies_3d(&mut bodies, &[floor()], [0.0, -9.81, 0.0], 1.0 / 60.0, 8).unwrap();
        }
        assert!(bodies[0].sleeping);
        step_bodies_3d(&mut bodies, &[], [0.0, -9.81, 0.0], 1.0 / 60.0, 8).unwrap();
        assert!(!bodies[0].sleeping);
    }

    #[test]
    fn ccd_prevents_dynamic_bodies_from_crossing() {
        let mut bodies = [
            Body3D::new([-10.0, 0.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5).unwrap(),
            Body3D::new([10.0, 0.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5).unwrap(),
        ];
        bodies[0].velocity[0] = 1000.0;
        bodies[1].velocity[0] = -1000.0;
        step_bodies_3d_ccd(&mut bodies, &[], [0.0; 3], 1.0 / 50.0, 8).unwrap();
        assert!(bodies[0].center[0] < bodies[1].center[0]);
        assert!(bodies[0].velocity[0] <= 0.0);
        assert!(bodies[1].velocity[0] >= 0.0);
        let mut discrete = [
            Body3D::new([-10.0, 0.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5).unwrap(),
            Body3D::new([10.0, 0.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5).unwrap(),
        ];
        discrete[0].velocity[0] = 1000.0;
        discrete[1].velocity[0] = -1000.0;
        step_bodies_3d(&mut discrete, &[], [0.0; 3], 1.0 / 50.0, 8).unwrap();
        assert!(discrete[0].center[0] > discrete[1].center[0]);
    }

    #[test]
    fn resting_sleeping_body_stays_asleep() {
        let mut body = Body3D::new([0.0, 0.4999, 0.0], [0.5; 3], 1.0, 0.0, 0.6).unwrap();
        body.sleeping = true;
        let mut bodies = [body];
        step_bodies_3d(&mut bodies, &[floor()], [0.0, -9.81, 0.0], 1.0 / 60.0, 8).unwrap();
        assert!(bodies[0].sleeping);
    }

    #[test]
    fn ccd_prevents_tunneling_through_a_thin_floor() {
        let thin = StaticBox3D::new([0.0, 0.0, 0.0], [5.0, 0.02, 5.0], 0.0, 0.6).unwrap();
        let mut bodies = [Body3D::new([0.0, 10.0, 0.0], [0.5; 3], 1.0, 0.0, 0.6).unwrap()];
        bodies[0].velocity[1] = -6000.0;
        step_bodies_3d_ccd(&mut bodies, &[thin], [0.0, -9.81, 0.0], 1.0 / 60.0, 8).unwrap();
        assert!(bodies[0].center[1] >= 0.5);
        assert!(bodies[0].center[1] < 2.0);
        let mut tunneled = [Body3D::new([0.0, 10.0, 0.0], [0.5; 3], 1.0, 0.0, 0.6).unwrap()];
        tunneled[0].velocity[1] = -6000.0;
        step_bodies_3d(&mut tunneled, &[thin], [0.0, -9.81, 0.0], 1.0 / 60.0, 8).unwrap();
        assert!(tunneled[0].center[1] < 0.0);
    }

    #[test]
    fn ccd_prevents_a_fast_box_from_tunnelling_through_a_static_triangle() {
        let triangle =
            StaticTriangle3D::new([-5.0, 0.0, -5.0], [5.0, 0.0, -5.0], [-5.0, 0.0, 5.0]).unwrap();
        let mut bodies = [Body3D::new([-1.0, 10.0, -1.0], [0.5; 3], 1.0, 0.0, 0.6).unwrap()];
        bodies[0].velocity[1] = -3000.0;
        step_bodies_3d_with_triangles(&mut bodies, &[], &[triangle], [0.0; 3], 1.0 / 60.0, 8)
            .unwrap();
        assert!(bodies[0].center[1] > 0.4);
    }

    #[test]
    fn box_rests_on_a_static_triangle() {
        let triangle =
            StaticTriangle3D::new([-5.0, 0.0, -5.0], [5.0, 0.0, -5.0], [-5.0, 0.0, 5.0]).unwrap();
        let mut bodies = [Body3D::new([-1.0, 3.0, -1.0], [0.5; 3], 1.0, 0.0, 0.6).unwrap()];
        for _ in 0..180 {
            step_bodies_3d_with_triangles(
                &mut bodies,
                &[],
                &[triangle],
                [0.0, -9.81, 0.0],
                1.0 / 60.0,
                8,
            )
            .unwrap();
        }
        assert!((bodies[0].center[1] - 0.5).abs() < 0.03);
        assert!(bodies[0].sleeping);
    }

    #[test]
    fn invalid_inputs_are_rejected() {
        assert!(Body3D::new([0.0; 3], [0.0, 1.0, 1.0], 1.0, 0.0, 0.0).is_err());
        let mut bodies = [Body3D::new([0.0; 3], [1.0; 3], 1.0, 0.0, 0.0).unwrap()];
        assert_eq!(
            step_bodies_3d(&mut bodies, &[], [0.0, -1.0, 0.0], 0.0, 1),
            Err(Rigid3dError::InvalidConfig)
        );
    }
}
