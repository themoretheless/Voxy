//! Dynamic and static oriented-box bodies with angular dynamics.
use std::fmt;

use super::geometry::{
    Obb3, box_inertia_diagonal_3d, box_inertia_tensor_3d, box_inverse_inertia_tensor_3d,
    world_inertia_tensor_3d, world_inverse_inertia_tensor_3d,
};
use super::quat::{QUAT_IDENTITY, quat_conjugate, quat_is_unit, quat_normalize, quat_rotate};
use crate::math::{Matrix, add, cross, finite3, scale, sub};
use crate::rigid_3d::{Aabb3, Body3D, StaticBox3D};

/// Failure of an oriented 3D box operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Oriented3dError {
    /// Malformed body, static box, orientation, impulse or non-finite state.
    InvalidBody,
    /// Bad gravity, timestep, iteration count or torque duration.
    InvalidConfig,
    /// Body, static, contact or impact budget exceeded.
    Capacity,
}

impl fmt::Display for Oriented3dError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "3D oriented-box error: {self:?}")
    }
}

impl std::error::Error for Oriented3dError {}

/// Dynamic oriented box with linear and angular state and a solid-cuboid
/// inertia tensor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObbBody3D {
    pub center: [f64; 3],
    pub velocity: [f64; 3],
    pub half_extents: [f64; 3],
    /// Body-to-world unit orientation quaternion `[x, y, z, w]`.
    pub orientation: [f64; 4],
    /// World-frame angular velocity in radians per second.
    pub angular_velocity: [f64; 3],
    pub mass: f64,
    pub restitution: f64,
    pub friction: f64,
    /// Resting bodies skip integration until a wake condition is observed.
    pub sleeping: bool,
}

impl ObbBody3D {
    /// Axis-aligned constructor (identity orientation and zero angular state).
    /// # Errors
    /// Rejects non-finite geometry, nonpositive mass and out-of-range materials.
    pub fn new(
        center: [f64; 3],
        half_extents: [f64; 3],
        mass: f64,
        restitution: f64,
        friction: f64,
    ) -> Result<Self, Oriented3dError> {
        Self::new_oriented(
            center,
            half_extents,
            QUAT_IDENTITY,
            mass,
            restitution,
            friction,
        )
    }

    /// Oriented constructor. A finite non-zero `orientation` is normalized to
    /// unit length.
    /// # Errors
    /// Rejects non-finite geometry/state, invalid or zero orientation,
    /// nonpositive mass and out-of-range materials.
    pub fn new_oriented(
        center: [f64; 3],
        half_extents: [f64; 3],
        orientation: [f64; 4],
        mass: f64,
        restitution: f64,
        friction: f64,
    ) -> Result<Self, Oriented3dError> {
        let orientation = quat_normalize(orientation).ok_or(Oriented3dError::InvalidBody)?;
        let body = Self {
            center,
            velocity: [0.0; 3],
            half_extents,
            orientation,
            angular_velocity: [0.0; 3],
            mass,
            restitution,
            friction,
            sleeping: false,
        };
        if body.valid() {
            Ok(body)
        } else {
            Err(Oriented3dError::InvalidBody)
        }
    }

