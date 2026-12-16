//! Integration tests for the standalone oriented 3D rigid-composite solver
//! core: primitives, mass properties, angular dynamics, contacts, solver,
//! sleeping, friction/restitution, conservative CCD, queries, randomized
//! geometry and validation/capacity atomicity.
#![allow(clippy::too_many_lines)]

use physics::oriented_3d::{
    ObbBody3D, StaticObb3D, quat_angle_between, quat_axes, quat_from_axis_angle, quat_identity,
    quat_mul, quat_rotate,
};
use physics::oriented_capsule_3d::{
    OrientedCapsuleBody3D, StaticOrientedCapsule3D, capsule_inertia_3d, capsule_inertia_tensor_3d,
};
use physics::oriented_composite_3d::*;
use physics::oriented_triangle_3d::TriangleMesh3D;
use physics::rigid_3d::Aabb3;
use physics::sphere_3d::{SphereBody3D, StaticSphere3D};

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

fn quat_axis(axis: [f64; 3], angle: f64) -> [f64; 4] {
    quat_from_axis_angle(axis, angle).expect("valid axis")
}

fn identity_quat() -> [f64; 4] {
    quat_identity()
}

fn box_part(
    offset: [f64; 3],
    orientation: [f64; 4],
    half_extents: [f64; 3],
    mass: f64,
    restitution: f64,
    friction: f64,
) -> CompositePart {
    CompositePart::boxed(
        offset,
        orientation,
        half_extents,
        mass,
        restitution,
        friction,
    )
    .expect("valid box part")
}

fn capsule_part(
    offset: [f64; 3],
    orientation: [f64; 4],
    half_segment: f64,
    radius: f64,
    mass: f64,
    restitution: f64,
    friction: f64,
) -> CompositePart {
    CompositePart::capsule(
        offset,
        orientation,
        half_segment,
        radius,
        mass,
        restitution,
        friction,
    )
    .expect("valid capsule part")
}

fn single_box_body(
    center: [f64; 3],
    orientation: [f64; 4],
    half_extents: [f64; 3],
    mass: f64,
    restitution: f64,
    friction: f64,
) -> OrientedCompositeBody3D {
    let part = box_part(
        [0.0; 3],
        identity_quat(),
        half_extents,
        mass,
        restitution,
        friction,
    );
    OrientedCompositeBody3D::from_parts(vec![part], center, orientation).expect("valid body")
}

