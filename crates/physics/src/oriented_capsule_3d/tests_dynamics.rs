//! Body-level inertia, impulse, torque, orientation and validation tests.
use super::*;

fn body(center: [f64; 3], axis: [f64; 3], half_segment: f64, radius: f64) -> OrientedCapsuleBody3D {
    OrientedCapsuleBody3D::new(center, axis, half_segment, radius, 2.0, 0.0, 0.5).unwrap()
}

fn vector_close(a: [f64; 3], b: [f64; 3], tolerance: f64, label: &str) {
    for axis in 0..3 {
        assert!(
            (a[axis] - b[axis]).abs() <= tolerance,
            "{label}: axis {axis}: {a:?} vs {b:?}"
        );
    }
}

fn matrix_apply(matrix: [[f64; 3]; 3], vector: [f64; 3]) -> [f64; 3] {
    [
        matrix[0][0] * vector[0] + matrix[0][1] * vector[1] + matrix[0][2] * vector[2],
        matrix[1][0] * vector[0] + matrix[1][1] * vector[1] + matrix[1][2] * vector[2],
        matrix[2][0] * vector[0] + matrix[2][1] * vector[1] + matrix[2][2] * vector[2],
    ]
}

#[test]
fn body_inertia_tensors_and_angular_momentum_match_closed_forms() {
    let mut sample = body([1.0, 2.0, 3.0], [0.0, 1.0, 0.0], 0.8, 0.4);
    let inertia = capsule_inertia_3d(2.0, 0.8, 0.4);
    assert_eq!(sample.inertia(), inertia);
    let inverse = sample.inverse_inertia();
    assert!((inverse.axial * inertia.axial - 1.0).abs() < 1e-15);
    assert!((inverse.perpendicular * inertia.perpendicular - 1.0).abs() < 1e-15);

    // Axis +Y: tensor is diagonal with I_perp on X/Z and I_axial on Y.
    let tensor = sample.inertia_tensor();
    assert!((tensor[0][0] - inertia.perpendicular).abs() < 1e-15);
    assert!((tensor[1][1] - inertia.axial).abs() < 1e-15);
    assert!((tensor[2][2] - inertia.perpendicular).abs() < 1e-15);
    assert!(tensor[0][1].abs() < 1e-15 && tensor[1][2].abs() < 1e-15);
    let inverse_tensor = sample.inverse_inertia_tensor();
    assert!((inverse_tensor[0][0] - inverse.perpendicular).abs() < 1e-15);
    assert!((inverse_tensor[1][1] - inverse.axial).abs() < 1e-15);
    assert!((inverse_tensor[2][2] - inverse.perpendicular).abs() < 1e-15);

    // Angular momentum and point velocity use the world tensor.
    let omega = [1.0, 2.0, 3.0];
    sample.angular_velocity = omega;
    let momentum = sample.angular_momentum();
    vector_close(
        momentum,
        [
            inertia.perpendicular * omega[0],
            inertia.axial * omega[1],
            inertia.perpendicular * omega[2],
        ],
        1e-14,
        "angular momentum",
    );
    let arm = [0.3, -0.2, 0.5];
    sample_motion(&sample, omega, arm);

    // Arbitrary tilted axis: tensor maps the axis to I_axial*axis and any
    // perpendicular direction to I_perp*perp; inverse_apply matches the inverse
    // tensor matrix.
    let tilted = body([0.0; 3], [1.0, 2.0, 3.0], 0.6, 0.35);
    let axis = tilted.axis;
    let tensor = tilted.inertia_tensor();
    let inertia = tilted.inertia();
    vector_close(
        matrix_apply(tensor, axis),
        scale3(axis, inertia.axial),
        1e-12,
        "tilted axis",
    );
    let perpendicular = canonical_perpendicular(axis);
    vector_close(
        matrix_apply(tensor, perpendicular),
        scale3(perpendicular, inertia.perpendicular),
        1e-12,
        "tilted perpendicular",
    );
    let probe = [0.7, -0.4, 1.1];
    let inverse_matrix = tilted.inverse_inertia_tensor();
    vector_close(
        tilted.inverse_inertia_apply(probe),
        matrix_apply(inverse_matrix, probe),
        1e-12,
        "inverse apply vs matrix",
    );
    vector_close(
        matrix_apply(tensor, tilted.inverse_inertia_apply(probe)),
        probe,
        1e-12,
        "inverse roundtrip",
    );
    vector_close(
        capsule_inverse_inertia_apply(2.0, 0.6, 0.35, axis, probe),
        tilted.inverse_inertia_apply(probe),
        1e-12,
        "free inverse helper",
    );
    let tensor_helper = capsule_inertia_tensor_3d(2.0, 0.6, 0.35, axis);
    vector_close(
        matrix_apply(tensor_helper, probe),
        matrix_apply(tensor, probe),
        1e-12,
        "free tensor helper",
    );
    let inverse_tensor_helper = capsule_inverse_inertia_tensor_3d(2.0, 0.6, 0.35, axis);
    vector_close(
        matrix_apply(inverse_tensor_helper, probe),
        matrix_apply(inverse_matrix, probe),
        1e-12,
        "free inverse tensor helper",
    );
}

