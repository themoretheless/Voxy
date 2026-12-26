//! Core tests for moving world anchors (`JointEndpoint::MovingWorld`):
//! validation, velocity/angular inheritance through weld, hinge, motor and
//! spring constraints, anchor tracking, frame rotation and CCD anchor hints.
use super::*;
use crate::oriented_3d::{ObbBody3D, StaticObb3D, quat_from_axis_angle, quat_rotate};
use crate::oriented_joints_3d::world::World;

fn close(actual: f64, expected: f64, tolerance: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{what}: actual={actual} expected={expected}"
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

fn anchor_world(center: [f64; 3], orientation: [f64; 4], local: [f64; 3]) -> [f64; 3] {
    let rotated = quat_rotate(orientation, local);
    std::array::from_fn(|axis| center[axis] + rotated[axis])
}

fn box_body(center: [f64; 3], half: [f64; 3], orientation: [f64; 4]) -> ObbBody3D {
    ObbBody3D::new_oriented(center, half, orientation, 1.0, 0.0, 0.6).expect("box body")
}

fn step(
    boxes: &mut [ObbBody3D],
    statics: &JointStatics3D<'_>,
    joints: &[OrientedJoint3D],
    gravity: [f64; 3],
    dt: f64,
) {
    let mut bodies = JointBodies3D {
        obbs: boxes,
        ..Default::default()
    };
    step_oriented_bodies_with_joints_3d_ccd(&mut bodies, statics, joints, gravity, dt, 12)
        .expect("step");
}

fn quat_angle(a: [f64; 4], b: [f64; 4]) -> f64 {
    let dot = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]).abs();
    (2.0 * dot.clamp(-1.0, 1.0).acos()).min(std::f64::consts::PI)
}

#[test]
fn moving_world_endpoint_constructors_accessors_and_validation() {
    let identity = [0.0, 0.0, 0.0, 1.0];
    let endpoint = JointEndpoint::moving_world([1.0, 2.0, 3.0], [0.5, 0.0, 0.0]);
    assert_eq!(endpoint.anchor(), [1.0, 2.0, 3.0]);
    assert_eq!(endpoint.frame(), identity);
    assert_eq!(endpoint.anchor_velocity(), [0.5, 0.0, 0.0]);
    assert_eq!(endpoint.frame_angular_velocity(), [0.0; 3]);
    assert!(endpoint.valid());
    assert_eq!(
        endpoint,
        JointEndpoint::moving_world([1.0, 2.0, 3.0], [0.5, 0.0, 0.0])
    );
    // Fixed endpoints report zero velocities.
    let fixed = JointEndpoint::world_with_frame([1.0, 2.0, 3.0], identity);
    assert_eq!(fixed.anchor_velocity(), [0.0; 3]);
    assert_eq!(fixed.frame_angular_velocity(), [0.0; 3]);
    // Frames can be replaced on a moving endpoint without losing its motion.
    let frame = [0.0, 0.0, 0.3826834323650898, 0.9238795325112867];
    let rotated = endpoint.with_frame(frame);
    assert_eq!(rotated.frame(), frame);
    assert_eq!(rotated.anchor_velocity(), [0.5, 0.0, 0.0]);
    assert_eq!(rotated.frame_angular_velocity(), [0.0; 3]);
    let spinning = JointEndpoint::moving_world_with_frame(
        [0.0, 0.0, 0.0],
        frame,
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 2.0],
    );
    assert!(spinning.valid());
    assert_eq!(spinning.anchor_velocity(), [0.0, 1.0, 0.0]);
    assert_eq!(spinning.frame_angular_velocity(), [0.0, 0.0, 2.0]);
    // Non-finite velocities or frames are invalid; both non-dynamic endpoints
    // are unusable.
    for bad in [
        JointEndpoint::moving_world([0.0; 3], [f64::NAN, 0.0, 0.0]),
        JointEndpoint::moving_world_with_frame(
            [0.0; 3],
            identity,
            [0.0; 3],
            [0.0, f64::INFINITY, 0.0],
        ),
        JointEndpoint::moving_world_with_frame([0.0; 3], [0.0; 4], [0.0; 3], [0.0; 3]),
    ] {
        assert!(!bad.valid(), "invalid moving endpoint accepted: {bad:?}");
    }
    let owner = JointEndpoint::on_obb(0, [0.0, 1.0, 0.0]);
    assert!(FixedJoint3D::locked(owner, endpoint).valid());
    assert!(DistanceJoint3D::spring(owner, endpoint, 1.0, 10.0, 1.0).valid());
    assert!(
        !FixedJoint3D::locked(endpoint, endpoint).valid(),
        "two moving world endpoints have no dynamic side"
    );
}

