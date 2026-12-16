//! Dynamic oriented capsule body: state, solid-capsule inertia, impulses,
//! torques, point velocity and wake helpers.
use super::primitive::{
    CapsuleInertia3, OrientedCapsule3, OrientedCapsule3dError, capsule_inertia_3d,
};
use super::{
    add3, cross3, dot3, finite3, is_unit_quaternion, norm3, normalize_quaternion, normalize3,
    quaternion_axis, quaternion_from_y_axis, scale3, sub3,
};

/// Dynamic oriented capsule rigid body with full 3D angular state.
///
/// `center`, `velocity` and `angular_velocity` are world-space; `axis` is the
/// world-space unit symmetry axis (the body-local Y axis); `orientation` is the
/// body-to-world unit quaternion `[x, y, z, w]` whose rotated local `+Y` equals
/// `axis`. `half_segment == 0` makes the shape a sphere.
///
/// The solver treats `axis` as the current geometric axis (so directly setting
/// `axis` to another unit vector is supported; an inconsistent `orientation` is
/// resynchronised at the start of the next step). Both
/// [`super::step_oriented_capsules_3d`] and the oriented scene step in
/// `crate::oriented_3d` (`step_oriented_scene_with_capsules_3d`) follow this
/// precedence: a stale `orientation` whose rotated local `+Y` differs from
/// `axis` by more than `1e-6` is replaced by the shortest-arc quaternion from
/// `+Y` to `axis` before the step, and both fields are republished. Mutating
/// `orientation` alone without updating `axis` is therefore ignored beyond that
/// tolerance. Prefer [`Self::set_axis`], [`Self::set_orientation`], the impulse
/// methods and [`Self::sync_orientation_from_axis`], which keep both fields in
/// sync and wake the body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrientedCapsuleBody3D {
    pub center: [f64; 3],
    pub velocity: [f64; 3],
    pub axis: [f64; 3],
    pub half_segment: f64,
    pub radius: f64,
    pub orientation: [f64; 4],
    pub angular_velocity: [f64; 3],
    pub mass: f64,
    pub restitution: f64,
    pub friction: f64,
    pub sleeping: bool,
}

impl OrientedCapsuleBody3D {
    /// Builds a capsule body with the given centre, symmetry axis and
    /// materials. The axis is normalized and `orientation` is derived from it
    /// by the deterministic shortest arc; initial velocities are zero.
    ///
    /// # Errors
    /// Rejects nonfinite geometry, a zero/nonfinite axis, nonpositive mass or
    /// radius, negative half segment and out-of-range materials.
    pub fn new(
        center: [f64; 3],
        axis: [f64; 3],
        half_segment: f64,
        radius: f64,
        mass: f64,
        restitution: f64,
        friction: f64,
    ) -> Result<Self, OrientedCapsule3dError> {
        let axis = normalize3(axis).ok_or(OrientedCapsule3dError::InvalidBody)?;
        let orientation = quaternion_from_y_axis(axis);
        let body = Self {
            center,
            velocity: [0.0; 3],
            axis,
            half_segment,
            radius,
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
            Err(OrientedCapsule3dError::InvalidBody)
        }
    }

    /// Builds a capsule body from an explicit orientation quaternion
    /// `[x, y, z, w]`; the stored axis is the rotated body-local `+Y`.
    ///
    /// # Errors
    /// Same validation as [`Self::new`], plus a zero/nonfinite quaternion.
    pub fn new_with_orientation(
        center: [f64; 3],
        orientation: [f64; 4],
        half_segment: f64,
        radius: f64,
        mass: f64,
        restitution: f64,
        friction: f64,
    ) -> Result<Self, OrientedCapsule3dError> {
        let orientation =
            normalize_quaternion(orientation).ok_or(OrientedCapsule3dError::InvalidBody)?;
        let axis = quaternion_axis(orientation);
        let body = Self {
            center,
            velocity: [0.0; 3],
            axis,
            half_segment,
            radius,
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
            Err(OrientedCapsule3dError::InvalidBody)
        }
    }

    /// True when all state is finite and physically valid: unit axis, unit
    /// quaternion, positive mass/radius, nonnegative half segment and valid
    /// materials.
    #[must_use]
    pub fn valid(&self) -> bool {
        finite3(self.center)
            && finite3(self.velocity)
            && finite3(self.angular_velocity)
            && finite3(self.axis)
            && (norm3(self.axis) - 1.0).abs() <= super::AXIS_UNIT_TOLERANCE
            && self.half_segment.is_finite()
            && self.half_segment >= 0.0
            && self.radius.is_finite()
            && self.radius > 0.0
            && is_unit_quaternion(self.orientation)
            && self.mass.is_finite()
            && self.mass > 0.0
            && self.restitution.is_finite()
            && (0.0..=1.0).contains(&self.restitution)
            && self.friction.is_finite()
            && self.friction >= 0.0
    }

