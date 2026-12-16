//! Integration tests for the standalone oriented 3D joints and constraints
//! core: distance/spring, fixed point/orientation, hinge axis/limits/motor,
//! body-body/world/static anchors, off-centre and composite COM anchors,
//! stacks/stability, determinism, validation/capacity atomicity,
//! zero/identity compatibility and randomized constraint residuals.
#![allow(clippy::too_many_lines)]

use physics::oriented_3d::{
    ObbBody3D, StaticObb3D, quat_angle_between, quat_conjugate, quat_from_axis_angle,
    quat_identity, quat_mul, quat_rotate,
};
use physics::oriented_capsule_3d::OrientedCapsuleBody3D;
use physics::oriented_composite_3d::{CompositePart, CompositeShape, OrientedCompositeBody3D};
use physics::oriented_joints_3d::*;
use physics::sphere_3d::SphereBody3D;

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

fn close(actual: f64, expected: f64, tolerance: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{what}: actual={actual} expected={expected} tolerance={tolerance}"
    );
}

fn vec_close(actual: [f64; 3], expected: [f64; 3], tolerance: f64, what: &str) {
    for axis in 0..3 {
        close(
            actual[axis],
            expected[axis],
            tolerance,
            &format!("{what}[{axis}]"),
        );
    }
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm3(a: [f64; 3]) -> f64 {
    dot3(a, a).sqrt()
}

fn dist3(a: [f64; 3], b: [f64; 3]) -> f64 {
    norm3([a[0] - b[0], a[1] - b[1], a[2] - b[2]])
}

fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale3(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn quat_axis(axis: [f64; 3], angle: f64) -> [f64; 4] {
    quat_from_axis_angle(axis, angle).expect("valid axis")
}

fn assert_finite_obb(body: &ObbBody3D, what: &str) {
    assert!(body.valid(), "{what}: invalid OBB state");
    for value in body
        .center
        .iter()
        .chain(body.velocity.iter())
        .chain(body.angular_velocity.iter())
    {
        assert!(value.is_finite(), "{what}: non-finite OBB state");
    }
}

fn assert_finite_capsule(body: &OrientedCapsuleBody3D, what: &str) {
    assert!(body.valid(), "{what}: invalid capsule state");
}

fn assert_finite_composite(body: &OrientedCompositeBody3D, what: &str) {
    assert!(body.valid(), "{what}: invalid composite state");
}

fn assert_finite_sphere(body: &SphereBody3D, what: &str) {
    assert!(body.valid(), "{what}: invalid sphere state");
}

fn quat_angle(a: [f64; 4], b: [f64; 4]) -> f64 {
    quat_angle_between(a, b)
}

/// Canonical perpendicular matching the core's hinge-angle convention.
fn canonical_perp(axis: [f64; 3]) -> [f64; 3] {
    let mut best = 0usize;
    let mut best_abs = axis[0].abs();
    for (index, value) in axis.iter().enumerate().skip(1) {
        if value.abs() < best_abs {
            best_abs = value.abs();
            best = index;
        }
    }
    let mut base = [0.0; 3];
    base[best] = 1.0;
    let projection = dot3(base, axis);
    let raw = sub3(base, scale3(axis, projection));
    let length = norm3(raw);
    let normal = if length.is_finite() && length > 0.0 {
        scale3(raw, length.recip())
    } else {
        [1.0, 0.0, 0.0]
    };
    let sign = normal
        .iter()
        .find(|value| **value != 0.0)
        .map_or(1.0, |value| if *value < 0.0 { -1.0 } else { 1.0 });
    scale3(normal, sign)
}

fn wrap_pi(angle: f64) -> f64 {
    let two_pi = 2.0 * std::f64::consts::PI;
    let mut wrapped = angle % two_pi;
    if wrapped > std::f64::consts::PI {
        wrapped -= two_pi;
    }
    if wrapped <= -std::f64::consts::PI {
        wrapped += two_pi;
    }
    wrapped
}

/// Raw hinge angle matching the core convention: signed angle from endpoint
/// `a`'s canonical perpendicular (in its attachment frame) to endpoint `b`'s,
/// about the world hinge axis.
fn raw_hinge_angle(
    frame_a: [f64; 4],
    axis_a_local: [f64; 3],
    frame_b: [f64; 4],
    axis_b_local: [f64; 3],
) -> f64 {
    let axis_a = quat_rotate(frame_a, axis_a_local);
    let axis_b = quat_rotate(frame_b, axis_b_local);
    let sum = add3(axis_a, axis_b);
    let length = norm3(sum);
    let hinge = if length > 1e-9 {
        scale3(sum, length.recip())
    } else {
        axis_a
    };
    let perp_a = quat_rotate(frame_a, canonical_perp(axis_a_local));
    let perp_b = quat_rotate(frame_b, canonical_perp(axis_b_local));
    wrap_pi(dot3(cross3(perp_a, perp_b), hinge).atan2(dot3(perp_a, perp_b)))
}

/// World-space anchor of a dynamic body endpoint given a body-local point.
fn body_anchor(center: [f64; 3], orientation: [f64; 4], local: [f64; 3]) -> [f64; 3] {
    add3(center, quat_rotate(orientation, local))
}

fn make_composite(center: [f64; 3], orientation: [f64; 4]) -> OrientedCompositeBody3D {
    // Asymmetric mass distribution: COM local = (-0.25, 0.25, 0), total mass 4.
    let parts = vec![
        CompositePart::boxed(
            [-0.5, 0.0, 0.0],
            quat_identity(),
            [0.5, 0.5, 0.5],
            3.0,
            0.0,
            0.5,
        )
        .expect("part"),
        CompositePart::boxed(
            [0.5, 1.0, 0.0],
            quat_identity(),
            [0.5, 0.5, 0.5],
            1.0,
            0.0,
            0.5,
        )
        .expect("part"),
    ];
    let shape = CompositeShape::new(parts).expect("shape");
    OrientedCompositeBody3D::new(shape, center, orientation).expect("composite")
}

// ---------------------------------------------------------------------------
// Zero/identity compatibility and free flight
// ---------------------------------------------------------------------------

#[test]
fn empty_scene_is_a_no_op() {
    let mut bodies = JointBodies3D::default();
    let statics = JointStatics3D::default();
    step_oriented_bodies_with_joints_3d(
        &mut bodies,
        &statics,
        &[],
        [0.0, -9.81, 0.0],
        1.0 / 60.0,
        8,
    )
    .expect("empty step");
    step_oriented_bodies_with_joints_3d_ccd(
        &mut bodies,
        &statics,
        &[],
        [0.0, -9.81, 0.0],
        1.0 / 60.0,
        8,
    )
    .expect("empty ccd step");
}

#[test]
fn free_fall_matches_semi_implicit_analytic_solution() {
    let mut obbs = [ObbBody3D::new([1.0, 2.0, -1.0], [0.5; 3], 2.0, 0.0, 0.5).expect("obb")];
    let mut bodies = JointBodies3D {
        obbs: &mut obbs,
        ..Default::default()
    };
    let statics = JointStatics3D::default();
    let gravity = [0.0, -9.81, 0.0];
    let dt = 1.0 / 60.0;
    for _ in 0..10 {
        step_oriented_bodies_with_joints_3d(&mut bodies, &statics, &[], gravity, dt, 8)
            .expect("step");
    }
    let steps = 10.0;
    let expected_velocity_y = gravity[1] * dt * steps;
    let expected_y = 2.0 + gravity[1] * dt * dt * steps * (steps + 1.0) / 2.0;
    assert_finite_obb(&obbs[0], "free fall");
    vec_close(
        obbs[0].velocity,
        [0.0, expected_velocity_y, 0.0],
        1e-12,
        "velocity",
    );
    vec_close(obbs[0].center, [1.0, expected_y, -1.0], 1e-12, "center");
    vec_close(
        obbs[0].angular_velocity,
        [0.0; 3],
        1e-12,
        "angular velocity",
    );
    assert_eq!(obbs[0].orientation, quat_identity());
}

#[test]
fn no_joint_scene_matches_oriented_composite_core() {
    use physics::oriented_composite_3d::{
        CompositeBodies3D, CompositeStatics3D, step_oriented_composites_3d,
    };

    let gravity = [0.0, -9.81, 0.0];
    let dt = 1.0 / 60.0;
    let ground = StaticObb3D::new([0.0, -0.25, 0.0], [6.0, 0.25, 6.0], 0.0, 0.7).expect("ground");
    let make_scene = || {
        let obb = ObbBody3D::new([0.1, 0.7, 0.0], [0.5; 3], 1.0, 0.0, 0.6).expect("obb");
        let capsule =
            OrientedCapsuleBody3D::new([-0.9, 0.8, 0.2], [1.0, 0.0, 0.0], 0.4, 0.25, 1.5, 0.0, 0.5)
                .expect("capsule");
        let sphere = SphereBody3D::new([0.9, 1.2, -0.2], 0.3, 0.8, 0.0, 0.6).expect("sphere");
        (obb, capsule, sphere)
    };
    let (obb_a, capsule_a, sphere_a) = make_scene();
    let (obb_b, capsule_b, sphere_b) = make_scene();
    let mut obbs_a = [obb_a];
    let mut capsules_a = [capsule_a];
    let mut spheres_a = [sphere_a];
    let mut obbs_b = [obb_b];
    let mut capsules_b = [capsule_b];
    let mut spheres_b = [sphere_b];
    let statics_j = JointStatics3D {
        obbs: std::slice::from_ref(&ground),
        ..Default::default()
    };
    let statics_c = CompositeStatics3D {
        obbs: std::slice::from_ref(&ground),
        ..Default::default()
    };
    for _ in 0..24 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                obbs: &mut obbs_a,
                capsules: &mut capsules_a,
                spheres: &mut spheres_a,
                ..Default::default()
            },
            &statics_j,
            &[],
            gravity,
            dt,
            8,
        )
        .expect("joints core step");
        step_oriented_composites_3d(
            &mut CompositeBodies3D {
                composites: &mut [],
                obbs: &mut obbs_b,
                capsules: &mut capsules_b,
                spheres: &mut spheres_b,
            },
            &statics_c,
            gravity,
            dt,
            8,
            false,
        )
        .expect("composite core step");
        assert_eq!(obbs_a[0], obbs_b[0], "obb mismatch after step");
        assert_eq!(capsules_a[0], capsules_b[0], "capsule mismatch after step");
        assert_eq!(spheres_a[0], spheres_b[0], "sphere mismatch after step");
    }
}

// ---------------------------------------------------------------------------
// Distance / spring joints
// ---------------------------------------------------------------------------

#[test]
fn rigid_distance_holds_rest_length_and_conserves_center_of_mass() {
    let mut obbs = [
        ObbBody3D::new([-1.5, 0.0, 0.0], [0.25; 3], 1.0, 0.0, 0.5).expect("a"),
        ObbBody3D::new([1.5, 0.0, 0.0], [0.25; 3], 3.0, 0.0, 0.5).expect("b"),
    ];
    let statics = JointStatics3D::default();
    let joint = OrientedJoint3D::from(DistanceJoint3D::rigid(
        JointEndpoint::on_obb(0, [0.0; 3]),
        JointEndpoint::on_obb(1, [0.0; 3]),
        2.0,
    ));
    step_oriented_bodies_with_joints_3d(
        &mut JointBodies3D {
            obbs: &mut obbs,
            ..Default::default()
        },
        &statics,
        &[joint],
        [0.0; 3],
        1.0 / 60.0,
        16,
    )
    .expect("step");
    // Mass-weighted split: body 0 moves 3/4 of the 1.0 correction, body 1 1/4.
    vec_close(obbs[0].center, [-0.75, 0.0, 0.0], 1e-9, "a center");
    vec_close(obbs[1].center, [1.25, 0.0, 0.0], 1e-9, "b center");
    let distance = dist3(obbs[0].center, obbs[1].center);
    close(distance, 2.0, 1e-9, "rest length");
    // Centre of mass is unchanged by internal impulses.
    let com = [
        (obbs[0].center[0] + 3.0 * obbs[1].center[0]) / 4.0,
        (obbs[0].center[1] + 3.0 * obbs[1].center[1]) / 4.0,
        (obbs[0].center[2] + 3.0 * obbs[1].center[2]) / 4.0,
    ];
    vec_close(com, [0.75, 0.0, 0.0], 1e-9, "center of mass");
    vec_close(obbs[0].velocity, [0.0; 3], 1e-9, "a velocity");
    vec_close(obbs[1].velocity, [0.0; 3], 1e-9, "b velocity");
}

#[test]
fn rigid_distance_falls_together_and_keeps_length_over_many_steps() {
    let mut obbs = [
        ObbBody3D::new([-1.0, 0.0, 0.0], [0.25; 3], 1.0, 0.0, 0.5).expect("a"),
        ObbBody3D::new([1.0, 0.0, 0.0], [0.25; 3], 1.0, 0.0, 0.5).expect("b"),
    ];
    let statics = JointStatics3D::default();
    let joint = OrientedJoint3D::from(DistanceJoint3D::rigid(
        JointEndpoint::on_obb(0, [0.0; 3]),
        JointEndpoint::on_obb(1, [0.0; 3]),
        2.0,
    ));
    let dt = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    for _ in 0..60 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                obbs: &mut obbs,
                ..Default::default()
            },
            &statics,
            &[joint],
            gravity,
            dt,
            12,
        )
        .expect("step");
    }
    assert_finite_obb(&obbs[0], "a");
    assert_finite_obb(&obbs[1], "b");
    close(dist3(obbs[0].center, obbs[1].center), 2.0, 1e-8, "distance");
    close(obbs[0].center[0], -1.0, 1e-8, "a x");
    close(obbs[1].center[0], 1.0, 1e-8, "b x");
    close(obbs[0].center[1], obbs[1].center[1], 1e-8, "shared y");
    close(
        obbs[0].velocity[1],
        obbs[1].velocity[1],
        1e-8,
        "shared fall speed",
    );
}

#[test]
fn spring_distance_settles_at_hooke_equilibrium() {
    let mass = 1.0;
    let stiffness = 100.0;
    let damping = 25.0;
    let gravity = -9.81;
    let anchor_y = 2.0;
    let mut obbs = [ObbBody3D::new([0.0, 0.0, 0.0], [0.25; 3], mass, 0.0, 0.5).expect("bob")];
    let statics = JointStatics3D::default();
    let joint = OrientedJoint3D::from(DistanceJoint3D::spring(
        JointEndpoint::on_obb(0, [0.0; 3]),
        JointEndpoint::world([0.0, anchor_y, 0.0]),
        2.0,
        stiffness,
        damping,
    ));
    let dt = 1.0 / 60.0;
    for _ in 0..1800 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                obbs: &mut obbs,
                ..Default::default()
            },
            &statics,
            &[joint],
            [0.0, gravity, 0.0],
            dt,
            8,
        )
        .expect("step");
    }
    assert_finite_obb(&obbs[0], "spring bob");
    let equilibrium_y = -mass * -gravity / stiffness;
    let distance = dist3(obbs[0].center, [0.0, anchor_y, 0.0]);
    let expected_distance = 2.0 + mass * (-gravity) / stiffness;
    close(obbs[0].center[1], equilibrium_y, 2e-3, "equilibrium y");
    close(distance, expected_distance, 2e-3, "equilibrium distance");
    assert!(
        norm3(obbs[0].velocity) < 2e-2,
        "spring should damp out: velocity={:?}",
        obbs[0].velocity
    );
}