fn composite_only_step(
    bodies: &mut [OrientedCompositeBody3D],
    statics: &[StaticObb3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
    continuous: bool,
) -> Result<(), OrientedComposite3dError> {
    let mut scene = CompositeBodies3D::new(bodies);
    let static_scene = CompositeStatics3D {
        obbs: statics,
        ..Default::default()
    };
    step_oriented_composites_3d(
        &mut scene,
        &static_scene,
        gravity,
        dt,
        iterations,
        continuous,
    )
}

fn composite_ccd_step(
    bodies: &mut [OrientedCompositeBody3D],
    statics: &CompositeStatics3D<'_>,
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), OrientedComposite3dError> {
    let mut scene = CompositeBodies3D::new(bodies);
    step_oriented_composites_3d_ccd(&mut scene, statics, gravity, dt, iterations)
}

fn min_max(aabb: Aabb3) -> ([f64; 3], [f64; 3]) {
    (
        std::array::from_fn(|axis| aabb.center[axis] - aabb.half_extents[axis]),
        std::array::from_fn(|axis| aabb.center[axis] + aabb.half_extents[axis]),
    )
}

// ---------------------------------------------------------------------------
// Primitives, world transforms and mass properties
// ---------------------------------------------------------------------------

#[test]
fn part_world_transforms_and_composite_aabb_match_poses() {
    let body_quat = quat_mul(
        quat_axis([0.0, 0.0, 1.0], 0.5),
        quat_axis([1.0, 0.0, 0.0], 0.3),
    );
    let parts = vec![
        box_part(
            [1.0, 0.0, 0.0],
            quat_axis([0.0, 1.0, 0.0], 0.25),
            [0.5, 0.25, 0.75],
            2.0,
            0.2,
            0.6,
        ),
        capsule_part(
            [-0.5, 0.75, 0.25],
            quat_axis([1.0, 0.0, 0.0], 1.0),
            0.8,
            0.2,
            1.5,
            0.1,
            0.4,
        ),
    ];
    let body = OrientedCompositeBody3D::from_parts(parts.clone(), [2.0, -1.0, 0.5], body_quat)
        .expect("valid composite");
    assert_eq!(body.world_part_count(), 2);

    // Part centres are `center + R * local_offset`.
    for (index, part) in parts.iter().enumerate() {
        let expected_center = {
            let rotated = quat_rotate(body_quat, part.local_offset);
            [2.0 + rotated[0], -1.0 + rotated[1], 0.5 + rotated[2]]
        };
        let shape = body.world_part(index).expect("part exists");
        let actual_center = match shape {
            CompositeWorldShape::Box(obb) => obb.center,
            CompositeWorldShape::Capsule(capsule) => capsule.center,
            CompositeWorldShape::Sphere { center, .. } => center,
        };
        vec_close(actual_center, expected_center, 1e-12, "part centre");
        // Part orientation is `R * local_orientation`.
        let expected_orientation = quat_mul(body_quat, part.local_orientation);
        match shape {
            CompositeWorldShape::Box(obb) => {
                assert!(
                    quat_angle_between(obb.rotation, expected_orientation) < 1e-12,
                    "box orientation"
                );
            }
            CompositeWorldShape::Capsule(capsule) => {
                let expected_axis = quat_rotate(expected_orientation, [0.0, 1.0, 0.0]);
                vec_close(capsule.axis, expected_axis, 1e-12, "capsule axis");
            }
            CompositeWorldShape::Sphere { .. } => unreachable!(),
        }
    }

    // The composite AABB contains every world part AABB and equals their union.
    let aabb = body.aabb();
    let (union_min, union_max) = body.world_parts().iter().fold(
        ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
        |(mut min, mut max), shape| {
            let (part_min, part_max) = min_max(shape.aabb());
            for axis in 0..3 {
                min[axis] = min[axis].min(part_min[axis]);
                max[axis] = max[axis].max(part_max[axis]);
            }
            (min, max)
        },
    );
    let (aabb_min, aabb_max) = min_max(aabb);
    vec_close(aabb_min, union_min, 1e-12, "aabb min");
    vec_close(aabb_max, union_max, 1e-12, "aabb max");
    assert!(aabb.half_extents.iter().all(|value| *value > 0.0));

    // Static composite uses the same pose formula.
    let fixed =
        StaticOrientedComposite3D::from_parts(parts, [2.0, -1.0, 0.5], body_quat).expect("static");
    let (fixed_min, fixed_max) = min_max(fixed.aabb());
    vec_close(fixed_min, aabb_min, 1e-12, "static aabb min");
    vec_close(fixed_max, aabb_max, 1e-12, "static aabb max");
}

#[test]
fn single_box_composite_matches_cuboid_inertia_and_com() {
    let half = [0.5, 1.0, 1.5];
    let mass = 3.0;
    let body = single_box_body([0.0; 3], identity_quat(), half, mass, 0.3, 0.5);
    close(body.mass(), mass, 1e-15, "mass");
    vec_close(body.center_of_mass_local(), [0.0; 3], 1e-15, "com");
    vec_close(body.center_of_mass_world(), [0.0; 3], 1e-15, "world com");
    let expected = physics::oriented_3d::box_inertia_tensor_3d(mass, half);
    let actual = body.inertia_local();
    for row in 0..3 {
        for column in 0..3 {
            close(actual[row][column], expected[row][column], 1e-14, "inertia");
        }
    }
    // Inverse times inertia is the identity.
    let product = physics::math::mat3_mul(actual, body.inverse_inertia_local());
    for row in 0..3 {
        for column in 0..3 {
            let expected_identity = if row == column { 1.0 } else { 0.0 };
            close(product[row][column], expected_identity, 1e-12, "I * I^-1");
        }
    }
}

#[test]
fn two_part_dumbbell_matches_independent_parallel_axis_sums() {
    // Two identical boxes at +-d on X, same mass and orientation: the COM is at
    // the origin and the inertia about X is 2 * I_box_x while about Y/Z the
    // parallel-axis term 2 * m * d^2 adds to 2 * I_box_y/z.
    let half = [0.25, 0.5, 0.75];
    let mass = 2.0;
    let offset = 1.25;
    let parts = vec![
        box_part([-offset, 0.0, 0.0], identity_quat(), half, mass, 0.1, 0.5),
        box_part([offset, 0.0, 0.0], identity_quat(), half, mass, 0.1, 0.5),
    ];
    let body = OrientedCompositeBody3D::from_parts(parts, [0.0; 3], identity_quat()).unwrap();
    close(body.mass(), 2.0 * mass, 1e-15, "total mass");
    vec_close(body.center_of_mass_local(), [0.0; 3], 1e-15, "com");

    let box_diagonal = physics::oriented_3d::box_inertia_diagonal_3d(mass, half);
    // Independent sum: about part centre for X; parallel axis m*d^2 for Y/Z.
    let expected = [
        [2.0 * box_diagonal[0], 0.0, 0.0],
        [0.0, 2.0 * (box_diagonal[1] + mass * offset * offset), 0.0],
        [0.0, 0.0, 2.0 * (box_diagonal[2] + mass * offset * offset)],
    ];
    let actual = body.inertia_local();
    for row in 0..3 {
        for column in 0..3 {
            close(
                actual[row][column],
                expected[row][column],
                1e-12,
                "dumbbell inertia",
            );
        }
    }

    // Independent numeric parallel-axis check about the origin too:
    // I_origin = I_com + M * ((c.c) I - c c^T) with c = 0 here, so equal.
    let origin = body.inertia_local_about_origin();
    for row in 0..3 {
        for column in 0..3 {
            close(
                origin[row][column],
                expected[row][column],
                1e-12,
                "origin inertia",
            );
        }
    }

    // Asymmetric layout: three boxes at different offsets and orientations.
    let mix = vec![
        box_part(
            [0.4, -0.2, 0.1],
            identity_quat(),
            [0.3, 0.2, 0.1],
            1.0,
            0.0,
            0.5,
        ),
        box_part(
            [-0.7, 0.3, 0.2],
            quat_axis([0.0, 0.0, 1.0], 0.6),
            [0.2, 0.4, 0.15],
            2.5,
            0.0,
            0.5,
        ),
        capsule_part(
            [0.1, 0.9, -0.4],
            quat_axis([1.0, 0.0, 0.0], 0.9),
            0.6,
            0.15,
            1.5,
            0.0,
            0.5,
        ),
    ];
    let mixed =
        OrientedCompositeBody3D::from_parts(mix.clone(), [1.0, 2.0, 3.0], identity_quat()).unwrap();
    // Independent mass and COM.
    let total: f64 = mix.iter().map(|part| part.mass).sum();
    let mut weighted = [0.0; 3];
    for part in &mix {
        for axis in 0..3 {
            weighted[axis] += part.mass * part.local_offset[axis];
        }
    }
    let com = physics::math::scale(weighted, 1.0 / total);
    close(mixed.mass(), total, 1e-15, "mixed mass");
    vec_close(mixed.center_of_mass_local(), com, 1e-14, "mixed com");

    // Independent tensor: for each part, rotate local diagonal by the part
    // orientation and add the parallel-axis shift about the composite COM.
    let mut expected_tensor = [[0.0_f64; 3]; 3];
    for part in &mix {
        let diagonal = match part.shape {
            CompositePartShape::Box { half_extents } => {
                physics::oriented_3d::box_inertia_diagonal_3d(part.mass, half_extents)
            }
            CompositePartShape::Capsule {
                half_segment,
                radius,
            } => {
                let inertia = capsule_inertia_3d(part.mass, half_segment, radius);
                [inertia.perpendicular, inertia.axial, inertia.perpendicular]
            }
        };
        let axes = quat_axes(part.local_orientation);
        let d = physics::math::sub(part.local_offset, com);
        let d2 = physics::math::dot(d, d);
        for row in 0..3 {
            for column in 0..3 {
                let mut rotated = 0.0;
                for (axis, vector) in axes.iter().enumerate() {
                    rotated += vector[row] * diagonal[axis] * vector[column];
                }
                let identity = if row == column { 1.0 } else { 0.0 };
                expected_tensor[row][column] +=
                    rotated + part.mass * (identity * d2 - d[row] * d[column]);
            }
        }
    }
    let actual_mixed = mixed.inertia_local();
    for row in 0..3 {
        for column in 0..3 {
            close(
                actual_mixed[row][column],
                expected_tensor[row][column],
                1e-12,
                "mixed inertia",
            );
        }
    }
    // I_origin = I_com + M * ((c.c) I - c c^T).
    let origin_expected = {
        let c = com;
        let c2 = physics::math::dot(c, c);
        let mut result = expected_tensor;
        for row in 0..3 {
            for column in 0..3 {
                let identity = if row == column { 1.0 } else { 0.0 };
                result[row][column] += total * (identity * c2 - c[row] * c[column]);
            }
        }
        result
    };
    let actual_origin = mixed.inertia_local_about_origin();
    for row in 0..3 {
        for column in 0..3 {
            close(
                actual_origin[row][column],
                origin_expected[row][column],
                1e-12,
                "mixed origin inertia",
            );
        }
    }
}

#[test]
fn capsule_part_inertia_matches_capsule_formula_and_sphere_limit() {
    let mass = 2.0;
    let half_segment = 0.7;
    let radius = 0.3;
    let part = capsule_part(
        [0.0; 3],
        identity_quat(),
        half_segment,
        radius,
        mass,
        0.0,
        0.5,
    );
    let inertia = capsule_inertia_3d(mass, half_segment, radius);
    let expected = capsule_inertia_tensor_3d(mass, half_segment, radius, [0.0, 1.0, 0.0]);
    let body = OrientedCompositeBody3D::from_parts(vec![part], [0.0; 3], identity_quat()).unwrap();
    let actual = body.inertia_local();
    for row in 0..3 {
        for column in 0..3 {
            close(
                actual[row][column],
                expected[row][column],
                1e-13,
                "capsule inertia",
            );
        }
    }
    close(actual[1][1], inertia.axial, 1e-13, "capsule axial");
    close(actual[0][0], inertia.perpendicular, 1e-13, "capsule perp x");
    close(actual[2][2], inertia.perpendicular, 1e-13, "capsule perp z");

    // The same capsule rotated 90 degrees about Z has its symmetry axis on X.
    let rotated_part = capsule_part(
        [0.0; 3],
        quat_axis([0.0, 0.0, 1.0], std::f64::consts::FRAC_PI_2),
        half_segment,
        radius,
        mass,
        0.0,
        0.5,
    );
    let rotated =
        OrientedCompositeBody3D::from_parts(vec![rotated_part], [0.0; 3], identity_quat()).unwrap();
    let rotated_inertia = rotated.inertia_local();
    close(rotated_inertia[0][0], inertia.axial, 1e-12, "rotated axial");
    close(
        rotated_inertia[1][1],
        inertia.perpendicular,
        1e-12,
        "rotated perp y",
    );
    close(
        rotated_inertia[2][2],
        inertia.perpendicular,
        1e-12,
        "rotated perp z",
    );

    // half_segment == 0 is a solid sphere: inertia = 2/5 m r^2 about any axis.
    let sphere = OrientedCompositeBody3D::from_parts(
        vec![capsule_part(
            [0.0; 3],
            identity_quat(),
            0.0,
            radius,
            mass,
            0.0,
            0.5,
        )],
        [0.0; 3],
        identity_quat(),
    )
    .unwrap();
    let sphere_inertia = 0.4 * mass * radius * radius;
    let sphere_matrix = sphere.inertia_local();
    for axis in 0..3 {
        close(
            sphere_matrix[axis][axis],
            sphere_inertia,
            1e-13,
            "sphere inertia",
        );
    }
    let shape = sphere.world_part(0).unwrap();
    assert!(matches!(shape, CompositeWorldShape::Sphere { .. }));
}

#[test]
fn world_inertia_and_inverse_rotate_with_orientation() {
    let body_quat = quat_mul(
        quat_axis([0.0, 0.0, 1.0], 0.7),
        quat_axis([1.0, 0.0, 0.0], 0.4),
    );
    let parts = vec![
        box_part(
            [0.6, 0.1, -0.2],
            identity_quat(),
            [0.4, 0.2, 0.3],
            1.5,
            0.0,
            0.5,
        ),
        capsule_part(
            [-0.3, 0.5, 0.4],
            quat_axis([0.0, 1.0, 0.0], 0.5),
            0.5,
            0.2,
            1.0,
            0.0,
            0.5,
        ),
    ];
    let body = OrientedCompositeBody3D::from_parts(parts, [0.0; 3], body_quat).unwrap();
    let local = body.inertia_local();
    let axes = quat_axes(body_quat);
    let mut expected = [[0.0_f64; 3]; 3];
    for row in 0..3 {
        for column in 0..3 {
            let mut value = 0.0;
            for i in 0..3 {
                for j in 0..3 {
                    value += axes[i][row] * local[i][j] * axes[j][column];
                }
            }
            expected[row][column] = value;
        }
    }
    let world = body.inertia_world();
    let world_inverse = body.inverse_inertia_world();
    let local_inverse = body.inverse_inertia_local();
    for row in 0..3 {
        for column in 0..3 {
            close(
                world[row][column],
                expected[row][column],
                1e-12,
                "world inertia",
            );
        }
    }
    let product = physics::math::mat3_mul(world, world_inverse);
    for row in 0..3 {
        for column in 0..3 {
            let expected_identity = if row == column { 1.0 } else { 0.0 };
            close(
                product[row][column],
                expected_identity,
                1e-10,
                "world I * I^-1",
            );
        }
    }
    // `apply_inverse_inertia` matches the world inverse matrix.
    let torque = [0.7, -1.2, 0.4];
    let applied = body.apply_inverse_inertia(torque);
    let expected_applied = physics::oriented_3d::mat3_apply(world_inverse, torque);
    vec_close(applied, expected_applied, 1e-11, "apply inverse inertia");
    // Angular momentum is I_world * omega.
    let mut spinning = body.clone();
    spinning.set_angular_velocity([0.3, -0.5, 0.8]).unwrap();
    let momentum = spinning.angular_momentum();
    let expected_momentum = physics::oriented_3d::mat3_apply(world, [0.3, -0.5, 0.8]);
    vec_close(momentum, expected_momentum, 1e-11, "angular momentum");
    // `inverse_inertia_local` is the inverse of `inertia_local`.
    let local_product = physics::math::mat3_mul(local, local_inverse);
    for row in 0..3 {
        for column in 0..3 {
            let expected_identity = if row == column { 1.0 } else { 0.0 };
            close(
                local_product[row][column],
                expected_identity,
                1e-10,
                "local I * I^-1",
            );
        }
    }
}

#[test]
fn torque_off_center_impulse_and_point_velocity_follow_angular_momentum() {
    let body_quat = quat_axis([0.0, 0.0, 1.0], 0.6);
    let parts = vec![
        box_part(
            [0.5, 0.0, 0.0],
            identity_quat(),
            [0.3, 0.2, 0.1],
            1.0,
            0.0,
            0.5,
        ),
        box_part(
            [-0.5, 0.2, 0.0],
            identity_quat(),
            [0.2, 0.3, 0.1],
            2.0,
            0.0,
            0.5,
        ),
    ];
    let mut body = OrientedCompositeBody3D::from_parts(parts, [1.0, 2.0, 3.0], body_quat).unwrap();
    let com = body.center_of_mass_world();
    assert!(physics::math::norm(physics::math::sub(com, body.center)) > 0.05);

    // Pure torque: delta omega = I_world^-1 * torque * dt, no linear change.
    let torque = [0.4, -0.7, 1.1];
    let dt = 0.25;
    let expected_delta = body.apply_inverse_inertia(physics::math::scale(torque, dt));
    body.apply_torque(torque, dt).unwrap();
    vec_close(
        body.angular_velocity,
        expected_delta,
        1e-12,
        "torque angular",
    );
    vec_close(body.velocity, [0.0; 3], 1e-15, "torque linear");
    assert!(!body.sleeping);

    // Impulse through the centre of mass: pure translation, no spin.
    let mut centred = body.clone();
    centred.angular_velocity = [0.0; 3];
    let com_before = centred.center_of_mass_world();
    centred.apply_impulse([3.0, -1.0, 2.0]).unwrap();
    vec_close(
        centred.velocity,
        physics::math::scale([3.0, -1.0, 2.0], 1.0 / 3.0),
        1e-14,
        "centred impulse",
    );
    vec_close(centred.angular_velocity, [0.0; 3], 1e-15, "centred spin");

    // Impulse at an off-centre point: linear change plus r x J angular change.
    let mut off = body.clone();
    off.velocity = [0.0; 3];
    off.angular_velocity = [0.0; 3];
    let point = [
        com_before[0] + 0.8,
        com_before[1] - 0.3,
        com_before[2] + 0.5,
    ];
    let impulse = [1.0, 2.0, -0.5];
    let expected_omega = off.apply_inverse_inertia(physics::math::cross(
        physics::math::sub(point, com_before),
        impulse,
    ));
    off.apply_impulse_at_point(impulse, point).unwrap();
    vec_close(
        off.velocity,
        physics::math::scale(impulse, 1.0 / 3.0),
        1e-14,
        "off-centre linear",
    );
    vec_close(
        off.angular_velocity,
        expected_omega,
        1e-12,
        "off-centre angular",
    );

    // Angular impulse changes only the spin.
    let mut spin = body.clone();
    spin.velocity = [0.0; 3];
    spin.angular_velocity = [0.0; 3];
    let angular_impulse = [0.2, 0.9, -0.4];
    let expected_spin = spin.apply_inverse_inertia(angular_impulse);
    spin.apply_angular_impulse(angular_impulse).unwrap();
    vec_close(
        spin.angular_velocity,
        expected_spin,
        1e-12,
        "angular impulse",
    );
    vec_close(spin.velocity, [0.0; 3], 1e-15, "angular impulse linear");

    // Point velocity is v_com + omega x (point - com).
    let mut moving = body.clone();
    moving.velocity = [1.0, -2.0, 0.5];
    moving.angular_velocity = [0.3, 0.4, -0.6];
    let arm_world = [0.4, -0.7, 0.2];
    let probe = physics::math::add(moving.center_of_mass_world(), arm_world);
    let expected_velocity = physics::math::add(
        moving.velocity,
        physics::math::cross(moving.angular_velocity, arm_world),
    );
    vec_close(
        moving.point_velocity(probe),
        expected_velocity,
        1e-13,
        "point velocity",
    );
    // The COM itself moves with `velocity`.
    vec_close(
        moving.point_velocity(moving.center_of_mass_world()),
        moving.velocity,
        1e-13,
        "com velocity",
    );
}

#[test]
fn com_offset_orbits_authoring_origin_and_orientation_integrates() {
    // Two parts, COM offset from the body origin along body +X.
    let parts = vec![
        box_part(
            [1.0, 0.0, 0.0],
            identity_quat(),
            [0.4, 0.4, 0.4],
            1.0,
            0.0,
            0.5,
        ),
        box_part(
            [2.0, 0.0, 0.0],
            identity_quat(),
            [0.4, 0.4, 0.4],
            1.0,
            0.0,
            0.5,
        ),
    ];
    let mut body = OrientedCompositeBody3D::from_parts(parts, [0.0; 3], identity_quat()).unwrap();
    assert!(body.center_of_mass_local()[0] > 0.0);
    let com_local = body.center_of_mass_local();
    let omega = [0.0, 2.0, 0.0];
    body.set_angular_velocity(omega).unwrap();
    let com_before = body.center_of_mass_world();
    let dt = 0.2;
    // Zero gravity, no contacts: the COM stays put while the body origin
    // orbits it and the orientation advances by the exact exponential.
    let mut scene = CompositeBodies3D::new(std::slice::from_mut(&mut body));
    step_oriented_composites_3d(
        &mut scene,
        &CompositeStatics3D::default(),
        [0.0; 3],
        dt,
        8,
        false,
    )
    .unwrap();
    vec_close(body.center_of_mass_world(), com_before, 1e-12, "com stays");
    let expected_orientation = quat_mul(
        quat_axis(
            physics::math::scale(omega, 1.0 / physics::math::norm(omega)),
            physics::math::norm(omega) * dt,
        ),
        identity_quat(),
    );
    assert!(
        quat_angle_between(body.orientation, expected_orientation) < 1e-12,
        "orientation advance"
    );
    // The authoring origin orbits the fixed COM: center = com - R * com_local.
    let expected_center = physics::math::sub(com_before, quat_rotate(body.orientation, com_local));
    vec_close(body.center, expected_center, 1e-12, "origin orbit");
    // Angular velocity is unchanged between contacts.
    vec_close(body.angular_velocity, omega, 1e-12, "omega unchanged");
    // The origin itself is not the COM: it moved.
    assert!(physics::math::norm(physics::math::sub(body.center, [0.0; 3])) > 0.1);
}

#[test]
fn wake_sleep_and_body_validation_are_atomic() {
    let mut body = single_box_body([0.0; 3], identity_quat(), [0.5; 3], 1.0, 0.0, 0.5);
    assert!(!body.sleeping);
    body.sleep();
    assert!(body.sleeping);
    assert_eq!(body.velocity, [0.0; 3]);
    body.wake();
    assert!(!body.sleeping);
    body.sleep();
    // Applying an impulse wakes the body; invalid inputs leave it untouched.
    let before = body.clone();
    assert_eq!(
        body.apply_impulse([f64::NAN, 0.0, 0.0]),
        Err(OrientedComposite3dError::InvalidBody)
    );
    assert_eq!(body, before);
    assert_eq!(
        body.apply_torque([0.0; 3], 0.0),
        Err(OrientedComposite3dError::InvalidConfig)
    );
    assert_eq!(body, before);
    assert_eq!(
        body.apply_impulse_at_point([0.0; 3], [f64::INFINITY, 0.0, 0.0]),
        Err(OrientedComposite3dError::InvalidBody)
    );
    assert_eq!(body, before);
    assert_eq!(
        body.set_orientation([0.0; 4]),
        Err(OrientedComposite3dError::InvalidBody)
    );
    assert_eq!(body, before);
    body.apply_impulse([1.0, 0.0, 0.0]).unwrap();
    assert!(!body.sleeping);
    vec_close(body.velocity, [1.0, 0.0, 0.0], 1e-15, "impulse velocity");
    assert!(body.valid());
    let mut bad = body.clone();
    bad.center = [f64::NAN, 0.0, 0.0];
    assert!(!bad.valid());
    let mut bad = body.clone();
    bad.orientation = [0.0, 0.0, 0.0, 2.0];
    assert!(!bad.valid());
}

// ---------------------------------------------------------------------------
// Contact queries
// ---------------------------------------------------------------------------

fn two_part_body(center: [f64; 3], orientation: [f64; 4]) -> OrientedCompositeBody3D {
    // Box part 0 at the body origin (half extent 0.5) and capsule part 1 at
    // body-local (0, 2, 0), symmetry axis +Y, half segment 0.5, radius 0.25.
    let parts = vec![
        box_part([0.0; 3], identity_quat(), [0.5; 3], 2.0, 0.2, 0.9),
        capsule_part([0.0, 2.0, 0.0], identity_quat(), 0.5, 0.25, 1.0, 0.1, 0.7),
    ];
    OrientedCompositeBody3D::from_parts(parts, center, orientation).expect("valid body")
}

fn assert_contact_close(
    actual: &CompositePartContact,
    part_a: usize,
    part_b: Option<usize>,
    normal: [f64; 3],
    penetration: f64,
    what: &str,
) {
    assert_eq!(actual.part_a, part_a, "{what}: part_a");
    assert_eq!(actual.part_b, part_b, "{what}: part_b");
    vec_close(actual.normal, normal, 1e-9, &format!("{what}: normal"));
    let worst = actual
        .points
        .iter()
        .map(|point| point.penetration)
        .fold(f64::NEG_INFINITY, f64::max);
    close(worst, penetration, 1e-9, &format!("{what}: penetration"));
}

#[test]
fn composite_contacts_against_static_obb() {
    // Box part at the origin (half 0.5) and capsule part at (1, 0, 0), axis +Y,
    // half segment 0.5, radius 0.25.
    let body = OrientedCompositeBody3D::from_parts(
        vec![
            box_part([0.0; 3], identity_quat(), [0.5; 3], 2.0, 0.2, 0.9),
            capsule_part([1.0, 0.0, 0.0], identity_quat(), 0.5, 0.25, 1.0, 0.1, 0.7),
        ],
        [0.0; 3],
        identity_quat(),
    )
    .unwrap();
    // Static slab overlaps the box part by 0.55 on X and its +X face sits 0.05
    // short of the capsule core (radius 0.25 -> 0.20 overlap).
    let fixed = StaticObb3D::new([0.45, 0.0, 0.0], [0.5, 0.75, 1.0], 0.1, 0.3).unwrap();
    let manifold = composite_static_obb_contacts(&body, &fixed);
    assert_eq!(manifold.contacts.len(), 2, "both parts contact");
    let box_contact = &manifold.contacts[0];
    assert_contact_close(
        box_contact,
        0,
        None,
        [1.0, 0.0, 0.0],
        0.55,
        "box part vs obb",
    );
    assert_eq!(box_contact.points.len(), 4, "face manifold has four points");
    // Static surface prescribes friction; restitution is the more elastic.
    close(box_contact.friction, 0.3, 1e-15, "fixed friction");
    close(box_contact.restitution, 0.2, 1e-15, "restitution max");
    let face_x = box_contact.points[0].position[0];
    assert!(
        (-0.06..=0.51).contains(&face_x),
        "face contact point inside the overlap: {face_x}"
    );
    for point in &box_contact.points {
        close(point.position[0], face_x, 1e-12, "face plane shared");
        // Local position in the composite body frame equals the world point
        // because the body has identity pose.
        vec_close(
            point.local_position,
            point.position,
            1e-12,
            "local position",
        );
        close(
            point.target_local_position[0],
            point.position[0] - 0.45,
            1e-12,
            "target local x",
        );
    }
    let capsule_contact = &manifold.contacts[1];
    assert_contact_close(
        capsule_contact,
        1,
        None,
        [-1.0, 0.0, 0.0],
        0.2,
        "capsule part vs obb",
    );
    // The whole core segment (y in [-0.5, 0.5]) runs parallel to the box +X
    // face 0.05 outside it, so the flat minimizing interval yields two points
    // at the segment ends ordered by increasing segment parameter. Their
    // contact x is the midpoint of the surfaces: (1.0 + 0.95) / 2 - 0.5*0.25.
    assert_eq!(
        capsule_contact.points.len(),
        2,
        "flat capsule face gives two points"
    );
    for (index, expected_y) in [-0.5, 0.5].into_iter().enumerate() {
        let point = capsule_contact.points[index];
        close(point.position[0], 0.85, 1e-12, "capsule contact x");
        close(point.position[1], expected_y, 1e-12, "capsule contact y");
        vec_close(
            point.local_position,
            [0.85, expected_y, 0.0],
            1e-12,
            "capsule local position",
        );
        close(
            point.target_local_position[0],
            0.4,
            1e-12,
            "capsule target local x",
        );
    }

    // Determinism: repeated calls are identical; a rotated body reports the
    // same part order with rotated geometry.
    assert_eq!(manifold, composite_static_obb_contacts(&body, &fixed));
    let rotation = quat_axis([0.0, 0.0, 1.0], 0.4);
    let rotated = two_part_body([0.0; 3], rotation);
    let rotated_manifold = composite_static_obb_contacts(&rotated, &fixed);
    assert!(!rotated_manifold.is_empty());
    raw_contact_order_is_sorted(&rotated_manifold);

    // Gaps and overlap helpers.
    close(
        composite_static_obb_gap(&body, &fixed),
        -0.55,
        1e-12,
        "min gap",
    );
    assert!(composite_overlaps_static_obb(&body, &fixed));
    let far = StaticObb3D::new([10.0, 0.0, 0.0], [0.5, 0.5, 0.5], 0.0, 0.5).unwrap();
    assert!(composite_static_obb_contacts(&body, &far).is_empty());
    assert!(!composite_overlaps_static_obb(&body, &far));
    // Separated gap is the minimum over parts: the capsule part is closer
    // (static box x in [9.5, 10.5], capsule x in [0.75, 1.25] -> 8.25).
    close(
        composite_static_obb_gap(&body, &far),
        9.5 - 1.25,
        1e-12,
        "separated gap",
    );
}

fn raw_contact_order_is_sorted(manifold: &CompositeContactManifold) {
    let mut previous: Option<(usize, usize)> = None;
    for contact in &manifold.contacts {
        let key = (contact.part_a, contact.part_b.unwrap_or(usize::MAX));
        if let Some(previous) = previous {
            assert!(
                previous <= key,
                "contact order not sorted: {previous:?} > {key:?}"
            );
        }
        previous = Some(key);
    }
}

#[test]
fn composite_contacts_against_static_capsule_and_sphere() {
    let body = two_part_body([0.0; 3], identity_quat());

    // Static capsule along Y at z = 0.5 overlaps the capsule part by 0.05
    // (0.25 + 0.30 - 0.50) and is far from the box part.
    let fixed_capsule =
        StaticOrientedCapsule3D::new([0.0, 2.0, 0.5], [0.0, 1.0, 0.0], 0.5, 0.3, 0.2, 0.25)
            .unwrap();
    let capsule_manifold = composite_static_capsule_contacts(&body, &fixed_capsule);
    assert_eq!(capsule_manifold.contacts.len(), 1);
    let contact = &capsule_manifold.contacts[0];
    assert_contact_close(
        contact,
        1,
        None,
        [0.0, 0.0, 1.0],
        0.05,
        "capsule vs capsule",
    );
    assert_eq!(contact.points.len(), 2, "parallel capsules give two points");
    close(contact.friction, 0.25, 1e-15, "fixed capsule friction");
    close(contact.restitution, 0.2, 1e-15, "capsule restitution");
    // Parallel capsule contact points sit at the midpoint of the two surfaces:
    // (0 + 0.5) / 2 + 0.5 * (0.25 - 0.30) = 0.225.
    for point in &contact.points {
        close(point.position[2], 0.225, 1e-9, "capsule contact z");
        close(
            point.target_local_position[2],
            point.position[2] - 0.5,
            1e-12,
            "target local z",
        );
    }
    // Determinism and ordering.
    assert_eq!(
        capsule_manifold,
        composite_static_capsule_contacts(&body, &fixed_capsule)
    );
    raw_contact_order_is_sorted(&capsule_manifold);
    close(
        composite_static_capsule_gap(&body, &fixed_capsule),
        -0.05,
        1e-12,
        "capsule gap",
    );
    assert!(composite_overlaps_static_capsule(&body, &fixed_capsule));

    // Static sphere: one sphere overlaps the box face on +X (0.5 + 0.3 - 0.6
    // = 0.2) and another overlaps the capsule on +Z (0.25 + 0.40 - 0.60 = 0.05).
    let box_sphere = StaticSphere3D::new([0.6, 0.0, 0.0], 0.3, 0.0, 0.4).unwrap();
    let box_contacts = composite_static_sphere_contacts(&body, &box_sphere);
    assert_eq!(box_contacts.contacts.len(), 1);
    assert_contact_close(
        &box_contacts.contacts[0],
        0,
        None,
        [1.0, 0.0, 0.0],
        0.2,
        "box vs sphere",
    );
    // Sphere-OBB contact points lie on the box surface.
    vec_close(
        box_contacts.contacts[0].points[0].position,
        [0.5, 0.0, 0.0],
        1e-12,
        "sphere contact on box face",
    );
    close(
        box_contacts.contacts[0].friction,
        0.4,
        1e-15,
        "fixed sphere friction",
    );

    let cap_sphere = StaticSphere3D::new([0.0, 2.0, 0.6], 0.4, 0.0, 0.4).unwrap();
    let cap_contacts = composite_static_sphere_contacts(&body, &cap_sphere);
    assert_eq!(cap_contacts.contacts.len(), 1);
    assert_contact_close(
        &cap_contacts.contacts[0],
        1,
        None,
        [0.0, 0.0, 1.0],
        0.05,
        "capsule vs sphere",
    );
    vec_close(
        cap_contacts.contacts[0].points[0].local_position,
        [0.0, 2.0, 0.6 - 0.4 + 0.5 * 0.05],
        1e-9,
        "capsule-sphere local point",
    );
    close(
        composite_static_sphere_gap(&body, &cap_sphere),
        -0.05,
        1e-12,
        "sphere gap",
    );
    assert!(composite_overlaps_sphere(&body, &cap_sphere));
    let far_sphere = StaticSphere3D::new([0.0, 10.0, 0.0], 0.5, 0.0, 0.4).unwrap();
    assert!(composite_static_sphere_contacts(&body, &far_sphere).is_empty());
    assert!(!composite_overlaps_sphere(&body, &far_sphere));
}

#[test]
fn composite_contacts_against_static_composite_and_dynamic_shapes() {
    let body = two_part_body([0.0; 3], identity_quat());

    // Static composite: part 0 box at (0.6, 0, 0) half [0.2, 0.5, 0.5] overlaps
    // the composite box by 0.1 on X; part 1 capsule at (0, 2, 0.5) overlaps the
    // composite capsule by 0.05 on Z. Static material (0.4 friction) is
    // prescribed; restitution is the max of both parts.
    let static_parts = vec![
        box_part(
            [0.6, 0.0, 0.0],
            identity_quat(),
            [0.2, 0.5, 0.5],
            1.0,
            0.05,
            0.9,
        ),
        capsule_part([0.0, 2.0, 0.5], identity_quat(), 0.5, 0.3, 1.0, 0.3, 0.4),
    ];
    let fixed = StaticOrientedComposite3D::from_parts(static_parts, [0.0; 3], identity_quat())
        .expect("valid static composite");
    let manifold = composite_static_composite_contacts(&body, &fixed);
    assert_eq!(manifold.contacts.len(), 2);
    assert_contact_close(
        &manifold.contacts[0],
        0,
        Some(0),
        [1.0, 0.0, 0.0],
        0.1,
        "box vs static composite box",
    );
    close(
        manifold.contacts[0].friction,
        0.9,
        1e-15,
        "static part friction",
    );
    close(
        manifold.contacts[0].restitution,
        0.2,
        1e-15,
        "static part restitution max",
    );
    assert_contact_close(
        &manifold.contacts[1],
        1,
        Some(1),
        [0.0, 0.0, 1.0],
        0.05,
        "capsule vs static composite capsule",
    );
    close(
        manifold.contacts[1].friction,
        0.4,
        1e-15,
        "static capsule friction",
    );
    close(
        manifold.contacts[1].restitution,
        0.3,
        1e-15,
        "static capsule restitution max",
    );
    raw_contact_order_is_sorted(&manifold);
    assert!(composite_overlaps_static_composite(&body, &fixed));
    close(
        composite_static_composite_gap(&body, &fixed),
        -0.1,
        1e-12,
        "static composite gap",
    );
    // Static composite local frame positions.
    for contact in &manifold.contacts {
        for point in &contact.points {
            vec_close(
                point.local_position,
                point.position,
                1e-12,
                "local position",
            );
            vec_close(
                point.target_local_position,
                point.position,
                1e-12,
                "target local position",
            );
        }
    }

    // Dynamic OBB target: normals point from the composite toward the box.
    let other_obb = ObbBody3D::new([0.6, 0.0, 0.0], [0.2, 0.5, 0.5], 1.0, 0.05, 0.2).unwrap();
    let obb_contacts = composite_dynamic_obb_contacts(&body, &other_obb);
    assert_eq!(obb_contacts.contacts.len(), 1);
    assert_contact_close(
        &obb_contacts.contacts[0],
        0,
        None,
        [1.0, 0.0, 0.0],
        0.1,
        "box vs dynamic obb",
    );
    // Two dynamic participants use the larger friction.
    close(
        obb_contacts.contacts[0].friction,
        0.9,
        1e-15,
        "dynamic obb friction",
    );
    close(
        obb_contacts.contacts[0].restitution,
        0.2,
        1e-15,
        "dynamic obb restitution",
    );

    // Dynamic capsule target.
    let other_capsule =
        OrientedCapsuleBody3D::new([0.0, 2.0, 0.5], [0.0, 1.0, 0.0], 0.5, 0.3, 1.0, 0.05, 0.2)
            .unwrap();
    let capsule_contacts = composite_dynamic_capsule_contacts(&body, &other_capsule);
    assert_eq!(capsule_contacts.contacts.len(), 1);
    assert_contact_close(
        &capsule_contacts.contacts[0],
        1,
        None,
        [0.0, 0.0, 1.0],
        0.05,
        "capsule vs dynamic capsule",
    );
    close(
        capsule_contacts.contacts[0].friction,
        0.7,
        1e-15,
        "dynamic capsule friction",
    );

    // Dynamic sphere target: box part vs sphere on +X.
    let other_sphere = SphereBody3D::new([0.6, 0.0, 0.0], 0.3, 1.0, 0.0, 0.2).unwrap();
    let sphere_contacts = composite_dynamic_sphere_contacts(&body, &other_sphere);
    assert_eq!(sphere_contacts.contacts.len(), 1);
    assert_contact_close(
        &sphere_contacts.contacts[0],
        0,
        None,
        [1.0, 0.0, 0.0],
        0.2,
        "box vs dynamic sphere",
    );

    // Dynamic composite target: same geometry as the static composite; normals
    // now point from `a` toward `b` and friction uses the larger material.
    let target = OrientedCompositeBody3D::from_parts(
        vec![
            box_part(
                [0.6, 0.0, 0.0],
                identity_quat(),
                [0.2, 0.5, 0.5],
                1.0,
                0.05,
                0.9,
            ),
            capsule_part([0.0, 2.0, 0.5], identity_quat(), 0.5, 0.3, 1.0, 0.05, 0.2),
        ],
        [0.0; 3],
        identity_quat(),
    )
    .unwrap();
    let ab = composite_composite_contacts(&body, &target);
    let ba = composite_composite_contacts(&target, &body);
    assert_eq!(ab.contacts.len(), 2);
    assert_eq!(ba.contacts.len(), 2);
    assert_contact_close(
        &ab.contacts[0],
        0,
        Some(0),
        [1.0, 0.0, 0.0],
        0.1,
        "dynamic composite a->b",
    );
    assert_contact_close(
        &ba.contacts[0],
        0,
        Some(0),
        [-1.0, 0.0, 0.0],
        0.1,
        "dynamic composite b->a",
    );
    close(
        ab.contacts[1].friction,
        0.7,
        1e-15,
        "dynamic composite friction",
    );
    close(
        ab.contacts[1].restitution,
        0.1,
        1e-15,
        "dynamic composite restitution",
    );
    raw_contact_order_is_sorted(&ab);
    assert!(composite_overlaps_composite(&body, &target));
    close(
        composite_composite_gap(&body, &target),
        -0.1,
        1e-12,
        "composite gap",
    );
    // Both directions report the same gap.
    close(
        composite_composite_gap(&target, &body),
        composite_composite_gap(&body, &target),
        1e-12,
        "gap symmetry",
    );
}

// ---------------------------------------------------------------------------
// Solver
// ---------------------------------------------------------------------------

#[test]
fn single_box_composite_matches_oriented_box_solver() {
    let floor = StaticObb3D::new([0.0, -0.5, 0.0], [10.0, 0.5, 10.0], 0.0, 0.6).unwrap();
    let gravity = [0.0, -9.81, 0.0];
    let dt = 1.0 / 60.0;

    // Axis-aligned drop.
    let mut obb_bodies = [ObbBody3D::new([0.0, 1.2, 0.0], [0.5; 3], 1.0, 0.0, 0.6).unwrap()];
    let mut composites = [single_box_body(
        [0.0, 1.2, 0.0],
        identity_quat(),
        [0.5; 3],
        1.0,
        0.0,
        0.6,
    )];
    let mut discrete_composites = composites.clone();
    for _ in 0..180 {
        physics::oriented_3d::step_oriented_bodies_3d(&mut obb_bodies, &[floor], gravity, dt, 10)
            .unwrap();
        composite_only_step(&mut composites, &[floor], gravity, dt, 10, false).unwrap();
        composite_only_step(&mut discrete_composites, &[floor], gravity, dt, 10, false).unwrap();
    }
    let obb = obb_bodies[0];
    let composite = &composites[0];
    vec_close(composite.center, obb.center, 1e-9, "axis-aligned center");
    assert!(
        quat_angle_between(composite.orientation, obb.orientation) < 1e-9,
        "axis-aligned orientation"
    );
    vec_close(
        composite.velocity,
        obb.velocity,
        1e-9,
        "axis-aligned velocity",
    );
    vec_close(
        composite.angular_velocity,
        obb.angular_velocity,
        1e-9,
        "axis-aligned angular velocity",
    );
    assert_eq!(composite.sleeping, obb.sleeping, "axis-aligned sleep");
    assert!(
        composite.sleeping,
        "single-box composite sleeps on the floor"
    );
    close(composite.center[1], 0.5, 0.03, "rest height");

    // Tilted drop: corner contact couples the normal impulse into rotation.
    let tilt = quat_axis([0.0, 0.0, 1.0], 0.4);
    let tilt_x = quat_axis([1.0, 0.0, 0.0], 0.2);
    let orientation = quat_mul(tilt, tilt_x);
    let mut obb_bodies = [ObbBody3D::new_oriented(
        [0.0, 1.4, 0.0],
        [0.5, 0.35, 0.45],
        orientation,
        1.0,
        0.1,
        0.5,
    )
    .unwrap()];
    let mut composites = [single_box_body(
        [0.0, 1.4, 0.0],
        orientation,
        [0.5, 0.35, 0.45],
        1.0,
        0.1,
        0.5,
    )];
    let mut saw_spin = false;
    for _ in 0..120 {
        physics::oriented_3d::step_oriented_bodies_3d(&mut obb_bodies, &[floor], gravity, dt, 10)
            .unwrap();
        composite_only_step(&mut composites, &[floor], gravity, dt, 10, false).unwrap();
        saw_spin |= composites[0]
            .angular_velocity
            .iter()
            .any(|value| value.abs() > 1e-3);
    }
    let obb = obb_bodies[0];
    let composite = &composites[0];
    vec_close(composite.center, obb.center, 1e-8, "tilted center");
    assert!(
        quat_angle_between(composite.orientation, obb.orientation) < 1e-8,
        "tilted orientation"
    );
    vec_close(composite.velocity, obb.velocity, 1e-8, "tilted velocity");
    vec_close(
        composite.angular_velocity,
        obb.angular_velocity,
        1e-8,
        "tilted angular velocity",
    );
    assert_eq!(composite.sleeping, obb.sleeping, "tilted sleep");
    assert!(saw_spin, "off-centre corner impact spins the box");
}

#[test]
fn composite_rests_sleeps_and_wakes_on_impulse() {
    let floor = StaticObb3D::new([0.0, -0.5, 0.0], [10.0, 0.5, 10.0], 0.0, 0.6).unwrap();
    let parts = vec![
        box_part(
            [0.2, 0.0, -0.1],
            identity_quat(),
            [0.35, 0.25, 0.4],
            2.0,
            0.0,
            0.6,
        ),
        capsule_part([-0.25, 0.1, 0.2], identity_quat(), 0.3, 0.15, 1.0, 0.0, 0.6),
    ];
    let mut bodies =
        [OrientedCompositeBody3D::from_parts(parts, [0.0, 1.5, 0.0], identity_quat()).unwrap()];
    let gravity = [0.0, -9.81, 0.0];
    for _ in 0..360 {
        composite_only_step(&mut bodies, &[floor], gravity, 1.0 / 60.0, 10, false).unwrap();
    }
    assert!(bodies[0].sleeping, "multi-part composite falls asleep");
    assert!(bodies[0].velocity == [0.0; 3], "sleeping clears velocity");
    assert_eq!(bodies[0].angular_velocity, [0.0; 3], "sleeping clears spin");
    let (aabb_min, aabb_max) = min_max(bodies[0].aabb());
    close(aabb_min[1], 0.0, 0.03, "resting AABB bottom on floor");
    assert!(aabb_max[1] > 0.3, "composite has height");
    let resting_center = bodies[0].center;
    let resting_orientation = bodies[0].orientation;

    // A sleeping body does not drift.
    for _ in 0..30 {
        composite_only_step(&mut bodies, &[floor], gravity, 1.0 / 60.0, 10, false).unwrap();
    }
    assert!(bodies[0].sleeping);
    vec_close(
        bodies[0].center,
        resting_center,
        1e-12,
        "sleeping center stays",
    );
    assert!(
        quat_angle_between(bodies[0].orientation, resting_orientation) < 1e-12,
        "sleeping orientation stays"
    );

    // An upward impulse wakes the body and lifts it off the floor.
    bodies[0].apply_impulse([0.0, 6.0, 0.0]).unwrap();
    assert!(!bodies[0].sleeping);
    for _ in 0..10 {
        composite_only_step(&mut bodies, &[floor], gravity, 1.0 / 60.0, 10, false).unwrap();
    }
    assert!(!bodies[0].sleeping, "lifted body stays awake");
    assert!(
        bodies[0].center[1] > resting_center[1] + 0.05,
        "impulse lifts the composite: {:?}",
        bodies[0].center
    );
}

#[test]
fn off_center_composite_settles_flat_and_sleeps() {
    // An L-shaped composite whose centre of mass is offset from the authoring
    // origin; dropped tilted, it should rotate under contact torques, settle
    // on its base and sleep with the centre of mass supported.
    let parts = vec![
        box_part(
            [0.0, 0.0, 0.0],
            identity_quat(),
            [0.6, 0.2, 0.5],
            2.0,
            0.0,
            0.7,
        ),
        box_part(
            [0.45, 0.6, 0.0],
            identity_quat(),
            [0.15, 0.4, 0.5],
            1.0,
            0.0,
            0.7,
        ),
    ];
    let start_orientation = quat_mul(
        quat_axis([0.0, 0.0, 1.0], 0.35),
        quat_axis([1.0, 0.0, 0.0], 0.2),
    );
    let mut bodies =
        [OrientedCompositeBody3D::from_parts(parts, [0.0, 1.8, 0.0], start_orientation).unwrap()];
    let floor = StaticObb3D::new([0.0, -0.5, 0.0], [12.0, 0.5, 12.0], 0.0, 0.7).unwrap();
    let gravity = [0.0, -9.81, 0.0];
    let mut max_spin = 0.0_f64;
    for _ in 0..600 {
        composite_only_step(&mut bodies, &[floor], gravity, 1.0 / 60.0, 12, false).unwrap();
        max_spin = max_spin.max(physics::math::norm(bodies[0].angular_velocity));
    }
    assert!(
        max_spin > 0.01,
        "contact torques rotate the composite: {max_spin}"
    );
    assert!(bodies[0].sleeping, "L-shaped composite settles and sleeps");
    let (aabb_min, _) = min_max(bodies[0].aabb());
    close(aabb_min[1], 0.0, 0.04, "L-shape rests on the floor");
    // The base part is flat on the floor at rest.
    let base = bodies[0].world_part(0).unwrap();
    match base {
        CompositeWorldShape::Box(obb) => {
            assert!(
                obb.axes()[1][1] > 0.9,
                "base box settled upright: {:?}",
                obb.axes()
            );
        }
        _ => unreachable!(),
    }
    // COM is above the floor and its projection lies inside the contact hull;
    // the composite must stay asleep after more steps.
    let com = bodies[0].center_of_mass_world();
    assert!(com[1] > 0.15, "COM above floor: {com:?}");
    let before = bodies[0].clone();
    for _ in 0..30 {
        composite_only_step(&mut bodies, &[floor], gravity, 1.0 / 60.0, 12, false).unwrap();
    }
    assert!(bodies[0].sleeping);
    vec_close(bodies[0].center, before.center, 1e-12, "settled center");
}

#[test]
fn two_composites_stack_and_sleep() {
    let floor = StaticObb3D::new([0.0, -0.5, 0.0], [10.0, 0.5, 10.0], 0.0, 0.6).unwrap();
    let bottom = single_box_body(
        [0.0, 0.25, 0.0],
        identity_quat(),
        [0.6, 0.25, 0.6],
        2.0,
        0.0,
        0.6,
    );
    let top = single_box_body(
        [0.0, 0.85, 0.0],
        identity_quat(),
        [0.4, 0.2, 0.4],
        1.0,
        0.0,
        0.6,
    );
    let mut bodies = [bottom, top];
    let gravity = [0.0, -9.81, 0.0];
    for _ in 0..300 {
        composite_only_step(&mut bodies, &[floor], gravity, 1.0 / 60.0, 12, false).unwrap();
    }
    assert!(bodies[0].sleeping, "bottom composite sleeps");
    assert!(bodies[1].sleeping, "top composite sleeps");
    close(bodies[0].center[1], 0.25, 0.03, "bottom rest height");
    close(
        bodies[1].center[1],
        0.25 + 0.25 + 0.2,
        0.04,
        "top rest height",
    );
    assert!(bodies[1].center[0].abs() < 0.05, "top stays centred");
    assert!(bodies[0].center[0].abs() < 0.05, "bottom stays centred");
    // No interpenetration at rest.
    let (_, bottom_max) = min_max(bodies[0].aabb());
    let (top_min, _) = min_max(bodies[1].aabb());
    let bottom_top = bottom_max[1];
    let top_bottom = top_min[1];
    assert!(
        top_bottom >= bottom_top - 0.03,
        "stack overlaps: top_bottom={top_bottom} bottom_top={bottom_top}"
    );
    // More ticks do not wake or move the stack.
    let before = bodies.clone();
    for _ in 0..30 {
        composite_only_step(&mut bodies, &[floor], gravity, 1.0 / 60.0, 12, false).unwrap();
    }
    assert!(bodies[0].sleeping && bodies[1].sleeping);
    vec_close(
        bodies[1].center,
        before[1].center,
        1e-12,
        "stack center stable",
    );
}

#[test]
fn friction_and_fixed_surface_rule() {
    let gravity = [0.0, -9.81, 0.0];
    let dt = 1.0 / 60.0;

    // Friction 0.5 stops a sliding composite: deceleration mu*g, stop time
    // ~0.61 s, slide distance v^2 / (2 mu g) ~= 0.92.
    let floor = StaticObb3D::new([0.0, -0.25, 0.0], [20.0, 0.25, 20.0], 0.0, 0.5).unwrap();
    let mut sliding = [single_box_body(
        [0.0, 0.5, 0.0],
        identity_quat(),
        [0.5; 3],
        1.0,
        0.0,
        0.5,
    )];
    sliding[0].velocity = [3.0, 0.0, 0.0];
    for _ in 0..120 {
        composite_only_step(&mut sliding, &[floor], gravity, dt, 12, false).unwrap();
    }
    assert!(
        sliding[0].velocity[0].abs() < 0.05,
        "friction stops the slide: v={:?}",
        sliding[0].velocity
    );
    assert!(
        (0.5..1.4).contains(&sliding[0].center[0]),
        "slide distance with friction: {:?}",
        sliding[0].center
    );
    assert!(sliding[0].sleeping, "stopped slider sleeps");

    // Frictionless floor: horizontal velocity is preserved and the body slides
    // for the whole tick budget.
    let slick = StaticObb3D::new([0.0, -0.25, 0.0], [20.0, 0.25, 20.0], 0.0, 0.0).unwrap();
    let mut gliding = [single_box_body(
        [0.0, 0.5, 0.0],
        identity_quat(),
        [0.5; 3],
        1.0,
        0.0,
        0.0,
    )];
    gliding[0].velocity = [3.0, 0.0, 0.0];
    for _ in 0..120 {
        composite_only_step(&mut gliding, &[slick], gravity, dt, 12, false).unwrap();
    }
    close(gliding[0].velocity[0], 3.0, 1e-6, "frictionless vx");
    close(
        gliding[0].center[0],
        6.0,
        0.1,
        "frictionless slide distance",
    );
    assert!(!gliding[0].sleeping, "sliding body stays awake");

    // A fixed surface prescribes friction: the floor's 0.1 wins over the
    // composite's 0.9, so a 2 m/s slide is only slightly slowed after 0.2 s.
    let rough = StaticObb3D::new([0.0, -0.25, 0.0], [20.0, 0.25, 20.0], 0.0, 0.1).unwrap();
    let mut fixed_rule = [single_box_body(
        [0.0, 0.5, 0.0],
        identity_quat(),
        [0.5; 3],
        1.0,
        0.0,
        0.9,
    )];
    fixed_rule[0].velocity = [2.0, 0.0, 0.0];
    for _ in 0..12 {
        composite_only_step(&mut fixed_rule, &[rough], gravity, dt, 12, false).unwrap();
    }
    let vx = fixed_rule[0].velocity[0];
    assert!(
        vx > 1.6 && vx < 1.95,
        "fixed-surface friction 0.1 should slow 2 m/s to ~1.8 by 0.2 s, got {vx}"
    );
}

#[test]
fn restitution_bounces_and_respects_threshold() {
    let dt = 1.0 / 60.0;
    let floor = StaticObb3D::new([0.0, -0.25, 0.0], [10.0, 0.25, 10.0], 0.0, 0.0).unwrap();
    // Body bottom touches the floor top (y = 0) at center y = 0.2.
    let make = |restitution: f64, vy: f64| {
        let mut body = single_box_body(
            [0.0, 0.2, 0.0],
            identity_quat(),
            [0.3, 0.2, 0.3],
            1.0,
            restitution,
            0.0,
        );
        body.velocity = [0.0, vy, 0.0];
        body
    };

    // Impact speed 4 > threshold: bounce speed = e * 4 = 3.2.
    let mut bouncy = [make(0.8, -4.0)];
    composite_only_step(&mut bouncy, &[floor], [0.0; 3], dt, 12, false).unwrap();
    close(bouncy[0].velocity[1], 3.2, 1e-6, "bounce velocity");
    assert!(
        bouncy[0]
            .angular_velocity
            .iter()
            .all(|value| value.abs() < 1e-9)
    );
    // The body leaves the floor on the next step.
    let y_after_hit = bouncy[0].center[1];
    composite_only_step(&mut bouncy, &[floor], [0.0; 3], dt, 12, false).unwrap();
    assert!(
        bouncy[0].center[1] > y_after_hit + 0.03,
        "restitution lifts the body: {:?} -> {:?}",
        y_after_hit,
        bouncy[0].center
    );

    // Inelastic floor: impact velocity vanishes.
    let mut dead = [make(0.0, -4.0)];
    composite_only_step(&mut dead, &[floor], [0.0; 3], dt, 12, false).unwrap();
    close(dead[0].velocity[1], 0.0, 1e-9, "inelastic velocity");

    // Impacts slower than the threshold do not bounce even with e = 0.8.
    let mut slow = [make(0.8, -0.4)];
    composite_only_step(&mut slow, &[floor], [0.0; 3], dt, 12, false).unwrap();
    close(slow[0].velocity[1], 0.0, 1e-9, "sub-threshold velocity");
}

#[test]
fn composite_collides_with_dynamic_obb_capsule_sphere_and_composite() {
    let floor = StaticObb3D::new([0.0, -0.5, 0.0], [20.0, 0.5, 20.0], 0.0, 0.4).unwrap();
    let gravity = [0.0, -9.81, 0.0];
    let dt = 1.0 / 60.0;
    let statics = CompositeStatics3D {
        obbs: &[floor],
        ..Default::default()
    };

    // Dynamic OBB moving into a resting composite.
    let mut composites = [single_box_body(
        [0.0, 0.5, 0.0],
        identity_quat(),
        [0.5; 3],
        2.0,
        0.1,
        0.5,
    )];
    let mut obbs = [ObbBody3D::new([-1.8, 0.5, 0.0], [0.3; 3], 1.0, 0.1, 0.5).unwrap()];
    obbs[0].velocity = [5.0, 0.0, 0.0];
    {
        let mut scene = CompositeBodies3D {
            composites: &mut composites,
            obbs: &mut obbs,
            ..Default::default()
        };
        for _ in 0..45 {
            step_oriented_composites_3d(&mut scene, &statics, gravity, dt, 10, false).unwrap();
        }
    }
    assert!(
        composites[0].center[0] > 0.05,
        "composite pushed by dynamic OBB: {:?}",
        composites[0].center
    );
    assert!(
        obbs[0].center[0] < composites[0].center[0],
        "dynamic OBB must not pass through the composite: obb={:?} composite={:?}",
        obbs[0].center,
        composites[0].center
    );

    // Dynamic capsule moving into a resting composite.
    let mut composites = [single_box_body(
        [0.0, 0.5, 0.0],
        identity_quat(),
        [0.5; 3],
        2.0,
        0.1,
        0.5,
    )];
    let mut capsules =
        [
            OrientedCapsuleBody3D::new([-1.8, 0.5, 0.0], [0.0, 1.0, 0.0], 0.4, 0.25, 1.0, 0.1, 0.5)
                .unwrap(),
        ];
    capsules[0].velocity = [5.0, 0.0, 0.0];
    {
        let mut scene = CompositeBodies3D {
            composites: &mut composites,
            capsules: &mut capsules,
            ..Default::default()
        };
        for _ in 0..45 {
            step_oriented_composites_3d(&mut scene, &statics, gravity, dt, 10, false).unwrap();
        }
    }
    assert!(
        composites[0].center[0] > 0.05,
        "composite pushed by dynamic capsule: {:?}",
        composites[0].center
    );
    assert!(
        capsules[0].center[0] < composites[0].center[0],
        "dynamic capsule must not pass through the composite: capsule={:?} composite={:?}",
        capsules[0].center,
        composites[0].center
    );

    // Dynamic sphere dropped onto a composite box.
    let mut composites = [single_box_body(
        [0.0, 0.5, 0.0],
        identity_quat(),
        [0.5; 3],
        2.0,
        0.1,
        0.5,
    )];
    let mut spheres = [SphereBody3D::new([0.0, 1.8, 0.0], 0.25, 1.0, 0.1, 0.5).unwrap()];
    {
        let mut scene = CompositeBodies3D {
            composites: &mut composites,
            spheres: &mut spheres,
            ..Default::default()
        };
        for _ in 0..240 {
            step_oriented_composites_3d(&mut scene, &statics, gravity, dt, 12, false).unwrap();
        }
    }
    let sphere = spheres[0];
    assert!(
        sphere.center[1] > 1.1 && sphere.center[1] < 1.35,
        "sphere rests on top of the composite: {:?}",
        sphere.center
    );
    close(
        composites[0].center[1],
        0.5,
        0.04,
        "composite stays on floor",
    );
    assert!(sphere.sleeping, "sphere sleeps on the composite");
    assert!(composites[0].sleeping, "loaded composite sleeps");

    // Two dynamic composites colliding head-on must not cross.
    let mut composites = [
        single_box_body([-1.8, 0.5, 0.0], identity_quat(), [0.4; 3], 1.0, 0.2, 0.3),
        single_box_body([1.8, 0.5, 0.0], identity_quat(), [0.4; 3], 1.0, 0.2, 0.3),
    ];
    composites[0].velocity = [4.0, 0.0, 0.0];
    composites[1].velocity = [-4.0, 0.0, 0.0];
    for _ in 0..60 {
        composite_only_step(&mut composites, &[floor], gravity, dt, 12, false).unwrap();
    }
    assert!(
        composites[0].center[0] < composites[1].center[0],
        "dynamic composites crossed: {:?} {:?}",
        composites[0].center,
        composites[1].center
    );
    let gap = composite_composite_gap(&composites[0], &composites[1]);
    assert!(gap > -0.05, "dynamic composites overlap: gap={gap}");
}

#[test]
fn composite_rests_on_static_composite_platform() {
    // Static composite platform made of two boxes side by side (top at y = 0).
    let platform_parts = vec![
        box_part(
            [-0.5, 0.0, 0.0],
            identity_quat(),
            [0.5, 0.25, 0.5],
            1.0,
            0.0,
            0.6,
        ),
        box_part(
            [0.5, 0.0, 0.0],
            identity_quat(),
            [0.5, 0.25, 0.5],
            1.0,
            0.0,
            0.6,
        ),
    ];
    let platform =
        StaticOrientedComposite3D::from_parts(platform_parts, [0.0, -0.25, 0.0], identity_quat())
            .unwrap();
    let mut bodies = [single_box_body(
        [0.2, 0.9, 0.0],
        identity_quat(),
        [0.35, 0.2, 0.35],
        1.5,
        0.0,
        0.6,
    )];
    let statics = CompositeStatics3D {
        composites: std::slice::from_ref(&platform),
        ..Default::default()
    };
    let mut scene = CompositeBodies3D::new(&mut bodies);
    for _ in 0..300 {
        step_oriented_composites_3d(
            &mut scene,
            &statics,
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            12,
            false,
        )
        .unwrap();
    }
    assert!(bodies[0].sleeping, "composite sleeps on static composite");
    close(
        bodies[0].center[1],
        0.2,
        0.04,
        "rests on static composite top",
    );
    let (min, _) = min_max(bodies[0].aabb());
    close(min[1], 0.0, 0.04, "bottom on platform");
    // A composite resting on a static composite is supported and does not
    // penetrate it.
    assert!(composite_static_composite_gap(&bodies[0], &platform) > -0.04);
}

// ---------------------------------------------------------------------------
// Conservative CCD
// ---------------------------------------------------------------------------

fn fast_falling_composite(center: [f64; 3], velocity: [f64; 3]) -> OrientedCompositeBody3D {
    let parts = vec![
        box_part([0.0; 3], identity_quat(), [0.5, 0.2, 0.3], 2.0, 0.0, 0.3),
        capsule_part([0.0, 0.35, 0.0], identity_quat(), 0.2, 0.1, 1.0, 0.0, 0.3),
    ];
    let mut body =
        OrientedCompositeBody3D::from_parts(parts, center, identity_quat()).expect("valid body");
    body.velocity = velocity;
    body
}

#[test]
fn ccd_fast_composite_does_not_tunnel_through_thin_floor_while_discrete_does() {
    let thin = StaticObb3D::new([0.0, 0.0, 0.0], [5.0, 0.02, 5.0], 0.0, 0.6).unwrap();
    let statics = CompositeStatics3D {
        obbs: &[thin],
        ..Default::default()
    };
    let mut bodies = [fast_falling_composite(
        [0.0, 10.0, 0.0],
        [0.0, -6000.0, 0.0],
    )];
    composite_ccd_step(&mut bodies, &statics, [0.0, -9.81, 0.0], 1.0 / 60.0, 8).unwrap();
    let (aabb_min, _) = min_max(bodies[0].aabb());
    assert!(
        bodies[0].center[1] > 0.1 && bodies[0].center[1] < 2.0,
        "ccd tunnelled through thin floor: {:?}",
        bodies[0].center
    );
    assert!(
        aabb_min[1] > -0.05,
        "composite below floor after ccd: bottom={}",
        aabb_min[1]
    );
    assert!(bodies[0].velocity[1] > -1.0, "v={:?}", bodies[0].velocity);

    // Discrete stepping tunnels through the same thin plate.
    let mut discrete = [fast_falling_composite(
        [0.0, 10.0, 0.0],
        [0.0, -6000.0, 0.0],
    )];
    composite_only_step(
        &mut discrete,
        &[thin],
        [0.0, -9.81, 0.0],
        1.0 / 60.0,
        8,
        false,
    )
    .unwrap();
    assert!(
        discrete[0].center[1] < 0.0,
        "discrete should tunnel for this setup: {:?}",
        discrete[0].center
    );
}

#[test]
fn ccd_rotating_composite_does_not_tunnel_through_wall_or_platform() {
    // Spinning composite flying at a thin wall.
    let wall = StaticObb3D::new([2.0, 0.0, 0.0], [0.05, 2.0, 2.0], 0.0, 0.0).unwrap();
    let wall_statics = CompositeStatics3D {
        obbs: std::slice::from_ref(&wall),
        ..Default::default()
    };
    let parts = vec![
        box_part([0.0; 3], identity_quat(), [0.7, 0.2, 0.25], 2.0, 0.0, 0.0),
        capsule_part([0.45, 0.0, 0.0], identity_quat(), 0.3, 0.15, 1.0, 0.0, 0.0),
    ];
    let mut spinner =
        OrientedCompositeBody3D::from_parts(parts, [-2.0, 0.0, 0.0], identity_quat()).unwrap();
    spinner.velocity = [300.0, 0.0, 0.0];
    spinner.angular_velocity = [0.0, 0.0, 20.0];
    let mut bodies = [spinner];
    for _ in 0..2 {
        composite_ccd_step(&mut bodies, &wall_statics, [0.0; 3], 1.0 / 60.0, 12).unwrap();
        assert!(
            bodies[0].center[0] < 2.0,
            "rotating composite tunnelled through wall: {:?}",
            bodies[0].center
        );
    }
    assert!(
        bodies[0].velocity[0] < 300.0,
        "wall did not slow the composite: v={:?}",
        bodies[0].velocity
    );
    // The impact couples spin into the normal impulse.
    assert!(
        (physics::math::norm(bodies[0].angular_velocity) - 20.0).abs() > 1e-6,
        "spin unchanged by impact: {:?}",
        bodies[0].angular_velocity
    );

    // Spinning composite dropping onto a very thin platform.
    let thin = StaticObb3D::new([0.0; 3], [5.0, 0.015625, 5.0], 0.0, 0.0).unwrap();
    let thin_statics = CompositeStatics3D {
        obbs: std::slice::from_ref(&thin),
        ..Default::default()
    };
    let parts = vec![
        box_part([0.0; 3], identity_quat(), [0.6, 0.2, 0.3], 2.0, 0.0, 0.0),
        capsule_part([0.3, 0.25, 0.0], identity_quat(), 0.35, 0.15, 1.0, 0.0, 0.0),
    ];
    let mut dropping =
        OrientedCompositeBody3D::from_parts(parts, [0.0, 1.0, 0.0], identity_quat()).unwrap();
    dropping.velocity = [2.0, -300.0, 0.0];
    dropping.angular_velocity = [0.0, 0.0, 30.0];
    let mut bodies = [dropping];
    composite_ccd_step(&mut bodies, &thin_statics, [0.0; 3], 1.0 / 60.0, 12).unwrap();
    let (aabb_min, _) = min_max(bodies[0].aabb());
    assert!(
        bodies[0].center[1] > 0.05 && aabb_min[1] > -0.05,
        "spinning composite tunnelled through platform: center={:?} bottom={}",
        bodies[0].center,
        aabb_min[1]
    );
    assert!(bodies[0].velocity[1] > -300.0, "v={:?}", bodies[0].velocity);
}

#[test]
fn ccd_composite_does_not_tunnel_through_static_capsule_or_sphere() {
    // Static capsule along Z through the origin.
    let static_capsule =
        StaticOrientedCapsule3D::new([0.0; 3], [0.0, 0.0, 1.0], 0.5, 0.25, 0.0, 0.6).unwrap();
    let capsule_statics = CompositeStatics3D {
        capsules: std::slice::from_ref(&static_capsule),
        ..Default::default()
    };
    let mut bodies = [fast_falling_composite([0.0, 8.0, 0.0], [0.0, -3000.0, 0.0])];
    composite_ccd_step(&mut bodies, &capsule_statics, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    // The composite box bottom (local y = -0.2) must stay above the capsule
    // top (y = +0.25): centre y >= 0.45.
    assert!(
        bodies[0].center[1] > 0.3 && bodies[0].center[1] < 2.0,
        "tunnelled through static capsule: {:?}",
        bodies[0].center
    );
    assert!(bodies[0].velocity[1] > -1.0, "v={:?}", bodies[0].velocity);

    // Static sphere radius 0.8 through the origin.
    let static_sphere = StaticSphere3D::new([0.0; 3], 0.8, 0.0, 0.6).unwrap();
    let sphere_statics = CompositeStatics3D {
        spheres: std::slice::from_ref(&static_sphere),
        ..Default::default()
    };
    let mut bodies = [fast_falling_composite([0.0, 8.0, 0.0], [0.0, -3000.0, 0.0])];
    composite_ccd_step(&mut bodies, &sphere_statics, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    // Box bottom above sphere top y = 0.8 -> centre y >= 1.0.
    assert!(
        bodies[0].center[1] > 0.8 && bodies[0].center[1] < 2.0,
        "tunnelled through static sphere: {:?}",
        bodies[0].center
    );
    assert!(bodies[0].velocity[1] > -1.0, "v={:?}", bodies[0].velocity);
}

#[test]
fn ccd_fast_dynamic_composites_do_not_cross_in_a_corridor() {
    let top = StaticObb3D::new([0.0, 1.0, 0.0], [10.0, 0.2, 2.0], 0.0, 0.0).unwrap();
    let bottom = StaticObb3D::new([0.0, -1.0, 0.0], [10.0, 0.2, 2.0], 0.0, 0.0).unwrap();
    let statics = CompositeStatics3D {
        obbs: &[top, bottom],
        ..Default::default()
    };
    let mut rng = 0x5eed_u64;
    let mut next = || {
        rng = rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((rng >> 11) as f64) / ((1_u64 << 53) as f64)
    };
    for case in 0..10 {
        let angle_a = (next() - 0.5) * 0.8;
        let angle_b = (next() - 0.5) * 0.8;
        let speed = 50.0 + 350.0 * next();
        let make = |x: f64, angle: f64| {
            let parts = vec![
                box_part([0.0; 3], identity_quat(), [0.35, 0.2, 0.25], 1.0, 0.5, 0.1),
                capsule_part([0.25, 0.0, 0.0], identity_quat(), 0.25, 0.12, 0.5, 0.5, 0.1),
            ];
            OrientedCompositeBody3D::from_parts(
                parts,
                [x, 0.0, 0.0],
                quat_axis([0.0, 0.0, 1.0], angle),
            )
            .unwrap()
        };
        let mut bodies = [make(-1.5, angle_a), make(1.5, angle_b)];
        bodies[0].velocity = [speed, (next() - 0.5) * 4.0, (next() - 0.5) * 2.0];
        bodies[1].velocity = [-speed, (next() - 0.5) * 4.0, (next() - 0.5) * 2.0];
        bodies[0].angular_velocity = [0.0, 0.0, (next() - 0.5) * 6.0];
        bodies[1].angular_velocity = [0.0, 0.0, (next() - 0.5) * 6.0];
        for _ in 0..2 {
            composite_ccd_step(&mut bodies, &statics, [0.0; 3], 1.0 / 60.0, 12).unwrap();
            assert!(
                bodies[0].center[0] < bodies[1].center[0],
                "case {case}: fast composites crossed: {:?} {:?}",
                bodies[0].center,
                bodies[1].center
            );
        }
    }
}

#[test]
fn ccd_and_discrete_slow_drop_settle_at_the_same_height() {
    let floor = StaticObb3D::new([0.0, -0.5, 0.0], [10.0, 0.5, 10.0], 0.0, 0.6).unwrap();
    let make = || {
        single_box_body(
            [0.0, 2.0, 0.0],
            identity_quat(),
            [0.5, 0.3, 0.5],
            1.0,
            0.0,
            0.6,
        )
    };
    let mut ccd = [make()];
    let mut discrete = [make()];
    let statics = CompositeStatics3D {
        obbs: std::slice::from_ref(&floor),
        ..Default::default()
    };
    for _ in 0..240 {
        composite_ccd_step(&mut ccd, &statics, [0.0, -9.81, 0.0], 1.0 / 60.0, 10).unwrap();
        composite_only_step(
            &mut discrete,
            &[floor],
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            10,
            false,
        )
        .unwrap();
    }
    assert!(ccd[0].sleeping, "ccd drop sleeps");
    assert!(discrete[0].sleeping, "discrete drop sleeps");
    close(ccd[0].center[1], 0.3, 0.03, "ccd rest height");
    close(discrete[0].center[1], 0.3, 0.03, "discrete rest height");
    close(
        ccd[0].center[1],
        discrete[0].center[1],
        0.02,
        "ccd and discrete agree",
    );
}

// ---------------------------------------------------------------------------
// Queries
// ---------------------------------------------------------------------------

#[test]
fn ray_composite_hits_nearest_part_and_handles_misses_and_rotation() {
    // Box at the origin; capsule at (0, 2, 0) with core y in [1.5, 2.5] and
    // radius 0.25.
    let body = two_part_body([0.0; 3], identity_quat());
    // From -X the box is hit first at x = -0.5 (distance 4.5).
    let hit = ray_oriented_composite_3d(&body, [-5.0, 0.0, 0.0], [1.0, 0.0, 0.0], 100.0)
        .expect("ray hits box");
    assert_eq!(hit.part_index, 0);
    close(hit.distance, 4.5, 1e-12, "box ray distance");
    vec_close(hit.point, [-0.5, 0.0, 0.0], 1e-12, "box ray point");
    vec_close(hit.normal, [-1.0, 0.0, 0.0], 1e-12, "box ray normal");

    // Max distance excludes the hit.
    assert!(ray_oriented_composite_3d(&body, [-5.0, 0.0, 0.0], [1.0, 0.0, 0.0], 4.0).is_none());

    // From +X at the capsule's height the capsule is hit at x = 0.25.
    let hit = ray_oriented_composite_3d(&body, [5.0, 2.0, 0.0], [-1.0, 0.0, 0.0], 100.0)
        .expect("ray hits capsule");
    assert_eq!(hit.part_index, 1);
    close(hit.distance, 4.75, 1e-12, "capsule ray distance");
    vec_close(hit.point, [0.25, 2.0, 0.0], 1e-12, "capsule ray point");
    vec_close(hit.normal, [1.0, 0.0, 0.0], 1e-12, "capsule ray normal");

    // Non-unit direction is normalized internally; from above the capsule top
    // (y = 2.5 + 0.25) is nearer than the box top (y = 0.5).
    let hit = ray_oriented_composite_3d(&body, [0.0, 5.0, 0.0], [0.0, -2.0, 0.0], 100.0)
        .expect("ray hits capsule from above");
    assert_eq!(hit.part_index, 1);
    close(hit.distance, 2.25, 1e-12, "non-unit ray distance");
    vec_close(hit.point, [0.0, 2.75, 0.0], 1e-12, "non-unit ray point");
    vec_close(hit.normal, [0.0, 1.0, 0.0], 1e-12, "non-unit ray normal");

    // Origin inside the box reports the exit.
    let hit = ray_oriented_composite_3d(&body, [0.0; 3], [1.0, 0.0, 0.0], 100.0)
        .expect("inside ray exits box");
    assert_eq!(hit.part_index, 0);
    close(hit.distance, 0.5, 1e-12, "inside exit distance");
    vec_close(hit.normal, [1.0, 0.0, 0.0], 1e-12, "inside exit normal");

    // Miss and invalid inputs.
    assert!(ray_oriented_composite_3d(&body, [0.0, 10.0, 0.0], [1.0, 0.0, 0.0], 100.0).is_none());
    assert!(ray_oriented_composite_3d(&body, [0.0; 3], [0.0; 3], 100.0).is_none());
    assert!(
        ray_oriented_composite_3d(&body, [f64::NAN, 0.0, 0.0], [1.0, 0.0, 0.0], 100.0).is_none()
    );
    assert!(ray_oriented_composite_3d(&body, [0.0; 3], [1.0, 0.0, 0.0], -1.0).is_none());

    // Rotate the body 90 degrees about Z: the capsule moves to (-2, 0, 0) with
    // its axis on X. A ray from -X now hits the capsule first.
    let rotated = two_part_body(
        [0.0; 3],
        quat_axis([0.0, 0.0, 1.0], std::f64::consts::FRAC_PI_2),
    );
    let hit = ray_oriented_composite_3d(&rotated, [-5.0, 0.0, 0.0], [1.0, 0.0, 0.0], 100.0)
        .expect("rotated ray hits capsule");
    assert_eq!(hit.part_index, 1, "capsule now lies ahead of the box on -X");
    close(hit.distance, 2.25, 1e-12, "rotated capsule distance");
    close(hit.point[0], -2.75, 1e-12, "rotated capsule hit x");
    // From above only the box remains.
    let hit = ray_oriented_composite_3d(&rotated, [0.0, 5.0, 0.0], [0.0, -1.0, 0.0], 100.0)
        .expect("rotated ray hits box");
    assert_eq!(hit.part_index, 0);
    close(hit.distance, 4.5, 1e-12, "rotated box distance");

    // Static composite ray matches the dynamic body.
    let fixed =
        StaticOrientedComposite3D::new(body.shape.clone(), body.center, body.orientation).unwrap();
    assert_eq!(
        ray_static_oriented_composite_3d(&fixed, [-5.0, 0.0, 0.0], [1.0, 0.0, 0.0], 100.0),
        ray_oriented_composite_3d(&body, [-5.0, 0.0, 0.0], [1.0, 0.0, 0.0], 100.0)
    );
}

#[test]
fn closest_point_and_distance_match_parts() {
    let body = two_part_body([0.0; 3], identity_quat());
    // Beside the capsule at (0, 2, 0): nearest point on the capsule surface.
    let point = [1.0, 2.0, 0.0];
    close(
        distance_point_composite(&body, point),
        0.75,
        1e-12,
        "capsule distance",
    );
    vec_close(
        closest_point_on_composite(&body, point),
        [0.25, 2.0, 0.0],
        1e-12,
        "capsule closest point",
    );
    // Above the box: the box is nearest (0.3 vs 0.45 to the capsule).
    let point = [0.0, 0.8, 0.0];
    close(
        distance_point_composite(&body, point),
        0.3,
        1e-12,
        "box distance",
    );
    vec_close(
        closest_point_on_composite(&body, point),
        [0.0, 0.5, 0.0],
        1e-12,
        "box closest point",
    );
    // Inside a box the solid distance is zero and the clamped point is the
    // query point itself.
    let point = [0.1, -0.2, 0.0];
    close(
        distance_point_composite(&body, point),
        0.0,
        1e-15,
        "inside distance",
    );
    vec_close(
        closest_point_on_composite(&body, point),
        point,
        1e-12,
        "inside box clamp",
    );
    // Inside the capsule: solid distance zero, closest boundary point projects
    // radially onto the capsule surface.
    let point = [0.1, 2.0, 0.0];
    close(
        distance_point_composite(&body, point),
        0.0,
        1e-15,
        "inside capsule distance",
    );
    let closest = closest_point_on_composite(&body, point);
    close(
        physics::math::norm(physics::math::sub(closest, point)),
        0.15,
        1e-12,
        "capsule boundary",
    );
    close(
        physics::math::norm(physics::math::sub(closest, [0.0, 2.0, 0.0])),
        0.25,
        1e-12,
        "capsule surface",
    );

    // Static query matches.
    let fixed =
        StaticOrientedComposite3D::new(body.shape.clone(), body.center, body.orientation).unwrap();
    assert_eq!(
        closest_point_on_static_oriented_composite(&fixed, [1.0, 2.0, 0.0]),
        closest_point_on_composite(&body, [1.0, 2.0, 0.0])
    );
    close(
        distance_point_static_oriented_composite(&fixed, [1.0, 2.0, 0.0]),
        0.75,
        1e-12,
        "static distance",
    );
    assert!(distance_point_composite(&body, [f64::NAN, 0.0, 0.0]).is_nan());
    assert!(
        closest_point_on_composite(&body, [f64::INFINITY, 0.0, 0.0])
            .iter()
            .all(|value| value.is_nan())
    );
}

#[test]
fn contacts_are_rigid_transform_equivariant() {
    let body = two_part_body([0.4, -0.3, 0.2], quat_axis([0.0, 0.0, 1.0], 0.3));
    let fixed = StaticObb3D::new([0.75, 0.0, 0.0], [0.3, 0.6, 0.6], 0.1, 0.4).unwrap();
    let baseline = composite_static_obb_contacts(&body, &fixed);
    assert!(!baseline.is_empty());

    let transform = quat_mul(
        quat_axis([1.0, 0.0, 0.0], 0.7),
        quat_axis([0.0, 0.0, 1.0], -0.5),
    );
    let translation = [3.0, -2.0, 5.0];
    let rotate_point =
        |point: [f64; 3]| physics::math::add(translation, quat_rotate(transform, point));
    let body_rotated = two_part_body(
        rotate_point(body.center),
        quat_mul(transform, body.orientation),
    );
    let fixed_rotated = StaticObb3D::new_oriented(
        rotate_point(fixed.center),
        fixed.half_extents,
        quat_mul(transform, fixed.rotation),
        fixed.restitution,
        fixed.friction,
    )
    .unwrap();
    let rotated = composite_static_obb_contacts(&body_rotated, &fixed_rotated);
    assert_eq!(rotated.contacts.len(), baseline.contacts.len());
    for (original, moved) in baseline.contacts.iter().zip(&rotated.contacts) {
        assert_eq!(original.part_a, moved.part_a);
        assert_eq!(original.part_b, moved.part_b);
        assert_eq!(original.points.len(), moved.points.len());
        close(original.friction, moved.friction, 1e-15, "friction");
        close(
            original.restitution,
            moved.restitution,
            1e-15,
            "restitution",
        );
        vec_close(
            quat_rotate(transform, original.normal),
            moved.normal,
            1e-9,
            "equivariant normal",
        );
        // Contact points are sorted lexicographically in world space, so a
        // rotation may permute their order; match them as a set.
        let mut used = vec![false; moved.points.len()];
        for point_a in &original.points {
            let expected = rotate_point(point_a.position);
            let matched = moved.points.iter().enumerate().find(|(index, point_b)| {
                !used[*index]
                    && physics::math::norm(physics::math::sub(expected, point_b.position)) < 1e-8
            });
            let (index, point_b) = matched.unwrap_or_else(|| {
                panic!("no rotated match for contact point {point_a:?} -> {expected:?}")
            });
            used[index] = true;
            close(
                point_a.penetration,
                point_b.penetration,
                1e-9,
                "equivariant penetration",
            );
        }
        assert!(used.into_iter().all(|value| value));
    }
    close(
        composite_static_obb_gap(&body, &fixed),
        composite_static_obb_gap(&body_rotated, &fixed_rotated),
        1e-9,
        "equivariant gap",
    );
}

// ---------------------------------------------------------------------------
// Randomized geometry, contacts, CCD and determinism
// ---------------------------------------------------------------------------

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }

    fn unit(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) / ((1_u64 << 53) as f64)
    }

    fn range(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }

    fn orientation(&mut self) -> [f64; 4] {
        let axis = [
            self.range(-1.0, 1.0),
            self.range(-1.0, 1.0),
            self.range(-1.0, 1.0),
        ];
        let length = physics::math::norm(axis);
        if length < 1e-6 {
            return identity_quat();
        }
        quat_axis(
            physics::math::scale(axis, 1.0 / length),
            self.range(-std::f64::consts::PI, std::f64::consts::PI),
        )
    }
}

