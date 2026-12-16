use super::geometry::{SatFeature3, sat_best_axis};
use super::*;
use crate::math::{cross, dot, mat3_mul, norm, scale, sub};
use crate::rigid_3d::{Aabb3, Body3D, StaticBox3D};

mod capsule_scene;
mod dynamics;
mod randomized;
mod scene;

fn floor(restitution: f64, friction: f64) -> StaticObb3D {
    StaticObb3D::new([0.0, -0.5, 0.0], [20.0, 0.5, 20.0], restitution, friction).unwrap()
}

fn quat_x(angle: f64) -> [f64; 4] {
    quat_from_axis_angle([1.0, 0.0, 0.0], angle).unwrap()
}

fn quat_y(angle: f64) -> [f64; 4] {
    quat_from_axis_angle([0.0, 1.0, 0.0], angle).unwrap()
}

fn quat_z(angle: f64) -> [f64; 4] {
    quat_from_axis_angle([0.0, 0.0, 1.0], angle).unwrap()
}

fn assert_close(actual: f64, expected: f64, tolerance: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{what}: {actual} vs {expected} (tolerance {tolerance})"
    );
}

fn assert_vec3_close(actual: [f64; 3], expected: [f64; 3], tolerance: f64, what: &str) {
    for axis in 0..3 {
        assert_close(actual[axis], expected[axis], tolerance, what);
    }
}

fn body_bits(body: &ObbBody3D) -> Vec<u64> {
    let mut bits = Vec::new();
    for value in body
        .center
        .iter()
        .chain(body.velocity.iter())
        .chain(body.half_extents.iter())
        .chain(body.orientation.iter())
        .chain(body.angular_velocity.iter())
        .chain([body.mass, body.restitution, body.friction].iter())
    {
        bits.push(value.to_bits());
    }
    bits.push(u64::from(body.sleeping));
    bits
}

fn scene_bits(bodies: &[ObbBody3D]) -> Vec<u64> {
    bodies.iter().flat_map(body_bits).collect()
}

#[test]
#[allow(clippy::too_many_lines)]
fn quaternion_and_obb_rotation_helpers_match_closed_forms() {
    let identity = quat_identity();
    assert_eq!(identity, [0.0, 0.0, 0.0, 1.0]);
    assert!(quat_is_unit(identity));
    assert_vec3_close(
        quat_rotate(identity, [1.0, 2.0, 3.0]),
        [1.0, 2.0, 3.0],
        1e-15,
        "identity rotate",
    );

    let q = quat_mul(quat_z(0.3), quat_y(0.5));
    let v = [0.4, -1.2, 0.7];
    let composed = quat_rotate(q, v);
    let sequential = quat_rotate(quat_z(0.3), quat_rotate(quat_y(0.5), v));
    assert_vec3_close(composed, sequential, 1e-15, "quaternion composition");
    assert!(quat_is_unit(q));
    assert_vec3_close(
        quat_rotate(quat_conjugate(q), composed),
        v,
        1e-12,
        "conjugate rotation",
    );

    assert_eq!(quat_normalize([0.0, 0.0, 0.0, 2.0]), Some(identity));
    assert!(quat_normalize([0.0; 4]).is_none());
    assert!(quat_normalize([f64::NAN, 0.0, 0.0, 1.0]).is_none());
    assert!(quat_from_axis_angle([0.0; 3], 1.0).is_none());
    assert!(quat_from_axis_angle([1.0, 0.0, 0.0], f64::NAN).is_none());
    assert_eq!(quat_from_axis_angle([0.0, 0.0, 1.0], 0.0), Some(identity));

    let half_turn = quat_from_axis_angle([0.0, 0.0, 1.0], std::f64::consts::PI).unwrap();
    assert_vec3_close(
        quat_rotate(half_turn, [1.0, 0.0, 0.0]),
        [-1.0, 0.0, 0.0],
        1e-12,
        "half turn",
    );
    assert_close(
        quat_angle_between(identity, quat_z(0.4)),
        0.4,
        1e-12,
        "angle between",
    );
    assert_close(
        quat_angle_between(identity, quat_z(-0.4)),
        0.4,
        1e-12,
        "sign-invariant angle",
    );
    assert_close(
        quat_angle_between(quat_z(0.4), quat_z(-0.4)),
        0.8,
        1e-12,
        "relative angle",
    );
    let negated = quat_z(0.4).map(|value| -value);
    assert_close(
        quat_angle_between(quat_z(0.4), negated),
        0.0,
        1e-12,
        "double cover",
    );

    let advanced = advance_orientation(identity, [0.0, 0.0, 2.0], 0.25).expect("advance");
    assert_close(
        quat_angle_between(advanced, quat_z(0.5)),
        0.0,
        1e-12,
        "advance half angle",
    );
    let twice = advance_orientation(advanced, [0.0, 0.0, 2.0], 0.25).expect("advance twice");
    assert_close(
        quat_angle_between(twice, quat_z(1.0)),
        0.0,
        1e-12,
        "advance twice",
    );
    assert_eq!(advance_orientation(identity, [0.0; 3], 0.5), Some(identity));
    assert!(advance_orientation(identity, [f64::NAN, 0.0, 0.0], 0.5).is_none());

    let obb = Obb3::new([1.0, -2.0, 0.5], [0.5, 0.25, 0.4], q);
    assert!(obb.valid());
    let axes = obb.axes();
    for left in 0..3 {
        for right in 0..3 {
            let expected = if left == right { 1.0 } else { 0.0 };
            assert_close(
                dot(axes[left], axes[right]),
                expected,
                1e-12,
                "orthonormal axes",
            );
        }
    }
    assert_vec3_close(cross(axes[0], axes[1]), axes[2], 1e-12, "right-handed axes");
    assert_vec3_close(axes[0], quat_rotate(q, [1.0, 0.0, 0.0]), 1e-15, "x axis");
    assert_vec3_close(axes[1], quat_rotate(q, [0.0, 1.0, 0.0]), 1e-15, "y axis");
    assert_vec3_close(axes[2], quat_rotate(q, [0.0, 0.0, 1.0]), 1e-15, "z axis");

    // Vertices: binary order and exact local offsets.
    let vertices = obb.vertices();
    for (mask, vertex) in vertices.iter().enumerate() {
        let local = [
            if mask & 1 != 0 { 0.5 } else { -0.5 },
            if mask & 2 != 0 { 0.25 } else { -0.25 },
            if mask & 4 != 0 { 0.4 } else { -0.4 },
        ];
        let expected = obb.local_to_world(local);
        assert_vec3_close(*vertex, expected, 1e-12, "vertex");
        assert_vec3_close(
            obb.world_to_local(*vertex),
            local,
            1e-12,
            "local round trip",
        );
    }

    // Enclosing AABB matches the rotated half extents and contains every vertex.
    let aabb = obb.aabb();
    assert_vec3_close(aabb.center, obb.center, 0.0, "aabb center");
    for vertex in vertices {
        for axis in 0..3 {
            assert!(vertex[axis] >= aabb.center[axis] - aabb.half_extents[axis] - 1e-12);
            assert!(vertex[axis] <= aabb.center[axis] + aabb.half_extents[axis] + 1e-12);
        }
    }
    let square = Obb3::from_axis_angle(
        [0.0; 3],
        [0.5; 3],
        [0.0, 0.0, 1.0],
        std::f64::consts::FRAC_PI_4,
    )
    .expect("square");
    let square_aabb = square.aabb();
    let expected_xy = (0.5 + 0.5) / 2.0_f64.sqrt();
    assert_close(
        square_aabb.half_extents[0],
        expected_xy,
        1e-12,
        "rotated aabb x",
    );
    assert_close(
        square_aabb.half_extents[1],
        expected_xy,
        1e-12,
        "rotated aabb y",
    );
    assert_close(square_aabb.half_extents[2], 0.5, 1e-12, "rotated aabb z");

    // Constructor normalization and validation.
    assert_eq!(
        Obb3::new([0.0; 3], [1.0; 3], [0.0, 0.0, 0.0, 2.0]).rotation,
        identity
    );
    assert!(!Obb3::new([0.0; 3], [1.0; 3], [0.0; 4]).valid());
    assert!(!Obb3::identity([0.0; 3], [1.0, 0.0, 1.0]).valid());
    assert!(!Obb3::identity([f64::NAN, 0.0, 0.0], [1.0; 3]).valid());
    let from_aabb = Obb3::from_aabb(Aabb3 {
        center: [3.0, -1.0, 2.0],
        half_extents: [0.5, 0.25, 0.4],
    });
    assert_eq!(
        from_aabb,
        Obb3::identity([3.0, -1.0, 2.0], [0.5, 0.25, 0.4])
    );
    assert_eq!(from_aabb.rotation, identity);
}