#[test]
fn spring_damping_converges_to_rest_length_without_gravity() {
    let mut obbs = [ObbBody3D::new([0.0, 0.0, 0.0], [0.25; 3], 1.0, 0.0, 0.5).expect("bob")];
    let statics = JointStatics3D::default();
    let joint = OrientedJoint3D::from(DistanceJoint3D::spring(
        JointEndpoint::on_obb(0, [0.0; 3]),
        JointEndpoint::world([3.0, 0.0, 0.0]),
        2.0,
        120.0,
        14.0,
    ));
    let dt = 1.0 / 120.0;
    for _ in 0..1800 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                obbs: &mut obbs,
                ..Default::default()
            },
            &statics,
            &[joint],
            [0.0; 3],
            dt,
            8,
        )
        .expect("step");
    }
    assert_finite_obb(&obbs[0], "spring bob");
    close(obbs[0].center[0], 1.0, 2e-3, "settled x");
    close(
        dist3(obbs[0].center, [3.0, 0.0, 0.0]),
        2.0,
        2e-3,
        "rest distance",
    );
    assert!(
        norm3(obbs[0].velocity) < 3e-2,
        "spring should damp out: velocity={:?}",
        obbs[0].velocity
    );
}

#[test]
fn spring_force_cap_and_zero_force_limits_are_honoured() {
    let dt = 1.0 / 60.0;
    let make = |max_force: f64| {
        let mut obbs = [ObbBody3D::new([0.0, 0.0, 0.0], [0.25; 3], 1.0, 0.0, 0.5).expect("bob")];
        let statics = JointStatics3D::default();
        let joint = OrientedJoint3D::from(
            DistanceJoint3D::spring(
                JointEndpoint::on_obb(0, [0.0; 3]),
                JointEndpoint::world([2.0, 0.0, 0.0]),
                1.0,
                1000.0,
                0.0,
            )
            .with_max_force(max_force),
        );
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                obbs: &mut obbs,
                ..Default::default()
            },
            &statics,
            &[joint],
            [0.0; 3],
            dt,
            8,
        )
        .expect("step");
        obbs[0]
    };
    // Initial distance 2 vs rest 1: uncapped force is 1000; capped at 10.
    let capped = make(10.0);
    vec_close(
        capped.velocity,
        [10.0 * dt, 0.0, 0.0],
        1e-9,
        "capped velocity",
    );
    vec_close(
        capped.center,
        [10.0 * dt * dt, 0.0, 0.0],
        1e-9,
        "capped center",
    );
    let limited = make(2000.0);
    vec_close(
        limited.velocity,
        [1000.0 * dt, 0.0, 0.0],
        1e-9,
        "uncapped velocity",
    );
    // Zero force cap makes the spring inert.
    let inert = make(0.0);
    vec_close(inert.velocity, [0.0; 3], 1e-12, "zero force velocity");
    vec_close(inert.center, [0.0; 3], 1e-12, "zero force center");
}

#[test]
fn rigid_distance_force_cap_limits_impulse() {
    let dt = 1.0 / 60.0;
    let mut obbs = [ObbBody3D::new([0.0, 0.0, 0.0], [0.25; 3], 1.0, 0.0, 0.5).expect("bob")];
    let statics = JointStatics3D::default();
    let joint = OrientedJoint3D::from(
        DistanceJoint3D::rigid(
            JointEndpoint::on_obb(0, [0.0; 3]),
            JointEndpoint::world([3.0, 0.0, 0.0]),
            2.0,
        )
        .with_max_force(5.0),
    );
    step_oriented_bodies_with_joints_3d(
        &mut JointBodies3D {
            obbs: &mut obbs,
            ..Default::default()
        },
        &statics,
        &[joint],
        [0.0; 3],
        dt,
        8,
    )
    .expect("step");
    // Hard distance with a finite cap: desired velocity -beta/dt * extension is
    // clamped so the impulse magnitude is at most max_force * dt.
    assert!(
        obbs[0].velocity[0].abs() <= 5.0 * dt + 1e-12,
        "capped rigid impulse: velocity={:?}",
        obbs[0].velocity
    );
    assert!(
        obbs[0].velocity[0] > 0.0,
        "body should be pulled toward the anchor: velocity={:?}",
        obbs[0].velocity
    );
    // A zero cap makes the rigid distance inert (no projection either).
    let mut obbs = [ObbBody3D::new([0.0, 0.0, 0.0], [0.25; 3], 1.0, 0.0, 0.5).expect("bob")];
    let joint = OrientedJoint3D::from(
        DistanceJoint3D::rigid(
            JointEndpoint::on_obb(0, [0.0; 3]),
            JointEndpoint::world([3.0, 0.0, 0.0]),
            2.0,
        )
        .with_max_force(0.0),
    );
    step_oriented_bodies_with_joints_3d(
        &mut JointBodies3D {
            obbs: &mut obbs,
            ..Default::default()
        },
        &statics,
        &[joint],
        [0.0; 3],
        dt,
        8,
    )
    .expect("step");
    vec_close(obbs[0].center, [0.0; 3], 1e-12, "zero cap center");
    vec_close(obbs[0].velocity, [0.0; 3], 1e-12, "zero cap velocity");
}

// ---------------------------------------------------------------------------
// Fixed joints
// ---------------------------------------------------------------------------

#[test]
fn fixed_point_pendulum_keeps_anchor_coincident_and_rotates() {
    // Pivot [0,2,0], body centre [0,1,0], local anchor [0,1,0] (top of box).
    let mut obbs = [ObbBody3D::new([0.0, 1.0, 0.0], [0.5, 0.5, 0.5], 1.0, 0.0, 0.5).expect("bob")];
    obbs[0].velocity = [2.0, 0.0, 0.0];
    let pivot = [0.0, 2.0, 0.0];
    let statics = JointStatics3D::default();
    let joint = OrientedJoint3D::from(FixedJoint3D::point(
        JointEndpoint::on_obb(0, [0.0, 1.0, 0.0]),
        JointEndpoint::world(pivot),
    ));
    let dt = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let mut max_angle = 0.0_f64;
    for step in 0..90 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                obbs: &mut obbs,
                ..Default::default()
            },
            &statics,
            &[joint],
            gravity,
            dt,
            16,
        )
        .expect("step");
        assert_finite_obb(&obbs[0], "pendulum");
        let anchor = body_anchor(obbs[0].center, obbs[0].orientation, [0.0, 1.0, 0.0]);
        let anchor_error = dist3(anchor, pivot);
        assert!(
            anchor_error < 1e-5,
            "step {step}: anchor error {anchor_error} (anchor={anchor:?})"
        );
        let arm = dist3(obbs[0].center, pivot);
        assert!(
            (arm - 1.0).abs() < 1e-4,
            "step {step}: centre-of-mass radius {arm}"
        );
        max_angle = max_angle.max(quat_angle(obbs[0].orientation, quat_identity()));
    }
    assert!(
        max_angle > 0.1,
        "off-centre pivot should rotate the body: max_angle={max_angle}"
    );
    assert!(
        norm3(obbs[0].angular_velocity) > 1e-3 || obbs[0].orientation != quat_identity(),
        "expected angular motion"
    );
}

#[test]
fn fixed_locked_joint_welds_offset_anchor_and_orientation() {
    // Anchor at an off-centre corner: gravity would rotate and translate the
    // body without the orientation lock.
    let local_anchor = [0.6, 0.0, 0.0];
    let world_anchor = [0.6, 0.0, 0.0];
    let mut obbs = [ObbBody3D::new([0.0, 0.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5).expect("bob")];
    let statics = JointStatics3D::default();
    let joint = OrientedJoint3D::from(FixedJoint3D::locked(
        JointEndpoint::on_obb(0, local_anchor),
        JointEndpoint::world(world_anchor),
    ));
    let dt = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    for _ in 0..120 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                obbs: &mut obbs,
                ..Default::default()
            },
            &statics,
            &[joint],
            gravity,
            dt,
            16,
        )
        .expect("step");
        assert_finite_obb(&obbs[0], "welded bob");
    }
    let anchor = body_anchor(obbs[0].center, obbs[0].orientation, local_anchor);
    assert!(
        dist3(anchor, world_anchor) < 1e-5,
        "anchor drifted: {anchor:?} vs {world_anchor:?}"
    );
    vec_close(obbs[0].center, [0.0; 3], 1e-5, "welded centre");
    assert!(
        quat_angle(obbs[0].orientation, quat_identity()) < 1e-5,
        "orientation drifted: {:?}",
        obbs[0].orientation
    );
    assert!(
        norm3(obbs[0].velocity) < 1e-4 && norm3(obbs[0].angular_velocity) < 1e-4,
        "welded body should stay at rest: v={:?} w={:?}",
        obbs[0].velocity,
        obbs[0].angular_velocity
    );
}

#[test]
fn fixed_locked_body_body_joint_keeps_relative_pose_under_spin() {
    let mut obbs = [
        ObbBody3D::new([0.0, 0.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5).expect("a"),
        ObbBody3D::new([1.5, 0.0, 0.0], [0.5; 3], 2.0, 0.0, 0.5).expect("b"),
    ];
    obbs[1].angular_velocity = [0.0, 0.0, 3.0];
    obbs[1].velocity = [0.0, 1.0, 0.0];
    let statics = JointStatics3D::default();
    let local_a = [0.5, 0.0, 0.0];
    let local_b = [-1.0, 0.0, 0.0];
    let joint = OrientedJoint3D::from(FixedJoint3D::locked(
        JointEndpoint::on_obb(0, local_a),
        JointEndpoint::on_obb(1, local_b),
    ));
    let dt = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let mut max_anchor_error = 0.0_f64;
    let mut max_orientation_error = 0.0_f64;
    for step in 0..120 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                obbs: &mut obbs,
                ..Default::default()
            },
            &statics,
            &[joint],
            gravity,
            dt,
            24,
        )
        .expect("step");
        assert_finite_obb(&obbs[0], "a");
        assert_finite_obb(&obbs[1], "b");
        let anchor_a = body_anchor(obbs[0].center, obbs[0].orientation, local_a);
        let anchor_b = body_anchor(obbs[1].center, obbs[1].orientation, local_b);
        let anchor_error = dist3(anchor_a, anchor_b);
        let orientation_error = quat_angle(obbs[0].orientation, obbs[1].orientation);
        max_anchor_error = max_anchor_error.max(anchor_error);
        max_orientation_error = max_orientation_error.max(orientation_error);
        assert!(
            anchor_error < 2e-3,
            "step {step}: anchor error {anchor_error}"
        );
        assert!(
            orientation_error < 2e-3,
            "step {step}: orientation error {orientation_error}"
        );
    }
    // The weld transfers the angular velocity into body a; both bodies end up
    // spinning together, with a tiny relative orientation error throughout.
    assert!(
        obbs[0].angular_velocity[2].abs() > 0.1,
        "joint should carry the spin into body a: w={:?}",
        obbs[0].angular_velocity
    );
    close(
        obbs[0].angular_velocity[2],
        obbs[1].angular_velocity[2],
        1e-2,
        "shared angular velocity",
    );
    assert!(
        quat_angle(obbs[0].orientation, quat_identity()) > 0.1,
        "both bodies should have rotated substantially"
    );
}

#[test]
fn fixed_weld_holds_body_resting_on_a_static_box() {
    // Joint + contact coupling: the pinned body sits on the ground while a
    // second dynamic box rests on top of it.
    let ground = StaticObb3D::new([0.0, -0.25, 0.0], [4.0, 0.25, 4.0], 0.0, 0.6).expect("ground");
    let mut obbs = [
        ObbBody3D::new([0.0, 0.5, 0.0], [0.5; 3], 1.0, 0.0, 0.6).expect("pinned"),
        ObbBody3D::new([0.0, 1.5, 0.0], [0.5; 3], 1.0, 0.0, 0.6).expect("top"),
    ];
    let statics = JointStatics3D {
        obbs: std::slice::from_ref(&ground),
        ..Default::default()
    };
    let joint = OrientedJoint3D::from(FixedJoint3D::locked(
        JointEndpoint::on_obb(0, [0.0; 3]),
        JointEndpoint::world([0.0, 0.5, 0.0]),
    ));
    let dt = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    for step in 0..180 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                obbs: &mut obbs,
                ..Default::default()
            },
            &statics,
            &[joint],
            gravity,
            dt,
            16,
        )
        .expect("step");
        assert_finite_obb(&obbs[0], "pinned");
        assert_finite_obb(&obbs[1], "top");
        assert!(
            obbs[0].center[1] > 0.45 && obbs[0].center[1] < 0.55,
            "step {step}: pinned box moved vertically: {:?}",
            obbs[0].center
        );
        assert!(
            obbs[1].center[1] > 1.35 && obbs[1].center[1] < 1.65,
            "step {step}: top box moved: {:?}",
            obbs[1].center
        );
        assert!(
            dist3(obbs[0].center, [0.0, 0.5, 0.0]) < 2e-3,
            "step {step}: pin error {:?}",
            obbs[0].center
        );
    }
}

// ---------------------------------------------------------------------------
// Hinge joints
// ---------------------------------------------------------------------------

#[test]
fn hinge_pendulum_swings_about_its_axis_and_keeps_pivot() {
    // Pivot [0,2,0], body centre [0,1,0], local anchor [0,1,0], hinge axis X.
    let mut obbs = [ObbBody3D::new([0.0, 1.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5).expect("bob")];
    obbs[0].velocity = [0.0, 0.0, 1.5];
    let pivot = [0.0, 2.0, 0.0];
    let statics = JointStatics3D::default();
    let hinge = HingeJoint3D::new(
        JointEndpoint::on_obb(0, [0.0, 1.0, 0.0]),
        JointEndpoint::world(pivot),
        [1.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
    );
    let joint = OrientedJoint3D::from(hinge);
    let dt = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let mut max_swing = 0.0_f64;
    for step in 0..120 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                obbs: &mut obbs,
                ..Default::default()
            },
            &statics,
            &[joint],
            gravity,
            dt,
            16,
        )
        .expect("step");
        assert_finite_obb(&obbs[0], "hinge bob");
        let anchor = body_anchor(obbs[0].center, obbs[0].orientation, [0.0, 1.0, 0.0]);
        let anchor_error = dist3(anchor, pivot);
        assert!(
            anchor_error < 1e-4,
            "step {step}: hinge anchor error {anchor_error}"
        );
        let body_axis = quat_rotate(obbs[0].orientation, [1.0, 0.0, 0.0]);
        let axis_error = norm3(cross3(body_axis, [1.0, 0.0, 0.0]));
        assert!(
            axis_error < 1e-4,
            "step {step}: hinge axis misaligned: {body_axis:?}"
        );
        close(obbs[0].center[0], 0.0, 1e-4, "planar swing keeps x");
        let angle = quat_angle(obbs[0].orientation, quat_identity());
        max_swing = max_swing.max(angle);
    }
    assert!(
        max_swing > 0.2,
        "hinge pendulum should swing: max angle {max_swing}"
    );
}

