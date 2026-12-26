//! Dynamic and static oriented composite bodies with full 3D angular state.
use super::part::{CompositePart, CompositeShape, CompositeWorldShape, mat3_apply, rotate_tensor};
use super::{OrientedComposite3dError, sleep_speed_3d};
use crate::math::{Matrix, add, cross, finite3, norm, scale, sub};
use crate::oriented_3d::{
    advance_orientation, quat_conjugate, quat_is_unit, quat_normalize, quat_rotate,
};
use crate::rigid_3d::Aabb3;

/// Dynamic oriented composite body with linear and angular state.
///
/// `center` is the world position of the body-frame origin and `orientation` is
/// the unit body-to-world quaternion `[x, y, z, w]`. `velocity` is the
/// world-space velocity of the centre of mass and `angular_velocity` is the
/// world-frame angular velocity about the centre of mass (radians per second).
#[derive(Clone, Debug, PartialEq)]
pub struct OrientedCompositeBody3D {
    pub shape: CompositeShape,
    pub center: [f64; 3],
    pub orientation: [f64; 4],
    pub velocity: [f64; 3],
    pub angular_velocity: [f64; 3],
    /// Resting bodies skip integration until a wake condition is observed.
    pub sleeping: bool,
}

impl OrientedCompositeBody3D {
    /// Builds a dynamic composite body at `center` with orientation
    /// `orientation` (normalized to unit length) and zero velocity.
    ///
    /// # Errors
    /// Rejects an invalid shape, non-positive total mass, degenerate inertia,
    /// non-finite centre or non-finite/zero orientation.
    pub fn new(
        shape: CompositeShape,
        center: [f64; 3],
        orientation: [f64; 4],
    ) -> Result<Self, OrientedComposite3dError> {
        let orientation =
            quat_normalize(orientation).ok_or(OrientedComposite3dError::InvalidBody)?;
        let body = Self {
            shape,
            center,
            orientation,
            velocity: [0.0; 3],
            angular_velocity: [0.0; 3],
            sleeping: false,
        };
        if body.valid() {
            Ok(body)
        } else {
            Err(OrientedComposite3dError::InvalidBody)
        }
    }

    /// Builds a dynamic composite body from a validated part list.
    ///
    /// # Errors
    /// Same validation as [`OrientedCompositeBody3D::new`] plus part-list
    /// validation.
    pub fn from_parts(
        parts: Vec<CompositePart>,
        center: [f64; 3],
        orientation: [f64; 4],
    ) -> Result<Self, OrientedComposite3dError> {
        Self::new(CompositeShape::new(parts)?, center, orientation)
    }