#[test]
fn cuboid_inertia_tensor_matches_closed_form_and_rotates_with_orientation() {
    let mass = 2.0;
    let half = [1.0, 0.5, 0.4];
    let [hx, hy, hz] = half;
    // I = m/12 * ((2hy)^2 + (2hz)^2, ...) = m/3 * (hy^2 + hz^2, ...).
    let expected = [
        mass / 12.0 * (4.0 * hy * hy + 4.0 * hz * hz),
        mass / 12.0 * (4.0 * hx * hx + 4.0 * hz * hz),
        mass / 12.0 * (4.0 * hx * hx + 4.0 * hy * hy),
    ];
    let diagonal = box_inertia_diagonal_3d(mass, half);
    for axis in 0..3 {
        assert_close(diagonal[axis], expected[axis], 1e-15, "inertia diagonal");
    }
    assert_close(
        diagonal[0],
        mass / 3.0 * (hy * hy + hz * hz),
        1e-15,
        "half-extent form",
    );
    let local = box_inertia_tensor_3d(mass, half);
    let local_inverse = box_inverse_inertia_tensor_3d(mass, half);
    let identity = mat3_mul(local, local_inverse);
    for row in 0..3 {
        for column in 0..3 {
            let expected = if row == column { 1.0 } else { 0.0 };
            assert_close(
                identity[row][column],
                expected,
                1e-15,
                "local inertia inverse",
            );
        }
    }

    // The world tensor rotates the local one: R * I * R^T has the box axes as
    // eigenvectors with the local moments as eigenvalues.
    let q = quat_mul(quat_y(0.4), quat_x(-0.3));
    let axes = quat_axes(q);
    let world = world_inertia_tensor_3d(mass, half, q);
    for row in 0..3 {
        for column in 0..3 {
            assert_close(
                world[row][column],
                world[column][row],
                1e-14,
                "symmetric world inertia",
            );
        }
    }
    for axis in 0..3 {
        let image = mat3_apply(world, axes[axis]);
        let expected = scale(axes[axis], expected[axis]);
        assert_vec3_close(image, expected, 1e-13, "world inertia eigenvector");
    }
    let trace = world[0][0] + world[1][1] + world[2][2];
    assert_close(
        trace,
        expected[0] + expected[1] + expected[2],
        1e-13,
        "trace invariant",
    );

    let world_inverse = world_inverse_inertia_tensor_3d(mass, half, q);
    let product = mat3_mul(world, world_inverse);
    for row in 0..3 {
        for column in 0..3 {
            let expected = if row == column { 1.0 } else { 0.0 };
            assert_close(
                product[row][column],
                expected,
                1e-13,
                "world inertia inverse",
            );
        }
    }

    let body = ObbBody3D::new_oriented([0.0, 0.0, 0.0], half, q, mass, 0.0, 0.5).unwrap();
    assert_eq!(body.inertia_local(), local);
    assert_eq!(body.inverse_inertia_local(), local_inverse);
    let world_body = body.inertia_world();
    for row in 0..3 {
        for column in 0..3 {
            assert_close(
                world_body[row][column],
                world[row][column],
                1e-14,
                "body world inertia",
            );
        }
    }
    let torque = [1.2, -0.7, 2.3];
    let expected_delta = mat3_apply(world_inverse, torque);
    assert_vec3_close(
        body.apply_inverse_inertia(torque),
        expected_delta,
        1e-13,
        "apply inverse inertia",
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn torque_angular_impulse_and_off_center_impulse_drive_angular_state() {
    let half = [1.0, 0.5, 0.4];
    let mass = 2.0;
    let [ix, iy, iz] = box_inertia_diagonal_3d(mass, half);

    // Torque for dt: delta omega = I^-1 * torque * dt.
    let mut body = ObbBody3D::new([0.0; 3], half, mass, 0.0, 0.5).unwrap();
    body.apply_torque([0.0, 0.0, 2.0 * iz], 0.5).unwrap();
    assert_vec3_close(body.angular_velocity, [0.0, 0.0, 1.0], 1e-15, "torque");
    assert!(!body.sleeping);
    assert_eq!(body.velocity, [0.0; 3]);

    // Angular impulse about the centre.
    let mut body = ObbBody3D::new([0.0; 3], half, mass, 0.0, 0.5).unwrap();
    body.apply_angular_impulse([0.5 * ix, 0.25 * iy, 0.1 * iz])
        .unwrap();
    assert_vec3_close(
        body.angular_velocity,
        [0.5, 0.25, 0.1],
        1e-15,
        "angular impulse",
    );

    // Off-centre impulse at the top of the Y face: r x J = (0, 0.5, 0) x (3, 0, 0).
    let mut body = ObbBody3D::new([0.0; 3], half, mass, 0.0, 0.5).unwrap();
    body.apply_impulse_at_point([3.0, 0.0, 0.0], [0.0, 0.5, 0.0])
        .unwrap();
    assert_vec3_close(body.velocity, [1.5, 0.0, 0.0], 1e-15, "off-centre linear");
    assert_vec3_close(
        body.angular_velocity,
        [0.0, 0.0, -1.5 / iz],
        1e-15,
        "off-centre angular",
    );
    let point_velocity = body.point_velocity([0.0, 0.5, 0.0]);
    let expected_point = [1.5 - body.angular_velocity[2] * 0.5, 0.0, 0.0];
    assert_vec3_close(point_velocity, expected_point, 1e-15, "point velocity");

    // Rotated body: impulse along the body local X at an arm along local Y.
    // The expected angular velocity is `-r * J / Iz` along the body's local Z.
    let q = quat_z(0.5);
    let axes = quat_axes(q);
    let center = [1.0, 2.0, 3.0];
    let mut body = ObbBody3D::new_oriented(center, half, q, mass, 0.0, 0.5).unwrap();
    let local_arm = [0.0, 0.5, 0.0];
    let local_impulse = [3.0, 0.0, 0.0];
    let world_arm = quat_rotate(q, local_arm);
    let point = [
        center[0] + world_arm[0],
        center[1] + world_arm[1],
        center[2] + world_arm[2],
    ];
    let impulse = quat_rotate(q, local_impulse);
    body.apply_impulse_at_point(impulse, point).unwrap();
    let expected_velocity = scale(impulse, 1.0 / mass);
    assert_vec3_close(
        body.velocity,
        expected_velocity,
        1e-14,
        "rotated impulse linear",
    );
    let expected_omega = scale(axes[2], -(0.5 * 3.0) / iz);
    assert_vec3_close(
        body.angular_velocity,
        expected_omega,
        1e-13,
        "rotated impulse angular",
    );
    assert_vec3_close(
        body.point_velocity(point),
        [
            expected_velocity[0] + cross(expected_omega, world_arm)[0],
            expected_velocity[1] + cross(expected_omega, world_arm)[1],
            expected_velocity[2] + cross(expected_omega, world_arm)[2],
        ],
        1e-13,
        "rotated point velocity",
    );

    // Invalid inputs are rejected without changing the body.
    let mut body = ObbBody3D::new([0.0; 3], half, mass, 0.0, 0.5).unwrap();
    let before = body;
    for result in [
        body.apply_impulse([f64::NAN, 0.0, 0.0]),
        body.apply_impulse_at_point([0.0, 1.0, 0.0], [f64::INFINITY, 0.0, 0.0]),
        body.apply_angular_impulse([f64::NAN, 0.0, 0.0]),
        body.apply_torque([f64::NAN, 0.0, 0.0], 0.1),
        body.apply_torque([0.0, 1.0, 0.0], 0.0),
        body.apply_torque([0.0, 1.0, 0.0], -0.1),
        body.set_angular_velocity([f64::INFINITY, 0.0, 0.0]),
        body.set_orientation([f64::NAN, 0.0, 0.0, 1.0]),
        body.set_orientation([0.0; 4]),
    ] {
        assert!(result.is_err());
    }
    assert_eq!(body, before);

    // Waking and sleeping.
    body.sleep();
    assert!(body.sleeping);
    body.apply_angular_impulse([0.0, 0.0, 0.1 * iz]).unwrap();
    assert!(!body.sleeping);
    assert_close(
        body.angular_velocity[2],
        0.1,
        1e-15,
        "angular impulse wakes",
    );
    body.set_orientation([0.0, 0.0, 0.0, 2.0]).unwrap();
    assert!(!body.sleeping);
    assert_eq!(body.orientation, quat_identity());
    body.sleep();
    body.apply_impulse([0.0, 2.0, 0.0]).unwrap();
    assert!(!body.sleeping);
    assert_vec3_close(body.velocity, [0.0, 1.0, 0.0], 1e-15, "impulse wakes");

    // Legacy AABB conversions are identity-rotation OBBs.
    let legacy = Body3D::new([0.0, 2.0, 0.0], [0.5; 3], 1.0, 0.2, 0.4).unwrap();
    let converted = ObbBody3D::from(legacy);
    assert_eq!(converted.orientation, quat_identity());
    assert_eq!(converted.angular_velocity, [0.0; 3]);
    assert_eq!(converted.center, legacy.center);
    assert_eq!(converted.half_extents, legacy.half_extents);
    let fixed = StaticBox3D::new([0.0, -0.5, 0.0], [5.0, 0.5, 5.0], 0.0, 0.6).unwrap();
    let static_obb = StaticObb3D::from(fixed);
    assert_eq!(static_obb.rotation, quat_identity());
    assert_eq!(static_obb.center, fixed.center);
    assert_eq!(static_obb.half_extents, fixed.half_extents);
    assert_eq!(static_obb.friction, 0.6);
}

#[test]
fn sat_face_contact_has_four_points_and_consistent_normal() {
    let a = Obb3::identity([0.0; 3], [0.5; 3]);
    let b = Obb3::identity([0.75, 0.0, 0.0], [0.5; 3]);
    assert_close(sat_gap_3d(a, b), -0.25, 1e-15, "face gap");
    assert!(overlap_obb_3d(a, b));
    assert_close(sat_gap_3d(b, a), -0.25, 1e-15, "reversed gap");
    let manifold = sat_manifold(a, b).expect("overlapping boxes");
    assert_eq!(manifold.count, 4);
    assert_eq!(manifold.normal, [1.0, 0.0, 0.0]);
    let expected = [
        [0.375, -0.5, -0.5],
        [0.375, -0.5, 0.5],
        [0.375, 0.5, -0.5],
        [0.375, 0.5, 0.5],
    ];
    for (point, position) in manifold.points.iter().zip(expected) {
        assert_close(point.penetration, 0.25, 1e-15, "penetration");
        assert_vec3_close(point.position, position, 1e-15, "contact position");
    }
    // The manifold is deterministic across repeated calls.
    assert_eq!(sat_manifold(a, b), Some(manifold));

    // Reversing the argument order flips the normal and reproduces the points.
    let reversed = sat_manifold(b, a).expect("reversed overlap");
    assert_eq!(reversed.normal, [-1.0, 0.0, 0.0]);
    assert_eq!(reversed.count, 4);
    for (left, right) in reversed.points.iter().zip(manifold.points.iter()) {
        assert_vec3_close(left.position, right.position, 1e-15, "reversed position");
        assert_close(
            left.penetration,
            right.penetration,
            1e-15,
            "reversed penetration",
        );
    }

    // Touching faces stay a manifold with zero penetration.
    let touch = Obb3::identity([1.0, 0.0, 0.0], [0.5; 3]);
    assert_close(sat_gap_3d(a, touch), 0.0, 1e-15, "touch gap");
    assert!(overlap_obb_3d(a, touch));
    let touching = sat_manifold(a, touch).expect("touching boxes");
    assert_eq!(touching.count, 4);
    for point in touching.points.iter().take(4) {
        assert_close(point.penetration, 0.0, 1e-15, "touch penetration");
        assert_close(point.position[0], 0.5, 1e-15, "touch position");
    }

    // Separated along X.
    let far = Obb3::identity([2.0, 0.0, 0.0], [0.5; 3]);
    assert_close(sat_gap_3d(a, far), 1.0, 1e-15, "separated gap");
    assert!(!overlap_obb_3d(a, far));
    assert!(sat_manifold(a, far).is_none());

    // Axis-aligned but offset in all axes: the incident face is clipped against
    // the reference face rectangle, so the points lie on the overlap region.
    let shifted = Obb3::identity([0.75, 0.25, 0.0], [0.5; 3]);
    let clipped = sat_manifold(a, shifted).expect("shifted overlap");
    assert_eq!(clipped.count, 4);
    assert_eq!(clipped.normal, [1.0, 0.0, 0.0]);
    for point in clipped.points.iter().take(4) {
        assert_close(point.penetration, 0.25, 1e-15, "shifted penetration");
        assert_close(point.position[0], 0.375, 1e-15, "shifted x");
        assert!(point.position[1] >= -0.5 - 1e-12 && point.position[1] <= 0.5 + 1e-12);
        // B's incident face spans y in [-0.25, 0.75], clipped to A's [-0.5, 0.5].
        assert!(
            (point.position[1] + 0.25).abs() < 1e-12 || (point.position[1] - 0.5).abs() < 1e-12,
            "clipped y bounds: {}",
            point.position[1]
        );
    }
}

#[test]
fn sat_rotated_face_contact_is_equivariant() {
    let q = quat_mul(quat_z(0.3), quat_x(0.2));
    let axes = quat_axes(q);
    let a = Obb3::new([0.0; 3], [0.5; 3], q);
    let offset = scale(axes[0], 0.9);
    let b = Obb3::new(offset, [0.5; 3], q);
    assert_close(sat_gap_3d(a, b), -0.1, 1e-12, "rotated face gap");
    let manifold = sat_manifold(a, b).expect("rotated face overlap");
    assert_eq!(manifold.count, 4);
    assert_vec3_close(manifold.normal, axes[0], 1e-12, "rotated face normal");
    let midpoint = scale(axes[0], 0.45);
    let mut sum = [0.0; 3];
    for point in manifold.points.iter().take(manifold.count) {
        assert_close(point.penetration, 0.1, 1e-12, "rotated face penetration");
        sum = [
            sum[0] + point.position[0],
            sum[1] + point.position[1],
            sum[2] + point.position[2],
        ];
    }
    let average = scale(sum, 0.25);
    assert_vec3_close(average, midpoint, 1e-12, "rotated face centroid");

    // Rigid-transform equivariance: rotate and translate both boxes.
    let transform = quat_mul(quat_z(0.7), quat_y(-0.4));
    let translation = [2.0, -1.0, 0.5];
    let a_moved = Obb3::new(
        [
            translation[0] + quat_rotate(transform, a.center)[0],
            translation[1] + quat_rotate(transform, a.center)[1],
            translation[2] + quat_rotate(transform, a.center)[2],
        ],
        a.half_extents,
        quat_mul(transform, a.rotation),
    );
    let b_moved = Obb3::new(
        [
            translation[0] + quat_rotate(transform, b.center)[0],
            translation[1] + quat_rotate(transform, b.center)[1],
            translation[2] + quat_rotate(transform, b.center)[2],
        ],
        b.half_extents,
        quat_mul(transform, b.rotation),
    );
    let moved = sat_manifold(a_moved, b_moved).expect("moved overlap");
    assert_eq!(moved.count, manifold.count);
    assert_vec3_close(
        moved.normal,
        quat_rotate(transform, manifold.normal),
        1e-11,
        "moved normal",
    );
    for moved_point in moved.points.iter().take(moved.count) {
        let matched = manifold.points.iter().take(manifold.count).any(|original| {
            let rotated = quat_rotate(transform, original.position);
            let expected = [
                translation[0] + rotated[0],
                translation[1] + rotated[1],
                translation[2] + rotated[2],
            ];
            norm(sub(moved_point.position, expected)) <= 1e-11
                && (moved_point.penetration - original.penetration).abs() <= 1e-11
        });
        assert!(
            matched,
            "moved contact {moved_point:?} has no transformed original"
        );
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn sat_edge_edge_contact_is_a_single_point() {
    // A is a long bar along X; B is a long bar tilted 45 degrees about X and
    // then rolled about its own long axis, so the separating axis is the cross
    // product of A's X axis and B's long (local Y) axis.
    let theta = 0.5_f64;
    let long_b = [0.0, 1.0 / 2.0_f64.sqrt(), 1.0 / 2.0_f64.sqrt()];
    let q_b = quat_mul(
        quat_from_axis_angle(long_b, theta).unwrap(),
        quat_from_axis_angle([1.0, 0.0, 0.0], std::f64::consts::FRAC_PI_4).unwrap(),
    );
    let normal = [0.0, -1.0 / 2.0_f64.sqrt(), 1.0 / 2.0_f64.sqrt()];
    let radius = 0.2 * (2.0_f64.sqrt() + theta.sin() + theta.cos());
    let overlap = 0.004;
    let a = Obb3::identity([0.0; 3], [1.0, 0.2, 0.2]);
    let b = Obb3::new(scale(normal, radius - overlap), [0.2, 1.0, 0.2], q_b);
    let best = sat_best_axis(a, b);
    assert!(
        matches!(best.feature, SatFeature3::Edge(0, 1)),
        "feature={:?}",
        best.feature
    );
    assert_close(sat_gap_3d(a, b), -overlap, 1e-12, "edge-edge gap");
    let manifold = sat_manifold(a, b).expect("edge-edge overlap");
    assert_eq!(manifold.count, 1);
    assert_vec3_close(manifold.normal, normal, 1e-12, "edge-edge normal");
    let point = manifold.points[0];
    assert_close(point.penetration, overlap, 1e-12, "edge-edge penetration");
    assert!(point_obb_distance(point.position, a) < 1e-12);
    assert!(point_obb_distance(point.position, b) < 1e-12);
    // The contact is the midpoint between the closest points on A's support
    // edge (parallel to X) and B's long edge.
    let offset = scale(normal, 0.5 * overlap);
    let a_edge_point = [
        point.position[0] + offset[0],
        point.position[1] + offset[1],
        point.position[2] + offset[2],
    ];
    let b_edge_point = [
        point.position[0] - offset[0],
        point.position[1] - offset[1],
        point.position[2] - offset[2],
    ];
    assert_close(a_edge_point[1], -0.2, 1e-12, "A edge y");
    assert_close(a_edge_point[2], 0.2, 1e-12, "A edge z");
    assert!(a_edge_point[0].abs() <= 1.0);
    let local_b = b.world_to_local(b_edge_point);
    assert_close(local_b[0].abs(), 0.2, 1e-12, "B edge x");
    assert_close(local_b[2].abs(), 0.2, 1e-12, "B edge z");
    assert!(local_b[1].abs() <= 1.0, "B edge along long axis");

    // Reversing keeps the contact point and flips the normal.
    let reversed = sat_manifold(b, a).expect("reversed edge-edge");
    assert_eq!(reversed.count, 1);
    assert_vec3_close(
        reversed.normal,
        scale(normal, -1.0),
        1e-12,
        "reversed edge normal",
    );
    assert_vec3_close(
        reversed.points[0].position,
        point.position,
        1e-12,
        "reversed edge point",
    );
    assert_close(
        reversed.points[0].penetration,
        overlap,
        1e-12,
        "reversed edge penetration",
    );

    // A small separation along the cross axis makes it a clean miss.
    let separated = Obb3::new(scale(normal, radius + 0.02), [0.2, 1.0, 0.2], q_b);
    assert_close(
        sat_gap_3d(a, separated),
        0.02,
        1e-12,
        "edge-edge separation",
    );
    assert!(sat_manifold(a, separated).is_none());

    // Rigid-transform equivariance of the edge contact.
    let transform = quat_mul(quat_z(0.7), quat_y(-0.4));
    let translation = [-1.0, 0.5, 2.0];
    let move_obb = |obb: Obb3| -> Obb3 {
        let center = quat_rotate(transform, obb.center);
        Obb3::new(
            [
                center[0] + translation[0],
                center[1] + translation[1],
                center[2] + translation[2],
            ],
            obb.half_extents,
            quat_mul(transform, obb.rotation),
        )
    };
    let moved = sat_manifold(move_obb(a), move_obb(b)).expect("moved edge");
    assert_eq!(moved.count, 1);
    assert_vec3_close(
        moved.normal,
        quat_rotate(transform, normal),
        1e-11,
        "moved edge normal",
    );
    let moved_point = quat_rotate(transform, point.position);
    assert_vec3_close(
        moved.points[0].position,
        [
            moved_point[0] + translation[0],
            moved_point[1] + translation[1],
            moved_point[2] + translation[2],
        ],
        1e-11,
        "moved edge point",
    );
}

#[test]
fn sat_corner_contact_is_single_point() {
    // Rotate the cube so local corner (1, 1, 1) points straight down.
    let source = [1.0 / 3.0_f64.sqrt(); 3];
    let target = [0.0, -1.0, 0.0];
    let axis = cross(source, target);
    let angle = dot(source, target).acos();
    let q = quat_from_axis_angle(axis, angle).unwrap();
    let corner = quat_rotate(q, [0.5, 0.5, 0.5]);
    assert_close(corner[1], -0.5 * 3.0_f64.sqrt(), 1e-12, "corner height");
    assert!(corner[0].abs() < 1e-12 && corner[2].abs() < 1e-12);

    let ground = Obb3::identity([0.0, -0.5, 0.0], [5.0, 0.5, 5.0]);
    let touching = Obb3::new([0.0, -corner[1], 0.0], [0.5; 3], q);
    assert_close(sat_gap_3d(touching, ground), 0.0, 1e-12, "corner gap");
    let manifold = sat_manifold(touching, ground).expect("corner touch");
    assert_eq!(manifold.count, 1);
    assert_vec3_close(manifold.normal, [0.0, -1.0, 0.0], 1e-12, "corner normal");
    assert!(manifold.points[0].penetration.abs() < 1e-12);
    assert!(norm(manifold.points[0].position) < 1e-9, "corner position");

    // Lowering the box by 0.01 gives a single penetrating corner point.
    let pushing = Obb3::new([0.0, -corner[1] - 0.01, 0.0], [0.5; 3], q);
    assert_close(sat_gap_3d(pushing, ground), -0.01, 1e-12, "pushing gap");
    let manifold = sat_manifold(pushing, ground).expect("corner push");
    assert_eq!(manifold.count, 1);
    assert_close(
        manifold.points[0].penetration,
        0.01,
        1e-12,
        "corner push depth",
    );
    assert_vec3_close(
        manifold.normal,
        [0.0, -1.0, 0.0],
        1e-12,
        "corner push normal",
    );
}

#[test]
fn sat_separation_tolerance_and_tie_break_are_deterministic() {
    let a = Obb3::identity([0.0; 3], [0.5; 3]);
    let far = Obb3::identity([2.5, 0.0, 0.0], [0.5; 3]);
    assert_close(sat_gap_3d(a, far), 1.5, 1e-15, "far gap");
    assert!(sat_manifold(a, far).is_none());
    assert!(sat_manifold_with_tolerance(a, far, 1.4).is_none());
    let band = sat_manifold_with_tolerance(a, far, 1.6).expect("inside tolerance band");
    assert_eq!(band.count, 4);
    for point in band.points.iter().take(4) {
        assert_close(point.penetration, -1.5, 1e-12, "band penetration");
        // Midpoint between A's reference face (x = 0.5) and B's incident face
        // (x = 2.0) at the tolerance band.
        assert_close(point.position[0], 1.25, 1e-12, "band position");
    }
    // Invalid tolerance and invalid boxes never yield a manifold.
    assert!(sat_manifold_with_tolerance(a, far, f64::NAN).is_none());
    assert!(sat_manifold_with_tolerance(a, far, -0.1).is_none());
    assert!(sat_gap_3d(Obb3::identity([0.0; 3], [0.0; 3]), a).is_infinite());

    // Coincident identical boxes: the first candidate axis (A's local X) wins
    // the exact overlap tie, and the result is repeatable.
    for q in [
        quat_identity(),
        quat_z(0.4),
        quat_mul(quat_y(0.5), quat_x(-0.3)),
    ] {
        let axes = quat_axes(q);
        let coincident = Obb3::new([1.0, -2.0, 0.5], [0.5; 3], q);
        let first = sat_manifold(coincident, coincident).expect("coincident");
        let second = sat_manifold(coincident, coincident).expect("coincident repeat");
        assert_eq!(first, second);
        assert_eq!(first.count, 4);
        assert_vec3_close(first.normal, axes[0], 1e-12, "coincident normal");
        for point in first.points.iter().take(4) {
            assert_close(point.penetration, 1.0, 1e-12, "coincident penetration");
        }
        assert!(matches!(
            sat_best_axis(coincident, coincident).feature,
            SatFeature3::FaceA(0)
        ));
    }

    // Gap symmetry for a rotated pair.
    let q = quat_mul(quat_z(0.35), quat_x(0.2));
    let left = Obb3::new([0.0; 3], [0.6, 0.3, 0.4], q);
    let right = Obb3::new([1.4, 0.2, -0.1], [0.5, 0.4, 0.3], quat_y(0.6));
    assert_close(
        sat_gap_3d(left, right),
        sat_gap_3d(right, left),
        1e-12,
        "gap symmetry",
    );
}

#[test]
fn ray_obb_hits_rotated_face_and_misses_above() {
    let angle: f64 = 0.3;
    let rotation = quat_z(angle);
    let axis = quat_rotate(rotation, [1.0, 0.0, 0.0]);
    // The ray through the centre enters the left face, local x = -0.5, at world
    // distance 7 - 0.5 / cos(angle) from the origin.
    let hit = ray_obb_3d(
        [-5.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [0.5; 3],
        rotation,
    )
    .expect("ray through the centre");
    let expected_distance = 7.0 - 0.5 / angle.cos();
    assert_close(hit.0, expected_distance, 1e-12, "ray hit distance");
    assert_vec3_close(hit.1, scale(axis, -1.0), 1e-12, "ray entry normal");

    let miss = ray_obb_3d(
        [-5.0, 0.0, 0.8],
        [1.0, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [0.5; 3],
        rotation,
    );
    assert!(miss.is_none(), "ray above the box must miss");

    // A ray starting inside reports the exit distance and outward normal.
    let inside = ray_obb_3d(
        [2.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [0.5; 3],
        rotation,
    )
    .expect("ray from inside");
    assert_close(inside.0, 0.5 / angle.cos(), 1e-12, "ray exit distance");
    assert_vec3_close(inside.1, axis, 1e-12, "ray exit normal");

    // A 3D rotation about Y with a ray along the rotated local X axis.
    let rotation_3d = quat_y(0.4);
    let obb = Obb3::new([1.0, 2.0, -3.0], [0.5, 0.25, 0.4], rotation_3d);
    let local_axis = quat_rotate(rotation_3d, [1.0, 0.0, 0.0]);
    let origin = [
        obb.center[0] - local_axis[0] * 5.0,
        obb.center[1] - local_axis[1] * 5.0,
        obb.center[2] - local_axis[2] * 5.0,
    ];
    let hit = ray_obb_3d_obb(origin, local_axis, obb).expect("3D rotated ray");
    assert_close(hit.0, 4.5, 1e-12, "3D rotated ray distance");
    assert_vec3_close(
        hit.1,
        scale(local_axis, -1.0),
        1e-12,
        "3D rotated ray normal",
    );

    // Degenerate directions and invalid boxes.
    assert!(ray_obb_3d_obb([-5.0, 0.0, 0.0], [0.0; 3], obb).is_none());
    assert!(
        ray_obb_3d(
            [-5.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0; 3],
            [0.0; 3],
            quat_identity()
        )
        .is_none()
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn query_helpers_cover_oriented_geometry() {
    let target = Obb3::new([2.0, 0.0, 0.0], [0.5, 0.25, 0.4], quat_z(0.4));
    let point = [0.0, 0.0, 0.0];
    let closest = closest_point_on_obb(point, target);
    let distance = point_obb_distance(point, target);
    assert_close(
        distance,
        norm(sub(point, closest)),
        1e-12,
        "closest point distance",
    );
    assert!(distance > 0.0 && distance.is_finite());
    assert_eq!(point_obb_distance_3d(point, target), distance);
    let inside = closest_point_on_obb(target.center, target);
    assert_vec3_close(inside, target.center, 1e-15, "inside closest point");
    assert_eq!(point_obb_distance(target.center, target), 0.0);
    // A point just outside a corner projects onto the corner, not the face.
    let local_corner = [0.5, 0.25, 0.4];
    let outside_local = [0.8, 0.6, 0.4];
    let outside = target.local_to_world(outside_local);
    let closest_corner = target.local_to_world(local_corner);
    assert_vec3_close(
        closest_point_on_obb(outside, target),
        closest_corner,
        1e-12,
        "corner closest",
    );
    assert_close(
        point_obb_distance(outside, target),
        norm([0.3, 0.35, 0.0]),
        1e-12,
        "corner distance",
    );
    assert!(point_obb_distance([f64::NAN, 0.0, 0.0], target).is_infinite());

    // Euclidean box-box distance equals the SAT gap for separated boxes and is
    // zero for overlapping ones. SAT gap is a lower bound on the Euclidean
    // distance: they coincide for face/edge separation, while vertex-vertex
    // separation can be larger.
    let a = Obb3::identity([0.0; 3], [0.5; 3]);
    let separated = Obb3::identity([2.0, 0.0, 0.0], [0.5; 3]);
    assert_close(
        obb_obb_distance_3d(a, separated),
        1.0,
        1e-15,
        "box distance axis",
    );
    assert_close(
        obb_obb_distance_3d(a, separated),
        sat_gap_3d(a, separated),
        1e-12,
        "distance vs gap",
    );
    let diagonal = Obb3::identity([2.0, 1.5, 0.5], [0.5; 3]);
    assert_close(
        obb_obb_distance_3d(a, diagonal),
        norm([1.0, 0.5, 0.0]),
        1e-12,
        "box distance diagonal",
    );
    assert!(obb_obb_distance_3d(a, diagonal) >= sat_gap_3d(a, diagonal) - 1e-12);
    let overlapping = Obb3::identity([0.75, 0.0, 0.0], [0.5; 3]);
    assert_eq!(obb_obb_distance_3d(a, overlapping), 0.0);
    let rotated = Obb3::new([2.0, 0.0, 0.0], [0.5, 0.5, 0.5], quat_z(0.5));
    let rotated_distance = obb_obb_distance_3d(a, rotated);
    assert!(rotated_distance > 0.0);
    assert!(rotated_distance >= sat_gap_3d(a, rotated) - 1e-12);

    // AABB-OBB distance: axis-aligned, diagonal, overlapping and rotated.
    assert_close(
        aabb_obb_distance(
            [0.0; 3],
            [0.5; 3],
            [2.0, 0.0, 0.0],
            [0.5; 3],
            quat_identity(),
        ),
        1.0,
        1e-15,
        "aabb-obb axis distance",
    );
    assert_close(
        aabb_obb_distance(
            [0.0; 3],
            [0.5; 3],
            [2.0, 1.5, 0.5],
            [0.5, 0.5, 0.5],
            quat_identity(),
        ),
        norm([1.0, 0.5, 0.0]),
        1e-12,
        "aabb-obb diagonal distance",
    );
    assert_eq!(
        aabb_obb_distance(
            [0.0; 3],
            [0.5; 3],
            [0.75, 0.0, 0.0],
            [0.5; 3],
            quat_identity()
        ),
        0.0
    );
    assert_close(
        aabb_obb_distance_3d([0.0; 3], [0.5; 3], [2.0, 0.0, 0.0], [0.5; 3], quat_z(0.5)),
        obb_obb_distance_3d(
            Obb3::identity([0.0; 3], [0.5; 3]),
            Obb3::new([2.0, 0.0, 0.0], [0.5; 3], quat_z(0.5)),
        ),
        1e-12,
        "aabb-obb rotated alias",
    );

    // Sweeping a box at an axis-aligned target: face hit and miss.
    let moving = Obb3::identity([-5.0, 0.0, 0.0], [0.25; 3]);
    let target = Obb3::identity([0.0; 3], [0.5; 3]);
    let (fraction, normal, point) =
        sweep_obb_3d(moving, [10.0, 0.0, 0.0], target, 1e-9).expect("face sweep");
    assert_close(fraction, 0.425, 1e-12, "box sweep fraction");
    assert_vec3_close(normal, [-1.0, 0.0, 0.0], 1e-12, "box sweep normal");
    assert_vec3_close(point, [-0.5, 0.0, 0.0], 1e-12, "box sweep point");
    assert_eq!(
        sweep_box_against_obb_3d(moving, [10.0, 0.0, 0.0], target, 1e-9),
        Some((fraction, normal, point))
    );
    let miss = Obb3::identity([-5.0, 0.0, 2.0], [0.25; 3]);
    assert!(sweep_obb_3d(miss, [10.0, 0.0, 0.0], target, 1e-9).is_none());
    // Rotated target: the hit moves forward.
    let rotated_target = Obb3::new([0.0; 3], [0.5; 3], quat_y(0.4));
    let rotated =
        sweep_obb_3d(moving, [10.0, 0.0, 0.0], rotated_target, 1e-9).expect("rotated sweep");
    assert!(
        rotated.0 > 0.4 && rotated.0 < 0.5,
        "rotated sweep fraction={}",
        rotated.0
    );
    // Initial overlap returns fraction zero and the outward target normal.
    let overlapping = Obb3::identity([0.6, 0.0, 0.0], [0.25; 3]);
    let initial =
        sweep_obb_3d(overlapping, [10.0, 0.0, 0.0], target, 1e-9).expect("initial overlap");
    assert_eq!(initial.0, 0.0);
    assert_vec3_close(initial.1, [1.0, 0.0, 0.0], 1e-12, "initial overlap normal");

    // Sphere-OBB queries: outside, touching, inside and rotated.
    let unit = Obb3::identity([0.0; 3], [0.5; 3]);
    assert_close(
        sphere_obb_gap([1.0, 0.2, 0.1], 0.3, unit),
        0.2,
        1e-15,
        "sphere gap outside",
    );
    assert_close(
        sphere_obb_gap([0.7, 0.0, 0.0], 0.3, unit),
        -0.1,
        1e-15,
        "sphere gap overlap",
    );
    assert_close(
        sphere_obb_gap([0.1, 0.2, 0.3], 0.2, unit),
        -0.4,
        1e-15,
        "sphere gap inside",
    );
    assert!(overlap_sphere_obb_3d([0.7, 0.0, 0.0], 0.3, unit));
    assert!(!overlap_sphere_obb_3d([1.0, 0.2, 0.1], 0.3, unit));
    let manifold = sphere_obb_manifold([0.7, 0.0, 0.0], 0.3, unit).expect("sphere overlap");
    assert_eq!(manifold.count, 1);
    assert_vec3_close(
        manifold.normal,
        [-1.0, 0.0, 0.0],
        1e-12,
        "sphere manifold normal",
    );
    assert_close(
        manifold.points[0].penetration,
        0.1,
        1e-12,
        "sphere manifold depth",
    );
    assert_vec3_close(
        manifold.points[0].position,
        [0.5, 0.0, 0.0],
        1e-12,
        "sphere manifold point",
    );
    let inside = sphere_obb_manifold([0.1, 0.2, 0.3], 0.2, unit).expect("sphere inside");
    assert_vec3_close(
        inside.normal,
        [0.0, 0.0, -1.0],
        1e-12,
        "sphere inside normal",
    );
    assert_close(
        inside.points[0].penetration,
        0.4,
        1e-12,
        "sphere inside depth",
    );
    assert_vec3_close(
        inside.points[0].position,
        [0.1, 0.2, 0.5],
        1e-12,
        "sphere inside point",
    );
    let rotated_sphere = Obb3::new([2.0, 0.0, 0.0], [0.5, 0.25, 0.4], quat_z(0.4));
    let outside_sphere = rotated_sphere.local_to_world([0.8, 0.6, 0.4]);
    let sphere_gap_rotated = sphere_obb_gap(outside_sphere, 0.1, rotated_sphere);
    assert_close(
        sphere_gap_rotated,
        point_obb_distance(outside_sphere, rotated_sphere) - 0.1,
        1e-12,
        "rotated sphere gap",
    );
    assert!(sphere_gap_rotated > 0.0);

    // Sphere sweep against an OBB: face hit, miss and rotated target.
    let (fraction, normal, point) =
        sweep_sphere_obb_3d([-5.0, 0.0, 0.0], 0.5, [10.0, 0.0, 0.0], unit, 1e-9)
            .expect("sphere sweep");
    assert_close(fraction, 0.4, 1e-12, "sphere sweep fraction");
    assert_vec3_close(normal, [-1.0, 0.0, 0.0], 1e-12, "sphere sweep normal");
    assert_vec3_close(point, [-0.5, 0.0, 0.0], 1e-12, "sphere sweep point");
    assert!(sweep_sphere_obb_3d([-5.0, 0.0, 2.0], 0.5, [10.0, 0.0, 0.0], unit, 1e-9).is_none());
    let rotated_sweep = sweep_sphere_obb_3d(
        [-5.0, 0.0, 0.0],
        0.5,
        [10.0, 0.0, 0.0],
        rotated_target,
        1e-9,
    )
    .expect("rotated sphere sweep");
    assert!(rotated_sweep.0 > 0.35 && rotated_sweep.0 < 0.5);
    let touching = sweep_sphere_obb_3d([-1.0, 0.0, 0.0], 0.5, [10.0, 0.0, 0.0], unit, 1e-9)
        .expect("sphere initial touch");
    assert_eq!(touching.0, 0.0);
    assert_vec3_close(touching.1, [-1.0, 0.0, 0.0], 1e-12, "sphere touch normal");
}

#[test]
fn swept_sat_entry_is_exact_for_translation_and_corners() {
    let a = Obb3::identity([0.0; 3], [0.5; 3]);
    let b = Obb3::identity([2.0, 0.0, 0.0], [0.5; 3]);
    let (time, normal) = swept_sat_entry_3d(a, [10.0, 0.0, 0.0], b, [0.0; 3], 1.0).expect("hit");
    assert_close(time, 0.1, 1e-15, "head-on time");
    assert_vec3_close(normal, [1.0, 0.0, 0.0], 1e-15, "head-on normal");
    // Moving away never hits.
    assert!(swept_sat_entry_3d(a, [-10.0, 0.0, 0.0], b, [0.0; 3], 1.0).is_none());
    // Already overlapping is the discrete path.
    assert!(swept_sat_entry_3d(a, [10.0, 0.0, 0.0], a, [0.0; 3], 1.0).is_none());
    // Passing beside the box misses.
    let beside = Obb3::identity([2.0, 1.1, 0.0], [0.5; 3]);
    assert!(swept_sat_entry_3d(a, [10.0, 0.0, 0.0], beside, [0.0; 3], 1.0).is_none());
    // Symmetric head-on closing at twice the relative speed.
    let (time, normal) =
        swept_sat_entry_3d(a, [10.0, 0.0, 0.0], b, [-10.0, 0.0, 0.0], 1.0).expect("closing");
    assert_close(time, 0.05, 1e-15, "closing time");
    assert_vec3_close(normal, [1.0, 0.0, 0.0], 1e-15, "closing normal");
    // Entry later than the horizon is not reported.
    assert!(swept_sat_entry_3d(a, [10.0, 0.0, 0.0], b, [0.0; 3], 0.05).is_none());

    // Corner contact: diagonal motion closes all three axes at t = 0.625; the
    // deterministic tie keeps the first axis (A's local X).
    let corner = Obb3::identity([4.0, 4.0, 4.0], [1.0; 3]);
    let (time, normal) =
        swept_sat_entry_3d(a, [4.0, 4.0, 4.0], corner, [0.0; 3], 1.0).expect("corner");
    assert_close(time, 0.625, 1e-15, "corner time");
    assert_eq!(normal, [1.0, 0.0, 0.0]);

    // A rigidly rotated pair keeps the same sweep in its own frame.
    let q = quat_mul(quat_z(0.6), quat_x(0.3));
    let rotated_a = Obb3::new([0.0; 3], [0.5; 3], q);
    let rotated_b = Obb3::new(quat_rotate(q, [2.0, 0.0, 0.0]), [0.5; 3], q);
    let velocity = quat_rotate(q, [10.0, 0.0, 0.0]);
    let expected_normal = quat_rotate(q, [1.0, 0.0, 0.0]);
    let (time, normal) =
        swept_sat_entry_3d(rotated_a, velocity, rotated_b, [0.0; 3], 1.0).expect("rotated hit");
    assert_close(time, 0.1, 1e-12, "rotated time");
    assert_vec3_close(normal, expected_normal, 1e-12, "rotated normal");
    assert!(swept_sat_entry_3d(rotated_a, velocity, rotated_b, [0.0; 3], 0.05).is_none());

    // Conservative entry with zero angular velocity is the exact translation
    // sweep.
    assert_eq!(
        swept_entry_3d(a, [10.0, 0.0, 0.0], [0.0; 3], b, [0.0; 3], [0.0; 3], 1.0),
        swept_sat_entry_3d(a, [10.0, 0.0, 0.0], b, [0.0; 3], 1.0)
    );
}