/// Helper checking point velocity against `v + omega x r` for a body at rest.
fn sample_motion(sample: &OrientedCapsuleBody3D, omega: [f64; 3], arm: [f64; 3]) {
    let mut moving = *sample;
    moving.angular_velocity = omega;
    moving.velocity = [0.5, -0.25, 1.0];
    let point = add3(moving.center, arm);
    let expected = add3(moving.velocity, cross3(omega, arm));
    vector_close(
        moving.point_velocity(point),
        expected,
        1e-15,
        "point velocity",
    );
}

#[test]
fn impulses_and_torques_drive_linear_and_angular_state() {
    let mut linear = body([0.0; 3], [0.0, 1.0, 0.0], 1.0, 0.5);
    linear.sleeping = true;
    linear.apply_impulse([2.0, 0.0, 0.0]).unwrap();
    assert!(!linear.sleeping);
    vector_close(linear.velocity, [1.0, 0.0, 0.0], 1e-15, "linear impulse");
    assert_eq!(linear.angular_velocity, [0.0; 3]);

    let inertia = capsule_inertia_3d(2.0, 1.0, 0.5);
    assert!((inertia.axial - inertia.perpendicular).abs() > 1e-3);

    // Off-centre impulse with a torque parallel to the symmetry axis.
    let mut axial = body([0.0; 3], [0.0, 1.0, 0.0], 1.0, 0.5);
    axial.sleeping = true;
    axial
        .apply_impulse_at_point([0.0, 0.0, 2.0], [1.0, 0.0, 0.0])
        .unwrap();
    assert!(!axial.sleeping);
    vector_close(axial.velocity, [0.0, 0.0, 1.0], 1e-15, "axial v");
    vector_close(
        axial.angular_velocity,
        [0.0, -2.0 / inertia.axial, 0.0],
        1e-14,
        "axial omega",
    );

    // Off-centre impulse with a torque perpendicular to the symmetry axis.
    let mut perpendicular = body([0.0; 3], [0.0, 1.0, 0.0], 1.0, 0.5);
    perpendicular
        .apply_impulse_at_point([0.0, 2.0, 0.0], [1.0, 0.0, 0.0])
        .unwrap();
    vector_close(perpendicular.velocity, [0.0, 1.0, 0.0], 1e-15, "perp v");
    vector_close(
        perpendicular.angular_velocity,
        [0.0, 0.0, 2.0 / inertia.perpendicular],
        1e-14,
        "perp omega",
    );

    // Angular impulse and torque use the axisymmetric inverse tensor.
    let mut spin = body([0.0; 3], [0.0, 1.0, 0.0], 1.0, 0.5);
    spin.sleeping = true;
    spin.apply_angular_impulse([0.0, 3.0, 0.0]).unwrap();
    assert!(!spin.sleeping);
    vector_close(
        spin.angular_velocity,
        [0.0, 3.0 / inertia.axial, 0.0],
        1e-14,
        "axis angular impulse",
    );
    spin.apply_angular_impulse([4.0, 0.0, 0.0]).unwrap();
    vector_close(
        spin.angular_velocity,
        [4.0 / inertia.perpendicular, 3.0 / inertia.axial, 0.0],
        1e-14,
        "combined angular impulse",
    );
    let mut torqued = body([0.0; 3], [0.0, 1.0, 0.0], 1.0, 0.5);
    torqued.sleeping = true;
    torqued.apply_torque([0.0, 0.0, 2.0], 0.5).unwrap();
    assert!(!torqued.sleeping);
    vector_close(
        torqued.angular_velocity,
        [0.0, 0.0, 1.0 / inertia.perpendicular],
        1e-14,
        "torque",
    );
    torqued.apply_torque([0.0, 4.0, 0.0], 0.25).unwrap();
    vector_close(
        torqued.angular_velocity,
        [0.0, 1.0 / inertia.axial, 1.0 / inertia.perpendicular],
        1e-14,
        "combined torque",
    );
}

