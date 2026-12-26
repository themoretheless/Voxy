//! Joint constraint math for the oriented 3D joints core: effective masses with
//! full 3D angular terms, sequential impulse velocity constraints, positional
//! projection for point/orientation/distance/hinge-limit error, spring forces,
//! hinge limits and hinge motors.
use std::f64::consts::PI;

use super::world::{
    EndpointBinding, Motion3, ResolvedJoint, ResolvedKind, WORLD, World, hinge_axes_antiparallel,
};
use super::{JOINT_BAUMGARTE, LIMIT_BAUMGARTE, LIMIT_SLOP, OrientedJoints3dError};
use crate::math::{
    Matrix, add, cross, dot, finite3, gauss_pivoted_solve_in_place, mat3_inv, norm, scale, sub,
};
use crate::oriented_3d::{
    advance_orientation, quat_conjugate, quat_from_axis_angle, quat_identity, quat_mul,
    quat_normalize, quat_rotate,
};

const MATRIX_SOLVE_TOLERANCE: f64 = 1e-30;
const POSITION_EPSILON: f64 = 1e-12;

/// Applies a row-major 3x3 matrix to a vector.
fn mat3_apply(matrix: Matrix, vector: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|row| dot(matrix[row], vector))
}

fn neg(vector: [f64; 3]) -> [f64; 3] {
    [-vector[0], -vector[1], -vector[2]]
}

fn mat3_add(a: Matrix, b: Matrix) -> Matrix {
    std::array::from_fn(|row| std::array::from_fn(|column| a[row][column] + b[row][column]))
}

/// Wraps an angle to `(-pi, pi]`.
fn wrap_angle(angle: f64) -> f64 {
    let two_pi = 2.0 * PI;
    let mut wrapped = angle % two_pi;
    if wrapped > PI {
        wrapped -= two_pi;
    }
    if wrapped <= -PI {
        wrapped += two_pi;
    }
    wrapped
}

/// Smallest rotation vector `theta` such that `exp(theta) * q_a` rotates the
/// frame of `q_a` onto the frame of `q_b` for `q_rel = q_b * conj(q_a)`.
fn rotation_vector(q: [f64; 4]) -> [f64; 3] {
    let [x, y, z, w] = quat_normalize(q).unwrap_or_else(quat_identity);
    let sign = if w < 0.0 { -1.0 } else { 1.0 };
    let vector = [x * sign, y * sign, z * sign];
    let scalar = w * sign;
    let length = norm(vector);
    if length < 1e-12 {
        return scale(vector, 2.0);
    }
    let angle = 2.0 * libm::atan2(length, scalar);
    scale(vector, angle / length)
}

fn normalize_or(vector: [f64; 3], fallback: [f64; 3]) -> [f64; 3] {
    let length = norm(vector);
    if length.is_finite() && length > 1e-15 {
        scale(vector, length.recip())
    } else {
        fallback
    }
}

/// World anchor, world reference frame and COM arm of a resolved endpoint at
/// the current motions.
pub(super) fn endpoint_state(
    motions: &[Motion3],
    binding: &EndpointBinding,
) -> ([f64; 3], [f64; 4], [f64; 3]) {
    if binding.motion == WORLD {
        (binding.fixed_anchor, binding.fixed_frame, [0.0; 3])
    } else {
        let motion = &motions[binding.motion];
        let anchor = add(
            motion.center,
            quat_rotate(motion.orientation, binding.local_anchor),
        );
        let frame = quat_mul(motion.orientation, binding.local_frame);
        let arm = sub(anchor, motion.com);
        (anchor, frame, arm)
    }
}

/// Anchor point velocity of a moving world endpoint's fixed target (world m/s);
/// zero for dynamic/static endpoints and for fixed world anchors.
fn endpoint_offset_velocity(binding: &EndpointBinding) -> [f64; 3] {
    if binding.motion == WORLD {
        binding.fixed_velocity
    } else {
        [0.0; 3]
    }
}

/// Reference-frame angular velocity of a moving world endpoint (world rad/s);
/// zero for dynamic/static endpoints and for fixed world anchors.
fn endpoint_offset_angular_velocity(binding: &EndpointBinding) -> [f64; 3] {
    if binding.motion == WORLD {
        binding.fixed_angular_velocity
    } else {
        [0.0; 3]
    }
}

/// Adds a moving-target offset to a body point velocity, returning the body
/// velocity unchanged (bit for bit) when the offset is zero.
fn add_offset_velocity(base: [f64; 3], offset: [f64; 3]) -> [f64; 3] {
    if offset == [0.0; 3] {
        base
    } else {
        add(base, offset)
    }
}

/// World hinge axis and its canonical perpendicular in an endpoint frame.
pub(super) fn hinge_frame_axes(frame: [f64; 4], local_axis: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let axis = normalize_or(quat_rotate(frame, local_axis), [0.0, 1.0, 0.0]);
    let perpendicular_local = World::canonical_perpendicular(local_axis);
    let perpendicular = normalize_or(
        quat_rotate(frame, perpendicular_local),
        World::canonical_perpendicular(axis),
    );
    (axis, perpendicular)
}

/// World hinge axis shared by both endpoints.
pub(super) fn shared_hinge_axis(axis_a: [f64; 3], axis_b: [f64; 3]) -> [f64; 3] {
    let sum = add(axis_a, axis_b);
    if norm(sum) > 1e-9 {
        normalize_or(sum, axis_a)
    } else {
        axis_a
    }
}

/// Raw signed hinge angle from `a`'s perpendicular to `b`'s about `axis`,
/// wrapped to `(-pi, pi]`.
pub(super) fn raw_hinge_angle(perp_a: [f64; 3], perp_b: [f64; 3], axis: [f64; 3]) -> f64 {
    wrap_angle(libm::atan2(
        dot(cross(perp_a, perp_b), axis),
        dot(perp_a, perp_b),
    ))
}