fn random_part(rng: &mut Rng) -> CompositePart {
    let offset = [
        rng.range(-0.8, 0.8),
        rng.range(-0.8, 0.8),
        rng.range(-0.8, 0.8),
    ];
    let orientation = rng.orientation();
    let mass = rng.range(0.3, 3.0);
    let restitution = rng.range(0.0, 0.5);
    let friction = rng.range(0.0, 0.9);
    if rng.unit() < 0.5 {
        let half_extents = [
            rng.range(0.08, 0.5),
            rng.range(0.08, 0.5),
            rng.range(0.08, 0.5),
        ];
        box_part(
            offset,
            orientation,
            half_extents,
            mass,
            restitution,
            friction,
        )
    } else {
        let half_segment = rng.range(0.0, 0.5);
        let radius = rng.range(0.08, 0.3);
        capsule_part(
            offset,
            orientation,
            half_segment,
            radius,
            mass,
            restitution,
            friction,
        )
    }
}

fn random_composite(rng: &mut Rng, min_parts: usize, max_parts: usize) -> OrientedCompositeBody3D {
    let count = min_parts + (rng.next_u64() as usize) % (max_parts - min_parts + 1);
    let parts = (0..count).map(|_| random_part(rng)).collect();
    let center = [
        rng.range(-0.8, 0.8),
        rng.range(-0.8, 0.8),
        rng.range(-0.8, 0.8),
    ];
    let orientation = rng.orientation();
    OrientedCompositeBody3D::from_parts(parts, center, orientation).expect("random composite valid")
}

