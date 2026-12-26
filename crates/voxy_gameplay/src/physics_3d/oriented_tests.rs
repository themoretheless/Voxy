//! Scene-level tests for oriented 3D boxes: rotated build and publish, angular
//! commands, box/box/sphere contacts, CCD, checkpoint v4 and oriented queries.
use super::*;
use glam::{DVec3, Quat};
use physics::oriented_3d::{Obb3, box_inertia_diagonal_3d, quat_angle_between};
use voxy_scene::ObjectId;

fn floor(scene: &mut SceneGraph) -> NodeId {
    let owner = scene
        .spawn(None, body_transform_3d([0.0, -0.5, 0.0]))
        .unwrap();
    scene
        .insert_component(
            owner,
            StaticBody3D {
                size: [20.0, 1.0, 20.0],
                restitution: 0.0,
                friction: 0.8,
            },
        )
        .unwrap();
    owner
}

fn box_at(
    scene: &mut SceneGraph,
    center: [f32; 3],
    size: [f32; 3],
    rotation: Quat,
    mass: f32,
    friction: f32,
) -> NodeId {
    let mut local = body_transform_3d(center);
    local.rotation = rotation;
    let owner = scene.spawn(None, local).unwrap();
    scene
        .insert_component(
            owner,
            RigidBody3D {
                size,
                mass,
                restitution: 0.0,
                friction,
            },
        )
        .unwrap();
    owner
}

fn unit_box(scene: &mut SceneGraph, center: [f32; 3], rotation: Quat) -> NodeId {
    box_at(scene, center, [1.0; 3], rotation, 1.0, 0.6)
}