/// Linear effective-mass operator for a point impulse: maps an impulse `p`
/// applied to `a` at `arm_a` (and `-p` to `b` at `arm_b`) to the relative
/// anchor velocity change `K p`.
fn point_effective_mass(
    motions: &[Motion3],
    a: usize,
    b: usize,
    arm_a: [f64; 3],
    arm_b: [f64; 3],
) -> Matrix {
    let inv_a = motions[a].inverse_inertia_world();
    let inv_b = motions[b].inverse_inertia_world();
    let column = |impulse: [f64; 3]| -> [f64; 3] {
        let delta_a = add(
            scale(impulse, motions[a].inv_mass),
            cross(mat3_apply(inv_a, cross(arm_a, impulse)), arm_a),
        );
        let delta_b = add(
            scale(impulse, motions[b].inv_mass),
            cross(mat3_apply(inv_b, cross(arm_b, impulse)), arm_b),
        );
        add(delta_a, delta_b)
    };
    std::array::from_fn(|row| {
        std::array::from_fn(|column_index| {
            let mut unit = [0.0; 3];
            unit[column_index] = 1.0;
            column(unit)[row]
        })
    })
}

/// Radial effective mass along `normal` for a distance constraint.
fn radial_effective_mass(
    motions: &[Motion3],
    a: usize,
    b: usize,
    arm_a: [f64; 3],
    arm_b: [f64; 3],
    normal: [f64; 3],
) -> f64 {
    let inv_a = motions[a].inverse_inertia_world();
    let inv_b = motions[b].inverse_inertia_world();
    let cross_a = cross(arm_a, normal);
    let cross_b = cross(arm_b, normal);
    motions[a].inv_mass
        + motions[b].inv_mass
        + dot(cross_a, mat3_apply(inv_a, cross_a))
        + dot(cross_b, mat3_apply(inv_b, cross_b))
}

/// Angular effective mass along `direction`: `d . (I_a^-1 + I_b^-1) d`.
fn angular_effective_mass(motions: &[Motion3], a: usize, b: usize, direction: [f64; 3]) -> f64 {
    let inverse_a = motions[a].inverse_inertia_world();
    let inverse_b = motions[b].inverse_inertia_world();
    dot(direction, mat3_apply(inverse_a, direction))
        + dot(direction, mat3_apply(inverse_b, direction))
}

// ---------------------------------------------------------------------------
// Velocity impulses
// ---------------------------------------------------------------------------

fn apply_velocity_impulse_at(
    motions: &mut [Motion3],
    index: usize,
    arm: [f64; 3],
    impulse: [f64; 3],
) {
    if index == WORLD {
        return;
    }
    let delta_angular = motions[index].apply_inverse_inertia(cross(arm, impulse));
    let motion = &mut motions[index];
    motion.velocity = add(motion.velocity, scale(impulse, motion.inv_mass));
    motion.angular_velocity = add(motion.angular_velocity, delta_angular);
}

fn apply_angular_velocity_impulse(motions: &mut [Motion3], index: usize, impulse: [f64; 3]) {
    if index == WORLD {
        return;
    }
    let delta = motions[index].apply_inverse_inertia(impulse);
    motions[index].angular_velocity = add(motions[index].angular_velocity, delta);
}

/// Applies a hinge-axis angular impulse `delta`: `-delta * axis` to `a` and
/// `+delta * axis` to `b`, increasing `(omega_b - omega_a) . axis` by
/// `delta * k_axis`.
fn apply_hinge_impulse(motions: &mut [Motion3], a: usize, b: usize, axis: [f64; 3], delta: f64) {
    apply_angular_velocity_impulse(motions, a, neg(scale(axis, delta)));
    apply_angular_velocity_impulse(motions, b, scale(axis, delta));
}

/// Precomputed 3x3 linear point block for equality point constraints.
#[derive(Clone, Copy, Debug)]
pub(super) struct PointBlock {
    a: usize,
    b: usize,
    arm_a: [f64; 3],
    arm_b: [f64; 3],
    /// Moving world-target anchor velocities for `a`/`b` (zero for dynamic and
    /// fixed endpoints).
    offset_a: [f64; 3],
    offset_b: [f64; 3],
    k_inv: Matrix,
    bias: [f64; 3],
}

impl PointBlock {
    #[allow(clippy::too_many_arguments)]
    fn new(
        motions: &[Motion3],
        a: usize,
        b: usize,
        arm_a: [f64; 3],
        arm_b: [f64; 3],
        offset_a: [f64; 3],
        offset_b: [f64; 3],
        error: [f64; 3],
        beta_over_dt: f64,
    ) -> Option<Self> {
        let k = point_effective_mass(motions, a, b, arm_a, arm_b);
        let k_inv = mat3_inv(k, MATRIX_SOLVE_TOLERANCE)?;
        Some(Self {
            a,
            b,
            arm_a,
            arm_b,
            offset_a,
            offset_b,
            k_inv,
            bias: scale(error, beta_over_dt),
        })
    }

    fn solve(&self, motions: &mut [Motion3]) -> bool {
        if motions[self.a].sleeping || motions[self.b].sleeping {
            return false;
        }
        let velocity_a =
            add_offset_velocity(motions[self.a].point_velocity(self.arm_a), self.offset_a);
        let velocity_b =
            add_offset_velocity(motions[self.b].point_velocity(self.arm_b), self.offset_b);
        let relative = sub(velocity_a, velocity_b);
        let lambda = mat3_apply(self.k_inv, neg(add(relative, self.bias)));
        if lambda.iter().all(|value| *value == 0.0) || !finite3(lambda) {
            return false;
        }
        apply_velocity_impulse_at(motions, self.a, self.arm_a, lambda);
        apply_velocity_impulse_at(motions, self.b, self.arm_b, neg(lambda));
        true
    }
}

