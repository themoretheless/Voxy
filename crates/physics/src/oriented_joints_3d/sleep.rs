//! Jointed-body sleep/wake analysis for the oriented 3D joint solver.
//!
//! Unjointed bodies keep the historical support-graph/contact-hull sleep model
//! in `solver.rs` (used unchanged when a scene has no joints). Joint scenes use
//! the island model here:
//!
//! - **Wake (`wake_step`)**: before each substep and after each advance, a body
//!   is woken if it already is awake, if its own residual speed exceeds
//!   [`SLEEP_LINEAR_VELOCITY_3D`], if a joint requires it (moving world anchor,
//!   active motor, violated limit or a rigid anchor/alignment/orientation error
//!   beyond the wake tolerance), if a soft-spring island has an unbalanced net
//!   force, or if it touches an awake body. Wake propagates through the combined
//!   joint + dynamic-contact graph (transitively): one awake body wakes its
//!   whole island, so sleeping bodies are always skipped consistently.
//! - **Sleep (`settle_jointed`)**: sleeping and awake candidates are grouped
//!   into combined islands over joint edges and dynamic-dynamic contacts. An
//!   island sleeps only when every member's post-solve residual speed is at
//!   most the equilibrium limit, every joint touching it is settled (anchors,
//!   alignment, limits and motors within tolerance; no moving world target),
//!   the island is held (a fixed world/static joint anchor or a contact
//!   supported and balanced body), every member is restful (non-jointed members
//!   keep the support/hull rule; jointed members may hang from a held joint
//!   chain), and any soft spring is balanced: per-member spring+gravity forces
//!   and spring torque for all-soft islands, or per rigid cluster for mixed
//!   rigid+spring islands (rigid world/static anchors carry any load; a
//!   contact-held cluster must have its load inside the contact friction cone
//!   with center of pressure inside the support hull; an unheld cluster must
//!   have zero external force and torque about its center of mass), plus the
//!   static-load probe.
//!
//! Sleep is immediate (zero-delay, deterministic): a restful island sleeps on
//! the first tick where the criteria hold, with hysteresis from the skipped
//! solving and the explicit wake rules rather than a persisted timer. This
//! keeps checkpoint continuation exact: the sleep decision depends only on the
//! current state and the sleeping bits stored in v8/v9/v10 checkpoints.
use super::contacts::ContactConstraint;
use super::joints::{endpoint_state, hinge_frame_axes, raw_hinge_angle, shared_hinge_axis};
use super::world::{EndpointBinding, ResolvedJoint, ResolvedKind, WORLD, World};
use super::{OrientedJoints3dError, SLEEP_LINEAR_VELOCITY_3D};
use crate::math::{add, cross, dot, norm, scale, sub};
use crate::oriented_3d::{quat_angle_between, quat_conjugate, quat_mul};
use std::f64::consts::PI;

/// Rigid-joint anchor tolerance for sleeping (world units).
const ANCHOR_SLEEP_TOLERANCE: f64 = 1e-3;
/// Rigid-joint anchor error above which a sleeping island is woken.
const ANCHOR_WAKE_TOLERANCE: f64 = 1e-2;
/// Hinge-axis alignment tolerance for sleeping.
const ALIGN_SLEEP_TOLERANCE: f64 = 1e-3;
/// Hinge-axis alignment error above which a sleeping island is woken.
const ALIGN_WAKE_TOLERANCE: f64 = 1e-2;
/// Weld orientation error (radians) for sleeping.
const ORIENT_SLEEP_TOLERANCE: f64 = 1e-3;
/// Weld orientation error (radians) above which a sleeping island is woken.
const ORIENT_WAKE_TOLERANCE: f64 = 1e-2;
/// Hinge limit slack for sleeping (radians).
const ANGLE_SLEEP_TOLERANCE: f64 = 1e-3;
/// Hinge limit violation above which a sleeping island is woken (radians).
const ANGLE_WAKE_TOLERANCE: f64 = 1e-2;
/// Motor target velocity below which an enabled motor is considered a brake.
const MOTOR_TARGET_TOLERANCE: f64 = 1e-6;
/// Residual soft-spring acceleration (times `dt`) that counts as balanced.
/// A spring must be close to equilibrium before an island may sleep; a loose
/// threshold would let an oscillating spring freeze at its turning point.
const SPRING_BALANCE_VELOCITY: f64 = 1e-3;

fn sleep_speed(motion: &super::world::Motion3) -> f64 {
    crate::oriented_3d::sleep_speed_3d(
        motion.velocity,
        motion.angular_velocity,
        motion.sleep_radius,
    )
}

