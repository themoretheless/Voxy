//! Joint primitives and endpoint types for the oriented 3D joints core.
use std::f64::consts::PI;

use crate::math::{finite3, norm};

use super::{AXIS_UNIT_TOLERANCE, ORIENTATION_UNIT_TOLERANCE};

/// Dynamic body handle local to the corresponding slice of [`super::JointBodies3D`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum JointBodyHandle {
    /// Index into `JointBodies3D::obbs`.
    Obb(usize),
    /// Index into `JointBodies3D::capsules`.
    Capsule(usize),
    /// Index into `JointBodies3D::spheres`.
    Sphere(usize),
    /// Index into `JointBodies3D::composites`.
    Composite(usize),
}

/// Static body handle local to the corresponding slice of [`super::JointStatics3D`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum JointStaticHandle {
    /// Index into `JointStatics3D::obbs`.
    Obb(usize),
    /// Index into `JointStatics3D::capsules`.
    Capsule(usize),
    /// Index into `JointStatics3D::spheres`.
    Sphere(usize),
    /// Index into `JointStatics3D::composites`.
    Composite(usize),
}

/// One side of a joint: a rigid frame attached to a world point, a moving
/// world anchor (kinematic platform/marker), a dynamic body or a static body.
///
/// `local_anchor` (or `anchor` for a world endpoint) is the attachment point in
/// the endpoint's parent frame: body-local for body endpoints and world-space
/// for a world endpoint. `local_frame` (or `frame`) is the reference
/// orientation of the attachment relative to that parent frame; it is the
/// identity by default. Hinge axes are expressed in this attachment frame, and
/// a fixed joint's orientation lock aligns the two attachment frames in world
/// space.
///
/// A [`JointEndpoint::MovingWorld`] endpoint is a moving world-space anchor: its
/// pose (`anchor`, `frame`) is fixed for the step (the caller updates it to the
/// platform's current pose), while `velocity` (world m/s at the anchor point) and
/// `angular_velocity` (world rad/s of the anchor frame) tell the joint solver how
/// the target is moving. Joint velocity constraints drive the dynamic side to
/// inherit that anchor velocity/angular velocity, and the adaptive CCD movement
/// bound includes the anchor speed so a fast platform cannot pull a body across a
/// thin obstacle in one substep. The moving target never receives impulses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum JointEndpoint {
    /// Fixed world-space anchor and reference frame (`frame` is world-space).
    World { anchor: [f64; 3], frame: [f64; 4] },
    /// Moving world-space anchor: current pose (`anchor`, `frame`) plus anchor
    /// point `velocity` (world m/s) and frame `angular_velocity` (world rad/s),
    /// e.g. a kinematic platform or marker below it. The target pose is fixed
    /// for the step and never receives impulses; joint constraints inherit its
    /// motion.
    MovingWorld {
        anchor: [f64; 3],
        frame: [f64; 4],
        velocity: [f64; 3],
        angular_velocity: [f64; 3],
    },
    /// Anchor rigidly attached to a dynamic body.
    Dynamic {
        body: JointBodyHandle,
        local_anchor: [f64; 3],
        local_frame: [f64; 4],
    },
    /// Anchor rigidly attached to a static body.
    Static {
        body: JointStaticHandle,
        local_anchor: [f64; 3],
        local_frame: [f64; 4],
    },
}

const IDENTITY_FRAME: [f64; 4] = [0.0, 0.0, 0.0, 1.0];

impl JointEndpoint {
    /// World-space anchor with identity reference frame.
    #[must_use]
    pub const fn world(anchor: [f64; 3]) -> Self {
        Self::World {
            anchor,
            frame: IDENTITY_FRAME,
        }
    }

    /// World-space anchor with an explicit reference frame (unit quaternion).
    #[must_use]
    pub const fn world_with_frame(anchor: [f64; 3], frame: [f64; 4]) -> Self {
        Self::World { anchor, frame }
    }

    /// Moving world-space anchor with identity reference frame and the given
    /// anchor point velocity (world m/s) and frame angular velocity (world
    /// rad/s). Zero velocities are equivalent to [`JointEndpoint::world`].
    #[must_use]
    pub const fn moving_world(anchor: [f64; 3], velocity: [f64; 3]) -> Self {
        Self::MovingWorld {
            anchor,
            frame: IDENTITY_FRAME,
            velocity,
            angular_velocity: [0.0; 3],
        }
    }