    /// Normalizes the authoritative unit `axis` and resynchronises a stale
    /// `orientation` from it when the rotated local `+Y` of `orientation`
    /// differs from `axis` by more than `1e-6`, matching the solver prepare
    /// step. Returns `false` and leaves the body unchanged when `axis` is not a
    /// finite unit vector within [`super::AXIS_UNIT_TOLERANCE`].
    ///
    /// Call this after direct field writes (for example `body.axis = new_axis`)
    /// to keep `orientation` consistent before checkpointing or querying; the
    /// capsule solvers apply the same rule themselves at the next step.
    #[must_use]
    pub fn sync_orientation_from_axis(&mut self) -> bool {
        let Some(axis) = normalize3(self.axis) else {
            return false;
        };
        if (norm3(axis) - 1.0).abs() > super::AXIS_UNIT_TOLERANCE {
            return false;
        }
        self.axis = axis;
        let derived_axis = quaternion_axis(self.orientation);
        if norm3(sub3(derived_axis, axis)) > 1e-6 {
            self.orientation = quaternion_from_y_axis(axis);
        }
        true
    }

    /// Wakes the body.
    pub fn wake(&mut self) {
        self.sleeping = false;
    }

    /// Geometry view at the current pose.
    #[must_use]
    pub fn capsule(&self) -> OrientedCapsule3 {
        OrientedCapsule3 {
            center: self.center,
            axis: self.axis,
            half_segment: self.half_segment,
            radius: self.radius,
        }
    }

    /// Core segment endpoints in world space.
    #[must_use]
    pub fn endpoints(&self) -> ([f64; 3], [f64; 3]) {
        self.capsule().endpoints()
    }

    /// Solid-capsule inertia about the centre.
    #[must_use]
    pub fn inertia(&self) -> CapsuleInertia3 {
        capsule_inertia_3d(self.mass, self.half_segment, self.radius)
    }

    /// Inverse solid-capsule inertia components.
    #[must_use]
    pub fn inverse_inertia(&self) -> CapsuleInertia3 {
        let inertia = self.inertia();
        CapsuleInertia3 {
            axial: inertia.axial.recip(),
            perpendicular: inertia.perpendicular.recip(),
        }
    }

    /// World inertia tensor `I = I_perp*(Id - a a^T) + I_axial*a a^T`.
    #[must_use]
    pub fn inertia_tensor(&self) -> [[f64; 3]; 3] {
        self.inertia().tensor(self.axis)
    }

    /// World inverse inertia tensor.
    #[must_use]
    pub fn inverse_inertia_tensor(&self) -> [[f64; 3]; 3] {
        self.inverse_inertia().tensor(self.axis)
    }

    /// Applies the world inverse inertia tensor to a world vector.
    #[must_use]
    pub fn inverse_inertia_apply(&self, vector: [f64; 3]) -> [f64; 3] {
        self.inertia().apply_inverse(self.axis, vector)
    }

    /// World angular momentum `I * angular_velocity`.
    #[must_use]
    pub fn angular_momentum(&self) -> [f64; 3] {
        let inertia = self.inertia();
        let parallel = dot3(self.axis, self.angular_velocity);
        add3(
            scale3(self.angular_velocity, inertia.perpendicular),
            scale3(
                self.axis,
                (inertia.axial - inertia.perpendicular) * parallel,
            ),
        )
    }

    /// Velocity of a world-space point rigidly attached to the body.
    #[must_use]
    pub fn point_velocity(&self, point: [f64; 3]) -> [f64; 3] {
        let arm = sub3(point, self.center);
        add3(self.velocity, cross3(self.angular_velocity, arm))
    }

    /// Bounding radius used for sleeping rim speed and sweep bounds.
    #[must_use]
    pub fn sleep_radius(&self) -> f64 {
        self.half_segment + self.radius
    }

    /// Linear speed or rotational rim speed, used for sleeping.
    #[must_use]
    pub fn sleep_speed(&self) -> f64 {
        norm3(self.velocity).max(self.sleep_radius() * norm3(self.angular_velocity))
    }

    fn check_target(&self, target: &Self) -> Result<(), OrientedCapsule3dError> {
        if target.valid() {
            Ok(())
        } else {
            Err(OrientedCapsule3dError::InvalidBody)
        }
    }

    /// Adds a world-space torque for `dt` seconds (`delta omega = I^-1 *
    /// torque * dt`) and wakes the body.
    ///
    /// # Errors
    /// Rejects nonfinite vectors, nonpositive `dt` or an unrepresentable
    /// angular velocity; the body is unchanged on error.
    pub fn apply_torque(
        &mut self,
        torque: [f64; 3],
        dt: f64,
    ) -> Result<(), OrientedCapsule3dError> {
        if !finite3(torque) || !dt.is_finite() || dt <= 0.0 {
            return Err(OrientedCapsule3dError::InvalidBody);
        }
        let mut next = *self;
        let delta = scale3(next.inverse_inertia_apply(torque), dt);
        next.angular_velocity = add3(next.angular_velocity, delta);
        next.sleeping = false;
        self.check_target(&next)?;
        *self = next;
        Ok(())
    }