/// True when a world endpoint carries platform motion (anchor or frame).
fn endpoint_moving(binding: &EndpointBinding) -> bool {
    binding.motion == WORLD
        && (binding.fixed_velocity != [0.0; 3] || binding.fixed_angular_velocity != [0.0; 3])
}

/// Anchor point velocity (world m/s) and angular velocity (world rad/s) of an
/// endpoint binding at the current motions.
fn endpoint_motion(
    motions: &[super::world::Motion3],
    binding: &EndpointBinding,
    arm: [f64; 3],
) -> ([f64; 3], [f64; 3]) {
    if binding.motion == WORLD {
        (binding.fixed_velocity, binding.fixed_angular_velocity)
    } else {
        (
            motions[binding.motion].point_velocity(arm),
            motions[binding.motion].angular_velocity,
        )
    }
}

fn wrap_angle(mut angle: f64) -> f64 {
    while angle > PI {
        angle -= 2.0 * PI;
    }
    while angle <= -PI {
        angle += 2.0 * PI;
    }
    angle
}

/// Whether one joint is at rest within the sleep (`strict`) or wake tolerance.
///
/// Rigid joints require anchor coincidence, relative anchor velocity and (for
/// weld/hinge) orientation/axis/limit/motor conditions within tolerance.
/// Soft distance springs require only their relative radial velocity to be low;
/// their force balance is checked at island level by
/// [`island_spring_imbalance`]. Moving world targets, active motors and
/// violated limits are never settled.
#[allow(clippy::too_many_lines)]
fn joint_settled(world: &World, joint: &ResolvedJoint, strict: bool) -> bool {
    let anchor_tolerance = if strict {
        ANCHOR_SLEEP_TOLERANCE
    } else {
        ANCHOR_WAKE_TOLERANCE
    };
    let align_tolerance = if strict {
        ALIGN_SLEEP_TOLERANCE
    } else {
        ALIGN_WAKE_TOLERANCE
    };
    let orient_tolerance = if strict {
        ORIENT_SLEEP_TOLERANCE
    } else {
        ORIENT_WAKE_TOLERANCE
    };
    let angle_tolerance = if strict {
        ANGLE_SLEEP_TOLERANCE
    } else {
        ANGLE_WAKE_TOLERANCE
    };
    let relative_velocity_tolerance = if strict {
        2.0 * SLEEP_LINEAR_VELOCITY_3D
    } else {
        4.0 * SLEEP_LINEAR_VELOCITY_3D
    };
    if endpoint_moving(&joint.a) || endpoint_moving(&joint.b) {
        return false;
    }
    let (anchor_a, frame_a, arm_a) = endpoint_state(&world.motions, &joint.a);
    let (anchor_b, frame_b, arm_b) = endpoint_state(&world.motions, &joint.b);
    let (velocity_a, omega_a) = endpoint_motion(&world.motions, &joint.a, arm_a);
    let (velocity_b, omega_b) = endpoint_motion(&world.motions, &joint.b, arm_b);
    let relative_velocity = sub(velocity_a, velocity_b);
    let radius = {
        let radius_a = if joint.a.motion == WORLD {
            0.0
        } else {
            world.motions[joint.a.motion].sleep_radius
        };
        let radius_b = if joint.b.motion == WORLD {
            0.0
        } else {
            world.motions[joint.b.motion].sleep_radius
        };
        radius_a.max(radius_b).max(1e-3)
    };
    let relative_angular = norm(sub(omega_a, omega_b));
    let anchor_error = norm(sub(anchor_a, anchor_b));
    match joint.kind {
        ResolvedKind::Distance {
            rest_length: _,
            stiffness,
            max_force,
            ..
        } => {
            if relative_velocity_tolerance < norm(relative_velocity) {
                return false;
            }
            if stiffness == 0.0 && max_force != Some(0.0) && anchor_error > anchor_tolerance {
                return false;
            }
            // Soft springs may be extended at equilibrium; island force balance
            // and residual velocities decide whether they can sleep/wake.
            true
        }
        ResolvedKind::Fixed { lock_orientation } => {
            if anchor_error > anchor_tolerance {
                return false;
            }
            if norm(relative_velocity) > relative_velocity_tolerance {
                return false;
            }
            if lock_orientation {
                let relative = quat_mul(frame_b, quat_conjugate(frame_a));
                if quat_angle_between(relative, [0.0, 0.0, 0.0, 1.0]) > orient_tolerance {
                    return false;
                }
                if relative_angular * radius > relative_velocity_tolerance {
                    return false;
                }
            }
            true
        }
        ResolvedKind::Hinge {
            axis_a,
            axis_b,
            limits,
            motor,
            reference_angle,
        } => {
            if anchor_error > anchor_tolerance {
                return false;
            }
            if norm(relative_velocity) > relative_velocity_tolerance {
                return false;
            }
            let (world_axis_a, perp_a) = hinge_frame_axes(frame_a, axis_a);
            let (world_axis_b, perp_b) = hinge_frame_axes(frame_b, axis_b);
            if norm(cross(world_axis_a, world_axis_b)) > align_tolerance {
                return false;
            }
            let hinge_axis = shared_hinge_axis(world_axis_a, world_axis_b);
            if let Some(limits) = limits {
                let raw = raw_hinge_angle(perp_a, perp_b, hinge_axis);
                let angle = wrap_angle(raw - reference_angle);
                if angle < limits.min - angle_tolerance || angle > limits.max + angle_tolerance {
                    return false;
                }
            }
            if let Some(motor) = motor
                && motor.max_torque > 0.0
            {
                if motor.target_velocity.abs() > MOTOR_TARGET_TOLERANCE {
                    return false;
                }
                // A zero-velocity motor is a hold brake: the relative angular
                // velocity about the hinge axis must have died out.
                let relative_axis = dot(sub(omega_b, omega_a), hinge_axis).abs();
                if relative_axis * radius > relative_velocity_tolerance {
                    return false;
                }
            } else if relative_angular * radius > relative_velocity_tolerance {
                // Free hinge: both sides may rotate together only when the
                // residual rim speeds are already below the sleep threshold;
                // a large relative spin means the joint is still moving.
                return false;
            }
            true
        }
    }
}

