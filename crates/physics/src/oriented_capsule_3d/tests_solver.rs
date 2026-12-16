//! Solver tests: resting, stacking, friction, restitution, sleep/wake,
//! rotation invariance, determinism and validation atomicity.
use super::*;
use crate::capsule_3d::{CapsuleBody3D, step_capsules_3d};
use crate::rigid_3d::StaticBox3D;

fn floor_box(restitution: f64, friction: f64) -> StaticBox3D {
    StaticBox3D::new([0.0, -0.5, 0.0], [20.0, 0.5, 20.0], restitution, friction).unwrap()
}

fn body(
    center: [f64; 3],
    axis: [f64; 3],
    half_segment: f64,
    radius: f64,
    restitution: f64,
    friction: f64,
) -> OrientedCapsuleBody3D {
    OrientedCapsuleBody3D::new(
        center,
        axis,
        half_segment,
        radius,
        1.0,
        restitution,
        friction,
    )
    .unwrap()
}

fn step_ccd(
    bodies: &mut [OrientedCapsuleBody3D],
    boxes: &[StaticBox3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), OrientedCapsule3dError> {
    step_oriented_capsules_3d_ccd(bodies, boxes, &[], &[], &[], gravity, dt, iterations)
}

fn step_discrete(
    bodies: &mut [OrientedCapsuleBody3D],
    boxes: &[StaticBox3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), OrientedCapsule3dError> {
    step_oriented_capsules_3d(bodies, boxes, &[], &[], &[], gravity, dt, iterations)
}

fn assert_body_snapshot(actual: &[OrientedCapsuleBody3D], snapshot: &[OrientedCapsuleBody3D]) {
    assert_eq!(format!("{actual:?}"), format!("{snapshot:?}"));
}

fn vector_close(a: [f64; 3], b: [f64; 3], tolerance: f64, label: &str) {
    for axis in 0..3 {
        assert!(
            (a[axis] - b[axis]).abs() <= tolerance,
            "{label}: axis {axis}: {a:?} vs {b:?}"
        );
    }
}

#[test]
fn y_axis_capsule_rests_on_floor_like_legacy_capsule() {
    let gravity = [0.0, -9.81, 0.0];
    let dt = 1.0 / 60.0;
    // Legacy Y-axis capsule path for a straight vertical drop.
    let legacy_floor = StaticBox3D::new([0.0, -0.5, 0.0], [10.0, 0.5, 10.0], 0.0, 0.7).unwrap();
    let mut legacy = [CapsuleBody3D::new([0.0, 3.0, 0.0], 0.3, 0.5, 1.0, 0.0, 0.6).unwrap()];
    for _ in 0..180 {
        step_capsules_3d(&mut legacy, &[legacy_floor], &[], &[], gravity, dt, 8).unwrap();
    }
    assert!(legacy[0].sleeping);
    assert!((legacy[0].center[1] - 0.8).abs() < 0.03);

    // Oriented core with axis +Y and the same geometry/floor.
    let floor = StaticBox3D::new([0.0, -0.5, 0.0], [10.0, 0.5, 10.0], 0.0, 0.7).unwrap();
    let mut bodies = [body([0.0, 3.0, 0.0], [0.0, 1.0, 0.0], 0.5, 0.3, 0.0, 0.6)];
    for _ in 0..180 {
        step_ccd(&mut bodies, &[floor], gravity, dt, 8).unwrap();
    }
    assert!(bodies[0].sleeping);
    assert!(
        (bodies[0].center[1] - 0.8).abs() < 0.03,
        "center={:?}",
        bodies[0].center
    );
    assert!(
        (bodies[0].center[1] - legacy[0].center[1]).abs() < 0.03,
        "oriented={:?} legacy={:?}",
        bodies[0].center,
        legacy[0].center
    );
    vector_close(bodies[0].axis, [0.0, 1.0, 0.0], 1e-9, "resting axis");
    vector_close(bodies[0].velocity, [0.0; 3], 1e-9, "resting velocity");
    vector_close(bodies[0].angular_velocity, [0.0; 3], 1e-9, "resting omega");
}

#[test]
fn tilted_capsule_falls_rotates_settles_flat_and_sleeps() {
    let floor = floor_box(0.0, 0.6);
    let tilt = 0.5_f64;
    let axis = [tilt.cos(), tilt.sin(), 0.0];
    let mut bodies = [body([0.0, 2.0, 0.0], axis, 0.8, 0.3, 0.0, 0.6)];
    let start_axis = bodies[0].axis;
    let mut saw_rotation = false;
    for _ in 0..320 {
        step_ccd(&mut bodies, &[floor], [0.0, -9.81, 0.0], 1.0 / 60.0, 12).unwrap();
        if norm3(bodies[0].angular_velocity) > 0.05 {
            saw_rotation = true;
        }
    }
    assert!(saw_rotation, "tilted capsule never rotated");
    assert!(
        norm3(sub3(bodies[0].axis, start_axis)) > 0.01,
        "axis did not rotate: {:?}",
        bodies[0].axis
    );
    assert!(bodies[0].sleeping, "tilted capsule did not sleep");
    assert!(
        bodies[0].axis[1].abs() < 0.02,
        "capsule did not settle horizontal: {:?}",
        bodies[0].axis
    );
    assert!(
        (bodies[0].center[1] - 0.3).abs() < 0.02,
        "center={:?}",
        bodies[0].center
    );
    assert!(bodies[0].angular_velocity.iter().all(|v| v.abs() < 1e-9));
    assert!(bodies[0].velocity.iter().all(|v| v.abs() < 1e-9));
}

#[test]
fn upright_capsule_stands_on_its_endcap_and_sleeps() {
    let floor = floor_box(0.0, 0.6);
    let mut bodies = [body([0.0, 1.2, 0.0], [0.0, 1.0, 0.0], 0.5, 0.3, 0.0, 0.6)];
    for _ in 0..240 {
        step_ccd(&mut bodies, &[floor], [0.0, -9.81, 0.0], 1.0 / 60.0, 12).unwrap();
    }
    assert!(bodies[0].sleeping, "upright capsule did not sleep");
    assert!(
        (bodies[0].center[1] - 0.8).abs() < 0.02,
        "center={:?}",
        bodies[0].center
    );
    // An upright capsule is axially symmetric: the axis remains +Y or -Y.
    assert!(bodies[0].axis[1].abs() > 0.999, "axis={:?}", bodies[0].axis);
    assert!(bodies[0].angular_velocity.iter().all(|v| v.abs() < 1e-9));
}

#[test]
fn stacked_horizontal_capsules_settle_and_sleep() {
    let floor = floor_box(0.0, 0.6);
    let axis = [1.0, 0.0, 0.0];
    let mut bodies = [
        body([0.0, 0.28, 0.0], axis, 0.6, 0.25, 0.0, 0.6),
        body([0.02, 0.82, 0.0], axis, 0.6, 0.25, 0.0, 0.6),
        body([-0.02, 1.36, 0.0], axis, 0.6, 0.25, 0.0, 0.6),
    ];
    for _ in 0..420 {
        step_ccd(&mut bodies, &[floor], [0.0, -9.81, 0.0], 1.0 / 60.0, 14).unwrap();
    }
    for (index, sample) in bodies.iter().enumerate() {
        assert!(sample.sleeping, "body {index} is not sleeping");
        assert!(
            (sample.center[1] - (0.25 + 0.5 * index as f64)).abs() < 0.05,
            "body {index} center={:?}",
            sample.center
        );
        assert!(
            sample.axis[1].abs() < 0.05,
            "body {index} axis={:?}",
            sample.axis
        );
        assert!(sample.angular_velocity.iter().all(|v| v.abs() < 1e-9));
    }
    assert!(bodies[1].center[1] > bodies[0].center[1] + 0.42);
    assert!(bodies[2].center[1] > bodies[1].center[1] + 0.42);
}

#[test]
fn restitution_bounces_capsule_and_inelastic_capsule_sleeps() {
    let gravity = [0.0, -9.81, 0.0];
    let dt = 1.0 / 60.0;
    let springy_floor = floor_box(0.0, 0.0);
    let mut bouncy = [body([0.0, 3.0, 0.0], [1.0, 0.0, 0.0], 0.5, 0.3, 0.8, 0.0)];
    let mut saw_bounce = false;
    let mut peak = 0.0_f64;
    let mut min_y = f64::INFINITY;
    for _ in 0..240 {
        step_ccd(&mut bouncy, &[springy_floor], gravity, dt, 8).unwrap();
        min_y = min_y.min(bouncy[0].center[1]);
        if bouncy[0].velocity[1] > 1.0 {
            saw_bounce = true;
        }
        if saw_bounce {
            peak = peak.max(bouncy[0].center[1]);
        }
    }
    assert!(saw_bounce, "capsule did not rebound");
    assert!(min_y > 0.29 && min_y < 0.55, "min_y={min_y}");
    assert!(peak > 1.2 && peak < 3.2, "peak={peak}");

    let mut dead = [body([0.0, 3.0, 0.0], [1.0, 0.0, 0.0], 0.5, 0.3, 0.0, 0.0)];
    for _ in 0..240 {
        step_ccd(&mut dead, &[springy_floor], gravity, dt, 8).unwrap();
    }
    assert!(dead[0].sleeping, "inelastic capsule did not sleep");
    assert!(
        (dead[0].center[1] - 0.3).abs() < 0.02,
        "center={:?}",
        dead[0].center
    );
}

#[test]
fn friction_slows_sliding_capsule_and_frictionless_floor_preserves_speed() {
    let gravity = [0.0, -9.81, 0.0];
    let dt = 1.0 / 60.0;
    // Upright capsule sliding on a rough floor: friction decelerates it.
    let rough = floor_box(0.0, 0.4);
    let mut sliding = [body([0.0, 0.8, 0.0], [0.0, 1.0, 0.0], 0.5, 0.3, 0.0, 0.4)];
    sliding[0].velocity = [5.0, 0.0, 0.0];
    for _ in 0..30 {
        step_ccd(&mut sliding, &[rough], gravity, dt, 10).unwrap();
    }
    assert!(
        sliding[0].velocity[0] > 0.5 && sliding[0].velocity[0] < 5.0,
        "v={:?}",
        sliding[0].velocity
    );
    assert!(sliding[0].center[0] > 0.0, "center={:?}", sliding[0].center);

    // The fixed surface prescribes tangential friction: an explicitly
    // frictionless floor keeps sliding speed unchanged.
    let smooth = floor_box(0.0, 0.0);
    let mut gliding = [body([0.0, 0.8, 0.0], [0.0, 1.0, 0.0], 0.5, 0.3, 0.0, 0.6)];
    gliding[0].velocity = [5.0, 0.0, 0.0];
    for _ in 0..30 {
        step_ccd(&mut gliding, &[smooth], gravity, dt, 10).unwrap();
    }
    assert!(
        (gliding[0].velocity[0] - 5.0).abs() < 1e-9,
        "v={:?}",
        gliding[0].velocity
    );
    assert!(
        (gliding[0].center[0] - 2.5).abs() < 1e-6,
        "center={:?}",
        gliding[0].center
    );
    assert!(
        gliding[0]
            .angular_velocity
            .iter()
            .all(|value| value.abs() < 1e-9),
        "omega={:?}",
        gliding[0].angular_velocity
    );
}

#[test]
fn off_center_landing_on_a_platform_edge_induces_rotation() {
    let platform = StaticBox3D::new([0.0, 0.0, 0.0], [0.5, 0.25, 2.0], 0.0, 0.6).unwrap();
    let mut bodies = [body([0.6, 2.0, 0.0], [1.0, 0.0, 0.0], 0.5, 0.25, 0.0, 0.6)];
    let mut max_angular_speed = 0.0_f64;
    for _ in 0..40 {
        step_ccd(&mut bodies, &[platform], [0.0, -9.81, 0.0], 1.0 / 60.0, 10).unwrap();
        max_angular_speed = max_angular_speed.max(norm3(bodies[0].angular_velocity));
    }
    assert!(
        max_angular_speed > 0.5,
        "off-centre landing did not rotate: max omega={max_angular_speed}"
    );
    assert!(
        bodies[0].axis[1].abs() > 0.02,
        "axis did not tilt: {:?}",
        bodies[0].axis
    );
    assert!(bodies[0].center[0] > 0.55, "center={:?}", bodies[0].center);
}

#[test]
fn free_flight_angular_velocity_advances_axis_and_keeps_center() {
    let dt = 0.25;
    let mut bodies = [body([1.0, 2.0, 3.0], [0.0, 1.0, 0.0], 0.6, 0.25, 0.0, 0.5)];
    bodies[0].angular_velocity = [0.0, 0.0, 2.0];
    for _ in 0..2 {
        step_ccd(&mut bodies, &[], [0.0; 3], dt, 8).unwrap();
    }
    vector_close(bodies[0].center, [1.0, 2.0, 3.0], 1e-15, "free centre");
    let angle = 2.0 * 2.0 * dt;
    vector_close(
        bodies[0].axis,
        [-angle.sin(), angle.cos(), 0.0],
        1e-12,
        "rotated axis",
    );
    assert!((quaternion_length(bodies[0].orientation) - 1.0).abs() < 1e-12);
    vector_close(
        quaternion_rotate(bodies[0].orientation, [0.0, 1.0, 0.0]),
        bodies[0].axis,
        1e-12,
        "orientation axis",
    );

    // Spin about the symmetry axis leaves the axis unchanged.
    let mut spun = [body([0.0; 3], [0.0, 1.0, 0.0], 0.6, 0.25, 0.0, 0.5)];
    spun[0].angular_velocity = [0.0, 4.0, 0.0];
    for _ in 0..2 {
        step_ccd(&mut spun, &[], [0.0; 3], 0.25, 8).unwrap();
    }
    vector_close(spun[0].axis, [0.0, 1.0, 0.0], 1e-12, "axial spin axis");
    vector_close(
        quaternion_rotate(spun[0].orientation, [1.0, 0.0, 0.0]),
        [(2.0_f64).cos(), 0.0, -(2.0_f64).sin()],
        1e-12,
        "axial spin twist",
    );

    // Direct axis mutation with a stale orientation is resynchronised.
    let mut manual = [body([0.0; 3], [0.0, 1.0, 0.0], 0.6, 0.25, 0.0, 0.5)];
    manual[0].axis = [1.0, 0.0, 0.0];
    step_ccd(&mut manual, &[], [0.0; 3], 0.1, 8).unwrap();
    vector_close(manual[0].axis, [1.0, 0.0, 0.0], 1e-15, "manual axis");
    vector_close(
        quaternion_rotate(manual[0].orientation, [0.0, 1.0, 0.0]),
        [1.0, 0.0, 0.0],
        1e-12,
        "manual orientation",
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn rotation_invariance_of_an_oblique_head_on_collision() {
    let gravity = [0.0; 3];
    // Small steps keep the overlap shallow so core segments never cross
    // (crossing cores use a world-axis tie-break for the normal).
    let dt = 1.0 / 240.0;
    let rotation = quaternion_from_axis_angle([1.0, 2.0, 3.0], 0.7).unwrap();
    let rotate = |vector: [f64; 3]| quaternion_rotate(rotation, vector);
    let build = |apply: bool| -> [OrientedCapsuleBody3D; 2] {
        let centers = [[-1.2, 0.0, 0.0], [1.2, 0.0, 0.0]];
        let axes = [
            normalize3([0.3, 1.0, 0.2]).unwrap(),
            normalize3([-0.2, 1.0, 0.4]).unwrap(),
        ];
        let angular = [[0.5, 1.0, 0.2], [-0.3, 0.7, 0.4]];
        let half = [0.7, 0.6];
        let radius = [0.25, 0.3];
        let masses = [1.2, 0.8];
        let velocities = [[40.0, 0.0, 0.0], [-40.0, 0.0, 0.0]];
        let mut result = [body([0.0; 3], [0.0, 1.0, 0.0], 0.5, 0.25, 0.5, 0.2); 2];
        for index in 0..2 {
            let base_orientation = quaternion_from_y_axis(axes[index]);
            let orientation = if apply {
                quaternion_mul(rotation, base_orientation)
            } else {
                base_orientation
            };
            let center = if apply {
                rotate(centers[index])
            } else {
                centers[index]
            };
            let velocity = if apply {
                rotate(velocities[index])
            } else {
                velocities[index]
            };
            let angular_velocity = if apply {
                rotate(angular[index])
            } else {
                angular[index]
            };
            let value = OrientedCapsuleBody3D::new_with_orientation(
                center,
                orientation,
                half[index],
                radius[index],
                masses[index],
                0.45,
                0.2,
            )
            .unwrap();
            result[index] = value;
            result[index].velocity = velocity;
            result[index].angular_velocity = angular_velocity;
        }
        result
    };
    let mut baseline = build(false);
    let mut rotated = build(true);
    for _ in 0..10 {
        step_discrete(&mut baseline, &[], gravity, dt, 16).unwrap();
        step_discrete(&mut rotated, &[], gravity, dt, 16).unwrap();
    }
    for index in 0..2 {
        vector_close(
            rotated[index].center,
            rotate(baseline[index].center),
            1e-9,
            "rotated center",
        );
        vector_close(
            rotated[index].velocity,
            rotate(baseline[index].velocity),
            1e-9,
            "rotated velocity",
        );
        vector_close(
            rotated[index].angular_velocity,
            rotate(baseline[index].angular_velocity),
            1e-9,
            "rotated angular velocity",
        );
        vector_close(
            rotated[index].axis,
            rotate(baseline[index].axis),
            1e-9,
            "rotated axis",
        );
        for local in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
            // Rotating whole space on the left multiplies the orientation
            // quaternion on the left.
            let expected = rotate(quaternion_rotate(baseline[index].orientation, local));
            vector_close(
                quaternion_rotate(rotated[index].orientation, local),
                expected,
                1e-9,
                "rotated orientation",
            );
        }
        assert_eq!(rotated[index].sleeping, baseline[index].sleeping);
    }
    // The oblique contact must actually exchange momentum and spin.
    assert!(baseline[0].velocity[0].abs() < 40.0);
    assert!(
        baseline
            .iter()
            .any(|sample| norm3(sample.angular_velocity) > 0.1),
        "no angular response: {:?}",
        baseline.map(|sample| sample.angular_velocity)
    );
}

#[test]
fn capsule_capsule_and_static_shape_collisions_exchange_momentum() {
    // Two dynamic capsules collide head-on.
    let mut bodies = [
        body([-2.0, 0.5, 0.0], [1.0, 0.0, 0.0], 0.6, 0.25, 0.0, 0.5),
        body([2.0, 0.5, 0.0], [1.0, 0.0, 0.0], 0.6, 0.25, 0.0, 0.5),
    ];
    bodies[0].velocity = [2.0, 0.0, 0.0];
    bodies[1].velocity = [-2.0, 0.0, 0.0];
    for _ in 0..120 {
        step_ccd(&mut bodies, &[], [0.0; 3], 1.0 / 60.0, 10).unwrap();
    }
    assert!(bodies[0].center[0] < bodies[1].center[0]);
    assert!(
        bodies[1].center[0] - bodies[0].center[0] > 1.15,
        "centers={:?} {:?}",
        bodies[0].center,
        bodies[1].center
    );

    // Moving capsule stops on a static sphere (inelastic).
    let sphere = crate::sphere_3d::StaticSphere3D::new([0.0; 3], 0.5, 0.0, 0.5).unwrap();
    let mut hitting_sphere = [body([-2.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.5, 0.25, 0.0, 0.5)];
    hitting_sphere[0].velocity = [2.0, 0.0, 0.0];
    for _ in 0..90 {
        step_oriented_capsules_3d_ccd(
            &mut hitting_sphere,
            &[],
            &[],
            &[],
            &[sphere],
            [0.0; 3],
            1.0 / 60.0,
            10,
        )
        .unwrap();
    }
    assert!(
        hitting_sphere[0].center[0] <= -1.24,
        "capsule entered sphere: {:?}",
        hitting_sphere[0].center
    );
    assert!(hitting_sphere[0].velocity[0] < 0.1);

    // Moving capsule stops on a static capsule.
    let static_capsule =
        StaticOrientedCapsule3D::new([0.0; 3], [0.0, 0.0, 1.0], 0.8, 0.25, 0.0, 0.5).unwrap();
    let mut hitting_capsule = [body([-2.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.5, 0.25, 0.0, 0.5)];
    hitting_capsule[0].velocity = [2.0, 0.0, 0.0];
    for _ in 0..90 {
        step_oriented_capsules_3d_ccd(
            &mut hitting_capsule,
            &[],
            &[],
            &[static_capsule],
            &[],
            [0.0; 3],
            1.0 / 60.0,
            10,
        )
        .unwrap();
    }
    // The static capsule crosses the origin along Z, so the moving capsule's
    // core end stops at the origin: centre x is near 0, never positive.
    assert!(
        hitting_capsule[0].center[0] < -0.98 && hitting_capsule[0].center[0] > -1.05,
        "capsule crossed static capsule: {:?}",
        hitting_capsule[0].center
    );
    assert!(hitting_capsule[0].velocity[0] < 0.1);
}

#[test]
fn oriented_sleep_wakes_on_velocity_or_missing_support() {
    let floor = floor_box(0.0, 0.6);
    let gravity = [0.0, -9.81, 0.0];
    let dt = 1.0 / 60.0;
    let mut bodies = [body([0.0, 2.0, 0.0], [1.0, 0.0, 0.0], 0.6, 0.3, 0.0, 0.6)];
    for _ in 0..320 {
        step_ccd(&mut bodies, &[floor], gravity, dt, 12).unwrap();
    }
    assert!(bodies[0].sleeping);
    let resting_center = bodies[0].center;
    let resting_axis = bodies[0].axis;
    for _ in 0..30 {
        step_ccd(&mut bodies, &[floor], gravity, dt, 12).unwrap();
    }
    vector_close(bodies[0].center, resting_center, 1e-9, "sleeping center");
    vector_close(bodies[0].axis, resting_axis, 1e-9, "sleeping axis");

    bodies[0].set_angular_velocity([0.0, 0.0, 2.0]).unwrap();
    assert!(!bodies[0].sleeping);
    step_ccd(&mut bodies, &[floor], gravity, dt, 12).unwrap();
    assert!(
        norm3(sub3(bodies[0].axis, resting_axis)) > 0.005,
        "axis did not change after waking: {:?}",
        bodies[0].axis
    );

    // Put it back to sleep, then remove the floor: it wakes and falls.
    for _ in 0..320 {
        step_ccd(&mut bodies, &[floor], gravity, dt, 12).unwrap();
    }
    assert!(bodies[0].sleeping);
    step_ccd(&mut bodies, &[], gravity, dt, 12).unwrap();
    assert!(!bodies[0].sleeping, "unsupported body stayed asleep");
    let before = bodies[0].center[1];
    step_ccd(&mut bodies, &[], gravity, dt, 12).unwrap();
    assert!(bodies[0].center[1] < before, "woken body did not fall");

    // External impulses also wake a sleeping body.
    bodies[0].sleeping = true;
    bodies[0].apply_impulse([0.0, 1.0, 0.0]).unwrap();
    assert!(!bodies[0].sleeping);
}

#[test]
fn discrete_mode_resolves_rotated_overlap() {
    let floor = floor_box(0.0, 0.6);
    let mut bodies = [body([0.0, 2.0, 0.0], [0.86, 0.5, 0.0], 0.6, 0.25, 0.0, 0.6)];
    for _ in 0..240 {
        step_discrete(&mut bodies, &[floor], [0.0, -9.81, 0.0], 1.0 / 60.0, 12).unwrap();
    }
    assert!(
        (bodies[0].center[1] - 0.25).abs() < 0.04,
        "center={:?}",
        bodies[0].center
    );
    assert!(bodies[0].axis[1].abs() < 0.05, "axis={:?}", bodies[0].axis);
    assert!(bodies[0].sleeping);
}

#[test]
fn stepped_scene_is_bitwise_deterministic() {
    let run = || -> Vec<OrientedCapsuleBody3D> {
        let floor = floor_box(0.0, 0.7);
        let wall = StaticOrientedBox3D::new(
            [3.0, 1.0, 0.0],
            [0.25, 1.0, 2.0],
            [0.0, 0.0, 0.0, 1.0],
            0.0,
            0.2,
        )
        .unwrap();
        let post =
            StaticOrientedCapsule3D::new([-2.0, 1.0, 1.0], [0.0, 1.0, 0.0], 0.8, 0.25, 0.0, 0.4)
                .unwrap();
        let ball = crate::sphere_3d::StaticSphere3D::new([0.0, 1.0, 2.0], 0.4, 0.0, 0.4).unwrap();
        let mut bodies = vec![
            body([0.0, 2.0, 0.0], [1.0, 0.3, 0.0], 0.6, 0.3, 0.0, 0.6),
            body([0.4, 3.2, 0.3], [0.2, 1.0, 0.1], 0.5, 0.25, 0.4, 0.5),
            body([2.0, 2.0, -0.5], [1.0, 0.0, 0.0], 0.7, 0.2, 0.2, 0.4),
            body([-1.0, 2.5, 0.5], [0.0, 0.0, 1.0], 0.5, 0.3, 0.0, 0.6),
        ];
        bodies[0].velocity = [1.0, 0.0, 0.0];
        bodies[1].angular_velocity = [1.5, 0.5, 0.0];
        bodies[2].velocity = [-2.0, 0.0, 0.4];
        bodies[3].angular_velocity = [0.0, 1.0, 0.5];
        for _ in 0..120 {
            step_oriented_capsules_3d_ccd(
                &mut bodies,
                &[floor],
                &[wall],
                &[post],
                &[ball],
                [0.0, -9.81, 0.0],
                1.0 / 60.0,
                10,
            )
            .unwrap();
        }
        bodies
    };
    assert_eq!(run(), run());
}

#[test]
#[allow(clippy::too_many_lines)]
fn capacity_and_validation_errors_leave_inputs_unchanged() {
    let mut bodies = [body([0.0, 1.0, 0.0], [0.0, 1.0, 0.0], 0.5, 0.3, 0.0, 0.5)];
    let before = bodies;
    assert_eq!(
        step_ccd(&mut bodies, &[], [0.0, -9.81, 0.0], 0.0, 8),
        Err(OrientedCapsule3dError::InvalidConfig)
    );
    assert_eq!(
        step_ccd(&mut bodies, &[], [0.0, -9.81, 0.0], -0.1, 8),
        Err(OrientedCapsule3dError::InvalidConfig)
    );
    assert_eq!(
        step_ccd(&mut bodies, &[], [0.0, -9.81, 0.0], 1.5, 8),
        Err(OrientedCapsule3dError::InvalidConfig)
    );
    assert_eq!(
        step_ccd(&mut bodies, &[], [0.0, -9.81, 0.0], 1.0 / 60.0, 0),
        Err(OrientedCapsule3dError::InvalidConfig)
    );
    assert_eq!(
        step_ccd(&mut bodies, &[], [0.0, -9.81, 0.0], 1.0 / 60.0, 65),
        Err(OrientedCapsule3dError::InvalidConfig)
    );
    assert_eq!(
        step_ccd(&mut bodies, &[], [f64::NAN, 0.0, 0.0], 1.0 / 60.0, 8),
        Err(OrientedCapsule3dError::InvalidConfig)
    );
    assert_body_snapshot(&bodies, &before);

    let make_valid = || body([0.0, 1.0, 0.0], [0.0, 1.0, 0.0], 0.5, 0.3, 0.0, 0.5);
    let invalid_bodies: Vec<fn(&mut OrientedCapsuleBody3D)> = vec![
        |b| b.center[0] = f64::NAN,
        |b| b.velocity[1] = f64::INFINITY,
        |b| b.axis = [0.0; 3],
        |b| b.axis = [0.0, 2.0, 0.0],
        |b| b.angular_velocity[2] = f64::NAN,
        |b| b.orientation = [0.0; 4],
        |b| b.half_segment = -1.0,
        |b| b.radius = 0.0,
        |b| b.mass = 0.0,
        |b| b.friction = -0.5,
    ];
    for mutate in invalid_bodies {
        let mut candidate = [make_valid()];
        mutate(&mut candidate[0]);
        let snapshot = candidate;
        assert_eq!(
            step_ccd(&mut candidate, &[], [0.0, -9.81, 0.0], 1.0 / 60.0, 8),
            Err(OrientedCapsule3dError::InvalidBody),
            "invalid body accepted: {:?}",
            candidate[0]
        );
        assert_body_snapshot(&candidate, &snapshot);
    }

    // Invalid statics of every kind are rejected before any body is modified.
    let mut ok = [make_valid()];
    let snapshot = ok;
    let mut bad_box = StaticBox3D::new([0.0, -0.5, 0.0], [5.0, 0.5, 5.0], 0.0, 0.5).unwrap();
    bad_box.half_extents[0] = 0.0;
    assert_eq!(
        step_ccd(&mut ok, &[bad_box], [0.0, -9.81, 0.0], 1.0 / 60.0, 8),
        Err(OrientedCapsule3dError::InvalidBody)
    );
    assert_body_snapshot(&ok, &snapshot);
    let mut bad_oriented =
        StaticOrientedBox3D::axis_aligned([0.0, 0.0, 0.0], [1.0; 3], 0.0, 0.5).unwrap();
    bad_oriented.orientation = [0.0, 0.0, 0.0, 0.2];
    assert_eq!(
        step_oriented_capsules_3d(
            &mut ok,
            &[],
            &[bad_oriented],
            &[],
            &[],
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            8
        ),
        Err(OrientedCapsule3dError::InvalidBody)
    );
    assert_body_snapshot(&ok, &snapshot);
    let mut bad_capsule =
        StaticOrientedCapsule3D::new([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.5, 0.3, 0.0, 0.5).unwrap();
    bad_capsule.axis = [0.0, 0.0, 0.0];
    assert_eq!(
        step_oriented_capsules_3d(
            &mut ok,
            &[],
            &[],
            &[bad_capsule],
            &[],
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            8
        ),
        Err(OrientedCapsule3dError::InvalidBody)
    );
    assert_body_snapshot(&ok, &snapshot);
    let mut bad_sphere =
        crate::sphere_3d::StaticSphere3D::new([0.0, 0.0, 0.0], 0.5, 0.0, 0.5).unwrap();
    bad_sphere.radius = -1.0;
    assert_eq!(
        step_oriented_capsules_3d(
            &mut ok,
            &[],
            &[],
            &[],
            &[bad_sphere],
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            8
        ),
        Err(OrientedCapsule3dError::InvalidBody)
    );
    assert_body_snapshot(&ok, &snapshot);

    // Overflowing motion is rejected without publishing partial state.
    let mut huge = [make_valid()];
    huge[0].center = [1e308, 0.0, 0.0];
    huge[0].velocity = [1e308, 0.0, 0.0];
    let snapshot = huge;
    assert_eq!(
        step_ccd(&mut huge, &[], [0.0; 3], 1.0, 8),
        Err(OrientedCapsule3dError::InvalidBody)
    );
    assert_body_snapshot(&huge, &snapshot);

    // Capacity: too many bodies or statics of one kind.
    let mut too_many: Vec<OrientedCapsuleBody3D> =
        (0..=MAX_BODIES_3D).map(|_| make_valid()).collect();
    assert_eq!(
        step_ccd(&mut too_many, &[], [0.0; 3], 1.0 / 60.0, 8),
        Err(OrientedCapsule3dError::Capacity)
    );
    let too_many_boxes: Vec<StaticBox3D> = (0..=MAX_BODIES_3D)
        .map(|_| StaticBox3D::new([0.0, 0.0, 0.0], [1.0; 3], 0.0, 0.5).unwrap())
        .collect();
    let mut one = [make_valid()];
    let snapshot = one;
    assert_eq!(
        step_ccd(&mut one, &too_many_boxes, [0.0; 3], 1.0 / 60.0, 8),
        Err(OrientedCapsule3dError::Capacity)
    );
    assert_body_snapshot(&one, &snapshot);
    let too_many_oriented: Vec<StaticOrientedBox3D> = (0..=MAX_BODIES_3D)
        .map(|_| StaticOrientedBox3D::axis_aligned([0.0; 3], [1.0; 3], 0.0, 0.5).unwrap())
        .collect();
    assert_eq!(
        step_oriented_capsules_3d(
            &mut one,
            &[],
            &too_many_oriented,
            &[],
            &[],
            [0.0; 3],
            1.0 / 60.0,
            8
        ),
        Err(OrientedCapsule3dError::Capacity)
    );
    let too_many_capsules: Vec<StaticOrientedCapsule3D> = (0..=MAX_BODIES_3D)
        .map(|_| {
            StaticOrientedCapsule3D::new([0.0; 3], [0.0, 1.0, 0.0], 0.5, 0.3, 0.0, 0.5).unwrap()
        })
        .collect();
    assert_eq!(
        step_oriented_capsules_3d(
            &mut one,
            &[],
            &[],
            &too_many_capsules,
            &[],
            [0.0; 3],
            1.0 / 60.0,
            8
        ),
        Err(OrientedCapsule3dError::Capacity)
    );
    let too_many_spheres: Vec<crate::sphere_3d::StaticSphere3D> = (0..=MAX_BODIES_3D)
        .map(|_| crate::sphere_3d::StaticSphere3D::new([0.0; 3], 0.5, 0.0, 0.5).unwrap())
        .collect();
    assert_eq!(
        step_oriented_capsules_3d(
            &mut one,
            &[],
            &[],
            &[],
            &too_many_spheres,
            [0.0; 3],
            1.0 / 60.0,
            8
        ),
        Err(OrientedCapsule3dError::Capacity)
    );
    assert_body_snapshot(&one, &snapshot);
}
