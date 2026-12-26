//! Core tests for multi-hop moving-anchor propagation: velocity inheritance and
//! transitive CCD hints through dynamic joint chains (translation, rotation,
//! fast anchor with a downstream thin wall, and spring chains).
use super::*;
use crate::oriented_3d::{ObbBody3D, StaticObb3D, quat_from_axis_angle};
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

fn step_boxes(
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
    step_oriented_bodies_with_joints_3d_ccd(&mut bodies, statics, joints, gravity, dt, 16)
        .expect("step");
}

#[test]
fn moving_anchor_velocity_and_ccd_hints_propagate_through_weld_chain() {
    let dt = 1.0 / 60.0;
    let make = || {
        let boxes = [
            box_body([0.0, 2.0, 0.0], [0.25; 3]),
            box_body([0.0, 1.0, 0.0], [0.25; 3]),
            box_body([0.0, 0.0, 0.0], [0.25; 3]),
        ];
        let anchor0 = [0.0, 2.5, 0.0];
        let joints = [
            OrientedJoint3D::from(FixedJoint3D::locked(
                JointEndpoint::on_obb(0, [0.0, 0.5, 0.0]),
                JointEndpoint::moving_world(anchor0, [2.0, 0.0, 0.0]),
            )),
            OrientedJoint3D::from(FixedJoint3D::locked(
                JointEndpoint::on_obb(1, [0.0, 0.5, 0.0]),
                JointEndpoint::on_obb(0, [0.0, -0.5, 0.0]),
            )),
            OrientedJoint3D::from(FixedJoint3D::locked(
                JointEndpoint::on_obb(2, [0.0, 0.5, 0.0]),
                JointEndpoint::on_obb(1, [0.0, -0.5, 0.0]),
            )),
        ];
        (boxes, joints)
    };
    let (mut boxes, joints) = make();
    let statics = JointStatics3D::default();
    {
        let mut bodies = JointBodies3D {
            obbs: &mut boxes,
            ..Default::default()
        };
        let world = World::build(&bodies, &statics, &joints).expect("world");
        for index in 1..=3 {
            assert!(
                world.anchor_linear_speed[index] >= 2.0,
                "transitive anchor hint for body {index}: {:?}",
                world.anchor_linear_speed
            );
            assert_eq!(world.anchor_angular_speed[index], 0.0);
        }
        let _ = &mut bodies;
    }
    for tick in 0..60 {
        let anchor = [2.0 * (tick + 1) as f64 * dt, 2.5, 0.0];
        let moving_joints = [
            OrientedJoint3D::from(FixedJoint3D::locked(
                JointEndpoint::on_obb(0, [0.0, 0.5, 0.0]),
                JointEndpoint::moving_world(anchor, [2.0, 0.0, 0.0]),
            )),
            OrientedJoint3D::from(FixedJoint3D::locked(
                JointEndpoint::on_obb(1, [0.0, 0.5, 0.0]),
                JointEndpoint::on_obb(0, [0.0, -0.5, 0.0]),
            )),
            OrientedJoint3D::from(FixedJoint3D::locked(
                JointEndpoint::on_obb(2, [0.0, 0.5, 0.0]),
                JointEndpoint::on_obb(1, [0.0, -0.5, 0.0]),
            )),
        ];
        step_boxes(&mut boxes, &statics, &moving_joints, [0.0; 3], dt);
    }
    let root = 2.0 * 60.0 * dt;
    for (index, expected_y) in [2.0, 1.0, 0.0].into_iter().enumerate() {
        vec_close(
            boxes[index].center,
            [root, expected_y, 0.0],
            0.08,
            &format!("chain body {index} position"),
        );
        vec_close(
            boxes[index].velocity,
            [2.0, 0.0, 0.0],
            0.12,
            &format!("chain body {index} velocity"),
        );
        assert!(
            boxes[index]
                .angular_velocity
                .iter()
                .all(|value| value.abs() < 0.12),
            "translated weld chain body {index} should not spin: {:?}",
            boxes[index].angular_velocity
        );
    }
}