/// Builds the dynamic-dynamic joint adjacency and the moving-world seed list.
fn joint_graph(
    world: &World,
) -> (
    Vec<Vec<usize>>,
    Vec<Vec<(usize, [f64; 3], [f64; 3], [f64; 3])>>,
) {
    let count = world.motions.len();
    let mut adjacency = vec![Vec::new(); count];
    let mut seeds: Vec<Vec<(usize, [f64; 3], [f64; 3], [f64; 3])>> = vec![Vec::new(); count];
    for joint in &world.joints {
        let (a, b) = (joint.a.motion, joint.b.motion);
        if a != WORLD && b != WORLD {
            adjacency[a].push(b);
            adjacency[b].push(a);
        }
        for (dynamic, target) in [(&joint.a, &joint.b), (&joint.b, &joint.a)] {
            if dynamic.motion != WORLD && target.motion == WORLD && endpoint_moving(target) {
                seeds[dynamic.motion].push((
                    dynamic.motion,
                    target.fixed_anchor,
                    target.fixed_velocity,
                    target.fixed_angular_velocity,
                ));
            }
        }
    }
    for list in &mut adjacency {
        list.sort_unstable();
        list.dedup();
    }
    (adjacency, seeds)
}

/// Connected components over the supplied dynamic adjacency (indices start at
/// one; deterministic BFS in ascending motion order).
fn components(adjacency: &[Vec<usize>], count: usize) -> (Vec<usize>, Vec<Vec<usize>>) {
    let mut component = vec![usize::MAX; count];
    let mut members = Vec::new();
    for start in 1..count {
        if component[start] != usize::MAX {
            continue;
        }
        let id = members.len();
        let mut queue = vec![start];
        component[start] = id;
        let mut index = 0;
        while index < queue.len() {
            let current = queue[index];
            index += 1;
            for &next in &adjacency[current] {
                if next != WORLD && component[next] == usize::MAX {
                    component[next] = id;
                    queue.push(next);
                }
            }
        }
        queue.sort_unstable();
        members.push(queue);
    }
    (component, members)
}

/// Whether a joint transmits a rigid/structural reaction between its
/// endpoints (fixed weld, hinge, or hard/finite-capped distance constraint), as
/// opposed to a soft spring whose force is modelled explicitly.
fn rigid_joint_connects(joint: &ResolvedJoint) -> bool {
    match joint.kind {
        ResolvedKind::Fixed { .. } | ResolvedKind::Hinge { .. } => true,
        ResolvedKind::Distance {
            stiffness,
            max_force,
            ..
        } => stiffness == 0.0 && max_force != Some(0.0),
    }
}

/// One contact point touching a rigid cluster member, together with the world
/// direction of the external load the contact can carry (the normal reaction
/// sign resolved for the member's side) and the contact pair friction.
#[derive(Clone, Copy)]
struct ContactSupport {
    point: [f64; 3],
    load_direction: [f64; 3],
    friction: f64,
}