#[test]
fn off_center_impulse_matches_world_tensor_formula_for_tilted_axis() {
    let mut sample = body([0.5, -1.0, 2.0], [1.0, 2.0, 3.0], 0.7, 0.3);
    let arm = [0.2, 0.4, -0.3];
    let point = add3(sample.center, arm);
    let impulse = [1.5, -2.0, 0.75];
    let before = sample;
    sample.apply_impulse_at_point(impulse, point).unwrap();
    assert!(!sample.sleeping);
    let expected_velocity = add3(before.velocity, scale3(impulse, before.mass.recip()));
    let expected_angular = add3(
        before.angular_velocity,
        before.inverse_inertia_apply(cross3(arm, impulse)),
    );
    vector_close(sample.velocity, expected_velocity, 1e-15, "tilted v");
    vector_close(
        sample.angular_velocity,
        expected_angular,
        1e-14,
        "tilted omega",
    );
    // The tensor formula applied to the angular impulse matches the increment.
    let angular_impulse = cross3(arm, impulse);
    let tensor = before.inertia_tensor();
    let expected_delta = matrix_apply(before.inverse_inertia_tensor(), angular_impulse);
    vector_close(
        sample.angular_velocity,
        add3(before.angular_velocity, expected_delta),
        1e-14,
        "tensor delta",
    );
    vector_close(
        matrix_apply(tensor, expected_delta),
        angular_impulse,
        1e-12,
        "tensor roundtrip",
    );
}

#[test]
fn orientation_integration_rotates_axis_and_preserves_axial_spin() {
    let identity = quaternion_from_y_axis([0.0, 1.0, 0.0]);
    assert_eq!(identity, [0.0, 0.0, 0.0, 1.0]);

    // Rotate about +Z by 0.5 rad: +Y goes to (-sin, cos, 0).
    let rotated = integrate_quaternion(identity, [0.0, 0.0, 2.0], 0.25).unwrap();
    let axis = quaternion_axis(rotated);
    let expected = [-(0.5_f64).sin(), (0.5_f64).cos(), 0.0];
    vector_close(axis, expected, 1e-15, "z rotation axis");
    // Orientation is unit and maps local Y to the axis.
    assert!((quaternion_length(rotated) - 1.0).abs() < 1e-15);
    vector_close(
        quaternion_rotate(rotated, [0.0, 1.0, 0.0]),
        axis,
        1e-15,
        "q axis",
    );

    // Rotate about +Y (the symmetry axis): the axis stays +Y but the body
    // spins about it (local X turns by the rotation angle).
    let spun = integrate_quaternion(identity, [0.0, 3.0, 0.0], 0.5).unwrap();
    vector_close(quaternion_axis(spun), [0.0, 1.0, 0.0], 1e-15, "spin axis");
    vector_close(
        quaternion_rotate(spun, [1.0, 0.0, 0.0]),
        [(1.5_f64).cos(), 0.0, -(1.5_f64).sin()],
        1e-15,
        "spin x",
    );

    // Exact exponential: two half steps equal one full step.
    let half_a = integrate_quaternion(identity, [1.0, 2.0, 3.0], 0.25).unwrap();
    let half_b = integrate_quaternion(half_a, [1.0, 2.0, 3.0], 0.25).unwrap();
    let full = integrate_quaternion(identity, [1.0, 2.0, 3.0], 0.5).unwrap();
    vector_close(
        quaternion_axis(half_b),
        quaternion_axis(full),
        1e-12,
        "split rotation",
    );
    // Zero angular velocity leaves the orientation untouched.
    assert_eq!(
        integrate_quaternion(rotated, [0.0; 3], 0.5).unwrap(),
        rotated
    );
    // Non-finite rotation is rejected.
    assert!(integrate_quaternion(identity, [f64::INFINITY, 0.0, 0.0], 0.5).is_none());
}