    /// Adds a world-space angular impulse about the centre (`delta omega =
    /// I^-1 * impulse`) and wakes the body.
    ///
    /// # Errors
    /// Rejects nonfinite vectors or an unrepresentable angular velocity; the
    /// body is unchanged on error.
    pub fn apply_angular_impulse(
        &mut self,
        impulse: [f64; 3],
    ) -> Result<(), OrientedCapsule3dError> {
        if !finite3(impulse) {
            return Err(OrientedCapsule3dError::InvalidBody);
        }
        let mut next = *self;
        let delta = next.inverse_inertia_apply(impulse);
        next.angular_velocity = add3(next.angular_velocity, delta);
        next.sleeping = false;
        self.check_target(&next)?;
        *self = next;
        Ok(())
    }

    /// Adds a world-space linear impulse through the centre and wakes the body.
    ///
    /// # Errors
    /// Rejects nonfinite impulses or an unrepresentable velocity; the body is
    /// unchanged on error.
    pub fn apply_impulse(&mut self, impulse: [f64; 3]) -> Result<(), OrientedCapsule3dError> {
        if !finite3(impulse) {
            return Err(OrientedCapsule3dError::InvalidBody);
        }
        let mut next = *self;
        next.velocity = add3(next.velocity, scale3(impulse, next.mass.recip()));
        next.sleeping = false;
        self.check_target(&next)?;
        *self = next;
        Ok(())
    }

    /// Adds a world-space impulse at a world-space point, producing both linear
    /// and angular velocity (`delta omega = I^-1 * ((point - center) x
    /// impulse)`), and wakes the body.
    ///
    /// # Errors
    /// Rejects nonfinite vectors or unrepresentable velocity/angular velocity;
    /// the body is unchanged on error.
    pub fn apply_impulse_at_point(
        &mut self,
        impulse: [f64; 3],
        point: [f64; 3],
    ) -> Result<(), OrientedCapsule3dError> {
        if !finite3(impulse) || !finite3(point) {
            return Err(OrientedCapsule3dError::InvalidBody);
        }
        let mut next = *self;
        let arm = sub3(point, next.center);
        let angular = cross3(arm, impulse);
        let delta = next.inverse_inertia_apply(angular);
        next.velocity = add3(next.velocity, scale3(impulse, next.mass.recip()));
        next.angular_velocity = add3(next.angular_velocity, delta);
        next.sleeping = false;
        self.check_target(&next)?;
        *self = next;
        Ok(())
    }

    /// Sets the world-frame angular velocity and wakes the body.
    ///
    /// # Errors
    /// Rejects nonfinite input.
    pub fn set_angular_velocity(
        &mut self,
        angular_velocity: [f64; 3],
    ) -> Result<(), OrientedCapsule3dError> {
        if !finite3(angular_velocity) {
            return Err(OrientedCapsule3dError::InvalidBody);
        }
        self.angular_velocity = angular_velocity;
        self.sleeping = false;
        Ok(())
    }

    /// Sets the world-frame linear velocity and wakes the body.
    ///
    /// # Errors
    /// Rejects nonfinite input.
    pub fn set_velocity(&mut self, velocity: [f64; 3]) -> Result<(), OrientedCapsule3dError> {
        if !finite3(velocity) {
            return Err(OrientedCapsule3dError::InvalidBody);
        }
        self.velocity = velocity;
        self.sleeping = false;
        Ok(())
    }

    /// Sets the symmetry axis and updates the orientation by the deterministic
    /// shortest arc; wakes the body.
    ///
    /// # Errors
    /// Rejects a zero/nonfinite axis.
    pub fn set_axis(&mut self, axis: [f64; 3]) -> Result<(), OrientedCapsule3dError> {
        let axis = normalize3(axis).ok_or(OrientedCapsule3dError::InvalidBody)?;
        self.axis = axis;
        self.orientation = quaternion_from_y_axis(axis);
        self.sleeping = false;
        Ok(())
    }

    /// Sets the orientation from a finite non-zero quaternion, derives the
    /// symmetry axis from it and wakes the body.
    ///
    /// # Errors
    /// Rejects a zero/nonfinite quaternion.
    pub fn set_orientation(&mut self, orientation: [f64; 4]) -> Result<(), OrientedCapsule3dError> {
        let orientation =
            normalize_quaternion(orientation).ok_or(OrientedCapsule3dError::InvalidBody)?;
        self.axis = quaternion_axis(orientation);
        self.orientation = orientation;
        self.sleeping = false;
        Ok(())
    }
}