/// Distance from `point` to the counter-clockwise convex hull (0 when inside).
fn convex_hull_outside_distance(hull: &[[f64; 2]], point: [f64; 2]) -> f64 {
    match hull.len() {
        0 => f64::INFINITY,
        1 => libm::hypot(point[0] - hull[0][0], point[1] - hull[0][1]),
        2 => {
            let a = hull[0];
            let b = hull[1];
            let edge = [b[0] - a[0], b[1] - a[1]];
            let length_sq = edge[0] * edge[0] + edge[1] * edge[1];
            let parameter = if length_sq > 0.0 {
                (((point[0] - a[0]) * edge[0] + (point[1] - a[1]) * edge[1]) / length_sq)
                    .clamp(0.0, 1.0)
            } else {
                0.0
            };
            let closest = [a[0] + edge[0] * parameter, a[1] + edge[1] * parameter];
            libm::hypot(point[0] - closest[0], point[1] - closest[1])
        }
        _ => {
            let mut outside = 0.0_f64;
            for index in 0..hull.len() {
                let a = hull[index];
                let b = hull[(index + 1) % hull.len()];
                let edge = [b[0] - a[0], b[1] - a[1]];
                let relative = [point[0] - a[0], point[1] - a[1]];
                let side = edge[0] * relative[1] - edge[1] * relative[0];
                let length = libm::hypot(edge[0], edge[1]);
                if length > 0.0 && side < 0.0 {
                    outside = outside.max(-side / length);
                }
            }
            outside
        }
    }
}

/// Speed scale of the part of an external load on a contact-held cluster that
/// its contact set cannot carry: force outside the friction cone, or center of
/// pressure outside the contact support hull (torque imbalance). A rigid
/// world/static anchor can carry any reaction and is skipped by the caller.
fn contact_support_residual(
    force: [f64; 3],
    torque: [f64; 3],
    com: [f64; 3],
    supports: &[ContactSupport],
    mass: f64,
    radius: f64,
    dt: f64,
) -> f64 {
    let radius = radius.max(1e-3);
    let force_norm = norm(force);
    let torque_speed = norm(torque) * dt / (mass * radius);
    if !(force_norm.is_finite() && force_norm > 0.0) {
        return torque_speed;
    }
    if supports.is_empty() {
        return (force_norm * dt / mass).max(torque_speed);
    }
    let mut cone = [0.0_f64; 3];
    let mut friction = 0.0_f64;
    for support in supports {
        friction = friction.max(support.friction);
        let along = dot(force, support.load_direction);
        if along > 0.0 {
            cone = add(cone, scale(support.load_direction, along));
        }
    }
    let cone_norm = norm(cone);
    if !(cone_norm.is_finite() && cone_norm > 0.0) {
        // Every contact would have to pull on the cluster to hold the load.
        return force_norm * dt / mass;
    }
    let direction = scale(cone, cone_norm.recip());
    let normal_load = dot(force, direction);
    let tangential = sub(force, scale(direction, normal_load));
    let mut residual = (norm(tangential) - friction * normal_load).max(0.0) * dt / mass;
    // Center of pressure: where the net external force line crosses the plane
    // through the COM perpendicular to the force. Its offset from `com` is
    // `(F x torque) / |F|^2` and must lie inside the contact support hull.
    let center_of_pressure = add(com, scale(cross(force, torque), dot(force, force).recip()));
    if let Some((e1, e2)) = super::solver::gravity_plane_basis(force) {
        let projected: Vec<[f64; 2]> = supports
            .iter()
            .map(|support| [dot(support.point, e1), dot(support.point, e2)])
            .collect();
        let hull = super::solver::convex_hull_2d(&projected);
        let point = [dot(center_of_pressure, e1), dot(center_of_pressure, e2)];
        let tolerance = 1e-6 * radius.max(1.0);
        let outside = (convex_hull_outside_distance(&hull, point) - tolerance).max(0.0);
        residual = residual.max(outside * force_norm * dt / (mass * radius));
    } else {
        residual = residual.max(torque_speed);
    }
    residual
}