#[test]
fn set_axis_set_orientation_and_wake_behaviour_stay_consistent() {
    let mut sample = body([0.0; 3], [0.0, 1.0, 0.0], 1.0, 0.5);
    sample.sleeping = true;
    sample.set_axis([2.0, 0.0, 0.0]).unwrap();
    assert!(!sample.sleeping);
    assert_eq!(sample.axis, [1.0, 0.0, 0.0]);
    vector_close(
        quaternion_rotate(sample.orientation, [0.0, 1.0, 0.0]),
        sample.axis,
        1e-15,
        "set_axis orientation",
    );

    sample.sleeping = true;
    let q = quaternion_from_axis_angle([0.0, 0.0, 1.0], 0.5).unwrap();
    sample.set_orientation(q).unwrap();
    assert!(!sample.sleeping);
    vector_close(
        sample.axis,
        [-(0.5_f64).sin(), (0.5_f64).cos(), 0.0],
        1e-15,
        "set_orientation axis",
    );
    for component in 0..4 {
        assert!((sample.orientation[component] - q[component]).abs() < 1e-15);
    }

    sample.sleeping = true;
    sample.set_velocity([1.0, 2.0, 3.0]).unwrap();
    assert!(!sample.sleeping);
    assert_eq!(sample.velocity, [1.0, 2.0, 3.0]);
    sample.sleeping = true;
    sample.set_angular_velocity([-1.0, 0.0, 2.0]).unwrap();
    assert!(!sample.sleeping);
    assert_eq!(sample.angular_velocity, [-1.0, 0.0, 2.0]);

    // Constructor from an explicit orientation derives the axis.
    let with_orientation =
        OrientedCapsuleBody3D::new_with_orientation([0.0; 3], q, 0.5, 0.25, 1.0, 0.0, 0.5).unwrap();
    vector_close(
        with_orientation.axis,
        sample.axis,
        1e-15,
        "new_with_orientation",
    );
    assert!(
        OrientedCapsuleBody3D::new_with_orientation([0.0; 3], [0.0; 4], 0.5, 0.25, 1.0, 0.0, 0.5)
            .is_err()
    );

    // sleep speed uses the linear speed or rim speed.
    let mut sleeper = body([0.0; 3], [0.0, 1.0, 0.0], 1.0, 0.5);
    sleeper.velocity = [3.0, 0.0, 0.0];
    assert!((sleeper.sleep_speed() - 3.0).abs() < 1e-15);
    sleeper.velocity = [0.0; 3];
    sleeper.angular_velocity = [0.0, 0.0, 5.0];
    assert!((sleeper.sleep_radius() - 1.5).abs() < 1e-15);
    assert!((sleeper.sleep_speed() - 7.5).abs() < 1e-15);
}