#[test]
fn moving_world_weld_inherits_translation_and_tracks_anchor() {
    let dt = 1.0 / 60.0;
    let mut boxes = [box_body([0.0, 2.0, 0.0], [0.5; 3], [0.0, 0.0, 0.0, 1.0])];
    let statics = JointStatics3D::default();
    let velocity = [0.8, 0.0, 0.0];
    let mut last_anchor = [0.0; 3];
    for tick in 0..60 {
        last_anchor = [0.8 * (tick + 1) as f64 * dt, 3.0, 0.0];
        let target = JointEndpoint::moving_world(last_anchor, velocity);
        let joints = [OrientedJoint3D::from(FixedJoint3D::locked(
            JointEndpoint::on_obb(0, [0.0, 1.0, 0.0]),
            target,
        ))];
        step(&mut boxes, &statics, &joints, [0.0, -9.81, 0.0], dt);
    }
    let body = &boxes[0];
    vec_close(
        body.center,
        [0.8, 2.0, 0.0],
        0.02,
        "welded center tracks moving anchor",
    );
    vec_close(
        body.velocity,
        velocity,
        0.05,
        "welded body inherits anchor velocity",
    );
    assert!(quat_angle(body.orientation, [0.0, 0.0, 0.0, 1.0]) < 0.02);
    let anchor = anchor_world(body.center, body.orientation, [0.0, 1.0, 0.0]);
    vec_close(anchor, last_anchor, 0.02, "welded anchor coincidence");
}

#[test]
fn moving_world_weld_inherits_frame_rotation_and_orbits_anchor() {
    let dt = 1.0 / 60.0;
    let omega = 1.5;
    let mut boxes = [box_body([-1.0, 0.0, 0.0], [0.5; 3], [0.0, 0.0, 0.0, 1.0])];
    let statics = JointStatics3D::default();
    let mut last_frame = [0.0, 0.0, 0.0, 1.0];
    for tick in 0..90 {
        let theta = omega * (tick + 1) as f64 * dt;
        last_frame = quat_from_axis_angle([0.0, 0.0, 1.0], theta).expect("unit");
        let target = JointEndpoint::moving_world_with_frame(
            [0.0; 3],
            last_frame,
            [0.0; 3],
            [0.0, 0.0, omega],
        );
        // Body-local anchor [1,0,0] coincides with the world anchor at origin
        // when the body frame matches the target frame.
        let joints = [OrientedJoint3D::from(FixedJoint3D::locked(
            JointEndpoint::on_obb(0, [1.0, 0.0, 0.0]),
            target,
        ))];
        step(&mut boxes, &statics, &joints, [0.0; 3], dt);
    }
    let body = &boxes[0];
    let theta = omega * 90.0 * dt;
    let expected_center = [-theta.cos(), -theta.sin(), 0.0];
    vec_close(body.center, expected_center, 0.03, "orbiting center");
    assert!(
        quat_angle(body.orientation, last_frame) < 0.03,
        "body orientation inherits target frame: {:?} vs {last_frame:?}",
        body.orientation
    );
    vec_close(
        body.angular_velocity,
        [0.0, 0.0, omega],
        0.08,
        "inherited frame angular velocity",
    );
    // v = omega x r for omega = [0,0,omega].
    let expected_velocity = [-omega * expected_center[1], omega * expected_center[0], 0.0];
    vec_close(
        body.velocity,
        expected_velocity,
        0.1,
        "orbiting point velocity",
    );
    let anchor = anchor_world(body.center, body.orientation, [1.0, 0.0, 0.0]);
    vec_close(anchor, [0.0; 3], 0.03, "orbiting anchor coincidence");
}