#[test]
fn hinge_aligns_initially_misaligned_body_body_axes() {
    let a_axis = [0.0, 1.0, 0.0];
    let b_axis = [0.0, 1.0, 0.0];
    let a_local_a = [0.5, 0.0, 0.0];
    let b_local_b = [-0.5, 0.0, 0.0];
    let a = ObbBody3D::new([0.0, 0.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5).expect("a");
    // Body b is rotated about Z so its local +Y no longer matches a's.
    let b_orientation = quat_axis([0.0, 0.0, 1.0], 0.4);
    let anchor_world = body_anchor(a.center, a.orientation, a_local_a);
    let b_center = sub3(anchor_world, quat_rotate(b_orientation, b_local_b));
    let mut obbs = [
        a,
        ObbBody3D::new_oriented(b_center, [0.5; 3], b_orientation, 1.0, 0.0, 0.5).expect("b"),
    ];
    let statics = JointStatics3D::default();
    let hinge = HingeJoint3D::new(
        JointEndpoint::on_obb(0, a_local_a),
        JointEndpoint::on_obb(1, b_local_b),
        a_axis,
        b_axis,
    );
    let joint = OrientedJoint3D::from(hinge);
    let dt = 1.0 / 60.0;
    for step in 0..90 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                obbs: &mut obbs,
                ..Default::default()
            },
            &statics,
            &[joint],
            [0.0; 3],
            dt,
            20,
        )
        .expect("step");
        assert_finite_obb(&obbs[0], "a");
        assert_finite_obb(&obbs[1], "b");
        let axis_a = quat_rotate(obbs[0].orientation, a_axis);
        let axis_b = quat_rotate(obbs[1].orientation, b_axis);
        let axis_error = norm3(cross3(axis_a, axis_b));
        assert!(
            axis_error < 2e-3,
            "step {step}: axes not aligned: a={axis_a:?} b={axis_b:?} err={axis_error}"
        );
        let anchor_a = body_anchor(obbs[0].center, obbs[0].orientation, a_local_a);
        let anchor_b = body_anchor(obbs[1].center, obbs[1].orientation, b_local_b);
        let anchor_error = dist3(anchor_a, anchor_b);
        assert!(
            anchor_error < 2e-3,
            "step {step}: anchor error {anchor_error}"
        );
    }
    let axis_a = quat_rotate(obbs[0].orientation, a_axis);
    let axis_b = quat_rotate(obbs[1].orientation, b_axis);
    assert!(norm3(cross3(axis_a, axis_b)) < 2e-3, "final axis error");
}

fn hinge_limit_scenario(initial_omega: f64, min: f64, max: f64) -> (ObbBody3D, [f64; 3], Vec<f64>) {
    // World pivot at origin, body hangs below; hinge axis Z.
    let mut obbs = [ObbBody3D::new([0.0, -1.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5).expect("bob")];
    // Initial motion consistent with rotation about the pivot at the origin:
    // centre [0, -1, 0], so v_com = omega x (com - pivot) = omega * x.
    obbs[0].angular_velocity = [0.0, 0.0, initial_omega];
    obbs[0].velocity = [initial_omega, 0.0, 0.0];
    let statics = JointStatics3D::default();
    let hinge = HingeJoint3D::new(
        JointEndpoint::world([0.0, 0.0, 0.0]),
        JointEndpoint::on_obb(0, [0.0, 1.0, 0.0]),
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
    )
    .with_limits(min, max);
    let joint = OrientedJoint3D::from(hinge);
    let dt = 1.0 / 60.0;
    let mut angles = Vec::new();
    for _ in 0..180 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                obbs: &mut obbs,
                ..Default::default()
            },
            &statics,
            &[joint],
            [0.0, -9.81, 0.0],
            dt,
            24,
        )
        .expect("step");
        assert_finite_obb(&obbs[0], "hinge limit bob");
        let angle = raw_hinge_angle(
            quat_identity(),
            [0.0, 0.0, 1.0],
            obbs[0].orientation,
            [0.0, 0.0, 1.0],
        );
        angles.push(angle);
        assert!(
            angle >= min - 2e-2 && angle <= max + 2e-2,
            "angle {angle} outside limits [{min}, {max}]"
        );
        let anchor = body_anchor(obbs[0].center, obbs[0].orientation, [0.0, 1.0, 0.0]);
        assert!(
            dist3(anchor, [0.0; 3]) < 2e-3,
            "hinge anchor error {}",
            dist3(anchor, [0.0; 3])
        );
    }
    (obbs[0], [0.0, 0.0, 1.0], angles)
}

#[test]
fn hinge_limits_stop_rotation_at_both_bounds() {
    // Raw hinge angle increases with a positive body rotation about +Z, so a
    // positive initial angular velocity drives toward the upper bound.
    let (_, _, upper) = hinge_limit_scenario(5.0, -0.4, 0.4);
    let max_upper = upper.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min_upper = upper.iter().copied().fold(f64::INFINITY, f64::min);
    assert!(
        max_upper > 0.35,
        "positive rotation should reach the upper bound: {max_upper}"
    );
    assert!(min_upper > -0.42, "lower bound violated: {min_upper}");

    let (_, _, lower) = hinge_limit_scenario(-5.0, -0.4, 0.4);
    let min_lower = lower.iter().copied().fold(f64::INFINITY, f64::min);
    let max_lower = lower.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    assert!(
        min_lower < -0.35,
        "negative rotation should reach the lower bound: {min_lower}"
    );
    assert!(max_lower < 0.42, "upper bound violated: {max_lower}");
}

#[test]
fn hinge_limit_projects_initial_violation_in_one_step() {
    // Body rotated 1.2 rad about Z; hinge limits [-0.5, 0.5].
    let orientation = quat_axis([0.0, 0.0, 1.0], 1.2);
    let pivot_local = [0.0, 1.0, 0.0];
    let world_pivot = [0.0, 0.0, 0.0];
    let center = sub3(world_pivot, quat_rotate(orientation, pivot_local));
    let mut obbs =
        [ObbBody3D::new_oriented(center, [0.5; 3], orientation, 1.0, 0.0, 0.5).expect("bob")];
    let statics = JointStatics3D::default();
    let hinge = HingeJoint3D::new(
        JointEndpoint::world(world_pivot),
        JointEndpoint::on_obb(0, pivot_local),
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
    )
    .with_limits(-0.5, 0.5);
    let joint = OrientedJoint3D::from(hinge);
    step_oriented_bodies_with_joints_3d(
        &mut JointBodies3D {
            obbs: &mut obbs,
            ..Default::default()
        },
        &statics,
        &[joint],
        [0.0; 3],
        1.0 / 60.0,
        24,
    )
    .expect("step");
    let angle = raw_hinge_angle(
        quat_identity(),
        [0.0, 0.0, 1.0],
        obbs[0].orientation,
        [0.0, 0.0, 1.0],
    );
    // Initial body rotation of +1.2 about Z is raw angle +1.2, above the upper
    // bound; projection moves it to +0.5.
    close(angle, 0.5, 2e-2, "projected hinge angle");
    let anchor = body_anchor(obbs[0].center, obbs[0].orientation, pivot_local);
    assert!(dist3(anchor, world_pivot) < 2e-3, "anchor {anchor:?}");
}

#[test]
fn hinge_motor_drives_target_velocity_and_respects_torque_cap() {
    let dt = 1.0 / 60.0;
    let make = |target: f64, max_torque: f64| {
        let obbs = [ObbBody3D::new([0.0, -1.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5).expect("arm")];
        let statics = JointStatics3D::default();
        let hinge = HingeJoint3D::new(
            JointEndpoint::world([0.0, 0.0, 0.0]),
            JointEndpoint::on_obb(0, [0.0, 1.0, 0.0]),
            [0.0, 0.0, 1.0],
            [0.0, 0.0, 1.0],
        )
        .with_motor(target, max_torque);
        (obbs, statics, OrientedJoint3D::from(hinge))
    };
    // Unlimited torque reaches the target angular velocity quickly.
    let (mut obbs, statics, joint) = make(2.0, 50.0);
    for _ in 0..120 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                obbs: &mut obbs,
                ..Default::default()
            },
            &statics,
            &[joint],
            [0.0; 3],
            dt,
            24,
        )
        .expect("motor step");
    }
    assert_finite_obb(&obbs[0], "motor arm");
    close(
        obbs[0].angular_velocity[2],
        2.0,
        1e-3,
        "motor target velocity",
    );
    let anchor = body_anchor(obbs[0].center, obbs[0].orientation, [0.0, 1.0, 0.0]);
    assert!(dist3(anchor, [0.0; 3]) < 2e-3, "motor anchor error");

    // Torque cap: the OBB inertia about Z is m/3 * (hx^2 + hy^2) = 1/6; with
    // the pivot 1 m off the centre of mass the effective inertia about the
    // hinge axis is I_com + m r^2 = 7/6, so the first step's angular velocity
    // is capped by max_torque * dt / (I_com + m r^2).
    let inertia_z = 1.0 / 6.0;
    let pivot_inertia = inertia_z + 1.0 * 1.0;
    let (mut obbs, statics, joint) = make(2.0, 0.5);
    step_oriented_bodies_with_joints_3d(
        &mut JointBodies3D {
            obbs: &mut obbs,
            ..Default::default()
        },
        &statics,
        &[joint],
        [0.0; 3],
        dt,
        24,
    )
    .expect("capped motor step");
    let expected_delta = 0.5 * dt / pivot_inertia;
    close(
        obbs[0].angular_velocity[2],
        expected_delta,
        1e-9,
        "torque-capped angular velocity",
    );

    // Zero torque disables the motor.
    let (mut obbs, statics, joint) = make(2.0, 0.0);
    for _ in 0..30 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                obbs: &mut obbs,
                ..Default::default()
            },
            &statics,
            &[joint],
            [0.0; 3],
            dt,
            16,
        )
        .expect("zero motor step");
    }
    assert!(
        obbs[0].angular_velocity[2].abs() < 1e-9,
        "zero torque motor spun: {:?}",
        obbs[0].angular_velocity
    );
}

#[test]
fn hinge_motor_respects_angular_limits() {
    let mut obbs = [ObbBody3D::new([0.0, -1.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5).expect("arm")];
    let statics = JointStatics3D::default();
    let hinge = HingeJoint3D::new(
        JointEndpoint::world([0.0, 0.0, 0.0]),
        JointEndpoint::on_obb(0, [0.0, 1.0, 0.0]),
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
    )
    .with_limits(-0.25, 0.25)
    .with_motor(3.0, 40.0);
    let joint = OrientedJoint3D::from(hinge);
    let dt = 1.0 / 60.0;
    for step in 0..180 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                obbs: &mut obbs,
                ..Default::default()
            },
            &statics,
            &[joint],
            [0.0; 3],
            dt,
            24,
        )
        .expect("motor limit step");
        assert_finite_obb(&obbs[0], "motor limit arm");
        let angle = raw_hinge_angle(
            quat_identity(),
            [0.0, 0.0, 1.0],
            obbs[0].orientation,
            [0.0, 0.0, 1.0],
        );
        assert!(
            angle >= -0.25 - 2e-2 && angle <= 0.25 + 2e-2,
            "step {step}: motor pushed past limit: {angle}"
        );
    }
    let angle = raw_hinge_angle(
        quat_identity(),
        [0.0, 0.0, 1.0],
        obbs[0].orientation,
        [0.0, 0.0, 1.0],
    );
    close(angle, 0.25, 2e-2, "motor limit rest angle");
    assert!(
        obbs[0].angular_velocity[2].abs() < 5e-2,
        "limit should hold the motor: w={:?}",
        obbs[0].angular_velocity
    );
}

// ---------------------------------------------------------------------------
// Composite COM / off-centre anchors and mixed body kinds
// ---------------------------------------------------------------------------

#[test]
fn composite_com_anchor_holds_under_gravity() {
    let orientation = quat_axis([0.0, 0.0, 1.0], 0.7);
    let center = [1.0, 2.0, 0.0];
    let composite = make_composite(center, orientation);
    let com_local = composite.center_of_mass_local();
    vec_close(com_local, [-0.25, 0.25, 0.0], 1e-12, "com_local");
    let com_world = body_anchor(center, orientation, com_local);
    let mut composites = [composite];
    let statics = JointStatics3D::default();
    // Locked joint at the composite's centre of mass: gravity acts through the
    // anchor and the orientation is held at the authoring pose, so nothing
    // should move. If the authored origin were mistaken for the COM, the
    // offset anchor would create a torque and the body would drift/rotate.
    let joint = OrientedJoint3D::from(FixedJoint3D::locked(
        JointEndpoint::on_composite(0, com_local),
        JointEndpoint::world_with_frame(com_world, orientation),
    ));
    let dt = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    for step in 0..120 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                composites: &mut composites,
                ..Default::default()
            },
            &statics,
            &[joint],
            gravity,
            dt,
            16,
        )
        .expect("step");
        assert_finite_composite(&composites[0], "composite com anchor");
        assert!(
            dist3(composites[0].center, center) < 1e-4,
            "step {step}: composite origin drift {:?}",
            composites[0].center
        );
        assert!(
            quat_angle(composites[0].orientation, orientation) < 1e-4,
            "step {step}: composite orientation drift"
        );
        let anchor = body_anchor(composites[0].center, composites[0].orientation, com_local);
        assert!(
            dist3(anchor, com_world) < 1e-4,
            "step {step}: COM anchor error {}",
            dist3(anchor, com_world)
        );
    }
    assert!(
        norm3(composites[0].velocity) < 1e-3 && norm3(composites[0].angular_velocity) < 1e-3,
        "composite at COM anchor should stay still: v={:?} w={:?}",
        composites[0].velocity,
        composites[0].angular_velocity
    );
}

#[test]
fn composite_off_center_fixed_point_rotates_about_pivot() {
    let center = [0.0, 0.0, 0.0];
    let orientation = quat_identity();
    let composite = make_composite(center, orientation);
    let com_local = composite.center_of_mass_local();
    let local_pivot = [0.75, 0.0, 0.0];
    let world_pivot = body_anchor(center, orientation, local_pivot);
    let expected_origin_radius = norm3(local_pivot);
    let expected_com_radius = dist3(local_pivot, com_local);
    let mut composites = [composite];
    let statics = JointStatics3D::default();
    let joint = OrientedJoint3D::from(FixedJoint3D::point(
        JointEndpoint::on_composite(0, local_pivot),
        JointEndpoint::world(world_pivot),
    ));
    let dt = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let mut max_angle = 0.0_f64;
    for step in 0..180 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                composites: &mut composites,
                ..Default::default()
            },
            &statics,
            &[joint],
            gravity,
            dt,
            20,
        )
        .expect("step");
        assert_finite_composite(&composites[0], "composite pivot");
        let anchor = body_anchor(composites[0].center, composites[0].orientation, local_pivot);
        let anchor_error = dist3(anchor, world_pivot);
        assert!(
            anchor_error < 2e-3,
            "step {step}: composite pivot error {anchor_error}"
        );
        let origin_radius = dist3(composites[0].center, world_pivot);
        assert!(
            (origin_radius - expected_origin_radius).abs() < 2e-3,
            "step {step}: authored origin radius {origin_radius} vs {expected_origin_radius}"
        );
        let com_radius = dist3(composites[0].center_of_mass_world(), world_pivot);
        assert!(
            (com_radius - expected_com_radius).abs() < 2e-3,
            "step {step}: COM radius {com_radius} vs {expected_com_radius}"
        );
        max_angle = max_angle.max(quat_angle(composites[0].orientation, quat_identity()));
    }
    assert!(
        max_angle > 0.2,
        "gravity torque about the off-centre pivot should rotate the composite: {max_angle}"
    );
}

