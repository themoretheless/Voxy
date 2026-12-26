//! Core sanity tests for the joint + static triangle-mesh path.
use super::*;
use crate::oriented_3d::{ObbBody3D, StaticObb3D, quat_from_axis_angle, quat_rotate};
use crate::oriented_capsule_3d::OrientedCapsuleBody3D;
use crate::oriented_composite_3d::{CompositePart, OrientedCompositeBody3D};
use crate::oriented_triangle_3d::TriangleMesh3D;
use crate::sphere_3d::SphereBody3D;

fn close(actual: f64, expected: f64, tolerance: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{what}: actual={actual} expected={expected}"
    );
}

fn floor_mesh(half: f64) -> TriangleMesh3D {
    TriangleMesh3D::from_triangles(&[
        [[-half, 0.0, -half], [half, 0.0, -half], [half, 0.0, half]],
        [[-half, 0.0, -half], [half, 0.0, half], [-half, 0.0, half]],
    ])
    .expect("floor mesh")
}

fn wall_mesh(half: f64) -> TriangleMesh3D {
    TriangleMesh3D::from_triangles(&[
        [[0.0, -half, -half], [0.0, half, -half], [0.0, half, half]],
        [[0.0, -half, -half], [0.0, half, half], [0.0, -half, half]],
    ])
    .expect("wall mesh")
}

#[test]
fn jointed_box_rests_on_mesh_floor_and_holds_hinge_anchor() {
    let mesh = floor_mesh(8.0);
    let mut boxes = [ObbBody3D::new_oriented(
        [0.0, 0.55, 0.0],
        [0.5; 3],
        quat_from_axis_angle([0.0, 0.0, 1.0], 0.3).expect("unit"),
        1.0,
        0.0,
        0.6,
    )
    .expect("box")];
    let statics = JointStatics3D::default();
    // Hinge from a fixed world point at (0, 2, 0) with a 1 m arm: the box
    // centre stays near y ~ 1 and the floor is below; gravity pulls it onto the
    // mesh while the hinge holds the pivot.
    let hinge = HingeJoint3D::new(
        JointEndpoint::world([0.0, 2.0, 0.0]),
        JointEndpoint::on_obb(0, [0.0, 1.0, 0.0]),
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
    )
    .with_limits(-0.4, 0.4);
    let joints = [OrientedJoint3D::from(hinge)];
    let mut bodies = JointBodies3D {
        obbs: &mut boxes,
        ..Default::default()
    };
    for _ in 0..120 {
        step_oriented_scene_with_mesh_and_joints_3d_ccd(
            &mut bodies,
            &statics,
            &mesh,
            &joints,
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            12,
        )
        .expect("step");
    }
    let body = &boxes[0];
    assert!(body.center.iter().all(|value| value.is_finite()));
    let anchor = {
        let local = quat_rotate(body.orientation, [0.0, 1.0, 0.0]);
        [
            body.center[0] + local[0],
            body.center[1] + local[1],
            body.center[2] + local[2],
        ]
    };
    let error = ((anchor[0]).powi(2) + (anchor[1] - 2.0).powi(2) + anchor[2].powi(2)).sqrt();
    assert!(error < 1e-2, "hinge anchor error {error} anchor={anchor:?}");
    // The box hangs from the pivot; it must stay above the mesh floor.
    assert!(
        body.center[1] > 0.4,
        "box sank into mesh floor: {:?}",
        body.center
    );
}

