//! Bounded 3D spheres against boxes, spheres and each other.
//! Discrete and continuous entry points share the mixed-shape solver.
//! Only continuous steps advance to each impact before resolving it.
//!
//! Dynamic spheres carry bounded angular dynamics: a unit orientation
//! quaternion, a world-frame angular velocity and the solid-sphere inertia
//! `2/5 m r^2`. Contact normals are radial and pass through the centre, so
//! normal impulses never spin a sphere; tangential friction acts at the
//! sphere surface and turns sliding into rolling. Axis-aligned boxes and
//! vertical capsules in the same solver stay translation-only; see
//! [`crate::rigid_3d`] and [`crate::capsule_3d`].
use crate::linear_3d::{self, Bodies, Statics};
use crate::math::{add, finite3, norm, scale};
use crate::rigid_3d::{Aabb3, StaticBox3D};
use crate::triangle_3d::StaticTriangle3D;
use std::fmt;

pub const SLEEP_LINEAR_VELOCITY: f64 = 0.05;

/// Solid-sphere inertia factor about any diameter: `I = 2/5 m r^2`.
pub const SOLID_SPHERE_INERTIA_FACTOR: f64 = 2.0 / 5.0;

/// Tolerance for accepting an orientation quaternion as unit length.
pub const ORIENTATION_UNIT_TOLERANCE: f64 = 1e-9;

/// Solid-sphere inertia about any diameter: `2/5 m r^2`.
#[must_use]
pub fn solid_sphere_inertia(mass: f64, radius: f64) -> f64 {
    SOLID_SPHERE_INERTIA_FACTOR * mass * radius * radius
}

/// Inverse of [`solid_sphere_inertia`] for a valid sphere body.
#[must_use]
pub fn solid_sphere_inverse_inertia(mass: f64, radius: f64) -> f64 {
    solid_sphere_inertia(mass, radius).recip()
}

fn orientation_length([x, y, z, w]: [f64; 4]) -> f64 {
    libm::hypot(libm::hypot(libm::hypot(x, y), z), w)
}

/// Normalizes a finite, non-zero quaternion `[x, y, z, w]` to unit length.
/// Returns `None` for non-finite values or a zero quaternion.
#[must_use]
pub fn normalize_orientation(orientation: [f64; 4]) -> Option<[f64; 4]> {
    if !orientation.iter().all(|value| value.is_finite()) {
        return None;
    }
    let length = orientation_length(orientation);
    if !length.is_finite() || length == 0.0 {
        return None;
    }
    let normalized = orientation.map(|value| value / length);
    normalized
        .iter()
        .all(|value| value.is_finite())
        .then_some(normalized)
}

/// Returns true for a finite unit quaternion within [`ORIENTATION_UNIT_TOLERANCE`].
#[must_use]
pub fn is_unit_orientation(orientation: [f64; 4]) -> bool {
    orientation.iter().all(|value| value.is_finite())
        && (orientation_length(orientation) - 1.0).abs() <= ORIENTATION_UNIT_TOLERANCE
}

