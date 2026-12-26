//! Principal-axis rigid rotation, quaternion utilities and torque laws.
//!
//! A domain-neutral boundary for rigid bodies, contacts, fluid-rigid coupling
//! and the astrophysics models; `physics::astrophysics::spin` re-exports it.

/// Failure of a rotation, orbit or astrophysics computation. Defined here so
/// the rotation layer does not depend on astrophysics; `astrophysics::Error`
/// is this type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidInput,
    DegenerateOrbit,
    NumericalOverflow,
    NoConvergence,
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidInput => f.write_str("invalid rotation or orbit input"),
            Self::DegenerateOrbit => f.write_str("degenerate orbit"),
            Self::NumericalOverflow => f.write_str("numerical overflow in rotation or orbit"),
            Self::NoConvergence => f.write_str("rotation or orbit solver did not converge"),
        }
    }
}

impl std::error::Error for Error {}

/// Aggregate affine forces on multiple points of one body. Three world-force
/// columns encode sum_j (R e_j) cross column_j, without an arbitrary point cap.
/// This descriptor does not prepare motion or solve contacts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaterialForceMoment {
    pub force: [f64; 3],
    pub force_rate: [f64; 3],
    pub columns: [[f64; 3]; 3],
    pub rate_columns: [[f64; 3]; 3],
}
pub(crate) use crate::math::cross;
type Vector = [f64; 3];
fn multiply(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let c = cross([a[0], a[1], a[2]], [b[0], b[1], b[2]]);
    [
        a[3] * b[0] + b[3] * a[0] + c[0],
        a[3] * b[1] + b[3] * a[1] + c[1],
        a[3] * b[2] + b[3] * a[2] + c[2],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}
pub(crate) fn rotate(q: [f64; 4], v: Vector) -> Vector {
    let axis = [q[0], q[1], q[2]];
    let first = cross(axis, v);
    let second = cross(axis, first);
    std::array::from_fn(|k| v[k] + 2.0 * (q[3] * first[k] + second[k]))
}
// Checkpoints retain every bit of angular momentum and orientation. Use
// the same sequence of scaled norms on each host, including subnormal and
// large inputs where squaring the vector directly would lose information.
fn norm([x, y, z]: Vector) -> f64 {
    libm::hypot(libm::hypot(x, y), z)
}

fn quaternion_norm([x, y, z, w]: [f64; 4]) -> f64 {
    libm::hypot(norm([x, y, z]), w)
}

pub(crate) fn advance(q: [f64; 4], omega: Vector, dt: f64) -> Result<[f64; 4], Error> {
    let speed = norm(omega);
    if !speed.is_finite() {
        return Err(Error::NumericalOverflow);
    }
    if speed == 0.0 {
        return Ok(q);
    }
    let (sin, cos) = libm::sincos(speed * dt * 0.5);
    let next = multiply(
        [
            omega[0] / speed * sin,
            omega[1] / speed * sin,
            omega[2] / speed * sin,
            cos,
        ],
        q,
    );
    let norm = quaternion_norm(next);
    if !norm.is_finite() || norm == 0.0 {
        return Err(Error::NumericalOverflow);
    }
    Ok(next.map(|v| v / norm))
}
/// Zeroth and first time moments of a rotating arm on one constant-axis arc.
pub(crate) fn rotating_arm_integrals(
    arm: [f64; 3],
    omega: [f64; 3],
    dt: f64,
) -> Result<([f64; 3], [f64; 3]), Error> {
    let speed = norm(omega);
    if speed == 0. {
        return Ok((arm.map(|r| r * dt), arm.map(|r| (r * (dt * 0.5)) * dt)));
    }
    let x = speed * dt;
    if !x.is_finite() {
        return Err(Error::NumericalOverflow);
    }
    let (c0, s0, c1, s1) = if x.abs() < 1e-3 {
        let z = x * x;
        (
            1. + z * (-1. / 6. + z * (1. / 120. - z / 5040.)),
            x * (0.5 + z * (-1. / 24. + z * (1. / 720. - z / 40320.))),
            0.5 + z * (-1. / 8. + z * (1. / 144. - z / 5760.)),
            x * (1. / 3. + z * (-1. / 30. + z * (1. / 840. - z / 45360.))),
        )
    } else {
        let (sin, cos) = libm::sincos(x);
        let sine_half = libm::sin(x * 0.5);
        let half = sine_half / (x * 0.5);
        (
            sin / x,
            2. * sine_half.powi(2) / x,
            sin / x - 0.5 * half * half,
            (sin / x - cos) / x,
        )
    };
    let axis = omega.map(|w| w / speed);
    let projection: f64 = (0..3).map(|k| axis[k] * arm[k]).sum();
    let parallel = axis.map(|n| n * projection);
    let tangent = cross(axis, arm);
    let zero =
        std::array::from_fn(|k| dt * (parallel[k] + (arm[k] - parallel[k]) * c0 + tangent[k] * s0));
    let first = std::array::from_fn(|k| {
        dt * (dt * (parallel[k] * 0.5 + (arm[k] - parallel[k]) * c1 + tangent[k] * s1))
    });
    Ok((zero, first))
}

/// An affine force on an arm rotating with a prescribed world angular velocity.
/// The arm and force are rebased to the beginning of the owning arc.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RotatingArmForce {
    pub arm: Vector,
    pub omega: Vector,
    pub force: Vector,
    pub rate: Vector,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RotatingMaterialMoment {
    pub moment: MaterialForceMoment,
    pub orientation: [f64; 4],
    pub omega: Vector,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ArcTorque {
    pub polynomial: TorquePolynomial,
    pub rotating: Option<RotatingArmForce>,
    pub material: Option<RotatingMaterialMoment>,
}
impl ArcTorque {
    pub fn polynomial(law: TorquePolynomial) -> Self {
        Self {
            polynomial: law,
            rotating: None,
            material: None,
        }
    }
    pub fn validate(self) -> Result<(), Error> {
        self.polynomial.validate()?;
        if self.rotating.is_some_and(|r| {
            r.arm
                .iter()
                .chain(&r.omega)
                .chain(&r.force)
                .chain(&r.rate)
                .any(|x| !x.is_finite())
        }) {
            return Err(Error::InvalidInput);
        }
        if let Some(m) = self.material {
            m.moment
                .torque_at(m.orientation, 0.)
                .map_err(|_| Error::InvalidInput)?;
            if m.omega.iter().any(|v| !v.is_finite()) {
                return Err(Error::InvalidInput);
            }
        }
        Ok(())
    }
    pub fn shifted(self, time: f64) -> Result<Self, Error> {
        self.validate()?;
        let polynomial = self.polynomial.shifted(time)?;
        let rotating = self
            .rotating
            .map(|r| {
                let q = advance([0., 0., 0., 1.], r.omega, time)?;
                Ok(RotatingArmForce {
                    arm: rotate(q, r.arm),
                    force: std::array::from_fn(|k| r.rate[k].mul_add(time, r.force[k])),
                    ..r
                })
            })
            .transpose()?;
        let material = self
            .material
            .map(|m| {
                let moment = MaterialForceMoment {
                    force: std::array::from_fn(|k| {
                        m.moment.force_rate[k].mul_add(time, m.moment.force[k])
                    }),
                    columns: std::array::from_fn(|j| {
                        std::array::from_fn(|k| {
                            m.moment.rate_columns[j][k].mul_add(time, m.moment.columns[j][k])
                        })
                    }),
                    ..m.moment
                };
                Ok(RotatingMaterialMoment {
                    moment,
                    orientation: advance(m.orientation, m.omega, time)?,
                    ..m
                })
            })
            .transpose()?;
        let result = Self {
            polynomial,
            rotating,
            material,
        };
        result.validate().map_err(|_| Error::NumericalOverflow)?;
        Ok(result)
    }
    pub fn add_polynomial(mut self, other: TorquePolynomial) -> Result<Self, Error> {
        self.validate()?;
        other.validate()?;
        for (target, add) in [
            (&mut self.polynomial.value, other.value),
            (&mut self.polynomial.rate, other.rate),
            (&mut self.polynomial.acceleration, other.acceleration),
            (&mut self.polynomial.jerk, other.jerk),
            (&mut self.polynomial.snap, other.snap),
        ] {
            for k in 0..3 {
                target[k] += add[k];
            }
        }
        self.validate().map_err(|_| Error::NumericalOverflow)?;
        Ok(self)
    }
    pub fn impulse(self, time: f64) -> Result<Vector, Error> {
        self.validate()?;
        let mut result = self.polynomial.impulse(time)?;
        if let Some(r) = self.rotating {
            let (a0, a1) = rotating_arm_integrals(r.arm, r.omega, time)?;
            let zero = cross(a0, r.force);
            let first = cross(a1, r.rate);
            for k in 0..3 {
                result[k] += zero[k] + first[k];
            }
        }
        if let Some(m) = self.material {
            let impulse = m
                .moment
                .angular_impulse(m.orientation, m.omega, time)
                .map_err(|_| Error::NumericalOverflow)?;
            for k in 0..3 {
                result[k] += impulse[k];
            }
        }
        if result.iter().any(|x| !x.is_finite()) {
            return Err(Error::NumericalOverflow);
        }
        Ok(result)
    }
    pub fn value_at(self, time: f64) -> Result<Vector, Error> {
        self.validate()?;
        let mut result = self.polynomial.value_at(time)?;
        if let Some(r) = self.rotating {
            let q = advance([0., 0., 0., 1.], r.omega, time)?;
            let arm = rotate(q, r.arm);
            let force = std::array::from_fn(|k| r.rate[k].mul_add(time, r.force[k]));
            let moment = cross(arm, force);
            for k in 0..3 {
                result[k] += moment[k];
            }
        }
        if let Some(m) = self.material {
            let orientation = advance(m.orientation, m.omega, time)?;
            let value = m
                .moment
                .torque_at(orientation, time)
                .map_err(|_| Error::NumericalOverflow)?;
            for k in 0..3 {
                result[k] += value[k];
            }
        }
        if result.iter().any(|x| !x.is_finite()) {
            return Err(Error::NumericalOverflow);
        }
        Ok(result)
    }
    pub fn envelopes(self, duration: f64) -> Result<(f64, f64), Error> {
        self.validate()?;
        let (mut maximum, mut integral) = self.polynomial.envelopes(duration)?;
        if let Some(r) = self.rotating {
            let radius = norm(r.arm);
            maximum += radius * (norm(r.force) + norm(r.rate) * duration);
            integral +=
                radius * (norm(r.force) * duration + (norm(r.rate) * (duration * 0.5)) * duration);
        }
        if let Some(m) = self.material {
            for j in 0..3 {
                maximum += norm(m.moment.columns[j]) + norm(m.moment.rate_columns[j]) * duration;
                integral += norm(m.moment.columns[j]) * duration
                    + norm(m.moment.rate_columns[j]) * duration * duration * 0.5;
            }
        }
        if !maximum.is_finite() || !integral.is_finite() {
            return Err(Error::NumericalOverflow);
        }
        Ok((maximum, integral))
    }
}

/// World torque τ(t) = value + rate*t + acceleration*t²/2 + jerk*t³/6 + snap*t⁴/24.
/// Coefficients are about COM and time is relative to the current interval.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TorquePolynomial {
    pub value: [f64; 3],
    pub rate: [f64; 3],
    pub acceleration: [f64; 3],
    pub jerk: [f64; 3],
    pub snap: [f64; 3],
}
impl TorquePolynomial {
    pub fn constant(value: [f64; 3]) -> Self {
        Self {
            value,
            rate: [0.; 3],
            acceleration: [0.; 3],
            jerk: [0.; 3],
            snap: [0.; 3],
        }
    }
    /// Moment of a constant world force on an application arm that translates
    /// quadratically relative to COM. Arms and derivatives share world axes.
    pub fn moving_arm(
        arm: [f64; 3],
        velocity: [f64; 3],
        acceleration: [f64; 3],
        force: [f64; 3],
    ) -> Result<Self, Error> {
        if arm
            .iter()
            .chain(&velocity)
            .chain(&acceleration)
            .chain(&force)
            .any(|x| !x.is_finite())
        {
            return Err(Error::InvalidInput);
        }
        let result = Self {
            value: cross(arm, force),
            rate: cross(velocity, force),
            acceleration: cross(acceleration, force),
            ..Self::constant([0.; 3])
        };
        result.validate().map_err(|_| Error::NumericalOverflow)?;
        Ok(result)
    }
    /// Moment r(t) × F(t) for cubic world arm and affine force.
    /// Derivative coefficients use the same factorial convention as this law.
    pub fn moving_affine_arm(
        arm: [f64; 3],
        velocity: [f64; 3],
        acceleration: [f64; 3],
        jerk: [f64; 3],
        force: [f64; 3],
        force_rate: [f64; 3],
    ) -> Result<Self, Error> {
        if arm
            .iter()
            .chain(&velocity)
            .chain(&acceleration)
            .chain(&jerk)
            .chain(&force)
            .chain(&force_rate)
            .any(|x| !x.is_finite())
        {
            return Err(Error::InvalidInput);
        }
        let add = |a: [f64; 3], b: [f64; 3], scale: f64| {
            std::array::from_fn(|k| scale.mul_add(b[k], a[k]))
        };
        let result = Self {
            value: cross(arm, force),
            rate: add(cross(velocity, force), cross(arm, force_rate), 1.),
            acceleration: add(cross(acceleration, force), cross(velocity, force_rate), 2.),
            jerk: add(cross(jerk, force), cross(acceleration, force_rate), 3.),
            snap: cross(jerk, force_rate).map(|x| x * 4.),
        };
        result.validate().map_err(|_| Error::NumericalOverflow)?;
        Ok(result)
    }
    /// Evaluate the nominal world torque at a nonnegative time.
    pub fn value_at(self, time: f64) -> Result<[f64; 3], Error> {
        self.shifted(time).map(|law| law.value)
    }
    pub(crate) fn validate(self) -> Result<(), Error> {
        if self
            .value
            .iter()
            .chain(&self.rate)
            .chain(&self.acceleration)
            .chain(&self.jerk)
            .chain(&self.snap)
            .any(|x| !x.is_finite())
        {
            Err(Error::InvalidInput)
        } else {
            Ok(())
        }
    }
    /// Exact polynomial angular impulse in nominal floating arithmetic.
    pub fn impulse(self, time: f64) -> Result<[f64; 3], Error> {
        self.validate()?;
        if !time.is_finite() || time < 0. {
            return Err(Error::InvalidInput);
        }
        let impulse: [f64; 3] = std::array::from_fn(|k| {
            let acceleration = if self.jerk == [0.; 3] && self.snap == [0.; 3] {
                self.acceleration[k]
            } else {
                self.snap[k]
                    .mul_add(time / 5., self.jerk[k])
                    .mul_add(time / 4., self.acceleration[k])
            };
            let rate = acceleration.mul_add(time / 3., self.rate[k]);
            rate.mul_add(time * 0.5, self.value[k]) * time
        });
        if impulse.iter().any(|x| !x.is_finite()) {
            Err(Error::NumericalOverflow)
        } else {
            Ok(impulse)
        }
    }
    /// Rebase this law to a later interval without changing its world values.
    pub fn shifted(self, time: f64) -> Result<Self, Error> {
        self.validate()?;
        if !time.is_finite() || time < 0. {
            return Err(Error::InvalidInput);
        }
        let shifted = Self {
            value: std::array::from_fn(|k| {
                self.snap[k]
                    .mul_add(time / 4., self.jerk[k])
                    .mul_add(time / 3., self.acceleration[k])
                    .mul_add(time * 0.5, self.rate[k])
                    .mul_add(time, self.value[k])
            }),
            rate: std::array::from_fn(|k| {
                self.snap[k]
                    .mul_add(time / 3., self.jerk[k])
                    .mul_add(time * 0.5, self.acceleration[k])
                    .mul_add(time, self.rate[k])
            }),
            acceleration: std::array::from_fn(|k| {
                self.snap[k]
                    .mul_add(time * 0.5, self.jerk[k])
                    .mul_add(time, self.acceleration[k])
            }),
            jerk: std::array::from_fn(|k| self.snap[k].mul_add(time, self.jerk[k])),
            snap: self.snap,
        };
        shifted.validate().map_err(|_| Error::NumericalOverflow)?;
        Ok(shifted)
    }
    /// Triangle bound on |τ| and on the accumulated |τ| integral over a prefix.
    /// Bounds support model error admission; they are not directed rounding.
    pub(crate) fn envelopes(self, duration: f64) -> Result<(f64, f64), Error> {
        self.validate()?;
        if !duration.is_finite() || duration < 0. {
            return Err(Error::InvalidInput);
        }
        let base = norm(self.value);
        let rate = norm(self.rate);
        let acceleration = norm(self.acceleration);
        let maximum = base
            + rate * duration
            + (acceleration * (duration * 0.5)) * duration
            + ((norm(self.jerk) * (duration / 6.)) * duration) * duration
            + (((norm(self.snap) * (duration / 24.)) * duration) * duration) * duration;
        let integral = base * duration
            + (rate * (duration * 0.5)) * duration
            + ((acceleration * (duration / 6.)) * duration) * duration
            + (((norm(self.jerk) * (duration / 24.)) * duration) * duration) * duration
            + ((((norm(self.snap) * (duration / 120.)) * duration) * duration) * duration)
                * duration;
        if !maximum.is_finite() || !integral.is_finite() {
            Err(Error::NumericalOverflow)
        } else {
            Ok((maximum, integral))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spin {
    /// Body-to-world unit quaternion [x,y,z,w].
    pub orientation: [f64; 4],
    pub angular_momentum: Vector,
    /// Physical positive principal moments in the body frame.
    pub inertia: Vector,
}
impl Spin {
    fn isotropic(self) -> bool {
        self.inertia[0] == self.inertia[1] && self.inertia[1] == self.inertia[2]
    }
    fn validate(self) -> Result<(), Error> {
        let norm = quaternion_norm(self.orientation);
        if self
            .orientation
            .iter()
            .chain(&self.angular_momentum)
            .chain(&self.inertia)
            .any(|v| !v.is_finite())
            || (norm - 1.0).abs() > 1e-9
            || self.inertia.iter().any(|v| *v <= 0.0)
            || (0..3)
                .any(|k| self.inertia[k] > self.inertia[(k + 1) % 3] + self.inertia[(k + 2) % 3])
        {
            return Err(Error::InvalidInput);
        }
        Ok(())
    }
    /// # Errors
    /// Invalid state or overflow in the inertia transform.
    pub fn angular_velocity(self) -> Result<Vector, Error> {
        self.inverse_inertia(self.angular_momentum)
    }
    /// # Errors
    /// Invalid state or unrepresentable kinetic energy.
    pub fn energy(self) -> Result<f64, Error> {
        self.validate()?;
        self.energy_with_validated_inertia()
    }

    /// Orientation and inertia were validated before updating angular momentum.
    pub(crate) fn energy_with_validated_inertia(self) -> Result<f64, Error> {
        let omega = self.validated_inverse_inertia(self.angular_momentum)?;
        let energy = 0.5
            * self
                .angular_momentum
                .iter()
                .zip(omega)
                .map(|(a, b)| a * b)
                .sum::<f64>();
        if !energy.is_finite() {
            return Err(Error::NumericalOverflow);
        }
        Ok(energy)
    }
    /// Apply inverse world inertia to a world-frame angular impulse or torque.
    /// # Errors
    /// Invalid inertia/orientation or an unrepresentable transformed vector.
    pub fn inverse_inertia(self, vector: Vector) -> Result<Vector, Error> {
        self.validate()?;
        self.validated_inverse_inertia(vector)
    }

    /// The caller has already validated this spin. The input and result still require checks.
    pub(crate) fn validated_inverse_inertia(self, vector: Vector) -> Result<Vector, Error> {
        if vector.iter().any(|v| !v.is_finite()) {
            return Err(Error::InvalidInput);
        }
        let result = if self.isotropic() {
            // Scalar inertia commutes with every world rotation. Avoid two
            // unnecessary frame transforms and their roundoff/overflow.
            vector.map(|value| value / self.inertia[0])
        } else {
            let q = self.orientation;
            let local = rotate([-q[0], -q[1], -q[2], q[3]], vector);
            rotate(q, std::array::from_fn(|k| local[k] / self.inertia[k]))
        };
        if result.iter().any(|v| !v.is_finite()) {
            return Err(Error::NumericalOverflow);
        }
        Ok(result)
    }

    /// Instantaneous world angular acceleration under a COM torque.
    pub fn angular_acceleration(self, torque: Vector) -> Result<Vector, Error> {
        if self.isotropic() {
            return self.inverse_inertia(torque);
        }
        let omega = self.angular_velocity()?;
        let gyro = cross(omega, self.angular_momentum);
        self.inverse_inertia(std::array::from_fn(|k| torque[k] - gyro[k]))
    }

    /// Instantaneous derivative of world angular acceleration. Includes the
    /// changing orientation of anisotropic inertia and gyroscopic momentum.
    pub fn angular_jerk(self, torque: Vector, torque_rate: Vector) -> Result<Vector, Error> {
        if torque.iter().chain(&torque_rate).any(|v| !v.is_finite()) {
            return Err(Error::InvalidInput);
        }
        if self.isotropic() {
            return self.inverse_inertia(torque_rate);
        }
        let omega = self.angular_velocity()?;
        let alpha = self.angular_acceleration(torque)?;
        let gyro = cross(omega, self.angular_momentum);
        let alpha_l = cross(alpha, self.angular_momentum);
        let omega_torque = cross(omega, torque);
        let omega_gyro = cross(omega, gyro);
        let transformed = self.inverse_inertia(std::array::from_fn(|k| {
            torque_rate[k] - alpha_l[k] - 2. * omega_torque[k] + omega_gyro[k]
        }))?;
        let rotation = cross(omega, alpha);
        let result = std::array::from_fn(|k| rotation[k] + transformed[k]);
        if result.iter().any(|v| !v.is_finite()) {
            return Err(Error::NumericalOverflow);
        }
        Ok(result)
    }

    /// World-frame inertia, for gravity-gradient torque.
    /// # Errors
    /// Invalid state or numerical overflow.
    pub fn world_inertia(self) -> Result<[[f64; 3]; 3], Error> {
        self.validate()?;
        if self.isotropic() {
            return Ok(std::array::from_fn(|i| {
                std::array::from_fn(|j| if i == j { self.inertia[0] } else { 0. })
            }));
        }
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
            .map(|v| rotate(self.orientation, v));
        let tensor: [[f64; 3]; 3] = std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                (0..3)
                    .map(|k| self.inertia[k] * axes[k][i] * axes[k][j])
                    .sum()
            })
        });
        if tensor.iter().flatten().any(|v| !v.is_finite()) {
            return Err(Error::NumericalOverflow);
        }
        Ok(tensor)
    }
    /// Constant world torque with a bounded implicit midpoint attitude solve.
    /// Reduce dt if the midpoint iteration does not converge.
    /// # Errors
    /// Invalid input, overflow or failed convergence leave state unchanged.
    pub fn step(&mut self, torque: Vector, dt: f64) -> Result<(), Error> {
        *self = self.prepare_arc(torque, dt)?.end;
        Ok(())
    }

    /// Prepare the same implicit midpoint step as a sampleable constant-axis arc.
    /// This arc is the numerical path, not an exact anisotropic free-spin orbit.
    pub fn prepare_arc(self, torque: Vector, dt: f64) -> Result<SpinArc, Error> {
        self.prepare_polynomial_arc(TorquePolynomial::constant(torque), dt)
    }

    /// Same midpoint attitude integrator with exactly integrated polynomial
    /// world angular momentum. Orientation remains an admitted numerical arc.
    pub fn prepare_polynomial_arc(
        self,
        torque: TorquePolynomial,
        dt: f64,
    ) -> Result<SpinArc, Error> {
        self.prepare_forced_arc(ArcTorque::polynomial(torque), dt)
    }

    pub(crate) fn prepare_forced_arc(self, torque: ArcTorque, dt: f64) -> Result<SpinArc, Error> {
        self.prepare_forced_arc_impl(torque, dt, None)
    }

    pub(crate) fn prepare_material_force_arc(
        self,
        torque: ArcTorque,
        local: Vector,
        dt: f64,
    ) -> Result<SpinArc, Error> {
        self.prepare_forced_arc_impl(torque, dt, Some(local))
    }

    fn prepare_forced_arc_impl(
        self,
        mut torque: ArcTorque,
        dt: f64,
        local: Option<Vector>,
    ) -> Result<SpinArc, Error> {
        self.validate()?;
        torque.validate()?;
        torque.value_at(0.)?;
        if !dt.is_finite() || dt <= 0.0 {
            return Err(Error::InvalidInput);
        }
        if local.is_some_and(|point| point.iter().any(|x| !x.is_finite())) {
            return Err(Error::InvalidInput);
        }
        let update = |mut law: ArcTorque, omega: Vector| -> Result<ArcTorque, Error> {
            if let Some(local) = local {
                if let Some(moment) = law.material.as_mut() {
                    moment.orientation = self.orientation;
                    moment.omega = omega;
                } else {
                    let force = law.rotating.as_mut().ok_or(Error::InvalidInput)?;
                    force.arm = rotate(self.orientation, local);
                    force.omega = omega;
                }
            }
            Ok(law)
        };
        torque = update(torque, self.angular_velocity()?)?;
        let midpoint_impulse = torque.impulse(dt * 0.5)?;
        let mut half = self;
        half.angular_momentum =
            std::array::from_fn(|k| self.angular_momentum[k] + midpoint_impulse[k]);
        let inverse_min = 1. / self.inertia.iter().copied().fold(f64::INFINITY, f64::min);
        let mut converged = false;
        for _ in 0..32 {
            let omega = half.angular_velocity()?;
            let next = advance(self.orientation, omega, dt * 0.5)?;
            let mut difference = next
                .iter()
                .zip(half.orientation)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0_f64, f64::max);
            if local.is_some() {
                torque = update(torque, omega)?;
                let impulse = torque.impulse(dt * 0.5)?;
                let momentum: Vector =
                    std::array::from_fn(|k| self.angular_momentum[k] + impulse[k]);
                let delta: Vector = std::array::from_fn(|k| momentum[k] - half.angular_momentum[k]);
                difference = difference.max((inverse_min * dt) * norm(delta));
                half.angular_momentum = momentum;
            }
            half.orientation = next;
            if difference < 1e-13 {
                converged = true;
                break;
            }
        }
        if !converged {
            return Err(Error::NoConvergence);
        }
        let omega = half.angular_velocity()?;
        // The force law and the represented arm use the very same accepted
        // omega, not the previous fixed-point iterate. The remaining midpoint
        // defect is measured by adaptive admission.
        torque = update(torque, omega)?;
        let end_impulse = torque.impulse(dt)?;
        let next = Self {
            orientation: advance(self.orientation, omega, dt)?,
            angular_momentum: std::array::from_fn(|k| self.angular_momentum[k] + end_impulse[k]),
            ..self
        };
        next.validate()?;
        Ok(SpinArc {
            start: self,
            end: next,
            torque,
            duration: dt,
            angular_velocity: omega,
        })
    }
}