    /// Returns true for finite state, a valid dynamic shape, unit orientation,
    /// finite centre of mass and finite positive sleep radius.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.shape.valid()
            && finite3(self.center)
            && finite3(self.velocity)
            && finite3(self.angular_velocity)
            && quat_is_unit(self.orientation)
            && finite3(self.center_of_mass_world())
            && self.sleep_radius().is_finite()
            && self.sleep_radius() > 0.0
            && self
                .shape
                .inverse_inertia_local()
                .is_some_and(|inverse| inverse.iter().flatten().all(|value| value.is_finite()))
    }

    /// Total mass (sum of part masses).
    #[must_use]
    pub fn mass(&self) -> f64 {
        self.shape.total_mass()
    }

    /// Centre of mass in the body frame.
    #[must_use]
    pub fn center_of_mass_local(&self) -> [f64; 3] {
        self.shape.center_of_mass_local()
    }

    /// Centre of mass in world space: `center + R * com_local`.
    #[must_use]
    pub fn center_of_mass_world(&self) -> [f64; 3] {
        add(
            self.center,
            quat_rotate(self.orientation, self.center_of_mass_local()),
        )
    }

    /// Inertia tensor about the centre of mass in the body frame.
    #[must_use]
    pub fn inertia_local(&self) -> Matrix {
        self.shape.inertia_local_about_com()
    }

    /// Inertia tensor about the body-frame origin in the body frame.
    #[must_use]
    pub fn inertia_local_about_origin(&self) -> Matrix {
        self.shape.inertia_local_about_origin()
    }

    /// Inverse inertia tensor about the centre of mass in the body frame.
    #[must_use]
    pub fn inverse_inertia_local(&self) -> Matrix {
        self.shape.inverse_inertia_local().unwrap_or([[0.0; 3]; 3])
    }

    /// World-space inertia tensor about the centre of mass: `R I_local R^T`.
    #[must_use]
    pub fn inertia_world(&self) -> Matrix {
        rotate_tensor(self.orientation, self.inertia_local())
    }

    /// World-space inverse inertia tensor about the centre of mass:
    /// `R I_local^-1 R^T`.
    #[must_use]
    pub fn inverse_inertia_world(&self) -> Matrix {
        rotate_tensor(self.orientation, self.inverse_inertia_local())
    }

    /// Applies the world inverse inertia tensor to a world torque impulse.
    #[must_use]
    pub fn apply_inverse_inertia(&self, torque: [f64; 3]) -> [f64; 3] {
        let local = quat_rotate(quat_conjugate(self.orientation), torque);
        let scaled = mat3_apply(self.inverse_inertia_local(), local);
        quat_rotate(self.orientation, scaled)
    }

    /// World-space angular momentum `I_world * angular_velocity` about the
    /// centre of mass.
    #[must_use]
    pub fn angular_momentum(&self) -> [f64; 3] {
        mat3_apply(self.inertia_world(), self.angular_velocity)
    }

    /// World-space velocity of a point on the body:
    /// `v_com + omega x (point - com_world)`.
    #[must_use]
    pub fn point_velocity(&self, point: [f64; 3]) -> [f64; 3] {
        add(
            self.velocity,
            cross(
                self.angular_velocity,
                sub(point, self.center_of_mass_world()),
            ),
        )
    }

    /// Bounding radius about the centre of mass used for sleeping rim speed.
    #[must_use]
    pub fn sleep_radius(&self) -> f64 {
        self.shape.bounding_radius_about_com()
    }

    /// Linear speed or rotational rim speed.
    #[must_use]
    pub fn sleep_speed(&self) -> f64 {
        sleep_speed_3d(self.velocity, self.angular_velocity, self.sleep_radius())
    }

    /// Axis-aligned bounds enclosing every world part.
    #[must_use]
    pub fn aabb(&self) -> Aabb3 {
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for part in self.world_parts() {
            let aabb = part.aabb();
            for axis in 0..3 {
                min[axis] = min[axis].min(aabb.center[axis] - aabb.half_extents[axis]);
                max[axis] = max[axis].max(aabb.center[axis] + aabb.half_extents[axis]);
            }
        }
        if min[0] > max[0] {
            return Aabb3 {
                center: self.center,
                half_extents: [0.0; 3],
            };
        }
        Aabb3 {
            center: std::array::from_fn(|axis| 0.5 * (min[axis] + max[axis])),
            half_extents: std::array::from_fn(|axis| 0.5 * (max[axis] - min[axis])),
        }
    }

    /// Number of parts.
    #[must_use]
    pub fn world_part_count(&self) -> usize {
        self.shape.part_count()
    }

    /// World shape of one part at the current body pose.
    #[must_use]
    pub fn world_part(&self, index: usize) -> Option<CompositeWorldShape> {
        self.shape.world_part(index, self.center, self.orientation)
    }

    /// All world part shapes at the current body pose, in part order.
    #[must_use]
    pub fn world_parts(&self) -> Vec<CompositeWorldShape> {
        self.shape.world_parts(self.center, self.orientation)
    }

    /// Puts the body to sleep and clears its linear and angular velocity.
    pub fn sleep(&mut self) {
        self.sleeping = true;
        self.velocity = [0.0; 3];
        self.angular_velocity = [0.0; 3];
    }

    /// Wakes the body (keeps its velocities).
    pub fn wake(&mut self) {
        self.sleeping = false;
    }

    fn commit(&mut self, next: Self) -> Result<(), OrientedComposite3dError> {
        if next.valid() {
            *self = next;
            Ok(())
        } else {
            Err(OrientedComposite3dError::InvalidBody)
        }
    }

    /// Adds a linear impulse `[kg m/s]` through the centre of mass and wakes
    /// the body.
    ///
    /// # Errors
    /// Rejects non-finite impulses, an invalid body or overflow.
    pub fn apply_impulse(&mut self, impulse: [f64; 3]) -> Result<(), OrientedComposite3dError> {
        if !finite3(impulse) || !self.valid() {
            return Err(OrientedComposite3dError::InvalidBody);
        }
        let mut next = self.clone();
        next.velocity = add(self.velocity, scale(impulse, self.mass().recip()));
        next.sleeping = false;
        self.commit(next)
    }

    /// Adds an impulse `[kg m/s]` at world-space `point`, producing both a
    /// linear velocity change and the angular impulse `r x impulse` about the
    /// centre of mass.
    ///
    /// # Errors
    /// Rejects non-finite impulses/points, an invalid body or overflow.
    pub fn apply_impulse_at_point(
        &mut self,
        impulse: [f64; 3],
        point: [f64; 3],
    ) -> Result<(), OrientedComposite3dError> {
        if !finite3(impulse) || !finite3(point) || !self.valid() {
            return Err(OrientedComposite3dError::InvalidBody);
        }
        let arm = sub(point, self.center_of_mass_world());
        let angular_impulse = cross(arm, impulse);
        let mut next = self.clone();
        next.velocity = add(self.velocity, scale(impulse, self.mass().recip()));
        next.angular_velocity = add(
            self.angular_velocity,
            self.apply_inverse_inertia(angular_impulse),
        );
        next.sleeping = false;
        self.commit(next)
    }

    /// Adds a world-space angular impulse `[kg m^2/s]` about the centre of
    /// mass (`delta omega = I_world^-1 * impulse`) and wakes the body.
    ///
    /// # Errors
    /// Rejects non-finite impulses, an invalid body or overflow.
    pub fn apply_angular_impulse(
        &mut self,
        impulse: [f64; 3],
    ) -> Result<(), OrientedComposite3dError> {
        if !finite3(impulse) || !self.valid() {
            return Err(OrientedComposite3dError::InvalidBody);
        }
        let mut next = self.clone();
        next.angular_velocity = add(self.angular_velocity, self.apply_inverse_inertia(impulse));
        next.sleeping = false;
        self.commit(next)
    }

    /// Applies a constant world-space torque (N m) for `dt` seconds as one
    /// angular impulse (`delta omega = I_world^-1 * torque * dt`) and wakes the
    /// body. Orientation advances on the next step.
    ///
    /// # Errors
    /// Rejects non-finite torque, non-positive/non-finite `dt`, overflow or an
    /// invalid body.
    pub fn apply_torque(
        &mut self,
        torque: [f64; 3],
        dt: f64,
    ) -> Result<(), OrientedComposite3dError> {
        if !finite3(torque) || !dt.is_finite() || dt <= 0.0 {
            return Err(OrientedComposite3dError::InvalidConfig);
        }
        let impulse = scale(torque, dt);
        if !finite3(impulse) {
            return Err(OrientedComposite3dError::InvalidConfig);
        }
        self.apply_angular_impulse(impulse)
    }

    /// Sets the world-frame centre-of-mass velocity and wakes the body.
    ///
    /// # Errors
    /// Rejects non-finite velocities and an invalid body.
    pub fn set_velocity(&mut self, velocity: [f64; 3]) -> Result<(), OrientedComposite3dError> {
        if !finite3(velocity) || !self.valid() {
            return Err(OrientedComposite3dError::InvalidBody);
        }
        let mut next = self.clone();
        next.velocity = velocity;
        next.sleeping = false;
        self.commit(next)
    }

    /// Sets the world-frame angular velocity in radians per second and wakes
    /// the body.
    ///
    /// # Errors
    /// Rejects non-finite velocities and an invalid body.
    pub fn set_angular_velocity(
        &mut self,
        angular_velocity: [f64; 3],
    ) -> Result<(), OrientedComposite3dError> {
        if !finite3(angular_velocity) || !self.valid() {
            return Err(OrientedComposite3dError::InvalidBody);
        }
        let mut next = self.clone();
        next.angular_velocity = angular_velocity;
        next.sleeping = false;
        self.commit(next)
    }

    /// Sets the body orientation from a finite non-zero quaternion
    /// `[x, y, z, w]`, normalizes it to unit length and wakes the body.
    ///
    /// # Errors
    /// Rejects non-finite or zero quaternions and an invalid body.
    pub fn set_orientation(
        &mut self,
        orientation: [f64; 4],
    ) -> Result<(), OrientedComposite3dError> {
        let orientation =
            quat_normalize(orientation).ok_or(OrientedComposite3dError::InvalidBody)?;
        let mut next = self.clone();
        next.orientation = orientation;
        next.sleeping = false;
        self.commit(next)
    }

    /// Advances the orientation by `angular_velocity * dt` using the exact
    /// rotation exponential (used by the solver and convenient for tests).
    ///
    /// # Errors
    /// Rejects non-finite motion or overflow.
    pub fn advance_orientation(&mut self, dt: f64) -> Result<(), OrientedComposite3dError> {
        if !dt.is_finite() || !self.valid() {
            return Err(OrientedComposite3dError::InvalidBody);
        }
        let mut next = self.clone();
        next.orientation = advance_orientation(self.orientation, self.angular_velocity, dt)
            .ok_or(OrientedComposite3dError::InvalidBody)?;
        next.sleeping = false;
        self.commit(next)
    }
}