#[test]
fn unjointed_sphere_in_mesh_joint_scene_rests_and_sleeps() {
    let mesh = floor_mesh(8.0);
    let mut boxes = [ObbBody3D::new([5.0, 2.0, 0.0], [0.3; 3], 1.0, 0.0, 0.5).expect("dummy")];
    let mut spheres = [SphereBody3D::new([0.0, 1.0, 0.0], 0.4, 1.0, 0.0, 0.6).expect("sphere")];
    let joints = [OrientedJoint3D::from(DistanceJoint3D::spring(
        JointEndpoint::world([5.0, 3.0, 0.0]),
        JointEndpoint::on_obb(0, [0.0; 3]),
        1.0,
        20.0,
        2.0,
    ))];
    let mut bodies = JointBodies3D {
        obbs: &mut boxes,
        spheres: &mut spheres,
        ..Default::default()
    };
    let statics = JointStatics3D::default();
    for _ in 0..300 {
        step_oriented_scene_with_mesh_and_joints_3d(
            &mut bodies,
            &statics,
            &mesh,
            &joints,
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            8,
        )
        .expect("step");
    }
    assert!(spheres[0].sleeping, "unjointed sphere on mesh should sleep");
    close(spheres[0].center[1], 0.4, 0.03, "sphere rest height");
}

#[test]
fn low_friction_box_on_mesh_slope_stays_awake_high_friction_sleeps() {
    let angle = 0.3_f64;
    let (sin, cos) = angle.sin_cos();
    let rotation = quat_from_axis_angle([0.0, 0.0, 1.0], angle).expect("unit");
    let mesh = TriangleMesh3D::from_triangles(&[
        [
            [-6.0 * cos, -6.0 * sin, -6.0],
            [6.0 * cos, 6.0 * sin, -6.0],
            [6.0 * cos, 6.0 * sin, 6.0],
        ],
        [
            [-6.0 * cos, -6.0 * sin, -6.0],
            [6.0 * cos, 6.0 * sin, 6.0],
            [-6.0 * cos, -6.0 * sin, 6.0],
        ],
    ])
    .expect("slope mesh");
    let normal = [-sin, cos, 0.0];
    let place = |x: f64| {
        let base = [x * cos, x * sin, 0.0];
        [base[0] + normal[0] * 0.51, base[1] + normal[1] * 0.51, 0.0]
    };
    let high =
        ObbBody3D::new_oriented(place(-3.0), [0.5; 3], rotation, 1.0, 0.0, 0.9).expect("high box");
    let low =
        ObbBody3D::new_oriented(place(3.0), [0.5; 3], rotation, 1.0, 0.0, 0.05).expect("low box");
    let mut boxes = [high, low];
    let statics = JointStatics3D::default();
    let start_low = boxes[1].center[0];
    for _ in 0..120 {
        let mut bodies = JointBodies3D {
            obbs: &mut boxes,
            ..Default::default()
        };
        step_oriented_scene_with_mesh_and_joints_3d_ccd(
            &mut bodies,
            &statics,
            &mesh,
            &[],
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            8,
        )
        .expect("slope step");
    }
    assert!(boxes[0].sleeping, "high-friction slope box should sleep");
    assert!(
        !boxes[1].sleeping,
        "low-friction slope box should slide awake"
    );
    assert!(
        boxes[1].center[0] < start_low - 0.2,
        "low-friction box should slide downhill: {:?}",
        boxes[1].center
    );
}