#[test]
fn rotating_anchor_propagates_tangential_speed_and_angular_hints_through_chain() {
    let dt = 1.0 / 60.0;
    let omega = 1.5_f64;
    let make = || -> (Vec<ObbBody3D>, Vec<OrientedJoint3D>) {
        let boxes = vec![
            box_body([1.0, 0.0, 0.0], [0.2; 3]),
            box_body([2.0, 0.0, 0.0], [0.2; 3]),
            box_body([3.0, 0.0, 0.0], [0.2; 3]),
        ];
        let joints = vec![
            OrientedJoint3D::from(FixedJoint3D::locked(
                JointEndpoint::on_obb(0, [-1.0, 0.0, 0.0]),
                JointEndpoint::moving_world_with_frame(
                    [0.0; 3],
                    [0.0, 0.0, 0.0, 1.0],
                    [0.0; 3],
                    [0.0, 0.0, omega],
                ),
            )),
            OrientedJoint3D::from(FixedJoint3D::locked(
                JointEndpoint::on_obb(1, [-1.0, 0.0, 0.0]),
                JointEndpoint::on_obb(0, [0.0; 3]),
            )),
            OrientedJoint3D::from(FixedJoint3D::locked(
                JointEndpoint::on_obb(2, [-1.0, 0.0, 0.0]),
                JointEndpoint::on_obb(1, [0.0; 3]),
            )),
        ];
        (boxes, joints)
    };
    let (mut boxes, joints) = make();
    let statics = JointStatics3D::default();
    {
        let bodies = JointBodies3D {
            obbs: &mut boxes,
            ..Default::default()
        };
        let world = World::build(&bodies, &statics, &joints).expect("world");
        for (index, radius) in [1.0, 2.0, 3.0].into_iter().enumerate() {
            let expected = omega * radius;
            assert!(
                world.anchor_linear_speed[index + 1] >= expected * 0.99,
                "rotating hint for body {}: got {} expected >= {expected}",
                index,
                world.anchor_linear_speed[index + 1]
            );
            close(
                world.anchor_angular_speed[index + 1],
                omega,
                1e-12,
                "rotating angular hint",
            );
        }
    }
    let mut last_frame = [0.0, 0.0, 0.0, 1.0];
    for tick in 0..90 {
        let theta = omega * (tick + 1) as f64 * dt;
        last_frame = quat_from_axis_angle([0.0, 0.0, 1.0], theta).expect("unit");
        let joints = vec![
            OrientedJoint3D::from(FixedJoint3D::locked(
                JointEndpoint::on_obb(0, [-1.0, 0.0, 0.0]),
                JointEndpoint::moving_world_with_frame(
                    [0.0; 3],
                    last_frame,
                    [0.0; 3],
                    [0.0, 0.0, omega],
                ),
            )),
            OrientedJoint3D::from(FixedJoint3D::locked(
                JointEndpoint::on_obb(1, [-1.0, 0.0, 0.0]),
                JointEndpoint::on_obb(0, [0.0; 3]),
            )),
            OrientedJoint3D::from(FixedJoint3D::locked(
                JointEndpoint::on_obb(2, [-1.0, 0.0, 0.0]),
                JointEndpoint::on_obb(1, [0.0; 3]),
            )),
        ];
        step_boxes(&mut boxes, &statics, &joints, [0.0; 3], dt);
    }
    let theta = omega * 90.0 * dt;
    for (index, radius) in [1.0, 2.0, 3.0].into_iter().enumerate() {
        let expected_center = [radius * theta.cos(), radius * theta.sin(), 0.0];
        vec_close(
            boxes[index].center,
            expected_center,
            0.1,
            &format!("orbiting chain body {index}"),
        );
        vec_close(
            boxes[index].angular_velocity,
            [0.0, 0.0, omega],
            0.15,
            &format!("chain body {index} angular velocity"),
        );
        let angle = crate::oriented_3d::quat_angle_between(boxes[index].orientation, last_frame);
        assert!(
            angle < 0.1,
            "chain body {index} should follow the rotating target frame: angle={angle}"
        );
    }
}