    /// Returns true for finite state, positive extents/mass, a unit orientation
    /// and valid materials with finite positive inertia.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.center.iter().all(|value| value.is_finite())
            && finite3(self.velocity)
            && finite3(self.angular_velocity)
            && self
                .half_extents
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
            && quat_is_unit(self.orientation)
            && self.mass.is_finite()
            && self.mass > 0.0
            && {
                let diagonal = box_inertia_diagonal_3d(self.mass, self.half_extents);
                diagonal
                    .iter()
                    .all(|value| value.is_finite() && *value > 0.0 && value.recip().is_finite())
            }
            && self.restitution.is_finite()
            && (0.0..=1.0).contains(&self.restitution)
            && self.friction.is_finite()
            && self.friction >= 0.0
    }

    /// World-space oriented box view of this body.
    #[must_use]
    pub fn obb(&self) -> Obb3 {
        Obb3::new(self.center, self.half_extents, self.orientation)
    }

    /// Axis-aligned bounds enclosing the oriented box.
    #[must_use]
    pub fn aabb(&self) -> Aabb3 {
        self.obb().aabb()
    }

    /// Largest half extent; used as the rotational rim-speed radius for sleep.
    #[must_use]
    pub fn sleep_radius(&self) -> f64 {
        self.half_extents[0]
            .max(self.half_extents[1])
            .max(self.half_extents[2])
    }

    /// Local solid-cuboid inertia tensor about the centre.
    #[must_use]
    pub fn inertia_local(&self) -> Matrix {
        box_inertia_tensor_3d(self.mass, self.half_extents)
    }

    /// Inverse local solid-cuboid inertia tensor.
    #[must_use]
    pub fn inverse_inertia_local(&self) -> Matrix {
        box_inverse_inertia_tensor_3d(self.mass, self.half_extents)
    }

    /// World-space inertia tensor `R * I_local * R^T`.
    #[must_use]
    pub fn inertia_world(&self) -> Matrix {
        world_inertia_tensor_3d(self.mass, self.half_extents, self.orientation)
    }

    /// World-space inverse inertia tensor `R * I_local^-1 * R^T`.
    #[must_use]
    pub fn inverse_inertia_world(&self) -> Matrix {
        world_inverse_inertia_tensor_3d(self.mass, self.half_extents, self.orientation)
    }

    /// Applies the world inverse inertia tensor to a world-space torque
    /// impulse: `I_world^-1 * torque` (zero for an invalid/degenerate body).
    #[must_use]
    pub fn apply_inverse_inertia(&self, torque: [f64; 3]) -> [f64; 3] {
        let local = quat_rotate(quat_conjugate(self.orientation), torque);
        let diagonal = box_inertia_diagonal_3d(self.mass, self.half_extents);
        let scaled = [
            local[0] * diagonal[0].recip(),
            local[1] * diagonal[1].recip(),
            local[2] * diagonal[2].recip(),
        ];
        quat_rotate(self.orientation, scaled)
    }

    /// World-space velocity of a point on the body: `v + omega x (point - center)`.
    #[must_use]
    pub fn point_velocity(&self, point: [f64; 3]) -> [f64; 3] {
        add(
            self.velocity,
            cross(self.angular_velocity, sub(point, self.center)),
        )
    }

    pub fn wake(&mut self) {
        self.sleeping = false;
    }

    /// Puts the body to sleep and clears its linear and angular velocity.
    pub fn sleep(&mut self) {
        self.sleeping = true;
        self.velocity = [0.0; 3];
        self.angular_velocity = [0.0; 3];
    }

    fn commit(&mut self, next: Self) -> Result<(), Oriented3dError> {
        if next.valid() {
            *self = next;
            Ok(())
        } else {
            Err(Oriented3dError::InvalidBody)
        }
    }

    /// Adds a linear impulse `[kg m/s]` through the centre of mass and wakes the
    /// body.
    /// # Errors
    /// Rejects non-finite impulses, an invalid body or overflow.
    pub fn apply_impulse(&mut self, impulse: [f64; 3]) -> Result<(), Oriented3dError> {
        if !finite3(impulse) || !self.valid() {
            return Err(Oriented3dError::InvalidBody);
        }
        let mut next = *self;
        next.velocity = add(self.velocity, scale(impulse, self.mass.recip()));
        next.sleeping = false;
        self.commit(next)
    }

    /// Adds an impulse `[kg m/s]` at world-space `point`, producing both a
    /// linear velocity change and the angular impulse `r x impulse` about the
    /// centre.
    /// # Errors
    /// Rejects non-finite impulses/points, an invalid body or overflow.
    pub fn apply_impulse_at_point(
        &mut self,
        impulse: [f64; 3],
        point: [f64; 3],
    ) -> Result<(), Oriented3dError> {
        if !finite3(impulse) || !finite3(point) || !self.valid() {
            return Err(Oriented3dError::InvalidBody);
        }
        let arm = sub(point, self.center);
        let angular_impulse = cross(arm, impulse);
        let mut next = *self;
        next.velocity = add(self.velocity, scale(impulse, self.mass.recip()));
        next.angular_velocity = add(
            self.angular_velocity,
            self.apply_inverse_inertia(angular_impulse),
        );
        next.sleeping = false;
        self.commit(next)
    }

    /// Adds a world-space angular impulse `[kg m^2/s]` about the centre
    /// (`delta omega = I_world^-1 * impulse`) and wakes the body.
    /// # Errors
    /// Rejects non-finite impulses, an invalid body or overflow.
    pub fn apply_angular_impulse(&mut self, impulse: [f64; 3]) -> Result<(), Oriented3dError> {
        if !finite3(impulse) || !self.valid() {
            return Err(Oriented3dError::InvalidBody);
        }
        let mut next = *self;
        next.angular_velocity = add(self.angular_velocity, self.apply_inverse_inertia(impulse));
        next.sleeping = false;
        self.commit(next)
    }

    /// Applies a constant world-space torque (N m) for `dt` seconds as one
    /// angular impulse (`delta omega = I_world^-1 * torque * dt`) and wakes the
    /// body. Orientation advances on the next step.
    /// # Errors
    /// Rejects non-finite torque, non-positive/non-finite `dt`, overflow or an
    /// invalid body.
    pub fn apply_torque(&mut self, torque: [f64; 3], dt: f64) -> Result<(), Oriented3dError> {
        if !finite3(torque) || !dt.is_finite() || dt <= 0.0 {
            return Err(Oriented3dError::InvalidConfig);
        }
        let impulse = scale(torque, dt);
        if !finite3(impulse) {
            return Err(Oriented3dError::InvalidConfig);
        }
        self.apply_angular_impulse(impulse)
    }

    /// Sets the world-frame angular velocity in radians per second and wakes the
    /// body.
    /// # Errors
    /// Rejects non-finite velocities and an invalid body.
    pub fn set_angular_velocity(
        &mut self,
        angular_velocity: [f64; 3],
    ) -> Result<(), Oriented3dError> {
        if !finite3(angular_velocity) {
            return Err(Oriented3dError::InvalidBody);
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
    pub fn set_orientation(&mut self, orientation: [f64; 4]) -> Result<(), Oriented3dError> {
        let orientation = quat_normalize(orientation).ok_or(Oriented3dError::InvalidBody)?;
        let mut next = *self;
        next.orientation = orientation;
        next.sleeping = false;
        self.commit(next)
    }
}

impl From<Body3D> for ObbBody3D {
    fn from(body: Body3D) -> Self {
        Self {
            center: body.center,
            velocity: body.velocity,
            half_extents: body.half_extents,
            orientation: QUAT_IDENTITY,
            angular_velocity: [0.0; 3],
            mass: body.mass,
            restitution: body.restitution,
            friction: body.friction,
            sleeping: body.sleeping,
        }
    }
}

/// Static oriented box obstacle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StaticObb3D {
    pub center: [f64; 3],
    pub half_extents: [f64; 3],
    /// Body-to-world unit orientation quaternion `[x, y, z, w]`.
    pub rotation: [f64; 4],
    pub restitution: f64,
    pub friction: f64,
}