#[test]
fn composite_body_body_hinge_with_off_center_anchors() {
    let orientation = quat_identity();
    let a = make_composite([0.0, 0.0, 0.0], orientation);
    let b = make_composite([2.5, 0.0, 0.0], orientation);
    let local_a = [1.2, 0.0, 0.0];
    let local_b = [-1.3, 0.0, 0.0];
    let axis = [0.0, 0.0, 1.0];
    let mut composites = [a, b];
    composites[1].velocity = [0.0, 1.5, 0.0];
    let statics = JointStatics3D::default();
    let hinge = HingeJoint3D::new(
        JointEndpoint::on_composite(0, local_a),
        JointEndpoint::on_composite(1, local_b),
        axis,
        axis,
    );
    let joint = OrientedJoint3D::from(hinge);
    let dt = 1.0 / 60.0;
    let mut max_axis_error = 0.0_f64;
    for step in 0..90 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                composites: &mut composites,
                ..Default::default()
            },
            &statics,
            &[joint],
            [0.0; 3],
            dt,
            20,
        )
        .expect("step");
        assert_finite_composite(&composites[0], "hinge composite a");
        assert_finite_composite(&composites[1], "hinge composite b");
        let anchor_a = body_anchor(composites[0].center, composites[0].orientation, local_a);
        let anchor_b = body_anchor(composites[1].center, composites[1].orientation, local_b);
        let anchor_error = dist3(anchor_a, anchor_b);
        assert!(
            anchor_error < 2e-3,
            "step {step}: composite hinge anchor error {anchor_error}"
        );
        let axis_error = norm3(cross3(
            quat_rotate(composites[0].orientation, axis),
            quat_rotate(composites[1].orientation, axis),
        ));
        max_axis_error = max_axis_error.max(axis_error);
        assert!(
            axis_error < 2e-3,
            "step {step}: composite hinge axis error {axis_error}"
        );
    }
    assert!(
        quat_angle(composites[1].orientation, quat_identity()) > 0.1,
        "composite hinge should rotate under the initial velocity"
    );
    assert!(
        composites[0].center_of_mass_world() != [0.0; 3],
        "the hinge force should move composite a"
    );
}

#[test]
fn capsule_and_sphere_orbit_on_a_rigid_distance_joint() {
    let mut capsules =
        [
            OrientedCapsuleBody3D::new([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.4, 0.2, 1.0, 0.0, 0.5)
                .expect("capsule"),
        ];
    let mut spheres = [SphereBody3D::new([1.0, 0.0, 0.0], 0.3, 1.0, 0.0, 0.5).expect("sphere")];
    capsules[0].velocity = [0.0, 1.0, 0.0];
    spheres[0].velocity = [0.0, -1.0, 0.0];
    let statics = JointStatics3D::default();
    let joint = OrientedJoint3D::from(DistanceJoint3D::rigid(
        JointEndpoint::on_capsule(0, [0.0; 3]),
        JointEndpoint::on_sphere(0, [0.0; 3]),
        2.0,
    ));
    let dt = 1.0 / 60.0;
    for step in 0..120 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                capsules: &mut capsules,
                spheres: &mut spheres,
                ..Default::default()
            },
            &statics,
            &[joint],
            [0.0; 3],
            dt,
            16,
        )
        .expect("step");
        assert_finite_capsule(&capsules[0], "capsule");
        assert_finite_sphere(&spheres[0], "sphere");
        let distance = dist3(capsules[0].center, spheres[0].center);
        assert!(
            (distance - 2.0).abs() < 1e-5,
            "step {step}: distance {distance}"
        );
        let com = [
            0.5 * (capsules[0].center[0] + spheres[0].center[0]),
            0.5 * (capsules[0].center[1] + spheres[0].center[1]),
            0.5 * (capsules[0].center[2] + spheres[0].center[2]),
        ];
        vec_close(com, [0.0; 3], 1e-5, "pair centre of mass");
    }
    assert!(
        norm3(cross3(
            sub3(capsules[0].center, spheres[0].center),
            sub3(capsules[0].velocity, spheres[0].velocity),
        )) > 1e-2,
        "pair should be orbiting"
    );
}

#[test]
fn spring_with_off_center_anchor_produces_angular_response() {
    let mut obbs = [ObbBody3D::new([0.0, 0.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5).expect("body")];
    let statics = JointStatics3D::default();
    // Body anchor at [0.5, 0.5, 0] pulled toward world anchor [2.0, 0.5, 0]:
    // the force acts above and to the right of the centre of mass, producing a
    // negative torque about Z.
    let joint = OrientedJoint3D::from(DistanceJoint3D::spring(
        JointEndpoint::on_obb(0, [0.5, 0.5, 0.0]),
        JointEndpoint::world([2.0, 0.5, 0.0]),
        1.0,
        30.0,
        1.0,
    ));
    let dt = 1.0 / 60.0;
    let mut min_omega_z = 0.0_f64;
    for _ in 0..40 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                obbs: &mut obbs,
                ..Default::default()
            },
            &statics,
            &[joint],
            [0.0; 3],
            dt,
            8,
        )
        .expect("step");
        assert_finite_obb(&obbs[0], "spring torque body");
        min_omega_z = min_omega_z.min(obbs[0].angular_velocity[2]);
    }
    assert!(
        min_omega_z < -1e-2,
        "off-centre spring force should spin the body: min omega_z={min_omega_z}"
    );
    assert!(
        quat_angle(obbs[0].orientation, quat_identity()) > 1e-2,
        "body should have rotated"
    );
}

// ---------------------------------------------------------------------------
// Static body anchors and hinge on a static body
// ---------------------------------------------------------------------------

#[test]
fn joints_anchor_to_all_static_body_kinds() {
    use physics::oriented_capsule_3d::StaticOrientedCapsule3D;
    use physics::oriented_composite_3d::StaticOrientedComposite3D;
    use physics::sphere_3d::StaticSphere3D;

    // Static bodies near x = 2, 8, 14, 20; anchors chosen far from each static
    // shape so the pinned dynamic bodies do not overlap their anchor bodies.
    let static_obb_rot = quat_axis([0.0, 0.0, 1.0], 0.4);
    let static_obb = StaticObb3D::new_oriented([2.0, 0.0, 0.0], [0.5; 3], static_obb_rot, 0.0, 0.5)
        .expect("static obb");
    let static_obb_local = [2.5, 0.5, 0.25];
    let expected_obb = body_anchor([2.0, 0.0, 0.0], static_obb_rot, static_obb_local);

    let static_capsule_axis = [1.0, 0.0, 0.0];
    let static_capsule =
        StaticOrientedCapsule3D::new([8.0, 0.0, 0.0], static_capsule_axis, 0.5, 0.2, 0.0, 0.5)
            .expect("static capsule");
    let static_capsule_frame = quat_axis([0.0, 0.0, 1.0], -std::f64::consts::FRAC_PI_2);
    assert!(
        norm3(sub3(
            quat_rotate(static_capsule_frame, [0.0, 1.0, 0.0]),
            static_capsule_axis
        )) < 1e-12,
        "static capsule frame maps +Y to the capsule axis"
    );
    let static_capsule_local = [2.0, 0.3, 0.2];
    let expected_capsule = body_anchor([8.0, 0.0, 0.0], static_capsule_frame, static_capsule_local);

    let static_sphere =
        StaticSphere3D::new([14.0, 0.0, 0.0], 0.4, 0.0, 0.5).expect("static sphere");
    let static_sphere_local = [2.0, 0.3, -0.2];
    let expected_sphere = add3([14.0, 0.0, 0.0], static_sphere_local);

    let static_composite_rot = quat_axis([0.0, 1.0, 0.0], 0.5);
    let static_composite = StaticOrientedComposite3D::new(
        make_composite([0.0; 3], quat_identity()).shape,
        [20.0, 0.0, 0.0],
        static_composite_rot,
    )
    .expect("static composite");
    let static_composite_local = [2.0, 0.5, 0.25];
    let expected_composite = body_anchor(
        [20.0, 0.0, 0.0],
        static_composite_rot,
        static_composite_local,
    );

    let mut obbs = [ObbBody3D::new(expected_obb, [0.25; 3], 1.0, 0.0, 0.5).expect("obb")];
    let mut capsules =
        [
            OrientedCapsuleBody3D::new(expected_capsule, [0.0, 1.0, 0.0], 0.3, 0.15, 1.0, 0.0, 0.5)
                .expect("capsule"),
        ];
    let mut spheres = [SphereBody3D::new(expected_sphere, 0.2, 1.0, 0.0, 0.5).expect("sphere")];
    let mut composites = [make_composite(expected_composite, quat_identity())];
    let statics = JointStatics3D {
        composites: std::slice::from_ref(&static_composite),
        obbs: std::slice::from_ref(&static_obb),
        capsules: std::slice::from_ref(&static_capsule),
        spheres: std::slice::from_ref(&static_sphere),
    };
    let joints = [
        OrientedJoint3D::from(FixedJoint3D::locked(
            JointEndpoint::on_obb(0, [0.0; 3]),
            JointEndpoint::on_static_obb(0, static_obb_local),
        )),
        OrientedJoint3D::from(FixedJoint3D::locked(
            JointEndpoint::on_capsule(0, [0.0; 3]),
            JointEndpoint::on_static_capsule(0, static_capsule_local),
        )),
        OrientedJoint3D::from(FixedJoint3D::locked(
            JointEndpoint::on_sphere(0, [0.0; 3]),
            JointEndpoint::on_static_sphere(0, static_sphere_local),
        )),
        OrientedJoint3D::from(FixedJoint3D::locked(
            JointEndpoint::on_composite(0, [0.0; 3]),
            JointEndpoint::on_static_composite(0, static_composite_local),
        )),
    ];
    let dt = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    for step in 0..120 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                composites: &mut composites,
                obbs: &mut obbs,
                capsules: &mut capsules,
                spheres: &mut spheres,
            },
            &statics,
            &joints,
            gravity,
            dt,
            16,
        )
        .expect("step");
        assert_finite_obb(&obbs[0], "static-obb anchored");
        assert_finite_capsule(&capsules[0], "static-capsule anchored");
        assert_finite_sphere(&spheres[0], "static-sphere anchored");
        assert_finite_composite(&composites[0], "static-composite anchored");
        assert!(
            dist3(obbs[0].center, expected_obb) < 2e-3,
            "step {step}: obb anchor {:?} vs {expected_obb:?}",
            obbs[0].center
        );
        assert!(
            quat_angle(obbs[0].orientation, static_obb_rot) < 2e-3,
            "step {step}: obb orientation"
        );
        assert!(
            dist3(capsules[0].center, expected_capsule) < 2e-3,
            "step {step}: capsule anchor {:?} vs {expected_capsule:?}",
            capsules[0].center
        );
        assert!(
            dist3(capsules[0].axis, static_capsule_axis) < 2e-3,
            "step {step}: capsule axis {:?}",
            capsules[0].axis
        );
        assert!(
            dist3(spheres[0].center, expected_sphere) < 2e-3,
            "step {step}: sphere anchor {:?} vs {expected_sphere:?}",
            spheres[0].center
        );
        assert!(
            dist3(composites[0].center, expected_composite) < 2e-3,
            "step {step}: composite anchor {:?} vs {expected_composite:?}",
            composites[0].center
        );
        assert!(
            quat_angle(composites[0].orientation, static_composite_rot) < 2e-3,
            "step {step}: composite orientation"
        );
    }
}

#[test]
fn hinge_anchors_to_rotated_static_body() {
    let static_rot = quat_axis([0.0, 0.0, 1.0], 0.3);
    let static_obb = StaticObb3D::new_oriented([0.0, 0.0, 0.0], [0.4; 3], static_rot, 0.0, 0.5)
        .expect("static obb");
    let static_local = [0.0, 2.5, 0.0];
    let pivot = body_anchor([0.0, 0.0, 0.0], static_rot, static_local);
    let body_local_anchor = [0.0, 0.5, 0.0];
    let center = sub3(pivot, quat_rotate(quat_identity(), body_local_anchor));
    let mut obbs = [ObbBody3D::new(center, [0.25, 0.5, 0.25], 1.0, 0.0, 0.5).expect("bob")];
    obbs[0].angular_velocity = [0.0, 0.0, 1.5];
    let statics = JointStatics3D {
        obbs: std::slice::from_ref(&static_obb),
        ..Default::default()
    };
    let hinge = HingeJoint3D::new(
        JointEndpoint::on_static_obb(0, static_local),
        JointEndpoint::on_obb(0, body_local_anchor),
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
    );
    let joint = OrientedJoint3D::from(hinge);
    let static_axis_world = quat_rotate(static_rot, [0.0, 0.0, 1.0]);
    let dt = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let mut max_angle = 0.0_f64;
    for step in 0..90 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                obbs: &mut obbs,
                ..Default::default()
            },
            &statics,
            &[joint],
            gravity,
            dt,
            16,
        )
        .expect("step");
        assert_finite_obb(&obbs[0], "hinge static bob");
        let anchor = body_anchor(obbs[0].center, obbs[0].orientation, body_local_anchor);
        let anchor_error = dist3(anchor, pivot);
        assert!(
            anchor_error < 2e-3,
            "step {step}: hinge static anchor error {anchor_error}"
        );
        let body_axis = quat_rotate(obbs[0].orientation, [0.0, 0.0, 1.0]);
        let axis_error = norm3(cross3(body_axis, static_axis_world));
        assert!(
            axis_error < 2e-3,
            "step {step}: hinge static axis error {axis_error}"
        );
        max_angle = max_angle.max(quat_angle(obbs[0].orientation, quat_identity()));
    }
    assert!(max_angle > 0.1, "hinge on static body should swing");
}

// ---------------------------------------------------------------------------
// Stacks, chains and bounded energy
// ---------------------------------------------------------------------------

#[test]
fn box_stack_remains_stable() {
    let ground = StaticObb3D::new([0.0, -0.25, 0.0], [6.0, 0.25, 6.0], 0.0, 0.7).expect("ground");
    let mut obbs: Vec<ObbBody3D> = (0..4)
        .map(|index| {
            ObbBody3D::new([0.0, 0.5 + index as f64, 0.0], [0.5; 3], 1.0, 0.0, 0.7)
                .expect("stack box")
        })
        .collect();
    let statics = JointStatics3D {
        obbs: std::slice::from_ref(&ground),
        ..Default::default()
    };
    let dt = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    for step in 0..300 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                obbs: &mut obbs,
                ..Default::default()
            },
            &statics,
            &[],
            gravity,
            dt,
            12,
        )
        .expect("stack step");
        for (index, body) in obbs.iter().enumerate() {
            assert_finite_obb(body, &format!("stack[{index}]"));
            assert!(
                body.center[1] > -0.2 && body.center[1] < 5.0,
                "step {step}: stack[{index}] escaped vertically: {:?}",
                body.center
            );
            assert!(
                body.center[0].abs() < 1.0 && body.center[2].abs() < 1.0,
                "step {step}: stack[{index}] escaped laterally: {:?}",
                body.center
            );
        }
    }
    for (index, body) in obbs.iter().enumerate() {
        let expected = 0.5 + index as f64;
        assert!(
            (body.center[1] - expected).abs() < 0.12,
            "stack box {index} height {} vs {expected}",
            body.center[1]
        );
        assert!(
            norm3(body.velocity) < 0.2,
            "stack box {index} still moving: {:?}",
            body.velocity
        );
    }
}