#[test]
fn moving_world_hinge_tracks_translating_anchor_and_inherits_velocity() {
    let dt = 1.0 / 60.0;
    let run = || {
        let mut boxes = [box_body([0.0, 1.0, 0.0], [0.5; 3], [0.0, 0.0, 0.0, 1.0])];
        let statics = JointStatics3D::default();
        let mut last_anchor = [0.0; 3];
        for tick in 0..90 {
            last_anchor = [0.5 * (tick + 1) as f64 * dt, 1.5, 0.0];
            let target = JointEndpoint::moving_world(last_anchor, [0.5, 0.0, 0.0]);
            let hinge = HingeJoint3D::new(
                target,
                JointEndpoint::on_obb(0, [0.0, 0.5, 0.0]),
                [0.0, 0.0, 1.0],
                [0.0, 0.0, 1.0],
            );
            step(
                &mut boxes,
                &statics,
                &[OrientedJoint3D::from(hinge)],
                [0.0, -9.81, 0.0],
                dt,
            );
        }
        (boxes[0], last_anchor)
    };
    let (body, last_anchor) = run();
    let anchor = anchor_world(body.center, body.orientation, [0.0, 0.5, 0.0]);
    vec_close(
        anchor,
        last_anchor,
        0.06,
        "hinge pivot tracks moving anchor",
    );
    assert!(
        body.velocity[0] > 0.2,
        "hinged body should inherit the moving pivot velocity: {:?}",
        body.velocity
    );
    assert!(
        body.center[0] > 0.2 && body.center[0] < 1.2,
        "hinged body follows the moved pivot: {:?}",
        body.center
    );
    assert!(body.center.iter().all(|value| value.is_finite()));
    // Determinism: an identical run produces identical state.
    let (again, _) = run();
    assert_eq!(body.center, again.center);
    assert_eq!(body.orientation, again.orientation);
    assert_eq!(body.velocity, again.velocity);
    assert_eq!(body.angular_velocity, again.angular_velocity);
}

#[test]
fn moving_world_hinge_motor_inherits_target_frame_angular_velocity() {
    let dt = 1.0 / 60.0;
    let omega = 1.2;
    let mut boxes = [box_body([1.0, 0.0, 0.0], [0.5; 3], [0.0, 0.0, 0.0, 1.0])];
    let statics = JointStatics3D::default();
    let mut last_frame = [0.0, 0.0, 0.0, 1.0];
    for tick in 0..120 {
        let theta = omega * (tick + 1) as f64 * dt;
        last_frame = quat_from_axis_angle([0.0, 0.0, 1.0], theta).expect("unit");
        let target = JointEndpoint::moving_world_with_frame(
            [0.0; 3],
            last_frame,
            [0.0; 3],
            [0.0, 0.0, omega],
        );
        // Hinge owner anchor at origin ([−1,0,0] arm); motor target velocity 0
        // means owner angular velocity relative to the rotating target frame is
        // zero, so the owner rotates with the target frame (omega).
        let hinge = HingeJoint3D::new(
            target,
            JointEndpoint::on_obb(0, [-1.0, 0.0, 0.0]),
            [0.0, 0.0, 1.0],
            [0.0, 0.0, 1.0],
        )
        .with_motor(0.0, 100.0);
        step(
            &mut boxes,
            &statics,
            &[OrientedJoint3D::from(hinge)],
            [0.0; 3],
            dt,
        );
    }
    let body = &boxes[0];
    let theta = omega * 120.0 * dt;
    let expected_center = [theta.cos(), theta.sin(), 0.0];
    vec_close(
        body.center,
        expected_center,
        0.05,
        "motor hinge center orbit",
    );
    vec_close(
        body.angular_velocity,
        [0.0, 0.0, omega],
        0.1,
        "motor relative to rotating frame",
    );
    assert!(
        quat_angle(body.orientation, last_frame) < 0.08,
        "motor hinge orientation follows rotating target: {:?} vs {last_frame:?}",
        body.orientation
    );
    let anchor = anchor_world(body.center, body.orientation, [-1.0, 0.0, 0.0]);
    vec_close(anchor, [0.0; 3], 0.05, "motor hinge anchor coincidence");
}