fn random_static_obb(rng: &mut Rng, near: [f64; 3]) -> StaticObb3D {
    StaticObb3D::new_oriented(
        [
            near[0] + rng.range(-1.2, 1.2),
            near[1] + rng.range(-1.2, 1.2),
            near[2] + rng.range(-1.2, 1.2),
        ],
        [
            rng.range(0.1, 0.7),
            rng.range(0.1, 0.7),
            rng.range(0.1, 0.7),
        ],
        rng.orientation(),
        rng.range(0.0, 0.8),
        rng.range(0.0, 1.0),
    )
    .expect("valid random static obb")
}

fn world_part_center(shape: CompositeWorldShape) -> [f64; 3] {
    match shape {
        CompositeWorldShape::Box(obb) => obb.center,
        CompositeWorldShape::Capsule(capsule) => capsule.center,
        CompositeWorldShape::Sphere { center, .. } => center,
    }
}

#[test]
fn randomized_geometry_mass_queries_and_contacts() {
    let mut rng = Rng::new(0x00C0_FFEE_1234_5678);
    for case in 0..24 {
        let body = random_composite(&mut rng, 1, 4);
        assert!(body.valid(), "case {case}: random body valid");
        let mass = body.mass();
        assert!(mass > 0.0);
        let inertia = body.inertia_local();
        let inverse = body.inverse_inertia_local();
        let local_scale = inertia
            .iter()
            .flatten()
            .fold(0.0_f64, |best, value| best.max(value.abs()))
            .max(1.0);
        for row in 0..3 {
            assert!(
                inertia[row][row] > 0.0,
                "case {case}: positive inertia diagonal"
            );
            for column in 0..3 {
                close(
                    inertia[row][column],
                    inertia[column][row],
                    1e-9 * local_scale,
                    "inertia symmetric",
                );
            }
        }
        let product = physics::math::mat3_mul(inertia, inverse);
        for row in 0..3 {
            for column in 0..3 {
                let expected = if row == column { 1.0 } else { 0.0 };
                close(product[row][column], expected, 1e-7, "random I * I^-1");
            }
        }
        let world = body.inertia_world();
        let world_inverse = body.inverse_inertia_world();
        let world_product = physics::math::mat3_mul(world, world_inverse);
        for row in 0..3 {
            for column in 0..3 {
                let expected = if row == column { 1.0 } else { 0.0 };
                close(
                    world_product[row][column],
                    expected,
                    1e-7,
                    "random world I * I^-1",
                );
            }
        }
        // Origin inertia = COM inertia + parallel-axis shift.
        let com = body.center_of_mass_local();
        let origin = body.inertia_local_about_origin();
        let com_squared = physics::math::dot(com, com);
        for row in 0..3 {
            for column in 0..3 {
                let identity = if row == column { 1.0 } else { 0.0 };
                let expected =
                    inertia[row][column] + mass * (identity * com_squared - com[row] * com[column]);
                close(origin[row][column], expected, 1e-8, "random origin inertia");
            }
        }
        vec_close(
            body.center_of_mass_world(),
            physics::math::add(body.center, quat_rotate(body.orientation, com)),
            1e-10,
            "random world com",
        );
        // Composite AABB encloses every part AABB.
        let (aabb_min, aabb_max) = min_max(body.aabb());
        for shape in body.world_parts() {
            let (part_min, part_max) = min_max(shape.aabb());
            for axis in 0..3 {
                assert!(aabb_min[axis] <= part_min[axis] + 1e-12);
                assert!(aabb_max[axis] >= part_max[axis] - 1e-12);
            }
        }

        // Random query points: distance and closest point match an independent
        // minimum over the world parts.
        for _ in 0..6 {
            let point = [
                body.center[0] + rng.range(-4.0, 4.0),
                body.center[1] + rng.range(-4.0, 4.0),
                body.center[2] + rng.range(-4.0, 4.0),
            ];
            let mut expected_distance = f64::INFINITY;
            for shape in body.world_parts() {
                let distance = shape.distance(point);
                if distance.is_finite() {
                    expected_distance = expected_distance.min(distance);
                }
            }
            let actual_distance = distance_point_composite(&body, point);
            close(
                actual_distance,
                expected_distance,
                1e-9,
                "random point distance",
            );
            if expected_distance > 1e-6 {
                let closest = closest_point_on_composite(&body, point);
                close(
                    physics::math::norm(physics::math::sub(closest, point)),
                    expected_distance,
                    1e-8,
                    "random closest point distance",
                );
            }
        }

        // Ray aimed at each part centre matches the min over single-part bodies.
        let direction_raw = [
            rng.range(-1.0, 1.0),
            rng.range(-1.0, 1.0),
            rng.range(-1.0, 1.0),
        ];
        let direction = physics::math::scale(
            direction_raw,
            1.0 / physics::math::norm(direction_raw).max(1e-9),
        );
        let target = world_part_center(
            body.world_part((rng.next_u64() as usize) % body.world_part_count())
                .expect("part exists"),
        );
        let origin = physics::math::sub(target, physics::math::scale(direction, 8.0));
        let hit = ray_oriented_composite_3d(&body, origin, direction, 20.0)
            .unwrap_or_else(|| panic!("case {case}: ray aimed at part centre missed"));
        let mut independent_distance = f64::INFINITY;
        for index in 0..body.world_part_count() {
            let single = OrientedCompositeBody3D::from_parts(
                vec![body.shape.parts[index]],
                body.center,
                body.orientation,
            )
            .expect("single-part body");
            if let Some(single_hit) = ray_oriented_composite_3d(&single, origin, direction, 20.0) {
                independent_distance = independent_distance.min(single_hit.distance);
            }
        }
        close(
            hit.distance,
            independent_distance,
            1e-9,
            "random ray distance",
        );
        vec_close(
            hit.point,
            physics::math::add(origin, physics::math::scale(direction, hit.distance)),
            1e-9,
            "random ray point",
        );
        close(
            physics::math::norm(hit.normal),
            1.0,
            1e-9,
            "random ray normal",
        );

        // Contacts against a random static OBB: deterministic, ordered, in
        // local and world frames, consistent with gap/overlap helpers.
        let fixed = random_static_obb(&mut rng, body.center);
        let contacts = composite_static_obb_contacts(&body, &fixed);
        assert_eq!(
            contacts,
            composite_static_obb_contacts(&body, &fixed),
            "case {case}: deterministic contacts"
        );
        raw_contact_order_is_sorted(&contacts);
        let gap = composite_static_obb_gap(&body, &fixed);
        assert_eq!(
            composite_overlaps_static_obb(&body, &fixed),
            gap <= 0.0,
            "case {case}: overlap flag matches gap"
        );
        if gap < -1e-9 {
            assert!(
                !contacts.is_empty(),
                "case {case}: overlapping bodies (gap={gap}) produced no contact"
            );
        }
        if gap > 0.02 {
            assert!(
                contacts.is_empty(),
                "case {case}: separated bodies (gap={gap}) produced contacts"
            );
        }
        let obb = fixed.obb();
        for contact in &contacts.contacts {
            close(
                physics::math::norm(contact.normal),
                1.0,
                1e-9,
                "random contact unit normal",
            );
            for point in &contact.points {
                assert!(point.penetration.is_finite());
                assert!(
                    point.penetration > -0.02,
                    "case {case}: contact within tolerance band: {}",
                    point.penetration
                );
                vec_close(
                    composite_local_to_world(&body, point.local_position),
                    point.position,
                    1e-9,
                    "contact local frame",
                );
                let world_from_target = physics::math::add(
                    obb.center,
                    quat_rotate(obb.rotation, point.target_local_position),
                );
                vec_close(
                    world_from_target,
                    point.position,
                    1e-9,
                    "contact target frame",
                );
            }
        }
    }
}

