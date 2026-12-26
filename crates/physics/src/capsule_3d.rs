//! Bounded 3D Y-axis capsules against static boxes, spheres and capsules.
//! Discrete and continuous entry points share the mixed-shape solver.
//! Only continuous steps advance to each impact before resolving it.
//! Capsules remain Y-axis aligned: they carry no angular state and contacts
//! stay axis-aligned. Spheres are the only shape family with angular dynamics;
//! see [`crate::sphere_3d`].
use crate::linear_3d::{self, Bodies, Statics};
use crate::rigid_3d::StaticBox3D;
use crate::sphere_3d::StaticSphere3D;
use crate::triangle_3d::StaticTriangle3D;
use std::fmt;

pub const SLEEP_LINEAR_VELOCITY: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capsule3dError {
    InvalidBody,
    InvalidConfig,
    Capacity,
}
impl fmt::Display for Capsule3dError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "3D capsule error: {self:?}")
    }
}
impl std::error::Error for Capsule3dError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CapsuleBody3D {
    pub center: [f64; 3],
    pub velocity: [f64; 3],
    pub radius: f64,
    pub half_height: f64,
    pub mass: f64,
    pub restitution: f64,
    pub friction: f64,
    pub sleeping: bool,
}
impl CapsuleBody3D {
    /// # Errors
    /// Rejects nonfinite geometry, nonpositive mass and out-of-range materials.
    pub fn new(
        center: [f64; 3],
        radius: f64,
        half_height: f64,
        mass: f64,
        restitution: f64,
        friction: f64,
    ) -> Result<Self, Capsule3dError> {
        let body = Self {
            center,
            velocity: [0.0; 3],
            radius,
            half_height,
            mass,
            restitution,
            friction,
            sleeping: false,
        };
        if body.valid() {
            Ok(body)
        } else {
            Err(Capsule3dError::InvalidBody)
        }
    }
    #[must_use]
    pub fn valid(&self) -> bool {
        self.center.iter().all(|value| value.is_finite())
            && self.velocity.iter().all(|value| value.is_finite())
            && self.radius.is_finite()
            && self.radius > 0.0
            && self.half_height.is_finite()
            && self.half_height >= 0.0
            && self.mass.is_finite()
            && self.mass > 0.0
            && self.restitution.is_finite()
            && (0.0..=1.0).contains(&self.restitution)
            && self.friction.is_finite()
            && self.friction >= 0.0
    }
    pub fn wake(&mut self) {
        self.sleeping = false;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StaticCapsule3D {
    pub center: [f64; 3],
    pub radius: f64,
    pub half_height: f64,
    pub restitution: f64,
    pub friction: f64,
}
impl StaticCapsule3D {
    /// # Errors
    /// Rejects nonfinite geometry and out-of-range materials.
    pub fn new(
        center: [f64; 3],
        radius: f64,
        half_height: f64,
        restitution: f64,
        friction: f64,
    ) -> Result<Self, Capsule3dError> {
        let value = Self {
            center,
            radius,
            half_height,
            restitution,
            friction,
        };
        if value.center.iter().all(|x| x.is_finite())
            && value.radius.is_finite()
            && value.radius > 0.0
            && value.half_height.is_finite()
            && value.half_height >= 0.0
            && value.restitution.is_finite()
            && (0.0..=1.0).contains(&value.restitution)
            && value.friction.is_finite()
            && value.friction >= 0.0
        {
            Ok(value)
        } else {
            Err(Capsule3dError::InvalidBody)
        }
    }
}

/// # Errors
/// Rejects invalid capsules, statics, gravity, timestep or iterations.
pub fn step_capsules_3d(
    bodies: &mut [CapsuleBody3D],
    boxes: &[StaticBox3D],
    spheres: &[StaticSphere3D],
    capsules: &[StaticCapsule3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), Capsule3dError> {
    linear_3d::discrete(
        Bodies {
            capsules: bodies,
            ..Bodies::default()
        },
        Statics {
            boxes,
            spheres,
            capsules,
            ..Statics::default()
        },
        gravity,
        dt,
        iterations,
    )
    .map_err(|_| Capsule3dError::InvalidConfig)
}

/// Capsules against boxes, spheres, capsules and static triangles.
/// # Errors
/// Same validation as [`step_capsules_3d`].
#[allow(clippy::too_many_arguments)]
pub fn step_capsules_3d_with_triangles(
    bodies: &mut [CapsuleBody3D],
    boxes: &[StaticBox3D],
    spheres: &[StaticSphere3D],
    capsules: &[StaticCapsule3D],
    triangles: &[StaticTriangle3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), Capsule3dError> {
    linear_3d::step(
        Bodies {
            capsules: bodies,
            ..Bodies::default()
        },
        Statics {
            boxes,
            spheres,
            capsules,
            triangles,
        },
        gravity,
        dt,
        iterations,
    )
    .map_err(|_| Capsule3dError::InvalidConfig)
}

/// Same as [`step_capsules_3d`], but awake capsules sweep their envelope against
/// static boxes before integration. Sphere/capsule statics remain discrete.
/// # Errors
/// Same validation as [`step_capsules_3d`].
pub fn step_capsules_3d_ccd(
    bodies: &mut [CapsuleBody3D],
    boxes: &[StaticBox3D],
    spheres: &[StaticSphere3D],
    capsules: &[StaticCapsule3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), Capsule3dError> {
    linear_3d::step(
        Bodies {
            capsules: bodies,
            ..Bodies::default()
        },
        Statics {
            boxes,
            spheres,
            capsules,
            ..Statics::default()
        },
        gravity,
        dt,
        iterations,
    )
    .map_err(|_| Capsule3dError::InvalidConfig)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capsule_rests_on_box_floor() {
        let floor = StaticBox3D::new([0.0, -0.5, 0.0], [10.0, 0.5, 10.0], 0.0, 0.7).unwrap();
        let mut bodies = [CapsuleBody3D::new([0.0, 3.0, 0.0], 0.3, 0.5, 1.0, 0.0, 0.6).unwrap()];
        for _ in 0..180 {
            step_capsules_3d(
                &mut bodies,
                &[floor],
                &[],
                &[],
                [0.0, -9.81, 0.0],
                1.0 / 60.0,
                8,
            )
            .unwrap();
        }
        assert!(
            (bodies[0].center[1] - 0.8).abs() < 0.03,
            "center={:?}",
            bodies[0].center
        );
        assert!(bodies[0].sleeping);
    }

    #[test]
    fn ccd_prevents_a_fast_capsule_from_tunnelling_through_a_thin_floor() {
        let thin = StaticBox3D::new([0.0, 0.0, 0.0], [5.0, 0.02, 5.0], 0.0, 0.6).unwrap();
        let mut bodies = [CapsuleBody3D::new([0.0, 10.0, 0.0], 0.3, 0.5, 1.0, 0.0, 0.6).unwrap()];
        bodies[0].velocity[1] = -6000.0;
        step_capsules_3d_ccd(
            &mut bodies,
            &[thin],
            &[],
            &[],
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            8,
        )
        .unwrap();
        assert!(bodies[0].center[1] >= 0.8);
        assert!(bodies[0].center[1] < 2.0);
        let mut tunneled = [CapsuleBody3D::new([0.0, 10.0, 0.0], 0.3, 0.5, 1.0, 0.0, 0.6).unwrap()];
        tunneled[0].velocity[1] = -6000.0;
        step_capsules_3d(
            &mut tunneled,
            &[thin],
            &[],
            &[],
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            8,
        )
        .unwrap();
        assert!(tunneled[0].center[1] < 0.0);
    }

    #[test]
    fn ccd_prevents_a_fast_capsule_from_tunnelling_through_a_static_sphere() {
        let sphere = StaticSphere3D::new([0.0, 0.0, 0.0], 1.0, 0.0, 0.6).unwrap();
        let mut bodies = [CapsuleBody3D::new([0.0, 10.0, 0.0], 0.3, 0.5, 1.0, 0.0, 0.6).unwrap()];
        bodies[0].velocity[1] = -3000.0;
        step_capsules_3d_ccd(&mut bodies, &[], &[sphere], &[], [0.0; 3], 1.0 / 60.0, 8).unwrap();
        assert!(bodies[0].center[1] > 1.2);
    }

    #[test]
    fn ccd_prevents_a_fast_capsule_from_tunnelling_through_a_static_capsule() {
        let static_capsule = StaticCapsule3D::new([0.0, 0.0, 0.0], 0.3, 0.5, 0.0, 0.6).unwrap();
        let mut bodies = [CapsuleBody3D::new([0.0, 10.0, 0.0], 0.3, 0.5, 1.0, 0.0, 0.6).unwrap()];
        bodies[0].velocity[1] = -3000.0;
        step_capsules_3d_ccd(
            &mut bodies,
            &[],
            &[],
            &[static_capsule],
            [0.0; 3],
            1.0 / 60.0,
            8,
        )
        .unwrap();
        assert!(bodies[0].center[1] > 1.0);
    }

    #[test]
    fn ccd_prevents_fast_capsules_from_crossing() {
        let mut bodies = [
            CapsuleBody3D::new([-10.0, 1.0, 0.0], 0.3, 0.5, 1.0, 0.0, 0.5).unwrap(),
            CapsuleBody3D::new([10.0, 1.0, 0.0], 0.3, 0.5, 1.0, 0.0, 0.5).unwrap(),
        ];
        bodies[0].velocity[0] = 1000.0;
        bodies[1].velocity[0] = -1000.0;
        step_capsules_3d_ccd(&mut bodies, &[], &[], &[], [0.0; 3], 1.0 / 50.0, 8).unwrap();
        assert!(bodies[0].center[0] < bodies[1].center[0]);
        let mut discrete = [
            CapsuleBody3D::new([-10.0, 1.0, 0.0], 0.3, 0.5, 1.0, 0.0, 0.5).unwrap(),
            CapsuleBody3D::new([10.0, 1.0, 0.0], 0.3, 0.5, 1.0, 0.0, 0.5).unwrap(),
        ];
        discrete[0].velocity[0] = 1000.0;
        discrete[1].velocity[0] = -1000.0;
        step_capsules_3d(&mut discrete, &[], &[], &[], [0.0; 3], 1.0 / 50.0, 8).unwrap();
        assert!(discrete[0].center[0] > discrete[1].center[0]);
    }

    #[test]
    fn capsule_rests_on_a_static_triangle() {
        let triangle =
            StaticTriangle3D::new([-5.0, 0.0, -5.0], [5.0, 0.0, -5.0], [-5.0, 0.0, 5.0]).unwrap();
        let mut bodies = [CapsuleBody3D::new([-1.0, 3.0, -1.0], 0.3, 0.5, 1.0, 0.0, 0.6).unwrap()];
        for _ in 0..180 {
            step_capsules_3d_with_triangles(
                &mut bodies,
                &[],
                &[],
                &[],
                &[triangle],
                [0.0, -9.81, 0.0],
                1.0 / 60.0,
                8,
            )
            .unwrap();
        }
        assert!((bodies[0].center[1] - 0.8).abs() < 0.03);
        assert!(bodies[0].sleeping);
    }

    #[test]
    fn ccd_prevents_a_fast_capsule_from_tunnelling_through_a_static_triangle() {
        let triangle =
            StaticTriangle3D::new([-5.0, 0.0, -5.0], [5.0, 0.0, -5.0], [-5.0, 0.0, 5.0]).unwrap();
        let mut bodies = [CapsuleBody3D::new([-1.0, 10.0, -1.0], 0.3, 0.5, 1.0, 0.0, 0.6).unwrap()];
        bodies[0].velocity[1] = -3000.0;
        step_capsules_3d_with_triangles(
            &mut bodies,
            &[],
            &[],
            &[],
            &[triangle],
            [0.0; 3],
            1.0 / 60.0,
            8,
        )
        .unwrap();
        assert!(bodies[0].center[1] > 0.7);
    }

    #[test]
    fn capsule_capsule_contact_keeps_separation() {
        let mut bodies = [
            CapsuleBody3D::new([-2.0, 1.0, 0.0], 0.3, 0.5, 1.0, 0.0, 0.5).unwrap(),
            CapsuleBody3D::new([2.0, 1.0, 0.0], 0.3, 0.5, 1.0, 0.0, 0.5).unwrap(),
        ];
        bodies[0].velocity[0] = 2.0;
        bodies[1].velocity[0] = -2.0;
        for _ in 0..120 {
            step_capsules_3d(&mut bodies, &[], &[], &[], [0.0; 3], 1.0 / 60.0, 8).unwrap();
        }
        assert!(bodies[0].center[0] < bodies[1].center[0]);
        assert!(bodies[1].center[0] - bodies[0].center[0] > 0.55);
    }

    #[test]
    fn invalid_inputs_are_rejected() {
        assert!(CapsuleBody3D::new([0.0; 3], 0.0, 1.0, 1.0, 0.0, 0.0).is_err());
        let mut bodies = [CapsuleBody3D::new([0.0; 3], 1.0, 1.0, 1.0, 0.0, 0.0).unwrap()];
        assert_eq!(
            step_capsules_3d(&mut bodies, &[], &[], &[], [0.0; 3], 0.0, 1),
            Err(Capsule3dError::InvalidConfig)
        );
    }
}