/// Immutable implicit-midpoint arc, with its exact accepted endpoints.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpinArc {
    start: Spin,
    end: Spin,
    torque: ArcTorque,
    duration: f64,
    angular_velocity: Vector,
}
impl SpinArc {
    pub fn start(self) -> Spin {
        self.start
    }
    pub fn end(self) -> Spin {
        self.end
    }
    pub fn duration(self) -> f64 {
        self.duration
    }
    pub fn angular_velocity(self) -> Vector {
        self.angular_velocity
    }
    /// World torque at the beginning of the arc.
    pub fn torque(self) -> Vector {
        // Arc preparation validates all components at time zero.
        self.torque.value_at(0.).expect("admitted torque")
    }
    /// The complete torque law when it is polynomial. A rotating-arm force
    /// returns None; torque_at/angular_impulse evaluate either complete law.
    pub fn torque_polynomial(self) -> Option<TorquePolynomial> {
        (self.torque.rotating.is_none() && self.torque.material.is_none())
            .then_some(self.torque.polynomial)
    }
    pub fn torque_at(self, time: f64) -> Result<Vector, Error> {
        if !time.is_finite() || !(0. ..=self.duration).contains(&time) {
            return Err(Error::InvalidInput);
        }
        self.torque.value_at(time)
    }
    pub fn angular_impulse(self, time: f64) -> Result<Vector, Error> {
        if !time.is_finite() || !(0. ..=self.duration).contains(&time) {
            return Err(Error::InvalidInput);
        }
        self.torque.impulse(time)
    }
    pub(crate) fn forcing(self) -> ArcTorque {
        self.torque
    }
    pub(crate) fn torque_envelopes(self) -> Result<(f64, f64), Error> {
        self.torque.envelopes(self.duration)
    }
    /// Sample the admitted arc; preserve accepted endpoints exactly.
    pub fn sample(self, time: f64) -> Result<Spin, Error> {
        if !time.is_finite() || !(0. ..=self.duration).contains(&time) {
            return Err(Error::InvalidInput);
        }
        if time == 0. {
            return Ok(self.start);
        }
        if time == self.duration {
            return Ok(self.end);
        }
        let impulse = self.torque.impulse(time)?;
        let state = Spin {
            orientation: advance(self.start.orientation, self.angular_velocity, time)?,
            angular_momentum: std::array::from_fn(|k| self.start.angular_momentum[k] + impulse[k]),
            ..self.start
        };
        state.validate()?;
        Ok(state)
    }
}

