//! Core tests for jointed-body sleep/wake: rest thresholds, island sleep,
//! no-drift/jitter, commands/impulses, moving anchors, motors, limits,
//! springs, contact wake and deterministic continuation.
use super::*;
use crate::oriented_3d::{ObbBody3D, StaticObb3D, quat_rotate};
use crate::oriented_joints_3d::contacts::collect_contacts;
use crate::oriented_joints_3d::sleep::wake_step;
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

fn box_body(center: [f64; 3], half: [f64; 3]) -> ObbBody3D {
    ObbBody3D::new_oriented(center, half, [0.0, 0.0, 0.0, 1.0], 1.0, 0.0, 0.6).expect("box body")
}

fn anchor_world(center: [f64; 3], orientation: [f64; 4], local: [f64; 3]) -> [f64; 3] {
    let rotated = quat_rotate(orientation, local);
    std::array::from_fn(|axis| center[axis] + rotated[axis])
}

fn step_with(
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

#[test]
fn hinged_pendulum_sleeps_at_rest_wakes_on_impulse_and_does_not_drift() {
    let dt = 1.0 / 60.0;
    let mut boxes = [box_body([0.0, 1.0, 0.0], [0.5; 3])];
    let statics = JointStatics3D::default();
    let hinge = HingeJoint3D::new(
        JointEndpoint::world([0.0, 1.5, 0.0]),
        JointEndpoint::on_obb(0, [0.0, 0.5, 0.0]),
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
    );
    let joints = [OrientedJoint3D::from(hinge)];
    for _ in 0..5 {
        step_with(&mut boxes, &statics, &joints, [0.0, -9.81, 0.0], dt);
    }
    assert!(
        boxes[0].sleeping,
        "hinged body hanging at rest should sleep"
    );
    let resting = boxes[0];
    for _ in 0..30 {
        step_with(&mut boxes, &statics, &joints, [0.0, -9.81, 0.0], dt);
    }
    assert_eq!(
        boxes[0], resting,
        "sleeping jointed body must not drift or jitter"
    );
    assert_eq!(boxes[0].velocity, [0.0; 3]);
    assert_eq!(boxes[0].angular_velocity, [0.0; 3]);
    // A horizontal impulse through the centre wakes the body and gives it
    // angular momentum about the pivot, so it swings as a pendulum.
    boxes[0]
        .apply_impulse_at_point([0.8, 0.0, 0.0], [0.0, 1.0, 0.0])
        .expect("impulse");
    assert!(!boxes[0].sleeping);
    for _ in 0..3 {
        step_with(&mut boxes, &statics, &joints, [0.0, -9.81, 0.0], dt);
    }
    assert!(
        !boxes[0].sleeping,
        "impulse-woken body stays awake while moving"
    );
    assert!(
        boxes[0].velocity.iter().any(|value| value.abs() > 1e-3),
        "impulse should move the hinge: {:?}",
        boxes[0].velocity
    );
    let anchor = anchor_world(boxes[0].center, boxes[0].orientation, [0.0, 0.5, 0.0]);
    vec_close(anchor, [0.0, 1.5, 0.0], 0.05, "hinge anchor after wake");
}

#[test]
fn welded_pair_on_floor_sleeps_wakes_transitively_and_settles_again() {
    let dt = 1.0 / 60.0;
    let floor = StaticObb3D::new_oriented(
        [0.0, -0.25, 0.0],
        [8.0, 0.25, 8.0],
        [0.0, 0.0, 0.0, 1.0],
        0.0,
        0.7,
    )
    .expect("floor");
    let statics = JointStatics3D {
        obbs: std::slice::from_ref(&floor),
        ..Default::default()
    };
    let run = || {
        let mut boxes = [
            box_body([0.0, 0.5, 0.0], [0.5; 3]),
            box_body([1.0, 0.5, 0.0], [0.5; 3]),
        ];
        // Weld the touching faces; the pair rests on the floor.
        let weld = FixedJoint3D::locked(
            JointEndpoint::on_obb(0, [0.5, 0.0, 0.0]),
            JointEndpoint::on_obb(1, [-0.5, 0.0, 0.0]),
        );
        let joints = [OrientedJoint3D::from(weld)];
        for _ in 0..10 {
            step_with(&mut boxes, &statics, &joints, [0.0, -9.81, 0.0], dt);
        }
        assert!(
            boxes[0].sleeping && boxes[1].sleeping,
            "welded floor pair should sleep"
        );
        let resting = boxes;
        for _ in 0..20 {
            step_with(&mut boxes, &statics, &joints, [0.0, -9.81, 0.0], dt);
        }
        assert_eq!(boxes, resting, "sleeping welded pair must not drift");
        // Wake one body: the joint guard wakes its partner in the same tick.
        boxes[0].apply_impulse([1.2, 0.0, 0.0]).expect("impulse");
        assert!(!boxes[0].sleeping);
        step_with(&mut boxes, &statics, &joints, [0.0, -9.81, 0.0], dt);
        assert!(
            !boxes[0].sleeping && !boxes[1].sleeping,
            "weld partner must wake transitively"
        );
        assert!(
            boxes[0].velocity[0] > 0.2,
            "impulse should move the pair: {:?}",
            boxes[0].velocity
        );
        // Friction brings the pair to rest and both sleep again together.
        for _ in 0..240 {
            step_with(&mut boxes, &statics, &joints, [0.0, -9.81, 0.0], dt);
        }
        assert!(
            boxes[0].sleeping && boxes[1].sleeping,
            "welded pair should sleep again"
        );
        boxes
    };
    let first = run();
    let second = run();
    for (a, b) in first.iter().zip(&second) {
        assert_eq!(a.center, b.center);
        assert_eq!(a.orientation, b.orientation);
        assert_eq!(a.velocity, b.velocity);
        assert_eq!(a.sleeping, b.sleeping);
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn moving_anchor_motor_limit_and_contact_wake_sleeping_bodies() {
    let dt = 1.0 / 60.0;
    let statics = JointStatics3D::default();
    // 1. Moving world anchor: a sleeping welded chain stays asleep while the
    // anchor is still, and wakes transitively when the anchor starts moving.
    let mut boxes = [
        box_body([0.0, 2.0, 0.0], [0.25; 3]),
        box_body([0.0, 1.0, 0.0], [0.25; 3]),
    ];
    boxes[0].sleeping = true;
    boxes[1].sleeping = true;
    let still_joints = [
        OrientedJoint3D::from(FixedJoint3D::locked(
            JointEndpoint::on_obb(0, [0.0, 0.5, 0.0]),
            JointEndpoint::moving_world([0.0, 2.5, 0.0], [0.0; 3]),
        )),
        OrientedJoint3D::from(FixedJoint3D::locked(
            JointEndpoint::on_obb(1, [0.0, 0.5, 0.0]),
            JointEndpoint::on_obb(0, [0.0, -0.5, 0.0]),
        )),
    ];
    for _ in 0..5 {
        step_with(&mut boxes, &statics, &still_joints, [0.0; 3], dt);
    }
    assert!(
        boxes[0].sleeping && boxes[1].sleeping,
        "stationary anchor keeps chain asleep"
    );
    let still_positions = [boxes[0].center, boxes[1].center];
    let mut last_anchor = [0.0, 2.5, 0.0];
    for tick in 0..60 {
        last_anchor = [1.2 * (tick + 1) as f64 * dt, 2.5, 0.0];
        let moving = JointEndpoint::moving_world(last_anchor, [1.2, 0.0, 0.0]);
        let moving_joints = [
            OrientedJoint3D::from(FixedJoint3D::locked(
                JointEndpoint::on_obb(0, [0.0, 0.5, 0.0]),
                moving,
            )),
            OrientedJoint3D::from(FixedJoint3D::locked(
                JointEndpoint::on_obb(1, [0.0, 0.5, 0.0]),
                JointEndpoint::on_obb(0, [0.0, -0.5, 0.0]),
            )),
        ];
        step_with(&mut boxes, &statics, &moving_joints, [0.0; 3], dt);
        assert!(
            !boxes[0].sleeping && !boxes[1].sleeping,
            "moving anchor must wake the chain"
        );
    }
    assert!(still_positions[0][0].abs() < 1e-12);
    vec_close(
        boxes[0].center,
        [1.2, 2.0, 0.0],
        0.05,
        "chain head follows moving anchor",
    );
    vec_close(
        boxes[1].center,
        [1.2, 1.0, 0.0],
        0.05,
        "chain tail follows transitively",
    );
    vec_close(
        boxes[0].velocity,
        [1.2, 0.0, 0.0],
        0.1,
        "chain head inherits anchor velocity",
    );
    vec_close(
        boxes[1].velocity,
        [1.2, 0.0, 0.0],
        0.1,
        "chain tail inherits anchor velocity",
    );
    assert!(last_anchor[0] > 1.0);

    // 2. Active motor wakes a sleeping hinged body; a zero-velocity brake at
    // rest does not.
    let mut boxes = [box_body([0.0, 1.0, 0.0], [0.25; 3])];
    boxes[0].sleeping = true;
    let anchor = JointEndpoint::world([0.0, 1.0, 0.0]);
    let brake = HingeJoint3D::new(
        anchor,
        JointEndpoint::on_obb(0, [0.0; 3]),
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
    )
    .with_motor(0.0, 20.0);
    for _ in 0..5 {
        step_with(
            &mut boxes,
            &statics,
            &[OrientedJoint3D::from(brake)],
            [0.0; 3],
            dt,
        );
    }
    assert!(
        boxes[0].sleeping,
        "zero-velocity brake at rest should sleep"
    );
    let spin = HingeJoint3D::new(
        anchor,
        JointEndpoint::on_obb(0, [0.0; 3]),
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
    )
    .with_motor(3.0, 20.0);
    step_with(
        &mut boxes,
        &statics,
        &[OrientedJoint3D::from(spin)],
        [0.0; 3],
        dt,
    );
    assert!(!boxes[0].sleeping, "active motor must wake the body");
    for _ in 0..20 {
        step_with(
            &mut boxes,
            &statics,
            &[OrientedJoint3D::from(spin)],
            [0.0; 3],
            dt,
        );
    }
    assert!(
        boxes[0].angular_velocity[2] > 1.0,
        "motor should spin the woken body: {:?}",
        boxes[0].angular_velocity
    );

    // 3. A violated hinge limit wakes a sleeping body and projection restores
    // the limit.
    let mut boxes = [box_body([1.0, 0.0, 0.0], [0.25; 3])];
    boxes[0].sleeping = true;
    let fixed = HingeJoint3D::new(
        JointEndpoint::world([0.0, 0.0, 0.0]),
        JointEndpoint::on_obb(0, [-1.0, 0.0, 0.0]),
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
    )
    .with_limits(0.3, 0.5);
    // The sleeping body starts at hinge angle 0, outside [0.3, 0.5]. The wake
    // pass must wake it so projection corrects the angle to the limit; it can
    // then sleep again at the corrected, supported pose.
    let before = boxes[0].center;
    step_with(
        &mut boxes,
        &statics,
        &[OrientedJoint3D::from(fixed)],
        [0.0; 3],
        dt,
    );
    let orientation = boxes[0].orientation;
    let angle = 2.0 * orientation[3].abs().clamp(-1.0, 1.0).acos();
    assert!(
        angle > 0.25 && angle < 0.56,
        "limit projection should rotate the woken body to the limit: angle={angle}"
    );
    assert!(
        (boxes[0].center[0] - before[0]).abs() > 0.02,
        "limit correction should move the body around the pivot: before={before:?} after={:?}",
        boxes[0].center
    );

    // 4. Contact with an awake body wakes a sleeping jointed body: a hinged
    // box hanging at rest is hit by a falling free box, after which the
    // hinged island must be awake and moving.
    let mut boxes = [
        box_body([0.0, 1.5, 0.0], [0.5; 3]),
        box_body([0.0, 2.8, 0.0], [0.5; 3]),
    ];
    let hinge = HingeJoint3D::new(
        JointEndpoint::world([0.0, 2.0, 0.0]),
        JointEndpoint::on_obb(0, [0.0, 0.5, 0.0]),
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
    );
    let joints = [OrientedJoint3D::from(hinge)];
    for _ in 0..10 {
        step_with(&mut boxes, &statics, &joints, [0.0, -9.81, 0.0], dt);
    }
    assert!(boxes[0].sleeping, "hanging hinged body should sleep");
    let mut woke_on_contact = false;
    for _ in 0..90 {
        step_with(&mut boxes, &statics, &joints, [0.0, -9.81, 0.0], dt);
        if !boxes[0].sleeping {
            woke_on_contact = true;
            break;
        }
    }
    assert!(
        woke_on_contact,
        "falling awake box must wake the sleeping hinged body"
    );
    assert!(
        boxes[0].center[1] < 1.55 || boxes[0].velocity.iter().any(|value| value.abs() > 1e-3),
        "contact should disturb the woken hinged body: center={:?} velocity={:?}",
        boxes[0].center,
        boxes[0].velocity
    );
}

#[test]
fn spring_equilibrium_sleeps_and_imbalanced_spring_wakes() {
    let dt = 1.0 / 60.0;
    let statics = JointStatics3D::default();
    let spring_joint = |rest_length: f64| {
        OrientedJoint3D::from(DistanceJoint3D::spring(
            JointEndpoint::on_obb(0, [0.0; 3]),
            JointEndpoint::world([0.0, 3.0, 0.0]),
            rest_length,
            100.0,
            25.0,
        ))
    };
    // Equilibrium: k * extension = m * g -> y = 3 - (2 + 9.81/100).
    let equilibrium_y = 3.0 - 2.0 - 9.81 / 100.0;
    let mut boxes = [box_body([0.0, equilibrium_y, 0.0], [0.25; 3])];
    boxes[0].sleeping = true;
    let joints = [spring_joint(2.0)];
    for _ in 0..5 {
        step_with(&mut boxes, &statics, &joints, [0.0, -9.81, 0.0], dt);
    }
    assert!(boxes[0].sleeping, "spring bob at equilibrium should sleep");
    let resting = boxes[0].center;
    for _ in 0..30 {
        step_with(&mut boxes, &statics, &joints, [0.0, -9.81, 0.0], dt);
    }
    assert_eq!(
        boxes[0].center, resting,
        "sleeping spring bob must not drift"
    );
    close(
        boxes[0].center[1],
        equilibrium_y,
        0.01,
        "spring equilibrium",
    );
    // Same sleeping pose with a different rest length: the spring is now
    // imbalanced, so the first wake pass wakes the bob.
    let stretched = [spring_joint(2.5)];
    step_with(&mut boxes, &statics, &stretched, [0.0, -9.81, 0.0], dt);
    assert!(
        !boxes[0].sleeping,
        "imbalanced spring must wake the sleeping bob"
    );
    // A two-bob spring chain at its static equilibrium sleeps together.
    let mut boxes = [
        box_body([0.0, 4.0 - 1.0 - 2.0 * 9.81 / 100.0, 0.0], [0.25; 3]),
        box_body([0.0, 4.0 - 2.0 - 3.0 * 9.81 / 100.0, 0.0], [0.25; 3]),
    ];
    let chain = [
        OrientedJoint3D::from(DistanceJoint3D::spring(
            JointEndpoint::on_obb(0, [0.0; 3]),
            JointEndpoint::world([0.0, 4.0, 0.0]),
            1.0,
            100.0,
            25.0,
        )),
        OrientedJoint3D::from(DistanceJoint3D::spring(
            JointEndpoint::on_obb(1, [0.0; 3]),
            JointEndpoint::on_obb(0, [0.0; 3]),
            1.0,
            100.0,
            25.0,
        )),
    ];
    for _ in 0..600 {
        step_with(&mut boxes, &statics, &chain, [0.0, -9.81, 0.0], dt);
    }
    assert!(
        boxes[0].sleeping && boxes[1].sleeping,
        "spring chain equilibrium should sleep: s0={} s1={} v0={:?} v1={:?} y0={} y1={}",
        boxes[0].sleeping,
        boxes[1].sleeping,
        boxes[0].velocity,
        boxes[1].velocity,
        boxes[0].center[1],
        boxes[1].center[1]
    );
    let resting = [boxes[0].center, boxes[1].center];
    for _ in 0..20 {
        step_with(&mut boxes, &statics, &chain, [0.0, -9.81, 0.0], dt);
    }
    assert_eq!([boxes[0].center, boxes[1].center], resting);
    close(
        resting[0][1],
        4.0 - 1.0 - 2.0 * 9.81 / 100.0,
        0.05,
        "chain bob 1 y",
    );
    close(
        resting[1][1],
        4.0 - 2.0 - 3.0 * 9.81 / 100.0,
        0.05,
        "chain bob 2 y",
    );
}

#[test]
fn mixed_rigid_anchor_and_spring_bob_sleep_at_equilibrium_and_wake_on_imbalance() {
    let dt = 1.0 / 60.0;
    let statics = JointStatics3D::default();
    let anchor = [0.0, 3.0, 0.0];
    // A is welded to the fixed world anchor; B hangs from A on a spring at
    // its Hooke equilibrium: A centre [0,2.5], B centre 1 + mg/k below A.
    let bob_y = 2.5 - 1.0 - 9.81 / 100.0;
    let mut boxes = [
        box_body([0.0, 2.5, 0.0], [0.25; 3]),
        box_body([0.0, bob_y, 0.0], [0.25; 3]),
    ];
    let make_joints = |rest_length: f64| {
        [
            OrientedJoint3D::from(FixedJoint3D::locked(
                JointEndpoint::on_obb(0, [0.0, 0.5, 0.0]),
                JointEndpoint::world(anchor),
            )),
            OrientedJoint3D::from(DistanceJoint3D::spring(
                JointEndpoint::on_obb(1, [0.0; 3]),
                JointEndpoint::on_obb(0, [0.0; 3]),
                rest_length,
                100.0,
                25.0,
            )),
        ]
    };
    let joints = make_joints(1.0);
    for _ in 0..30 {
        step_with(&mut boxes, &statics, &joints, [0.0, -9.81, 0.0], dt);
    }
    assert!(
        boxes[0].sleeping && boxes[1].sleeping,
        "mixed weld-anchor + spring bob at equilibrium must sleep: {:?} {:?}",
        boxes[0].sleeping,
        boxes[1].sleeping
    );
    let resting = boxes;
    for _ in 0..40 {
        step_with(&mut boxes, &statics, &joints, [0.0, -9.81, 0.0], dt);
    }
    assert_eq!(
        boxes, resting,
        "sleeping mixed rigid+spring island must not drift or jitter"
    );
    close(
        boxes[1].center[1],
        bob_y,
        1e-3,
        "mixed island spring bob equilibrium",
    );
    // Stretching the spring rest length makes the unheld bob cluster
    // unbalanced: both bodies wake and the bob moves out of equilibrium.
    let stretched = make_joints(1.3);
    step_with(&mut boxes, &statics, &stretched, [0.0, -9.81, 0.0], dt);
    assert!(
        !boxes[0].sleeping && !boxes[1].sleeping,
        "imbalanced mixed spring island must wake transitively: {:?}",
        boxes.iter().map(|body| body.sleeping).collect::<Vec<_>>()
    );
    assert!(
        boxes[1].center[1] < bob_y - 1e-4 || boxes[1].velocity[1].abs() > 1e-3,
        "bob must respond to spring imbalance: y={} v={:?}",
        boxes[1].center[1],
        boxes[1].velocity
    );
}

#[test]
fn mixed_floor_weld_cluster_with_zero_force_spring_sleeps_without_drift() {
    let dt = 1.0 / 60.0;
    let floor = StaticObb3D::new_oriented(
        [0.0, -0.25, 0.0],
        [8.0, 0.25, 8.0],
        [0.0, 0.0, 0.0, 1.0],
        0.0,
        0.7,
    )
    .expect("floor");
    let statics = JointStatics3D {
        obbs: std::slice::from_ref(&floor),
        ..Default::default()
    };
    // Wide box on the floor; a smaller box is welded to its side above the
    // floor, so only the wide box is contact-supported. A zero-force spring
    // (rest length equals the initial distance) connects the side box to a
    // fixed world point.
    let mut boxes = [
        box_body([0.0, 0.5, 0.0], [2.0, 0.5, 0.5]),
        box_body([2.3, 0.8, 0.0], [0.3; 3]),
    ];
    let spring_anchor = [2.3, 2.0, 0.0];
    let rest = 1.2; // |[2.3, 2.0, 0] - [2.3, 0.8, 0]|
    let joints = [
        OrientedJoint3D::from(FixedJoint3D::locked(
            JointEndpoint::on_obb(0, [2.0, 0.3, 0.0]),
            JointEndpoint::on_obb(1, [-0.3, 0.0, 0.0]),
        )),
        OrientedJoint3D::from(DistanceJoint3D::spring(
            JointEndpoint::on_obb(1, [0.0; 3]),
            JointEndpoint::world(spring_anchor),
            rest,
            100.0,
            5.0,
        )),
    ];
    for _ in 0..30 {
        step_with(&mut boxes, &statics, &joints, [0.0, -9.81, 0.0], dt);
    }
    assert!(
        boxes[0].sleeping && boxes[1].sleeping,
        "floor-wide weld cluster with zero-force spring must sleep: {:?}",
        boxes.iter().map(|body| body.sleeping).collect::<Vec<_>>()
    );
    let resting = boxes;
    for _ in 0..40 {
        step_with(&mut boxes, &statics, &joints, [0.0, -9.81, 0.0], dt);
    }
    assert_eq!(
        boxes, resting,
        "sleeping floor/weld/spring island must not drift or jitter"
    );
    assert!(boxes[0].center.iter().all(|value| value.is_finite()));
    assert!(boxes[1].center.iter().all(|value| value.is_finite()));
    close(boxes[0].center[1], 0.5, 5e-3, "wide box rests on floor");
}

#[test]
fn contact_held_mixed_cluster_wakes_after_rest_length_edit() {
    let dt = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let floor = StaticObb3D::new_oriented(
        [0.0, -0.25, 0.0],
        [8.0, 0.25, 8.0],
        [0.0, 0.0, 0.0, 1.0],
        0.0,
        0.7,
    )
    .expect("floor");
    let statics = JointStatics3D {
        obbs: std::slice::from_ref(&floor),
        ..Default::default()
    };
    let wide = box_body([0.0, 0.5, 0.0], [2.0, 0.5, 0.5]);
    let side = box_body([2.3, 0.8, 0.0], [0.3; 3]);
    let make_joints = |rest_length: f64| {
        [
            OrientedJoint3D::from(FixedJoint3D::locked(
                JointEndpoint::on_obb(0, [2.0, 0.3, 0.0]),
                JointEndpoint::on_obb(1, [-0.3, 0.0, 0.0]),
            )),
            OrientedJoint3D::from(DistanceJoint3D::spring(
                JointEndpoint::on_obb(1, [0.0; 3]),
                JointEndpoint::world([2.3, 2.0, 0.0]),
                rest_length,
                100.0,
                5.0,
            )),
        ]
    };
    // At rest the spring rest length (1.2) equals the anchor distance, so the
    // side box adds no spring load to the floor-supported weld cluster.
    let resting_joints = make_joints(1.2);
    let mut boxes = [wide, side];
    for _ in 0..30 {
        step_with(&mut boxes, &statics, &resting_joints, gravity, dt);
    }
    assert!(
        boxes[0].sleeping && boxes[1].sleeping,
        "floor-weld cluster with zero-force spring should sleep: {:?}",
        boxes.iter().map(|body| body.sleeping).collect::<Vec<_>>()
    );
    // The resting contact-held cluster must not wake on the wake pass while
    // its spring stays at rest.
    let mut world = {
        let bodies = JointBodies3D {
            obbs: &mut boxes,
            ..Default::default()
        };
        World::build(&bodies, &statics, &resting_joints).expect("world")
    };
    let contacts = collect_contacts(&world, None).expect("contacts");
    wake_step(&mut world, gravity, dt, &contacts).expect("wake");
    assert!(
        world.motions[1].sleeping && world.motions[2].sleeping,
        "resting contact-held cluster must stay asleep"
    );
    // Shortening the rest length to 0.8 stretches the spring to 40 N upward,
    // more than the 19.62 N weight the floor contacts can support: the
    // contact-held cluster must wake in the wake pass.
    let edited_joints = make_joints(0.8);
    let mut world = {
        let bodies = JointBodies3D {
            obbs: &mut boxes,
            ..Default::default()
        };
        World::build(&bodies, &statics, &edited_joints).expect("world")
    };
    let contacts = collect_contacts(&world, None).expect("contacts");
    wake_step(&mut world, gravity, dt, &contacts).expect("wake");
    assert!(
        !world.motions[1].sleeping && !world.motions[2].sleeping,
        "rest-length edit must wake the contact-held mixed cluster: {:?}",
        world.motions[1..]
            .iter()
            .map(|motion| motion.sleeping)
            .collect::<Vec<_>>()
    );
}

#[test]
fn torque_only_spring_imbalance_wakes_sleeping_mixed_cluster() {
    let dt = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let statics = JointStatics3D::default();
    // Two welded boxes share one rigid cluster on the x axis. A centre spring
    // carries both weights so the net cluster force is zero; two offset
    // springs pull up on the left and down on the right, forming a couple with
    // zero net force but nonzero net torque about the cluster centre of mass.
    let mut boxes = [
        box_body([-0.25, 1.0, 0.0], [0.25; 3]),
        box_body([0.25, 1.0, 0.0], [0.25; 3]),
    ];
    boxes[0].sleeping = true;
    boxes[1].sleeping = true;
    let centre_rest = 1.0 - 2.0 * 9.81 / 100.0;
    let couple_rest = 0.9;
    let joints = [
        OrientedJoint3D::from(FixedJoint3D::locked(
            JointEndpoint::on_obb(0, [0.25, 0.0, 0.0]),
            JointEndpoint::on_obb(1, [-0.25, 0.0, 0.0]),
        )),
        OrientedJoint3D::from(DistanceJoint3D::spring(
            JointEndpoint::on_obb(0, [0.25, 0.0, 0.0]),
            JointEndpoint::world([0.0, 2.0, 0.0]),
            centre_rest,
            100.0,
            0.0,
        )),
        OrientedJoint3D::from(DistanceJoint3D::spring(
            JointEndpoint::on_obb(0, [-0.25, 0.0, 0.0]),
            JointEndpoint::world([-0.5, 2.0, 0.0]),
            couple_rest,
            100.0,
            0.0,
        )),
        OrientedJoint3D::from(DistanceJoint3D::spring(
            JointEndpoint::on_obb(1, [0.25, 0.0, 0.0]),
            JointEndpoint::world([0.5, 0.0, 0.0]),
            couple_rest,
            100.0,
            0.0,
        )),
    ];
    let bodies = JointBodies3D {
        obbs: &mut boxes,
        ..Default::default()
    };
    let mut world = World::build(&bodies, &statics, &joints).expect("world");
    assert!(
        world.motions[1].sleeping && world.motions[2].sleeping,
        "precondition: welded pair starts asleep"
    );
    wake_step(&mut world, gravity, dt, &[]).expect("wake");
    assert!(
        !world.motions[1].sleeping && !world.motions[2].sleeping,
        "torque-only spring imbalance must wake the welded cluster: {:?}",
        world.motions[1..]
            .iter()
            .map(|motion| motion.sleeping)
            .collect::<Vec<_>>()
    );
}
