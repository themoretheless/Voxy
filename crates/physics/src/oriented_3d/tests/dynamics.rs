use super::*;
use crate::math::scale;

#[test]
fn restitution_bounces_a_resting_body() {
    let ground = floor(0.0, 0.0);
    let mut body = [ObbBody3D::new([0.0, 3.0, 0.0], [0.5; 3], 1.0, 0.8, 0.0).unwrap()];
    let mut saw_bounce = false;
    let mut peak = 0.0_f64;
    let mut min_y = f64::INFINITY;
    for _ in 0..240 {
        step_oriented_bodies_3d_ccd(&mut body, &[ground], [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
        min_y = min_y.min(body[0].center[1]);
        if body[0].velocity[1] > 1.0 {
            saw_bounce = true;
        }
        if saw_bounce {
            peak = peak.max(body[0].center[1]);
        }
    }
    assert!(min_y > 0.49 && min_y < 0.65, "min_y={min_y}");
    assert!(saw_bounce, "body did not rebound");
    // Impact at about 7 m/s with restitution 0.8 peaks near 1.6 above contact.
    assert!(peak > 1.3 && peak < 2.5, "peak={peak}");

    // A perfectly inelastic body stays near the floor and sleeps.
    let mut dead = [ObbBody3D::new([0.0, 3.0, 0.0], [0.5; 3], 1.0, 0.0, 0.0).unwrap()];
    for _ in 0..240 {
        step_oriented_bodies_3d_ccd(&mut dead, &[ground], [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    assert!(dead[0].sleeping);
    assert_close(dead[0].center[1], 0.5, 0.01, "dead rest height");
    assert!(
        dead[0]
            .angular_velocity
            .iter()
            .all(|value| value.abs() < 1e-6)
    );
}

#[test]
fn friction_slows_sliding_box_and_frictionless_floor_preserves_speed() {
    let rough = floor(0.0, 0.8);
    let mut sliding = [ObbBody3D::new([0.0, 0.5, 0.0], [0.5; 3], 1.0, 0.0, 0.7).unwrap()];
    sliding[0].velocity = [5.0, 0.0, 0.0];
    for _ in 0..30 {
        step_oriented_bodies_3d_ccd(&mut sliding, &[rough], [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    assert!(
        sliding[0].velocity[0] > 0.0 && sliding[0].velocity[0] < 5.0,
        "v={:?}",
        sliding[0].velocity
    );
    assert!(sliding[0].center[0] > 0.0);
    // Symmetric friction at four bottom points must not induce yaw or drift.
    assert!(
        sliding[0].angular_velocity[1].abs() < 1e-6,
        "yaw={}",
        sliding[0].angular_velocity[1]
    );
    assert!(
        sliding[0].velocity[2].abs() < 1e-6,
        "z drift={}",
        sliding[0].velocity[2]
    );

    let smooth = floor(0.0, 0.0);
    let mut gliding = [ObbBody3D::new([0.0, 0.5, 0.0], [0.5; 3], 1.0, 0.0, 0.0).unwrap()];
    gliding[0].velocity = [5.0, 0.0, 0.0];
    for _ in 0..30 {
        step_oriented_bodies_3d_ccd(&mut gliding, &[smooth], [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    assert_close(gliding[0].velocity[0], 5.0, 1e-12, "frictionless speed");
    assert_close(gliding[0].center[0], 2.5, 1e-9, "frictionless position");
    assert!(
        gliding[0]
            .angular_velocity
            .iter()
            .all(|value| value.abs() < 1e-12)
    );
}

#[test]
fn off_center_landing_on_a_platform_edge_induces_rotation() {
    let platform = StaticObb3D::new([0.0; 3], [0.5, 0.25, 0.5], 0.0, 0.6).unwrap();
    let mut body = [ObbBody3D::new([0.6, 2.0, 0.0], [0.5; 3], 1.0, 0.0, 0.6).unwrap()];
    for _ in 0..40 {
        step_oriented_bodies_3d_ccd(&mut body, &[platform], [0.0, -9.81, 0.0], 1.0 / 60.0, 10)
            .unwrap();
    }
    assert!(
        body[0].angular_velocity[2] < -0.5,
        "omega={:?}",
        body[0].angular_velocity
    );
    assert!(body[0].center[0] > 0.55, "center={:?}", body[0].center);
}

#[test]
fn tilted_box_settles_flat_and_sleeps() {
    let ground = floor(0.0, 0.6);
    let tilt = quat_z(0.4);
    let mut body =
        [ObbBody3D::new_oriented([0.0, 3.0, 0.0], [0.5; 3], tilt, 1.0, 0.0, 0.6).unwrap()];
    for _ in 0..300 {
        step_oriented_bodies_3d_ccd(&mut body, &[ground], [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    assert!(body[0].sleeping);
    assert!(
        quat_angle_between(body[0].orientation, quat_identity()) < 0.02,
        "orientation={:?}",
        body[0].orientation
    );
    assert_close(body[0].center[1], 0.5, 0.01, "flat rest height");
    assert!(body[0].velocity.iter().all(|value| value.abs() < 1e-9));
    assert!(
        body[0]
            .angular_velocity
            .iter()
            .all(|value| value.abs() < 1e-9)
    );
}

#[test]
fn stacked_oriented_boxes_sleep_while_separated() {
    let ground = floor(0.0, 0.6);
    let mut bodies = [
        ObbBody3D::new_oriented([0.0, 0.5, 0.0], [0.5; 3], quat_y(0.02), 1.0, 0.0, 0.6).unwrap(),
        ObbBody3D::new_oriented([0.02, 1.5, 0.0], [0.5; 3], quat_y(-0.03), 1.0, 0.0, 0.6).unwrap(),
        ObbBody3D::new_oriented([-0.02, 2.5, 0.01], [0.5; 3], quat_y(0.04), 1.0, 0.0, 0.6).unwrap(),
    ];
    for _ in 0..400 {
        step_oriented_bodies_3d_ccd(&mut bodies, &[ground], [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    for (index, body) in bodies.iter().enumerate() {
        assert!(body.sleeping, "body {index} is not sleeping");
        let expected_height = 0.5 + index as f64;
        assert_close(body.center[1], expected_height, 0.05, "stack height");
        assert!(
            quat_angle_between(body.orientation, quat_identity()) < 0.1,
            "body {index} orientation={:?}",
            body.orientation
        );
        assert!(body.center[0].abs() < 0.1 && body.center[2].abs() < 0.1);
        assert!(body.velocity.iter().all(|value| value.abs() < 1e-9));
        assert!(body.angular_velocity.iter().all(|value| value.abs() < 1e-9));
    }
    assert!(bodies[1].center[1] > bodies[0].center[1] + 0.9);
    assert!(bodies[2].center[1] > bodies[1].center[1] + 0.9);
}

#[test]
fn rotation_invariance_of_an_oblique_head_on_collision() {
    let simulate = |phi: f64| -> ([ObbBody3D; 2], [f64; 4]) {
        let rotation = quat_z(phi);
        let axis = quat_rotate(rotation, [1.0, 0.0, 0.0]);
        let make = |center: [f64; 3], half: [f64; 3], local: [f64; 4], speed: f64| -> ObbBody3D {
            let center = quat_rotate(rotation, center);
            let mut body =
                ObbBody3D::new_oriented(center, half, quat_mul(rotation, local), 1.0, 0.1, 0.2)
                    .unwrap();
            body.velocity = scale(axis, speed);
            body
        };
        let local_a = quat_mul(quat_z(0.2), quat_x(0.15));
        let local_b = quat_mul(quat_z(-0.15), quat_y(0.2));
        let mut bodies = [
            make([-2.0, 0.0, 0.0], [0.5, 0.3, 0.35], local_a, 40.0),
            make([2.0, 0.0, 0.0], [0.4, 0.35, 0.3], local_b, -40.0),
        ];
        for _ in 0..5 {
            step_oriented_bodies_3d_ccd(&mut bodies, &[], [0.0; 3], 1.0 / 60.0, 12).unwrap();
        }
        (bodies, rotation)
    };
    let (baseline, _) = simulate(0.0);
    let phi = 0.7;
    let (rotated, rotation) = simulate(phi);
    for index in 0..2 {
        let expected_center = quat_rotate(rotation, baseline[index].center);
        assert_vec3_close(
            rotated[index].center,
            expected_center,
            1e-8,
            "rotated center",
        );
        let expected_velocity = quat_rotate(rotation, baseline[index].velocity);
        assert_vec3_close(
            rotated[index].velocity,
            expected_velocity,
            1e-8,
            "rotated velocity",
        );
        let expected_omega = quat_rotate(rotation, baseline[index].angular_velocity);
        assert_vec3_close(
            rotated[index].angular_velocity,
            expected_omega,
            1e-8,
            "rotated omega",
        );
        let expected_orientation = quat_mul(rotation, baseline[index].orientation);
        assert!(
            quat_angle_between(rotated[index].orientation, expected_orientation) < 1e-8,
            "body {index} orientation mismatch"
        );
    }
    // The oblique contact must actually have exchanged momentum and spin.
    assert!(baseline[0].velocity[0].abs() < 40.0);
    assert!(
        baseline
            .iter()
            .any(|body| body.angular_velocity.iter().any(|value| value.abs() > 1e-3))
    );
}

#[test]
fn ccd_translated_box_does_not_tunnel_through_thin_obstacles() {
    let wall = StaticObb3D::new([2.0, 0.0, 0.0], [0.05, 2.0, 2.0], 0.0, 0.0).unwrap();
    let mut body = [ObbBody3D::new([-2.0, 0.0, 0.0], [0.5, 0.2, 0.2], 1.0, 0.0, 0.0).unwrap()];
    body[0].velocity = [400.0, 0.0, 0.0];
    for _ in 0..3 {
        step_oriented_bodies_3d_ccd(&mut body, &[wall], [0.0; 3], 1.0 / 60.0, 12).unwrap();
        assert!(body[0].center[0] < 2.0, "tunnelled: {:?}", body[0].center);
    }
    // Inelastic translation stops at the wall with no induced rotation.
    assert_close(
        body[0].center[0],
        1.45,
        1e-9,
        "translated wall rest position",
    );
    assert!(body[0].velocity[0].abs() < 1e-9, "v={:?}", body[0].velocity);
    assert!(
        body[0]
            .angular_velocity
            .iter()
            .all(|value| value.abs() < 1e-9)
    );

    // A fast falling box stops on a very thin platform instead of passing it.
    let thin = StaticObb3D::new([0.0; 3], [5.0, 0.015625, 5.0], 0.0, 0.0).unwrap();
    let mut faller = [ObbBody3D::new([0.0, 1.0, 0.0], [0.5, 0.2, 0.25], 1.0, 0.0, 0.0).unwrap()];
    faller[0].velocity = [0.0, -300.0, 0.0];
    for _ in 0..2 {
        step_oriented_bodies_3d_ccd(&mut faller, &[thin], [0.0; 3], 1.0 / 60.0, 12).unwrap();
        assert!(
            faller[0].center[1] > 0.05,
            "tunnelled thin platform: {:?}",
            faller[0].center
        );
    }
    assert!(faller[0].velocity[1] > -1.0, "v={:?}", faller[0].velocity);
}

#[test]
fn ccd_rotated_box_does_not_tunnel_through_a_thin_wall() {
    let wall = StaticObb3D::new([2.0, 0.0, 0.0], [0.05, 2.0, 2.0], 0.0, 0.0).unwrap();
    let mut body = [ObbBody3D::new_oriented(
        [-2.0, 0.0, 0.0],
        [0.8, 0.2, 0.2],
        quat_z(0.6),
        1.0,
        0.2,
        0.0,
    )
    .unwrap()];
    body[0].velocity = [400.0, 0.0, 0.0];
    for _ in 0..3 {
        step_oriented_bodies_3d_ccd(&mut body, &[wall], [0.0; 3], 1.0 / 60.0, 12).unwrap();
        assert!(body[0].center[0] < 2.0, "tunnelled: {:?}", body[0].center);
    }
    // The corner impact transfers momentum into rotation and rebounds.
    assert!(body[0].velocity[0] < 0.0, "v={:?}", body[0].velocity);
    assert!(
        body[0].angular_velocity[2].abs() > 1.0,
        "omega={:?}",
        body[0].angular_velocity
    );
}

#[test]
fn ccd_spinning_box_does_not_tunnel_through_a_thin_wall_or_platform() {
    let wall = StaticObb3D::new([2.0, 0.0, 0.0], [0.05, 2.0, 2.0], 0.0, 0.0).unwrap();
    let mut spinner = [ObbBody3D::new([-2.0, 0.0, 0.0], [0.8, 0.2, 0.2], 1.0, 0.0, 0.0).unwrap()];
    spinner[0].velocity = [300.0, 0.0, 0.0];
    spinner[0].angular_velocity = [0.0, 0.0, 20.0];
    step_oriented_bodies_3d_ccd(&mut spinner, &[wall], [0.0; 3], 1.0 / 60.0, 12).unwrap();
    assert!(
        spinner[0].center[0] < 2.0,
        "spinning wall tunnel: {:?}",
        spinner[0].center
    );
    assert!(spinner[0].velocity[0] < 300.0);

    let thin = StaticObb3D::new([0.0; 3], [5.0, 0.015625, 5.0], 0.0, 0.0).unwrap();
    let mut spinner =
        [
            ObbBody3D::new_oriented([0.0, 1.0, 0.0], [0.8, 0.2, 0.2], quat_z(0.3), 1.0, 0.0, 0.0)
                .unwrap(),
        ];
    spinner[0].velocity = [2.0, -300.0, 0.0];
    spinner[0].angular_velocity = [10.0, 0.0, 30.0];
    step_oriented_bodies_3d_ccd(&mut spinner, &[thin], [0.0; 3], 1.0 / 60.0, 12).unwrap();
    assert!(
        spinner[0].center[1] > 0.05,
        "spinning platform tunnel: {:?}",
        spinner[0].center
    );
    assert!(spinner[0].velocity[1] > -300.0);
}

#[test]
fn ccd_fast_dynamic_boxes_do_not_cross_in_a_corridor() {
    let top = StaticObb3D::new([0.0, 1.0, 0.0], [10.0, 0.2, 2.0], 0.0, 0.0).unwrap();
    let bottom = StaticObb3D::new([0.0, -1.0, 0.0], [10.0, 0.2, 2.0], 0.0, 0.0).unwrap();
    let mut rng = 0x5eed_u64;
    let mut next = || {
        rng = rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((rng >> 11) as f64) / ((1_u64 << 53) as f64)
    };
    for _ in 0..12 {
        let angle_a = (next() - 0.5) * 0.8;
        let angle_b = (next() - 0.5) * 0.8;
        let tilt_a = (next() - 0.5) * 0.5;
        let tilt_b = (next() - 0.5) * 0.5;
        let speed = 50.0 + 400.0 * next();
        let mut bodies = [
            ObbBody3D::new_oriented(
                [-1.5, 0.0, 0.0],
                [0.5, 0.2, 0.25],
                quat_mul(quat_z(angle_a), quat_x(tilt_a)),
                1.0,
                0.5,
                0.1,
            )
            .unwrap(),
            ObbBody3D::new_oriented(
                [1.5, 0.0, 0.0],
                [0.5, 0.2, 0.25],
                quat_mul(quat_z(angle_b), quat_x(tilt_b)),
                1.0,
                0.5,
                0.1,
            )
            .unwrap(),
        ];
        bodies[0].velocity = [speed, (next() - 0.5) * 5.0, (next() - 0.5) * 2.0];
        bodies[1].velocity = [-speed, (next() - 0.5) * 5.0, (next() - 0.5) * 2.0];
        for _ in 0..2 {
            step_oriented_bodies_3d_ccd(&mut bodies, &[top, bottom], [0.0; 3], 1.0 / 60.0, 12)
                .unwrap();
        }
        assert!(
            bodies[0].center[0] < bodies[1].center[0],
            "fast boxes crossed: {:?} {:?}",
            bodies[0].center,
            bodies[1].center
        );
    }
}

#[test]
fn oriented_sleep_wakes_on_velocity_or_missing_support() {
    let ground = floor(0.0, 0.6);
    let mut body =
        [ObbBody3D::new_oriented([0.0, 2.0, 0.0], [0.5; 3], quat_z(0.4), 1.0, 0.0, 0.6).unwrap()];
    for _ in 0..300 {
        step_oriented_bodies_3d_ccd(&mut body, &[ground], [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    assert!(body[0].sleeping);
    let resting_center = body[0].center;
    let resting_orientation = body[0].orientation;
    for _ in 0..30 {
        step_oriented_bodies_3d_ccd(&mut body, &[ground], [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    assert_vec3_close(body[0].center, resting_center, 1e-12, "sleeping center");
    assert!(
        quat_angle_between(body[0].orientation, resting_orientation) < 1e-12,
        "sleeping orientation"
    );

    body[0].set_angular_velocity([0.0, 0.0, 2.0]).unwrap();
    assert!(!body[0].sleeping);
    step_oriented_bodies_3d_ccd(&mut body, &[ground], [0.0, -9.81, 0.0], 1.0 / 60.0, 12).unwrap();
    assert!(
        quat_angle_between(body[0].orientation, resting_orientation) > 0.005,
        "woken body did not rotate"
    );

    // Put the body to sleep again, then remove the floor: it wakes and falls.
    for _ in 0..300 {
        step_oriented_bodies_3d_ccd(&mut body, &[ground], [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    assert!(body[0].sleeping);
    step_oriented_bodies_3d_ccd(&mut body, &[], [0.0, -9.81, 0.0], 1.0 / 60.0, 12).unwrap();
    assert!(!body[0].sleeping);
    let before = body[0].center[1];
    step_oriented_bodies_3d_ccd(&mut body, &[], [0.0, -9.81, 0.0], 1.0 / 60.0, 12).unwrap();
    assert!(body[0].center[1] < before);
}

#[test]
fn discrete_mode_resolves_rotated_overlap() {
    let ground = floor(0.0, 0.6);
    let mut body =
        [ObbBody3D::new_oriented([0.0, 2.0, 0.0], [0.5; 3], quat_z(0.4), 1.0, 0.0, 0.6).unwrap()];
    for _ in 0..200 {
        step_oriented_bodies_3d(&mut body, &[ground], [0.0, -9.81, 0.0], 1.0 / 60.0, 12).unwrap();
    }
    assert_close(body[0].center[1], 0.5, 0.03, "discrete rest height");
    assert!(
        quat_angle_between(body[0].orientation, quat_identity()) < 0.03,
        "orientation={:?}",
        body[0].orientation
    );
    assert!(body[0].sleeping);
}

#[test]
fn zero_angle_and_aabb_compatibility() {
    // Identity-rotation OBBs reproduce the legacy AABB contact manifold.
    let a = Obb3::identity([0.0; 3], [0.5; 3]);
    let b = Obb3::identity([0.75, 0.25, 0.0], [0.5; 3]);
    let manifold = sat_manifold(a, b).expect("aabb overlap");
    assert_eq!(manifold.normal, [1.0, 0.0, 0.0]);
    assert_eq!(manifold.count, 4);
    for point in manifold.points.iter().take(4) {
        assert_close(point.penetration, 0.25, 1e-15, "aabb penetration");
    }
    // Overlap predicate agrees with the axis-aligned interval test.
    assert!(overlap_obb_3d(a, b));
    assert!(!overlap_obb_3d(
        a,
        Obb3::identity([2.0, 0.0, 0.0], [0.5; 3])
    ));

    // The identity-rotation OBB solver and the legacy AABB solver agree on a
    // simple inelastic drop (both settle near the same rest height).
    let legacy_ground = StaticBox3D::new([0.0, -0.5, 0.0], [20.0, 0.5, 20.0], 0.0, 0.0).unwrap();
    let mut legacy = [Body3D::new([0.0, 2.0, 0.0], [0.5; 3], 1.0, 0.0, 0.0).unwrap()];
    let mut oriented = [ObbBody3D::from(legacy[0])];
    let ground = StaticObb3D::from(legacy_ground);
    for _ in 0..180 {
        crate::rigid_3d::step_bodies_3d_ccd(
            &mut legacy,
            &[legacy_ground],
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            8,
        )
        .unwrap();
        step_oriented_bodies_3d_ccd(&mut oriented, &[ground], [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    assert_close(
        oriented[0].center[1],
        legacy[0].center[1],
        0.01,
        "legacy vs oriented rest height",
    );
    assert!(oriented[0].sleeping);
    assert_eq!(oriented[0].orientation, quat_identity());

    // Sphere-OBB with identity rotation matches the axis-aligned geometry.
    let unit = Obb3::identity([0.0; 3], [0.5; 3]);
    let center = [1.0, 0.2, 0.1];
    let radius = 0.6;
    let closest = closest_point_on_obb(center, unit);
    assert_vec3_close(closest, [0.5, 0.2, 0.1], 1e-15, "aabb closest point");
    assert_close(
        sphere_obb_gap(center, radius, unit),
        point_obb_distance(center, unit) - radius,
        1e-15,
        "sphere gap matches point distance minus radius",
    );
    let manifold = sphere_obb_manifold(center, radius, unit).expect("sphere-box overlap");
    assert_eq!(manifold.count, 1);
    assert_vec3_close(
        manifold.normal,
        [-1.0, 0.0, 0.0],
        1e-15,
        "sphere-box normal",
    );
    assert_close(
        manifold.points[0].penetration,
        0.1,
        1e-15,
        "sphere-box depth",
    );
    assert_vec3_close(
        manifold.points[0].position,
        [0.5, 0.2, 0.1],
        1e-15,
        "sphere-box point",
    );
}

#[test]
fn capacity_and_validation_errors_leave_inputs_unchanged() {
    let mut bodies = [ObbBody3D::new([0.0, 1.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5).unwrap()];
    let before = bodies;
    assert_eq!(
        step_oriented_bodies_3d(&mut bodies, &[], [0.0, -9.81, 0.0], 0.0, 8),
        Err(Oriented3dError::InvalidConfig)
    );
    assert_eq!(
        step_oriented_bodies_3d(&mut bodies, &[], [0.0, -9.81, 0.0], 1.0 / 60.0, 0),
        Err(Oriented3dError::InvalidConfig)
    );
    assert_eq!(
        step_oriented_bodies_3d(&mut bodies, &[], [0.0, -9.81, 0.0], 1.0 / 60.0, 65),
        Err(Oriented3dError::InvalidConfig)
    );
    assert_eq!(
        step_oriented_bodies_3d(&mut bodies, &[], [f64::NAN, 0.0, 0.0], 1.0 / 60.0, 8),
        Err(Oriented3dError::InvalidConfig)
    );
    assert_eq!(
        step_oriented_bodies_3d(&mut bodies, &[], [0.0, -9.81, 0.0], 1.5, 8),
        Err(Oriented3dError::InvalidConfig)
    );
    assert_eq!(bodies, before);

    // Invalid dynamic bodies.
    let mut invalid = [ObbBody3D::new([0.0, 1.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5).unwrap()];
    invalid[0].orientation = [0.0, 0.0, 0.0, 0.5];
    assert_eq!(
        step_oriented_bodies_3d(&mut invalid, &[], [0.0, -9.81, 0.0], 1.0 / 60.0, 8),
        Err(Oriented3dError::InvalidBody)
    );
    let mut invalid = [ObbBody3D::new([0.0, 1.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5).unwrap()];
    invalid[0].orientation = [f64::NAN, 0.0, 0.0, 1.0];
    assert_eq!(
        step_oriented_bodies_3d(&mut invalid, &[], [0.0, -9.81, 0.0], 1.0 / 60.0, 8),
        Err(Oriented3dError::InvalidBody)
    );
    let mut invalid = [ObbBody3D::new([0.0, 1.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5).unwrap()];
    invalid[0].angular_velocity = [0.0, f64::INFINITY, 0.0];
    assert_eq!(
        step_oriented_bodies_3d(&mut invalid, &[], [0.0, -9.81, 0.0], 1.0 / 60.0, 8),
        Err(Oriented3dError::InvalidBody)
    );
    let mut invalid = [ObbBody3D::new([0.0, 1.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5).unwrap()];
    invalid[0].half_extents[1] = 0.0;
    assert_eq!(
        step_oriented_bodies_3d(&mut invalid, &[], [0.0, -9.81, 0.0], 1.0 / 60.0, 8),
        Err(Oriented3dError::InvalidBody)
    );

    // Invalid static obstacle.
    let mut bad_static = StaticObb3D::new([0.0; 3], [1.0; 3], 0.0, 0.5).unwrap();
    bad_static.rotation = [0.0, 0.0, 0.0, f64::NAN];
    let mut ok = [ObbBody3D::new([0.0, 2.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5).unwrap()];
    assert_eq!(
        step_oriented_bodies_3d(&mut ok, &[bad_static], [0.0, -9.81, 0.0], 1.0 / 60.0, 8),
        Err(Oriented3dError::InvalidBody)
    );
    let mut bad_static = StaticObb3D::new([0.0; 3], [1.0; 3], 0.0, 0.5).unwrap();
    bad_static.restitution = 1.5;
    assert_eq!(
        step_oriented_bodies_3d(&mut ok, &[bad_static], [0.0, -9.81, 0.0], 1.0 / 60.0, 8),
        Err(Oriented3dError::InvalidBody)
    );
    assert_eq!(ok[0].center, [0.0, 2.0, 0.0]);

    // Overflowing motion is rejected without publishing partial state.
    let mut huge = [ObbBody3D::new([1e308, 0.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5).unwrap()];
    huge[0].velocity = [1e308, 0.0, 0.0];
    let before = huge;
    assert_eq!(
        step_oriented_bodies_3d_ccd(&mut huge, &[], [0.0; 3], 1.0, 8),
        Err(Oriented3dError::InvalidBody)
    );
    assert_eq!(huge, before);

    // Capacity: too many bodies or statics for the bounded solver.
    let too_many: Vec<ObbBody3D> = (0..=MAX_BODIES_3D)
        .map(|_| ObbBody3D::new([0.0; 3], [0.5; 3], 1.0, 0.0, 0.5).unwrap())
        .collect();
    let mut bounded = [ObbBody3D::new([0.0, 3.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5).unwrap()];
    assert_eq!(
        step_oriented_bodies_3d(&mut bounded, &[], [0.0; 3], 1.0 / 60.0, 8),
        Ok(())
    );
    let mut too_many_bodies = too_many.clone();
    assert_eq!(
        step_oriented_bodies_3d(&mut too_many_bodies, &[], [0.0; 3], 1.0 / 60.0, 8),
        Err(Oriented3dError::Capacity)
    );
    let too_many_statics: Vec<StaticObb3D> = (0..=MAX_BODIES_3D)
        .map(|_| StaticObb3D::new([0.0; 3], [1.0; 3], 0.0, 0.5).unwrap())
        .collect();
    assert_eq!(
        step_oriented_bodies_3d(&mut bounded, &too_many_statics, [0.0; 3], 1.0 / 60.0, 8),
        Err(Oriented3dError::Capacity)
    );
}

#[test]
fn stepped_scene_is_bitwise_deterministic() {
    let ground = floor(0.0, 0.7);
    let wall = StaticObb3D::new([3.0, 1.0, 0.0], [0.25, 1.0, 1.0], 0.0, 0.2).unwrap();
    let run = || -> Vec<u64> {
        let mut bodies = vec![
            ObbBody3D::new_oriented(
                [0.0, 2.0, 0.0],
                [0.5, 0.3, 0.4],
                quat_z(0.25),
                1.0,
                0.0,
                0.6,
            )
            .unwrap(),
            ObbBody3D::new_oriented(
                [0.4, 3.2, 0.1],
                [0.4; 3],
                quat_mul(quat_z(-0.4), quat_x(0.2)),
                2.0,
                0.4,
                0.5,
            )
            .unwrap(),
            ObbBody3D::new_oriented(
                [2.0, 2.0, -0.2],
                [0.6, 0.2, 0.3],
                quat_y(0.1),
                1.0,
                0.2,
                0.4,
            )
            .unwrap(),
        ];
        bodies[0].velocity = [1.0, 0.0, 0.2];
        bodies[1].angular_velocity = [1.5, -0.4, 0.8];
        bodies[2].velocity = [-2.0, 0.0, 0.0];
        for _ in 0..90 {
            step_oriented_bodies_3d_ccd(
                &mut bodies,
                &[ground, wall],
                [0.0, -9.81, 0.0],
                1.0 / 60.0,
                10,
            )
            .unwrap();
        }
        scene_bits(&bodies)
    };
    let first = run();
    let second = run();
    assert_eq!(first, second, "CCD scene is not bitwise deterministic");
    assert!(first.iter().any(|bits| *bits != 0));
}

#[test]
#[allow(clippy::too_many_lines)]
fn ccd_edge_separated_pair_with_spin_does_not_tunnel() {
    // Verifier round-17 repro: the only separating SAT axis is an edge-edge
    // cross axis (all six face-axis gaps are negative), SAT gap 0.303 exceeds
    // the near-contact band 0.233. Before the fix the rotating branch only
    // checked face axes, returned `None` for the pair and the body travelled
    // the full 5.0 through the static OBB as soon as omega was non-zero.
    let ha = [
        0.754_267_663_777_589_6,
        0.736_762_342_571_474_3,
        0.233_156_119_646_550_95,
    ];
    let hb = [
        0.711_235_579_817_663_5,
        0.937_299_975_930_325_3,
        0.736_084_973_737_310_2,
    ];
    let qa = [
        0.121_991_754_532_579_11,
        -0.223_852_683_562_092_5,
        -0.709_191_566_462_753_2,
        0.657_309_143_361_188_1,
    ];
    let qb = [
        0.551_927_708_654_382_9,
        -0.245_935_158_575_047_14,
        0.183_253_340_815_996_17,
        -0.775_441_754_921_648_1,
    ];
    let normal = [
        -0.135_562_226_913_324_17,
        0.938_011_661_535_027_7,
        0.318_993_738_901_874_16,
    ];
    let radius = 1.795_606_460_806_687_7_f64;
    let gap = 0.233_156_119_646_550_95_f64 * 1.3;
    let delta = normal.map(|value| value * (radius + gap));
    let obb_a = Obb3::new([0.0; 3], ha, qa);
    let obb_b = Obb3::new(delta, hb, qb);
    let band = ha
        .iter()
        .chain(hb.iter())
        .copied()
        .fold(f64::INFINITY, f64::min);
    let best = sat_best_axis(obb_a, obb_b);
    assert!(
        matches!(best.feature, SatFeature3::Edge(_, _)),
        "feature={:?}",
        best.feature
    );
    assert_close(
        best.gap(),
        0.303_102_955_540_516_2,
        1e-9,
        "edge-only SAT gap",
    );
    assert!(best.gap() > band, "gap must exceed the near-contact band");
    for axis in obb_a.axes().into_iter().chain(obb_b.axes()) {
        let offset = axis[0] * delta[0] + axis[1] * delta[1] + axis[2] * delta[2];
        let a_radius = obb_a
            .half_extents
            .iter()
            .zip(obb_a.axes())
            .map(|(half, local)| {
                half * (axis[0] * local[0] + axis[1] * local[1] + axis[2] * local[2]).abs()
            })
            .sum::<f64>();
        let b_radius = obb_b
            .half_extents
            .iter()
            .zip(obb_b.axes())
            .map(|(half, local)| {
                half * (axis[0] * local[0] + axis[1] * local[1] + axis[2] * local[2]).abs()
            })
            .sum::<f64>();
        assert!(
            offset.abs() - (a_radius + b_radius) <= 0.0,
            "expected edge-only separation"
        );
    }

    let dt = 1.0 / 60.0;
    let speed = 300.0;
    for omega in [
        [0.0, 0.0, 0.0],
        [0.0, 1e-6, 0.0],
        [0.0, 0.1, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 2.0, 0.0],
        [0.0, 5.0, 0.0],
    ] {
        let mut body = [ObbBody3D::new_oriented([0.0; 3], ha, qa, 1.0, 0.0, 0.5).unwrap()];
        body[0].velocity = normal.map(|value| value * speed);
        body[0].angular_velocity = omega;
        let obstacle = StaticObb3D::new_oriented(delta, hb, qb, 0.0, 0.5).unwrap();
        step_oriented_bodies_3d_ccd(&mut body, &[obstacle], [0.0; 3], dt, 8).unwrap();
        let end = body[0];
        let travelled = norm(end.center);
        let along_normal =
            end.center[0] * normal[0] + end.center[1] * normal[1] + end.center[2] * normal[2];
        let end_gap = sat_gap_3d(Obb3::new(end.center, ha, end.orientation), obb_b);
        // The un-tunnelled baseline travels ~0.5 along the normal and rebounds.
        assert!(
            along_normal < 1.0,
            "omega={omega:?} tunnelled: travelled={travelled} along_n={along_normal} end_gap={end_gap}"
        );
        assert!(
            end_gap > -0.3,
            "omega={omega:?} ended deep inside: gap={end_gap}"
        );
        assert!(end.center.iter().all(|value| value.is_finite()));
    }
}

#[test]
fn ccd_near_band_vertex_separated_pair_with_inflated_aabb_does_not_tunnel() {
    // Two cubes half 0.5 separated vertex-to-vertex: SAT gap 0.4 is inside the
    // near-contact band 0.5, but the enclosing AABB gap is ~0.507, larger than
    // the SAT gap. The broad-phase margin must still deliver this pair to the
    // band logic.
    let ha = [0.5; 3];
    let hb = [0.5; 3];
    let qa = [
        0.460_973_443_498_966_63,
        0.335_620_067_856_805_65,
        0.057_783_998_446_630_42,
        0.819_465_474_540_58,
    ];
    let qb = [
        -0.234_063_889_385_028_84,
        0.217_326_236_462_551_25,
        0.576_202_947_309_723_9,
        0.752_312_146_746_657_1,
    ];
    let delta = [
        -0.122_038_517_398_994_49,
        2.148_448_653_010_346,
        0.083_315_734_523_244_69,
    ];
    let normal = [
        -0.056_669_210_772_724_44,
        0.997_643_138_794_984_6,
        0.038_688_088_162_737_78,
    ];
    let obb_a = Obb3::new([0.0; 3], ha, qa);
    let obb_b = Obb3::new(delta, hb, qb);
    let gap = sat_gap_3d(obb_a, obb_b);
    let band = 0.5;
    assert!(gap > 0.0 && gap <= band, "gap={gap}");
    let aabb_gap = {
        let a = obb_a.aabb();
        let b = obb_b.aabb();
        (0..3)
            .map(|axis| {
                (b.center[axis] - a.center[axis]).abs()
                    - a.half_extents[axis]
                    - b.half_extents[axis]
            })
            .fold(f64::NEG_INFINITY, f64::max)
    };
    assert!(
        aabb_gap > band,
        "aabb gap {aabb_gap} should exceed band {band}"
    );

    let dt = 1.0 / 60.0;
    let speed = 300.0;
    for omega in [
        [0.0, 0.0, 0.0],
        [0.0, 1e-6, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 5.0],
    ] {
        let mut body = [ObbBody3D::new_oriented([0.0; 3], ha, qa, 1.0, 0.0, 0.5).unwrap()];
        body[0].velocity = normal.map(|value| value * speed);
        body[0].angular_velocity = omega;
        let obstacle = StaticObb3D::new_oriented(delta, hb, qb, 0.0, 0.5).unwrap();
        step_oriented_bodies_3d_ccd(&mut body, &[obstacle], [0.0; 3], dt, 8).unwrap();
        let end = body[0];
        let along_normal =
            end.center[0] * normal[0] + end.center[1] * normal[1] + end.center[2] * normal[2];
        assert!(
            along_normal < 1.0,
            "omega={omega:?} tunnelled near-band pair: along_n={along_normal} center={:?}",
            end.center
        );
    }
}