/// Soft-spring balance check for an island: returns `true` when a soft spring
/// attached to the island is not at equilibrium.
///
/// Every spring force is evaluated at the current pose (including damping).
/// For an island whose joints are all soft springs, each member without
/// contact support must have its per-body spring+gravity acceleration and its
/// spring angular acceleration (rim speed, times `dt`) below
/// [`SPRING_BALANCE_VELOCITY`], so a bob cannot sleep at the turning point of
/// an oscillation, with an unbalanced extension, or under a pure spring couple.
/// When the island also contains rigid joints, members are grouped into
/// structural clusters over those rigid joints:
///
/// - A cluster held by a rigid fixed world/static anchor can carry arbitrary
///   reaction force and torque, so it is skipped.
/// - A cluster held only by contacts can carry the external gravity and spring
///   load only when the load pushes into its contacts within the friction cone
///   and its center of pressure lies inside the contact support hull; otherwise
///   the contact-held cluster wakes (for example after a rest-length edit that
///   lifts or tips it).
/// - An unheld cluster must have zero net external force (gravity plus spring
///   forces) and zero net spring torque about its center of mass; rigid
///   reactions are internal and excluded because the free cluster would
///   accelerate or spin as a whole.
///
/// Returns `false` when no soft spring touches the island.
#[allow(clippy::too_many_lines)]
fn island_spring_imbalance(
    world: &World,
    members: &[usize],
    gravity: [f64; 3],
    contact_supported: &[bool],
    contacts: &[ContactConstraint],
    dt: f64,
) -> bool {
    let count = world.motions.len();
    let member = |index: usize| members.contains(&index);
    let mut has_spring = false;
    let mut has_rigid_joint = false;
    for joint in &world.joints {
        let a = joint.a.motion;
        let b = joint.b.motion;
        if !((a != WORLD && member(a)) || (b != WORLD && member(b))) {
            continue;
        }
        if rigid_joint_connects(joint) {
            has_rigid_joint = true;
        }
    }
    let mut body_forces = vec![[0.0_f64; 3]; count];
    let mut body_torques = vec![[0.0_f64; 3]; count];
    for joint in &world.joints {
        let ResolvedKind::Distance {
            rest_length,
            stiffness,
            damping,
            max_force,
        } = joint.kind
        else {
            continue;
        };
        if stiffness <= 0.0 || max_force == Some(0.0) {
            continue;
        }
        let (anchor_a, _, arm_a) = endpoint_state(&world.motions, &joint.a);
        let (anchor_b, _, arm_b) = endpoint_state(&world.motions, &joint.b);
        let a = joint.a.motion;
        let b = joint.b.motion;
        if !((a != WORLD && member(a)) || (b != WORLD && member(b))) {
            continue;
        }
        has_spring = true;
        let delta = sub(anchor_a, anchor_b);
        let dist = norm(delta);
        let normal = if dist > 1e-9 {
            scale(delta, dist.recip())
        } else {
            [0.0, 1.0, 0.0]
        };
        let (velocity_a, _) = endpoint_motion(&world.motions, &joint.a, arm_a);
        let (velocity_b, _) = endpoint_motion(&world.motions, &joint.b, arm_b);
        let radial = dot(sub(velocity_a, velocity_b), normal);
        let extension = dist - rest_length;
        let mut force = -stiffness * extension - damping * radial;
        if let Some(cap) = max_force {
            force = force.clamp(-cap, cap);
        }
        if !force.is_finite() {
            continue;
        }
        // `apply_spring_forces` adds `normal * force * dt` to endpoint a and
        // subtracts it from endpoint b, so the force on a is `+normal * force`
        // and on b is `-normal * force`.
        let force_a = scale(normal, force);
        if a != WORLD && member(a) {
            body_forces[a] = add(body_forces[a], force_a);
            body_torques[a] = add(body_torques[a], cross(arm_a, force_a));
        }
        if b != WORLD && member(b) {
            body_forces[b] = sub(body_forces[b], force_a);
            body_torques[b] = sub(body_torques[b], cross(arm_b, force_a));
        }
    }
    if !has_spring {
        return false;
    }
    if !has_rigid_joint {
        // All-soft island: every unsupported member must be near force and
        // torque balance (a pure spring couple spins a free body).
        for &index in members {
            if contact_supported.get(index).copied().unwrap_or(false) {
                continue;
            }
            let motion = &world.motions[index];
            let mass = motion.inv_mass.recip();
            if !(mass.is_finite() && mass > 0.0) {
                continue;
            }
            let acceleration = add(gravity, scale(body_forces[index], motion.inv_mass));
            if norm(acceleration) * dt > SPRING_BALANCE_VELOCITY {
                return true;
            }
            let angular_acceleration = motion.apply_inverse_inertia(body_torques[index]);
            if norm(angular_acceleration) * dt * motion.sleep_radius > SPRING_BALANCE_VELOCITY {
                return true;
            }
        }
        return false;
    }
    // Mixed rigid/spring island: rigid joints group members into structural
    // clusters. A cluster with a rigid fixed world/static anchor can carry any
    // reaction and is skipped. A contact-held cluster is checked against the
    // contacts touching its members (friction cone and center of pressure
    // inside the support hull), so a rest-length edit that lifts or tips it is
    // detected while a genuinely supported load stays asleep. An unheld
    // cluster must have zero net external force and zero net spring torque
    // about its center of mass; internal spring forces and rigid reactions
    // cancel within the cluster.
    let mut position = vec![usize::MAX; count];
    for (slot, &index) in members.iter().enumerate() {
        position[index] = slot;
    }
    let cluster_count = members.len();
    let mut parent: Vec<usize> = (0..cluster_count).collect();
    fn find(parent: &mut [usize], mut index: usize) -> usize {
        while parent[index] != index {
            parent[index] = parent[parent[index]];
            index = parent[index];
        }
        index
    }
    let mut anchored = vec![false; cluster_count];
    for joint in &world.joints {
        if !rigid_joint_connects(joint) {
            continue;
        }
        let a = joint.a.motion;
        let b = joint.b.motion;
        let pa = if a != WORLD && member(a) {
            Some(position[a])
        } else {
            None
        };
        let pb = if b != WORLD && member(b) {
            Some(position[b])
        } else {
            None
        };
        match (pa, pb) {
            (Some(left), Some(right)) => {
                let left = find(&mut parent, left);
                let right = find(&mut parent, right);
                if left != right {
                    parent[right] = left;
                }
            }
            (Some(slot), None) if b == WORLD => anchored[slot] = true,
            (None, Some(slot)) if a == WORLD => anchored[slot] = true,
            _ => {}
        }
    }
    let mut cluster_anchored = vec![false; cluster_count];
    let mut contact_held = vec![false; cluster_count];
    let mut total_mass = vec![0.0_f64; cluster_count];
    let mut invalid_mass = vec![false; cluster_count];
    let mut weighted_com = vec![[0.0_f64; 3]; cluster_count];
    for slot in 0..cluster_count {
        let root = find(&mut parent, slot);
        cluster_anchored[root] |= anchored[slot];
    }
    for (slot, &index) in members.iter().enumerate() {
        let root = find(&mut parent, slot);
        if contact_supported.get(index).copied().unwrap_or(false) {
            contact_held[root] = true;
        }
        let motion = &world.motions[index];
        let mass = motion.inv_mass.recip();
        if !(mass.is_finite() && mass > 0.0) {
            invalid_mass[root] = true;
            continue;
        }
        total_mass[root] += mass;
        weighted_com[root] = add(weighted_com[root], scale(motion.com, mass));
    }
    let mut cluster_com = vec![[0.0_f64; 3]; cluster_count];
    for root in 0..cluster_count {
        if find(&mut parent, root) == root
            && !invalid_mass[root]
            && total_mass[root] > 0.0
            && total_mass[root].is_finite()
        {
            cluster_com[root] = scale(weighted_com[root], total_mass[root].recip());
        }
    }
    let mut net_force = vec![[0.0_f64; 3]; cluster_count];
    let mut net_torque = vec![[0.0_f64; 3]; cluster_count];
    let mut radius = vec![0.0_f64; cluster_count];
    for (slot, &index) in members.iter().enumerate() {
        let root = find(&mut parent, slot);
        if invalid_mass[root] || total_mass[root] <= 0.0 || !total_mass[root].is_finite() {
            continue;
        }
        let motion = &world.motions[index];
        let mass = motion.inv_mass.recip();
        let external_force = add(body_forces[index], scale(gravity, mass));
        net_force[root] = add(net_force[root], external_force);
        let arm = sub(motion.com, cluster_com[root]);
        net_torque[root] = add(
            net_torque[root],
            add(body_torques[index], cross(arm, external_force)),
        );
        radius[root] = radius[root].max(norm(arm) + motion.sleep_radius);
    }
    let mut slot_root = vec![usize::MAX; count];
    for (slot, &index) in members.iter().enumerate() {
        slot_root[index] = find(&mut parent, slot);
    }
    let mut supports: Vec<Vec<ContactSupport>> = vec![Vec::new(); cluster_count];
    for constraint in contacts {
        let a = constraint.a;
        let b = constraint.b;
        let root_a = slot_root.get(a).copied().filter(|&root| root != usize::MAX);
        let root_b = slot_root.get(b).copied().filter(|&root| root != usize::MAX);
        for contact in constraint.points.iter().take(constraint.count) {
            let point = contact.position;
            if let Some(root) = root_a
                && root_b != Some(root)
                && (b == WORLD || contact_supported.get(b).copied().unwrap_or(false))
            {
                supports[root].push(ContactSupport {
                    point,
                    load_direction: constraint.normal,
                    friction: constraint.friction,
                });
            }
            if let Some(root) = root_b
                && root_a != Some(root)
                && (a == WORLD || contact_supported.get(a).copied().unwrap_or(false))
            {
                supports[root].push(ContactSupport {
                    point,
                    load_direction: scale(constraint.normal, -1.0),
                    friction: constraint.friction,
                });
            }
        }
    }
    for root in 0..cluster_count {
        if find(&mut parent, root) != root || cluster_anchored[root] {
            continue;
        }
        if invalid_mass[root] || total_mass[root] <= 0.0 || !total_mass[root].is_finite() {
            return true;
        }
        let radius = radius[root].max(1e-3);
        if contact_held[root] {
            let residual = contact_support_residual(
                net_force[root],
                net_torque[root],
                cluster_com[root],
                &supports[root],
                total_mass[root],
                radius,
                dt,
            );
            if residual > SPRING_BALANCE_VELOCITY {
                return true;
            }
        } else {
            let acceleration = scale(net_force[root], total_mass[root].recip());
            if norm(acceleration) * dt > SPRING_BALANCE_VELOCITY {
                return true;
            }
            if norm(net_torque[root]) * dt / (total_mass[root] * radius) > SPRING_BALANCE_VELOCITY {
                return true;
            }
        }
    }
    false
}