    /// Moving world-space anchor with an explicit reference frame (unit
    /// quaternion), anchor point velocity (world m/s) and frame angular
    /// velocity (world rad/s).
    #[must_use]
    pub const fn moving_world_with_frame(
        anchor: [f64; 3],
        frame: [f64; 4],
        velocity: [f64; 3],
        angular_velocity: [f64; 3],
    ) -> Self {
        Self::MovingWorld {
            anchor,
            frame,
            velocity,
            angular_velocity,
        }
    }

    /// Dynamic-body anchor with identity attachment frame.
    #[must_use]
    pub const fn dynamic(body: JointBodyHandle, local_anchor: [f64; 3]) -> Self {
        Self::Dynamic {
            body,
            local_anchor,
            local_frame: IDENTITY_FRAME,
        }
    }

    /// Static-body anchor with identity attachment frame.
    #[must_use]
    pub const fn on_static(body: JointStaticHandle, local_anchor: [f64; 3]) -> Self {
        Self::Static {
            body,
            local_anchor,
            local_frame: IDENTITY_FRAME,
        }
    }

    /// Anchor on an oriented box body, body-local point.
    #[must_use]
    pub const fn on_obb(index: usize, local_anchor: [f64; 3]) -> Self {
        Self::dynamic(JointBodyHandle::Obb(index), local_anchor)
    }

    /// Anchor on an oriented capsule body, body-local point.
    #[must_use]
    pub const fn on_capsule(index: usize, local_anchor: [f64; 3]) -> Self {
        Self::dynamic(JointBodyHandle::Capsule(index), local_anchor)
    }

    /// Anchor on a sphere body, body-local offset from the centre.
    #[must_use]
    pub const fn on_sphere(index: usize, local_anchor: [f64; 3]) -> Self {
        Self::dynamic(JointBodyHandle::Sphere(index), local_anchor)
    }

    /// Anchor on a composite body, body-frame point (the authored frame, not
    /// the centre of mass).
    #[must_use]
    pub const fn on_composite(index: usize, local_anchor: [f64; 3]) -> Self {
        Self::dynamic(JointBodyHandle::Composite(index), local_anchor)
    }

    /// Anchor on a static oriented box, box-local point.
    #[must_use]
    pub const fn on_static_obb(index: usize, local_anchor: [f64; 3]) -> Self {
        Self::on_static(JointStaticHandle::Obb(index), local_anchor)
    }

    /// Anchor on a static oriented capsule, body-local point.
    #[must_use]
    pub const fn on_static_capsule(index: usize, local_anchor: [f64; 3]) -> Self {
        Self::on_static(JointStaticHandle::Capsule(index), local_anchor)
    }

    /// Anchor on a static sphere, centre-relative offset.
    #[must_use]
    pub const fn on_static_sphere(index: usize, local_anchor: [f64; 3]) -> Self {
        Self::on_static(JointStaticHandle::Sphere(index), local_anchor)
    }

    /// Anchor on a static composite, body-frame point.
    #[must_use]
    pub const fn on_static_composite(index: usize, local_anchor: [f64; 3]) -> Self {
        Self::on_static(JointStaticHandle::Composite(index), local_anchor)
    }

    /// Replaces the endpoint's reference frame: `frame` for a world endpoint,
    /// `local_frame` for a body endpoint.
    #[must_use]
    pub const fn with_frame(self, frame: [f64; 4]) -> Self {
        match self {
            Self::World { anchor, .. } => Self::World { anchor, frame },
            Self::MovingWorld {
                anchor,
                velocity,
                angular_velocity,
                ..
            } => Self::MovingWorld {
                anchor,
                frame,
                velocity,
                angular_velocity,
            },
            Self::Dynamic {
                body, local_anchor, ..
            } => Self::Dynamic {
                body,
                local_anchor,
                local_frame: frame,
            },
            Self::Static {
                body, local_anchor, ..
            } => Self::Static {
                body,
                local_anchor,
                local_frame: frame,
            },
        }
    }

    /// Attachment point in the parent frame (world-space for a world endpoint).
    #[must_use]
    pub const fn anchor(self) -> [f64; 3] {
        match self {
            Self::World { anchor, .. } | Self::MovingWorld { anchor, .. } => anchor,
            Self::Dynamic { local_anchor, .. } | Self::Static { local_anchor, .. } => local_anchor,
        }
    }