#[cfg(test)]
mod material_moment_arc_tests {
    use super::*;
    #[test]
    fn tensor_arc_rebasing_preserves_analytic_force_couple_phase_and_impulse() {
        use crate::rigid_motion::{MaterialForceMoment, MaterialPointForce};
        let moment = MaterialForceMoment::aggregate([
            MaterialPointForce {
                local: [1., 0., 0.],
                force: [0., 2., 0.],
                force_rate: [0., 0.3, 0.],
            },
            MaterialPointForce {
                local: [-1., 0., 0.],
                force: [0., -2., 0.],
                force_rate: [0., -0.3, 0.],
            },
        ])
        .unwrap();
        let law = ArcTorque {
            polynomial: TorquePolynomial::constant([0.; 3]),
            rotating: None,
            material: Some(RotatingMaterialMoment {
                moment,
                orientation: [0., 0., 0., 1.],
                omega: [0., 0., 2.],
            }),
        };
        let shifted = law.shifted(0.1).unwrap().shifted(0.2).unwrap();
        for t in [0_f64, 0.1, 0.4] {
            let x = t + 0.3;
            let expected = (4. + 0.6 * x) * (2. * x).cos();
            assert!((shifted.value_at(t).unwrap()[2] - expected).abs() < 1e-12);
            let integral = |x: f64| {
                2. * (2. * x).sin() + 0.6 * (x * (2. * x).sin() / 2. + ((2. * x).cos() - 1.) / 4.)
            };
            assert!((shifted.impulse(t).unwrap()[2] - (integral(x) - integral(0.3))).abs() < 1e-12);
            let (maximum, bound) = shifted.envelopes(t).unwrap();
            assert!(shifted.value_at(t).unwrap()[2].abs() <= maximum + 1e-12);
            assert!(shifted.impulse(t).unwrap()[2].abs() <= bound + 1e-12);
        }
    }
}