#[test]
fn hinge_chain_with_initial_swing_stays_bounded() {
    // Three boxes hanging from a world pivot and linked by hinges about Z.
    // Links are 0.4 half-height boxes spaced 1.0 apart, so adjacent links have
    // a 0.2 gap and the only constraints between them are the hinges.
    let mut obbs: Vec<ObbBody3D> = [2.6, 1.6, 0.6]
        .iter()
        .map(|&y| ObbBody3D::new([0.0, y, 0.0], [0.25, 0.4, 0.25], 1.0, 0.0, 0.5).expect("link"))
        .collect();
    obbs[2].velocity = [1.2, 0.0, 0.0];
    let statics = JointStatics3D::default();
    let joints = vec![
        OrientedJoint3D::from(HingeJoint3D::new(
            JointEndpoint::world([0.0, 3.1, 0.0]),
            JointEndpoint::on_obb(0, [0.0, 0.5, 0.0]),
            [0.0, 0.0, 1.0],
            [0.0, 0.0, 1.0],
        )),
        OrientedJoint3D::from(HingeJoint3D::new(
            JointEndpoint::on_obb(0, [0.0, -0.5, 0.0]),
            JointEndpoint::on_obb(1, [0.0, 0.5, 0.0]),
            [0.0, 0.0, 1.0],
            [0.0, 0.0, 1.0],
        )),
        OrientedJoint3D::from(HingeJoint3D::new(
            JointEndpoint::on_obb(1, [0.0, -0.5, 0.0]),
            JointEndpoint::on_obb(2, [0.0, 0.5, 0.0]),
            [0.0, 0.0, 1.0],
            [0.0, 0.0, 1.0],
        )),
    ];
    let endpoints = [
        ([0.0, 0.5, 0.0], [0.0, -0.5, 0.0]),
        ([0.0, -0.5, 0.0], [0.0, 0.5, 0.0]),
        ([0.0, -0.5, 0.0], [0.0, 0.5, 0.0]),
    ];
    let dt = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let mut max_speed = 0.0_f64;
    let mut max_anchor_error = 0.0_f64;
    let mut max_axis_error = 0.0_f64;
    for step in 0..300 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                obbs: &mut obbs,
                ..Default::default()
            },
            &statics,
            &joints,
            gravity,
            dt,
            32,
        )
        .expect("chain step");
        for (index, body) in obbs.iter().enumerate() {
            assert_finite_obb(body, &format!("chain[{index}]"));
            let speed = norm3(body.velocity) + norm3(body.angular_velocity);
            assert!(
                speed < 25.0,
                "step {step}: chain[{index}] speed exploded: {speed}"
            );
            max_speed = max_speed.max(speed);
        }
        let world_anchor = [0.0, 3.1, 0.0];
        for (joint_index, (local_a, local_b)) in endpoints.iter().enumerate() {
            let (body_a, body_b, anchor_b) = match joint_index {
                0 => (0, 0, world_anchor),
                1 => (0, 1, {
                    let _ = local_a;
                    body_anchor(obbs[1].center, obbs[1].orientation, *local_b)
                }),
                _ => (1, 2, {
                    let _ = local_a;
                    body_anchor(obbs[2].center, obbs[2].orientation, *local_b)
                }),
            };
            let anchor_a = body_anchor(obbs[body_a].center, obbs[body_a].orientation, *local_a);
            let error = dist3(anchor_a, anchor_b);
            max_anchor_error = max_anchor_error.max(error);
            assert!(
                error < 1e-2,
                "step {step}: chain joint {joint_index} anchor error {error}"
            );
            let axis_error = norm3(cross3(
                quat_rotate(obbs[body_a].orientation, [0.0, 0.0, 1.0]),
                if joint_index == 0 {
                    [0.0, 0.0, 1.0]
                } else {
                    quat_rotate(obbs[body_b].orientation, [0.0, 0.0, 1.0])
                },
            ));
            max_axis_error = max_axis_error.max(axis_error);
            assert!(
                axis_error < 1e-2,
                "step {step}: chain joint {joint_index} axis error {axis_error} bodies={:?}",
                obbs.iter()
                    .map(|b| (b.orientation, b.center, b.angular_velocity))
                    .collect::<Vec<_>>()
            );
        }
    }
    assert!(max_speed > 0.5, "chain should swing: max_speed={max_speed}");
    assert!(
        max_anchor_error < 5e-3,
        "anchor residual {max_anchor_error}"
    );
    assert!(max_axis_error < 5e-3, "axis residual {max_axis_error}");
}

#[test]
fn hinge_pendulum_energy_and_radius_stay_bounded() {
    // Pivot [0,2,0], body centre [1,2,0], local anchor [-1,0,0]; gravity swings
    // the body down about Z from the horizontal.
    let mut obbs = [ObbBody3D::new([1.0, 2.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5).expect("bob")];
    let statics = JointStatics3D::default();
    let joint = OrientedJoint3D::from(HingeJoint3D::new(
        JointEndpoint::world([0.0, 2.0, 0.0]),
        JointEndpoint::on_obb(0, [-1.0, 0.0, 0.0]),
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
    ));
    let dt = 1.0 / 120.0;
    let gravity = [0.0, -9.81, 0.0];
    let mut max_speed = 0.0_f64;
    let mut max_radius_error = 0.0_f64;
    for step in 0..720 {
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                obbs: &mut obbs,
                ..Default::default()
            },
            &statics,
            &[joint],
            gravity,
            dt,
            24,
        )
        .expect("pendulum step");
        assert_finite_obb(&obbs[0], "pendulum");
        let radius = dist3(obbs[0].center, [0.0, 2.0, 0.0]);
        assert!(
            (radius - 1.0).abs() < 5e-3,
            "step {step}: pendulum radius {radius}"
        );
        max_radius_error = max_radius_error.max((radius - 1.0).abs());
        let speed = norm3(obbs[0].velocity);
        assert!(speed < 7.0, "step {step}: pendulum speed exploded: {speed}");
        max_speed = max_speed.max(speed);
        assert!(
            obbs[0].center[1] >= 0.9 && obbs[0].center[1] <= 2.1,
            "step {step}: pendulum height out of range: {:?}",
            obbs[0].center
        );
    }
    assert!(
        max_speed > 3.0,
        "pendulum should swing: max_speed={max_speed}"
    );
    assert!(
        max_radius_error < 5e-3,
        "radius residual {max_radius_error}"
    );
}

// ---------------------------------------------------------------------------
// Determinism and CCD
// ---------------------------------------------------------------------------

fn determinism_scene() -> (
    Vec<ObbBody3D>,
    Vec<OrientedCapsuleBody3D>,
    Vec<SphereBody3D>,
    Vec<OrientedCompositeBody3D>,
    Vec<StaticObb3D>,
    Vec<OrientedJoint3D>,
) {
    let ground = StaticObb3D::new([0.0, -0.25, 0.0], [6.0, 0.25, 6.0], 0.0, 0.6).expect("ground");
    let obb = ObbBody3D::new([-1.0, 0.7, 0.0], [0.4; 3], 1.0, 0.0, 0.6).expect("obb");
    let capsule =
        OrientedCapsuleBody3D::new([1.0, 0.7, 0.0], [0.0, 1.0, 0.0], 0.4, 0.2, 1.2, 0.0, 0.5)
            .expect("capsule");
    let mut sphere = SphereBody3D::new([2.5, 2.0, 0.0], 0.25, 1.0, 0.0, 0.5).expect("sphere");
    sphere.velocity = [1.0, 0.0, 0.0];
    let composite = make_composite([-2.5, 2.0, 0.0], quat_axis([0.0, 1.0, 0.0], 0.4));
    let joints = vec![
        OrientedJoint3D::from(DistanceJoint3D::spring(
            JointEndpoint::on_obb(0, [0.0; 3]),
            JointEndpoint::on_capsule(0, [0.0; 3]),
            2.0,
            55.0,
            4.0,
        )),
        OrientedJoint3D::from(FixedJoint3D::locked(
            JointEndpoint::on_sphere(0, [0.0; 3]),
            JointEndpoint::world([2.5, 2.0, 0.0]),
        )),
        OrientedJoint3D::from(
            HingeJoint3D::new(
                JointEndpoint::world([-2.5, 2.5, 0.0]),
                JointEndpoint::on_composite(0, [0.0, 0.5, 0.0]),
                [0.0, 0.0, 1.0],
                [0.0, 0.0, 1.0],
            )
            .with_limits(-0.5, 0.5)
            .with_motor(1.5, 6.0),
        ),
    ];
    (
        vec![obb],
        vec![capsule],
        vec![sphere],
        vec![composite],
        vec![ground],
        joints,
    )
}

#[test]
fn jointed_step_is_deterministic() {
    let dt = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let run = || {
        let (mut obbs, mut capsules, mut spheres, mut composites, statics, joints) =
            determinism_scene();
        let statics_view = JointStatics3D {
            obbs: &statics,
            ..Default::default()
        };
        for _ in 0..90 {
            step_oriented_bodies_with_joints_3d(
                &mut JointBodies3D {
                    obbs: &mut obbs,
                    capsules: &mut capsules,
                    spheres: &mut spheres,
                    composites: &mut composites,
                },
                &statics_view,
                &joints,
                gravity,
                dt,
                12,
            )
            .expect("deterministic step");
        }
        (obbs, capsules, spheres, composites)
    };
    let first = run();
    let second = run();
    assert_eq!(first.0, second.0, "OBB sequence diverged");
    assert_eq!(first.1, second.1, "capsule sequence diverged");
    assert_eq!(first.2, second.2, "sphere sequence diverged");
    assert_eq!(first.3, second.3, "composite sequence diverged");
    // The scene must actually exercise motion.
    assert!(
        first.0[0].center != [-1.0, 0.7, 0.0],
        "OBB did not move in determinism scene"
    );
    assert!(
        quat_angle(first.3[0].orientation, quat_axis([0.0, 1.0, 0.0], 0.4)) > 1e-2,
        "composite did not rotate in determinism scene"
    );
}

#[test]
fn ccd_stops_fast_box_at_thin_wall() {
    let wall = StaticObb3D::new([0.0, 0.0, 0.0], [0.02, 5.0, 5.0], 0.0, 0.0).expect("wall");
    let statics = JointStatics3D {
        obbs: std::slice::from_ref(&wall),
        ..Default::default()
    };
    let dt = 1.0 / 60.0;
    let make_body = || {
        let mut body = ObbBody3D::new([-0.5, 0.0, 0.0], [0.05; 3], 1.0, 0.0, 0.0).expect("bullet");
        body.velocity = [40.0, 0.0, 0.0];
        body
    };
    // Continuous step stops the bullet on the near face of the wall.
    let mut obbs = [make_body()];
    step_oriented_bodies_with_joints_3d_ccd(
        &mut JointBodies3D {
            obbs: &mut obbs,
            ..Default::default()
        },
        &statics,
        &[],
        [0.0; 3],
        dt,
        8,
    )
    .expect("ccd step");
    assert_finite_obb(&obbs[0], "ccd bullet");
    assert!(
        obbs[0].center[0] < -0.05 && obbs[0].center[0] > -0.12,
        "ccd bullet should rest on the near wall face: {:?}",
        obbs[0].center
    );
    assert!(
        obbs[0].velocity[0] <= 0.1,
        "ccd bullet should be stopped: {:?}",
        obbs[0].velocity
    );
    // A discrete step with the same speed tunnels through the thin wall,
    // demonstrating why the continuous path substeps.
    let mut discrete = [make_body()];
    step_oriented_bodies_with_joints_3d(
        &mut JointBodies3D {
            obbs: &mut discrete,
            ..Default::default()
        },
        &statics,
        &[],
        [0.0; 3],
        dt,
        8,
    )
    .expect("discrete step");
    assert!(
        discrete[0].center[0] > 0.05,
        "discrete step should pass through the thin wall: {:?}",
        discrete[0].center
    );
}

// ---------------------------------------------------------------------------
// Validation, capacity and atomicity
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct ValidationScene {
    obbs: Vec<ObbBody3D>,
    capsules: Vec<OrientedCapsuleBody3D>,
    spheres: Vec<SphereBody3D>,
    composites: Vec<OrientedCompositeBody3D>,
    statics: Vec<StaticObb3D>,
}

impl ValidationScene {
    fn new() -> Self {
        let mut obb = ObbBody3D::new([0.0, 2.0, 0.0], [0.3; 3], 1.0, 0.0, 0.5).expect("obb");
        obb.velocity = [0.3, 0.0, 0.0];
        let capsule =
            OrientedCapsuleBody3D::new([2.0, 2.5, 0.0], [0.0, 1.0, 0.0], 0.3, 0.15, 1.0, 0.0, 0.5)
                .expect("capsule");
        let mut sphere = SphereBody3D::new([4.0, 2.5, 0.0], 0.2, 1.0, 0.0, 0.5).expect("sphere");
        sphere.velocity = [0.2, 0.0, 0.0];
        let composite = make_composite([6.0, 2.5, 0.0], quat_identity());
        let ground =
            StaticObb3D::new([0.0, -0.5, 0.0], [12.0, 0.5, 12.0], 0.0, 0.6).expect("ground");
        Self {
            obbs: vec![obb],
            capsules: vec![capsule],
            spheres: vec![sphere],
            composites: vec![composite],
            statics: vec![ground],
        }
    }

    fn step(
        &mut self,
        joints: &[OrientedJoint3D],
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
    ) -> Result<(), OrientedJoints3dError> {
        let statics_view = JointStatics3D {
            obbs: &self.statics,
            ..Default::default()
        };
        step_oriented_bodies_with_joints_3d(
            &mut JointBodies3D {
                obbs: &mut self.obbs,
                capsules: &mut self.capsules,
                spheres: &mut self.spheres,
                composites: &mut self.composites,
            },
            &statics_view,
            joints,
            gravity,
            dt,
            iterations,
        )
    }

    fn step_ccd(
        &mut self,
        joints: &[OrientedJoint3D],
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
    ) -> Result<(), OrientedJoints3dError> {
        let statics_view = JointStatics3D {
            obbs: &self.statics,
            ..Default::default()
        };
        step_oriented_bodies_with_joints_3d_ccd(
            &mut JointBodies3D {
                obbs: &mut self.obbs,
                capsules: &mut self.capsules,
                spheres: &mut self.spheres,
                composites: &mut self.composites,
            },
            &statics_view,
            joints,
            gravity,
            dt,
            iterations,
        )
    }

    fn assert_unchanged(&self, snapshot: &Self) {
        // Debug formatting distinguishes -0.0 from 0.0 and prints NaN
        // consistently, so bit-level input preservation is checked even for
        // cases that intentionally contain non-finite values.
        assert_eq!(
            format!("{:?}", self.obbs),
            format!("{:?}", snapshot.obbs),
            "OBB inputs mutated on error"
        );
        assert_eq!(
            format!("{:?}", self.capsules),
            format!("{:?}", snapshot.capsules),
            "capsule inputs mutated on error"
        );
        assert_eq!(
            format!("{:?}", self.spheres),
            format!("{:?}", snapshot.spheres),
            "sphere inputs mutated on error"
        );
        assert_eq!(
            format!("{:?}", self.composites),
            format!("{:?}", snapshot.composites),
            "composite inputs mutated on error"
        );
        assert_eq!(
            format!("{:?}", self.statics),
            format!("{:?}", snapshot.statics),
            "static inputs mutated on error"
        );
    }
}

fn valid_fixed_joint() -> OrientedJoint3D {
    OrientedJoint3D::from(FixedJoint3D::locked(
        JointEndpoint::on_obb(0, [0.0; 3]),
        JointEndpoint::world([0.0, 2.0, 0.0]),
    ))
}