/// Static oriented composite obstacle. Masses are ignored for contacts and
/// never move; the shape still has to pass geometry validation.
#[derive(Clone, Debug, PartialEq)]
pub struct StaticOrientedComposite3D {
    pub shape: CompositeShape,
    pub center: [f64; 3],
    pub orientation: [f64; 4],
}

impl StaticOrientedComposite3D {
    /// Builds a static composite at `center` with orientation `orientation`
    /// (normalized to unit length).
    ///
    /// # Errors
    /// Rejects an invalid shape, non-finite centre or non-finite/zero
    /// orientation.
    pub fn new(
        shape: CompositeShape,
        center: [f64; 3],
        orientation: [f64; 4],
    ) -> Result<Self, OrientedComposite3dError> {
        let orientation =
            quat_normalize(orientation).ok_or(OrientedComposite3dError::InvalidBody)?;
        let value = Self {
            shape,
            center,
            orientation,
        };
        if value.valid() {
            Ok(value)
        } else {
            Err(OrientedComposite3dError::InvalidBody)
        }
    }

    /// Builds a static composite from a part list.
    ///
    /// # Errors
    /// Same validation as [`StaticOrientedComposite3D::new`] plus part-list
    /// validation.
    pub fn from_parts(
        parts: Vec<CompositePart>,
        center: [f64; 3],
        orientation: [f64; 4],
    ) -> Result<Self, OrientedComposite3dError> {
        Self::new(CompositeShape::new(parts)?, center, orientation)
    }