#[test]
fn randomized_ccd_does_not_tunnel_translating_or_rotating_composites() {
    let wall = StaticObb3D::new([2.0, 0.0, 0.0], [0.05, 4.0, 4.0], 0.0, 0.3).unwrap();
    let platform = StaticObb3D::new([0.0, 0.0, 0.0], [6.0, 0.015625, 6.0], 0.0, 0.3).unwrap();
    let wall_statics = CompositeStatics3D {
        obbs: std::slice::from_ref(&wall),
        ..Default::default()
    };
    let platform_statics = CompositeStatics3D {
        obbs: std::slice::from_ref(&platform),
        ..Default::default()
    };
    let mut rng = Rng::new(0x0CCD_5EED_1234_5678);

    for case in 0..16 {
        // Fast translating and rotating composite aimed at a thin wall.
        let mut body = random_composite(&mut rng, 2, 3);
        body.center = [
            -3.0 - rng.range(0.0, 1.0),
            rng.range(-0.5, 0.5),
            rng.range(-0.5, 0.5),
        ];
        body.orientation = rng.orientation();
        body.velocity = [
            rng.range(60.0, 560.0),
            rng.range(-4.0, 4.0),
            rng.range(-3.0, 3.0),
        ];
        body.angular_velocity = [
            rng.range(-15.0, 15.0),
            rng.range(-15.0, 15.0),
            rng.range(-15.0, 15.0),
        ];
        let mut bodies = [body];
        for _ in 0..2 {
            composite_ccd_step(&mut bodies, &wall_statics, [0.0; 3], 1.0 / 60.0, 12).unwrap();
        }
        assert!(bodies[0].valid(), "case {case}: wall body state finite");
        for index in 0..bodies[0].world_part_count() {
            let center = world_part_center(bodies[0].world_part(index).unwrap());
            assert!(
                center[0] < 2.02,
                "case {case}: part {index} crossed the thin wall: {center:?}"
            );
        }

        // Fast falling and spinning composite aimed at a very thin platform.
        let mut body = random_composite(&mut rng, 2, 3);
        body.center = [
            rng.range(-0.5, 0.5),
            3.0 + rng.range(0.0, 1.0),
            rng.range(-0.5, 0.5),
        ];
        body.orientation = rng.orientation();
        body.velocity = [
            rng.range(-4.0, 4.0),
            -rng.range(60.0, 560.0),
            rng.range(-3.0, 3.0),
        ];
        body.angular_velocity = [
            rng.range(-20.0, 20.0),
            rng.range(-20.0, 20.0),
            rng.range(-20.0, 20.0),
        ];
        let mut bodies = [body];
        for _ in 0..2 {
            composite_ccd_step(&mut bodies, &platform_statics, [0.0; 3], 1.0 / 60.0, 12).unwrap();
        }
        assert!(bodies[0].valid(), "case {case}: platform body state finite");
        for index in 0..bodies[0].world_part_count() {
            let center = world_part_center(bodies[0].world_part(index).unwrap());
            assert!(
                center[1] > -0.02,
                "case {case}: part {index} crossed the thin platform: {center:?}"
            );
        }
    }
}