#[test]
fn fast_anchor_chain_does_not_tunnel_downstream_body_through_wall() {
    let dt = 1.0 / 60.0;
    let speed = 30.0;
    // Horizontal chain A(-4) - B(-3) - C(-2), welded; C leads toward a thin
    // wall spanning x in [1.25, 1.75]. The moving anchor at A travels 30 m/s
    // (0.5 m per tick) and stops at x = -1, so the chain's final pose is
    // A(-1), B(0), C(1) with C's front face touching the wall at 1.25.
    let wall = StaticObb3D::new_oriented(
        [1.5, 1.0, 0.0],
        [0.25, 4.0, 4.0],
        [0.0, 0.0, 0.0, 1.0],
        0.0,
        0.6,
    )
    .expect("wall");
    let statics = JointStatics3D {
        obbs: std::slice::from_ref(&wall),
        ..Default::default()
    };
    let mut boxes = [
        box_body([-4.0, 1.0, 0.0], [0.25; 3]),
        box_body([-3.0, 1.0, 0.0], [0.25; 3]),
        box_body([-2.0, 1.0, 0.0], [0.25; 3]),
    ];
    let anchor0 = [-4.0, 1.0, 0.0];
    let make_joints = |anchor: [f64; 3]| {
        [
            OrientedJoint3D::from(FixedJoint3D::locked(
                JointEndpoint::on_obb(0, [0.0; 3]),
                JointEndpoint::moving_world(anchor, [speed, 0.0, 0.0]),
            )),
            OrientedJoint3D::from(FixedJoint3D::locked(
                JointEndpoint::on_obb(1, [0.0; 3]),
                JointEndpoint::on_obb(0, [1.0, 0.0, 0.0]),
            )),
            OrientedJoint3D::from(FixedJoint3D::locked(
                JointEndpoint::on_obb(2, [0.0; 3]),
                JointEndpoint::on_obb(1, [1.0, 0.0, 0.0]),
            )),
        ]
    };
    {
        let joints = make_joints(anchor0);
        let bodies = JointBodies3D {
            obbs: &mut boxes,
            ..Default::default()
        };
        let world = World::build(&bodies, &statics, &joints).expect("world");
        for index in 1..=3 {
            assert!(
                world.anchor_linear_speed[index] >= speed,
                "fast chain hint for body {index}: {:?}",
                world.anchor_linear_speed
            );
        }
    }
    let mut last_target = anchor0;
    for tick in 0..6 {
        last_target = [-4.0 + speed * (tick + 1) as f64 * dt, 1.0, 0.0];
        let joints = make_joints(last_target);
        step_boxes(&mut boxes, &statics, &joints, [0.0; 3], dt);
    }
    for (index, body) in boxes.iter().enumerate() {
        assert!(body.center.iter().all(|value| value.is_finite()));
        assert!(
            body.center[0] < 1.25,
            "chain body {index} tunneled into the wall: {:?}",
            body.center
        );
    }
    vec_close(
        boxes[0].center,
        [last_target[0], 1.0, 0.0],
        0.12,
        "fast chain body 0 follows anchor",
    );
    vec_close(
        boxes[2].center,
        [1.0, 1.0, 0.0],
        0.12,
        "fast chain leading body",
    );
}

#[test]
fn spring_chain_on_moving_anchor_inherits_velocity_and_ccd_hints() {
    let dt = 1.0 / 60.0;
    let speed = 0.6;
    let mut boxes = [
        box_body([-1.0, 1.0, 0.0], [0.25; 3]),
        box_body([-2.0, 1.0, 0.0], [0.25; 3]),
    ];
    let statics = JointStatics3D::default();
    let anchor0 = [0.0, 1.0, 0.0];
    let make_joints = |anchor: [f64; 3]| {
        [
            OrientedJoint3D::from(DistanceJoint3D::spring(
                JointEndpoint::on_obb(0, [0.0; 3]),
                JointEndpoint::moving_world(anchor, [speed, 0.0, 0.0]),
                1.0,
                80.0,
                8.0,
            )),
            OrientedJoint3D::from(DistanceJoint3D::spring(
                JointEndpoint::on_obb(1, [0.0; 3]),
                JointEndpoint::on_obb(0, [0.0; 3]),
                1.0,
                80.0,
                8.0,
            )),
        ]
    };
    {
        let joints = make_joints(anchor0);
        let bodies = JointBodies3D {
            obbs: &mut boxes,
            ..Default::default()
        };
        let world = World::build(&bodies, &statics, &joints).expect("world");
        for index in 1..=2 {
            assert!(
                world.anchor_linear_speed[index] >= speed,
                "spring chain hint for body {index}: {:?}",
                world.anchor_linear_speed
            );
        }
    }
    let mut last_anchor = anchor0;
    for tick in 0..300 {
        last_anchor = [speed * (tick + 1) as f64 * dt, 1.0, 0.0];
        let joints = make_joints(last_anchor);
        step_boxes(&mut boxes, &statics, &joints, [0.0; 3], dt);
    }
    // Steady dragging trails the anchor at one rest length per spring.
    close(
        boxes[0].center[0],
        last_anchor[0] - 1.0,
        0.2,
        "spring chain body 0 x",
    );
    close(
        boxes[1].center[0],
        last_anchor[0] - 2.0,
        0.25,
        "spring chain body 1 x",
    );
    close(
        boxes[0].velocity[0],
        speed,
        0.15,
        "spring chain body 0 velocity",
    );
    close(
        boxes[1].velocity[0],
        speed,
        0.15,
        "spring chain body 1 velocity",
    );
    close(boxes[0].center[1], 1.0, 0.1, "spring chain body 0 y");
    close(boxes[1].center[1], 1.0, 0.1, "spring chain body 1 y");
}