#[test]
fn invalid_impulse_inputs_and_nonfinite_results_leave_the_body_unchanged() {
    let mut sample = body([1.0, 2.0, 3.0], [0.0, 1.0, 0.0], 1.0, 0.5);
    sample.velocity = [0.5, 0.0, 0.0];
    sample.angular_velocity = [0.0, 1.0, 0.0];
    let before = sample;
    let errors = [
        sample.apply_impulse([f64::NAN, 0.0, 0.0]),
        sample.apply_impulse([f64::INFINITY, 0.0, 0.0]),
        sample.apply_impulse_at_point([1.0, 0.0, 0.0], [f64::NAN, 0.0, 0.0]),
        sample.apply_angular_impulse([f64::NAN, 0.0, 0.0]),
        sample.apply_torque([f64::NAN, 0.0, 0.0], 0.1),
        sample.apply_torque([1.0, 0.0, 0.0], 0.0),
        sample.apply_torque([1.0, 0.0, 0.0], -0.1),
        sample.apply_torque([1.0, 0.0, 0.0], f64::NAN),
        sample.set_angular_velocity([f64::INFINITY, 0.0, 0.0]),
        sample.set_velocity([0.0, f64::NAN, 0.0]),
        sample.set_axis([0.0; 3]),
        sample.set_axis([f64::NAN, 1.0, 0.0]),
        sample.set_orientation([0.0; 4]),
        sample.set_orientation([f64::NAN, 0.0, 0.0, 1.0]),
    ];
    for result in errors {
        assert!(result.is_err());
    }
    assert_eq!(sample, before);

    // Overflowing state is rejected without publishing the bad value.
    let mut huge = body([0.0; 3], [0.0, 1.0, 0.0], 1.0, 0.5);
    huge.velocity = [1.5e308, 0.0, 0.0];
    let before = huge;
    assert!(huge.apply_impulse([1e308, 0.0, 0.0]).is_err());
    assert_eq!(huge, before);
    assert!(
        huge.apply_impulse_at_point([1e308, 1e308, 0.0], [1.0, 0.0, 0.0])
            .is_err()
    );
    assert_eq!(huge, before);
}

#[test]
fn body_validation_rejects_malformed_state() {
    let valid = body([0.0; 3], [0.0, 1.0, 0.0], 1.0, 0.5);
    assert!(valid.valid());
    let mutations: Vec<fn(&mut OrientedCapsuleBody3D)> = vec![
        |b| b.center[0] = f64::NAN,
        |b| b.velocity[1] = f64::INFINITY,
        |b| b.angular_velocity[2] = f64::NAN,
        |b| b.axis = [0.0; 3],
        |b| b.axis = [0.0, 2.0, 0.0],
        |b| b.half_segment = -0.1,
        |b| b.half_segment = f64::NAN,
        |b| b.radius = 0.0,
        |b| b.radius = f64::NAN,
        |b| b.orientation = [0.0; 4],
        |b| b.orientation = [0.0, 0.0, 0.0, 2.0],
        |b| b.mass = 0.0,
        |b| b.mass = f64::INFINITY,
        |b| b.restitution = 1.5,
        |b| b.friction = -0.1,
    ];
    for mutate in mutations {
        let mut sample = valid;
        mutate(&mut sample);
        assert!(!sample.valid(), "mutation accepted: {sample:?}");
    }
    assert!(OrientedCapsuleBody3D::new([0.0; 3], [0.0; 3], 1.0, 0.5, 1.0, 0.0, 0.5).is_err());
    assert!(
        OrientedCapsuleBody3D::new([0.0; 3], [0.0, 1.0, 0.0], 1.0, 0.5, 0.0, 0.0, 0.5).is_err()
    );
    assert!(
        OrientedCapsuleBody3D::new([0.0; 3], [0.0, 1.0, 0.0], 1.0, 0.5, 1.0, 1.1, 0.5).is_err()
    );
    assert!(
        OrientedCapsuleBody3D::new([0.0; 3], [0.0, 1.0, 0.0], 1.0, 0.5, 1.0, 0.0, -1.0).is_err()
    );
    assert!(
        OrientedCapsuleBody3D::new([f64::NAN; 3], [0.0, 1.0, 0.0], 1.0, 0.5, 1.0, 0.0, 0.5)
            .is_err()
    );
}