/// Precomputed 6x6 block for a rigid weld: linear impulse `P` at the two
/// anchors and angular impulse `L` about the centres of mass are solved
/// together, so anchor coincidence and orientation locking are an exact
/// mass-metric projection. Solving them as one block keeps alternating
/// projection with a hinge or another joint on the same body convergent.
#[derive(Clone, Copy, Debug)]
pub(super) struct WeldBlock {
    a: usize,
    b: usize,
    arm_a: [f64; 3],
    arm_b: [f64; 3],
    /// Moving world-target anchor and frame velocities for `a`/`b` (zero for
    /// dynamic and fixed endpoints).
    offset_a: [f64; 3],
    offset_b: [f64; 3],
    angular_offset_a: [f64; 3],
    angular_offset_b: [f64; 3],
    /// Row-major 6x6 effective mass matrix for unknowns `[P, L]`.
    k: [f64; 36],
    bias_anchor: [f64; 3],
    bias_orientation: [f64; 3],
}

impl WeldBlock {
    #[allow(clippy::too_many_arguments)]
    fn new(
        motions: &[Motion3],
        a: usize,
        b: usize,
        arm_a: [f64; 3],
        arm_b: [f64; 3],
        offset_a: [f64; 3],
        offset_b: [f64; 3],
        angular_offset_a: [f64; 3],
        angular_offset_b: [f64; 3],
        anchor_error: [f64; 3],
        orientation_error: [f64; 3],
        beta_over_dt: f64,
    ) -> Option<Self> {
        let inverse_a = motions[a].inverse_inertia_world();
        let inverse_b = motions[b].inverse_inertia_world();
        let point = point_effective_mass(motions, a, b, arm_a, arm_b);
        let angular = mat3_add(inverse_a, inverse_b);
        // Cross block `B`: `(I_a^-1 L) x arm_a + (I_b^-1 L) x arm_b`.
        let cross_block: Matrix = std::array::from_fn(|row| {
            std::array::from_fn(|column| {
                let mut unit = [0.0; 3];
                unit[column] = 1.0;
                let term_a = cross(mat3_apply(inverse_a, unit), arm_a);
                let term_b = cross(mat3_apply(inverse_b, unit), arm_b);
                term_a[row] + term_b[row]
            })
        });
        let mut k = [0.0_f64; 36];
        for row in 0..3 {
            for column in 0..3 {
                k[row * 6 + column] = point[row][column];
                k[row * 6 + 3 + column] = cross_block[row][column];
                k[(3 + row) * 6 + column] = cross_block[column][row];
                k[(3 + row) * 6 + 3 + column] = angular[row][column];
            }
        }
        if k.iter().any(|value| !value.is_finite()) {
            return None;
        }
        Some(Self {
            a,
            b,
            arm_a,
            arm_b,
            offset_a,
            offset_b,
            angular_offset_a,
            angular_offset_b,
            k,
            bias_anchor: scale(anchor_error, beta_over_dt),
            bias_orientation: scale(orientation_error, beta_over_dt),
        })
    }

    fn solve(&self, motions: &mut [Motion3]) -> bool {
        if motions[self.a].sleeping || motions[self.b].sleeping {
            return false;
        }
        let velocity_a =
            add_offset_velocity(motions[self.a].point_velocity(self.arm_a), self.offset_a);
        let velocity_b =
            add_offset_velocity(motions[self.b].point_velocity(self.arm_b), self.offset_b);
        let relative_anchor = sub(velocity_a, velocity_b);
        let relative_angular = sub(
            add(motions[self.a].angular_velocity, self.angular_offset_a),
            add(motions[self.b].angular_velocity, self.angular_offset_b),
        );
        let mut rhs = [0.0_f64; 6];
        for axis in 0..3 {
            // Anchor relative velocity should become `-bias_anchor`; the
            // relative angular velocity should become `+bias_orientation`
            // (a rotates toward b by the error rotation).
            rhs[axis] = -(relative_anchor[axis] + self.bias_anchor[axis]);
            rhs[3 + axis] = self.bias_orientation[axis] - relative_angular[axis];
        }
        let mut matrix = self.k;
        if !gauss_pivoted_solve_in_place(&mut matrix, &mut rhs, 6, 1e-15) {
            return false;
        }
        let linear = [rhs[0], rhs[1], rhs[2]];
        let angular = [rhs[3], rhs[4], rhs[5]];
        if !finite3(linear) || !finite3(angular) {
            return false;
        }
        if linear == [0.0; 3] && angular == [0.0; 3] {
            return false;
        }
        apply_velocity_impulse_at(motions, self.a, self.arm_a, linear);
        apply_velocity_impulse_at(motions, self.b, self.arm_b, neg(linear));
        apply_angular_velocity_impulse(motions, self.a, angular);
        apply_angular_velocity_impulse(motions, self.b, neg(angular));
        true
    }
}

/// Accumulated unilateral hinge limit constraint.
#[derive(Clone, Copy, Debug)]
pub(super) struct HingeLimitState {
    /// `-1.0` for an upper limit (`accumulated <= 0`), `+1.0` for a lower
    /// limit (`accumulated >= 0`).
    sign: f64,
    desired: f64,
    accumulated: f64,
}

/// Accumulated hinge velocity motor.
#[derive(Clone, Copy, Debug)]
pub(super) struct HingeMotorState {
    target: f64,
    max_impulse: f64,
    accumulated: f64,
}