    /// Reference frame relative to the parent frame (world-space for a world
    /// endpoint).
    #[must_use]
    pub const fn frame(self) -> [f64; 4] {
        match self {
            Self::World { frame, .. } | Self::MovingWorld { frame, .. } => frame,
            Self::Dynamic { local_frame, .. } | Self::Static { local_frame, .. } => local_frame,
        }
    }

    /// Anchor point velocity for a moving world endpoint (world m/s); zero for
    /// fixed world, dynamic and static endpoints.
    #[must_use]
    pub const fn anchor_velocity(self) -> [f64; 3] {
        match self {
            Self::MovingWorld { velocity, .. } => velocity,
            _ => [0.0; 3],
        }
    }

    /// Reference frame angular velocity for a moving world endpoint (world
    /// rad/s); zero for fixed world, dynamic and static endpoints.
    #[must_use]
    pub const fn frame_angular_velocity(self) -> [f64; 3] {
        match self {
            Self::MovingWorld {
                angular_velocity, ..
            } => angular_velocity,
            _ => [0.0; 3],
        }
    }

    /// True for a finite anchor, a finite unit reference frame and (for moving
    /// world endpoints) finite anchor and frame velocities.
    #[must_use]
    pub fn valid(self) -> bool {
        finite3(self.anchor())
            && self.frame().iter().all(|value| value.is_finite())
            && (quat_length(self.frame()) - 1.0).abs() <= ORIENTATION_UNIT_TOLERANCE
            && finite3(self.anchor_velocity())
            && finite3(self.frame_angular_velocity())
    }
}

/// Squared norm of a quaternion.
pub(super) fn quat_norm_squared(q: [f64; 4]) -> f64 {
    q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]
}

/// Euclidean norm of a quaternion.
pub(super) fn quat_length(q: [f64; 4]) -> f64 {
    quat_norm_squared(q).sqrt()
}

/// True for a finite unit axis within [`AXIS_UNIT_TOLERANCE`].
pub(super) fn unit_axis(axis: [f64; 3]) -> bool {
    finite3(axis) && (norm(axis) - 1.0).abs() <= AXIS_UNIT_TOLERANCE
}

/// Two endpoints are structurally compatible when at least one is dynamic,
/// they do not name the same dynamic body and they are not the same fixed
/// endpoint. Handle range checks against the body slices happen in the world
/// builder.
fn endpoints_usable(a: JointEndpoint, b: JointEndpoint) -> bool {
    if a == b {
        return false;
    }
    match (a, b) {
        (
            JointEndpoint::Dynamic { body: body_a, .. },
            JointEndpoint::Dynamic { body: body_b, .. },
        ) => body_a != body_b,
        (JointEndpoint::Dynamic { .. }, _) | (_, JointEndpoint::Dynamic { .. }) => true,
        _ => false,
    }
}

/// Distance or spring-damper joint between two anchors.
///
/// With `stiffness == 0` the joint is a hard distance equality: the anchors
/// are projected to `rest_length` and their radial relative velocity is driven
/// to zero (damping is unused). With `stiffness > 0` the joint is a Hookean
/// spring-damper: the radial force is
/// `-stiffness * (distance - rest_length) - damping * radial_velocity`.
///
/// `max_force` caps the force magnitude applied by the joint:
/// `None` is unlimited, `Some(0.0)` applies no force at all (the joint is
/// inert), and a finite positive cap clamps the spring force or the hard
/// distance impulse `|j| <= max_force * dt`. Hard distance projection is only
/// performed when the force is unlimited.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DistanceJoint3D {
    pub a: JointEndpoint,
    pub b: JointEndpoint,
    /// Target anchor distance; must be finite and non-negative.
    pub rest_length: f64,
    /// Spring stiffness; `0.0` selects a hard distance constraint, positive
    /// values a spring-damper.
    pub stiffness: f64,
    /// Viscous damping coefficient along the anchor direction (`>= 0.0`).
    pub damping: f64,
    /// Optional force magnitude cap (finite `>= 0.0`, or `None` for unlimited).
    pub max_force: Option<f64>,
}

impl DistanceJoint3D {
    /// Hard distance constraint (`stiffness == 0`, unlimited force).
    #[must_use]
    pub const fn rigid(a: JointEndpoint, b: JointEndpoint, rest_length: f64) -> Self {
        Self {
            a,
            b,
            rest_length,
            stiffness: 0.0,
            damping: 0.0,
            max_force: None,
        }
    }