#[test]
fn fast_welded_pair_does_not_tunnel_thin_mesh_wall() {
    let mesh = wall_mesh(8.0);
    let mut boxes = [
        ObbBody3D::new_oriented(
            [-2.0, 0.0, 0.0],
            [0.4; 3],
            quat_from_axis_angle([1.0, 0.0, 0.0], 0.4).expect("unit"),
            1.0,
            0.0,
            0.6,
        )
        .expect("target"),
        ObbBody3D::new_oriented(
            [-1.0, 0.0, 0.0],
            [0.4; 3],
            quat_from_axis_angle([1.0, 0.0, 0.0], 0.4).expect("unit"),
            1.0,
            0.0,
            0.6,
        )
        .expect("owner"),
    ];
    boxes[0].velocity = [180.0, 0.0, 0.0];
    boxes[1].velocity = [180.0, 0.0, 0.0];
    // Owner box 1 welded to target box 0 with anchors on facing faces.
    let joint = OrientedJoint3D::from(FixedJoint3D::locked(
        JointEndpoint::on_obb(0, [0.4, 0.0, 0.0]),
        JointEndpoint::on_obb(1, [-0.4, 0.0, 0.0]),
    ));
    let joints = [joint];
    let statics = JointStatics3D::default();
    let mut bodies = JointBodies3D {
        obbs: &mut boxes,
        ..Default::default()
    };
    step_oriented_scene_with_mesh_and_joints_3d_ccd(
        &mut bodies,
        &statics,
        &mesh,
        &joints,
        [0.0; 3],
        1.0 / 60.0,
        12,
    )
    .expect("ccd step");
    for (label, body) in [("target", &boxes[0]), ("owner", &boxes[1])] {
        assert!(
            body.center[0] < 0.35,
            "{label} tunneled through the mesh wall: {:?}",
            body.center
        );
        assert!(body.center.iter().all(|value| value.is_finite()));
    }
    let anchor_a = {
        let local = quat_rotate(boxes[0].orientation, [0.4, 0.0, 0.0]);
        [
            boxes[0].center[0] + local[0],
            boxes[0].center[1] + local[1],
            boxes[0].center[2] + local[2],
        ]
    };
    let anchor_b = {
        let local = quat_rotate(boxes[1].orientation, [-0.4, 0.0, 0.0]);
        [
            boxes[1].center[0] + local[0],
            boxes[1].center[1] + local[1],
            boxes[1].center[2] + local[2],
        ]
    };
    let error = ((anchor_a[0] - anchor_b[0]).powi(2)
        + (anchor_a[1] - anchor_b[1]).powi(2)
        + (anchor_a[2] - anchor_b[2]).powi(2))
    .sqrt();
    assert!(error < 0.1, "weld anchors split by wall impact: {error}");
}

#[test]
fn composite_capsule_and_sphere_joints_all_contact_mesh_floor() {
    let mesh = floor_mesh(8.0);
    let rotation = quat_from_axis_angle([1.0, 0.0, 0.0], 0.4).expect("unit");
    let mut composites = [OrientedCompositeBody3D::from_parts(
        vec![
            CompositePart::box_at([-0.4, 0.0, 0.0], [0.25; 3], 1.0, 0.0, 0.6).expect("part"),
            CompositePart::box_at([0.4, 0.0, 0.0], [0.25; 3], 1.0, 0.0, 0.6).expect("part"),
        ],
        [0.0, 0.7, 0.0],
        rotation,
    )
    .expect("composite")];
    let mut capsules = [OrientedCapsuleBody3D::new_with_orientation(
        [2.0, 0.7, 0.0],
        quat_from_axis_angle([1.0, 0.0, 0.0], 0.5).expect("unit"),
        0.4,
        0.25,
        1.0,
        0.0,
        0.6,
    )
    .expect("capsule")];
    let mut spheres = [SphereBody3D::new([4.0, 0.8, 0.0], 0.4, 1.0, 0.0, 0.6).expect("sphere")];
    let mut anchors = [ObbBody3D::new([-6.0, 2.0, 0.0], [0.2; 3], 1.0, 0.0, 0.5).expect("anchor")];
    let joints = [
        OrientedJoint3D::from(DistanceJoint3D::spring(
            JointEndpoint::world([-6.0, 3.0, 0.0]),
            JointEndpoint::on_obb(0, [0.0; 3]),
            1.0,
            30.0,
            3.0,
        )),
        OrientedJoint3D::from(DistanceJoint3D::spring(
            JointEndpoint::world([0.0, 2.0, 0.0]),
            JointEndpoint::on_composite(0, [0.0; 3]),
            1.2,
            30.0,
            3.0,
        )),
    ];
    let statics = JointStatics3D::default();
    for _ in 0..240 {
        let mut bodies = JointBodies3D {
            composites: &mut composites,
            capsules: &mut capsules,
            spheres: &mut spheres,
            obbs: &mut anchors,
        };
        step_oriented_scene_with_mesh_and_joints_3d(
            &mut bodies,
            &statics,
            &mesh,
            &joints,
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            10,
        )
        .expect("step");
    }
    // All shapes remain finite and above the floor (no fall-through).
    for part in composites[0].world_parts() {
        let aabb = part.aabb();
        assert!(
            aabb.center[1] - aabb.half_extents[1] > -0.15,
            "composite part fell through mesh floor: {:?}",
            aabb.center
        );
    }
    let capsule_bottom = {
        let axis = quat_rotate(capsules[0].orientation, [0.0, 1.0, 0.0]);
        capsules[0].center[1] - (0.4 * axis[1].abs() + 0.25)
    };
    assert!(
        capsule_bottom > -0.15,
        "capsule fell through mesh floor: {capsule_bottom}"
    );
    assert!(
        spheres[0].center[1] - 0.4 > -0.15,
        "sphere fell through mesh floor: {:?}",
        spheres[0].center
    );
}