/// Speed used for sleeping. Angular motion counts as rim speed
/// `radius * |angular velocity|`, so a rolling sphere uses the same threshold
/// for every radius. A non-rotating body with radius zero reduces to its
/// linear speed.
#[must_use]
pub fn sleep_speed(velocity: [f64; 3], angular_velocity: [f64; 3], radius: f64) -> f64 {
    norm(velocity).max(radius * norm(angular_velocity))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sphere3dError {
    InvalidBody,
    InvalidConfig,
    InvalidInput,
    Capacity,
}
impl fmt::Display for Sphere3dError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "3D sphere error: {self:?}")
    }
}
impl std::error::Error for Sphere3dError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SphereBody3D {
    pub center: [f64; 3],
    pub velocity: [f64; 3],
    /// World-frame angular velocity in radians per second.
    pub angular_velocity: [f64; 3],
    /// Body-to-world unit orientation quaternion `[x, y, z, w]`.
    pub orientation: [f64; 4],
    pub radius: f64,
    pub mass: f64,
    pub restitution: f64,
    pub friction: f64,
    pub sleeping: bool,
}
impl SphereBody3D {
    /// # Errors
    /// Rejects nonfinite geometry, nonpositive mass/radius and out-of-range materials.
    pub fn new(
        center: [f64; 3],
        radius: f64,
        mass: f64,
        restitution: f64,
        friction: f64,
    ) -> Result<Self, Sphere3dError> {
        let body = Self {
            center,
            velocity: [0.0; 3],
            angular_velocity: [0.0; 3],
            orientation: [0.0, 0.0, 0.0, 1.0],
            radius,
            mass,
            restitution,
            friction,
            sleeping: false,
        };
        if body.valid() {
            Ok(body)
        } else {
            Err(Sphere3dError::InvalidBody)
        }
    }
    #[must_use]
    pub fn valid(&self) -> bool {
        self.center.iter().all(|value| value.is_finite())
            && self.velocity.iter().all(|value| value.is_finite())
            && finite3(self.angular_velocity)
            && is_unit_orientation(self.orientation)
            && self.radius.is_finite()
            && self.radius > 0.0
            && self.mass.is_finite()
            && self.mass > 0.0
            && {
                let inertia = solid_sphere_inertia(self.mass, self.radius);
                inertia.is_finite() && inertia > 0.0 && inertia.recip().is_finite()
            }
            && self.restitution.is_finite()
            && (0.0..=1.0).contains(&self.restitution)
            && self.friction.is_finite()
            && self.friction >= 0.0
    }
    #[must_use]
    pub fn aabb(&self) -> Aabb3 {
        Aabb3 {
            center: self.center,
            half_extents: [self.radius; 3],
        }
    }
    pub fn wake(&mut self) {
        self.sleeping = false;
    }

    /// Solid-sphere inertia about any diameter: `2/5 m r^2`.
    #[must_use]
    pub fn inertia(&self) -> f64 {
        solid_sphere_inertia(self.mass, self.radius)
    }

    /// Inverse of [`SphereBody3D::inertia`] for a valid body.
    #[must_use]
    pub fn inverse_inertia(&self) -> f64 {
        self.inertia().recip()
    }

    /// World-frame angular momentum `I * angular_velocity`.
    #[must_use]
    pub fn angular_momentum(&self) -> [f64; 3] {
        scale(self.angular_velocity, self.inertia())
    }

    /// Current angular velocity and unit orientation.
    #[must_use]
    pub fn angular_state(&self) -> ([f64; 3], [f64; 4]) {
        (self.angular_velocity, self.orientation)
    }

    fn commit(&mut self, next: Self) -> Result<(), Sphere3dError> {
        if next.valid() {
            *self = next;
            Ok(())
        } else {
            Err(Sphere3dError::InvalidBody)
        }
    }

    /// Adds a world-space torque for `dt` seconds as one angular impulse
    /// (`delta omega = I^-1 torque dt`) and wakes the body. The orientation
    /// advances on subsequent solver ticks.
    /// # Errors
    /// Rejects non-finite torque, non-positive or non-finite `dt`, an invalid
    /// body and an unrepresentable resulting angular velocity.
    pub fn apply_torque(&mut self, torque: [f64; 3], dt: f64) -> Result<(), Sphere3dError> {
        if !finite3(torque) || !dt.is_finite() || dt <= 0.0 {
            return Err(Sphere3dError::InvalidInput);
        }
        let impulse = scale(torque, dt);
        if !finite3(impulse) {
            return Err(Sphere3dError::InvalidInput);
        }
        self.apply_angular_impulse(impulse)
    }

    /// Adds a world-space angular impulse about the centre (`delta omega =
    /// I^-1 impulse`) and wakes the body. Orientation advances on subsequent
    /// solver ticks.
    /// # Errors
    /// Rejects non-finite impulses, an invalid body and unrepresentable
    /// resulting angular velocity.
    pub fn apply_angular_impulse(&mut self, impulse: [f64; 3]) -> Result<(), Sphere3dError> {
        if !finite3(impulse) {
            return Err(Sphere3dError::InvalidInput);
        }
        if !self.valid() {
            return Err(Sphere3dError::InvalidBody);
        }
        let mut next = *self;
        next.angular_velocity = add(
            self.angular_velocity,
            scale(impulse, self.inverse_inertia()),
        );
        if !finite3(next.angular_velocity) {
            return Err(Sphere3dError::InvalidInput);
        }
        next.sleeping = false;
        self.commit(next)
    }