/// Wakes sleeping bodies from commands, moving anchors, motors, limit/rigid
/// errors, unbalanced springs and awake contacts, propagating transitively
/// through joint and dynamic-contact edges. `contacts` are the contacts at the
/// current poses (mesh contacts are optional: they never wake a sleeping body
/// on their own).
pub(crate) fn wake_step(
    world: &mut World,
    gravity: [f64; 3],
    dt: f64,
    contacts: &[ContactConstraint],
) -> Result<(), OrientedJoints3dError> {
    let count = world.motions.len();
    let (joint_adjacency, _) = joint_graph(world);
    let mut adjacency = joint_adjacency;
    let mut awake = vec![false; count];
    let mut contact_supported = vec![false; count];
    for index in 1..count {
        let motion = &world.motions[index];
        awake[index] = !motion.sleeping || sleep_speed(motion) > SLEEP_LINEAR_VELOCITY_3D;
    }
    for constraint in contacts {
        let a = constraint.a;
        let b = constraint.b;
        if a != WORLD {
            contact_supported[a] = true;
        }
        if b != WORLD {
            contact_supported[b] = true;
        }
        if a != WORLD && b != WORLD {
            adjacency[a].push(b);
            adjacency[b].push(a);
        }
    }
    for list in &mut adjacency {
        list.sort_unstable();
        list.dedup();
    }
    // Joint seeds: moving targets, active motors, violated limits, or rigid
    // anchor/alignment/orientation errors beyond the wake tolerance.
    for joint in &world.joints {
        if joint_settled(world, joint, false) {
            continue;
        }
        if joint.a.motion != WORLD {
            awake[joint.a.motion] = true;
        }
        if joint.b.motion != WORLD {
            awake[joint.b.motion] = true;
        }
    }
    // Soft-spring imbalance seeds per joint component.
    let (_, joint_members) = components(&adjacency, count);
    for members in &joint_members {
        if island_spring_imbalance(world, members, gravity, &contact_supported, contacts, dt) {
            for &index in members {
                awake[index] = true;
            }
        }
    }
    // Transitive closure over joint and dynamic-contact edges.
    let mut queue: Vec<usize> = (1..count).filter(|&index| awake[index]).collect();
    while let Some(index) = queue.pop() {
        for &next in &adjacency[index] {
            if next != WORLD && !awake[next] {
                awake[next] = true;
                queue.push(next);
            }
        }
    }
    for index in 1..count {
        let motion = &mut world.motions[index];
        motion.sleeping = !awake[index];
        if motion.sleeping {
            motion.velocity = [0.0; 3];
            motion.angular_velocity = [0.0; 3];
        }
    }
    Ok(())
}