    /// Returns true for a valid geometry list, finite centre and unit
    /// orientation.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.shape.geometry_valid() && finite3(self.center) && quat_is_unit(self.orientation)
    }

    /// Axis-aligned bounds enclosing every world part.
    #[must_use]
    pub fn aabb(&self) -> Aabb3 {
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for part in self.world_parts() {
            let aabb = part.aabb();
            for axis in 0..3 {
                min[axis] = min[axis].min(aabb.center[axis] - aabb.half_extents[axis]);
                max[axis] = max[axis].max(aabb.center[axis] + aabb.half_extents[axis]);
            }
        }
        if min[0] > max[0] {
            return Aabb3 {
                center: self.center,
                half_extents: [0.0; 3],
            };
        }
        Aabb3 {
            center: std::array::from_fn(|axis| 0.5 * (min[axis] + max[axis])),
            half_extents: std::array::from_fn(|axis| 0.5 * (max[axis] - min[axis])),
        }
    }

    /// Number of parts.
    #[must_use]
    pub fn world_part_count(&self) -> usize {
        self.shape.part_count()
    }

    /// World shape of one part.
    #[must_use]
    pub fn world_part(&self, index: usize) -> Option<CompositeWorldShape> {
        self.shape.world_part(index, self.center, self.orientation)
    }

    /// All world part shapes, in part order.
    #[must_use]
    pub fn world_parts(&self) -> Vec<CompositeWorldShape> {
        self.shape.world_parts(self.center, self.orientation)
    }

    /// Largest distance from the static origin to any part surface, used by
    /// broad-phase culling.
    #[must_use]
    pub(crate) fn bounding_radius(&self) -> f64 {
        self.shape.parts.iter().fold(0.0_f64, |best, part| {
            best.max(norm(part.local_offset) + part.shape.bounding_radius())
        })
    }
}