#[test]
fn invalid_configs_are_rejected_atomically() {
    let dt = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let bad_configs = [
        (gravity, 0.0_f64, 8_usize),
        (gravity, -0.1, 8),
        (gravity, 1.5, 8),
        ([f64::NAN, 0.0, 0.0], dt, 8),
        ([0.0, f64::INFINITY, 0.0], dt, 8),
        (gravity, dt, 0),
        (gravity, dt, MAX_ITERATIONS + 1),
    ];
    for (bad_gravity, bad_dt, bad_iterations) in bad_configs {
        let mut scene = ValidationScene::new();
        let snapshot = scene.clone();
        let error = scene
            .step(&[valid_fixed_joint()], bad_gravity, bad_dt, bad_iterations)
            .expect_err("bad config should be rejected");
        assert_eq!(error, OrientedJoints3dError::InvalidConfig);
        scene.assert_unchanged(&snapshot);
    }
}

#[test]
fn invalid_bodies_are_rejected_atomically() {
    let dt = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let mut cases: Vec<(&str, Box<dyn Fn(&mut ValidationScene)>)> = Vec::new();
    cases.push((
        "obb NaN centre",
        Box::new(|scene: &mut ValidationScene| {
            scene.obbs[0].center[0] = f64::NAN;
        }),
    ));
    cases.push((
        "obb zero extent",
        Box::new(|scene: &mut ValidationScene| {
            scene.obbs[0].half_extents[1] = 0.0;
        }),
    ));
    cases.push((
        "obb non-unit orientation",
        Box::new(|scene: &mut ValidationScene| {
            scene.obbs[0].orientation = [0.0, 0.0, 0.0, 2.0];
        }),
    ));
    cases.push((
        "capsule zero radius",
        Box::new(|scene: &mut ValidationScene| {
            scene.capsules[0].radius = 0.0;
        }),
    ));
    cases.push((
        "capsule zero axis",
        Box::new(|scene: &mut ValidationScene| {
            scene.capsules[0].axis = [0.0, 0.0, 0.0];
        }),
    ));
    cases.push((
        "sphere negative mass",
        Box::new(|scene: &mut ValidationScene| {
            scene.spheres[0].mass = -1.0;
        }),
    ));
    cases.push((
        "sphere non-finite velocity",
        Box::new(|scene: &mut ValidationScene| {
            scene.spheres[0].velocity[2] = f64::INFINITY;
        }),
    ));
    cases.push((
        "composite NaN centre",
        Box::new(|scene: &mut ValidationScene| {
            scene.composites[0].center[1] = f64::NAN;
        }),
    ));
    cases.push((
        "static obb NaN centre",
        Box::new(|scene: &mut ValidationScene| {
            scene.statics[0].center[0] = f64::NAN;
        }),
    ));
    cases.push((
        "static obb negative friction",
        Box::new(|scene: &mut ValidationScene| {
            scene.statics[0].friction = -0.5;
        }),
    ));
    for (name, mutate) in cases {
        let mut scene = ValidationScene::new();
        mutate(&mut scene);
        let snapshot = scene.clone();
        let error = scene
            .step(&[], gravity, dt, 8)
            .expect_err(&format!("{name} should be rejected"));
        assert_eq!(error, OrientedJoints3dError::InvalidBody, "case: {name}");
        scene.assert_unchanged(&snapshot);
    }
}

#[test]
#[allow(clippy::vec_init_then_push)]
fn invalid_joints_are_rejected_atomically() {
    let dt = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let a = JointEndpoint::on_obb(0, [0.0; 3]);
    let b = JointEndpoint::world([0.0, 2.0, 0.0]);
    let world_a = JointEndpoint::world([0.0, 2.0, 0.0]);
    let world_b = JointEndpoint::world([1.0, 2.0, 0.0]);
    let same_a = JointEndpoint::on_obb(0, [0.0, 0.5, 0.0]);
    let same_b = JointEndpoint::on_obb(0, [-0.5, 0.0, 0.0]);
    let mut invalid: Vec<(&str, OrientedJoint3D)> = Vec::new();
    invalid.push((
        "distance NaN rest",
        DistanceJoint3D::rigid(a, b, f64::NAN).into(),
    ));
    invalid.push((
        "distance negative rest",
        DistanceJoint3D::rigid(a, b, -0.5).into(),
    ));
    invalid.push((
        "distance negative stiffness",
        DistanceJoint3D::spring(a, b, 1.0, -1.0, 0.0).into(),
    ));
    invalid.push((
        "distance NaN damping",
        DistanceJoint3D::spring(a, b, 1.0, 1.0, f64::NAN).into(),
    ));
    invalid.push((
        "distance negative force cap",
        DistanceJoint3D::rigid(a, b, 1.0)
            .with_max_force(-1.0)
            .into(),
    ));
    invalid.push((
        "distance infinite force cap",
        DistanceJoint3D::rigid(a, b, 1.0)
            .with_max_force(f64::INFINITY)
            .into(),
    ));
    invalid.push((
        "distance same body",
        DistanceJoint3D::rigid(same_a, same_b, 1.0).into(),
    ));
    invalid.push((
        "distance world-world",
        DistanceJoint3D::rigid(world_a, world_b, 1.0).into(),
    ));
    invalid.push((
        "fixed non-unit frame",
        FixedJoint3D::point(a.with_frame([0.0, 0.0, 0.0, 2.0]), b).into(),
    ));
    invalid.push((
        "fixed NaN anchor",
        FixedJoint3D::point(a, JointEndpoint::world([f64::NAN, 0.0, 0.0])).into(),
    ));
    invalid.push((
        "fixed same body",
        FixedJoint3D::point(same_a, same_b).into(),
    ));
    invalid.push((
        "fixed world-world",
        FixedJoint3D::locked(world_a, world_b).into(),
    ));
    invalid.push((
        "fixed static-static",
        FixedJoint3D::point(
            JointEndpoint::on_static_obb(0, [0.0, 0.0, 0.0]),
            JointEndpoint::on_static_obb(0, [1.0, 0.0, 0.0]),
        )
        .into(),
    ));
    invalid.push((
        "fixed static-static distinct",
        FixedJoint3D::locked(
            JointEndpoint::on_static_obb(0, [0.0, 0.0, 0.0]),
            JointEndpoint::on_static_obb(0, [1.0, 0.0, 0.0]),
        )
        .into(),
    ));
    invalid.push((
        "fixed out-of-range dynamic handle",
        FixedJoint3D::point(JointEndpoint::on_obb(9, [0.0; 3]), b).into(),
    ));
    invalid.push((
        "fixed out-of-range static handle",
        FixedJoint3D::locked(a, JointEndpoint::on_static_obb(9, [0.0; 3])).into(),
    ));
    invalid.push((
        "hinge non-unit axis a",
        HingeJoint3D::new(a, b, [0.0, 2.0, 0.0], [0.0, 0.0, 1.0]).into(),
    ));
    invalid.push((
        "hinge non-unit axis b",
        HingeJoint3D::new(a, b, [0.0, 0.0, 1.0], [0.0, 0.0, 0.0]).into(),
    ));
    invalid.push((
        "hinge NaN axis",
        HingeJoint3D::new(a, b, [f64::NAN, 0.0, 0.0], [0.0, 0.0, 1.0]).into(),
    ));
    invalid.push((
        "hinge limits reversed",
        HingeJoint3D::new(a, b, [0.0, 0.0, 1.0], [0.0, 0.0, 1.0])
            .with_limits(0.5, -0.5)
            .into(),
    ));
    invalid.push((
        "hinge limits out of range",
        HingeJoint3D::new(a, b, [0.0, 0.0, 1.0], [0.0, 0.0, 1.0])
            .with_limits(-4.0, 0.0)
            .into(),
    ));
    invalid.push((
        "hinge limits NaN",
        HingeJoint3D::new(a, b, [0.0, 0.0, 1.0], [0.0, 0.0, 1.0])
            .with_limits(f64::NAN, 0.5)
            .into(),
    ));
    invalid.push((
        "hinge motor negative torque",
        HingeJoint3D::new(a, b, [0.0, 0.0, 1.0], [0.0, 0.0, 1.0])
            .with_motor(1.0, -1.0)
            .into(),
    ));
    invalid.push((
        "hinge motor NaN target",
        HingeJoint3D::new(a, b, [0.0, 0.0, 1.0], [0.0, 0.0, 1.0])
            .with_motor(f64::NAN, 1.0)
            .into(),
    ));
    invalid.push((
        "hinge reference angle out of range",
        HingeJoint3D::new(a, b, [0.0, 0.0, 1.0], [0.0, 0.0, 1.0])
            .with_reference_angle(4.0)
            .into(),
    ));
    invalid.push((
        "hinge same body",
        HingeJoint3D::new(same_a, same_b, [0.0, 0.0, 1.0], [0.0, 0.0, 1.0]).into(),
    ));
    invalid.push((
        "hinge world-world",
        HingeJoint3D::new(world_a, world_b, [0.0, 0.0, 1.0], [0.0, 0.0, 1.0]).into(),
    ));
    // The validation scene's OBB sits at [0, 2, 0] with identity orientation,
    // so a world axis [0, -1, 0] and a body-local axis [0, 1, 0] resolve to
    // exactly antiparallel world axes.
    let body_endpoint = JointEndpoint::on_obb(0, [0.0; 3]);
    let world_endpoint = JointEndpoint::world([0.0, 2.0, 0.0]);
    invalid.push((
        "hinge antiparallel axes",
        HingeJoint3D::new(
            world_endpoint,
            body_endpoint,
            [0.0, -1.0, 0.0],
            [0.0, 1.0, 0.0],
        )
        .into(),
    ));
    let near_antiparallel = {
        let raw: [f64; 3] = [0.0005, -1.0, 0.0];
        let length = (raw[0] * raw[0] + raw[1] * raw[1]).sqrt();
        [raw[0] / length, raw[1] / length, 0.0]
    };
    invalid.push((
        "hinge near-antiparallel axes",
        HingeJoint3D::new(
            world_endpoint,
            body_endpoint,
            near_antiparallel,
            [0.0, 1.0, 0.0],
        )
        .into(),
    ));
    for (name, joint) in invalid {
        let mut scene = ValidationScene::new();
        let snapshot = scene.clone();
        let error = scene
            .step(&[joint], gravity, dt, 8)
            .expect_err(&format!("{name} should be rejected"));
        assert_eq!(error, OrientedJoints3dError::InvalidJoint, "case: {name}");
        scene.assert_unchanged(&snapshot);
        // The continuous entry point applies the same validation atomically.
        let error_ccd = scene
            .step_ccd(&[joint], gravity, dt, 8)
            .expect_err(&format!("{name} (ccd) should be rejected"));
        assert_eq!(
            error_ccd,
            OrientedJoints3dError::InvalidJoint,
            "case ccd: {name}"
        );
        scene.assert_unchanged(&snapshot);
    }
}

#[test]
fn capacity_limits_are_rejected_atomically() {
    let dt = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let a = JointEndpoint::on_obb(0, [0.0; 3]);
    let b = JointEndpoint::world([0.0, 2.0, 0.0]);

    // Too many joints.
    let mut scene = ValidationScene::new();
    let snapshot = scene.clone();
    let mut joints = vec![OrientedJoint3D::from(FixedJoint3D::locked(a, b)); MAX_JOINTS_3D + 1];
    let error = scene
        .step(&joints, gravity, dt, 8)
        .expect_err("joint capacity");
    assert_eq!(error, OrientedJoints3dError::Capacity);
    scene.assert_unchanged(&snapshot);
    joints.truncate(MAX_JOINTS_3D);
    // At the joint limit the step still succeeds when bodies are otherwise valid.
    scene
        .step(&joints, gravity, dt, 8)
        .expect("exactly MAX_JOINTS_3D joints should be accepted");

    // Too many dynamic bodies.
    let mut scene = ValidationScene::new();
    scene.obbs = (0..=MAX_BODIES_3D)
        .map(|index| {
            ObbBody3D::new(
                [10.0 + index as f64 * 2.0, 2.0, 0.0],
                [0.2; 3],
                1.0,
                0.0,
                0.5,
            )
            .expect("obb")
        })
        .collect();
    let snapshot = scene.clone();
    let error = scene.step(&[], gravity, dt, 8).expect_err("body capacity");
    assert_eq!(error, OrientedJoints3dError::Capacity);
    scene.assert_unchanged(&snapshot);

    // Too many parts in one composite (constructed raw above the validated
    // constructor limit so the capacity path is exercised).
    let parts: Vec<CompositePart> = (0..=MAX_PARTS_3D)
        .map(|index| {
            CompositePart::boxed(
                [index as f64, 0.0, 0.0],
                quat_identity(),
                [0.25; 3],
                1.0,
                0.0,
                0.5,
            )
            .expect("part")
        })
        .collect();
    let oversized = OrientedCompositeBody3D {
        shape: CompositeShape { parts },
        center: [0.0; 3],
        orientation: quat_identity(),
        velocity: [0.0; 3],
        angular_velocity: [0.0; 3],
        sleeping: false,
    };
    let mut scene = ValidationScene::new();
    scene.composites = vec![oversized];
    let snapshot = scene.clone();
    let error = scene.step(&[], gravity, dt, 8).expect_err("part capacity");
    assert_eq!(error, OrientedJoints3dError::Capacity);
    scene.assert_unchanged(&snapshot);

    // CCD substep budget: a very fast small body needs more than the bounded
    // number of substeps.
    let mut scene = ValidationScene::new();
    let mut fast = ObbBody3D::new([0.0, 2.0, 0.0], [0.02; 3], 1.0, 0.0, 0.5).expect("fast");
    fast.velocity = [1000.0, 0.0, 0.0];
    scene.obbs = vec![fast];
    let snapshot = scene.clone();
    let error = scene
        .step_ccd(&[], [0.0; 3], dt, 8)
        .expect_err("ccd substep capacity");
    assert_eq!(error, OrientedJoints3dError::Capacity);
    scene.assert_unchanged(&snapshot);
}

// ---------------------------------------------------------------------------
// Randomized constraint residual checks
// ---------------------------------------------------------------------------

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0
    }

    fn unit(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
    }

    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    fn vec(&mut self, lo: f64, hi: f64) -> [f64; 3] {
        [self.range(lo, hi), self.range(lo, hi), self.range(lo, hi)]
    }

    fn index(&mut self, len: usize) -> usize {
        (self.next_u64() % len as u64) as usize
    }

    fn chance(&mut self, probability: f64) -> bool {
        self.unit() < probability
    }
}

fn rand_unit(rng: &mut Rng) -> [f64; 3] {
    for _ in 0..16 {
        let candidate = rng.vec(-1.0, 1.0);
        let length = norm3(candidate);
        if length > 0.05 && length.is_finite() {
            return scale3(candidate, length.recip());
        }
    }
    [0.0, 1.0, 0.0]
}

fn rand_quat(rng: &mut Rng) -> [f64; 4] {
    quat_axis(
        rand_unit(rng),
        rng.range(-std::f64::consts::PI, std::f64::consts::PI),
    )
}

fn body_pose_of(
    obbs: &[ObbBody3D],
    capsules: &[OrientedCapsuleBody3D],
    spheres: &[SphereBody3D],
    composites: &[OrientedCompositeBody3D],
    body: BodyRef,
) -> ([f64; 3], [f64; 4]) {
    match body {
        BodyRef::Obb(index) => (obbs[index].center, obbs[index].orientation),
        BodyRef::Capsule(index) => (capsules[index].center, capsules[index].orientation),
        BodyRef::Sphere(index) => (spheres[index].center, spheres[index].orientation),
        BodyRef::Composite(index) => (composites[index].center, composites[index].orientation),
    }
}