#[test]
fn moving_world_spring_drags_body_and_damps_relative_velocity() {
    let dt = 1.0 / 60.0;
    let mut boxes = [box_body([0.0, 1.0, 0.0], [0.5; 3], [0.0, 0.0, 0.0, 1.0])];
    let statics = JointStatics3D::default();
    let mut last_anchor = [0.0; 3];
    for tick in 0..180 {
        last_anchor = [0.6 * (tick + 1) as f64 * dt, 1.0, 0.0];
        let target = JointEndpoint::moving_world(last_anchor, [0.6, 0.0, 0.0]);
        let spring =
            DistanceJoint3D::spring(JointEndpoint::on_obb(0, [0.0; 3]), target, 1.0, 40.0, 4.0);
        step(
            &mut boxes,
            &statics,
            &[OrientedJoint3D::from(spring)],
            [0.0; 3],
            dt,
        );
    }
    let body = &boxes[0];
    close(
        body.center[0],
        last_anchor[0] - 1.0,
        0.18,
        "spring trails moving anchor",
    );
    close(body.center[1], 1.0, 0.08, "spring keeps aligned axis");
    close(
        body.velocity[0],
        0.6,
        0.12,
        "spring body inherits anchor velocity",
    );
}

#[test]
fn moving_world_fast_anchor_records_ccd_hint_and_tracks_without_tunneling_bounds() {
    let dt = 1.0 / 60.0;
    let speed = 30.0;
    // Fast free-space translation: the anchor speed is recorded as the CCD
    // hint for its jointed body and the body follows without a Capacity error.
    let mut boxes = [box_body([0.0, 1.0, 0.0], [0.5; 3], [0.0, 0.0, 0.0, 1.0])];
    let statics = JointStatics3D::default();
    let anchor0 = [0.0, 1.0, 0.0];
    let fast = JointEndpoint::moving_world(anchor0, [speed, 0.0, 0.0]);
    let joints = [OrientedJoint3D::from(FixedJoint3D::locked(
        JointEndpoint::on_obb(0, [0.0; 3]),
        fast,
    ))];
    {
        let mut bodies = JointBodies3D {
            obbs: &mut boxes,
            ..Default::default()
        };
        let world = World::build(&bodies, &statics, &joints).expect("world");
        assert_eq!(world.anchor_linear_speed[1], speed);
        assert_eq!(world.anchor_angular_speed[1], 0.0);
        let _ = &mut bodies;
    }
    let mut last_anchor = anchor0;
    for tick in 0..6 {
        last_anchor = [speed * (tick + 1) as f64 * dt, 1.0, 0.0];
        let target = JointEndpoint::moving_world(last_anchor, [speed, 0.0, 0.0]);
        let joints = [OrientedJoint3D::from(FixedJoint3D::locked(
            JointEndpoint::on_obb(0, [0.0; 3]),
            target,
        ))];
        step(&mut boxes, &statics, &joints, [0.0; 3], dt);
    }
    vec_close(
        boxes[0].center,
        last_anchor,
        0.05,
        "fast welded body tracks anchor",
    );
    vec_close(
        boxes[0].velocity,
        [speed, 0.0, 0.0],
        0.5,
        "fast welded body inherits speed",
    );

    // A thin static wall stays solid in front of a body pulled by a fast
    // anchor that stops on the near face: the body must stay on the near side.
    // Wall spans x in [-0.1, 0.1]; body half extent 0.5 starts at x = -2.0 and
    // the anchor moves from -2.0 to -0.6 (its final anchor keeps the body's
    // near face at the wall).
    let wall = StaticObb3D::new_oriented(
        [0.0, 1.0, 0.0],
        [0.1, 4.0, 4.0],
        [0.0, 0.0, 0.0, 1.0],
        0.0,
        0.6,
    )
    .expect("wall");
    let wall_statics = JointStatics3D {
        obbs: std::slice::from_ref(&wall),
        ..Default::default()
    };
    let mut boxes = [box_body([-2.0, 1.0, 0.0], [0.5; 3], [0.0, 0.0, 0.0, 1.0])];
    let target = JointEndpoint::moving_world([-0.6, 1.0, 0.0], [70.0, 0.0, 0.0]);
    let joints = [OrientedJoint3D::from(FixedJoint3D::locked(
        JointEndpoint::on_obb(0, [0.0; 3]),
        target,
    ))];
    step(&mut boxes, &wall_statics, &joints, [0.0; 3], dt);
    let body = &boxes[0];
    assert!(body.center.iter().all(|value| value.is_finite()));
    assert!(
        body.center[0] < -0.55,
        "fast anchor pulled the body through the thin wall: {:?}",
        body.center
    );
}