/// Island sleep/wake for a joint scene. Called after the velocity solve, with
/// the contact constraints used to build the support graph and dynamic-contact
/// islands.
#[allow(clippy::too_many_lines)]
pub(crate) fn settle_jointed(
    world: &mut World,
    constraints: &[ContactConstraint],
    gravity: [f64; 3],
    dt: f64,
    mesh_contacts: bool,
    load_disturbed: &[bool],
) {
    let count = world.motions.len();
    let zero_gravity = gravity == [0.0, 0.0, 0.0];
    // Support graph (same rules as the unjointed settle).
    let mut supported = vec![false; count];
    supported[WORLD] = true;
    for _ in 0..count {
        let mut changed = false;
        for constraint in constraints {
            let slope = dot(constraint.normal, gravity);
            if supported[constraint.b] && !supported[constraint.a] && (slope > 0.0 || zero_gravity)
            {
                supported[constraint.a] = true;
                changed = true;
            }
            if supported[constraint.a] && !supported[constraint.b] && (slope < 0.0 || zero_gravity)
            {
                supported[constraint.b] = true;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let mut contact_positions: Vec<Vec<[f64; 3]>> = vec![Vec::new(); count];
    let mut adjacency = vec![Vec::new(); count];
    let (mut joint_adjacency, _) = joint_graph(world);
    for list in &mut joint_adjacency {
        list.sort_unstable();
        list.dedup();
    }
    for constraint in constraints {
        for index in 0..constraint.count {
            let point = constraint.points[index];
            contact_positions[constraint.a].push(point.position);
            if constraint.b != WORLD {
                contact_positions[constraint.b].push(point.position);
            }
        }
        let (a, b) = (constraint.a, constraint.b);
        if a != WORLD && b != WORLD {
            adjacency[a].push(b);
            adjacency[b].push(a);
        }
    }
    for index in 1..count {
        adjacency[index].extend_from_slice(&joint_adjacency[index]);
        adjacency[index].sort_unstable();
        adjacency[index].dedup();
    }
    let plane_basis = if zero_gravity {
        None
    } else {
        super::solver::gravity_plane_basis(gravity)
    };
    let equilibrium_limit = if mesh_contacts {
        let gravity_impulse = norm(gravity) * dt;
        if gravity_impulse > 0.0 {
            (0.05 * gravity_impulse).min(SLEEP_LINEAR_VELOCITY_3D)
        } else {
            SLEEP_LINEAR_VELOCITY_3D
        }
    } else {
        SLEEP_LINEAR_VELOCITY_3D
    };
    // Per-body contact-hull balance (same test as the unjointed settle).
    let mut balanced = vec![false; count];
    for index in 1..count {
        let contacts = &contact_positions[index];
        let motion = &world.motions[index];
        let tolerance = 1e-6 * motion.sleep_radius.max(1.0);
        balanced[index] = if let Some((e1, e2)) = plane_basis {
            if contacts.is_empty() {
                false
            } else {
                let projected: Vec<[f64; 2]> = contacts
                    .iter()
                    .map(|point| [dot(*point, e1), dot(*point, e2)])
                    .collect();
                let hull = super::solver::convex_hull_2d(&projected);
                let center = [dot(motion.com, e1), dot(motion.com, e2)];
                super::solver::point_in_convex_hull(&hull, center, tolerance)
            }
        } else {
            contacts.len() >= 2
                || (contacts.len() == 1 && norm(sub(contacts[0], motion.com)) <= tolerance)
        };
    }
    // Per-joint settledness (sleep tolerance).
    let joint_ok: Vec<bool> = world
        .joints
        .iter()
        .map(|joint| joint_settled(world, joint, true))
        .collect();
    let (component, members) = components(&adjacency, count);
    let mut component_sleep = vec![true; members.len()];
    for (id, island) in members.iter().enumerate() {
        let mut sleepable = true;
        let mut held = false;
        let mut joint_settled_all = true;
        for &index in island {
            if sleep_speed(&world.motions[index]) > equilibrium_limit {
                sleepable = false;
            }
            if load_disturbed.get(index).copied().unwrap_or(true) {
                sleepable = false;
            }
            if !(world.jointed[index] || (supported[index] && balanced[index])) {
                sleepable = false;
            }
            if supported[index] && balanced[index] {
                held = true;
            }
        }
        let member = |index: usize| island.contains(&index);
        for (joint_index, joint) in world.joints.iter().enumerate() {
            let a = joint.a.motion;
            let b = joint.b.motion;
            let touches = (a != WORLD && member(a)) || (b != WORLD && member(b));
            if !touches {
                continue;
            }
            if !joint_ok[joint_index] {
                joint_settled_all = false;
            }
            // A fixed world/static anchor holds the island; a moving world
            // anchor is never settled and was already woken.
            if a != WORLD && member(a) && b == WORLD && !endpoint_moving(&joint.b) {
                held = true;
            }
            if b != WORLD && member(b) && a == WORLD && !endpoint_moving(&joint.a) {
                held = true;
            }
        }
        if island_spring_imbalance(world, island, gravity, &supported, constraints, dt) {
            sleepable = false;
        }
        sleepable &= held && joint_settled_all;
        component_sleep[id] = sleepable;
    }
    for index in 1..count {
        let sleepable = component_sleep[component[index]];
        let motion = &mut world.motions[index];
        motion.sleeping = sleepable;
        if sleepable {
            motion.velocity = [0.0; 3];
            motion.angular_velocity = [0.0; 3];
        }
    }
}