#[test]
fn per_body_ccd_limits_keep_large_free_fall_single_step() {
    // A tiny static feature far away sets the global min_feature to 1e-3. A
    // large free-falling box must still integrate in one substep (its own
    // per-body CCD allowance is 0.25*(min_feature + 2*body_min_feature)), so
    // its height matches exact single-step semi-implicit Euler instead of being
    // fragmented by the unrelated small feature's global limit.
    let dt = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let tiny = StaticObb3D::new([100.0, 0.0, 0.0], [0.001; 3], 0.0, 0.0).expect("tiny");
    let statics = JointStatics3D {
        obbs: std::slice::from_ref(&tiny),
        ..Default::default()
    };
    let mut boxes = [ObbBody3D::new([0.0, 3.0, 0.0], [0.5; 3], 1.0, 0.0, 0.6).expect("large box")];
    let mut bodies = JointBodies3D {
        obbs: &mut boxes,
        ..Default::default()
    };
    step_oriented_bodies_with_joints_3d_ccd(&mut bodies, &statics, &[], gravity, dt, 8)
        .expect("single-step tick");
    let expected_y = 3.0 - 9.81 * dt * dt;
    let expected_vy = -9.81 * dt;
    assert!(
        (boxes[0].center[1] - expected_y).abs() < 1e-12,
        "large free fall must integrate in one substep: y={} expected={expected_y}",
        boxes[0].center[1]
    );
    assert!(
        (boxes[0].velocity[1] - expected_vy).abs() < 1e-12,
        "large free-fall velocity: {} expected={expected_vy}",
        boxes[0].velocity[1]
    );

    // The same small feature still limits a small body's own substeps (its
    // limit is 0.25*(0.001 + 0.002) = 0.00075 < 0.002725 first-tick motion),
    // and the continuous step stays finite and bounded.
    let mut small_boxes =
        [ObbBody3D::new([1.0, 3.0, 0.0], [0.001; 3], 1.0, 0.0, 0.6).expect("small box")];
    let mut small_bodies = JointBodies3D {
        obbs: &mut small_boxes,
        ..Default::default()
    };
    step_oriented_bodies_with_joints_3d_ccd(&mut small_bodies, &statics, &[], gravity, dt, 8)
        .expect("small box tick");
    // Adaptive substeps fall less than one semi-implicit step (but still fall
    // substantially); the small body is not single-stepped.
    let small_y = small_boxes[0].center[1];
    assert!(
        small_y > 3.0 - 9.81 * dt * dt - 1e-12,
        "small body must substep under the global feature limit: y={small_y}"
    );
    assert!(
        small_y < 3.0 - 0.6 * 9.81 * dt * dt && small_y > 3.0 - 0.9 * 9.81 * dt * dt,
        "small body substep displacement out of range: y={small_y}"
    );
    assert!(small_boxes[0].center.iter().all(|value| value.is_finite()));
}