#[derive(Clone, Copy, Debug)]
enum BodyRef {
    Obb(usize),
    Capsule(usize),
    Sphere(usize),
    Composite(usize),
}

#[derive(Clone, Copy, Debug)]
enum TestEndpoint {
    World {
        anchor: [f64; 3],
    },
    Body {
        body: BodyRef,
        local_anchor: [f64; 3],
    },
}

impl TestEndpoint {
    fn to_endpoint(self) -> JointEndpoint {
        match self {
            Self::World { anchor } => JointEndpoint::world(anchor),
            Self::Body { body, local_anchor } => match body {
                BodyRef::Obb(index) => JointEndpoint::on_obb(index, local_anchor),
                BodyRef::Capsule(index) => JointEndpoint::on_capsule(index, local_anchor),
                BodyRef::Sphere(index) => JointEndpoint::on_sphere(index, local_anchor),
                BodyRef::Composite(index) => JointEndpoint::on_composite(index, local_anchor),
            },
        }
    }

    fn pose(
        self,
        obbs: &[ObbBody3D],
        capsules: &[OrientedCapsuleBody3D],
        spheres: &[SphereBody3D],
        composites: &[OrientedCompositeBody3D],
    ) -> ([f64; 3], [f64; 4]) {
        match self {
            Self::World { anchor } => (anchor, quat_identity()),
            Self::Body { body, local_anchor } => {
                let (center, orientation) = body_pose_of(obbs, capsules, spheres, composites, body);
                (body_anchor(center, orientation, local_anchor), orientation)
            }
        }
    }