/// Per-joint velocity constraint state assembled at the current pose.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Copy, Debug)]
pub(super) enum JointVelocityState {
    Distance {
        a: usize,
        b: usize,
        arm_a: [f64; 3],
        arm_b: [f64; 3],
        /// Moving world-target anchor velocities for `a`/`b`.
        offset_a: [f64; 3],
        offset_b: [f64; 3],
        normal: [f64; 3],
        k: f64,
        target: f64,
        accumulated: f64,
        max_impulse: Option<f64>,
    },
    Fixed {
        point: Option<PointBlock>,
        weld: Option<WeldBlock>,
    },
    Hinge {
        a: usize,
        b: usize,
        point: Option<PointBlock>,
        axis_basis: [[f64; 3]; 2],
        axis_k: [f64; 2],
        axis_bias: [f64; 2],
        hinge_axis: [f64; 3],
        k_axis: f64,
        /// Moving world-target frame angular velocities for `a`/`b`.
        angular_offset_a: [f64; 3],
        angular_offset_b: [f64; 3],
        limits: [HingeLimitState; 2],
        limit_count: usize,
        motor: Option<HingeMotorState>,
    },
}

// ---------------------------------------------------------------------------
// Position projection helpers
// ---------------------------------------------------------------------------

/// Applies a linear COM shift and a world-frame rotation vector to a motion
/// slot, updating the body origin and validating the result.
fn apply_position_delta(
    motions: &mut [Motion3],
    index: usize,
    linear: [f64; 3],
    angular: [f64; 3],
) -> Result<(), OrientedJoints3dError> {
    if index == WORLD {
        return Ok(());
    }
    let motion = &mut motions[index];
    motion.com = add(motion.com, linear);
    if angular != [0.0, 0.0, 0.0] {
        motion.orientation = advance_orientation(motion.orientation, angular, 1.0)
            .ok_or(OrientedJoints3dError::InvalidBody)?;
    }
    motion.center = sub(
        motion.com,
        quat_rotate(motion.orientation, motion.com_local),
    );
    if !motion.valid(true) {
        return Err(OrientedJoints3dError::InvalidBody);
    }
    Ok(())
}

/// Applies a positional impulse `impulse` at `arm` from the body's centre of
/// mass: `dx = inv_m * impulse`, `dtheta = I^-1 (arm x impulse)`.
fn apply_position_impulse_at(
    motions: &mut [Motion3],
    index: usize,
    arm: [f64; 3],
    impulse: [f64; 3],
) -> Result<(), OrientedJoints3dError> {
    if index == WORLD {
        return Ok(());
    }
    let motion = motions[index];
    let linear = scale(impulse, motion.inv_mass);
    let angular = motion.apply_inverse_inertia(cross(arm, impulse));
    apply_position_delta(motions, index, linear, angular)
}

/// Applies `+lambda` at `arm_a` to `a` and `-lambda` at `arm_b` to `b`.
fn apply_point_position_impulse(
    motions: &mut [Motion3],
    a: usize,
    b: usize,
    arm_a: [f64; 3],
    arm_b: [f64; 3],
    lambda: [f64; 3],
) -> Result<(), OrientedJoints3dError> {
    apply_position_impulse_at(motions, a, arm_a, lambda)?;
    apply_position_impulse_at(motions, b, arm_b, neg(lambda))
}

/// Rotates a body pose rigidly about a world-space `pivot` by the rotation
/// vector `rotation`, keeping any point of the body currently at the pivot
/// fixed. Used by hinge projection so axis alignment and angular limits never
/// disturb anchor coincidence.
fn rotate_pose_about_pivot(
    motions: &mut [Motion3],
    index: usize,
    pivot: [f64; 3],
    rotation: [f64; 3],
) -> Result<(), OrientedJoints3dError> {
    if index == WORLD {
        return Ok(());
    }
    let angle = norm(rotation);
    if !angle.is_finite() {
        return Err(OrientedJoints3dError::InvalidBody);
    }
    if angle == 0.0 {
        return Ok(());
    }
    let axis = scale(rotation, angle.recip());
    let delta = quat_from_axis_angle(axis, angle).ok_or(OrientedJoints3dError::InvalidBody)?;
    let motion = &mut motions[index];
    motion.com = add(pivot, quat_rotate(delta, sub(motion.com, pivot)));
    motion.orientation = quat_normalize(quat_mul(delta, motion.orientation))
        .ok_or(OrientedJoints3dError::InvalidBody)?;
    motion.center = sub(
        motion.com,
        quat_rotate(motion.orientation, motion.com_local),
    );
    if !motion.valid(true) {
        return Err(OrientedJoints3dError::InvalidBody);
    }
    Ok(())
}

/// Solves the 3x3 point position error `c = anchor_a - anchor_b` and applies
/// the correction. Returns whether a non-trivial correction was applied.
fn project_point_error(
    motions: &mut [Motion3],
    a: usize,
    b: usize,
    arm_a: [f64; 3],
    arm_b: [f64; 3],
    error: [f64; 3],
) -> Result<bool, OrientedJoints3dError> {
    if norm(error) <= POSITION_EPSILON {
        return Ok(false);
    }
    let k = point_effective_mass(motions, a, b, arm_a, arm_b);
    let Some(k_inv) = mat3_inv(k, MATRIX_SOLVE_TOLERANCE) else {
        return Ok(false);
    };
    let lambda = mat3_apply(k_inv, neg(error));
    if !finite3(lambda) {
        return Ok(false);
    }
    apply_point_position_impulse(motions, a, b, arm_a, arm_b, lambda)?;
    Ok(true)
}

