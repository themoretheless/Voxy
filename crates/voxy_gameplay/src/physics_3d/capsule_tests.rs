//! Scene-level tests for oriented 3D capsules: rotated build and publish,
//! angular commands/inertia, capsule-capsule/box/sphere contacts, CCD,
//! checkpoint v5, oriented queries and mixed-scene fallback residuals.
use super::*;
use physics::oriented_3d::{quat_normalize, quat_rotate};
use physics::oriented_capsule_3d::capsule_inertia_3d;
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

fn capsule_at(
    scene: &mut SceneGraph,
    center: [f32; 3],
    rotation: Quat,
    radius: f32,
    half_height: f32,
    mass: f32,
    friction: f32,
) -> NodeId {
    let mut local = body_transform_3d(center);
    local.rotation = rotation;
    let owner = scene.spawn(None, local).unwrap();
    scene
        .insert_component(
            owner,
            RigidCapsule3D {
                radius,
                half_height,
                mass,
                restitution: 0.0,
                friction,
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

fn static_capsule_at(
    scene: &mut SceneGraph,
    center: [f32; 3],
    rotation: Quat,
    radius: f32,
    half_height: f32,
) -> NodeId {
    let mut local = body_transform_3d(center);
    local.rotation = rotation;
    let owner = scene.spawn(None, local).unwrap();
    scene
        .insert_component(
            owner,
            StaticCapsule3D {
                radius,
                half_height,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    owner
}

fn normalized(rotation: Quat) -> [f64; 4] {
    quat_normalize(rotation.to_array().map(f64::from)).unwrap()
}

#[test]
fn rotated_capsule_falls_settles_on_its_side_publishes_and_rebuilds() {
    let mut scene = SceneGraph::new(3);
    let ground = floor(&mut scene);
    let tilted_rotation = Quat::from_rotation_x(1.0);
    let tilted = capsule_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        tilted_rotation,
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let upright = capsule_at(
        &mut scene,
        [3.0, 2.0, 0.0],
        Quat::IDENTITY,
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(physics.use_oriented_step());
    let (omega, orientation) = physics.angular_state(tilted).unwrap();
    assert_eq!(omega, [0.0; 3]);
    assert!(quat_angle_between(orientation, normalized(tilted_rotation)) < 1e-6);
    for _ in 0..420 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    let (center, velocity, sleeping) = physics.capsule_state(tilted).unwrap();
    assert!((center[1] - 0.3).abs() < 0.08, "tilted={center:?}");
    assert!(velocity.iter().all(|value| value.abs() < 0.1));
    assert!(sleeping, "tipped capsule should sleep");
    let (omega, orientation) = physics.angular_state(tilted).unwrap();
    assert!(omega.iter().all(|value| value.abs() < 1e-3));
    let axis = quat_rotate(orientation, [0.0, 1.0, 0.0]);
    assert!(
        axis[1].abs() < 0.2,
        "capsule should lie on its side: {axis:?}"
    );
    let local = scene.local(tilted).unwrap();
    assert!(
        local.rotation.angle_between(Quat::IDENTITY).abs() > 0.2,
        "published rotation should differ from the upright pose: {:?}",
        local.rotation
    );
    assert_eq!(scene.local(ground).unwrap().rotation, Quat::IDENTITY);
    physics.validate_scene_positions(&scene).unwrap();

    let (upright_center, _, upright_sleeping) = physics.capsule_state(upright).unwrap();
    assert!(
        (upright_center[1] - 0.8).abs() < 0.05,
        "upright={upright_center:?}"
    );
    assert!(upright_sleeping);
    assert_eq!(scene.local(upright).unwrap().rotation, Quat::IDENTITY);

    // A rebuilt solver reads the published capsule rotation as its orientation.
    let rebuilt = Scene3dPhysics::build(&scene, 8).unwrap();
    let (_, rebuilt_orientation) = rebuilt.angular_state(tilted).unwrap();
    assert!(quat_angle_between(rebuilt_orientation, normalized(local.rotation)) < 1e-4);
    rebuilt.validate_scene_positions(&scene).unwrap();
}

#[test]
#[allow(clippy::too_many_lines)]
fn capsule_angular_commands_use_solid_capsule_inertia() {
    let mut scene = SceneGraph::new(1);
    let body = capsule_at(
        &mut scene,
        [0.0, 3.0, 0.0],
        Quat::IDENTITY,
        0.25,
        0.5,
        2.0,
        0.5,
    );
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    let inertia = capsule_inertia_3d(2.0, 0.5, 0.25);

    // Torque about the symmetry axis (local +Y) uses the axial inertia.
    assert!(physics.apply_torque(body, [0.0, 1.5, 0.0], 0.2).unwrap());
    let (omega, _) = physics.angular_state(body).unwrap();
    let expected_axial = 1.5 * 0.2 / inertia.axial;
    assert!((omega[1] - expected_axial).abs() < 1e-12, "{omega:?}");
    // Torque about a perpendicular axis uses the perpendicular inertia.
    assert!(physics.apply_torque(body, [2.0, 0.0, 0.0], 0.1).unwrap());
    let (omega, _) = physics.angular_state(body).unwrap();
    let expected_perp = 2.0 * 0.1 / inertia.perpendicular;
    assert!((omega[0] - expected_perp).abs() < 1e-12, "{omega:?}");

    // Angular impulses mirror the same inverse-inertia components.
    assert!(physics.set_angular_velocity(body, [0.0; 3]).unwrap());
    assert!(
        physics
            .apply_angular_impulse(body, [0.0, inertia.axial, 0.0])
            .unwrap()
    );
    assert!(
        physics
            .apply_angular_impulse(body, [inertia.perpendicular, 0.0, 0.0])
            .unwrap()
    );
    let (omega, _) = physics.angular_state(body).unwrap();
    assert!(
        (omega[1] - 1.0).abs() < 1e-12 && (omega[0] - 1.0).abs() < 1e-12,
        "{omega:?}"
    );

    // Orientation command normalizes and re-derives nothing until the next tick.
    assert!(physics.set_angular_velocity(body, [0.0; 3]).unwrap());
    assert!(physics.set_orientation(body, [0.0, 0.0, 0.5, 0.5]).unwrap());
    let (omega, orientation) = physics.angular_state(body).unwrap();
    assert_eq!(omega, [0.0; 3]);
    assert!((orientation[3] - 0.5_f64.sqrt()).abs() < 1e-12);

    // Off-centre impulses: perpendicular arm with a tangential impulse creates
    // an angular impulse about the symmetry axis; an arm along the axis turns
    // a perpendicular impulse into a perpendicular spin.
    assert!(physics.set_orientation(body, [0.0, 0.0, 0.0, 1.0]).unwrap());
    assert!(physics.set_linear_velocity(body, [0.0; 3]).unwrap());
    assert!(
        physics
            .apply_impulse_at_point(body, [0.0, 0.0, 2.0], [0.5, 3.0, 0.0])
            .unwrap()
    );
    assert_eq!(physics.capsule_state(body).unwrap().1, [0.0, 0.0, 1.0]);
    let (omega, _) = physics.angular_state(body).unwrap();
    assert!(
        (omega[1] + 1.0 / inertia.axial).abs() < 1e-12,
        "axial spin {omega:?}"
    );
    assert!(physics.set_angular_velocity(body, [0.0; 3]).unwrap());
    assert!(
        physics
            .apply_impulse_at_point(body, [2.0, 0.0, 0.0], [0.0, 3.5, 0.0])
            .unwrap()
    );
    let (omega, _) = physics.angular_state(body).unwrap();
    assert!(
        (omega[2] + 1.0 / inertia.perpendicular).abs() < 1e-12,
        "perpendicular spin {omega:?}"
    );

    // Commands wake a sleeping capsule; errors leave state unchanged.
    assert!(physics.set_sleeping(body, true));
    assert!(
        physics
            .apply_angular_impulse(body, [0.0, 0.0, 0.0])
            .unwrap()
    );
    assert!(!physics.is_sleeping(body).unwrap());
    let before = physics.angular_state(body);
    for result in [
        physics.set_angular_velocity(body, [f64::NAN, 0.0, 0.0]),
        physics.apply_angular_impulse(body, [f64::INFINITY, 0.0, 0.0]),
        physics.apply_torque(body, [0.0, 0.0, 1.0], 0.0),
        physics.apply_torque(body, [0.0, 0.0, 1.0], -0.1),
        physics.apply_torque(body, [f64::MAX, 0.0, 0.0], 2.0),
        physics.set_orientation(body, [0.0, 0.0, 0.0, 0.0]),
        physics.set_orientation(body, [f64::NAN, 0.0, 0.0, 1.0]),
        physics.apply_impulse_at_point(body, [f64::NAN, 0.0, 0.0], [0.0; 3]),
        physics.apply_impulse_at_point(body, [1.0, 0.0, 0.0], [f64::NAN, 0.0, 0.0]),
    ] {
        assert!(result.is_err());
    }
    assert_eq!(physics.angular_state(body), before);

    // Stepping advances the orientation and publishes it; the scene rotation
    // is updated when the capsule spins.
    physics.set_angular_velocity(body, [3.0, 0.0, 0.0]).unwrap();
    let before_rotation = scene.local(body).unwrap().rotation;
    physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    assert!(
        before_rotation
            .angle_between(scene.local(body).unwrap().rotation)
            .abs()
            > 0.01
    );
    physics.validate_scene_positions(&scene).unwrap();
}

#[test]
#[allow(clippy::too_many_lines)]
fn capsule_angular_commands_reject_static_unknown_and_mixed_shapes() {
    // An unconvertible (degenerate) triangle mesh keeps the scene legacy-only:
    // capsules, boxes and composites stay translation-only there.
    let mut scene = SceneGraph::new(5);
    let _ground = floor(&mut scene);
    let capsule = capsule_at(
        &mut scene,
        [3.0, 2.0, 0.0],
        Quat::from_rotation_z(0.4),
        0.3,
        0.5,
        1.0,
        0.5,
    );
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
    let mut mixed = Scene3dPhysics::build(&scene, 8).unwrap();
    for owner in [capsule, composite, _ground] {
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

    // An oriented scene: ghosts and statics still reject capsule commands.
    let mut scene = SceneGraph::new(3);
    let ground = floor(&mut scene);
    let capsule = capsule_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        Quat::from_rotation_x(0.5),
        0.3,
        0.5,
        1.0,
        0.5,
    );
    let static_capsule = static_capsule_at(
        &mut scene,
        [4.0, 1.0, 0.0],
        Quat::from_rotation_z(0.4),
        0.3,
        0.5,
    );
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    let ghost = {
        let mut other = SceneGraph::new(1);
        other.spawn(None, body_transform_3d([0.0; 3])).unwrap()
    };
    assert!(physics.angular_state(capsule).is_some());
    for owner in [ground, static_capsule, ghost] {
        assert!(physics.angular_state(owner).is_none(), "owner {owner:?}");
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
    // The capsule itself accepts the angular API.
    assert!(
        physics
            .set_angular_velocity(capsule, [1.0, 0.0, 0.0])
            .unwrap()
    );
    assert!(physics.apply_torque(capsule, [0.0, 0.0, 1.0], 0.1).unwrap());
    assert!(
        physics
            .set_orientation(capsule, [0.0, 0.0, 0.0, 1.0])
            .unwrap()
    );
    assert!(
        physics
            .apply_impulse_at_point(capsule, [0.0, 2.0, 0.0], [0.5, 2.0, 0.0])
            .unwrap()
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn capsule_box_sphere_contacts_support_stacks_and_sleep() {
    // A horizontal capsule on the floor supports a box; a sphere rests nearby.
    let mut scene = SceneGraph::new(4);
    let _ground = floor(&mut scene);
    let capsule = capsule_at(
        &mut scene,
        [0.0, 1.0, 0.0],
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        0.3,
        0.5,
        1.2,
        0.7,
    );
    let box_owner = box_at(
        &mut scene,
        [0.0, 2.1, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    let sphere = sphere_at(&mut scene, [3.0, 1.2, 0.0], 0.4);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(physics.use_oriented_step());
    for _ in 0..480 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    let (capsule_center, _, capsule_sleeping) = physics.capsule_state(capsule).unwrap();
    assert!(
        (capsule_center[1] - 0.3).abs() < 0.08,
        "capsule={capsule_center:?}"
    );
    assert!(capsule_sleeping);
    let (box_center, _, box_sleeping) = physics.body_state(box_owner).unwrap();
    assert!((box_center[1] - 1.1).abs() < 0.12, "box={box_center:?}");
    assert!(box_sleeping);
    let (sphere_center, _, sphere_sleeping) = physics.sphere_state(sphere).unwrap();
    assert!(
        (sphere_center[1] - 0.4).abs() < 0.06,
        "sphere={sphere_center:?}"
    );
    assert!(sphere_sleeping);
    physics.validate_scene_positions(&scene).unwrap();

    // A horizontal capsule resting on a box: the box centre rests at 0.5, its
    // top is 1.0, so the capsule centre rests at 1.0 + radius = 1.3.
    let mut scene = SceneGraph::new(3);
    let _ground = floor(&mut scene);
    let box_owner = box_at(
        &mut scene,
        [0.0, 0.6, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    let capsule = capsule_at(
        &mut scene,
        [0.0, 1.8, 0.0],
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    for _ in 0..420 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    let (box_center, _, box_sleeping) = physics.body_state(box_owner).unwrap();
    let (capsule_center, _, capsule_sleeping) = physics.capsule_state(capsule).unwrap();
    assert!((box_center[1] - 0.5).abs() < 0.06, "box={box_center:?}");
    assert!(
        (capsule_center[1] - 1.3).abs() < 0.1,
        "capsule={capsule_center:?}"
    );
    assert!(box_sleeping && capsule_sleeping);

    // A sphere resting on a horizontal capsule.
    let mut scene = SceneGraph::new(3);
    let _ground = floor(&mut scene);
    let capsule = capsule_at(
        &mut scene,
        [0.0, 0.35, 0.0],
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        0.3,
        0.6,
        1.2,
        0.7,
    );
    let sphere = sphere_at(&mut scene, [0.0, 1.2, 0.0], 0.4);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    for _ in 0..420 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    let (capsule_center, _, capsule_sleeping) = physics.capsule_state(capsule).unwrap();
    let (sphere_center, _, sphere_sleeping) = physics.sphere_state(sphere).unwrap();
    assert!(
        (capsule_center[1] - 0.3).abs() < 0.08,
        "capsule={capsule_center:?}"
    );
    assert!(
        (sphere_center[1] - 1.0).abs() < 0.1,
        "sphere={sphere_center:?}"
    );
    assert!(capsule_sleeping && sphere_sleeping);

    // Two upright capsules stacked end-to-end.
    let mut scene = SceneGraph::new(3);
    let _ground = floor(&mut scene);
    let lower = capsule_at(
        &mut scene,
        [0.0, 0.9, 0.0],
        Quat::IDENTITY,
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let upper = capsule_at(
        &mut scene,
        [0.0, 2.5, 0.0],
        Quat::IDENTITY,
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    for _ in 0..420 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    let (lower_center, _, lower_sleeping) = physics.capsule_state(lower).unwrap();
    let (upper_center, _, upper_sleeping) = physics.capsule_state(upper).unwrap();
    assert!(
        (lower_center[1] - 0.8).abs() < 0.06,
        "lower={lower_center:?}"
    );
    assert!(
        (upper_center[1] - 2.4).abs() < 0.12,
        "upper={upper_center:?}"
    );
    assert!(lower_sleeping && upper_sleeping);
}

#[test]
#[allow(clippy::too_many_lines)]
fn fast_capsule_and_spinning_capsule_do_not_tunnel_in_the_scene() {
    // Fast tilted capsule against a thin rotated wall.
    let mut scene = SceneGraph::new(3);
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
    let capsule = capsule_at(
        &mut scene,
        [-2.5, 0.0, 0.0],
        Quat::from_rotation_z(0.4),
        0.3,
        0.5,
        1.0,
        0.0,
    );
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(physics.use_oriented_step());
    assert!(
        physics
            .set_linear_velocity(capsule, [300.0, 0.0, 0.0])
            .unwrap()
    );
    assert!(
        physics
            .set_angular_velocity(capsule, [0.0, 160.0, 0.0])
            .unwrap()
    );
    physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    let (center, _, _) = physics.capsule_state(capsule).unwrap();
    assert!(center[0] < 0.0, "capsule tunneled through wall: {center:?}");

    // Fast box against a static tilted capsule.
    let mut scene = SceneGraph::new(2);
    let _static_capsule = static_capsule_at(
        &mut scene,
        [0.0, 0.0, 0.0],
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        0.5,
        1.0,
    );
    let box_owner = box_at(
        &mut scene,
        [-4.0, 0.0, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.0,
    );
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(physics.use_oriented_step());
    assert!(
        physics
            .set_linear_velocity(box_owner, [300.0, 0.0, 0.0])
            .unwrap()
    );
    physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    let (center, _, _) = physics.body_state(box_owner).unwrap();
    assert!(
        center[0] < -1.0,
        "box tunneled through static capsule: {center:?}"
    );

    // Fast capsule against a static sphere.
    let mut scene = SceneGraph::new(2);
    let sphere = scene
        .spawn(None, body_transform_3d([0.0, 0.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            sphere,
            StaticSphere3D {
                radius: 0.5,
                restitution: 0.0,
                friction: 0.0,
            },
        )
        .unwrap();
    let capsule = capsule_at(
        &mut scene,
        [-3.0, 0.0, 0.0],
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        0.3,
        0.5,
        1.0,
        0.0,
    );
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(
        physics
            .set_linear_velocity(capsule, [300.0, 0.0, 0.0])
            .unwrap()
    );
    physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    let (center, _, _) = physics.capsule_state(capsule).unwrap();
    assert!(
        center[0] < -0.5,
        "capsule tunneled through static sphere: {center:?}"
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn checkpoint_v5_roundtrip_legacy_tamper_and_continuation() {
    let mut scene = SceneGraph::new(4);
    let _ground = floor(&mut scene);
    let capsule = capsule_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        Quat::from_rotation_x(0.6),
        0.3,
        0.5,
        1.2,
        0.6,
    );
    let box_owner = box_at(
        &mut scene,
        [2.5, 2.0, 0.0],
        [1.0; 3],
        Quat::from_rotation_z(0.3),
        1.0,
        0.6,
    );
    let ball = sphere_at(&mut scene, [-2.5, 2.0, 0.0], 0.4);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(physics.apply_torque(capsule, [1.0, 0.0, 0.0], 0.2).unwrap());
    assert!(
        physics
            .apply_torque(box_owner, [0.0, 0.0, 3.0], 0.2)
            .unwrap()
    );
    assert!(physics.set_linear_velocity(ball, [0.5, 0.0, 0.0]).unwrap());
    for _ in 0..10 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let identify = |node: NodeId| match node {
        n if n == capsule => Some(ObjectId("capsule".into())),
        n if n == box_owner => Some(ObjectId("box".into())),
        n if n == ball => Some(ObjectId("ball".into())),
        _ => None,
    };
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "capsule" => Some(capsule),
        "box" => Some(box_owner),
        "ball" => Some(ball),
        _ => None,
    };
    let saved = physics.checkpoint(identify).unwrap();
    let wire = serde_json::to_value(&saved).unwrap();
    assert_eq!(wire["version"], 5);
    for family in ["bodies", "spheres", "capsules"] {
        let part = &wire[family][0]["parts"][0];
        assert!(
            part.get("angular_velocity").is_some() && part.get("orientation").is_some(),
            "{family} must carry angular state in v5"
        );
    }
    let saved: Scene3dPhysicsCheckpoint = serde_json::from_value(wire.clone()).unwrap();
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored.restore(&saved, resolve).unwrap();
    assert_eq!(
        restored.angular_state(capsule),
        physics.angular_state(capsule)
    );
    assert_eq!(
        restored.capsule_state(capsule),
        physics.capsule_state(capsule)
    );
    assert_eq!(
        restored.body_state(box_owner),
        physics.body_state(box_owner)
    );
    assert_eq!(restored.sphere_state(ball), physics.sphere_state(ball));
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);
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
    // Capture the current state after the continuation loop so the legacy and
    // tamper restores below are checked against the scene as it stands now.
    let wire = serde_json::to_value(physics.checkpoint(identify).unwrap()).unwrap();
    assert_eq!(wire["version"], 5);

    // Legacy v4 checkpoint: box/sphere angular state is required, capsule
    // angular records are rejected; restoring without capsule angular records
    // zeroes capsule angular velocity and reads orientation from the scene.
    let mut legacy_v4 = wire.clone();
    legacy_v4["version"] = 4.into();
    for part in legacy_v4["capsules"][0]["parts"].as_array_mut().unwrap() {
        let object = part.as_object_mut().unwrap();
        object.remove("angular_velocity");
        object.remove("orientation");
    }
    let expected_capsule_scene_rotation = normalized(scene.local(capsule).unwrap().rotation);
    let mut restored_v4 = Scene3dPhysics::build(&scene, 8).unwrap();
    restored_v4
        .restore(&serde_json::from_value(legacy_v4.clone()).unwrap(), resolve)
        .unwrap();
    let (omega, orientation) = restored_v4.angular_state(capsule).unwrap();
    assert_eq!(omega, [0.0; 3]);
    assert!(
        quat_angle_between(orientation, expected_capsule_scene_rotation) < 1e-5,
        "{orientation:?}"
    );
    restored_v4.validate_scene_positions(&scene).unwrap();

    // v4 with capsule angular fields is a layout mismatch.
    let mut bad_v4 = wire.clone();
    bad_v4["version"] = 4.into();
    assert!(
        restored_v4
            .restore(&serde_json::from_value(bad_v4).unwrap(), resolve)
            .is_err()
    );

    // v5 requires capsule angular records, and rejects tampered values atomically.
    let before = (
        restored_v4.angular_state(capsule),
        restored_v4.capsule_state(capsule),
    );
    let mut missing_capsule = wire.clone();
    for part in missing_capsule["capsules"][0]["parts"]
        .as_array_mut()
        .unwrap()
    {
        let object = part.as_object_mut().unwrap();
        object.remove("angular_velocity");
        object.remove("orientation");
    }
    assert!(
        restored_v4
            .restore(&serde_json::from_value(missing_capsule).unwrap(), resolve)
            .is_err()
    );
    for (key, index, value) in [
        ("angular_velocity", 0, serde_json::json!(f64::NAN.to_bits())),
        ("orientation", 0, serde_json::json!(2.0_f64.to_bits())),
        ("orientation", 3, serde_json::json!(0.0_f64.to_bits())),
    ] {
        let mut bad = wire.clone();
        bad["capsules"][0]["parts"][0][key][index] = value;
        assert!(
            restored_v4
                .restore(&serde_json::from_value(bad).unwrap(), resolve)
                .is_err(),
            "invalid capsule {key}"
        );
    }
    let mut future = wire.clone();
    future["version"] = 11.into();
    assert!(
        restored_v4
            .restore(&serde_json::from_value(future).unwrap(), resolve)
            .is_err()
    );
    assert_eq!(
        (
            restored_v4.angular_state(capsule),
            restored_v4.capsule_state(capsule)
        ),
        before
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn capsule_identity_reset_publishes_and_stays_v5() {
    // Authored tilted capsule reset to identity with zero angular velocity:
    // the reset orientation must be published, validate and remain on v5.
    let mut scene = SceneGraph::new(3);
    let _ground = floor(&mut scene);
    let capsule = capsule_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        Quat::from_rotation_x(0.8),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(physics.use_oriented_step());
    assert!(
        physics
            .set_orientation(capsule, [0.0, 0.0, 0.0, 1.0])
            .unwrap()
    );
    assert_eq!(
        physics.angular_state(capsule),
        Some(([0.0; 3], QUAT_IDENTITY))
    );
    physics
        .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
        .unwrap();
    assert!(
        scene
            .local(capsule)
            .unwrap()
            .rotation
            .angle_between(Quat::IDENTITY)
            .abs()
            < 1e-9,
        "stale scene rotation: {:?}",
        scene.local(capsule).unwrap().rotation
    );
    physics.validate_scene_positions(&scene).unwrap();
    let identify = |node: NodeId| (node == capsule).then(|| ObjectId("capsule".into()));
    let saved = physics.checkpoint(identify).unwrap();
    let wire = serde_json::to_value(&saved).unwrap();
    assert_eq!(wire["version"], 5, "identity reset must stay v5");
    assert!(wire["capsules"][0]["parts"][0].get("orientation").is_some());
    let saved: Scene3dPhysicsCheckpoint = serde_json::from_value(wire).unwrap();
    let mut restored = Scene3dPhysics::build(&scene, 4).unwrap();
    restored
        .restore(&saved, |id| (id.0 == "capsule").then_some(capsule))
        .unwrap();
    assert_eq!(
        restored.angular_state(capsule),
        Some(([0.0; 3], QUAT_IDENTITY))
    );
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);

    // The sticky capsule-oriented flag survives a topology rebind even though
    // the reset capsule is identity/zero at the rebind: without the carried
    // flag the checkpoint would fall back to the v4/v2 layout.
    let extra = scene
        .spawn(None, body_transform_3d([5.0, 0.0, 0.0]))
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
    assert_eq!(physics.static_sphere_count(), 1);
    let rebound = physics.checkpoint(identify).unwrap();
    assert_eq!(
        serde_json::to_value(&rebound).unwrap()["version"],
        5,
        "rebind must keep the sticky v5 capsule layout"
    );
    let mut restored_rebound = Scene3dPhysics::build(&scene, 4).unwrap();
    restored_rebound
        .restore(&rebound, |id| (id.0 == "capsule").then_some(capsule))
        .unwrap();
    assert_eq!(restored_rebound.checkpoint(identify).unwrap(), rebound);
    restored_rebound.validate_scene_positions(&scene).unwrap();

    // A capsule that was actually spinning is reset the same way.
    let mut scene = SceneGraph::new(1);
    let capsule = capsule_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        Quat::from_rotation_z(0.3),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let mut physics = Scene3dPhysics::build(&scene, 2).unwrap();
    assert!(physics.apply_torque(capsule, [0.0, 0.0, 5.0], 0.2).unwrap());
    for _ in 0..6 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    }
    assert!(
        scene
            .local(capsule)
            .unwrap()
            .rotation
            .angle_between(Quat::IDENTITY)
            .abs()
            > 0.2
    );
    assert!(
        physics
            .set_orientation(capsule, [0.0, 0.0, 0.0, 1.0])
            .unwrap()
    );
    assert!(physics.set_angular_velocity(capsule, [0.0; 3]).unwrap());
    physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    assert!(
        scene
            .local(capsule)
            .unwrap()
            .rotation
            .angle_between(Quat::IDENTITY)
            .abs()
            < 1e-9,
        "stale scene rotation after reset: {:?}",
        scene.local(capsule).unwrap().rotation
    );
    physics.validate_scene_positions(&scene).unwrap();
    let identify = |node: NodeId| (node == capsule).then(|| ObjectId("capsule".into()));
    let saved = physics.checkpoint(identify).unwrap();
    assert_eq!(serde_json::to_value(&saved).unwrap()["version"], 5);
    let mut restored = Scene3dPhysics::build(&scene, 2).unwrap();
    restored
        .restore(&saved, |id| (id.0 == "capsule").then_some(capsule))
        .unwrap();
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);
}

#[test]
#[allow(clippy::too_many_lines)]
fn sync_rebind_and_precise_translation_preserve_capsule_orientation() {
    let mut scene = SceneGraph::new(4);
    let _ground = floor(&mut scene);
    let first = capsule_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        Quat::from_rotation_z(0.2),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let second = capsule_at(
        &mut scene,
        [2.0, 2.0, 0.0],
        Quat::IDENTITY,
        0.3,
        0.5,
        1.0,
        0.6,
    );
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
    // Authored rotation is re-read by sync_from_scene while angular velocity
    // and the symmetry axis follow the new rotation.
    let mut local = scene.local(first).unwrap();
    local.rotation = Quat::from_rotation_x(0.45);
    scene.set_local(first, local).unwrap();
    physics.sync_from_scene(&scene).unwrap();
    let (omega, orientation) = physics.angular_state(first).unwrap();
    assert_eq!(omega, [0.0, 0.0, 2.0]);
    assert!(quat_angle_between(orientation, normalized(local.rotation)) < 1e-6);
    let axis = quat_rotate(orientation, [0.0, 1.0, 0.0]);
    assert!((axis[1] - 0.45_f64.cos()).abs() < 1e-6, "axis={axis:?}");

    // Rebind after a topology change carries capsule state and sticky v5 mode.
    let carried_second = physics.capsule_state(second).unwrap();
    let carried_axis = {
        let (_, orientation) = physics.angular_state(first).unwrap();
        quat_rotate(orientation, [0.0, 1.0, 0.0])
    };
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
    assert_eq!(physics.static_sphere_count(), 1);
    assert_eq!(physics.capsule_state(second).unwrap(), carried_second);
    let (_, carried_orientation) = physics.angular_state(first).unwrap();
    assert!(quat_angle_between(carried_orientation, normalized(local.rotation)) < 1e-6);
    assert_eq!(
        quat_rotate(carried_orientation, [0.0, 1.0, 0.0]),
        carried_axis
    );
    let identify = |node: NodeId| match node {
        n if n == first => Some(ObjectId("first".into())),
        n if n == second => Some(ObjectId("second".into())),
        _ => None,
    };
    let saved = physics.checkpoint(identify).unwrap();
    assert_eq!(
        serde_json::to_value(&saved).unwrap()["version"],
        5,
        "rebind must keep the v5 capsule layout"
    );
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored
        .restore(&saved, |id| match id.0.as_str() {
            "first" => Some(first),
            "second" => Some(second),
            _ => None,
        })
        .unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);
    restored.validate_scene_positions(&scene).unwrap();

    // Precise root translation survives capsule orientation publishing.
    let mut scene = SceneGraph::new(1);
    let capsule = capsule_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        Quat::from_rotation_x(0.2),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let center = glam::DVec3::new(100_000_000.125, 3.0, 8_000_000.75);
    scene.set_precise_translation(capsule, center).unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 2).unwrap();
    assert!(
        physics
            .set_angular_velocity(capsule, [0.0, 0.0, 2.0])
            .unwrap()
    );
    for _ in 0..5 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 4).unwrap();
    }
    assert_eq!(scene.local_translation_f64(capsule).unwrap(), center);
    assert_eq!(
        scene.local_translation_f64(capsule).unwrap().to_array(),
        physics.capsule_state(capsule).unwrap().0
    );
    assert!(scene.precise_translation_bits(capsule).unwrap().is_some());
    assert!(
        scene
            .local(capsule)
            .unwrap()
            .rotation
            .angle_between(Quat::from_rotation_x(0.2))
            .abs()
            > 0.05
    );
    physics.validate_scene_positions(&scene).unwrap();
}

#[test]
fn validate_scene_positions_detects_capsule_orientation_mismatch() {
    let mut scene = SceneGraph::new(2);
    let _ground = floor(&mut scene);
    let capsule = capsule_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        Quat::from_rotation_x(0.6),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(
        physics
            .set_angular_velocity(capsule, [2.0, 0.0, 0.0])
            .unwrap()
    );
    for _ in 0..3 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    physics.validate_scene_positions(&scene).unwrap();
    let saved = scene.local(capsule).unwrap();
    let mut moved = saved;
    moved.rotation = Quat::from_rotation_z(-0.7);
    scene.set_local(capsule, moved).unwrap();
    assert!(physics.validate_scene_positions(&scene).is_err());
    scene.set_local(capsule, saved).unwrap();
    physics.validate_scene_positions(&scene).unwrap();
}

#[test]
#[allow(clippy::too_many_lines)]
fn oriented_capsule_queries_cover_static_dynamic_and_vertical_targets() {
    use crate::RaycastTarget;

    let mut scene = SceneGraph::new(4);
    // Static capsule lying along X (local +Y rotated onto world +X).
    let static_capsule = static_capsule_at(
        &mut scene,
        [0.0, 0.0, 0.0],
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        0.3,
        0.5,
    );
    // Dynamic capsule lying along X at x = 5.
    let dynamic_capsule = capsule_at(
        &mut scene,
        [5.0, 0.0, 0.0],
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        0.3,
        0.5,
        1.0,
        0.5,
    );
    // A vertical identity capsule for the legacy vertical regression.
    let vertical = static_capsule_at(&mut scene, [0.0, 0.0, 10.0], Quat::IDENTITY, 0.3, 0.5);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(physics.use_oriented_step());

    // Ray down through the middle of the horizontal capsule hits its side at
    // y = radius; the axis X spans [-0.5, 0.5].
    let hit = physics
        .raycast([0.0, 5.0, 0.0], [0.0, -1.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.owner, Some(static_capsule));
    assert_eq!(hit.target, RaycastTarget::Static);
    assert!((hit.distance - 4.7).abs() < 1e-6, "hit={hit:?}");
    assert!((hit.normal[1] - 1.0).abs() < 1e-6);
    // A ray along the capsule axis from just before the dynamic capsule hits
    // the static rounded end cap at x = 0.8 (half segment 0.5 + radius 0.3).
    let hit = physics
        .raycast([4.0, 0.0, 0.0], [-1.0, 0.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.owner, Some(static_capsule));
    assert!((hit.distance - 3.2).abs() < 1e-6, "hit={hit:?}");
    assert!((hit.normal[0] - 1.0).abs() < 1e-6, "hit={hit:?}");
    // A ray offset by more than the radius misses the cylinder side.
    assert!(
        physics
            .raycast([0.0, 5.0, 0.5], [0.0, -1.0, 0.0], 100.0)
            .unwrap()
            .is_none()
    );
    // Dynamic tilted capsule is a ray target too.
    let hit = physics
        .raycast([5.0, 5.0, 0.0], [0.0, -1.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.target, RaycastTarget::Capsule(dynamic_capsule));
    assert!((hit.distance - 4.7).abs() < 1e-6, "hit={hit:?}");
    // Vertical identity capsule keeps the legacy vertical ray path.
    let hit = physics
        .raycast([0.0, 5.0, 10.0], [0.0, -1.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.owner, Some(vertical));
    assert!((hit.distance - 4.2).abs() < 1e-6, "hit={hit:?}");

    // Overlap box: the horizontal segment spans x in [-0.5, 0.5] with radius
    // 0.3, so a query at (0, 0.35, 0) half 0.05 touches and one at y = 0.45
    // half 0.05 is separated by 0.1.
    assert!(
        physics
            .overlap_box([0.0, 0.0, 0.0], [0.1; 3], 8)
            .unwrap()
            .iter()
            .any(|hit| hit.owner == Some(static_capsule))
    );
    assert!(
        physics
            .overlap_box([0.0, 0.35, 0.0], [0.05; 3], 8)
            .unwrap()
            .iter()
            .any(|hit| hit.owner == Some(static_capsule))
    );
    assert!(
        physics
            .overlap_box([0.0, 0.45, 0.0], [0.05; 3], 8)
            .unwrap()
            .iter()
            .all(|hit| hit.owner != Some(static_capsule))
    );
    // Overlap sphere: contact at segment distance 0.5 with radii 0.3 + 0.2.
    assert!(
        physics
            .overlap_sphere([0.0, 0.5, 0.0], 0.2, 8)
            .unwrap()
            .iter()
            .any(|hit| hit.owner == Some(static_capsule))
    );
    assert!(
        physics
            .overlap_sphere([0.0, 0.55, 0.0], 0.2, 8)
            .unwrap()
            .iter()
            .all(|hit| hit.owner != Some(static_capsule))
    );
    // Overlap vertical capsule query against the horizontal target capsule.
    assert!(
        physics
            .overlap_capsule([0.0, 0.7, 0.0], 0.0, 0.2, 8)
            .unwrap()
            .iter()
            .all(|hit| hit.owner != Some(static_capsule))
    );
    assert!(
        physics
            .overlap_capsule([0.0, 0.7, 0.0], 0.0, 0.45, 8)
            .unwrap()
            .iter()
            .any(|hit| hit.owner == Some(static_capsule))
    );
    assert!(
        physics
            .overlap_capsule([0.0, 0.55, 0.0], 0.3, 0.05, 8)
            .unwrap()
            .iter()
            .any(|hit| hit.owner == Some(static_capsule))
    );
    // A tilted target still answers the vertical-capsule query shape exactly:
    // a query segment above the tilted capsule's end cap misses where a
    // vertical target would be hit.
    assert!(
        physics
            .overlap_capsule([0.0, 1.2, 0.0], 0.2, 0.1, 8)
            .unwrap()
            .iter()
            .all(|hit| hit.owner != Some(static_capsule))
    );

    // Queries follow the accepted solver state after a tick.
    assert!(
        physics
            .set_linear_velocity(dynamic_capsule, [0.0, 0.0, 4.0])
            .unwrap()
    );
    physics.step(&mut scene, [0.0; 3], 0.5, 4).unwrap();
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
            .any(|hit| hit.owner == Some(dynamic_capsule))
    );
    let hit = physics
        .raycast([5.0, 5.0, 2.0], [0.0, -1.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.owner, Some(dynamic_capsule));
}

#[test]
fn capsule_scene_is_deterministic() {
    let run = || {
        let mut scene = SceneGraph::new(4);
        let _ground = floor(&mut scene);
        let capsule = capsule_at(
            &mut scene,
            [0.0, 1.8, 0.0],
            Quat::from_rotation_x(0.9),
            0.3,
            0.5,
            1.1,
            0.6,
        );
        let box_owner = box_at(
            &mut scene,
            [2.5, 1.5, 0.0],
            [1.0; 3],
            Quat::from_rotation_z(0.4),
            1.0,
            0.6,
        );
        let sphere = sphere_at(&mut scene, [-2.5, 1.4, 0.0], 0.4);
        let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
        assert!(physics.apply_torque(capsule, [0.0, 0.0, 1.5], 0.2).unwrap());
        for _ in 0..120 {
            physics
                .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 10)
                .unwrap();
        }
        let identify = |node: NodeId| match node {
            n if n == capsule => Some(ObjectId("capsule".into())),
            n if n == box_owner => Some(ObjectId("box".into())),
            n if n == sphere => Some(ObjectId("sphere".into())),
            _ => None,
        };
        physics.checkpoint(identify).unwrap()
    };
    assert_eq!(run(), run());
}

#[test]
fn tilted_capsule_in_unconvertible_mesh_mixed_scene_is_conservative() {
    // A degenerate (unconvertible) triangle mesh keeps the scene legacy-only: a
    // tilted capsule is represented by its conservative vertical bounding
    // capsule and angular commands are unavailable.
    let mut scene = SceneGraph::new(3);
    let _ground = floor(&mut scene);
    let mesh = scene
        .spawn(None, body_transform_3d([100.0, 0.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            mesh,
            crate::TriangleMesh3D {
                triangles: vec![[[-8.0, 0.0, -8.0], [0.0, 0.0, -8.0], [8.0, 0.0, -8.0]]],
            },
        )
        .unwrap();
    let capsule = capsule_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        Quat::from_rotation_z(1.0),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(!physics.use_oriented_step());
    assert!(physics.angular_state(capsule).is_none());
    assert!(!physics.apply_torque(capsule, [1.0, 0.0, 0.0], 0.1).unwrap());
    for _ in 0..180 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let (center, _, sleeping) = physics.capsule_state(capsule).unwrap();
    // Tilted capsule (rotation Z by 1.0): conservative vertical bounding capsule
    // has radius' = 0.3 + 0.5*sin(1) and half_height' = 0.5*cos(1).
    let rest = 0.5 * 1.0_f64.cos() + 0.3 + 0.5 * 1.0_f64.sin();
    assert!((center[1] - rest).abs() < 0.08, "capsule={center:?}");
    assert!(sleeping);
    assert_eq!(
        scene.local(capsule).unwrap().rotation,
        Quat::from_rotation_z(1.0)
    );
    physics.validate_scene_positions(&scene).unwrap();
    // Queries still use the true tilted capsule: the floor-level point where
    // the conservative vertical bound would reach is outside the real capsule.
    let hits = physics.overlap_sphere([0.0, 0.15, 0.0], 0.05, 8).unwrap();
    assert!(hits.iter().all(|hit| hit.owner != Some(capsule)));
}

#[test]
fn rotated_capsule_in_joint_scene_runs_oriented_joints_and_v8() {
    // A mesh-free joint scene with an authored rotated capsule enters oriented
    // joint mode: the capsule keeps its angular state, torque is accepted and
    // the distance spring holds it at its rest length while it spins; the
    // checkpoint uses the v8 joint layout.
    let mut scene = SceneGraph::new(3);
    let anchor = scene
        .spawn(None, body_transform_3d([0.0, 0.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            anchor,
            StaticBody3D {
                size: [0.5; 3],
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let capsule = capsule_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        Quat::from_rotation_z(1.0),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    scene
        .insert_component(
            capsule,
            crate::PhysicsJoint {
                target: ObjectId("anchor".into()),
                target_anchor: [0.0; 3],
                local_anchor: [0.0; 3],
                kind: crate::PhysicsJointKind::DistanceSpring {
                    rest_length: 2.0,
                    stiffness: 20.0,
                    damping: 2.0,
                },
            },
        )
        .unwrap();
    let mut physics =
        Scene3dPhysics::build_with_joints(&scene, 4, |id| (id.0 == "anchor").then_some(anchor))
            .unwrap();
    assert_eq!(physics.joint_count(), 1);
    assert!(
        physics.use_oriented_step(),
        "authored rotated capsule enters oriented joint mode"
    );
    assert!(physics.angular_state(capsule).is_some());
    assert!(physics.apply_torque(capsule, [1.0, 0.0, 0.0], 0.1).unwrap());
    for _ in 0..60 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    }
    let (center, _, _) = physics.capsule_state(capsule).unwrap();
    assert!(
        center[0].abs() < 0.2 && (center[1] - 2.0).abs() < 0.2,
        "capsule drifted from the spring equilibrium: {center:?}"
    );
    let (omega, _) = physics.angular_state(capsule).unwrap();
    assert!(
        omega.iter().any(|value| value.abs() > 0.05),
        "oriented joint path must integrate the applied torque: omega={omega:?}"
    );
    assert!(
        scene
            .local(capsule)
            .unwrap()
            .rotation
            .angle_between(Quat::from_rotation_z(1.0))
            .abs()
            > 0.01,
        "capsule orientation must be published"
    );
    physics.validate_scene_positions(&scene).unwrap();
    let identify = |node: NodeId| (node == capsule).then(|| ObjectId("capsule".into()));
    let saved = physics.checkpoint(identify).unwrap();
    assert_eq!(
        serde_json::to_value(&saved).unwrap()["version"],
        8,
        "a rotated capsule in an oriented joint scene uses the v8 layout"
    );
    let mut restored =
        Scene3dPhysics::build_with_joints(&scene, 4, |id| (id.0 == "anchor").then_some(anchor))
            .unwrap();
    restored
        .restore(&saved, |id| (id.0 == "capsule").then_some(capsule))
        .unwrap();
    assert!(restored.use_oriented_step());
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);
    restored.validate_scene_positions(&scene).unwrap();
}

#[test]
#[allow(clippy::too_many_lines)]
fn direct_capsule_axis_mutation_resyncs_publishes_and_checkpoints() {
    // A directly mutated capsule axis with a stale identity orientation is
    // honoured: the capsule enters oriented mode, resynchronises its
    // orientation from the axis, publishes it to the scene and keeps v5.
    let mut scene = SceneGraph::new(3);
    let _ground = floor(&mut scene);
    let capsule = capsule_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        Quat::IDENTITY,
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(!physics.use_oriented_step());
    physics.capsules[0].body.axis = [1.0, 0.0, 0.0];
    assert_eq!(physics.capsules[0].body.orientation, QUAT_IDENTITY);
    assert!(
        physics.use_oriented_step(),
        "a non-vertical capsule axis enters oriented mode"
    );
    for _ in 0..240 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    let (omega, orientation) = physics.angular_state(capsule).unwrap();
    assert!(omega.iter().all(|value| value.abs() < 1e-3), "{omega:?}");
    let axis = quat_rotate(orientation, [0.0, 1.0, 0.0]);
    assert!(
        (axis[0] - 1.0).abs() < 1e-6 && axis[1].abs() < 1e-6 && axis[2].abs() < 1e-6,
        "axis={axis:?}"
    );
    let (center, _, sleeping) = physics.capsule_state(capsule).unwrap();
    assert!((center[1] - 0.3).abs() < 0.08, "center={center:?}");
    assert!(sleeping);
    let local = scene.local(capsule).unwrap();
    assert!(quat_angle_between(orientation, normalized(local.rotation)) < 1e-5);
    assert!(
        local.rotation.angle_between(Quat::IDENTITY).abs() > 1.0,
        "the resynchronised ~90 degree rotation must be published: {:?}",
        local.rotation
    );
    physics.validate_scene_positions(&scene).unwrap();
    let identify = |node: NodeId| (node == capsule).then(|| ObjectId("capsule".into()));
    let saved = physics.checkpoint(identify).unwrap();
    let wire = serde_json::to_value(&saved).unwrap();
    assert_eq!(wire["version"], 5);
    assert!(wire["capsules"][0]["parts"][0].get("orientation").is_some());
    let saved: Scene3dPhysicsCheckpoint = serde_json::from_value(wire).unwrap();
    let mut restored = Scene3dPhysics::build(&scene, 4).unwrap();
    restored
        .restore(&saved, |id| (id.0 == "capsule").then_some(capsule))
        .unwrap();
    assert_eq!(
        restored.angular_state(capsule),
        physics.angular_state(capsule)
    );
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);
    let restored_axis = quat_rotate(restored.angular_state(capsule).unwrap().1, [0.0, 1.0, 0.0]);
    assert!((restored_axis[0] - 1.0).abs() < 1e-6);

    // Mutating only `orientation` (axis stays +Y) is overridden by the
    // authoritative axis: the capsule stays upright, the published rotation is
    // unchanged and the checkpoint falls back to the v4 layout.
    let mut scene = SceneGraph::new(2);
    let _ground = floor(&mut scene);
    let capsule = capsule_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        Quat::IDENTITY,
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let identify = |node: NodeId| (node == capsule).then(|| ObjectId("capsule".into()));
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    physics.capsules[0].body.orientation = normalized(Quat::from_rotation_x(1.0));
    assert!(physics.use_oriented_step());
    for _ in 0..240 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    let (_, orientation) = physics.angular_state(capsule).unwrap();
    assert_eq!(orientation, QUAT_IDENTITY);
    assert_eq!(scene.local(capsule).unwrap().rotation, Quat::IDENTITY);
    let (center, _, sleeping) = physics.capsule_state(capsule).unwrap();
    assert!((center[1] - 0.8).abs() < 0.06, "center={center:?}");
    assert!(sleeping);
    physics.validate_scene_positions(&scene).unwrap();
    let wire = serde_json::to_value(physics.checkpoint(identify).unwrap()).unwrap();
    assert_eq!(
        wire["version"], 4,
        "a resynchronised identity capsule keeps the v4 layout"
    );
    assert!(wire["capsules"][0]["parts"][0].get("orientation").is_none());
}