    fn axis(
        self,
        local_axis: [f64; 3],
        obbs: &[ObbBody3D],
        capsules: &[OrientedCapsuleBody3D],
        spheres: &[SphereBody3D],
        composites: &[OrientedCompositeBody3D],
    ) -> [f64; 3] {
        match self {
            Self::World { .. } => local_axis,
            Self::Body { .. } => {
                let (_, orientation) = self.pose(obbs, capsules, spheres, composites);
                quat_rotate(orientation, local_axis)
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum TestJoint {
    Fixed {
        a: TestEndpoint,
        b: TestEndpoint,
        lock: bool,
    },
    Hinge {
        a: TestEndpoint,
        b: TestEndpoint,
        axis_a: [f64; 3],
        axis_b: [f64; 3],
        limits: Option<(f64, f64)>,
        reference: f64,
    },
    RigidDistance {
        a: TestEndpoint,
        b: TestEndpoint,
        rest: f64,
    },
    Spring {
        a: TestEndpoint,
        b: TestEndpoint,
    },
}

struct RandomScene {
    obbs: Vec<ObbBody3D>,
    capsules: Vec<OrientedCapsuleBody3D>,
    spheres: Vec<SphereBody3D>,
    composites: Vec<OrientedCompositeBody3D>,
    ground: StaticObb3D,
    joints: Vec<OrientedJoint3D>,
    tests: Vec<TestJoint>,
}

fn random_hinge(
    rng: &mut Rng,
    a: TestEndpoint,
    b: TestEndpoint,
    frame_a: [f64; 4],
    frame_b: [f64; 4],
    allow_limits: bool,
) -> (OrientedJoint3D, TestJoint) {
    let world_axis = rand_unit(rng);
    let axis_a = quat_rotate(quat_conjugate(frame_a), world_axis);
    let axis_b = quat_rotate(quat_conjugate(frame_b), world_axis);
    let reference = raw_hinge_angle(frame_a, axis_a, frame_b, axis_b);
    // Limits are measured relative to `reference` (which is the raw hinge
    // angle at the authoring pose), so the pose starts at angle zero inside
    // `[-width, width]`.
    let limits = if allow_limits && rng.chance(0.6) {
        let width = rng.range(0.25, 0.55);
        Some((-width, width))
    } else {
        None
    };
    let mut hinge = HingeJoint3D::new(a.to_endpoint(), b.to_endpoint(), axis_a, axis_b)
        .with_reference_angle(reference);
    if let Some((min, max)) = limits {
        hinge = hinge.with_limits(min, max);
    }
    if rng.chance(0.35) {
        hinge = hinge.with_motor(rng.range(-2.0, 2.0), rng.range(0.5, 8.0));
    }
    let test = TestJoint::Hinge {
        a,
        b,
        axis_a,
        axis_b,
        limits,
        reference,
    };
    (OrientedJoint3D::from(hinge), test)
}

#[derive(Clone, Copy)]
enum RandomBodyShape {
    Obb {
        half_extents: [f64; 3],
        mass: f64,
    },
    Capsule {
        half_segment: f64,
        radius: f64,
        mass: f64,
    },
    Sphere {
        radius: f64,
        mass: f64,
    },
    Composite,
}

impl RandomBodyShape {
    fn random(kind: usize, rng: &mut Rng) -> Self {
        match kind {
            0 => Self::Obb {
                half_extents: [
                    rng.range(0.2, 0.45),
                    rng.range(0.2, 0.45),
                    rng.range(0.2, 0.45),
                ],
                mass: rng.range(0.6, 2.0),
            },
            1 => Self::Capsule {
                half_segment: rng.range(0.2, 0.45),
                radius: rng.range(0.15, 0.25),
                mass: rng.range(0.6, 2.0),
            },
            2 => Self::Sphere {
                radius: rng.range(0.15, 0.3),
                mass: rng.range(0.6, 2.0),
            },
            _ => Self::Composite,
        }
    }

    /// Conservative distance from the authored body centre to any body point.
    fn bounding_radius(self) -> f64 {
        match self {
            Self::Obb { half_extents, .. } => norm3(half_extents),
            Self::Capsule {
                half_segment,
                radius,
                ..
            } => half_segment + radius,
            Self::Sphere { radius, .. } => radius,
            Self::Composite => 2.0,
        }
    }
}

fn build_random_scene(rng: &mut Rng) -> RandomScene {
    let kind1 = rng.index(4);
    let kind2 = rng.index(4);
    let shape1 = RandomBodyShape::random(kind1, rng);
    let shape2 = RandomBodyShape::random(kind2, rng);
    let orientation1 = rand_quat(rng);
    let orientation2 = quat_mul(
        orientation1,
        quat_axis(rand_unit(rng), rng.range(-0.15, 0.15)),
    );
    let center1 = [
        rng.range(-1.0, 1.0),
        rng.range(3.4, 4.0),
        rng.range(-1.0, 1.0),
    ];
    // Place the two bodies on opposite sides of their shared anchor along a
    // mostly horizontal direction, each anchor on the body's bounding sphere,
    // so the connected bodies start tangent rather than interpenetrating.
    let raw_direction = rand_unit(rng);
    let direction = {
        let flattened = [raw_direction[0], raw_direction[1] * 0.35, raw_direction[2]];
        let length = norm3(flattened);
        if length > 0.2 {
            scale3(flattened, length.recip())
        } else {
            [1.0, 0.0, 0.0]
        }
    };
    let radius1 = shape1.bounding_radius();
    let radius2 = shape2.bounding_radius();
    let local1 = quat_rotate(quat_conjugate(orientation1), scale3(direction, radius1));
    let local2 = quat_rotate(quat_conjugate(orientation2), scale3(direction, -radius2));
    let center2 = add3(center1, scale3(direction, radius1 + radius2));
    let velocity1 = rng.vec(-0.4, 0.4);
    let angular1 = rng.vec(-0.8, 0.8);
    let velocity2 = rng.vec(-0.4, 0.4);
    let angular2 = rng.vec(-0.8, 0.8);
    let specs = [
        (shape1, center1, orientation1, velocity1, angular1),
        (shape2, center2, orientation2, velocity2, angular2),
    ];
    let mut obbs: Vec<ObbBody3D> = Vec::new();
    let mut capsules: Vec<OrientedCapsuleBody3D> = Vec::new();
    let mut spheres: Vec<SphereBody3D> = Vec::new();
    let mut composites: Vec<OrientedCompositeBody3D> = Vec::new();
    let mut refs = [BodyRef::Obb(0); 2];
    for (slot, (shape, center, orientation, velocity, angular_velocity)) in
        specs.into_iter().enumerate()
    {
        let body_ref = match shape {
            RandomBodyShape::Obb { half_extents, mass } => {
                let mut body =
                    ObbBody3D::new_oriented(center, half_extents, orientation, mass, 0.0, 0.5)
                        .expect("obb");
                body.velocity = velocity;
                body.angular_velocity = angular_velocity;
                let index = obbs.len();
                obbs.push(body);
                BodyRef::Obb(index)
            }
            RandomBodyShape::Capsule {
                half_segment,
                radius,
                mass,
            } => {
                let mut body = OrientedCapsuleBody3D::new_with_orientation(
                    center,
                    orientation,
                    half_segment,
                    radius,
                    mass,
                    0.0,
                    0.5,
                )
                .expect("capsule");
                body.velocity = velocity;
                body.angular_velocity = angular_velocity;
                let index = capsules.len();
                capsules.push(body);
                BodyRef::Capsule(index)
            }
            RandomBodyShape::Sphere { radius, mass } => {
                let mut body = SphereBody3D::new(center, radius, mass, 0.0, 0.5).expect("sphere");
                body.orientation = orientation;
                body.velocity = velocity;
                body.angular_velocity = angular_velocity;
                let index = spheres.len();
                spheres.push(body);
                BodyRef::Sphere(index)
            }
            RandomBodyShape::Composite => {
                let mut body = make_composite(center, orientation);
                body.velocity = velocity;
                body.angular_velocity = angular_velocity;
                let index = composites.len();
                composites.push(body);
                BodyRef::Composite(index)
            }
        };
        refs[slot] = body_ref;
    }

    let ep1 = TestEndpoint::Body {
        body: refs[0],
        local_anchor: local1,
    };
    let ep2 = TestEndpoint::Body {
        body: refs[1],
        local_anchor: local2,
    };
    let mut joints = Vec::new();
    let mut tests = Vec::new();

    // Joint 1: body1-body2, either a rigid weld or a hinge.
    if rng.chance(0.5) {
        joints.push(OrientedJoint3D::from(FixedJoint3D::locked(
            ep1.to_endpoint(),
            ep2.to_endpoint(),
        )));
        tests.push(TestJoint::Fixed {
            a: ep1,
            b: ep2,
            lock: true,
        });
    } else {
        let (joint, test) = random_hinge(rng, ep1, ep2, orientation1, orientation2, true);
        joints.push(joint);
        tests.push(test);
    }

    // Joint 2: body1-world, one of five anchor/constraint kinds.
    let local_world = rng.vec(-0.35, 0.35);
    let body_anchor_world = body_anchor(center1, orientation1, local_world);
    let ep_world = TestEndpoint::Body {
        body: refs[0],
        local_anchor: local_world,
    };
    let variant = rng.index(5);
    match variant {
        0 => {
            let fixed = TestEndpoint::World {
                anchor: body_anchor_world,
            };
            joints.push(OrientedJoint3D::from(FixedJoint3D::point(
                ep_world.to_endpoint(),
                fixed.to_endpoint(),
            )));
            tests.push(TestJoint::Fixed {
                a: ep_world,
                b: fixed,
                lock: false,
            });
        }
        1 => {
            let fixed = TestEndpoint::World {
                anchor: body_anchor_world,
            };
            joints.push(OrientedJoint3D::from(FixedJoint3D::locked(
                ep_world.to_endpoint(),
                fixed.to_endpoint(),
            )));
            tests.push(TestJoint::Fixed {
                a: ep_world,
                b: fixed,
                lock: true,
            });
        }
        2 => {
            let fixed = TestEndpoint::World {
                anchor: body_anchor_world,
            };
            let (joint, test) =
                random_hinge(rng, fixed, ep_world, quat_identity(), orientation1, true);
            joints.push(joint);
            tests.push(test);
        }
        3 => {
            let direction = rand_unit(rng);
            let rest = rng.range(0.4, 1.5);
            let fixed = TestEndpoint::World {
                anchor: add3(body_anchor_world, scale3(direction, rest)),
            };
            joints.push(OrientedJoint3D::from(DistanceJoint3D::rigid(
                ep_world.to_endpoint(),
                fixed.to_endpoint(),
                rest,
            )));
            tests.push(TestJoint::RigidDistance {
                a: ep_world,
                b: fixed,
                rest,
            });
        }
        _ => {
            let direction = rand_unit(rng);
            let rest = rng.range(0.4, 1.5);
            let fixed = TestEndpoint::World {
                anchor: add3(body_anchor_world, scale3(direction, rest)),
            };
            let mut spring = DistanceJoint3D::spring(
                ep_world.to_endpoint(),
                fixed.to_endpoint(),
                rest * rng.range(0.6, 1.4),
                rng.range(20.0, 80.0),
                rng.range(1.0, 6.0),
            );
            if rng.chance(0.4) {
                spring = spring.with_max_force(rng.range(20.0, 200.0));
            }
            joints.push(OrientedJoint3D::from(spring));
            tests.push(TestJoint::Spring {
                a: ep_world,
                b: fixed,
            });
        }
    }

    let ground = StaticObb3D::new([0.0, -0.5, 0.0], [10.0, 0.5, 10.0], 0.0, 0.6).expect("ground");
    RandomScene {
        obbs,
        capsules,
        spheres,
        composites,
        ground,
        joints,
        tests,
    }
}

#[derive(Default, Debug)]
struct Residuals {
    fixed_anchor: f64,
    fixed_orientation: f64,
    hinge_anchor: f64,
    hinge_axis: f64,
    hinge_limit_violation: f64,
    rigid_distance: f64,
}

#[test]
fn randomized_joint_scenes_keep_residuals_and_state_bounded() {
    let mut rng = Rng::new(0x5EED_1234_ABCD_9876);
    let dt = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let mut residuals = Residuals::default();
    let mut max_speed = 0.0_f64;
    let scene_count = 24;
    for scene_index in 0..scene_count {
        let mut scene = build_random_scene(&mut rng);
        let statics = JointStatics3D {
            obbs: std::slice::from_ref(&scene.ground),
            ..Default::default()
        };
        for step in 0..150 {
            step_oriented_bodies_with_joints_3d(
                &mut JointBodies3D {
                    composites: &mut scene.composites,
                    obbs: &mut scene.obbs,
                    capsules: &mut scene.capsules,
                    spheres: &mut scene.spheres,
                },
                &statics,
                &scene.joints,
                gravity,
                dt,
                20,
            )
            .unwrap_or_else(|error| panic!("scene {scene_index} step {step} failed: {error:?}"));
            // State validity and boundedness (no NaN, no explosion).
            for (index, body) in scene.obbs.iter().enumerate() {
                assert!(
                    body.valid() && norm3(body.center) < 50.0,
                    "scene {scene_index} step {step}: invalid/exploded obb {index}: {:?}",
                    body.center
                );
                assert!(
                    norm3(body.velocity) < 120.0 && norm3(body.angular_velocity) < 120.0,
                    "scene {scene_index} step {step}: obb {index} exploded: v={:?} w={:?}",
                    body.velocity,
                    body.angular_velocity
                );
                max_speed = max_speed.max(norm3(body.velocity));
            }
            for (index, body) in scene.capsules.iter().enumerate() {
                assert!(
                    body.valid() && norm3(body.center) < 50.0,
                    "scene {scene_index} step {step}: invalid/exploded capsule {index}: {:?}",
                    body.center
                );
                assert!(
                    norm3(body.velocity) < 120.0 && norm3(body.angular_velocity) < 120.0,
                    "scene {scene_index} step {step}: capsule {index} exploded: v={:?} w={:?}",
                    body.velocity,
                    body.angular_velocity
                );
                max_speed = max_speed.max(norm3(body.velocity));
            }
            for (index, body) in scene.spheres.iter().enumerate() {
                assert!(
                    body.valid() && norm3(body.center) < 50.0,
                    "scene {scene_index} step {step}: invalid/exploded sphere {index}: {:?}",
                    body.center
                );
                assert!(
                    norm3(body.velocity) < 120.0 && norm3(body.angular_velocity) < 120.0,
                    "scene {scene_index} step {step}: sphere {index} exploded: v={:?} w={:?}",
                    body.velocity,
                    body.angular_velocity
                );
                max_speed = max_speed.max(norm3(body.velocity));
            }
            for (index, body) in scene.composites.iter().enumerate() {
                assert!(
                    body.valid() && norm3(body.center) < 50.0,
                    "scene {scene_index} step {step}: invalid/exploded composite {index}: {:?}",
                    body.center
                );
                assert!(
                    norm3(body.velocity) < 120.0 && norm3(body.angular_velocity) < 120.0,
                    "scene {scene_index} step {step}: composite {index} exploded: v={:?} w={:?}",
                    body.velocity,
                    body.angular_velocity
                );
                max_speed = max_speed.max(norm3(body.velocity));
            }
            // Constraint residuals after every step.
            for (joint_index, joint) in scene.tests.iter().enumerate() {
                let slices = (
                    scene.obbs.as_slice(),
                    scene.capsules.as_slice(),
                    scene.spheres.as_slice(),
                    scene.composites.as_slice(),
                );
                let pose =
                    |endpoint: TestEndpoint| endpoint.pose(slices.0, slices.1, slices.2, slices.3);
                match *joint {
                    TestJoint::Fixed { a, b, lock } => {
                        let (anchor_a, frame_a) = pose(a);
                        let (anchor_b, frame_b) = pose(b);
                        let anchor_error = dist3(anchor_a, anchor_b);
                        residuals.fixed_anchor = residuals.fixed_anchor.max(anchor_error);
                        assert!(
                            anchor_error < 1e-3,
                            "scene {scene_index} step {step} joint {joint_index}: fixed anchor error {anchor_error}"
                        );
                        if lock {
                            let orientation_error = quat_angle(frame_a, frame_b);
                            residuals.fixed_orientation =
                                residuals.fixed_orientation.max(orientation_error);
                            assert!(
                                orientation_error < 1e-3,
                                "scene {scene_index} step {step} joint {joint_index}: fixed orientation error {orientation_error}"
                            );
                        }
                    }
                    TestJoint::Hinge {
                        a,
                        b,
                        axis_a,
                        axis_b,
                        limits,
                        reference,
                    } => {
                        let (anchor_a, frame_a) = pose(a);
                        let (anchor_b, frame_b) = pose(b);
                        let anchor_error = dist3(anchor_a, anchor_b);
                        residuals.hinge_anchor = residuals.hinge_anchor.max(anchor_error);
                        assert!(
                            anchor_error < 1e-3,
                            "scene {scene_index} step {step} joint {joint_index}: hinge anchor error {anchor_error}"
                        );
                        let world_axis_a = a.axis(axis_a, slices.0, slices.1, slices.2, slices.3);
                        let world_axis_b = b.axis(axis_b, slices.0, slices.1, slices.2, slices.3);
                        let axis_error = norm3(cross3(
                            scale3(world_axis_a, norm3(world_axis_a).recip()),
                            scale3(world_axis_b, norm3(world_axis_b).recip()),
                        ));
                        residuals.hinge_axis = residuals.hinge_axis.max(axis_error);
                        assert!(
                            axis_error < 1e-3,
                            "scene {scene_index} step {step} joint {joint_index}: hinge axis error {axis_error}"
                        );
                        if let Some((min, max)) = limits {
                            let raw = raw_hinge_angle(frame_a, axis_a, frame_b, axis_b);
                            let angle = wrap_pi(raw - reference);
                            let violation = (min - angle).max(angle - max).max(0.0);
                            residuals.hinge_limit_violation =
                                residuals.hinge_limit_violation.max(violation);
                            assert!(
                                violation < 1e-3,
                                "scene {scene_index} step {step} joint {joint_index}: hinge limit violation {violation} (angle {angle}, limits [{min}, {max}])"
                            );
                        }
                    }
                    TestJoint::RigidDistance { a, b, rest } => {
                        let (anchor_a, _) = pose(a);
                        let (anchor_b, _) = pose(b);
                        let error = (dist3(anchor_a, anchor_b) - rest).abs();
                        residuals.rigid_distance = residuals.rigid_distance.max(error);
                        assert!(
                            error < 1e-3,
                            "scene {scene_index} step {step} joint {joint_index}: distance error {error} (rest {rest})"
                        );
                    }
                    TestJoint::Spring { a, b } => {
                        let (anchor_a, _) = pose(a);
                        let (anchor_b, _) = pose(b);
                        let distance = dist3(anchor_a, anchor_b);
                        assert!(
                            distance.is_finite() && distance < 40.0,
                            "scene {scene_index} step {step} joint {joint_index}: spring anchors diverged: {distance}"
                        );
                    }
                }
            }
        }
    }
    // Aggregate bounds across all random scenes, steps and joints.
    eprintln!("randomized joint residuals: {residuals:?}");
    assert!(
        residuals.fixed_anchor < 1e-3
            && residuals.fixed_orientation < 1e-3
            && residuals.hinge_anchor < 1e-3
            && residuals.hinge_axis < 1e-3
            && residuals.hinge_limit_violation < 1e-3
            && residuals.rigid_distance < 1e-3,
        "aggregate residual bound exceeded: {residuals:?}"
    );
    assert!(
        max_speed > 1.0,
        "randomized scenes should exercise motion: max_speed={max_speed}"
    );
}

// ---------------------------------------------------------------------------
// Acceleration-driven CCD regressions (gravity, spring, angular acceleration)
// ---------------------------------------------------------------------------

fn thin_wall_statics(wall: &StaticObb3D) -> JointStatics3D<'_> {
    JointStatics3D {
        obbs: std::slice::from_ref(wall),
        ..Default::default()
    }
}

#[test]
fn ccd_stops_resting_body_accelerated_by_gravity_at_thin_wall() {
    // Verifier repro: a body starting at rest must not tunnel a 2 mm wall just
    // because its pre-step velocity was zero; the in-tick gravity acceleration
    // has to be part of the CCD movement bound.
    let wall = StaticObb3D::new([0.0, 0.0, 0.0], [0.001, 5.0, 5.0], 0.0, 0.0).expect("wall");
    let statics = thin_wall_statics(&wall);
    let dt = 1.0 / 60.0;
    let mut body = ObbBody3D::new([-0.012, 0.0, 0.0], [0.01; 3], 1.0, 0.0, 0.0).expect("body");
    step_oriented_bodies_with_joints_3d_ccd(
        &mut JointBodies3D {
            obbs: std::slice::from_mut(&mut body),
            ..Default::default()
        },
        &statics,
        &[],
        [60.0, 0.0, 0.0],
        dt,
        8,
    )
    .expect("gravity-driven ccd");
    assert_finite_obb(&body, "gravity-driven ccd");
    close(
        body.center[0],
        -0.011,
        1e-3,
        "gravity-driven ccd stop position",
    );
    assert!(
        body.center[0] < -0.005,
        "gravity-driven body tunneled the thin wall: {:?}",
        body.center
    );
    assert!(
        body.velocity[0].abs() < 1e-2,
        "gravity-driven body should stop at the wall: {:?}",
        body.velocity
    );
    // The same terminal speed supplied as an initial velocity stops at the same
    // face, confirming the acceleration-aware path matches the pre-velocity path.
    let mut reference = ObbBody3D::new([-0.012, 0.0, 0.0], [0.01; 3], 1.0, 0.0, 0.0).expect("body");
    reference.velocity = [1.0, 0.0, 0.0];
    step_oriented_bodies_with_joints_3d_ccd(
        &mut JointBodies3D {
            obbs: std::slice::from_mut(&mut reference),
            ..Default::default()
        },
        &statics,
        &[],
        [0.0; 3],
        dt,
        8,
    )
    .expect("initial-velocity ccd");
    close(
        reference.center[0],
        -0.011,
        1e-3,
        "initial-velocity ccd stop position",
    );
    close(
        body.center[0],
        reference.center[0],
        1e-3,
        "gravity-driven and initial-velocity stops agree",
    );
    // Excessive gravity acceleration needs more than the substep budget and is
    // rejected atomically before publishing anything.
    let mut excessive = ObbBody3D::new([-0.012, 0.0, 0.0], [0.01; 3], 1.0, 0.0, 0.0).expect("body");
    let snapshot = excessive;
    let error = step_oriented_bodies_with_joints_3d_ccd(
        &mut JointBodies3D {
            obbs: std::slice::from_mut(&mut excessive),
            ..Default::default()
        },
        &statics,
        &[],
        [1.0e6, 0.0, 0.0],
        dt,
        8,
    )
    .expect_err("excessive gravity acceleration should hit the CCD budget");
    assert_eq!(error, OrientedJoints3dError::Capacity);
    assert_eq!(
        format!("{excessive:?}"),
        format!("{snapshot:?}"),
        "capacity error mutated the body"
    );
}

#[test]
fn ccd_stops_resting_body_accelerated_by_spring_at_thin_wall() {
    // Verifier repro: a distance spring anchored at [1, 0, 0] with stiffness
    // 200 and rest length 0 pulls a body from rest toward the wall. The spring
    // impulse for the substep must be included in the movement bound.
    let wall = StaticObb3D::new([0.0, 0.0, 0.0], [0.001, 5.0, 5.0], 0.0, 0.0).expect("wall");
    let statics = thin_wall_statics(&wall);
    let dt = 1.0 / 60.0;
    let spring = OrientedJoint3D::from(DistanceJoint3D::spring(
        JointEndpoint::world([1.0, 0.0, 0.0]),
        JointEndpoint::on_obb(0, [0.0; 3]),
        0.0,
        200.0,
        0.0,
    ));
    // Without an obstacle the spring accelerates the body across x = 0.
    let mut free = ObbBody3D::new([-0.03, 0.0, 0.0], [0.01; 3], 1.0, 0.0, 0.0).expect("body");
    step_oriented_bodies_with_joints_3d_ccd(
        &mut JointBodies3D {
            obbs: std::slice::from_mut(&mut free),
            ..Default::default()
        },
        &JointStatics3D::default(),
        &[spring],
        [0.0; 3],
        dt,
        8,
    )
    .expect("free spring ccd");
    assert_finite_obb(&free, "free spring");
    assert!(
        free.center[0] > -0.01 && free.velocity[0] > 1.0,
        "spring should accelerate the free body across the wall plane: c={:?} v={:?}",
        free.center,
        free.velocity
    );
    // With the thin wall the body stops on its near face.
    let mut walled = ObbBody3D::new([-0.03, 0.0, 0.0], [0.01; 3], 1.0, 0.0, 0.0).expect("body");
    step_oriented_bodies_with_joints_3d_ccd(
        &mut JointBodies3D {
            obbs: std::slice::from_mut(&mut walled),
            ..Default::default()
        },
        &statics,
        &[spring],
        [0.0; 3],
        dt,
        8,
    )
    .expect("spring ccd");
    assert_finite_obb(&walled, "spring walled");
    close(
        walled.center[0],
        -0.011,
        2e-3,
        "spring-driven ccd stop position",
    );
    assert!(
        walled.center[0] < -0.005,
        "spring-driven body tunneled the thin wall: {:?}",
        walled.center
    );
    assert!(
        walled.velocity[0].abs() < 1e-1,
        "spring-driven body should stop at the wall: {:?}",
        walled.velocity
    );
    // A very stiff spring needs more than the substep budget and is rejected
    // atomically before publishing anything.
    let stiff = OrientedJoint3D::from(DistanceJoint3D::spring(
        JointEndpoint::world([1.0, 0.0, 0.0]),
        JointEndpoint::on_obb(0, [0.0; 3]),
        0.0,
        20_000.0,
        0.0,
    ));
    let mut excessive = ObbBody3D::new([-0.03, 0.0, 0.0], [0.01; 3], 1.0, 0.0, 0.0).expect("body");
    let snapshot = excessive;
    let error = step_oriented_bodies_with_joints_3d_ccd(
        &mut JointBodies3D {
            obbs: std::slice::from_mut(&mut excessive),
            ..Default::default()
        },
        &statics,
        &[stiff],
        [0.0; 3],
        dt,
        8,
    )
    .expect_err("excessive spring force should hit the CCD budget");
    assert_eq!(error, OrientedJoints3dError::Capacity);
    assert_eq!(
        format!("{excessive:?}"),
        format!("{snapshot:?}"),
        "capacity error mutated the body"
    );
}

#[test]
fn ccd_counts_acceleration_driven_angular_motion_in_the_substep_budget() {
    // A long thin body at rest with an off-centre spring: the linear impulse is
    // modest, but the torque produces a large angular acceleration. The CCD
    // bound must include rotational rim motion driven by in-tick acceleration.
    let dt = 1.0 / 60.0;
    let rod = ObbBody3D::new([0.0, 0.0, 0.0], [0.5, 0.01, 0.01], 1.0, 0.0, 0.0).expect("rod");
    let strong_spring = OrientedJoint3D::from(DistanceJoint3D::spring(
        JointEndpoint::on_obb(0, [1.0, 0.0, 0.0]),
        JointEndpoint::world([2.0, 1.0, 0.0]),
        0.0,
        5_000.0,
        0.0,
    ));
    let mut excessive = rod;
    let snapshot = excessive;
    let error = step_oriented_bodies_with_joints_3d_ccd(
        &mut JointBodies3D {
            obbs: std::slice::from_mut(&mut excessive),
            ..Default::default()
        },
        &JointStatics3D::default(),
        &[strong_spring],
        [0.0; 3],
        dt,
        8,
    )
    .expect_err("excessive angular acceleration should hit the CCD budget");
    assert_eq!(error, OrientedJoints3dError::Capacity);
    assert_eq!(
        format!("{excessive:?}"),
        format!("{snapshot:?}"),
        "capacity error mutated the body"
    );

    // A moderate off-centre spring stays within budget and rotates the body.
    let moderate_spring = OrientedJoint3D::from(DistanceJoint3D::spring(
        JointEndpoint::on_obb(0, [1.0, 0.0, 0.0]),
        JointEndpoint::world([2.0, 1.0, 0.0]),
        0.0,
        5.0,
        0.0,
    ));
    let mut body = rod;
    step_oriented_bodies_with_joints_3d_ccd(
        &mut JointBodies3D {
            obbs: std::slice::from_mut(&mut body),
            ..Default::default()
        },
        &JointStatics3D::default(),
        &[moderate_spring],
        [0.0; 3],
        dt,
        8,
    )
    .expect("moderate off-centre spring ccd");
    assert_finite_obb(&body, "moderate angular spring");
    assert!(
        norm3(body.angular_velocity) > 1e-2,
        "off-centre spring should produce angular velocity: {:?}",
        body.angular_velocity
    );
    assert!(
        quat_angle(body.orientation, quat_identity()) > 1e-3,
        "off-centre spring should rotate the rod"
    );
}
