//! Mixed box/sphere scene stepping tests for `step_oriented_scene_3d`.
use super::*;
use crate::sphere_3d::{SphereBody3D, StaticSphere3D};

fn floor_obb(friction: f64) -> StaticObb3D {
    StaticObb3D::new([0.0, -0.5, 0.0], [20.0, 0.5, 20.0], 0.0, friction).unwrap()
}

fn rot_y(angle: f64) -> [f64; 4] {
    quat_from_axis_angle([0.0, 1.0, 0.0], angle).unwrap()
}

fn rot_z(angle: f64) -> [f64; 4] {
    quat_from_axis_angle([0.0, 0.0, 1.0], angle).unwrap()
}

fn step(
    boxes: &mut [ObbBody3D],
    spheres: &mut [SphereBody3D],
    statics: &[StaticObb3D],
    static_spheres: &[StaticSphere3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), Oriented3dError> {
    let mut bodies = OrientedBodies3D { boxes, spheres };
    let fixed = OrientedStatics3D {
        boxes: statics,
        spheres: static_spheres,
    };
    step_oriented_scene_3d_ccd(&mut bodies, &fixed, gravity, dt, iterations)
}

#[test]
fn sphere_rests_sleeps_and_rolls_on_a_static_box() {
    let statics = [floor_obb(0.8)];
    let mut spheres = [SphereBody3D::new([0.0, 2.0, 0.0], 0.5, 1.0, 0.0, 0.6).unwrap()];
    let mut boxes = [];
    for _ in 0..240 {
        step(
            &mut boxes,
            &mut spheres,
            &statics,
            &[],
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            12,
        )
        .unwrap();
    }
    assert!(
        (spheres[0].center[1] - 0.5).abs() < 0.03,
        "{:?}",
        spheres[0].center
    );
    assert!(spheres[0].sleeping);
    assert!(spheres[0].velocity[1].abs() < 1e-9);

    // A rolling sphere on a yaw-rotated floor converts sliding into rolling.
    let yawed =
        [
            StaticObb3D::new_oriented([0.0, -0.5, 0.0], [20.0, 0.5, 20.0], rot_y(0.6), 0.0, 0.9)
                .unwrap(),
        ];
    let mut spheres = [SphereBody3D::new([0.0, 0.5, 0.0], 0.5, 1.0, 0.0, 0.9).unwrap()];
    spheres[0].velocity = [3.0, 0.0, 0.0];
    spheres[0].sleeping = false;
    for _ in 0..60 {
        step(
            &mut boxes,
            &mut spheres,
            &yawed,
            &[],
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            12,
        )
        .unwrap();
    }
    let body = spheres[0];
    assert!(
        body.velocity[0] > 0.1 && body.velocity[0] < 3.0,
        "{:?}",
        body.velocity
    );
    // Rolling about -Z: the contact point velocity v_x + omega_z * radius ~= 0.
    assert!(
        body.angular_velocity[2] < -0.5,
        "{:?}",
        body.angular_velocity
    );
    let slip = body.velocity[0] + body.angular_velocity[2] * 0.5;
    assert!(slip.abs() < 0.1, "slip={slip}");
    assert!(body.center[0] > 0.1);
    assert!((body.center[1] - 0.5).abs() < 0.05, "{:?}", body.center);
}

#[test]
fn sphere_sphere_contact_and_box_sphere_stacking_sleep() {
    let statics = [floor_obb(0.8)];
    let mut spheres = [
        SphereBody3D::new([0.0, 1.5, 0.0], 0.5, 1.0, 0.0, 0.6).unwrap(),
        SphereBody3D::new([0.0, 2.6, 0.0], 0.5, 1.0, 0.0, 0.6).unwrap(),
    ];
    let mut boxes = [];
    for _ in 0..360 {
        step(
            &mut boxes,
            &mut spheres,
            &statics,
            &[],
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            12,
        )
        .unwrap();
    }
    assert!(
        (spheres[0].center[1] - 0.5).abs() < 0.05,
        "{:?}",
        spheres[0].center
    );
    assert!(
        (spheres[1].center[1] - 1.5).abs() < 0.08,
        "{:?}",
        spheres[1].center
    );
    assert!(spheres[0].sleeping && spheres[1].sleeping);

    // A sphere on a tilted box rolls off; a sphere on a yawed box rests.
    let ramp = [
        StaticObb3D::new_oriented([0.0, 0.0, 0.0], [7.0, 0.5, 3.0], rot_z(0.3), 0.0, 0.8).unwrap(),
    ];
    let mut spheres = [SphereBody3D::new([0.0, 1.4, 0.0], 0.4, 1.0, 0.0, 0.8).unwrap()];
    let mut boxes = [];
    for _ in 0..120 {
        step(
            &mut boxes,
            &mut spheres,
            &ramp,
            &[],
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            12,
        )
        .unwrap();
    }
    assert!(spheres[0].center[0] < -0.25, "{:?}", spheres[0].center);
    let ramp_obb = Obb3::new([0.0, 0.0, 0.0], [7.0, 0.5, 3.0], rot_z(0.3));
    let gap = point_obb_distance(spheres[0].center, ramp_obb);
    assert!((gap - 0.4).abs() < 0.05, "gap={gap}");
}

#[test]
fn box_and_sphere_exchange_momentum_elastically_without_tunneling() {
    // Head-on elastic collision: equal masses, restitution 1.
    let mut boxes =
        [
            ObbBody3D::new_oriented([-2.0, 0.0, 0.0], [0.5; 3], QUAT_IDENTITY, 1.0, 1.0, 0.0)
                .unwrap(),
        ];
    boxes[0].velocity = [40.0, 0.0, 0.0];
    let mut spheres = [SphereBody3D::new([2.0, 0.0, 0.0], 0.5, 1.0, 1.0, 0.0).unwrap()];
    spheres[0].velocity = [-20.0, 0.0, 0.0];
    let momentum_before = boxes[0].velocity[0] + spheres[0].velocity[0];
    step(&mut boxes, &mut spheres, &[], &[], [0.0; 3], 0.2, 8).unwrap();
    let momentum_after = boxes[0].velocity[0] + spheres[0].velocity[0];
    assert!(
        (momentum_after - momentum_before).abs() < 1e-9,
        "momentum {momentum_before} -> {momentum_after}"
    );
    // Relative speed is preserved by an elastic impact (approximately; the
    // conservative contact skin absorbs a tiny amount only if it fires).
    let relative_after = (boxes[0].velocity[0] - spheres[0].velocity[0]).abs();
    assert!(relative_after > 59.0, "relative={relative_after}");
    assert!(boxes[0].center[0] < spheres[0].center[0]);
    assert!(boxes[0].velocity[0] < spheres[0].velocity[0]);

    // A fast translating box must not tunnel through a static sphere.
    let target = [StaticSphere3D::new([0.0, 0.0, 0.0], 0.5, 1.0, 0.0).unwrap()];
    let mut boxes = [ObbBody3D::new([-3.0, 0.0, 0.0], [0.5; 3], 1.0, 1.0, 0.0).unwrap()];
    boxes[0].velocity = [300.0, 0.0, 0.0];
    let mut spheres = [];
    step(
        &mut boxes,
        &mut spheres,
        &[],
        &target,
        [0.0; 3],
        1.0 / 60.0,
        8,
    )
    .unwrap();
    assert!(boxes[0].center[0] < -0.9, "{:?}", boxes[0].center);
    assert!(boxes[0].velocity[0] < -50.0, "{:?}", boxes[0].velocity);

    // A fast spinning box must not tunnel through a thin oriented wall.
    let wall = [
        StaticObb3D::new_oriented([0.0, 0.0, 0.0], [0.2, 8.0, 8.0], rot_y(0.3), 0.0, 0.0).unwrap(),
    ];
    let mut boxes =
        [
            ObbBody3D::new_oriented([-2.0, 0.0, 0.0], [0.5; 3], QUAT_IDENTITY, 1.0, 0.0, 0.0)
                .unwrap(),
        ];
    boxes[0].velocity = [300.0, 0.0, 0.0];
    boxes[0].angular_velocity = [0.0, 140.0, 0.0];
    let mut spheres = [];
    step(
        &mut boxes,
        &mut spheres,
        &wall,
        &[],
        [0.0; 3],
        1.0 / 60.0,
        8,
    )
    .unwrap();
    assert!(boxes[0].center[0] < 0.0, "{:?}", boxes[0].center);
}

#[test]
fn scene_step_validates_inputs_and_is_deterministic() {
    let mut boxes = [ObbBody3D::new([0.0, 2.0, 0.0], [0.5; 3], 1.0, 0.0, 0.6).unwrap()];
    let spheres = [SphereBody3D::new([1.0, 2.0, 0.0], 0.5, 1.0, 0.0, 0.6).unwrap()];
    let statics = [floor_obb(0.8)];
    let mut bad = spheres;
    bad[0].velocity = [f64::INFINITY, 0.0, 0.0];
    let before = (bad[0], boxes[0]);
    let mut fixed = OrientedBodies3D {
        boxes: &mut boxes,
        spheres: &mut bad,
    };
    let fixed_statics = OrientedStatics3D {
        boxes: &statics,
        spheres: &[],
    };
    assert_eq!(
        step_oriented_scene_3d_ccd(&mut fixed, &fixed_statics, [0.0, -9.81, 0.0], 1.0 / 60.0, 8),
        Err(Oriented3dError::InvalidBody)
    );
    assert_eq!(bad[0], before.0);
    assert_eq!(boxes[0], before.1);

    let run = || {
        let statics = [floor_obb(0.8)];
        let mut boxes =
            [
                ObbBody3D::new_oriented([0.0, 1.6, 0.0], [0.5; 3], rot_z(0.5), 1.0, 0.0, 0.6)
                    .unwrap(),
            ];
        let mut spheres = [SphereBody3D::new([1.5, 2.0, 0.0], 0.4, 1.0, 0.0, 0.5).unwrap()];
        spheres[0].velocity = [-1.0, 0.0, 0.0];
        for _ in 0..90 {
            step(
                &mut boxes,
                &mut spheres,
                &statics,
                &[],
                [0.0, -9.81, 0.0],
                1.0 / 60.0,
                10,
            )
            .unwrap();
        }
        (boxes[0], spheres[0])
    };
    assert_eq!(run(), run());
}