#[cfg(test)]
mod angular_jerk_tests {
    use super::*;
    #[test]
    fn angular_jerk_matches_independent_acceleration_difference() {
        let state = Spin {
            orientation: advance([0., 0., 0., 1.], [0.3, -0.2, 0.5], 0.7).unwrap(),
            angular_momentum: [0.4, -0.7, 0.9],
            inertia: [1., 1.7, 2.],
        };
        let torque = [0.2, 0.3, -0.1];
        let rate = [-0.4, 0.1, 0.2];
        let analytic = state.angular_jerk(torque, rate).unwrap();
        let omega = state.angular_velocity().unwrap();
        let at = |t: f64| {
            let shifted = Spin {
                orientation: advance(state.orientation, omega, t).unwrap(),
                angular_momentum: std::array::from_fn(|k| {
                    state.angular_momentum[k] + t * torque[k]
                }),
                ..state
            };
            shifted
                .angular_acceleration(std::array::from_fn(|k| torque[k] + t * rate[k]))
                .unwrap()
        };
        for h in [1e-3, 1e-4] {
            let a = at(h);
            let b = at(-h);
            for k in 0..3 {
                assert!(((a[k] - b[k]) / (2. * h) - analytic[k]).abs() < 1e-6);
            }
        }
        let sphere = Spin {
            inertia: [2.; 3],
            ..state
        };
        let actual = sphere.angular_jerk(torque, rate).unwrap();
        for k in 0..3 {
            assert!((actual[k] - rate[k] / 2.).abs() < 1e-13);
        }
        assert!(state.angular_jerk(torque, [f64::NAN, 0., 0.]).is_err());
    }
}