/// Distance direction fallback when the anchors coincide.
#[allow(clippy::too_many_arguments)]
fn distance_direction(
    motions: &[Motion3],
    a: usize,
    b: usize,
    arm_a: [f64; 3],
    arm_b: [f64; 3],
    offset_a: [f64; 3],
    offset_b: [f64; 3],
    delta: [f64; 3],
    dist: f64,
) -> [f64; 3] {
    if dist > POSITION_EPSILON {
        return scale(delta, dist.recip());
    }
    let relative = sub(
        add_offset_velocity(motions[a].point_velocity(arm_a), offset_a),
        add_offset_velocity(motions[b].point_velocity(arm_b), offset_b),
    );
    normalize_or(relative, [0.0, 1.0, 0.0])
}

// ---------------------------------------------------------------------------
// Spring forces
// ---------------------------------------------------------------------------

/// Applies Hookean spring-damper impulses for soft distance joints at the
/// start-of-step pose and velocities. Rigid distance joints are handled by the
/// velocity and projection passes.
///
/// All spring forces are evaluated against the same start-of-step velocities
/// before any impulse is applied (two-pass): applying spring impulses
/// sequentially would let an earlier spring's impulse enter a later spring's
/// damping term, creating order-dependent spurious equilibria in spring chains
/// and two-bob systems.
pub(super) fn apply_spring_forces(world: &mut World, dt: f64) -> Result<(), OrientedJoints3dError> {
    let joint_count = world.joints.len();
    let mut impulses: Vec<(usize, usize, [f64; 3], [f64; 3], [f64; 3])> =
        Vec::with_capacity(joint_count);
    for index in 0..joint_count {
        let joint = world.joints[index];
        let ResolvedKind::Distance {
            rest_length,
            stiffness,
            damping,
            max_force,
        } = joint.kind
        else {
            continue;
        };
        if stiffness == 0.0 || max_force == Some(0.0) {
            continue;
        }
        let a = joint.a.motion;
        let b = joint.b.motion;
        if (a != WORLD && world.motions[a].sleeping) || (b != WORLD && world.motions[b].sleeping) {
            continue;
        }
        let (anchor_a, _, arm_a) = endpoint_state(&world.motions, &joint.a);
        let (anchor_b, _, arm_b) = endpoint_state(&world.motions, &joint.b);
        let offset_a = endpoint_offset_velocity(&joint.a);
        let offset_b = endpoint_offset_velocity(&joint.b);
        let delta = sub(anchor_a, anchor_b);
        let dist = norm(delta);
        if !dist.is_finite() {
            return Err(OrientedJoints3dError::InvalidBody);
        }
        let normal = distance_direction(
            &world.motions,
            a,
            b,
            arm_a,
            arm_b,
            offset_a,
            offset_b,
            delta,
            dist,
        );
        let relative_velocity = sub(
            add_offset_velocity(world.motions[a].point_velocity(arm_a), offset_a),
            add_offset_velocity(world.motions[b].point_velocity(arm_b), offset_b),
        );
        let radial_velocity = dot(relative_velocity, normal);
        let extension = dist - rest_length;
        let mut force = -stiffness * extension - damping * radial_velocity;
        if let Some(cap) = max_force {
            force = force.clamp(-cap, cap);
        }
        if !force.is_finite() {
            return Err(OrientedJoints3dError::InvalidBody);
        }
        let impulse = scale(normal, force * dt);
        if !finite3(impulse) {
            return Err(OrientedJoints3dError::InvalidBody);
        }
        if impulse != [0.0, 0.0, 0.0] {
            impulses.push((a, b, arm_a, arm_b, impulse));
        }
    }
    for (a, b, arm_a, arm_b, impulse) in impulses {
        apply_velocity_impulse_at(&mut world.motions, a, arm_a, impulse);
        apply_velocity_impulse_at(&mut world.motions, b, arm_b, neg(impulse));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Velocity constraint assembly and solving
// ---------------------------------------------------------------------------

/// Builds the joint velocity constraints at the current (post-projection)
/// pose.
#[allow(clippy::too_many_lines)]
pub(super) fn build_velocity_constraints(world: &World, dt: f64) -> Vec<JointVelocityState> {
    let beta_over_dt = JOINT_BAUMGARTE / dt;
    let limit_over_dt = LIMIT_BAUMGARTE / dt;
    let mut states = Vec::with_capacity(world.joints.len());
    for joint in &world.joints {
        let (anchor_a, frame_a, arm_a) = endpoint_state(&world.motions, &joint.a);
        let (anchor_b, frame_b, arm_b) = endpoint_state(&world.motions, &joint.b);
        let a = joint.a.motion;
        let b = joint.b.motion;
        let offset_a = endpoint_offset_velocity(&joint.a);
        let offset_b = endpoint_offset_velocity(&joint.b);
        let angular_offset_a = endpoint_offset_angular_velocity(&joint.a);
        let angular_offset_b = endpoint_offset_angular_velocity(&joint.b);
        match joint.kind {
            ResolvedKind::Distance {
                rest_length,
                stiffness,
                max_force,
                ..
            } => {
                if stiffness != 0.0 || max_force == Some(0.0) {
                    continue;
                }
                let delta = sub(anchor_a, anchor_b);
                let dist = norm(delta);
                let normal = distance_direction(
                    &world.motions,
                    a,
                    b,
                    arm_a,
                    arm_b,
                    offset_a,
                    offset_b,
                    delta,
                    dist,
                );
                let extension = dist - rest_length;
                let k = radial_effective_mass(&world.motions, a, b, arm_a, arm_b, normal);
                if !(k.is_finite() && k > 0.0) {
                    continue;
                }
                states.push(JointVelocityState::Distance {
                    a,
                    b,
                    arm_a,
                    arm_b,
                    offset_a,
                    offset_b,
                    normal,
                    k,
                    target: -beta_over_dt * extension,
                    accumulated: 0.0,
                    max_impulse: max_force.map(|cap| cap * dt),
                });
            }
            ResolvedKind::Fixed { lock_orientation } => {
                let error = sub(anchor_a, anchor_b);
                let (point, weld) = if lock_orientation {
                    let relative = quat_mul(frame_b, quat_conjugate(frame_a));
                    let orientation_error = rotation_vector(relative);
                    let weld = WeldBlock::new(
                        &world.motions,
                        a,
                        b,
                        arm_a,
                        arm_b,
                        offset_a,
                        offset_b,
                        angular_offset_a,
                        angular_offset_b,
                        error,
                        orientation_error,
                        beta_over_dt,
                    );
                    (None, weld)
                } else {
                    (
                        PointBlock::new(
                            &world.motions,
                            a,
                            b,
                            arm_a,
                            arm_b,
                            offset_a,
                            offset_b,
                            error,
                            beta_over_dt,
                        ),
                        None,
                    )
                };
                if point.is_some() || weld.is_some() {
                    states.push(JointVelocityState::Fixed { point, weld });
                }
            }
            ResolvedKind::Hinge {
                axis_a,
                axis_b,
                limits,
                motor,
                reference_angle,
            } => {
                let error = sub(anchor_a, anchor_b);
                let point = PointBlock::new(
                    &world.motions,
                    a,
                    b,
                    arm_a,
                    arm_b,
                    offset_a,
                    offset_b,
                    error,
                    beta_over_dt,
                );
                let (world_axis_a, perp_a) = hinge_frame_axes(frame_a, axis_a);
                let (world_axis_b, perp_b) = hinge_frame_axes(frame_b, axis_b);
                let hinge_axis = shared_hinge_axis(world_axis_a, world_axis_b);
                let mut alignment = cross(world_axis_a, world_axis_b);
                alignment = sub(alignment, scale(hinge_axis, dot(alignment, hinge_axis)));
                let (t1, t2) = super::contacts::tangent_basis(hinge_axis);
                let axis_basis = [t1, t2];
                let axis_k = [
                    angular_effective_mass(&world.motions, a, b, t1),
                    angular_effective_mass(&world.motions, a, b, t2),
                ];
                let axis_bias = [
                    dot(alignment, t1) * beta_over_dt,
                    dot(alignment, t2) * beta_over_dt,
                ];
                let k_axis = angular_effective_mass(&world.motions, a, b, hinge_axis);
                if !(k_axis.is_finite() && k_axis > 0.0) {
                    continue;
                }
                let mut limit_states = [HingeLimitState {
                    sign: 0.0,
                    desired: 0.0,
                    accumulated: 0.0,
                }; 2];
                let mut limit_count = 0usize;
                if let Some(limits) = limits {
                    let raw = raw_hinge_angle(perp_a, perp_b, hinge_axis);
                    let angle = wrap_angle(raw - reference_angle);
                    if angle >= limits.max - LIMIT_SLOP {
                        let violation = (angle - limits.max).max(0.0);
                        limit_states[limit_count] = HingeLimitState {
                            sign: -1.0,
                            desired: -limit_over_dt * violation,
                            accumulated: 0.0,
                        };
                        limit_count += 1;
                    }
                    if angle <= limits.min + LIMIT_SLOP {
                        let violation = (limits.min - angle).max(0.0);
                        limit_states[limit_count] = HingeLimitState {
                            sign: 1.0,
                            desired: limit_over_dt * violation,
                            accumulated: 0.0,
                        };
                        limit_count += 1;
                    }
                }
                let motor_state = motor.and_then(|motor| {
                    (motor.max_torque > 0.0).then_some(HingeMotorState {
                        target: motor.target_velocity,
                        max_impulse: motor.max_torque * dt,
                        accumulated: 0.0,
                    })
                });
                states.push(JointVelocityState::Hinge {
                    a,
                    b,
                    point,
                    axis_basis,
                    axis_k,
                    axis_bias,
                    hinge_axis,
                    k_axis,
                    angular_offset_a,
                    angular_offset_b,
                    limits: limit_states,
                    limit_count,
                    motor: motor_state,
                });
            }
        }
    }
    states
}

fn solve_distance(motions: &mut [Motion3], state: &mut JointVelocityState) -> bool {
    let JointVelocityState::Distance {
        a,
        b,
        arm_a,
        arm_b,
        offset_a,
        offset_b,
        normal,
        k,
        target,
        accumulated,
        max_impulse,
    } = state
    else {
        return false;
    };
    if motions[*a].sleeping || motions[*b].sleeping {
        return false;
    }
    let velocity_a = add_offset_velocity(motions[*a].point_velocity(*arm_a), *offset_a);
    let velocity_b = add_offset_velocity(motions[*b].point_velocity(*arm_b), *offset_b);
    let radial = dot(sub(velocity_a, velocity_b), *normal);
    let raw = (*target - radial) / *k;
    let next = match *max_impulse {
        Some(limit) => (*accumulated + raw).clamp(-limit, limit),
        None => *accumulated + raw,
    };
    let delta = next - *accumulated;
    let changed = delta != 0.0 && delta.is_finite();
    if changed {
        let impulse = scale(*normal, delta);
        apply_velocity_impulse_at(motions, *a, *arm_a, impulse);
        apply_velocity_impulse_at(motions, *b, *arm_b, neg(impulse));
    }
    *accumulated = next;
    changed
}

fn solve_hinge(motions: &mut [Motion3], state: &mut JointVelocityState) -> bool {
    let JointVelocityState::Hinge {
        a,
        b,
        point,
        axis_basis,
        axis_k,
        axis_bias,
        hinge_axis,
        k_axis,
        angular_offset_a,
        angular_offset_b,
        limits,
        limit_count,
        motor,
    } = state
    else {
        return false;
    };
    let a = *a;
    let b = *b;
    let hinge_axis = *hinge_axis;
    let k_axis = *k_axis;
    let angular_offset_a = *angular_offset_a;
    let angular_offset_b = *angular_offset_b;
    if motions[a].sleeping || motions[b].sleeping {
        return false;
    }
    let mut changed = false;
    if let Some(point) = point.as_ref() {
        changed |= point.solve(motions);
    }
    for index in 0..2 {
        let direction = axis_basis[index];
        let relative = dot(
            sub(
                add_offset_velocity(motions[a].angular_velocity, angular_offset_a),
                add_offset_velocity(motions[b].angular_velocity, angular_offset_b),
            ),
            direction,
        );
        let lambda = (axis_bias[index] - relative) / axis_k[index];
        if lambda != 0.0 && lambda.is_finite() {
            apply_angular_velocity_impulse(motions, a, scale(direction, lambda));
            apply_angular_velocity_impulse(motions, b, scale(direction, -lambda));
            changed = true;
        }
    }
    if let Some(motor) = motor.as_mut() {
        let relative = dot(
            sub(
                add_offset_velocity(motions[b].angular_velocity, angular_offset_b),
                add_offset_velocity(motions[a].angular_velocity, angular_offset_a),
            ),
            hinge_axis,
        );
        let raw = (motor.target - relative) / k_axis;
        let next = (motor.accumulated + raw).clamp(-motor.max_impulse, motor.max_impulse);
        let delta = next - motor.accumulated;
        if delta != 0.0 && delta.is_finite() {
            apply_hinge_impulse(motions, a, b, hinge_axis, delta);
            changed = true;
        }
        motor.accumulated = next;
    }
    for limit in limits.iter_mut().take(*limit_count) {
        let relative = dot(
            sub(
                add_offset_velocity(motions[b].angular_velocity, angular_offset_b),
                add_offset_velocity(motions[a].angular_velocity, angular_offset_a),
            ),
            hinge_axis,
        );
        let raw = (limit.desired - relative) / k_axis;
        let next = if limit.sign < 0.0 {
            (limit.accumulated + raw).min(0.0)
        } else {
            (limit.accumulated + raw).max(0.0)
        };
        let delta = next - limit.accumulated;
        if delta != 0.0 && delta.is_finite() {
            apply_hinge_impulse(motions, a, b, hinge_axis, delta);
            changed = true;
        }
        limit.accumulated = next;
    }
    changed
}

/// Runs one projected Gauss-Seidel pass over all joint velocity constraints.
/// Returns `true` when any impulse changed.
pub(super) fn solve_joints_once(world: &mut World, states: &mut [JointVelocityState]) -> bool {
    let mut changed = false;
    for state in states.iter_mut() {
        match state {
            JointVelocityState::Distance { .. } => {
                changed |= solve_distance(&mut world.motions, state);
            }
            JointVelocityState::Fixed { point, weld } => {
                if let Some(weld) = weld {
                    changed |= weld.solve(&mut world.motions);
                }
                if let Some(point) = point {
                    changed |= point.solve(&mut world.motions);
                }
            }
            JointVelocityState::Hinge { .. } => {
                changed |= solve_hinge(&mut world.motions, state);
            }
        }
    }
    changed
}

// ---------------------------------------------------------------------------
// Position projection
// ---------------------------------------------------------------------------

/// Runs one joint position-projection pass over all joints in slice order.
/// Returns `true` when any body pose was corrected.
#[allow(clippy::too_many_lines)]
pub(super) fn project_joints_once(world: &mut World) -> Result<bool, OrientedJoints3dError> {
    let joint_count = world.joints.len();
    let mut corrected = false;
    for index in 0..joint_count {
        let joint: ResolvedJoint = world.joints[index];
        let a = joint.a.motion;
        let b = joint.b.motion;
        if (a != WORLD && world.motions[a].sleeping) || (b != WORLD && world.motions[b].sleeping) {
            continue;
        }
        match joint.kind {
            ResolvedKind::Distance {
                rest_length,
                stiffness,
                max_force,
                ..
            } => {
                // Only unlimited hard distance constraints are projected;
                // finite force caps are resolved by the clamped velocity
                // constraint, and springs apply forces only.
                if stiffness != 0.0 || max_force.is_some() {
                    continue;
                }
                let (anchor_a, _, arm_a) = endpoint_state(&world.motions, &joint.a);
                let (anchor_b, _, arm_b) = endpoint_state(&world.motions, &joint.b);
                let a = joint.a.motion;
                let b = joint.b.motion;
                let delta = sub(anchor_a, anchor_b);
                let dist = norm(delta);
                if !dist.is_finite() {
                    return Err(OrientedJoints3dError::InvalidBody);
                }
                let error = dist - rest_length;
                if error.abs() <= POSITION_EPSILON
                    || (rest_length == 0.0 && dist <= POSITION_EPSILON)
                {
                    continue;
                }
                let normal = distance_direction(
                    &world.motions,
                    a,
                    b,
                    arm_a,
                    arm_b,
                    endpoint_offset_velocity(&joint.a),
                    endpoint_offset_velocity(&joint.b),
                    delta,
                    dist,
                );
                let k = radial_effective_mass(&world.motions, a, b, arm_a, arm_b, normal);
                if !(k.is_finite() && k > 0.0) {
                    continue;
                }
                let lambda = -error / k;
                if !lambda.is_finite() || lambda == 0.0 {
                    continue;
                }
                let impulse = scale(normal, lambda);
                apply_position_impulse_at(&mut world.motions, a, arm_a, impulse)?;
                apply_position_impulse_at(&mut world.motions, b, arm_b, neg(impulse))?;
                corrected = true;
            }
            ResolvedKind::Fixed { lock_orientation } => {
                let a = joint.a.motion;
                let b = joint.b.motion;
                if lock_orientation {
                    // Rotate the less-connected body onto the other about its
                    // own centre of mass, then translate only that body to
                    // close the anchor offset. This satisfies the weld exactly
                    // in one pass and leaves the other body (and any hinge,
                    // contact or world anchor attached to it) untouched.
                    let rotate_b = if a == WORLD {
                        true
                    } else if b == WORLD {
                        false
                    } else {
                        world.joint_degrees[b] <= world.joint_degrees[a]
                    };
                    let (_, frame_a, _) = endpoint_state(&world.motions, &joint.a);
                    let (_, frame_b, _) = endpoint_state(&world.motions, &joint.b);
                    let relative = quat_mul(frame_b, quat_conjugate(frame_a));
                    let error = rotation_vector(relative);
                    if norm(error) > POSITION_EPSILON {
                        if rotate_b {
                            apply_position_delta(&mut world.motions, b, [0.0; 3], neg(error))?;
                        } else {
                            apply_position_delta(&mut world.motions, a, [0.0; 3], error)?;
                        }
                        corrected = true;
                    }
                    let (anchor_a, _, _) = endpoint_state(&world.motions, &joint.a);
                    let (anchor_b, _, _) = endpoint_state(&world.motions, &joint.b);
                    let offset = sub(anchor_a, anchor_b);
                    if norm(offset) > POSITION_EPSILON {
                        if rotate_b {
                            apply_position_delta(&mut world.motions, b, offset, [0.0; 3])?;
                        } else {
                            apply_position_delta(&mut world.motions, a, neg(offset), [0.0; 3])?;
                        }
                        corrected = true;
                    }
                } else {
                    let (anchor_a, _, arm_a) = endpoint_state(&world.motions, &joint.a);
                    let (anchor_b, _, arm_b) = endpoint_state(&world.motions, &joint.b);
                    corrected |= project_point_error(
                        &mut world.motions,
                        a,
                        b,
                        arm_a,
                        arm_b,
                        sub(anchor_a, anchor_b),
                    )?;
                }
            }
            ResolvedKind::Hinge {
                axis_a,
                axis_b,
                limits,
                reference_angle,
                ..
            } => {
                let a = joint.a.motion;
                let b = joint.b.motion;
                // Rotate and translate the less-connected dynamic body; a fixed
                // world endpoint never moves. Corrections therefore do not
                // disturb other joints attached to the other body.
                let rotate_b = if a == WORLD {
                    true
                } else if b == WORLD {
                    false
                } else {
                    world.joint_degrees[b] <= world.joint_degrees[a]
                };

                // 1. Anchor coincidence by translating the chosen body.
                let (anchor_a, _, _) = endpoint_state(&world.motions, &joint.a);
                let (anchor_b, _, _) = endpoint_state(&world.motions, &joint.b);
                let offset = sub(anchor_a, anchor_b);
                if norm(offset) > POSITION_EPSILON {
                    if rotate_b {
                        apply_position_delta(&mut world.motions, b, offset, [0.0; 3])?;
                    } else {
                        apply_position_delta(&mut world.motions, a, neg(offset), [0.0; 3])?;
                    }
                    corrected = true;
                }

                // The shared pivot is the (now coincident) anchor. Axis
                // alignment and angular limits rotate the chosen body about
                // this pivot, preserving anchor coincidence exactly.
                let pivot = endpoint_state(&world.motions, &joint.a).0;

                // 2. Axis alignment.
                let (_, frame_a, _) = endpoint_state(&world.motions, &joint.a);
                let (_, frame_b, _) = endpoint_state(&world.motions, &joint.b);
                let (axis_world_a, _) = hinge_frame_axes(frame_a, axis_a);
                let (axis_world_b, _) = hinge_frame_axes(frame_b, axis_b);
                if hinge_axes_antiparallel(axis_world_a, axis_world_b) {
                    return Err(OrientedJoints3dError::InvalidJoint);
                }
                let hinge_axis = shared_hinge_axis(axis_world_a, axis_world_b);
                let mut error = cross(axis_world_a, axis_world_b);
                error = sub(error, scale(hinge_axis, dot(error, hinge_axis)));
                if norm(error) > POSITION_EPSILON {
                    if rotate_b {
                        rotate_pose_about_pivot(&mut world.motions, b, pivot, neg(error))?;
                    } else {
                        rotate_pose_about_pivot(&mut world.motions, a, pivot, error)?;
                    }
                    corrected = true;
                }

                // 3. Hinge angle limits.
                if let Some(limits) = limits {
                    let (_, frame_a, _) = endpoint_state(&world.motions, &joint.a);
                    let (_, frame_b, _) = endpoint_state(&world.motions, &joint.b);
                    let (axis_world_a, perp_a) = hinge_frame_axes(frame_a, axis_a);
                    let (axis_world_b, perp_b) = hinge_frame_axes(frame_b, axis_b);
                    let hinge_axis = shared_hinge_axis(axis_world_a, axis_world_b);
                    let raw = raw_hinge_angle(perp_a, perp_b, hinge_axis);
                    let angle = wrap_angle(raw - reference_angle);
                    let correction = if angle > limits.max {
                        Some(limits.max - angle)
                    } else if angle < limits.min {
                        Some(limits.min - angle)
                    } else {
                        None
                    };
                    if let Some(delta_angle) = correction
                        && delta_angle.abs() > POSITION_EPSILON
                    {
                        if rotate_b {
                            rotate_pose_about_pivot(
                                &mut world.motions,
                                b,
                                pivot,
                                scale(hinge_axis, delta_angle),
                            )?;
                        } else {
                            rotate_pose_about_pivot(
                                &mut world.motions,
                                a,
                                pivot,
                                scale(hinge_axis, -delta_angle),
                            )?;
                        }
                        corrected = true;
                    }
                }
            }
        }
    }
    Ok(corrected)
}