#[test]
fn randomized_solver_is_deterministic_and_contains_composites_above_the_floor() {
    let floor = StaticObb3D::new([0.0, -0.5, 0.0], [20.0, 0.5, 20.0], 0.0, 0.5).unwrap();
    let gravity = [0.0, -9.81, 0.0];
    let dt = 1.0 / 60.0;
    let mut rng = Rng::new(0x50F7_1234_ABCD_9876);
    let initial: Vec<OrientedCompositeBody3D> = (0..5)
        .map(|_| {
            let mut body = random_composite(&mut rng, 1, 4);
            body.center = [
                rng.range(-1.5, 1.5),
                2.2 + rng.range(0.0, 0.8),
                rng.range(-1.5, 1.5),
            ];
            body.velocity = [
                rng.range(-2.0, 2.0),
                rng.range(-1.0, 1.0),
                rng.range(-2.0, 2.0),
            ];
            body.angular_velocity = [
                rng.range(-3.0, 3.0),
                rng.range(-3.0, 3.0),
                rng.range(-3.0, 3.0),
            ];
            body
        })
        .collect();

    // Identical inputs produce bit-identical results: deterministic ordering and
    // tie-breaks throughout the solver.
    let mut first = initial.clone();
    let mut second = initial.clone();
    for _ in 0..180 {
        composite_only_step(&mut first, &[floor], gravity, dt, 10, false).unwrap();
        composite_only_step(&mut second, &[floor], gravity, dt, 10, false).unwrap();
    }
    assert_eq!(first, second, "solver must be deterministic");
    // Rolling capsules without rolling resistance keep rolling, so a random
    // scene is not guaranteed to sleep every body; with more time most bodies
    // settle while the deterministic rolling body stays awake and on the floor.
    let mut settled = first;
    for _ in 0..420 {
        composite_only_step(&mut settled, &[floor], gravity, dt, 10, false).unwrap();
    }
    let mut sleeping = 0usize;
    for body in &settled {
        assert!(body.valid());
        assert!(body.center.iter().all(|value| value.is_finite()));
        if body.sleeping {
            sleeping += 1;
        }
        for index in 0..body.world_part_count() {
            let center = world_part_center(body.world_part(index).unwrap());
            assert!(
                center[1] > -0.25,
                "composite part penetrated the floor: {center:?}"
            );
        }
    }
    assert!(
        sleeping >= 3,
        "most random composites settle and sleep: {sleeping}/5"
    );

    // The same scene through conservative CCD stays finite and above the floor.
    let mut ccd = initial;
    let statics = CompositeStatics3D {
        obbs: std::slice::from_ref(&floor),
        ..Default::default()
    };
    for _ in 0..120 {
        composite_ccd_step(&mut ccd, &statics, gravity, dt, 12).unwrap();
    }
    for body in &ccd {
        assert!(body.valid());
        assert!(body.center.iter().all(|value| value.is_finite()));
        for index in 0..body.world_part_count() {
            let center = world_part_center(body.world_part(index).unwrap());
            assert!(
                center[1] > -0.25,
                "ccd composite part penetrated the floor: {center:?}"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Validation, atomicity and capacity
// ---------------------------------------------------------------------------

#[test]
fn construction_validation_rejects_bad_parts_bodies_and_configs() {
    // Shape list validation.
    assert_eq!(
        CompositeShape::new(Vec::new()).unwrap_err(),
        OrientedComposite3dError::InvalidBody
    );
    let too_many =
        vec![box_part([0.0; 3], identity_quat(), [0.5; 3], 1.0, 0.0, 0.5); MAX_PARTS_3D + 1];
    assert_eq!(
        CompositeShape::new(too_many).unwrap_err(),
        OrientedComposite3dError::Capacity
    );
    assert_eq!(
        OrientedCompositeBody3D::from_parts(Vec::new(), [0.0; 3], identity_quat()).unwrap_err(),
        OrientedComposite3dError::InvalidBody
    );
    assert_eq!(
        StaticOrientedComposite3D::from_parts(Vec::new(), [0.0; 3], identity_quat()).unwrap_err(),
        OrientedComposite3dError::InvalidBody
    );

    // Part validation.
    assert_eq!(
        CompositePart::box_at([0.0; 3], [0.0, 0.5, 0.5], 1.0, 0.0, 0.5).unwrap_err(),
        OrientedComposite3dError::InvalidBody
    );
    assert_eq!(
        CompositePart::box_at([0.0; 3], [0.5; 3], 1.0, 1.1, 0.5).unwrap_err(),
        OrientedComposite3dError::InvalidBody
    );
    assert_eq!(
        CompositePart::box_at([0.0; 3], [0.5; 3], 1.0, 0.0, -0.1).unwrap_err(),
        OrientedComposite3dError::InvalidBody
    );
    assert_eq!(
        CompositePart::capsule_at([0.0; 3], -0.1, 0.2, 1.0, 0.0, 0.5).unwrap_err(),
        OrientedComposite3dError::InvalidBody
    );
    assert_eq!(
        CompositePart::capsule_at([0.0; 3], 0.2, 0.0, 1.0, 0.0, 0.5).unwrap_err(),
        OrientedComposite3dError::InvalidBody
    );
    assert_eq!(
        CompositePart::boxed([0.0; 3], [0.0; 4], [0.5; 3], 1.0, 0.0, 0.5).unwrap_err(),
        OrientedComposite3dError::InvalidBody
    );
    assert_eq!(
        CompositePart::boxed(
            [f64::NAN, 0.0, 0.0],
            identity_quat(),
            [0.5; 3],
            1.0,
            0.0,
            0.5
        )
        .unwrap_err(),
        OrientedComposite3dError::InvalidBody
    );
    // A zero-mass part is geometrically valid; a zero-total-mass shape is valid
    // geometry for static use but not a valid dynamic body.
    let zero_mass = vec![box_part([0.0; 3], identity_quat(), [0.5; 3], 0.0, 0.0, 0.5)];
    let shape = CompositeShape::new(zero_mass).unwrap();
    assert!(shape.geometry_valid());
    assert!(!shape.valid());
    assert_eq!(
        OrientedCompositeBody3D::new(shape.clone(), [0.0; 3], identity_quat()).unwrap_err(),
        OrientedComposite3dError::InvalidBody
    );
    let fixed = StaticOrientedComposite3D::new(shape, [0.0, -0.5, 0.0], identity_quat()).unwrap();
    assert!(fixed.valid());

    // A zero-mass static composite still collides correctly.
    let mut bodies = [single_box_body(
        [0.0, 0.8, 0.0],
        identity_quat(),
        [0.3; 3],
        1.0,
        0.0,
        0.5,
    )];
    let statics = CompositeStatics3D {
        composites: std::slice::from_ref(&fixed),
        ..Default::default()
    };
    {
        let mut scene = CompositeBodies3D::new(&mut bodies);
        for _ in 0..180 {
            step_oriented_composites_3d(
                &mut scene,
                &statics,
                [0.0, -9.81, 0.0],
                1.0 / 60.0,
                10,
                false,
            )
            .unwrap();
        }
    }
    close(
        bodies[0].center[1],
        0.3,
        0.05,
        "rests on zero-mass static composite",
    );
    assert!(bodies[0].sleeping);

    // Non-unit orientation is normalized; a zero quaternion is rejected.
    let mut body = OrientedCompositeBody3D::from_parts(
        vec![box_part([0.0; 3], identity_quat(), [0.5; 3], 1.0, 0.0, 0.5)],
        [0.0; 3],
        [0.0, 0.0, 0.0, 3.0],
    )
    .unwrap();
    let quat_length: f64 = body
        .orientation
        .iter()
        .map(|value| value * value)
        .sum::<f64>()
        .sqrt();
    close(quat_length, 1.0, 1e-12, "normalized orientation");
    assert_eq!(
        body.set_orientation([0.0; 4]),
        Err(OrientedComposite3dError::InvalidBody)
    );
    assert!(body.valid());
    let mut broken = box_part([0.0; 3], identity_quat(), [0.5; 3], 1.0, 0.0, 0.5);
    broken.local_orientation = [0.0, 0.0, 0.0, 2.0];
    assert!(!broken.valid());
    assert_eq!(
        CompositeShape::new(vec![broken]).unwrap_err(),
        OrientedComposite3dError::InvalidBody
    );
    let mut fixed_bad = fixed.clone();
    fixed_bad.orientation = [0.0; 4];
    assert!(!fixed_bad.valid());
}

#[test]
fn step_errors_are_atomic_and_capacity_limits_are_enforced() {
    let floor = StaticObb3D::new([0.0, -0.5, 0.0], [10.0, 0.5, 10.0], 0.0, 0.5).unwrap();
    let gravity = [0.0, -9.81, 0.0];
    let dt = 1.0 / 60.0;
    let valid_body = || single_box_body([0.0, 1.0, 0.0], identity_quat(), [0.4; 3], 1.0, 0.0, 0.5);

    // --- invalid configuration: every input stays unchanged -----------------
    let mut bodies = [valid_body(), valid_body()];
    bodies[1].center = [2.0, 1.0, 0.0];
    let snapshot = bodies.clone();
    let statics = CompositeStatics3D {
        obbs: std::slice::from_ref(&floor),
        ..Default::default()
    };
    for (gravity_value, dt_value, iterations) in [
        ([f64::NAN, 0.0, 0.0], dt, 8usize),
        ([0.0, -9.81, 0.0], 0.0, 8),
        ([0.0, -9.81, 0.0], -0.1, 8),
        ([0.0, -9.81, 0.0], 1.5, 8),
        ([0.0, -9.81, 0.0], dt, 0),
        ([0.0, -9.81, 0.0], dt, MAX_ITERATIONS + 1),
    ] {
        {
            let mut scene = CompositeBodies3D {
                composites: &mut bodies,
                ..Default::default()
            };
            assert_eq!(
                step_oriented_composites_3d(
                    &mut scene,
                    &statics,
                    gravity_value,
                    dt_value,
                    iterations,
                    false
                ),
                Err(OrientedComposite3dError::InvalidConfig)
            );
        }
        assert_eq!(bodies, snapshot, "invalid config must not modify bodies");
    }

    // --- invalid dynamic bodies and statics ---------------------------------
    let mut bodies = [valid_body()];
    bodies[0].center = [f64::NAN, 1.0, 0.0];
    let snapshot = bodies.clone();
    {
        let mut scene = CompositeBodies3D::new(&mut bodies);
        assert_eq!(
            step_oriented_composites_3d(&mut scene, &statics, gravity, dt, 8, false),
            Err(OrientedComposite3dError::InvalidBody)
        );
    }
    // NaN fields compare unequal under `PartialEq`; compare the full debug
    // representation to confirm the input was not touched.
    assert_eq!(
        format!("{bodies:?}"),
        format!("{snapshot:?}"),
        "invalid body must not be modified"
    );

    let mut bodies = [valid_body()];
    bodies[0].orientation = [0.0, 0.0, 0.0, 2.0];
    let snapshot = bodies.clone();
    {
        let mut scene = CompositeBodies3D::new(&mut bodies);
        assert_eq!(
            step_oriented_composites_3d(&mut scene, &statics, gravity, dt, 8, false),
            Err(OrientedComposite3dError::InvalidBody)
        );
    }
    assert_eq!(
        bodies, snapshot,
        "non-unit body orientation must not be modified"
    );

    let mut obbs = [ObbBody3D::new([0.0, 1.0, 0.0], [0.4; 3], 1.0, 0.0, 0.5).unwrap()];
    obbs[0].mass = 0.0;
    let snapshot_obbs = obbs;
    {
        let mut scene = CompositeBodies3D {
            obbs: &mut obbs,
            ..Default::default()
        };
        assert_eq!(
            step_oriented_composites_3d(
                &mut scene,
                &CompositeStatics3D::default(),
                gravity,
                dt,
                8,
                false
            ),
            Err(OrientedComposite3dError::InvalidBody)
        );
    }
    assert_eq!(obbs, snapshot_obbs);

    let bad_static_obb = StaticObb3D {
        center: [f64::NAN, 0.0, 0.0],
        half_extents: [0.5; 3],
        rotation: identity_quat(),
        restitution: 0.0,
        friction: 0.5,
    };
    let bad_static_sphere = StaticSphere3D {
        center: [0.0; 3],
        radius: 0.0,
        restitution: 0.0,
        friction: 0.5,
    };
    for (bad_obb, bad_sphere) in [(true, false), (false, true)] {
        let mut bodies = [valid_body()];
        let snapshot = bodies.clone();
        let statics = CompositeStatics3D {
            obbs: if bad_obb {
                std::slice::from_ref(&bad_static_obb)
            } else {
                &[]
            },
            spheres: if bad_sphere {
                std::slice::from_ref(&bad_static_sphere)
            } else {
                &[]
            },
            ..Default::default()
        };
        {
            let mut scene = CompositeBodies3D::new(&mut bodies);
            assert_eq!(
                step_oriented_composites_3d(&mut scene, &statics, gravity, dt, 8, false),
                Err(OrientedComposite3dError::InvalidBody)
            );
        }
        assert_eq!(bodies, snapshot, "invalid static must not modify bodies");
    }

    // --- runtime failure: overflow during advancement leaves inputs intact --
    let mut bodies = [single_box_body(
        [1.0e308, 0.0, 0.0],
        identity_quat(),
        [0.4; 3],
        1.0,
        0.0,
        0.5,
    )];
    bodies[0].velocity = [1.0e308, 0.0, 0.0];
    let snapshot = bodies.clone();
    assert!(bodies[0].valid());
    {
        let mut scene = CompositeBodies3D::new(&mut bodies);
        assert_eq!(
            step_oriented_composites_3d(
                &mut scene,
                &CompositeStatics3D::default(),
                [0.0; 3],
                1.0,
                8,
                false
            ),
            Err(OrientedComposite3dError::InvalidBody)
        );
    }
    assert_eq!(bodies, snapshot, "runtime overflow must not modify bodies");

    // --- capacity: parts per composite --------------------------------------
    let many_parts =
        vec![box_part([0.0; 3], identity_quat(), [0.2; 3], 1.0, 0.0, 0.5); MAX_PARTS_3D + 1];
    let oversized = OrientedCompositeBody3D {
        shape: CompositeShape { parts: many_parts },
        center: [0.0; 3],
        orientation: identity_quat(),
        velocity: [0.0; 3],
        angular_velocity: [0.0; 3],
        sleeping: false,
    };
    let mut bodies = [oversized];
    let snapshot = bodies.clone();
    {
        let mut scene = CompositeBodies3D::new(&mut bodies);
        assert_eq!(
            step_oriented_composites_3d(
                &mut scene,
                &CompositeStatics3D::default(),
                gravity,
                dt,
                8,
                false
            ),
            Err(OrientedComposite3dError::Capacity)
        );
    }
    assert_eq!(bodies, snapshot, "capacity error must not modify bodies");

    // --- capacity: dynamic body count ---------------------------------------
    let mut bodies: Vec<OrientedCompositeBody3D> = (0..=MAX_BODIES_3D)
        .map(|index| {
            single_box_body(
                [index as f64 * 3.0, 0.0, 0.0],
                identity_quat(),
                [0.2; 3],
                1.0,
                0.0,
                0.5,
            )
        })
        .collect();
    let first_before = bodies[0].clone();
    let last_before = bodies[MAX_BODIES_3D].clone();
    {
        let mut scene = CompositeBodies3D::new(&mut bodies);
        assert_eq!(
            step_oriented_composites_3d(
                &mut scene,
                &CompositeStatics3D::default(),
                gravity,
                dt,
                8,
                false
            ),
            Err(OrientedComposite3dError::Capacity)
        );
    }
    assert_eq!(bodies[0], first_before);
    assert_eq!(bodies[MAX_BODIES_3D], last_before);

    // --- capacity: static body count ----------------------------------------
    let statics: Vec<StaticObb3D> = (0..=MAX_STATICS_3D)
        .map(|index| StaticObb3D::new([index as f64 * 3.0, -5.0, 0.0], [0.2; 3], 0.0, 0.5).unwrap())
        .collect();
    let mut bodies = [valid_body()];
    let snapshot = bodies.clone();
    let static_scene = CompositeStatics3D {
        obbs: &statics,
        ..Default::default()
    };
    {
        let mut scene = CompositeBodies3D::new(&mut bodies);
        assert_eq!(
            step_oriented_composites_3d(&mut scene, &static_scene, gravity, dt, 8, false),
            Err(OrientedComposite3dError::Capacity)
        );
    }
    assert_eq!(bodies, snapshot);

    // --- capacity: total part budget ----------------------------------------
    let parts_per_composite =
        vec![box_part([0.0; 3], identity_quat(), [0.2; 3], 1.0, 0.0, 0.5); MAX_PARTS_3D];
    let composite_count = MAX_TOTAL_PARTS_3D / MAX_PARTS_3D + 1;
    assert!(composite_count <= MAX_BODIES_3D);
    let mut bodies: Vec<OrientedCompositeBody3D> = (0..composite_count)
        .map(|index| {
            OrientedCompositeBody3D::from_parts(
                parts_per_composite.clone(),
                [index as f64 * 2.0, 0.0, 0.0],
                identity_quat(),
            )
            .unwrap()
        })
        .collect();
    let first_before = bodies[0].clone();
    let last_before = bodies[composite_count - 1].clone();
    {
        let mut scene = CompositeBodies3D::new(&mut bodies);
        assert_eq!(
            step_oriented_composites_3d(
                &mut scene,
                &CompositeStatics3D::default(),
                gravity,
                dt,
                8,
                false
            ),
            Err(OrientedComposite3dError::Capacity)
        );
    }
    assert_eq!(bodies[0], first_before);
    assert_eq!(bodies[composite_count - 1], last_before);

    // --- capacity: contact constraint budget --------------------------------
    // 17 dynamic composites with 64 parts each sit tangent to a static composite
    // of 64 coincident slabs at x = -100. Every dynamic part touches every
    // static part with zero penetration (so positional correction does not move
    // anything), giving 1088 * 64 = 69,632 part pairs, above MAX_CONTACTS_3D.
    let slab_parts =
        vec![box_part([0.0; 3], identity_quat(), [0.5, 20.0, 20.0], 1.0, 0.0, 0.5); MAX_PARTS_3D];
    let slabs =
        StaticOrientedComposite3D::from_parts(slab_parts, [-100.0, 0.0, 0.0], identity_quat())
            .expect("valid slab composite");
    let mut grid = 0usize;
    let mut composites = Vec::new();
    for _ in 0..17 {
        let mut parts = Vec::new();
        for _ in 0..MAX_PARTS_3D {
            let iy = grid % 33;
            let iz = grid / 33;
            grid += 1;
            parts.push(box_part(
                [-99.3, -8.0 + 0.5 * iy as f64, -8.0 + 0.5 * iz as f64],
                identity_quat(),
                [0.2; 3],
                1.0,
                0.0,
                0.5,
            ));
        }
        composites.push(
            OrientedCompositeBody3D::from_parts(parts, [0.0; 3], identity_quat())
                .expect("valid grid composite"),
        );
    }
    let snapshot_composites = composites.clone();
    let static_scene = CompositeStatics3D {
        composites: std::slice::from_ref(&slabs),
        ..Default::default()
    };
    {
        let mut scene = CompositeBodies3D::new(&mut composites);
        assert_eq!(
            step_oriented_composites_3d(&mut scene, &static_scene, [0.0; 3], dt, 1, false),
            Err(OrientedComposite3dError::Capacity)
        );
    }
    assert_eq!(
        composites, snapshot_composites,
        "contact capacity error must not modify bodies"
    );
}

#[test]
fn sleeping_composite_wakes_when_struck_by_a_dynamic_body() {
    let floor = StaticObb3D::new([0.0, -0.5, 0.0], [12.0, 0.5, 12.0], 0.0, 0.6).unwrap();
    let gravity = [0.0, -9.81, 0.0];
    let dt = 1.0 / 60.0;
    // An asymmetric composite settling on its base.
    let parts = vec![
        box_part([0.0; 3], identity_quat(), [0.5, 0.2, 0.5], 2.0, 0.0, 0.6),
        box_part(
            [0.3, 0.5, 0.0],
            identity_quat(),
            [0.15, 0.35, 0.4],
            1.0,
            0.0,
            0.6,
        ),
    ];
    let mut composites =
        [OrientedCompositeBody3D::from_parts(parts, [0.0, 1.0, 0.0], identity_quat()).unwrap()];
    let statics = CompositeStatics3D {
        obbs: std::slice::from_ref(&floor),
        ..Default::default()
    };
    for _ in 0..400 {
        composite_only_step(&mut composites, &[floor], gravity, dt, 12, false).unwrap();
    }
    assert!(
        composites[0].sleeping,
        "composite falls asleep before impact"
    );
    let com_before = composites[0].center_of_mass_world();

    // Launch a dynamic OBB into the resting composite.
    let mut obbs = [ObbBody3D::new([-1.9, 0.25, 0.0], [0.25; 3], 1.0, 0.1, 0.3).unwrap()];
    obbs[0].velocity = [7.0, 0.0, 0.0];
    let mut woke = false;
    let mut max_com_x = com_before[0];
    for _ in 0..120 {
        {
            let mut scene = CompositeBodies3D {
                composites: &mut composites,
                obbs: &mut obbs,
                ..Default::default()
            };
            step_oriented_composites_3d(&mut scene, &statics, gravity, dt, 12, false).unwrap();
        }
        woke |= !composites[0].sleeping;
        max_com_x = max_com_x.max(composites[0].center_of_mass_world()[0]);
    }
    assert!(woke, "impact must wake the sleeping composite");
    assert!(
        max_com_x > com_before[0] + 0.05,
        "impact pushes the composite: before={com_before:?} max_x={max_com_x}"
    );
    assert!(
        obbs[0].center[0] < max_com_x + 0.5,
        "striking box must not pass through the composite"
    );
    assert!(composites[0].valid());
    close(
        composites[0].center[1],
        0.2,
        0.12,
        "composite stays near the floor",
    );
}

#[test]
fn capsule_axis_mutation_is_authoritative_in_the_composite_world() {
    // A direct axis mutation on a capsule mixed into a composite world is
    // honoured: the stale orientation is resynchronised from the axis, exactly
    // like `step_oriented_capsules_3d` and `step_oriented_scene_with_capsules_3d`.
    let mut capsule =
        OrientedCapsuleBody3D::new([0.0, 2.0, 0.0], [0.0, 1.0, 0.0], 0.5, 0.3, 1.0, 0.0, 0.6)
            .unwrap();
    capsule.axis = [1.0, 0.0, 0.0];
    assert_eq!(capsule.orientation, [0.0, 0.0, 0.0, 1.0]);
    let mut capsules = [capsule];
    let mut obbs = [];
    let mut spheres = [];
    let mut bodies = CompositeBodies3D {
        composites: &mut [],
        obbs: &mut obbs,
        capsules: &mut capsules,
        spheres: &mut spheres,
    };
    let statics = CompositeStatics3D::default();
    step_oriented_composites_3d(&mut bodies, &statics, [0.0; 3], 1.0 / 60.0, 4, false).unwrap();
    let after = capsules[0];
    vec_close(after.axis, [1.0, 0.0, 0.0], 1e-9, "axis");
    let mapped = quat_rotate(after.orientation, [0.0, 1.0, 0.0]);
    vec_close(mapped, [1.0, 0.0, 0.0], 1e-6, "orientation +Y");
}

fn flat_mesh(half: f64, y: f64) -> TriangleMesh3D {
    TriangleMesh3D::from_triangles(&[
        [[-half, y, -half], [half, y, -half], [half, y, half]],
        [[-half, y, -half], [half, y, half], [-half, y, half]],
    ])
    .unwrap()
}

fn wall_mesh(half: f64) -> TriangleMesh3D {
    TriangleMesh3D::from_triangles(&[
        [[0.0, -half, -half], [0.0, half, -half], [0.0, half, half]],
        [[0.0, -half, -half], [0.0, half, half], [0.0, -half, half]],
    ])
    .unwrap()
}

fn boxed_bar(
    center: [f64; 3],
    orientation: [f64; 4],
    mass: f64,
    friction: f64,
) -> OrientedCompositeBody3D {
    OrientedCompositeBody3D::from_parts(
        vec![
            CompositePart::box_at([-0.5, 0.0, 0.0], [0.5; 3], mass * 0.5, 0.0, friction).unwrap(),
            CompositePart::box_at([0.5, 0.0, 0.0], [0.5; 3], mass * 0.5, 0.0, friction).unwrap(),
        ],
        center,
        orientation,
    )
    .unwrap()
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_scene_rests_all_four_dynamic_kinds_and_mixes_statics() {
    let mesh = flat_mesh(12.0, 0.0);
    let statics = CompositeStatics3D {
        composites: &[],
        obbs: &[StaticObb3D::new([10.0, -0.5, 0.0], [1.0, 0.5, 1.0], 0.0, 0.7).unwrap()],
        capsules: &[],
        spheres: &[],
    };
    let mut obbs = [ObbBody3D::new_oriented(
        [0.0, 1.5, 0.0],
        [0.5; 3],
        quat_axis([1.0, 0.0, 0.0], 0.4),
        1.0,
        0.0,
        0.6,
    )
    .unwrap()];
    // Horizontal capsule dropped a short distance: symmetric two-point contact
    // (a capsule landing with residual tilt may keep slowly rolling on its
    // rounded end cap, which is a documented rolling-resistance residual).
    let mut capsules = [OrientedCapsuleBody3D::new_with_orientation(
        [3.0, 0.45, 0.0],
        quat_axis([0.0, 0.0, 1.0], std::f64::consts::FRAC_PI_2),
        0.5,
        0.3,
        1.0,
        0.0,
        0.6,
    )
    .unwrap()];
    let mut spheres = [
        SphereBody3D::new([-3.0, 1.5, 0.0], 0.5, 1.0, 0.0, 0.6).unwrap(),
        SphereBody3D::new([10.0, 1.5, 0.0], 0.5, 1.0, 0.0, 0.6).unwrap(),
    ];
    let mut composites = [boxed_bar(
        [6.0, 1.8, 0.0],
        quat_axis([1.0, 0.0, 0.0], 0.5),
        2.0,
        0.6,
    )];
    for _ in 0..420 {
        let mut bodies = CompositeBodies3D {
            composites: &mut composites,
            obbs: &mut obbs,
            capsules: &mut capsules,
            spheres: &mut spheres,
        };
        step_oriented_scene_with_mesh_3d_ccd(
            &mut bodies,
            &statics,
            &mesh,
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            12,
        )
        .unwrap();
    }
    // Box tips flat on the mesh floor.
    close(obbs[0].center[1], 0.5, 0.06, "box y");
    assert!(
        quat_angle_between(obbs[0].orientation, quat_identity()) < 0.08,
        "box orientation {:?}",
        obbs[0].orientation
    );
    assert!(obbs[0].sleeping);
    // Capsule lies on its side at radius height.
    close(capsules[0].center[1], 0.3, 0.08, "capsule y");
    assert!(capsules[0].sleeping);
    // Sphere on the mesh floor and sphere on the static OBB both rest at 0.5.
    close(spheres[0].center[1], 0.5, 0.06, "mesh sphere y");
    close(spheres[1].center[1], 0.5, 0.06, "static sphere y");
    assert!(spheres[0].sleeping && spheres[1].sleeping);
    // Composite bar settles flat on the mesh floor.
    close(composites[0].center[1], 0.5, 0.06, "composite y");
    assert!(
        quat_angle_between(composites[0].orientation, quat_identity()) < 0.08,
        "composite orientation {:?}",
        composites[0].orientation
    );
    assert!(composites[0].sleeping);
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_scene_ccd_blocks_fast_translated_and_spinning_bodies() {
    let mesh = wall_mesh(10.0);
    let statics = CompositeStatics3D::default();
    let mut obbs = [ObbBody3D::new_oriented(
        [-3.0, 0.0, 0.0],
        [0.5; 3],
        quat_axis([1.0, 0.0, 0.0], 0.3),
        1.0,
        0.0,
        0.0,
    )
    .unwrap()];
    obbs[0].velocity = [300.0, 0.0, 0.0];
    obbs[0].angular_velocity = [0.0, 80.0, 0.0];
    let mut capsules = [OrientedCapsuleBody3D::new_with_orientation(
        [-3.0, 3.0, 0.0],
        quat_axis([1.0, 0.0, 0.0], 0.4),
        0.5,
        0.3,
        1.0,
        0.0,
        0.0,
    )
    .unwrap()];
    capsules[0].velocity = [300.0, 0.0, 0.0];
    capsules[0].angular_velocity = [0.0, 0.0, 60.0];
    let mut spheres = [SphereBody3D::new([-3.0, -3.0, 0.0], 0.5, 1.0, 0.0, 0.0).unwrap()];
    spheres[0].velocity = [300.0, 0.0, 0.0];
    let mut composites = [boxed_bar(
        [-4.0, 6.0, 0.0],
        quat_axis([1.0, 0.0, 0.0], 0.4),
        2.0,
        0.0,
    )];
    composites[0].velocity = [300.0, 0.0, 0.0];
    composites[0].angular_velocity = [0.0, 120.0, 0.0];
    let mut bodies = CompositeBodies3D {
        composites: &mut composites,
        obbs: &mut obbs,
        capsules: &mut capsules,
        spheres: &mut spheres,
    };
    step_oriented_scene_with_mesh_3d_ccd(&mut bodies, &statics, &mesh, [0.0; 3], 1.0 / 60.0, 8)
        .unwrap();
    assert!(
        obbs[0].center[0] < -0.3 && obbs[0].center[0] > -5.0,
        "box tunneled through mesh wall: {:?}",
        obbs[0].center
    );
    assert!(
        capsules[0].center[0] < -0.3 && capsules[0].center[0] > -5.0,
        "capsule tunneled through mesh wall: {:?}",
        capsules[0].center
    );
    assert!(
        spheres[0].center[0] < -0.2 && spheres[0].center[0] > -5.0,
        "sphere tunneled through mesh wall: {:?}",
        spheres[0].center
    );
    assert!(
        composites[0].center[0] < -0.3 && composites[0].center[0] > -6.0,
        "composite tunneled through mesh wall: {:?}",
        composites[0].center
    );
}

#[test]
fn mesh_slope_holds_high_friction_box_and_slides_low_friction_box() {
    let theta = 0.3_f64;
    let (sin, cos) = theta.sin_cos();
    let corner = |lx: f64, lz: f64| [lx * cos, lx * sin, lz];
    let mesh = TriangleMesh3D::from_triangles(&[
        [corner(-8.0, -4.0), corner(8.0, -4.0), corner(8.0, 4.0)],
        [corner(-8.0, -4.0), corner(8.0, 4.0), corner(-8.0, 4.0)],
    ])
    .unwrap();
    let normal = [-sin, cos, 0.0];
    let place = |lx: f64, offset: f64| {
        let base = corner(lx, 0.0);
        [
            base[0] + normal[0] * offset,
            base[1] + normal[1] * offset,
            base[2],
        ]
    };
    let orientation = quat_axis([0.0, 0.0, 1.0], theta);
    let mut obbs = [
        ObbBody3D::new_oriented(place(-4.0, 0.51), [0.5; 3], orientation, 1.0, 0.0, 0.9).unwrap(),
        ObbBody3D::new_oriented(place(4.0, 0.51), [0.5; 3], orientation, 1.0, 0.0, 0.05).unwrap(),
    ];
    let statics = CompositeStatics3D::default();
    let start_high = obbs[0].center[0];
    let start_low = obbs[1].center[0];
    for _ in 0..90 {
        let mut bodies = CompositeBodies3D {
            obbs: &mut obbs,
            ..Default::default()
        };
        step_oriented_scene_with_mesh_3d_ccd(
            &mut bodies,
            &statics,
            &mesh,
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            12,
        )
        .unwrap();
    }
    let height = |center: [f64; 3]| physics::math::dot(center, normal);
    // High friction holds and sleeps on the slope.
    assert!(
        (obbs[0].center[0] - start_high).abs() < 0.15,
        "high-friction box should hold: start={start_high} now={:?}",
        obbs[0].center
    );
    assert!(
        (height(obbs[0].center) - 0.5).abs() < 0.08,
        "high-friction box height {:?}",
        obbs[0].center
    );
    assert!(obbs[0].sleeping, "high-friction box should sleep on slope");
    // Low friction slides downhill (toward -x) and stays awake at the right
    // contact height without penetrating the mesh.
    assert!(
        obbs[1].center[0] < start_low - 0.3,
        "low-friction box should slide downhill: start={start_low} now={:?}",
        obbs[1].center
    );
    assert!(
        !obbs[1].sleeping,
        "sliding box must stay awake: {:?}",
        obbs[1].center
    );
    let contact_height = height(obbs[1].center);
    assert!(
        contact_height > 0.42 && contact_height < 0.8,
        "sliding box lost contact with slope: height={contact_height}"
    );
}