    /// Sets the world-frame angular velocity in radians per second and wakes
    /// the body.
    /// # Errors
    /// Rejects non-finite velocities and an invalid body.
    pub fn set_angular_velocity(
        &mut self,
        angular_velocity: [f64; 3],
    ) -> Result<(), Sphere3dError> {
        if !finite3(angular_velocity) {
            return Err(Sphere3dError::InvalidInput);
        }
        let mut next = *self;
        next.angular_velocity = angular_velocity;
        next.sleeping = false;
        self.commit(next)
    }

    /// Sets the body orientation from a finite non-zero quaternion
    /// `[x, y, z, w]`, normalizes it to unit length and wakes the body.
    /// # Errors
    /// Rejects non-finite or zero quaternions and an invalid body.
    pub fn set_orientation(&mut self, orientation: [f64; 4]) -> Result<(), Sphere3dError> {
        let orientation = normalize_orientation(orientation).ok_or(Sphere3dError::InvalidInput)?;
        let mut next = *self;
        next.orientation = orientation;
        next.sleeping = false;
        self.commit(next)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StaticSphere3D {
    pub center: [f64; 3],
    pub radius: f64,
    pub restitution: f64,
    pub friction: f64,
}
impl StaticSphere3D {
    /// # Errors
    /// Rejects nonfinite geometry and out-of-range materials.
    pub fn new(
        center: [f64; 3],
        radius: f64,
        restitution: f64,
        friction: f64,
    ) -> Result<Self, Sphere3dError> {
        let value = Self {
            center,
            radius,
            restitution,
            friction,
        };
        if value.center.iter().all(|x| x.is_finite())
            && value.radius.is_finite()
            && value.radius > 0.0
            && value.restitution.is_finite()
            && (0.0..=1.0).contains(&value.restitution)
            && value.friction.is_finite()
            && value.friction >= 0.0
        {
            Ok(value)
        } else {
            Err(Sphere3dError::InvalidBody)
        }
    }
}

/// Advances sphere bodies against static boxes, static spheres and each other.
/// # Errors
/// Rejects invalid bodies, gravity, timestep, iterations or capacity.
pub fn step_spheres_3d(
    bodies: &mut [SphereBody3D],
    boxes: &[StaticBox3D],
    statics: &[StaticSphere3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), Sphere3dError> {
    linear_3d::discrete(
        Bodies {
            spheres: bodies,
            ..Bodies::default()
        },
        Statics {
            boxes,
            spheres: statics,
            ..Statics::default()
        },
        gravity,
        dt,
        iterations,
    )
    .map_err(|_| Sphere3dError::InvalidConfig)
}

/// Spheres against boxes, spheres and static triangles.
/// # Errors
/// Same validation as [`step_spheres_3d`] plus finite triangles.
pub fn step_spheres_3d_with_triangles(
    bodies: &mut [SphereBody3D],
    boxes: &[StaticBox3D],
    statics: &[StaticSphere3D],
    triangles: &[StaticTriangle3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), Sphere3dError> {
    linear_3d::step(
        Bodies {
            spheres: bodies,
            ..Bodies::default()
        },
        Statics {
            boxes,
            spheres: statics,
            triangles,
            ..Statics::default()
        },
        gravity,
        dt,
        iterations,
    )
    .map_err(|_| Sphere3dError::InvalidConfig)
}

/// Same as [`step_spheres_3d`], but awake spheres sweep against static boxes
/// and static spheres before integration to avoid tunnelling.
/// # Errors
/// Same validation as [`step_spheres_3d`].
pub fn step_spheres_3d_ccd(
    bodies: &mut [SphereBody3D],
    boxes: &[StaticBox3D],
    statics: &[StaticSphere3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), Sphere3dError> {
    linear_3d::step(
        Bodies {
            spheres: bodies,
            ..Bodies::default()
        },
        Statics {
            boxes,
            spheres: statics,
            ..Statics::default()
        },
        gravity,
        dt,
        iterations,
    )
    .map_err(|_| Sphere3dError::InvalidConfig)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sphere_rests_and_sleeps_on_a_box_floor() {
        let floor = StaticBox3D::new([0.0, -0.5, 0.0], [10.0, 0.5, 10.0], 0.0, 0.7).unwrap();
        let mut bodies = [SphereBody3D::new([0.0, 4.0, 0.0], 0.5, 1.0, 0.0, 0.6).unwrap()];
        for _ in 0..180 {
            step_spheres_3d(&mut bodies, &[floor], &[], [0.0, -9.81, 0.0], 1.0 / 60.0, 8).unwrap();
        }
        assert!((bodies[0].center[1] - 0.5).abs() < 0.03);
        assert!(bodies[0].sleeping);
    }

    #[test]
    fn two_spheres_collide_without_crossing() {
        let mut bodies = [
            SphereBody3D::new([-5.0, 0.0, 0.0], 0.5, 1.0, 0.0, 0.4).unwrap(),
            SphereBody3D::new([5.0, 0.0, 0.0], 0.5, 1.0, 0.0, 0.4).unwrap(),
        ];
        bodies[0].velocity[0] = 2.0;
        bodies[1].velocity[0] = -2.0;
        for _ in 0..240 {
            step_spheres_3d(&mut bodies, &[], &[], [0.0; 3], 1.0 / 60.0, 8).unwrap();
        }
        assert!(bodies[0].center[0] < bodies[1].center[0]);
        let distance = bodies[1].center[0] - bodies[0].center[0];
        assert!((distance - 1.0).abs() < 0.05, "distance={distance}");
    }

    #[test]
    fn ccd_prevents_a_fast_sphere_from_tunnelling_through_a_thin_floor() {
        let thin = StaticBox3D::new([0.0, 0.0, 0.0], [5.0, 0.02, 5.0], 0.0, 0.6).unwrap();
        let mut bodies = [SphereBody3D::new([0.0, 10.0, 0.0], 0.5, 1.0, 0.0, 0.6).unwrap()];
        bodies[0].velocity[1] = -6000.0;
        step_spheres_3d_ccd(&mut bodies, &[thin], &[], [0.0, -9.81, 0.0], 1.0 / 60.0, 8).unwrap();
        assert!(bodies[0].center[1] >= 0.5);
        assert!(bodies[0].center[1] < 2.0);
        let mut tunneled = [SphereBody3D::new([0.0, 10.0, 0.0], 0.5, 1.0, 0.0, 0.6).unwrap()];
        tunneled[0].velocity[1] = -6000.0;
        step_spheres_3d(
            &mut tunneled,
            &[thin],
            &[],
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            8,
        )
        .unwrap();
        assert!(tunneled[0].center[1] < 0.0);
    }

    #[test]
    fn ccd_prevents_a_fast_sphere_from_tunnelling_through_a_static_sphere() {
        let floor = StaticSphere3D::new([0.0, 0.0, 0.0], 1.0, 0.0, 0.6).unwrap();
        let mut bodies = [SphereBody3D::new([0.0, 10.0, 0.0], 0.5, 1.0, 0.0, 0.6).unwrap()];
        bodies[0].velocity[1] = -3000.0;
        step_spheres_3d_ccd(&mut bodies, &[], &[floor], [0.0; 3], 1.0 / 60.0, 8).unwrap();
        assert!(bodies[0].center[1] >= 1.4);
    }

    #[test]
    fn ccd_prevents_fast_spheres_from_crossing() {
        let mut bodies = [
            SphereBody3D::new([-10.0, 0.0, 0.0], 0.5, 1.0, 0.0, 0.5).unwrap(),
            SphereBody3D::new([10.0, 0.0, 0.0], 0.5, 1.0, 0.0, 0.5).unwrap(),
        ];
        bodies[0].velocity[0] = 1000.0;
        bodies[1].velocity[0] = -1000.0;
        step_spheres_3d_ccd(&mut bodies, &[], &[], [0.0; 3], 1.0 / 50.0, 8).unwrap();
        assert!(bodies[0].center[0] < bodies[1].center[0]);
        let mut discrete = [
            SphereBody3D::new([-10.0, 0.0, 0.0], 0.5, 1.0, 0.0, 0.5).unwrap(),
            SphereBody3D::new([10.0, 0.0, 0.0], 0.5, 1.0, 0.0, 0.5).unwrap(),
        ];
        discrete[0].velocity[0] = 1000.0;
        discrete[1].velocity[0] = -1000.0;
        step_spheres_3d(&mut discrete, &[], &[], [0.0; 3], 1.0 / 50.0, 8).unwrap();
        assert!(discrete[0].center[0] > discrete[1].center[0]);
    }

    #[test]
    fn sphere_rests_on_a_static_triangle() {
        let triangle =
            StaticTriangle3D::new([-5.0, 0.0, -5.0], [5.0, 0.0, -5.0], [-5.0, 0.0, 5.0]).unwrap();
        let mut bodies = [SphereBody3D::new([-1.0, 3.0, -1.0], 0.5, 1.0, 0.0, 0.6).unwrap()];
        for _ in 0..180 {
            step_spheres_3d_with_triangles(
                &mut bodies,
                &[],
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
    fn ccd_prevents_a_fast_sphere_from_tunnelling_through_a_static_triangle() {
        let triangle =
            StaticTriangle3D::new([-5.0, 0.0, -5.0], [5.0, 0.0, -5.0], [-5.0, 0.0, 5.0]).unwrap();
        let mut bodies = [SphereBody3D::new([-1.0, 10.0, -1.0], 0.5, 1.0, 0.0, 0.6).unwrap()];
        bodies[0].velocity[1] = -3000.0;
        step_spheres_3d_with_triangles(&mut bodies, &[], &[], &[triangle], [0.0; 3], 1.0 / 60.0, 8)
            .unwrap();
        assert!(bodies[0].center[1] > 0.4);
    }

    #[test]
    fn static_sphere_stops_a_falling_body() {
        let floor = StaticSphere3D::new([0.0, 0.0, 0.0], 1.0, 0.0, 0.6).unwrap();
        let mut bodies = [SphereBody3D::new([0.0, 3.0, 0.0], 0.5, 1.0, 0.0, 0.6).unwrap()];
        for _ in 0..120 {
            step_spheres_3d(&mut bodies, &[], &[floor], [0.0, -9.81, 0.0], 1.0 / 60.0, 8).unwrap();
        }
        assert!(bodies[0].center[1] > 1.2);
    }

    #[test]
    fn invalid_inputs_are_rejected() {
        assert!(SphereBody3D::new([0.0; 3], 0.0, 1.0, 0.0, 0.0).is_err());
        let mut bodies = [SphereBody3D::new([0.0; 3], 1.0, 1.0, 0.0, 0.0).unwrap()];
        assert_eq!(
            step_spheres_3d(&mut bodies, &[], &[], [0.0; 3], 0.0, 1),
            Err(Sphere3dError::InvalidConfig)
        );
    }

    #[test]
    fn torque_and_angular_impulse_change_spin_and_reject_invalid_input() {
        let mut body = SphereBody3D::new([0.0; 3], 0.5, 2.0, 0.0, 0.0).unwrap();
        assert_eq!(body.angular_velocity, [0.0; 3]);
        assert_eq!(body.orientation, [0.0, 0.0, 0.0, 1.0]);
        assert!((body.inertia() - 0.2).abs() < 1e-15);
        body.apply_torque([0.0, 0.0, 2.0], 0.25).unwrap();
        assert!((body.angular_velocity[2] - 2.5).abs() < 1e-12);
        assert!((body.angular_momentum()[2] - 0.5).abs() < 1e-12);
        body.apply_angular_impulse([0.0, 0.4, 0.0]).unwrap();
        assert!((body.angular_velocity[1] - 2.0).abs() < 1e-12);
        assert!(!body.sleeping);
        let before = body;
        assert_eq!(
            body.apply_torque([f64::NAN, 0.0, 0.0], 0.1),
            Err(Sphere3dError::InvalidInput)
        );
        assert_eq!(
            body.apply_torque([1.0, 0.0, 0.0], 0.0),
            Err(Sphere3dError::InvalidInput)
        );
        assert_eq!(
            body.apply_torque([1.0, 0.0, 0.0], f64::INFINITY),
            Err(Sphere3dError::InvalidInput)
        );
        assert_eq!(
            body.apply_angular_impulse([0.0, f64::INFINITY, 0.0]),
            Err(Sphere3dError::InvalidInput)
        );
        assert_eq!(
            body.set_angular_velocity([f64::NAN, 0.0, 0.0]),
            Err(Sphere3dError::InvalidInput)
        );
        assert_eq!(
            body.set_orientation([0.0, 0.0, 0.0, 0.0]),
            Err(Sphere3dError::InvalidInput)
        );
        assert_eq!(
            body.set_orientation([f64::NAN, 0.0, 0.0, 1.0]),
            Err(Sphere3dError::InvalidInput)
        );
        assert_eq!(body, before);
        body.set_orientation([0.0, 0.0, 0.0, 2.0]).unwrap();
        assert!((body.orientation[3] - 1.0).abs() < 1e-15);
        body.set_orientation([0.0, 0.0, 2.0, 0.0]).unwrap();
        assert!((body.orientation[2] - 1.0).abs() < 1e-15);
    }

    #[test]
    fn free_spin_integrates_orientation_and_stays_unit_over_many_ticks() {
        let mut bodies = [SphereBody3D::new([0.0; 3], 0.5, 1.0, 0.0, 0.0).unwrap()];
        bodies[0].set_angular_velocity([0.0, 0.0, 2.0]).unwrap();
        for _ in 0..600 {
            step_spheres_3d(&mut bodies, &[], &[], [0.0; 3], 1.0 / 60.0, 8).unwrap();
        }
        let (sin, cos) = 10.0_f64.sin_cos();
        let expected = [0.0, 0.0, sin, cos];
        let q = bodies[0].orientation;
        let dot = q
            .iter()
            .zip(expected)
            .map(|(a, b)| a * b)
            .sum::<f64>()
            .abs();
        assert!((dot - 1.0).abs() < 1e-9, "q={q:?}");
        assert!(is_unit_orientation(q));
        assert_eq!(bodies[0].angular_velocity, [0.0, 0.0, 2.0]);
        assert_eq!(bodies[0].center, [0.0; 3]);
        assert!(!bodies[0].sleeping);
    }

    #[test]
    fn floor_friction_turns_sliding_into_rolling() {
        let floor = StaticBox3D::new([0.0, -0.5, 0.0], [10.0, 0.5, 10.0], 0.0, 1.0).unwrap();
        let slippery = StaticBox3D::new([0.0, -0.5, 0.0], [10.0, 0.5, 10.0], 0.0, 0.0).unwrap();
        let mut rolling = [SphereBody3D::new([0.0, 0.5, 0.0], 0.5, 1.0, 0.0, 1.0).unwrap()];
        rolling[0].velocity = [3.0, 0.0, 0.0];
        let mut sliding = [SphereBody3D::new([0.0, 0.5, 0.0], 0.5, 1.0, 0.0, 0.0).unwrap()];
        sliding[0].velocity = [3.0, 0.0, 0.0];
        for _ in 0..30 {
            step_spheres_3d(
                &mut rolling,
                &[floor],
                &[],
                [0.0, -9.81, 0.0],
                1.0 / 60.0,
                8,
            )
            .unwrap();
            step_spheres_3d(
                &mut sliding,
                &[slippery],
                &[],
                [0.0, -9.81, 0.0],
                1.0 / 60.0,
                8,
            )
            .unwrap();
        }
        let b = rolling[0];
        assert!(b.angular_velocity[2] < -0.5, "{b:?}");
        assert!(b.velocity[0] > 0.5 && b.velocity[0] < 3.0, "{b:?}");
        let slip = b.velocity[0] + b.angular_velocity[2] * b.radius;
        assert!(slip.abs() < 0.05, "slip={slip} {b:?}");
        assert!((b.center[1] - 0.5).abs() < 0.01, "{b:?}");
        assert!(b.center[0] > 0.3, "{b:?}");
        assert!(b.orientation[2] < -0.05, "{b:?}");
        assert!(b.orientation[3] > 0.0, "{b:?}");
        assert!(is_unit_orientation(b.orientation));
        assert_eq!(sliding[0].angular_velocity, [0.0; 3]);
        assert_eq!(sliding[0].orientation, [0.0, 0.0, 0.0, 1.0]);
        assert!((sliding[0].velocity[0] - 3.0).abs() < 1e-9);
        assert!((sliding[0].center[0] - 1.5).abs() < 1e-6);
    }

    #[test]
    fn sleep_and_wake_include_angular_state() {
        let floor = StaticBox3D::new([0.0, -0.5, 0.0], [10.0, 0.5, 10.0], 0.0, 0.8).unwrap();
        let mut bodies = [SphereBody3D::new([0.0, 0.5, 0.0], 0.5, 1.0, 0.0, 0.8).unwrap()];
        bodies[0].set_angular_velocity([0.0, 5.0, 0.0]).unwrap();
        for _ in 0..30 {
            step_spheres_3d(&mut bodies, &[floor], &[], [0.0, -9.81, 0.0], 1.0 / 60.0, 8).unwrap();
        }
        assert!(!bodies[0].sleeping);
        assert!((bodies[0].angular_velocity[1] - 5.0).abs() < 1e-12);
        assert!((bodies[0].center[1] - 0.5).abs() < 0.01);
        assert!(bodies[0].orientation[1].abs() > 0.1);
        bodies[0].set_angular_velocity([0.0, 0.01, 0.0]).unwrap();
        for _ in 0..3 {
            step_spheres_3d(&mut bodies, &[floor], &[], [0.0, -9.81, 0.0], 1.0 / 60.0, 8).unwrap();
        }
        assert!(bodies[0].sleeping);
        assert_eq!(bodies[0].angular_velocity, [0.0; 3]);
        bodies[0].sleeping = true;
        bodies[0].angular_velocity = [0.0, 5.0, 0.0];
        step_spheres_3d(&mut bodies, &[floor], &[], [0.0, -9.81, 0.0], 1.0 / 60.0, 8).unwrap();
        assert!(!bodies[0].sleeping);
        assert!((bodies[0].angular_velocity[1] - 5.0).abs() < 1e-12);
        bodies[0].sleeping = true;
        bodies[0].apply_torque([0.0, 0.0, 0.2], 0.5).unwrap();
        assert!(!bodies[0].sleeping);
    }

    #[test]
    fn invalid_angular_state_is_rejected() {
        let mut body = SphereBody3D::new([0.0; 3], 0.5, 1.0, 0.0, 0.0).unwrap();
        body.angular_velocity[0] = f64::NAN;
        assert!(!body.valid());
        let mut bodies = [body];
        assert!(step_spheres_3d(&mut bodies, &[], &[], [0.0; 3], 1.0 / 60.0, 1).is_err());
        let mut body = SphereBody3D::new([0.0; 3], 0.5, 1.0, 0.0, 0.0).unwrap();
        body.orientation = [0.0, 0.0, 0.0, 2.0];
        assert!(!body.valid());
        let mut bodies = [body];
        assert!(step_spheres_3d(&mut bodies, &[], &[], [0.0; 3], 1.0 / 60.0, 1).is_err());
        assert!(SphereBody3D::new([0.0; 3], 1e200, 1e200, 0.0, 0.0).is_err());
        assert!(SphereBody3D::new([0.0; 3], 1e-200, 1e-300, 0.0, 0.0).is_err());
    }

    #[test]
    fn frictionless_off_centre_impact_does_not_spin_a_sphere() {
        let mut spheres = [SphereBody3D::new([-3.0, 0.8, 0.0], 0.5, 1.0, 1.0, 0.0).unwrap()];
        spheres[0].velocity = [10.0, 0.0, 0.0];
        let obstacle = StaticBox3D::new([0.0; 3], [0.5; 3], 1.0, 0.0).unwrap();
        step_spheres_3d_ccd(&mut spheres, &[obstacle], &[], [0.0; 3], 0.5, 8).unwrap();
        assert_eq!(spheres[0].angular_velocity, [0.0; 3]);
        assert_eq!(spheres[0].orientation, [0.0, 0.0, 0.0, 1.0]);
        let expected = [-2.8, 9.6, 0.0];
        assert!(
            spheres[0]
                .velocity
                .iter()
                .zip(expected)
                .all(|(a, b)| (a - b).abs() < 1e-11),
            "{:?}",
            spheres[0]
        );
        let expected_center = [-1.712, 3.584, 0.0];
        assert!(
            spheres[0]
                .center
                .iter()
                .zip(expected_center)
                .all(|(a, b)| (a - b).abs() < 1e-11),
            "{:?}",
            spheres[0]
        );
    }
}