    /// Hookean spring-damper with the given stiffness and damping.
    #[must_use]
    pub const fn spring(
        a: JointEndpoint,
        b: JointEndpoint,
        rest_length: f64,
        stiffness: f64,
        damping: f64,
    ) -> Self {
        Self {
            a,
            b,
            rest_length,
            stiffness,
            damping,
            max_force: None,
        }
    }

    /// Caps the force magnitude this joint may apply.
    #[must_use]
    pub const fn with_max_force(mut self, max_force: f64) -> Self {
        self.max_force = Some(max_force);
        self
    }

    /// True when the endpoints and parameters are finite and in range;
    /// handle range checks happen in the world builder.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.a.valid()
            && self.b.valid()
            && endpoints_usable(self.a, self.b)
            && self.rest_length.is_finite()
            && self.rest_length >= 0.0
            && self.stiffness.is_finite()
            && self.stiffness >= 0.0
            && self.damping.is_finite()
            && self.damping >= 0.0
            && self
                .max_force
                .is_none_or(|limit| limit.is_finite() && limit >= 0.0)
    }
}

/// Point-to-point joint with optional relative-orientation lock.
///
/// The two anchors always coincide. With `lock_orientation == true` the two
/// endpoint reference frames also coincide in world space, fixing the relative
/// orientation; the rest relative orientation is the one encoded by the two
/// `local_frame`s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FixedJoint3D {
    pub a: JointEndpoint,
    pub b: JointEndpoint,
    /// When true the endpoint reference frames must coincide.
    pub lock_orientation: bool,
}

impl FixedJoint3D {
    /// Point-to-point joint (free relative rotation).
    #[must_use]
    pub const fn point(a: JointEndpoint, b: JointEndpoint) -> Self {
        Self {
            a,
            b,
            lock_orientation: false,
        }
    }

    /// Rigid weld: point coincidence plus fixed relative orientation.
    #[must_use]
    pub const fn locked(a: JointEndpoint, b: JointEndpoint) -> Self {
        Self {
            a,
            b,
            lock_orientation: true,
        }
    }

    /// True when the endpoints and flag are valid structurally.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.a.valid() && self.b.valid() && endpoints_usable(self.a, self.b)
    }
}

/// Angular limits of a hinge joint, in radians, relative to the joint's
/// reference angle. Both values must be finite with `-pi <= min <= max <= pi`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HingeLimits {
    pub min: f64,
    pub max: f64,
}

impl HingeLimits {
    /// Validated limit pair.
    #[must_use]
    pub fn new(min: f64, max: f64) -> Self {
        Self { min, max }
    }

    /// True for finite limits within `[-pi, pi]` with `min <= max`.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.min.is_finite()
            && self.max.is_finite()
            && self.min <= self.max
            && self.min >= -PI
            && self.max <= PI
    }
}

/// Hinge velocity motor: drives the relative angular velocity about the hinge
/// axis towards `target_velocity` (rad/s), with the angular impulse per step
/// capped by `max_torque * dt`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HingeMotor {
    /// Target relative angular velocity about the hinge axis (rad/s).
    pub target_velocity: f64,
    /// Maximum motor torque magnitude (N m); `0.0` disables the motor.
    pub max_torque: f64,
}

impl HingeMotor {
    /// Validated motor description.
    #[must_use]
    pub fn new(target_velocity: f64, max_torque: f64) -> Self {
        Self {
            target_velocity,
            max_torque,
        }
    }

    /// True for finite velocity and finite non-negative torque.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.target_velocity.is_finite() && self.max_torque.is_finite() && self.max_torque >= 0.0
    }
}