#[cfg(test)]
mod scalar_inertia_tests {
    use super::*;
    #[test]
    fn scalar_inertia_is_exactly_independent_of_orientation() {
        let momentum = [0.4, -0.7, 0.9];
        let torque = [0.2, 0.3, -0.1];
        let rate = [-0.4, 0.1, 0.2];
        for angular in [[0.3, -0.2, 0.5], [3., 1., -2.], [0., 1., 0.]] {
            let state = Spin {
                orientation: advance([0., 0., 0., 1.], angular, 0.7).unwrap(),
                angular_momentum: momentum,
                inertia: [2.; 3],
            };
            assert_eq!(state.angular_velocity().unwrap(), momentum.map(|x| x / 2.));
            assert_eq!(
                state.angular_acceleration(torque).unwrap(),
                torque.map(|x| x / 2.)
            );
            assert_eq!(
                state.angular_jerk(torque, rate).unwrap(),
                rate.map(|x| x / 2.)
            );
            assert_eq!(
                state.world_inertia().unwrap(),
                [[2., 0., 0.], [0., 2., 0.], [0., 0., 2.]]
            );
        }
    }
    #[test]
    fn scalar_transform_handles_large_vectors_and_retains_validation() {
        let state = Spin {
            orientation: advance([0., 0., 0., 1.], [1., 2., 3.], 0.4).unwrap(),
            angular_momentum: [0.; 3],
            inertia: [4.; 3],
        };
        let vector = [f64::MAX, -f64::MAX, f64::MAX];
        assert_eq!(
            state.inverse_inertia(vector).unwrap(),
            vector.map(|x| x / 4.)
        );
        assert_eq!(
            Spin {
                orientation: [0.; 4],
                ..state
            }
            .inverse_inertia(vector),
            Err(Error::InvalidInput)
        );
        assert_eq!(
            state.angular_jerk([f64::NAN, 0., 0.], [0.; 3]),
            Err(Error::InvalidInput)
        );
        assert_eq!(
            Spin {
                inertia: [f64::MIN_POSITIVE; 3],
                ..state
            }
            .inverse_inertia(vector),
            Err(Error::NumericalOverflow)
        );
        // Even one ULP of anisotropy must keep the principal-axis response.
        let unequal = Spin {
            orientation: [0., 0., 0., 1.],
            inertia: [2., 2_f64.next_up(), 2.],
            angular_momentum: [0., 1., 0.],
        };
        assert_eq!(
            unequal.angular_velocity().unwrap(),
            [0., 1. / 2_f64.next_up(), 0.]
        );
        assert_ne!(unequal.angular_velocity().unwrap(), [0., 0.5, 0.]);
    }
}