impl StaticObb3D {
    /// Axis-aligned static box (identity rotation).
    /// # Errors
    /// Rejects non-finite geometry and out-of-range materials.
    pub fn new(
        center: [f64; 3],
        half_extents: [f64; 3],
        restitution: f64,
        friction: f64,
    ) -> Result<Self, Oriented3dError> {
        Self::new_oriented(center, half_extents, QUAT_IDENTITY, restitution, friction)
    }

    /// Oriented static box. A finite non-zero `rotation` is normalized to unit
    /// length.
    /// # Errors
    /// Rejects non-finite geometry, invalid or zero rotation and out-of-range
    /// materials.
    pub fn new_oriented(
        center: [f64; 3],
        half_extents: [f64; 3],
        rotation: [f64; 4],
        restitution: f64,
        friction: f64,
    ) -> Result<Self, Oriented3dError> {
        let rotation = quat_normalize(rotation).ok_or(Oriented3dError::InvalidBody)?;
        let value = Self {
            center,
            half_extents,
            rotation,
            restitution,
            friction,
        };
        if value.valid() {
            Ok(value)
        } else {
            Err(Oriented3dError::InvalidBody)
        }
    }

    /// Returns true for finite geometry, a unit rotation and valid materials.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.center.iter().all(|value| value.is_finite())
            && self
                .half_extents
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
            && quat_is_unit(self.rotation)
            && self.restitution.is_finite()
            && (0.0..=1.0).contains(&self.restitution)
            && self.friction.is_finite()
            && self.friction >= 0.0
    }

    /// World-space oriented box view of this static obstacle.
    #[must_use]
    pub fn obb(&self) -> Obb3 {
        Obb3::new(self.center, self.half_extents, self.rotation)
    }

    /// Axis-aligned bounds enclosing the oriented static box.
    #[must_use]
    pub fn aabb(&self) -> Aabb3 {
        self.obb().aabb()
    }

    /// Axis-aligned compatibility: converts a legacy [`StaticBox3D`] to an
    /// identity-rotation static OBB.
    #[must_use]
    pub fn from_box3d(box_value: StaticBox3D) -> Self {
        Self {
            center: box_value.center,
            half_extents: box_value.half_extents,
            rotation: QUAT_IDENTITY,
            restitution: box_value.restitution,
            friction: box_value.friction,
        }
    }
}

impl From<StaticBox3D> for StaticObb3D {
    fn from(box_value: StaticBox3D) -> Self {
        Self::from_box3d(box_value)
    }
}