/// Revolute hinge joint: anchor coincidence, aligned hinge axes and free
/// rotation about that axis.
///
/// `axis_a` is a unit axis in the attachment frame of `a` and `axis_b` a unit
/// axis in the attachment frame of `b`. The hinge angle is the signed angle
/// from the canonical perpendicular of `a`'s axis frame to `b`'s, measured
/// about the world hinge axis and wrapped to `(-pi, pi]`; limits apply to
/// `angle - reference_angle` and the motor target is the relative angular
/// velocity of `b` with respect to `a` about the hinge axis.
///
/// The resolved world axes must not be near-antiparallel: if they have a
/// negative dot product and cross-product magnitude at most
/// [`super::HINGE_ANTIPARALLEL_TOLERANCE`], the joint is rejected with
/// [`super::OrientedJoints3dError::InvalidJoint`] at build time and during
/// projection. In that configuration the cross-product alignment error vanishes
/// (so the axes would never align) and the hinge-angle sign is ambiguous.
/// Parallel axes are the normal aligned case; other non-antiparallel initial
/// misalignments are aligned by projection (larger angles converge more slowly),
/// while near-antiparallel configurations are rejected as above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HingeJoint3D {
    pub a: JointEndpoint,
    pub b: JointEndpoint,
    /// Unit hinge axis in `a`'s attachment frame.
    pub axis_a: [f64; 3],
    /// Unit hinge axis in `b`'s attachment frame.
    pub axis_b: [f64; 3],
    /// Optional angular limits.
    pub limits: Option<HingeLimits>,
    /// Optional velocity motor.
    pub motor: Option<HingeMotor>,
    /// Reference angle (radians) for `limits`, finite and within `[-pi, pi]`;
    /// use the raw hinge angle at the authoring pose to make that pose angle 0.
    pub reference_angle: f64,
}

impl HingeJoint3D {
    /// Hinge joint with aligned axes, no limits and no motor.
    #[must_use]
    pub const fn new(
        a: JointEndpoint,
        b: JointEndpoint,
        axis_a: [f64; 3],
        axis_b: [f64; 3],
    ) -> Self {
        Self {
            a,
            b,
            axis_a,
            axis_b,
            limits: None,
            motor: None,
            reference_angle: 0.0,
        }
    }

    /// Adds angular limits (radians, relative to the reference angle).
    #[must_use]
    pub const fn with_limits(mut self, min: f64, max: f64) -> Self {
        self.limits = Some(HingeLimits { min, max });
        self
    }

    /// Adds a velocity motor with a torque cap.
    #[must_use]
    pub const fn with_motor(mut self, target_velocity: f64, max_torque: f64) -> Self {
        self.motor = Some(HingeMotor {
            target_velocity,
            max_torque,
        });
        self
    }

    /// Sets the reference angle at which the hinge angle is zero.
    #[must_use]
    pub const fn with_reference_angle(mut self, reference_angle: f64) -> Self {
        self.reference_angle = reference_angle;
        self
    }

    /// True when the endpoints, unit axes, limits, motor and reference angle
    /// are valid.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.a.valid()
            && self.b.valid()
            && endpoints_usable(self.a, self.b)
            && unit_axis(self.axis_a)
            && unit_axis(self.axis_b)
            && self.limits.is_none_or(|limits| limits.valid())
            && self.motor.is_none_or(|motor| motor.valid())
            && self.reference_angle.is_finite()
            && self.reference_angle >= -PI
            && self.reference_angle <= PI
    }
}

/// One rigid joint constraint between two endpoints.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OrientedJoint3D {
    /// Distance or spring-damper constraint.
    Distance(DistanceJoint3D),
    /// Point-to-point constraint with optional orientation lock.
    Fixed(FixedJoint3D),
    /// Revolute hinge with optional limits and motor.
    Hinge(HingeJoint3D),
}

impl OrientedJoint3D {
    /// The two endpoints of the joint.
    #[must_use]
    pub const fn endpoints(&self) -> (JointEndpoint, JointEndpoint) {
        match self {
            Self::Distance(joint) => (joint.a, joint.b),
            Self::Fixed(joint) => (joint.a, joint.b),
            Self::Hinge(joint) => (joint.a, joint.b),
        }
    }

    /// True when the joint and its parameters are finite and structurally
    /// valid; handle ranges are checked by the world builder.
    #[must_use]
    pub fn valid(&self) -> bool {
        match self {
            Self::Distance(joint) => joint.valid(),
            Self::Fixed(joint) => joint.valid(),
            Self::Hinge(joint) => joint.valid(),
        }
    }
}

impl From<DistanceJoint3D> for OrientedJoint3D {
    fn from(joint: DistanceJoint3D) -> Self {
        Self::Distance(joint)
    }
}

impl From<FixedJoint3D> for OrientedJoint3D {
    fn from(joint: FixedJoint3D) -> Self {
        Self::Fixed(joint)
    }
}

impl From<HingeJoint3D> for OrientedJoint3D {
    fn from(joint: HingeJoint3D) -> Self {
        Self::Hinge(joint)
    }
}