fn sphere_at(scene: &mut SceneGraph, center: [f32; 3], radius: f32) -> NodeId {
    let owner = scene.spawn(None, body_transform_3d(center)).unwrap();
    scene
        .insert_component(
            owner,
            RigidSphere3D {
                radius,
                mass: 1.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    owner
}

#[test]
fn rotated_box_falls_settles_sleeps_and_publishes_orientation() {
    let mut scene = SceneGraph::new(3);
    let ground = floor(&mut scene);
    let body = unit_box(&mut scene, [0.0, 1.6, 0.0], Quat::from_rotation_z(0.7));
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(physics.use_oriented_step());
    let (omega, orientation) = physics.angular_state(body).unwrap();
    assert_eq!(omega, [0.0; 3]);
    assert!(
        (quat_angle_between(
            orientation,
            Quat::from_rotation_z(0.7).to_array().map(f64::from)
        ))
        .abs()
            < 1e-6
    );
    for _ in 0..360 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    let (center, velocity, sleeping) = physics.body_state(body).unwrap();
    assert!((center[1] - 0.5).abs() < 0.05, "center={center:?}");
    assert!(velocity[1].abs() < 0.1, "velocity={velocity:?}");
    assert!(sleeping, "box should sleep on the floor");
    let (omega, orientation) = physics.angular_state(body).unwrap();
    assert!(omega.iter().all(|value| value.abs() < 1e-3));
    // A cube tilted about Z settles onto a face: 0 or 90 degrees.
    let nearest_face = [0.0_f32, 90.0, 180.0, 270.0]
        .into_iter()
        .map(|degrees| {
            quat_angle_between(
                orientation,
                Quat::from_rotation_z(degrees.to_radians())
                    .to_array()
                    .map(f64::from),
            )
        })
        .fold(f64::INFINITY, f64::min);
    assert!(nearest_face < 0.1, "orientation={orientation:?}");
    let local = scene.local(body).unwrap();
    assert!(local.translation.is_finite());
    assert!(
        local.rotation.angle_between(Quat::IDENTITY).abs() > 1e-3,
        "published rotation should remain oriented"
    );
    assert_eq!(scene.local(ground).unwrap().rotation, Quat::IDENTITY);
    physics.validate_scene_positions(&scene).unwrap();

    // A rebuilt solver reads the published rotation as its orientation.
    let rebuilt = Scene3dPhysics::build(&scene, 8).unwrap();
    let (_, rebuilt_orientation) = rebuilt.angular_state(body).unwrap();
    let published = local.rotation.to_array().map(f64::from);
    assert!(quat_angle_between(rebuilt_orientation, published) < 1e-4);
    rebuilt.validate_scene_positions(&scene).unwrap();
}

#[test]
fn box_angular_commands_use_cuboid_inertia_and_wake_the_body() {
    let mut scene = SceneGraph::new(2);
    // Full size (2, 1, 1), mass 2: half extents (1, 0.5, 0.5).
    let body = box_at(
        &mut scene,
        [0.0, 3.0, 0.0],
        [2.0, 1.0, 1.0],
        Quat::IDENTITY,
        2.0,
        0.5,
    );
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    let diagonal = box_inertia_diagonal_3d(2.0, [1.0, 0.5, 0.5]);
    assert!((diagonal[0] - 1.0 / 3.0).abs() < 1e-15);
    assert!((diagonal[2] - 5.0 / 6.0).abs() < 1e-15);
    assert!(physics.angular_state(body).is_some());

    // torque * dt / I_z = 2 * 0.25 / (5/6) = 0.6
    assert!(physics.apply_torque(body, [0.0, 0.0, 2.0], 0.25).unwrap());
    let (omega, _) = physics.angular_state(body).unwrap();
    assert!((omega[2] - 0.6).abs() < 1e-12, "{omega:?}");
    // angular impulse / I_z = (5/6) / (5/6) = 1
    assert!(
        physics
            .apply_angular_impulse(body, [0.0, 0.0, 5.0 / 6.0])
            .unwrap()
    );
    assert!((physics.angular_state(body).unwrap().0[2] - 1.6).abs() < 1e-12);
    assert!(
        physics
            .set_angular_velocity(body, [0.0, 0.0, -2.0])
            .unwrap()
    );
    assert_eq!(physics.angular_state(body).unwrap().0, [0.0, 0.0, -2.0]);
    assert!(physics.set_orientation(body, [0.0, 0.0, 0.5, 0.5]).unwrap());
    let (omega, orientation) = physics.angular_state(body).unwrap();
    assert_eq!(omega, [0.0, 0.0, -2.0]);
    assert!((orientation[3] - 0.5_f64.sqrt()).abs() < 1e-12);

    // Off-centre impulse: arm (1, 0, 0) x impulse (0, 2, 0) = (0, 0, 2).
    assert!(physics.set_angular_velocity(body, [0.0; 3]).unwrap());
    assert!(
        physics
            .apply_impulse_at_point(body, [0.0, 2.0, 0.0], [1.0, 3.0, 0.0])
            .unwrap()
    );
    let (omega, _) = physics.angular_state(body).unwrap();
    assert!((omega[2] - 2.0 / (5.0 / 6.0)).abs() < 1e-12, "{omega:?}");
    // Linear part: 2 / mass = (0, 1, 0).
    assert_eq!(physics.body_state(body).unwrap().1, [0.0, 1.0, 0.0]);

    // Commands wake a sleeping body.
    assert!(physics.set_sleeping(body, true));
    assert!(physics.apply_torque(body, [1.0, 0.0, 0.0], 0.1).unwrap());
    assert!(!physics.is_sleeping(body).unwrap());

    // Step advances orientation and publishes it to the scene.
    physics.set_orientation(body, [0.0, 0.0, 0.0, 1.0]).unwrap();
    physics.set_angular_velocity(body, [0.0, 0.0, 3.0]).unwrap();
    let before = scene.local(body).unwrap().rotation;
    physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    let (_, orientation) = physics.angular_state(body).unwrap();
    assert!(
        quat_angle_between(
            orientation,
            physics::oriented_3d::quat_normalize(
                Quat::from_rotation_z(0.05).to_array().map(f64::from)
            )
            .unwrap()
        ) < 1e-6,
        "{orientation:?}"
    );
    let after = scene.local(body).unwrap().rotation;
    assert!(before.angle_between(after).abs() > 0.01);
    physics.validate_scene_positions(&scene).unwrap();
}

#[test]
#[allow(clippy::too_many_lines)]
fn box_angular_commands_reject_invalid_inputs_static_and_translation_only_shapes() {
    let mut scene = SceneGraph::new(5);
    let body = unit_box(&mut scene, [0.0, 3.0, 0.0], Quat::IDENTITY);
    let _ground = floor(&mut scene);
    let _mesh = scene
        .spawn(None, body_transform_3d([0.0, 0.0, -50.0]))
        .unwrap();
    scene
        .insert_component(
            _mesh,
            crate::TriangleMesh3D {
                triangles: vec![[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]]],
            },
        )
        .unwrap();
    let capsule = scene
        .spawn(None, body_transform_3d([3.0, 2.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            capsule,
            RigidCapsule3D {
                radius: 0.25,
                half_height: 0.5,
                mass: 1.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    let composite = scene
        .spawn(None, body_transform_3d([5.0, 2.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            composite,
            crate::RigidComposite3D {
                parts: vec![crate::CompositePart3D {
                    center: [0.0; 3],
                    size: [1.0; 3],
                    ..Default::default()
                }],
                mass: 1.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    // An unconvertible (degenerate) triangle mesh keeps the scene legacy-only:
    // boxes, capsules and composites stay translation-only there.
    let mut mixed = Scene3dPhysics::build(&scene, 8).unwrap();
    for owner in [body, capsule, composite, _ground] {
        assert!(mixed.angular_state(owner).is_none(), "owner {owner:?}");
        assert!(!mixed.set_angular_velocity(owner, [1.0, 0.0, 0.0]).unwrap());
        assert!(!mixed.apply_angular_impulse(owner, [1.0, 0.0, 0.0]).unwrap());
        assert!(!mixed.apply_torque(owner, [1.0, 0.0, 0.0], 0.1).unwrap());
        assert!(!mixed.set_orientation(owner, [0.0, 0.0, 0.5, 0.5]).unwrap());
        assert!(
            !mixed
                .apply_impulse_at_point(owner, [0.0, 1.0, 0.0], [0.5, 0.0, 0.0])
                .unwrap()
        );
    }

    // A composite-free scene lets the box use the angular API.
    let mut scene = SceneGraph::new(3);
    let ground = floor(&mut scene);
    let body = unit_box(&mut scene, [0.0, 3.0, 0.0], Quat::IDENTITY);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    let ghost = {
        let mut other = SceneGraph::new(1);
        other.spawn(None, body_transform_3d([0.0; 3])).unwrap()
    };
    for owner in [ground, ghost] {
        assert!(physics.angular_state(owner).is_none());
        assert!(
            !physics
                .set_angular_velocity(owner, [1.0, 0.0, 0.0])
                .unwrap()
        );
        assert!(
            !physics
                .apply_angular_impulse(owner, [1.0, 0.0, 0.0])
                .unwrap()
        );
        assert!(!physics.apply_torque(owner, [1.0, 0.0, 0.0], 0.1).unwrap());
        assert!(
            !physics
                .set_orientation(owner, [0.0, 0.0, 0.5, 0.5])
                .unwrap()
        );
        assert!(
            !physics
                .apply_impulse_at_point(owner, [0.0, 1.0, 0.0], [0.5, 0.0, 0.0])
                .unwrap()
        );
    }
    let before = physics.angular_state(body);
    for result in [
        physics.set_angular_velocity(body, [f64::NAN, 0.0, 0.0]),
        physics.set_angular_velocity(body, [f64::INFINITY, 0.0, 0.0]),
        physics.apply_angular_impulse(body, [f64::NAN, 0.0, 0.0]),
        physics.apply_torque(body, [f64::NAN, 0.0, 0.0], 0.1),
        physics.apply_torque(body, [1.0, 0.0, 0.0], 0.0),
        physics.apply_torque(body, [1.0, 0.0, 0.0], -0.1),
        physics.apply_torque(body, [1.0, 0.0, 0.0], f64::INFINITY),
        physics.apply_torque(body, [f64::MAX, 0.0, 0.0], 2.0),
        physics.set_orientation(body, [0.0, 0.0, 0.0, 0.0]),
        physics.set_orientation(body, [f64::NAN, 0.0, 0.0, 1.0]),
        physics.apply_impulse_at_point(body, [f64::NAN, 0.0, 0.0], [0.0; 3]),
        physics.apply_impulse_at_point(body, [1.0, 0.0, 0.0], [f64::NAN, 0.0, 0.0]),
    ] {
        assert!(result.is_err());
    }
    assert_eq!(physics.angular_state(body), before);
    assert_eq!(scene.local(body).unwrap().rotation, Quat::IDENTITY);
    assert_eq!(scene.local(ground).unwrap().rotation, Quat::IDENTITY);
}

#[test]
fn tilted_box_tips_onto_a_face_and_a_box_stack_sleeps() {
    let mut scene = SceneGraph::new(4);
    let ground = floor(&mut scene);
    let tilted = unit_box(&mut scene, [0.0, 1.4, 0.0], Quat::from_rotation_z(0.7));
    let lower = unit_box(&mut scene, [3.0, 1.0, 0.0], Quat::IDENTITY);
    let upper = unit_box(&mut scene, [3.0, 2.2, 0.0], Quat::from_rotation_x(0.15));
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    for _ in 0..420 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    let (tilted_center, tilted_velocity, tilted_sleeping) = physics.body_state(tilted).unwrap();
    assert!(
        (tilted_center[1] - 0.5).abs() < 0.05,
        "tilted={tilted_center:?}"
    );
    assert!(tilted_velocity[1].abs() < 0.1);
    assert!(tilted_sleeping);

    let lower_center = physics.body_state(lower).unwrap().0;
    let upper_center = physics.body_state(upper).unwrap().0;
    assert!(
        (lower_center[1] - 0.5).abs() < 0.05,
        "lower={lower_center:?}"
    );
    assert!(
        (upper_center[1] - 1.5).abs() < 0.1,
        "upper={upper_center:?}"
    );
    assert!(
        (upper_center[0] - lower_center[0]).abs() < 0.1,
        "upper slid off: {upper_center:?}"
    );
    assert!(physics.is_sleeping(lower).unwrap());
    assert!(physics.is_sleeping(upper).unwrap());
    assert_eq!(scene.local(ground).unwrap().rotation, Quat::IDENTITY);
    physics.validate_scene_positions(&scene).unwrap();
}

#[test]
fn sphere_rests_on_yaw_rotated_static_box_and_rolls_down_a_tilted_ramp() {
    // A yaw-rotated floor keeps a horizontal top face; a sphere rests on it.
    let mut scene = SceneGraph::new(2);
    let floor_owner = scene
        .spawn(None, body_transform_3d([0.0, -0.5, 0.0]))
        .unwrap();
    let mut local = scene.local(floor_owner).unwrap();
    local.rotation = Quat::from_rotation_y(0.6);
    scene.set_local(floor_owner, local).unwrap();
    scene
        .insert_component(
            floor_owner,
            StaticBody3D {
                size: [20.0, 1.0, 20.0],
                restitution: 0.0,
                friction: 0.8,
            },
        )
        .unwrap();
    let ball = sphere_at(&mut scene, [0.0, 2.0, 0.0], 0.5);
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(physics.use_oriented_step());
    for _ in 0..240 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    let (center, velocity, sleeping) = physics.sphere_state(ball).unwrap();
    assert!((center[1] - 0.5).abs() < 0.04, "center={center:?}");
    assert!(velocity[1].abs() < 0.1);
    assert!(sleeping, "sphere should sleep on the yaw-rotated floor");
    assert_eq!(
        scene.local(floor_owner).unwrap().rotation,
        Quat::from_rotation_y(0.6)
    );
    physics.validate_scene_positions(&scene).unwrap();

    // A tilted static ramp (rotated about Z) makes the sphere roll downhill.
    let mut scene = SceneGraph::new(2);
    let ramp = scene
        .spawn(None, body_transform_3d([0.0, 0.0, 0.0]))
        .unwrap();
    let mut local = scene.local(ramp).unwrap();
    local.rotation = Quat::from_rotation_z(0.3);
    scene.set_local(ramp, local).unwrap();
    scene
        .insert_component(
            ramp,
            StaticBody3D {
                size: [14.0, 1.0, 6.0],
                restitution: 0.0,
                friction: 0.8,
            },
        )
        .unwrap();
    let ball = sphere_at(&mut scene, [0.0, 1.4, 0.0], 0.4);
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    for _ in 0..120 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    let (center, _, _) = physics.sphere_state(ball).unwrap();
    // Positive rotation about Z tilts the top face toward -X: downhill is -X.
    assert!(
        center[0] < -0.25,
        "sphere did not roll downhill: {center:?}"
    );
    assert!(center[1] > -1.0, "sphere fell through the ramp: {center:?}");
    let gap = physics::oriented_3d::point_obb_distance(
        center,
        Obb3::new(
            [0.0, 0.0, 0.0],
            [7.0, 0.5, 3.0],
            Quat::from_rotation_z(0.3).to_array().map(f64::from),
        ),
    );
    assert!((gap - 0.4).abs() < 0.05, "gap={gap}");
    assert_eq!(
        scene.local(ramp).unwrap().rotation,
        Quat::from_rotation_z(0.3)
    );
}

#[test]
fn fast_box_does_not_tunnel_through_a_rotated_thin_wall() {
    let mut scene = SceneGraph::new(2);
    let wall = scene
        .spawn(None, body_transform_3d([0.0, 0.0, 0.0]))
        .unwrap();
    let mut local = scene.local(wall).unwrap();
    local.rotation = Quat::from_rotation_y(0.3);
    scene.set_local(wall, local).unwrap();
    scene
        .insert_component(
            wall,
            StaticBody3D {
                size: [0.4, 8.0, 8.0],
                restitution: 0.0,
                friction: 0.0,
            },
        )
        .unwrap();
    let body = box_at(
        &mut scene,
        [-2.0, 0.0, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.0,
    );
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(physics.use_oriented_step());
    assert!(
        physics
            .set_linear_velocity(body, [300.0, 0.0, 0.0])
            .unwrap()
    );
    physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    let (center, velocity, _) = physics.body_state(body).unwrap();
    // The wall's near face crosses the x = 0 line around x = -0.21; the box must
    // stay on the approach side instead of crossing the 0.4 m slab.
    assert!(center[0] < 0.0, "box tunneled: center={center:?}");
    // The frictionless oblique impact removes the closing normal component and
    // lets the box slide along the wall; it never crosses the wall plane.
    let separating_normal = [0.3_f64.cos(), 0.0, -0.3_f64.sin()];
    let closing = velocity[0] * separating_normal[0] + velocity[2] * separating_normal[2];
    assert!(closing <= 1e-9, "closing={closing} velocity={velocity:?}");
}

#[test]
fn fast_box_bounces_off_a_static_sphere_without_tunneling() {
    let mut scene = SceneGraph::new(2);
    let obstacle = scene
        .spawn(None, body_transform_3d([0.0, 0.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            obstacle,
            StaticSphere3D {
                radius: 0.5,
                restitution: 1.0,
                friction: 0.0,
            },
        )
        .unwrap();
    let body = box_at(
        &mut scene,
        [-3.0, 0.0, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.0,
    );
    scene
        .component_mut::<RigidBody3D>(body)
        .unwrap()
        .unwrap()
        .restitution = 1.0;
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(
        physics
            .set_linear_velocity(body, [300.0, 0.0, 0.0])
            .unwrap()
    );
    physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    let (center, velocity, _) = physics.body_state(body).unwrap();
    // A 1 m box moving at 300 m/s travels 5 m in a tick; the sphere sits at the
    // origin, so the box must bounce back to the approach side.
    assert!(center[0] < -0.9, "box tunneled: center={center:?}");
    assert!(velocity[0] < -50.0, "velocity={velocity:?}");
}

#[test]
fn checkpoint_v4_preserves_box_angular_state_and_continues_deterministically() {
    let mut scene = SceneGraph::new(3);
    let _ground = floor(&mut scene);
    let body = unit_box(&mut scene, [0.0, 2.0, 0.0], Quat::from_rotation_z(0.4));
    let ball = sphere_at(&mut scene, [2.5, 2.0, 0.0], 0.5);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(physics.apply_torque(body, [0.0, 0.0, 4.0], 0.2).unwrap());
    assert!(physics.set_linear_velocity(ball, [1.0, 0.5, 0.0]).unwrap());
    for _ in 0..12 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let identify = |node: NodeId| match node {
        n if n == body => Some(ObjectId("box".into())),
        n if n == ball => Some(ObjectId("ball".into())),
        _ => None,
    };
    let saved = physics.checkpoint(identify).unwrap();
    let wire = serde_json::to_value(&saved).unwrap();
    assert_eq!(wire["version"], 4);
    let box_part = &wire["bodies"][0]["parts"][0];
    assert!(box_part.get("angular_velocity").is_some());
    assert!(box_part.get("orientation").is_some());
    let ball_part = &wire["spheres"][0]["parts"][0];
    assert!(ball_part.get("angular_velocity").is_some());
    assert!(ball_part.get("orientation").is_some());

    let saved: Scene3dPhysicsCheckpoint = serde_json::from_value(wire).unwrap();
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored
        .restore(&saved, |id| match id.0.as_str() {
            "box" => Some(body),
            "ball" => Some(ball),
            _ => None,
        })
        .unwrap();
    assert_eq!(restored.angular_state(body), physics.angular_state(body));
    assert_eq!(restored.body_state(body), physics.body_state(body));
    assert_eq!(restored.sphere_state(ball), physics.sphere_state(ball));
    assert_eq!(restored.angular_state(ball), physics.angular_state(ball));
    restored.validate_scene_positions(&scene).unwrap();
    for _ in 0..20 {
        for solver in [&mut physics, &mut restored] {
            solver
                .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
                .unwrap();
        }
        assert_eq!(
            physics.checkpoint(identify).unwrap(),
            restored.checkpoint(identify).unwrap()
        );
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn checkpoint_v4_tamper_and_legacy_restore_rules() {
    let mut scene = SceneGraph::new(3);
    let _ground = floor(&mut scene);
    let body = unit_box(&mut scene, [0.0, 2.0, 0.0], Quat::from_rotation_z(0.4));
    let ball = sphere_at(&mut scene, [2.5, 2.0, 0.0], 0.5);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(physics.apply_torque(body, [0.0, 0.0, 4.0], 0.2).unwrap());
    assert!(physics.set_linear_velocity(ball, [1.0, 0.5, 0.0]).unwrap());
    for _ in 0..8 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "box" => Some(body),
        "ball" => Some(ball),
        _ => None,
    };
    let identify = |node: NodeId| match node {
        n if n == body => Some(ObjectId("box".into())),
        n if n == ball => Some(ObjectId("ball".into())),
        _ => None,
    };
    let saved = physics.checkpoint(identify).unwrap();
    let wire = serde_json::to_value(&saved).unwrap();
    let expected_box = physics.angular_state(body).unwrap();
    let expected_sphere = physics.angular_state(ball).unwrap();
    let scene_rotation = physics::oriented_3d::quat_normalize(
        scene
            .local(body)
            .unwrap()
            .rotation
            .to_array()
            .map(f64::from),
    )
    .unwrap();

    // Legacy version 3: sphere angular state is required, box angular state is
    // rejected; a box without angular records restores zero angular velocity
    // and the orientation from the rebuilt scene.
    let mut legacy_v3 = wire.clone();
    legacy_v3["version"] = 3.into();
    for part in legacy_v3["bodies"][0]["parts"].as_array_mut().unwrap() {
        let object = part.as_object_mut().unwrap();
        object.remove("angular_velocity");
        object.remove("orientation");
    }
    let legacy_v3: Scene3dPhysicsCheckpoint = serde_json::from_value(legacy_v3).unwrap();
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored.restore(&legacy_v3, resolve).unwrap();
    let (omega, orientation) = restored.angular_state(body).unwrap();
    assert_eq!(omega, [0.0; 3]);
    assert!(quat_angle_between(orientation, scene_rotation) < 1e-5);
    assert_eq!(restored.angular_state(ball).unwrap(), expected_sphere);
    restored.validate_scene_positions(&scene).unwrap();
    let _ = expected_box;

    // A v3 record with box angular fields is rejected.
    let mut bad_v3 = wire.clone();
    bad_v3["version"] = 3.into();
    assert!(
        restored
            .restore(&serde_json::from_value(bad_v3).unwrap(), resolve)
            .is_err()
    );

    // v4 requires angular fields for both boxes and spheres.
    for family in ["bodies", "spheres"] {
        let mut missing = wire.clone();
        for part in missing[family][0]["parts"].as_array_mut().unwrap() {
            let object = part.as_object_mut().unwrap();
            object.remove("angular_velocity");
            object.remove("orientation");
        }
        assert!(
            restored
                .restore(&serde_json::from_value(missing).unwrap(), resolve)
                .is_err(),
            "missing angular in {family}"
        );
    }
    // v4 rejects invalid angular values without changing state.
    for (family, key, index, value) in [
        (
            "bodies",
            "angular_velocity",
            0,
            serde_json::json!(f64::NAN.to_bits()),
        ),
        (
            "bodies",
            "orientation",
            0,
            serde_json::json!(2.0_f64.to_bits()),
        ),
        (
            "spheres",
            "angular_velocity",
            0,
            serde_json::json!(f64::INFINITY.to_bits()),
        ),
        (
            "spheres",
            "orientation",
            3,
            serde_json::json!(0.0_f64.to_bits()),
        ),
    ] {
        let mut bad = wire.clone();
        bad[family][0]["parts"][0][key][index] = value;
        assert!(
            restored
                .restore(&serde_json::from_value(bad).unwrap(), resolve)
                .is_err(),
            "invalid {family}.{key}"
        );
    }
    // Unsupported versions are rejected (v11; v8/v9 add oriented joint layouts
    // and v10 adds extended composite parts).
    let mut future = wire.clone();
    future["version"] = 11.into();
    assert!(
        restored
            .restore(&serde_json::from_value(future).unwrap(), resolve)
            .is_err()
    );
    // A failed restore never changed the restored state.
    assert_eq!(restored.angular_state(ball).unwrap(), expected_sphere);
    assert_eq!(
        restored.angular_state(body).unwrap(),
        ([0.0; 3], orientation)
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn oriented_queries_cover_static_and_dynamic_rotated_boxes() {
    use crate::RaycastTarget;

    let mut scene = SceneGraph::new(4);
    let static_box = scene
        .spawn(None, body_transform_3d([0.0, 0.0, 0.0]))
        .unwrap();
    let mut local = scene.local(static_box).unwrap();
    local.rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_4);
    scene.set_local(static_box, local).unwrap();
    scene
        .insert_component(
            static_box,
            StaticBody3D {
                size: [2.0; 3],
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    let dynamic_box = box_at(
        &mut scene,
        [10.0, 0.0, 0.0],
        [2.0; 3],
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_4),
        1.0,
        0.5,
    );
    let physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(physics.use_oriented_step());

    // Ray through a corner region: the rotated diamond's AABB extends to
    // x = z = sqrt(2) at y in [-1, 1], but the diamond itself satisfies
    // |x| + |z| <= sqrt(2). A ray at (1.0, *, 1.0) misses the OBB (and would
    // hit its AABB); at (0.5, *, 0.5) it hits the top face at y = 1.
    assert!(
        physics
            .raycast([1.0, 5.0, 1.0], [0.0, -1.0, 0.0], 100.0)
            .unwrap()
            .is_none()
    );
    let hit = physics
        .raycast([0.5, 5.0, 0.5], [0.0, -1.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.target, RaycastTarget::Static);
    assert_eq!(hit.owner, Some(static_box));
    assert!((hit.distance - 4.0).abs() < 1e-9, "hit={hit:?}");
    assert!((hit.normal[1] - 1.0).abs() < 1e-9);

    // A cast along -X at z = 0.5 hits the rotated diamond face at
    // x = sqrt(2) - 0.5, not at the AABB boundary x = sqrt(2).
    let hit = physics
        .raycast([5.0, 0.0, 0.5], [-1.0, 0.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    let expected_x = (2.0_f64).sqrt() - 0.5;
    assert_eq!(hit.owner, Some(static_box));
    assert!(
        (hit.distance - (5.0 - expected_x)).abs() < 1e-6,
        "hit={hit:?}"
    );

    // Dynamic rotated box owns its ray hit.
    let hit = physics
        .raycast([10.0, 5.0, 0.0], [0.0, -1.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.target, RaycastTarget::Body(dynamic_box));
    assert!((hit.distance - 4.0).abs() < 1e-9);

    // Overlap queries use exact oriented distances: a query at (1, 0, 1) is
    // 0.414 m from the diamond (outside its AABB corner).
    assert!(
        physics
            .overlap_box([1.0, 0.0, 1.0], [0.1; 3], 8)
            .unwrap()
            .is_empty()
    );
    assert!(
        physics
            .overlap_box([1.0, 0.0, 1.0], [0.45; 3], 8)
            .unwrap()
            .iter()
            .any(|hit| hit.owner == Some(static_box))
    );
    assert!(
        physics
            .overlap_box([0.5, 0.0, 0.5], [0.1; 3], 8)
            .unwrap()
            .iter()
            .any(|hit| hit.owner == Some(static_box))
    );
    assert!(
        physics
            .overlap_sphere([1.0, 0.0, 1.0], 0.3, 8)
            .unwrap()
            .iter()
            .all(|hit| hit.owner != Some(static_box))
    );
    assert!(
        physics
            .overlap_sphere([1.0, 0.0, 1.0], 0.45, 8)
            .unwrap()
            .iter()
            .any(|hit| hit.owner == Some(static_box))
    );
    // Vertical capsule (half_height 0 = sphere) and a capsule whose segment
    // passes above the diamond corner.
    assert!(
        physics
            .overlap_capsule([1.0, 0.0, 1.0], 0.0, 0.3, 8)
            .unwrap()
            .iter()
            .all(|hit| hit.owner != Some(static_box))
    );
    assert!(
        physics
            .overlap_capsule([1.0, 1.0, 1.0], 1.0, 0.3, 8)
            .unwrap()
            .iter()
            .all(|hit| hit.owner != Some(static_box))
    );
    assert!(
        physics
            .overlap_capsule([1.0, 1.0, 1.0], 1.0, 0.5, 8)
            .unwrap()
            .iter()
            .any(|hit| hit.owner == Some(static_box))
    );
    // The dynamic rotated box is found by overlap queries at its own location
    // and not at its un-rotated AABB corner.
    assert!(
        physics
            .overlap_box([10.0, 0.0, 0.0], [0.5; 3], 8)
            .unwrap()
            .iter()
            .any(|hit| hit.owner == Some(dynamic_box))
    );
    assert!(
        physics
            .overlap_box([11.0, 0.0, 1.0], [0.1; 3], 8)
            .unwrap()
            .iter()
            .all(|hit| hit.owner != Some(dynamic_box))
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn oriented_scene_modes_keep_legacy_mixed_scenes_conservative() {
    // An unconvertible (degenerate) triangle mesh keeps the scene legacy-only:
    // a rotated box and a tilted capsule stay translation-only and use
    // conservative bounds while an identity composite keeps the historical
    // compound path. Queries still use the true oriented geometry.
    let mut scene = SceneGraph::new(6);
    let _ground = floor(&mut scene);
    let mesh = scene
        .spawn(None, body_transform_3d([100.0, 0.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            mesh,
            crate::TriangleMesh3D {
                triangles: vec![[[-5.0, 0.0, -5.0], [0.0, 0.0, -5.0], [5.0, 0.0, -5.0]]],
            },
        )
        .unwrap();
    let composite = scene
        .spawn(None, body_transform_3d([0.0, 2.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            composite,
            crate::RigidComposite3D {
                parts: vec![crate::CompositePart3D {
                    center: [0.0; 3],
                    size: [1.0; 3],
                    ..Default::default()
                }],
                mass: 1.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let body = unit_box(&mut scene, [3.0, 2.0, 0.0], Quat::from_rotation_z(0.5));
    let capsule_rotation = Quat::from_rotation_z(1.0);
    let capsule = scene
        .spawn(None, body_transform_3d([6.0, 2.0, 0.0]))
        .unwrap();
    let mut local = scene.local(capsule).unwrap();
    local.rotation = capsule_rotation;
    scene.set_local(capsule, local).unwrap();
    scene
        .insert_component(
            capsule,
            RigidCapsule3D {
                radius: 0.3,
                half_height: 0.5,
                mass: 1.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(!physics.use_oriented_step());
    for owner in [body, capsule, composite] {
        assert!(physics.angular_state(owner).is_none(), "owner {owner:?}");
        assert!(!physics.apply_torque(owner, [0.0, 0.0, 1.0], 0.1).unwrap());
    }
    for _ in 0..180 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let (composite_center, _, composite_sleeping) = physics.composite_state(composite).unwrap();
    assert!(
        (composite_center[1] - 0.5).abs() < 0.06,
        "composite={composite_center:?}"
    );
    assert!(composite_sleeping);
    let (box_center, _, _) = physics.body_state(body).unwrap();
    // Rotated 1 m cube about Z by 0.5: AABB half height 0.5*(cos 0.5 + sin 0.5).
    let box_aabb_half = 0.5 * (0.5_f64.cos() + 0.5_f64.sin());
    assert!(
        (box_center[1] - box_aabb_half).abs() < 0.06,
        "box={box_center:?} half={box_aabb_half}"
    );
    let (capsule_center, _, _) = physics.capsule_state(capsule).unwrap();
    // Tilted capsule (rotation Z by 1.0): axis = (-sin 1, cos 1, 0). The
    // conservative vertical bounding capsule has radius' = 0.3 + 0.5*sin(1)
    // and half_height' = 0.5*cos(1), so it rests at their sum.
    let capsule_rest = 0.5 * 1.0_f64.cos() + 0.3 + 0.5 * 1.0_f64.sin();
    assert!(
        (capsule_center[1] - capsule_rest).abs() < 0.08,
        "capsule={capsule_center:?} expected={capsule_rest}"
    );
    assert_eq!(
        scene.local(body).unwrap().rotation,
        Quat::from_rotation_z(0.5)
    );
    assert_eq!(scene.local(capsule).unwrap().rotation, capsule_rotation);
    assert_eq!(scene.local(composite).unwrap().rotation, Quat::IDENTITY);
    physics.validate_scene_positions(&scene).unwrap();
    // Queries use the true oriented geometry even in legacy mode: the AABB
    // corner of the box is empty for the rotated OBB.
    let hits = physics
        .overlap_sphere([3.0 + 0.707, 0.0, 0.0], 0.05, 8)
        .unwrap();
    assert!(hits.iter().all(|hit| hit.owner != Some(body)));
    // The true tilted capsule does not reach the floor-level point where its
    // conservative vertical bounding capsule would overlap.
    let hits = physics.overlap_sphere([6.0, 0.15, 0.0], 0.05, 8).unwrap();
    assert!(hits.iter().all(|hit| hit.owner != Some(capsule)));
    // The identity composite still answers queries through its parts.
    let hits = physics.overlap_sphere([0.0, 0.5, 0.0], 0.05, 8).unwrap();
    assert!(hits.iter().any(|hit| hit.owner == Some(composite)));

    // Checkpoint v5 (the tilted capsule carries angular state) round-trips the
    // legacy mixed scene with identity composite parts.
    let identify = |node: NodeId| match node {
        n if n == body => Some(ObjectId("box".into())),
        n if n == capsule => Some(ObjectId("tube".into())),
        n if n == composite => Some(ObjectId("frame".into())),
        _ => None,
    };
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "box" => Some(body),
        "tube" => Some(capsule),
        "frame" => Some(composite),
        _ => None,
    };
    let saved = physics.checkpoint(identify).unwrap();
    let wire = serde_json::to_value(&saved).unwrap();
    assert_eq!(wire["version"], 5);
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored.restore(&saved, resolve).unwrap();
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);

    // A rotated static box ramp mixed with an unconvertible (degenerate)
    // triangle mesh and an identity composite keeps the conservative AABB
    // fallback for the ramp.
    let mut scene = SceneGraph::new(4);
    let _mesh = scene
        .spawn(None, body_transform_3d([100.0, 0.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            _mesh,
            crate::TriangleMesh3D {
                triangles: vec![[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]]],
            },
        )
        .unwrap();
    let ramp = scene
        .spawn(None, body_transform_3d([0.0, 0.0, 0.0]))
        .unwrap();
    let mut local = scene.local(ramp).unwrap();
    local.rotation = Quat::from_rotation_z(0.4);
    scene.set_local(ramp, local).unwrap();
    scene
        .insert_component(
            ramp,
            StaticBody3D {
                size: [8.0, 1.0, 8.0],
                restitution: 0.0,
                friction: 0.8,
            },
        )
        .unwrap();
    let composite = scene
        .spawn(None, body_transform_3d([0.0, 4.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            composite,
            crate::RigidComposite3D {
                parts: vec![crate::CompositePart3D {
                    center: [0.0; 3],
                    size: [1.0; 3],
                    ..Default::default()
                }],
                mass: 1.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(!physics.use_oriented_step());
    for _ in 0..240 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let (center, _, _) = physics.composite_state(composite).unwrap();
    // AABB half height of the rotated slab is 0.5*cos(0.4) + 4*sin(0.4) ~ 2.02.
    let aabb_half = 0.5 * 0.4_f64.cos() + 4.0 * 0.4_f64.sin();
    assert!(
        center[1] > aabb_half,
        "composite penetrated conservative AABB: {center:?} half={aabb_half}"
    );
    assert_eq!(
        scene.local(ramp).unwrap().rotation,
        Quat::from_rotation_z(0.4)
    );
    physics.validate_scene_positions(&scene).unwrap();
}

#[test]
fn precise_translation_survives_box_orientation_publishing() {
    let mut scene = SceneGraph::new(1);
    let body = unit_box(&mut scene, [0.0, 2.0, 0.0], Quat::from_rotation_z(0.2));
    let center = DVec3::new(100_000_000.125, 3.0, 8_000_000.75);
    scene.set_precise_translation(body, center).unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 2).unwrap();
    assert!(physics.set_angular_velocity(body, [0.0, 0.0, 2.0]).unwrap());
    for _ in 0..5 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 4).unwrap();
    }
    assert_eq!(scene.local_translation_f64(body).unwrap(), center);
    assert_eq!(
        scene.local_translation_f64(body).unwrap().to_array(),
        physics.body_state(body).unwrap().0
    );
    assert!(scene.precise_translation_bits(body).unwrap().is_some());
    assert!(
        scene
            .local(body)
            .unwrap()
            .rotation
            .angle_between(Quat::from_rotation_z(0.2))
            .abs()
            > 0.05
    );
    physics.validate_scene_positions(&scene).unwrap();
}

#[test]
fn sync_from_scene_and_rebind_preserve_box_angular_state() {
    let mut scene = SceneGraph::new(4);
    let _ground = floor(&mut scene);
    let first = unit_box(&mut scene, [0.0, 2.0, 0.0], Quat::from_rotation_z(0.2));
    let second = unit_box(&mut scene, [2.0, 2.0, 0.0], Quat::IDENTITY);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(
        physics
            .set_angular_velocity(first, [0.0, 0.0, 2.0])
            .unwrap()
    );
    assert!(
        physics
            .set_linear_velocity(second, [1.0, 0.0, 0.0])
            .unwrap()
    );
    for _ in 0..3 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    // Authored rotation is re-read by sync_from_scene while angular velocity is kept.
    let mut local = scene.local(first).unwrap();
    local.rotation = Quat::from_rotation_z(0.45);
    scene.set_local(first, local).unwrap();
    physics.sync_from_scene(&scene).unwrap();
    let (omega, orientation) = physics.angular_state(first).unwrap();
    assert_eq!(omega, [0.0, 0.0, 2.0]);
    assert!(
        quat_angle_between(
            orientation,
            physics::oriented_3d::quat_normalize(
                Quat::from_rotation_z(0.45).to_array().map(f64::from)
            )
            .unwrap()
        ) < 1e-6
    );

    // Rebind after a topology change carries angular state for unchanged owners.
    let carried_second = physics.body_state(second).unwrap();
    let (carried_omega, _) = physics.angular_state(second).unwrap();
    let extra = unit_box(&mut scene, [4.0, 2.0, 0.0], Quat::from_rotation_x(0.3));
    crate::synchronize_rigid_bodies(&scene, None, Some(&mut physics), |_| None).unwrap();
    assert_eq!(physics.angular_state(second).unwrap().0, carried_omega);
    assert_eq!(physics.body_state(second).unwrap(), carried_second);
    let (extra_omega, extra_orientation) = physics.angular_state(extra).unwrap();
    assert_eq!(extra_omega, [0.0; 3]);
    assert!(
        quat_angle_between(
            extra_orientation,
            physics::oriented_3d::quat_normalize(
                Quat::from_rotation_x(0.3).to_array().map(f64::from)
            )
            .unwrap()
        ) < 1e-6
    );

    // A scene rotation edit without an explicit sync marks the bindings stale:
    // the rebind reads the new authored rotation and restarts that owner from
    // its scene pose instead of carrying the old angular/linear state.
    let mut local = scene.local(second).unwrap();
    local.rotation = Quat::from_rotation_x(0.25);
    scene.set_local(second, local).unwrap();
    crate::synchronize_rigid_bodies(&scene, None, Some(&mut physics), |_| None).unwrap();
    let (omega, orientation) = physics.angular_state(second).unwrap();
    assert_eq!(omega, [0.0; 3]);
    assert!(
        quat_angle_between(
            orientation,
            physics::oriented_3d::quat_normalize(
                Quat::from_rotation_x(0.25).to_array().map(f64::from)
            )
            .unwrap()
        ) < 1e-5
    );
    assert_eq!(physics.body_state(second).unwrap().1, [0.0; 3]);
}

#[test]
fn validate_scene_positions_detects_orientation_mismatch_and_mixed_rotated_box_checkpoints() {
    let mut scene = SceneGraph::new(2);
    let _ground = floor(&mut scene);
    let body = unit_box(&mut scene, [0.0, 2.0, 0.0], Quat::from_rotation_z(0.4));
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(physics.set_angular_velocity(body, [0.0, 0.0, 2.0]).unwrap());
    for _ in 0..2 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    physics.validate_scene_positions(&scene).unwrap();
    let saved = scene.local(body).unwrap();
    let mut moved = saved;
    moved.rotation = Quat::from_rotation_z(-0.8);
    scene.set_local(body, moved).unwrap();
    assert!(physics.validate_scene_positions(&scene).is_err());
    scene.set_local(body, saved).unwrap();
    physics.validate_scene_positions(&scene).unwrap();

    // A rotated box plus a vertical capsule runs the oriented solver; the
    // vertical capsule has no angular state, so the checkpoint stays v4 and
    // round-trips the box orientation while the capsule orientation comes from
    // the rebuilt scene.
    let mut scene = SceneGraph::new(3);
    let _ground = floor(&mut scene);
    let capsule = scene
        .spawn(None, body_transform_3d([3.0, 2.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            capsule,
            RigidCapsule3D {
                radius: 0.3,
                half_height: 0.5,
                mass: 1.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let body = unit_box(&mut scene, [0.0, 2.0, 0.0], Quat::from_rotation_z(0.4));
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(physics.use_oriented_step());
    for _ in 0..5 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let identify = |node: NodeId| match node {
        n if n == body => Some(ObjectId("box".into())),
        n if n == capsule => Some(ObjectId("tube".into())),
        _ => None,
    };
    let saved = physics.checkpoint(identify).unwrap();
    let wire = serde_json::to_value(&saved).unwrap();
    assert_eq!(wire["version"], 4);
    assert!(wire["bodies"][0]["parts"][0].get("orientation").is_some());
    assert!(wire["capsules"][0]["parts"][0].get("orientation").is_none());
    let saved: Scene3dPhysicsCheckpoint = serde_json::from_value(wire).unwrap();
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored
        .restore(&saved, |id| match id.0.as_str() {
            "box" => Some(body),
            "tube" => Some(capsule),
            _ => None,
        })
        .unwrap();
    assert_eq!(restored.body_state(body), physics.body_state(body));
    assert_eq!(
        restored.capsule_state(capsule),
        physics.capsule_state(capsule)
    );
    restored.validate_scene_positions(&scene).unwrap();
    for _ in 0..20 {
        for solver in [&mut physics, &mut restored] {
            solver
                .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
                .unwrap();
        }
        assert_eq!(
            physics.checkpoint(identify).unwrap(),
            restored.checkpoint(identify).unwrap()
        );
    }
}

#[test]
fn static_composite_floor_supports_an_oriented_box_and_sphere() {
    let mut scene = SceneGraph::new(3);
    let floor_owner = scene
        .spawn(None, body_transform_3d([0.0, 0.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            floor_owner,
            crate::CompositeCollider3D {
                parts: vec![crate::CompositePart3D {
                    center: [0.0, -0.5, 0.0],
                    size: [20.0, 1.0, 20.0],
                    ..Default::default()
                }],
            },
        )
        .unwrap();
    let body = unit_box(&mut scene, [0.0, 1.6, 0.0], Quat::from_rotation_z(0.5));
    let ball = sphere_at(&mut scene, [2.5, 1.8, 0.0], 0.5);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(physics.use_oriented_step());
    for _ in 0..360 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    let (box_center, _, box_sleeping) = physics.body_state(body).unwrap();
    assert!((box_center[1] - 0.5).abs() < 0.05, "box={box_center:?}");
    assert!(box_sleeping);
    let (ball_center, _, ball_sleeping) = physics.sphere_state(ball).unwrap();
    assert!((ball_center[1] - 0.5).abs() < 0.04, "ball={ball_center:?}");
    assert!(ball_sleeping);
    assert_eq!(scene.local(floor_owner).unwrap().rotation, Quat::IDENTITY);
    physics.validate_scene_positions(&scene).unwrap();
}

#[test]
fn oriented_queries_follow_the_accepted_solver_state() {
    let mut scene = SceneGraph::new(3);
    let static_box = scene
        .spawn(None, body_transform_3d([0.0, 0.0, 0.0]))
        .unwrap();
    let mut local = scene.local(static_box).unwrap();
    local.rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_4);
    scene.set_local(static_box, local).unwrap();
    scene
        .insert_component(
            static_box,
            StaticBody3D {
                size: [2.0; 3],
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    let body = box_at(
        &mut scene,
        [5.0, 0.0, 0.0],
        [2.0; 3],
        Quat::from_rotation_z(0.4),
        1.0,
        0.5,
    );
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(physics.set_linear_velocity(body, [0.0, 0.0, 4.0]).unwrap());
    physics.step(&mut scene, [0.0; 3], 0.5, 4).unwrap();
    let (center, _, _) = physics.body_state(body).unwrap();
    assert!((center[2] - 2.0).abs() < 1e-9, "center={center:?}");
    // The old query location is empty; the new one sees the moved rotated box.
    assert!(
        physics
            .overlap_box([5.0, 0.0, 0.0], [0.5; 3], 8)
            .unwrap()
            .is_empty()
    );
    assert!(
        physics
            .overlap_box([5.0, 0.0, 2.0], [0.5; 3], 8)
            .unwrap()
            .iter()
            .any(|hit| hit.owner == Some(body))
    );
    let hit = physics
        .raycast([5.0, 5.0, 2.0], [0.0, -1.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.owner, Some(body));
    assert!(
        physics
            .raycast([5.0, 5.0, 0.0], [0.0, -1.0, 0.0], 100.0)
            .unwrap()
            .is_none()
    );
}

#[test]
fn oriented_ever_keeps_v4_checkpoints_idempotent_for_identity_boxes() {
    let mut scene = SceneGraph::new(2);
    let floor_owner = scene
        .spawn(None, body_transform_3d([0.0, -0.5, 0.0]))
        .unwrap();
    let mut local = scene.local(floor_owner).unwrap();
    local.rotation = Quat::from_rotation_y(0.5);
    scene.set_local(floor_owner, local).unwrap();
    scene
        .insert_component(
            floor_owner,
            StaticBody3D {
                size: [20.0, 1.0, 20.0],
                restitution: 0.0,
                friction: 0.8,
            },
        )
        .unwrap();
    // An axis-aligned dynamic box in a yaw-rotated-floor scene runs the
    // oriented solver; the checkpoint therefore uses the v4 layout.
    let body = unit_box(&mut scene, [0.0, 2.0, 0.0], Quat::IDENTITY);
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    physics
        .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
        .unwrap();
    let identify = |node: NodeId| (node == body).then(|| ObjectId("box".into()));
    let saved = physics.checkpoint(identify).unwrap();
    let wire = serde_json::to_value(&saved).unwrap();
    assert_eq!(wire["version"], 4);
    let mut restored = Scene3dPhysics::build(&scene, 4).unwrap();
    restored
        .restore(&saved, |id| (id.0 == "box").then_some(body))
        .unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);
    assert_eq!(restored.body_state(body), physics.body_state(body));
}

#[test]
#[allow(clippy::too_many_lines)]
fn identity_orientation_reset_publishes_and_keeps_v4_without_angular_velocity() {
    // Exact verifier repro: a box authored rotated on an identity floor is
    // reset to identity (zero angular velocity, no spinning dodge) and stepped.
    // The reset must publish to the scene, validate and stay on checkpoint v4.
    let mut scene = SceneGraph::new(2);
    let _ground = floor(&mut scene);
    let body = unit_box(&mut scene, [0.0, 2.0, 0.0], Quat::from_rotation_z(0.4));
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(physics.use_oriented_step());
    assert!(physics.set_orientation(body, [0.0, 0.0, 0.0, 1.0]).unwrap());
    assert_eq!(physics.angular_state(body), Some(([0.0; 3], QUAT_IDENTITY)));
    physics
        .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
        .unwrap();
    assert!(
        scene
            .local(body)
            .unwrap()
            .rotation
            .angle_between(Quat::IDENTITY)
            .abs()
            < 1e-9,
        "stale scene rotation: {:?}",
        scene.local(body).unwrap().rotation
    );
    physics.validate_scene_positions(&scene).unwrap();

    let identify = |node: NodeId| (node == body).then(|| ObjectId("box".into()));
    let saved = physics.checkpoint(identify).unwrap();
    let wire = serde_json::to_value(&saved).unwrap();
    assert_eq!(wire["version"], 4);
    let part = &wire["bodies"][0]["parts"][0];
    assert!(part.get("orientation").is_some());
    assert!(part.get("angular_velocity").is_some());
    let saved: Scene3dPhysicsCheckpoint = serde_json::from_value(wire).unwrap();
    let mut restored = Scene3dPhysics::build(&scene, 4).unwrap();
    restored
        .restore(&saved, |id| (id.0 == "box").then_some(body))
        .unwrap();
    assert_eq!(
        restored.angular_state(body),
        Some(([0.0; 3], QUAT_IDENTITY))
    );
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);
    for _ in 0..80 {
        for solver in [&mut physics, &mut restored] {
            solver
                .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
                .unwrap();
        }
        assert_eq!(
            physics.checkpoint(identify).unwrap(),
            restored.checkpoint(identify).unwrap()
        );
    }
    physics.validate_scene_positions(&scene).unwrap();

    // A genuinely tilted and spinning box is reset with identity orientation
    // and zero angular velocity; the reset still publishes and remains v4.
    let mut scene = SceneGraph::new(1);
    let body = unit_box(&mut scene, [0.0, 2.0, 0.0], Quat::from_rotation_z(0.3));
    let mut physics = Scene3dPhysics::build(&scene, 2).unwrap();
    assert!(physics.apply_torque(body, [0.0, 0.0, 5.0], 0.2).unwrap());
    for _ in 0..6 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    }
    assert!(
        scene
            .local(body)
            .unwrap()
            .rotation
            .angle_between(Quat::IDENTITY)
            .abs()
            > 0.2
    );
    assert!(physics.set_orientation(body, [0.0, 0.0, 0.0, 1.0]).unwrap());
    assert!(physics.set_angular_velocity(body, [0.0; 3]).unwrap());
    physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    assert!(
        scene
            .local(body)
            .unwrap()
            .rotation
            .angle_between(Quat::IDENTITY)
            .abs()
            < 1e-9,
        "stale scene rotation after reset: {:?}",
        scene.local(body).unwrap().rotation
    );
    physics.validate_scene_positions(&scene).unwrap();
    let identify = |node: NodeId| (node == body).then(|| ObjectId("box".into()));
    let saved = physics.checkpoint(identify).unwrap();
    assert_eq!(
        serde_json::to_value(&saved).unwrap()["version"],
        4,
        "identity reset must stay on the v4 layout"
    );
    let mut restored = Scene3dPhysics::build(&scene, 2).unwrap();
    restored
        .restore(&saved, |id| (id.0 == "box").then_some(body))
        .unwrap();
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);
    for _ in 0..20 {
        for solver in [&mut physics, &mut restored] {
            solver.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
        }
        assert_eq!(
            physics.checkpoint(identify).unwrap(),
            restored.checkpoint(identify).unwrap()
        );
    }
}

#[test]
fn oriented_mode_and_v4_layout_survive_a_rebind() {
    let mut scene = SceneGraph::new(4);
    let floor_owner = scene
        .spawn(None, body_transform_3d([0.0, -0.5, 0.0]))
        .unwrap();
    let mut local = scene.local(floor_owner).unwrap();
    local.rotation = Quat::from_rotation_y(0.5);
    scene.set_local(floor_owner, local).unwrap();
    scene
        .insert_component(
            floor_owner,
            StaticBody3D {
                size: [20.0, 1.0, 20.0],
                restitution: 0.0,
                friction: 0.8,
            },
        )
        .unwrap();
    // Axis-aligned dynamic box on a yaw-rotated floor: the scene enters
    // oriented mode on the first tick even though the box stay axis-aligned.
    let body = unit_box(&mut scene, [0.0, 2.0, 0.0], Quat::IDENTITY);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics
        .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
        .unwrap();
    let identify = |node: NodeId| (node == body).then(|| ObjectId("box".into()));
    assert_eq!(
        serde_json::to_value(physics.checkpoint(identify).unwrap()).unwrap()["version"],
        4
    );

    // Topology edit + command-barrier rebind: oriented mode and the v4 layout
    // must persist even though the new solver is built from the scene.
    let extra = scene
        .spawn(None, body_transform_3d([6.0, 0.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            extra,
            StaticSphere3D {
                radius: 0.5,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    crate::synchronize_rigid_bodies(&scene, None, Some(&mut physics), |_| None).unwrap();
    // The topology change really rebuilt the solver (floor + new static sphere).
    assert_eq!(physics.static_count(), 1);
    assert_eq!(physics.static_sphere_count(), 1);
    assert!(physics.use_oriented_step());
    let saved = physics.checkpoint(identify).unwrap();
    let wire = serde_json::to_value(&saved).unwrap();
    assert_eq!(
        wire["version"], 4,
        "rebind must not drop oriented scenes to the legacy checkpoint layout"
    );
    assert!(wire["bodies"][0]["parts"][0].get("orientation").is_some());
    assert!(
        wire["bodies"][0]["parts"][0]
            .get("angular_velocity")
            .is_some()
    );
    let saved: Scene3dPhysicsCheckpoint = serde_json::from_value(wire).unwrap();
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored
        .restore(&saved, |id| (id.0 == "box").then_some(body))
        .unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);
    assert_eq!(restored.body_state(body), physics.body_state(body));
    restored.validate_scene_positions(&scene).unwrap();
    for _ in 0..40 {
        for solver in [&mut physics, &mut restored] {
            solver
                .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
                .unwrap();
        }
        assert_eq!(
            physics.checkpoint(identify).unwrap(),
            restored.checkpoint(identify).unwrap()
        );
    }
    physics.validate_scene_positions(&scene).unwrap();
}
