//! Scene-level tests for oriented 3D rigid composites: rotated build/publish,
//! rigid-assembly contacts, angular API/inertia/COM, checkpoint v6, oriented
//! queries, CCD, mixed legacy fallback and editor-visible behaviour.
use super::*;
use physics::oriented_3d::{quat_angle_between, quat_normalize, quat_rotate};
use physics::oriented_composite_3d::{
    CompositeBodies3D, CompositePart, CompositeStatics3D, OrientedCompositeBody3D,
    step_oriented_composites_3d_ccd,
};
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

/// A degenerate (collinear) triangle mesh: the scene keeps the legacy mixed
/// path because the descriptors cannot form a valid bounded oriented mesh.
fn legacy_triangle_mesh(scene: &mut SceneGraph, center: [f32; 3]) -> NodeId {
    let owner = scene.spawn(None, body_transform_3d(center)).unwrap();
    scene
        .insert_component(
            owner,
            crate::TriangleMesh3D {
                triangles: vec![[[-5.0, 0.0, -5.0], [0.0, 0.0, -5.0], [5.0, 0.0, -5.0]]],
            },
        )
        .unwrap();
    owner
}

fn bar(
    scene: &mut SceneGraph,
    center: [f32; 3],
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
            crate::RigidComposite3D {
                parts: vec![
                    crate::CompositePart3D {
                        center: [-0.5, 0.0, 0.0],
                        size: [1.0; 3],
                        ..Default::default()
                    },
                    crate::CompositePart3D {
                        center: [0.5, 0.0, 0.0],
                        size: [1.0; 3],
                        ..Default::default()
                    },
                ],
                mass,
                restitution: 0.0,
                friction,
            },
        )
        .unwrap();
    owner
}

fn single_composite(
    scene: &mut SceneGraph,
    center: [f32; 3],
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
            crate::RigidComposite3D {
                parts: vec![crate::CompositePart3D {
                    center: [0.0; 3],
                    size: [1.0; 3],
                    ..Default::default()
                }],
                mass,
                restitution: 0.0,
                friction,
            },
        )
        .unwrap();
    owner
}

/// Asymmetric two-part composite: parts at local x = 0 and x = 2, each 1 m,
/// so the centre of mass is at local x = 1 (offset from the root origin).
fn asymmetric_composite(
    scene: &mut SceneGraph,
    center: [f32; 3],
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
            crate::RigidComposite3D {
                parts: vec![
                    crate::CompositePart3D {
                        center: [0.0, 0.0, 0.0],
                        size: [1.0; 3],
                        ..Default::default()
                    },
                    crate::CompositePart3D {
                        center: [2.0, 0.0, 0.0],
                        size: [1.0; 3],
                        ..Default::default()
                    },
                ],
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

fn sphere_at(scene: &mut SceneGraph, center: [f32; 3], radius: f32, mass: f32) -> NodeId {
    let owner = scene.spawn(None, body_transform_3d(center)).unwrap();
    scene
        .insert_component(
            owner,
            RigidSphere3D {
                radius,
                mass,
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

fn static_composite(
    scene: &mut SceneGraph,
    center: [f32; 3],
    rotation: Quat,
    parts: Vec<([f32; 3], [f32; 3])>,
) -> NodeId {
    let mut local = body_transform_3d(center);
    local.rotation = rotation;
    let owner = scene.spawn(None, local).unwrap();
    scene
        .insert_component(
            owner,
            crate::CompositeCollider3D {
                parts: parts
                    .into_iter()
                    .map(|(center, size)| crate::CompositePart3D {
                        center,
                        size,
                        ..Default::default()
                    })
                    .collect(),
            },
        )
        .unwrap();
    owner
}

fn static_box_at(
    scene: &mut SceneGraph,
    center: [f32; 3],
    size: [f32; 3],
    rotation: Quat,
) -> NodeId {
    let mut local = body_transform_3d(center);
    local.rotation = rotation;
    let owner = scene.spawn(None, local).unwrap();
    scene
        .insert_component(
            owner,
            StaticBody3D {
                size,
                restitution: 0.0,
                friction: 0.0,
            },
        )
        .unwrap();
    owner
}

fn normalized(rotation: Quat) -> [f64; 4] {
    quat_normalize(rotation.to_array().map(f64::from)).unwrap()
}

fn assert_close(actual: [f64; 3], expected: [f64; 3], tolerance: f64, what: &str) {
    for axis in 0..3 {
        assert!(
            (actual[axis] - expected[axis]).abs() <= tolerance,
            "{what}[{axis}]: actual={actual:?} expected={expected:?}"
        );
    }
}

fn oracle_body(
    parts: &[([f64; 3], [f64; 3], f64, f64, f64)],
    center: [f64; 3],
    orientation: [f64; 4],
) -> OrientedCompositeBody3D {
    let shape_parts = parts
        .iter()
        .map(|&(offset, half, mass, restitution, friction)| {
            CompositePart::box_at(offset, half, mass, restitution, friction).unwrap()
        })
        .collect();
    OrientedCompositeBody3D::from_parts(shape_parts, center, orientation).unwrap()
}

#[test]
fn rotated_composite_falls_flattens_publishes_and_rebuilds() {
    let mut scene = SceneGraph::new(2);
    let ground = floor(&mut scene);
    let rotation = Quat::from_rotation_x(0.5);
    let composite = bar(&mut scene, [0.0, 2.0, 0.0], rotation, 2.0, 0.6);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(physics.use_oriented_step());
    let (omega, orientation) = physics.angular_state(composite).unwrap();
    assert_eq!(omega, [0.0; 3]);
    assert!(quat_angle_between(orientation, normalized(rotation)) < 1e-6);
    let (center, velocity, sleeping) = physics.composite_state(composite).unwrap();
    assert_eq!(center, [0.0, 2.0, 0.0]);
    assert_eq!(velocity, [0.0; 3]);
    assert!(!sleeping);
    let group = &physics.groups[0];
    assert_eq!(group.body_indices.len(), 2);
    for (slot, &index) in group.body_indices.iter().enumerate() {
        let offset = group.offsets[slot];
        let rotated = quat_rotate(orientation, offset);
        assert_close(
            physics.bodies[index].body.center,
            std::array::from_fn(|axis| center[axis] + rotated[axis]),
            1e-12,
            "initial part",
        );
        assert_eq!(physics.bodies[index].body.orientation, orientation);
    }
    for _ in 0..420 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    let (center, velocity, sleeping) = physics.composite_state(composite).unwrap();
    assert!((center[1] - 0.5).abs() < 0.05, "settled centre={center:?}");
    // Tipping about X may slide along Z through contact friction; the bar's
    // long axis (X) stays fixed.
    assert!(center[0].abs() < 0.05, "{center:?}");
    assert!(center[2].abs() < 1.0, "{center:?}");
    assert!(
        velocity.iter().all(|value| value.abs() < 0.05),
        "settled velocity={velocity:?}"
    );
    assert!(sleeping, "a flat resting composite should sleep");
    let (omega, orientation) = physics.angular_state(composite).unwrap();
    assert!(omega.iter().all(|value| value.abs() < 1e-3), "{omega:?}");
    assert!(
        quat_angle_between(orientation, [0.0, 0.0, 0.0, 1.0]) < 0.08,
        "the tilted bar should settle flat: {orientation:?}"
    );
    let local = scene.local(composite).unwrap();
    assert_eq!(scene.local(ground).unwrap().rotation, Quat::IDENTITY);
    assert!(
        local.rotation.angle_between(rotation).abs() > 0.2,
        "published rotation {:?} should differ from authored {:?}",
        local.rotation,
        rotation
    );
    physics.validate_scene_positions(&scene).unwrap();

    // A rebuilt solver reads the published composite orientation as its root
    // orientation and keeps the parts consistent with `root + R * offset`.
    let rebuilt = Scene3dPhysics::build(&scene, 8).unwrap();
    let (_, rebuilt_orientation) = rebuilt.angular_state(composite).unwrap();
    assert!(quat_angle_between(rebuilt_orientation, normalized(local.rotation)) < 1e-4);
    assert_eq!(
        rebuilt.composite_state(composite).unwrap().0,
        scene.local_translation_f64(composite).unwrap().to_array()
    );
    rebuilt.validate_scene_positions(&scene).unwrap();
}

#[test]
fn identity_composite_keeps_legacy_path_until_an_angular_command() {
    let mut scene = SceneGraph::new(2);
    let _ground = floor(&mut scene);
    let composite = bar(&mut scene, [0.0, 2.0, 0.0], Quat::IDENTITY, 2.0, 0.6);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(!physics.use_oriented_step());
    assert_eq!(
        physics.angular_state(composite),
        Some(([0.0; 3], [0.0, 0.0, 0.0, 1.0]))
    );
    for _ in 0..180 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let (center, velocity, sleeping) = physics.composite_state(composite).unwrap();
    assert!((center[1] - 0.5).abs() < 0.05, "{center:?}");
    assert!(velocity[1].abs() < 0.1);
    assert!(sleeping);
    physics.validate_scene_positions(&scene).unwrap();
    let identify = |node: NodeId| (node == composite).then(|| ObjectId("bar".into()));
    let legacy = physics.checkpoint(identify).unwrap();
    assert_eq!(serde_json::to_value(&legacy).unwrap()["version"], 2);

    // A composite angular command enters sticky oriented-composite mode: the
    // next tick uses the composite solver and the checkpoint moves to v6.
    assert!(
        physics
            .set_orientation(
                composite,
                Quat::from_rotation_z(0.2).to_array().map(f64::from)
            )
            .unwrap()
    );
    assert!(physics.use_oriented_step());
    physics
        .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
        .unwrap();
    let (_, orientation) = physics.angular_state(composite).unwrap();
    assert!(
        quat_angle_between(orientation, [0.0, 0.0, 0.0, 1.0]) > 0.05,
        "the orientation command should still tilt the composite: {orientation:?}"
    );
    assert!(
        scene
            .local(composite)
            .unwrap()
            .rotation
            .angle_between(Quat::IDENTITY)
            .abs()
            > 1e-4
    );
    physics.validate_scene_positions(&scene).unwrap();
    let saved = physics.checkpoint(identify).unwrap();
    assert_eq!(serde_json::to_value(&saved).unwrap()["version"], 6);
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored
        .restore(&saved, |id| (id.0 == "bar").then_some(composite))
        .unwrap();
    assert_eq!(
        restored.angular_state(composite),
        physics.angular_state(composite)
    );
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);
}

#[test]
#[allow(clippy::too_many_lines)]
fn composite_angular_commands_match_core_inertia_and_impulse_at_point() {
    let mut scene = SceneGraph::new(1);
    let rotation = Quat::from_rotation_z(0.4);
    let initial_composite = asymmetric_composite(&mut scene, [0.0, 3.0, 0.0], rotation, 2.0, 0.5);
    let mut physics = Scene3dPhysics::build(&scene, 2).unwrap();
    let root = [0.0, 3.0, 0.0];
    let parts = [
        ([0.0, 0.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5),
        ([2.0, 0.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5),
    ];
    let mut expected = oracle_body(&parts, root, normalized(rotation));
    assert_eq!(
        physics.angular_state(initial_composite),
        Some((expected.angular_velocity, expected.orientation))
    );
    assert_eq!(physics.composite_state(initial_composite).unwrap().0, root);

    // Torque uses the full world inverse inertia about the offset centre of
    // mass (off-diagonal terms included for a rotated asymmetric composite).
    let torque = [0.5, -1.0, 2.0];
    let dt = 0.1;
    expected.apply_torque(torque, dt).unwrap();
    assert!(physics.apply_torque(initial_composite, torque, dt).unwrap());
    let (omega, orientation) = physics.angular_state(initial_composite).unwrap();
    assert_eq!(omega, expected.angular_velocity);
    assert_eq!(orientation, expected.orientation);
    assert!(
        omega.iter().any(|value| value.abs() > 0.01),
        "torque should spin the composite: {omega:?}"
    );

    // Angular impulse about the centre of mass.
    let impulse = [-0.3, 0.8, 0.2];
    expected.apply_angular_impulse(impulse).unwrap();
    assert!(
        physics
            .apply_angular_impulse(initial_composite, impulse)
            .unwrap()
    );
    assert_eq!(
        physics.angular_state(initial_composite).unwrap().0,
        expected.angular_velocity
    );

    // Angular velocity command.
    expected.set_angular_velocity([0.2, -0.4, 1.1]).unwrap();
    assert!(
        physics
            .set_angular_velocity(initial_composite, [0.2, -0.4, 1.1])
            .unwrap()
    );
    assert_eq!(
        physics.angular_state(initial_composite).unwrap().0,
        expected.angular_velocity
    );

    // Off-centre impulse at the root origin: the arm is measured from the
    // world centre of mass, not from the root origin.
    let com_world = expected.center_of_mass_world();
    expected
        .apply_impulse_at_point([2.0, -1.0, 0.5], root)
        .unwrap();
    assert!(
        physics
            .apply_impulse_at_point(initial_composite, [2.0, -1.0, 0.5], root)
            .unwrap()
    );
    assert_eq!(
        physics.composite_state(initial_composite).unwrap().1,
        expected.velocity
    );
    assert_eq!(
        physics.angular_state(initial_composite).unwrap().0,
        expected.angular_velocity
    );

    // An impulse through the centre of mass produces linear motion only.
    expected.set_velocity([0.0; 3]).unwrap();
    expected.set_angular_velocity([0.0; 3]).unwrap();
    assert!(
        physics
            .set_linear_velocity(initial_composite, [0.0; 3])
            .unwrap()
    );
    assert!(
        physics
            .set_angular_velocity(initial_composite, [0.0; 3])
            .unwrap()
    );
    expected
        .apply_impulse_at_point([1.0, 1.0, 1.0], com_world)
        .unwrap();
    assert!(
        physics
            .apply_impulse_at_point(initial_composite, [1.0, 1.0, 1.0], com_world)
            .unwrap()
    );
    let (omega, _) = physics.angular_state(initial_composite).unwrap();
    assert!(
        omega.iter().all(|value| value.abs() < 1e-12),
        "a centre-of-mass impulse must not spin the composite: {omega:?}"
    );
    assert_eq!(
        physics.composite_state(initial_composite).unwrap().1,
        expected.velocity
    );

    // An orientation command rotates the part offsets around the fixed root
    // origin and publishes on the next tick.
    let new_orientation = normalized(Quat::from_rotation_y(0.7));
    expected.set_orientation(new_orientation).unwrap();
    assert!(
        physics
            .set_orientation(initial_composite, new_orientation)
            .unwrap()
    );
    let (omega, orientation) = physics.angular_state(initial_composite).unwrap();
    assert_eq!(omega, [0.0; 3]);
    assert_eq!(orientation, expected.orientation);
    let (center, _, _) = physics.composite_state(initial_composite).unwrap();
    assert_eq!(center, root);
    let group = &physics.groups[0];
    for (slot, &index) in group.body_indices.iter().enumerate() {
        let offset = quat_rotate(new_orientation, group.offsets[slot]);
        assert_close(
            physics.bodies[index].body.center,
            std::array::from_fn(|axis| root[axis] + offset[axis]),
            1e-12,
            "rotated part",
        );
        assert_eq!(physics.bodies[index].body.orientation, new_orientation);
    }
    // Wake/step publishes the orientation; root origin stays fixed in free fall
    // without gravity or velocity for this tick.
    expected.set_velocity([0.0; 3]).unwrap();
    assert!(
        physics
            .set_linear_velocity(initial_composite, [0.0; 3])
            .unwrap()
    );
    assert!(physics.set_sleeping(initial_composite, true));
    assert!(physics.is_sleeping(initial_composite).unwrap());
    assert!(
        physics
            .apply_angular_impulse(initial_composite, [0.0, 0.0, 0.0])
            .unwrap()
    );
    assert!(!physics.is_sleeping(initial_composite).unwrap());
    physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    assert_eq!(
        scene
            .local_translation_f64(initial_composite)
            .unwrap()
            .to_array(),
        root
    );
    assert!(
        scene
            .local(initial_composite)
            .unwrap()
            .rotation
            .angle_between(Quat::from_rotation_y(0.7))
            .abs()
            < 1e-5
    );
    physics.validate_scene_positions(&scene).unwrap();

    // Input errors leave the composite state unchanged.
    let before = (
        physics.angular_state(initial_composite),
        physics.composite_state(initial_composite),
    );
    for result in [
        physics.apply_torque(initial_composite, [f64::NAN, 0.0, 0.0], 0.1),
        physics.apply_torque(initial_composite, [1.0, 0.0, 0.0], 0.0),
        physics.apply_torque(initial_composite, [1.0, 0.0, 0.0], -0.1),
        physics.apply_angular_impulse(initial_composite, [0.0, f64::INFINITY, 0.0]),
        physics.set_angular_velocity(initial_composite, [f64::NAN, 0.0, 0.0]),
        physics.set_orientation(initial_composite, [0.0, 0.0, 0.0, 0.0]),
        physics.apply_impulse_at_point(initial_composite, [f64::NAN, 0.0, 0.0], [0.0; 3]),
        physics.apply_impulse_at_point(initial_composite, [1.0, 0.0, 0.0], [f64::NAN, 0.0, 0.0]),
    ] {
        assert!(result.is_err());
    }
    assert_eq!(
        (
            physics.angular_state(initial_composite),
            physics.composite_state(initial_composite)
        ),
        before
    );
}

#[test]
fn composite_commands_edit_mass_material_translation_and_velocity() {
    let mut scene = SceneGraph::new(1);
    let rotation = Quat::from_rotation_z(0.4);
    let composite = asymmetric_composite(&mut scene, [0.0, 3.0, 0.0], rotation, 2.0, 0.5);
    let mut physics = Scene3dPhysics::build(&scene, 2).unwrap();
    let root = [0.0, 3.0, 0.0];
    let orientation = normalized(rotation);

    // Mass edit: total 4 kg means 2 kg per part, which halves the angular
    // acceleration for the same torque.
    assert!(physics.set_mass(composite, 4.0).unwrap());
    assert_eq!(physics.bodies[0].body.mass, 2.0);
    assert_eq!(physics.bodies[1].body.mass, 2.0);
    let torque = [0.0, 0.0, 4.0];
    let dt = 0.1;
    let mut heavy = oracle_body(
        &[
            ([0.0, 0.0, 0.0], [0.5; 3], 2.0, 0.0, 0.2),
            ([2.0, 0.0, 0.0], [0.5; 3], 2.0, 0.0, 0.2),
        ],
        root,
        orientation,
    );
    heavy.apply_torque(torque, dt).unwrap();
    assert!(physics.apply_torque(composite, torque, dt).unwrap());
    assert_eq!(
        physics.angular_state(composite).unwrap().0,
        heavy.angular_velocity
    );

    // Material edit applies to every part and is visible on the stored parts.
    assert!(physics.set_material(composite, 0.2, 0.3).unwrap());
    for index in [0, 1] {
        assert_eq!(physics.bodies[index].body.friction, 0.2);
        assert_eq!(physics.bodies[index].body.restitution, 0.3);
    }

    // A linear impulse changes the centre-of-mass velocity by J / total mass
    // and wakes the composite.
    assert!(physics.set_sleeping(composite, true));
    assert!(physics.apply_impulse(composite, [4.0, 0.0, 0.0]).unwrap());
    assert!(!physics.is_sleeping(composite).unwrap());
    assert_eq!(
        physics.composite_state(composite).unwrap().1,
        [1.0, 0.0, 0.0]
    );
    assert!(physics.set_linear_velocity(composite, [0.0; 3]).unwrap());

    // Translation moves the root origin; part centres follow the rotated
    // offsets and the assembly wakes.
    assert!(physics.set_translation(composite, [5.0, 4.0, 3.0]).unwrap());
    assert_eq!(
        physics.composite_state(composite).unwrap().0,
        [5.0, 4.0, 3.0]
    );
    let group = &physics.groups[0];
    for (slot, &index) in group.body_indices.iter().enumerate() {
        let offset = quat_rotate(orientation, group.offsets[slot]);
        assert_close(
            physics.bodies[index].body.center,
            std::array::from_fn(|axis| [5.0, 4.0, 3.0][axis] + offset[axis]),
            1e-12,
            "translated part",
        );
        assert!(!physics.bodies[index].body.sleeping);
    }
    assert_eq!(
        physics.composite_state(composite).unwrap().0,
        [5.0, 4.0, 3.0]
    );

    // Validation errors do not change state.
    let before = (
        physics.composite_state(composite),
        physics.angular_state(composite),
    );
    for result in [
        physics.set_mass(composite, 0.0),
        physics.set_mass(composite, f64::NAN),
        physics.set_material(composite, -0.1, 0.0),
        physics.set_material(composite, 0.1, 2.0),
        physics.set_translation(composite, [f64::NAN, 0.0, 0.0]),
        physics.set_linear_velocity(composite, [f64::INFINITY, 0.0, 0.0]),
    ] {
        assert!(result.is_err());
    }
    assert_eq!(
        (
            physics.composite_state(composite),
            physics.angular_state(composite)
        ),
        before
    );
}

#[test]
fn asymmetric_composite_com_orbits_and_matches_the_core_step() {
    let mut scene = SceneGraph::new(1);
    let rotation = Quat::from_rotation_z(0.4);
    let composite = asymmetric_composite(&mut scene, [0.0, 3.0, 0.0], rotation, 2.0, 0.5);
    let mut physics = Scene3dPhysics::build(&scene, 2).unwrap();
    let parts = [
        ([0.0, 0.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5),
        ([2.0, 0.0, 0.0], [0.5; 3], 1.0, 0.0, 0.5),
    ];
    let mut oracle = oracle_body(&parts, [0.0, 3.0, 0.0], normalized(rotation));
    let initial_com = oracle.center_of_mass_world();
    assert_ne!(initial_com[0], 0.0, "asymmetric COM should be offset");
    oracle.set_angular_velocity([0.0, 0.0, 2.0]).unwrap();
    assert!(
        physics
            .set_angular_velocity(composite, [0.0, 0.0, 2.0])
            .unwrap()
    );
    let mut oracle_composites = [oracle];
    for _ in 0..30 {
        let mut oracle_bodies = CompositeBodies3D {
            composites: &mut oracle_composites,
            obbs: &mut [],
            capsules: &mut [],
            spheres: &mut [],
        };
        let statics = CompositeStatics3D::default();
        step_oriented_composites_3d_ccd(&mut oracle_bodies, &statics, [0.0; 3], 1.0 / 60.0, 8)
            .unwrap();
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    }
    let expected = oracle_composites[0].clone();
    let (center, velocity, _) = physics.composite_state(composite).unwrap();
    let (omega, orientation) = physics.angular_state(composite).unwrap();
    assert_close(center, expected.center, 1e-12, "root center");
    assert_close(velocity, expected.velocity, 1e-12, "velocity");
    assert_close(omega, expected.angular_velocity, 1e-12, "omega");
    assert!(
        quat_angle_between(orientation, expected.orientation) < 1e-12,
        "{orientation:?} vs {:?}",
        expected.orientation
    );
    // The root origin orbits the fixed centre of mass as the assembly spins.
    let com = expected.center_of_mass_world();
    assert_close(com, initial_com, 1e-9, "world COM");
    assert!(
        (center[0] - 0.0).abs() > 0.3 || (center[1] - 3.0).abs() > 0.3,
        "root should orbit the centre of mass: {center:?}"
    );
    let group = &physics.groups[0];
    for (slot, &index) in group.body_indices.iter().enumerate() {
        let offset = quat_rotate(orientation, group.offsets[slot]);
        assert_close(
            physics.bodies[index].body.center,
            std::array::from_fn(|axis| center[axis] + offset[axis]),
            1e-9,
            "orbiting part",
        );
    }
    physics.validate_scene_positions(&scene).unwrap();
}

#[test]
#[allow(clippy::too_many_lines)]
fn composite_supports_box_capsule_sphere_and_composite_stacks() {
    let mut scene = SceneGraph::new(8);
    let _ground = floor(&mut scene);
    // A two-part bar on the floor supports a box and a sphere at symmetric
    // positions.
    let bar0 = bar(&mut scene, [0.0, 0.5, 0.0], Quat::IDENTITY, 2.0, 0.7);
    let box_owner = box_at(
        &mut scene,
        [-0.55, 1.55, 0.0],
        [0.8; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    let ball = sphere_at(&mut scene, [0.55, 1.45, 0.0], 0.3, 1.0);
    // A bar supports a horizontal capsule lying along X.
    let bar1 = bar(&mut scene, [5.0, 0.5, 0.0], Quat::IDENTITY, 2.0, 0.7);
    let capsule = capsule_at(
        &mut scene,
        [5.0, 1.35, 0.0],
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    // Two bars stacked as one rigid assembly on another.
    let bar2 = bar(&mut scene, [10.0, 0.5, 0.0], Quat::IDENTITY, 2.0, 0.7);
    let bar3 = bar(&mut scene, [10.0, 1.55, 0.0], Quat::IDENTITY, 2.0, 0.7);
    let mut physics = Scene3dPhysics::build(&scene, 16).unwrap();
    assert!(physics.use_oriented_step());
    assert_eq!(physics.groups.len(), 4);
    for _ in 0..480 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    let state = |owner| physics.composite_state(owner).unwrap();
    let (bar0_center, _, bar0_sleeping) = state(bar0);
    assert!((bar0_center[1] - 0.5).abs() < 0.08, "bar0={bar0_center:?}");
    assert!(bar0_sleeping);
    let (box_center, _, box_sleeping) = physics.body_state(box_owner).unwrap();
    assert!((box_center[1] - 1.4).abs() < 0.1, "box={box_center:?}");
    assert!(box_sleeping);
    let (ball_center, _, ball_sleeping) = physics.sphere_state(ball).unwrap();
    assert!((ball_center[1] - 1.3).abs() < 0.1, "ball={ball_center:?}");
    assert!(ball_sleeping);
    let (bar1_center, _, bar1_sleeping) = state(bar1);
    assert!((bar1_center[1] - 0.5).abs() < 0.08, "bar1={bar1_center:?}");
    assert!(bar1_sleeping);
    let (capsule_center, _, capsule_sleeping) = physics.capsule_state(capsule).unwrap();
    assert!(
        (capsule_center[1] - 1.3).abs() < 0.1,
        "capsule={capsule_center:?}"
    );
    assert!(capsule_sleeping);
    let (bar2_center, _, bar2_sleeping) = state(bar2);
    let (bar3_center, _, bar3_sleeping) = state(bar3);
    assert!((bar2_center[1] - 0.5).abs() < 0.08, "bar2={bar2_center:?}");
    assert!((bar3_center[1] - 1.5).abs() < 0.1, "bar3={bar3_center:?}");
    assert!(bar2_sleeping && bar3_sleeping);
    physics.validate_scene_positions(&scene).unwrap();
}

#[test]
#[allow(clippy::too_many_lines)]
fn composite_transfers_momentum_to_box_capsule_sphere_and_composite() {
    // Head-on zero-gravity collisions: a 2 kg bar moving at +2 m/s carries
    // momentum 4 kg m/s; the target has mass 1 kg (or 2 kg for the composite).
    // Restitution and friction are zero, so linear momentum is conserved and
    // the bodies remain separated after the impact.
    let run = |target: &str| -> (f64, f64, f64, f64, f64, f64) {
        let mut scene = SceneGraph::new(2);
        let start_x = if target == "capsule" || target == "sphere" {
            -2.5
        } else {
            -2.0
        };
        let frame = bar(&mut scene, [start_x, 0.0, 0.0], Quat::IDENTITY, 2.0, 0.0);
        let other = match target {
            "box" => box_at(
                &mut scene,
                [0.0, 0.0, 0.0],
                [1.0; 3],
                Quat::IDENTITY,
                1.0,
                0.0,
            ),
            "capsule" => capsule_at(
                &mut scene,
                [0.0, 0.0, 0.0],
                Quat::IDENTITY,
                0.3,
                0.5,
                1.0,
                0.0,
            ),
            "sphere" => sphere_at(&mut scene, [0.0, 0.0, 0.0], 0.5, 1.0),
            _ => bar(&mut scene, [0.0, 0.0, 0.0], Quat::IDENTITY, 2.0, 0.0),
        };
        let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
        // Explicit composite angular command enters sticky oriented-composite
        // mode; the scene is oriented-capable, so the composite solver owns the
        // tick from the start.
        assert!(physics.set_angular_velocity(frame, [0.0; 3]).unwrap());
        assert!(physics.use_oriented_step());
        assert!(physics.set_linear_velocity(frame, [2.0, 0.0, 0.0]).unwrap());
        for _ in 0..60 {
            physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
        }
        let (frame_center, frame_velocity, _) = physics.composite_state(frame).unwrap();
        let (other_center, other_velocity) = match target {
            "box" => {
                let (c, v, _) = physics.body_state(other).unwrap();
                (c, v)
            }
            "capsule" => {
                let (c, v, _) = physics.capsule_state(other).unwrap();
                (c, v)
            }
            "sphere" => {
                let (c, v, _) = physics.sphere_state(other).unwrap();
                (c, v)
            }
            _ => {
                let (c, v, _) = physics.composite_state(other).unwrap();
                (c, v)
            }
        };
        physics.validate_scene_positions(&scene).unwrap();
        (
            frame_center[0],
            frame_velocity[0],
            other_center[0],
            other_velocity[0],
            frame_velocity[1],
            other_velocity[1],
        )
    };
    for (target, momentum, separation) in [
        ("box", 4.0, 1.49),
        ("capsule", 4.0, 1.29),
        ("sphere", 4.0, 1.49),
        ("composite", 4.0, 1.99),
    ] {
        let (frame_x, frame_v, other_x, other_v, frame_y, other_y) = run(target);
        let target_mass = if target == "composite" { 2.0 } else { 1.0 };
        assert!(
            other_v > 0.5,
            "{target}: target should be pushed: v={other_v}"
        );
        assert!(
            frame_v < 1.8,
            "{target}: source should slow down: v={frame_v}"
        );
        assert!(
            (2.0 * frame_v + target_mass * other_v - momentum).abs() < 1e-5,
            "{target}: momentum {} != {momentum}",
            2.0 * frame_v + target_mass * other_v
        );
        assert!(
            other_x - frame_x >= separation,
            "{target}: bodies overlap after impact: frame={frame_x} target={other_x}"
        );
        assert!(
            frame_y.abs() < 1e-6 && other_y.abs() < 1e-6,
            "{target}: head-on impact should stay on the X axis"
        );
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn fast_composite_and_fast_bodies_do_not_tunnel() {
    // Fast composite bar against a thin rotated wall.
    let mut scene = SceneGraph::new(2);
    let _wall = static_box_at(
        &mut scene,
        [0.0, 0.0, 0.0],
        [0.4, 8.0, 8.0],
        Quat::from_rotation_y(0.3),
    );
    let frame = bar(&mut scene, [-2.5, 0.0, 0.0], Quat::IDENTITY, 2.0, 0.0);
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(physics.use_oriented_step());
    assert!(
        physics
            .set_linear_velocity(frame, [300.0, 0.0, 0.0])
            .unwrap()
    );
    assert!(
        physics
            .set_angular_velocity(frame, [0.0, 80.0, 0.0])
            .unwrap()
    );
    physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    let (center, _, _) = physics.composite_state(frame).unwrap();
    assert!(
        center[0] < -0.7 && center[0] > -3.0,
        "composite tunneled or stopped too early: {center:?}"
    );

    // Fast box against a rotated static composite wall.
    let mut scene = SceneGraph::new(2);
    let _static_composite = static_composite(
        &mut scene,
        [0.0, 0.0, 0.0],
        Quat::from_rotation_y(0.3),
        vec![([0.0; 3], [0.4, 8.0, 8.0])],
    );
    let box_owner = box_at(
        &mut scene,
        [-3.0, 0.0, 0.0],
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
        center[0] < -0.5 && center[0] > -3.5,
        "box tunneled through static composite: {center:?}"
    );

    // Fast capsule against a rotated static composite wall.
    let mut scene = SceneGraph::new(2);
    let _static_composite = static_composite(
        &mut scene,
        [0.0, 0.0, 0.0],
        Quat::from_rotation_y(0.3),
        vec![([0.0; 3], [0.4, 8.0, 8.0])],
    );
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
        center[0] < -0.5 && center[0] > -3.5,
        "capsule tunneled through static composite: {center:?}"
    );

    // Fast sphere against a rotated static composite wall.
    let mut scene = SceneGraph::new(2);
    let _static_composite = static_composite(
        &mut scene,
        [0.0, 0.0, 0.0],
        Quat::from_rotation_y(0.3),
        vec![([0.0; 3], [0.4, 8.0, 8.0])],
    );
    let ball = sphere_at(&mut scene, [-3.0, 0.0, 0.0], 0.5, 1.0);
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(
        physics
            .set_linear_velocity(ball, [300.0, 0.0, 0.0])
            .unwrap()
    );
    physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    let (center, _, _) = physics.sphere_state(ball).unwrap();
    assert!(
        center[0] < -0.5 && center[0] > -3.5,
        "sphere tunneled through static composite: {center:?}"
    );

    // Fast composite bar against a static capsule.
    let mut scene = SceneGraph::new(2);
    let _static_capsule = static_capsule_at(&mut scene, [0.0, 0.0, 0.0], Quat::IDENTITY, 0.5, 1.0);
    let frame = bar(&mut scene, [-4.0, 0.0, 0.0], Quat::IDENTITY, 2.0, 0.0);
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(
        physics
            .set_linear_velocity(frame, [300.0, 0.0, 0.0])
            .unwrap()
    );
    physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    let (center, _, _) = physics.composite_state(frame).unwrap();
    assert!(
        center[0] < -0.8 && center[0] > -4.0,
        "composite tunneled through static capsule: {center:?}"
    );
}

fn wire_record<'a>(
    wire: &'a serde_json::Value,
    family: &str,
    owner: &str,
) -> &'a serde_json::Value {
    wire[family]
        .as_array()
        .unwrap()
        .iter()
        .find(|record| record["owner"] == owner)
        .unwrap_or_else(|| panic!("missing {family} record for {owner}"))
}

fn wire_record_mut<'a>(
    wire: &'a mut serde_json::Value,
    family: &str,
    owner: &str,
) -> &'a mut serde_json::Value {
    wire[family]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|record| record["owner"] == owner)
        .unwrap_or_else(|| panic!("missing {family} record for {owner}"))
}

#[test]
#[allow(clippy::too_many_lines)]
fn composite_checkpoint_v6_roundtrip_legacy_tamper_and_continuation() {
    let mut scene = SceneGraph::new(5);
    let _ground = floor(&mut scene);
    let composite = bar(
        &mut scene,
        [0.0, 2.0, 0.0],
        Quat::from_rotation_x(0.5),
        2.0,
        0.6,
    );
    let box_owner = box_at(
        &mut scene,
        [3.0, 2.0, 0.0],
        [1.0; 3],
        Quat::from_rotation_z(0.3),
        1.0,
        0.6,
    );
    let capsule = capsule_at(
        &mut scene,
        [5.0, 2.0, 0.0],
        Quat::from_rotation_x(0.7),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let ball = sphere_at(&mut scene, [-3.0, 2.0, 0.0], 0.4, 1.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(physics.use_oriented_step());
    assert!(
        physics
            .apply_torque(composite, [0.5, 0.0, 1.0], 0.2)
            .unwrap()
    );
    assert!(
        physics
            .apply_torque(box_owner, [0.0, 0.0, 3.0], 0.2)
            .unwrap()
    );
    assert!(physics.apply_torque(capsule, [1.0, 0.0, 0.0], 0.2).unwrap());
    assert!(physics.set_linear_velocity(ball, [0.5, 0.0, 0.0]).unwrap());
    for _ in 0..10 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let identify = |node: NodeId| match node {
        n if n == composite => Some(ObjectId("frame".into())),
        n if n == box_owner => Some(ObjectId("box".into())),
        n if n == capsule => Some(ObjectId("tube".into())),
        n if n == ball => Some(ObjectId("ball".into())),
        _ => None,
    };
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "frame" => Some(composite),
        "box" => Some(box_owner),
        "tube" => Some(capsule),
        "ball" => Some(ball),
        _ => None,
    };
    let saved = physics.checkpoint(identify).unwrap();
    let wire = serde_json::to_value(&saved).unwrap();
    assert_eq!(wire["version"], 6);
    // Angular state for every family, plus exact composite root records.
    for family in ["bodies", "spheres", "capsules"] {
        for record in wire[family].as_array().unwrap() {
            for part in record["parts"].as_array().unwrap() {
                assert!(
                    part.get("angular_velocity").is_some() && part.get("orientation").is_some(),
                    "{family} must carry angular state in v6"
                );
            }
        }
    }
    let frame = wire_record(&wire, "bodies", "frame");
    assert_eq!(frame["parts"].as_array().unwrap().len(), 2);
    let roots = wire["composite_roots"].as_array().unwrap();
    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0]["owner"], "frame");
    assert_eq!(
        roots[0]["root"][0].as_u64().unwrap(),
        physics.composite_state(composite).unwrap().0[0].to_bits()
    );
    let saved: Scene3dPhysicsCheckpoint = serde_json::from_value(wire.clone()).unwrap();
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored.restore(&saved, resolve).unwrap();
    assert_eq!(
        restored.angular_state(composite),
        physics.angular_state(composite)
    );
    assert_eq!(
        restored.composite_state(composite),
        physics.composite_state(composite)
    );
    assert_eq!(
        restored.body_state(box_owner),
        physics.body_state(box_owner)
    );
    assert_eq!(
        restored.capsule_state(capsule),
        physics.capsule_state(capsule)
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
    // Capture the state after the continuation loop for the tamper checks.
    let wire = serde_json::to_value(physics.checkpoint(identify).unwrap()).unwrap();
    assert_eq!(wire["version"], 6);
    let before = (
        restored.angular_state(composite),
        restored.composite_state(composite),
        restored.angular_state(box_owner),
        restored.capsule_state(capsule),
        restored.sphere_state(ball),
    );
    let reject = |restored: &mut Scene3dPhysics, bad: serde_json::Value, what: &str| {
        let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
        assert!(restored.restore(&parsed, resolve).is_err(), "{what}");
    };

    // Missing angular records anywhere in v6 are a layout mismatch.
    for (family, owner) in [
        ("bodies", "box"),
        ("bodies", "frame"),
        ("capsules", "tube"),
        ("spheres", "ball"),
    ] {
        let mut bad = wire.clone();
        let record = wire_record_mut(&mut bad, family, owner);
        let part = &mut record["parts"].as_array_mut().unwrap()[0];
        part.as_object_mut().unwrap().remove("angular_velocity");
        part.as_object_mut().unwrap().remove("orientation");
        reject(
            &mut restored,
            bad,
            &format!("missing angular {family}/{owner}"),
        );
    }
    // Removing a composite part changes the part count.
    let mut bad = wire.clone();
    wire_record_mut(&mut bad, "bodies", "frame")["parts"]
        .as_array_mut()
        .unwrap()
        .pop();
    reject(&mut restored, bad, "missing composite part");

    // Invalid angular values.
    for (family, owner, key, index, value) in [
        (
            "bodies",
            "frame",
            "angular_velocity",
            0,
            serde_json::json!(f64::NAN.to_bits()),
        ),
        (
            "bodies",
            "frame",
            "orientation",
            0,
            serde_json::json!(2.0_f64.to_bits()),
        ),
        (
            "bodies",
            "frame",
            "orientation",
            3,
            serde_json::json!(0.0_f64.to_bits()),
        ),
        (
            "capsules",
            "tube",
            "angular_velocity",
            1,
            serde_json::json!(f64::INFINITY.to_bits()),
        ),
    ] {
        let mut bad = wire.clone();
        wire_record_mut(&mut bad, family, owner)["parts"][0][key][index] = value;
        reject(
            &mut restored,
            bad,
            &format!("invalid {family}/{owner}.{key}"),
        );
    }

    // Composite parts must agree on orientation/angular velocity/velocity/
    // mass/sleeping/materials and on the rotated part layout.
    let unit = normalized(Quat::from_rotation_x(0.2));
    for (key, index, value) in [
        ("orientation", 0, serde_json::json!(unit[0].to_bits())),
        ("angular_velocity", 0, serde_json::json!(0.5_f64.to_bits())),
        ("velocity", 0, serde_json::json!(1.5_f64.to_bits())),
        ("mass", 0, serde_json::json!(9.0_f64.to_bits())),
    ] {
        let mut bad = wire.clone();
        let frame = wire_record_mut(&mut bad, "bodies", "frame");
        if key == "orientation" {
            for axis in 0..4 {
                frame["parts"][1]["orientation"][axis] = serde_json::json!(unit[axis].to_bits());
            }
        } else if key == "mass" {
            frame["parts"][1]["mass"] = value;
        } else {
            frame["parts"][1][key][index] = value;
        }
        reject(&mut restored, bad, &format!("inconsistent part {key}"));
    }
    let mut bad = wire.clone();
    wire_record_mut(&mut bad, "bodies", "frame")["parts"][1]["sleeping"] = true.into();
    reject(&mut restored, bad, "inconsistent part sleeping");
    for (key, index, value) in [
        ("center", 0, serde_json::json!(7.25_f64.to_bits())),
        ("center", 1, serde_json::json!(2.5_f64.to_bits())),
    ] {
        let mut bad = wire.clone();
        wire_record_mut(&mut bad, "bodies", "frame")["parts"][1][key][index] = value;
        reject(
            &mut restored,
            bad,
            &format!("shifted composite part {key}[{index}]"),
        );
    }

    // Root records: missing, duplicate/unknown owner, non-finite value, and a
    // finite root inconsistent with the part centres are all rejected.
    let mut bad = wire.clone();
    bad["composite_roots"].as_array_mut().unwrap().clear();
    reject(&mut restored, bad, "missing composite root");
    let mut bad = wire.clone();
    bad["composite_roots"][0]["root"][1] = serde_json::json!(f64::NAN.to_bits());
    reject(&mut restored, bad, "non-finite composite root");
    let mut bad = wire.clone();
    bad["composite_roots"][0]["root"][0] = serde_json::json!(1.0_f64.to_bits());
    reject(&mut restored, bad, "root inconsistent with part centres");
    let mut bad = wire.clone();
    bad["composite_roots"][0]["owner"] = "ghost".into();
    reject(&mut restored, bad, "unknown composite root owner");

    // Future versions are rejected; v1-v5 must not carry composite_roots.
    let mut future = wire.clone();
    future["version"] = 11.into();
    reject(&mut restored, future, "future version");
    let mut stray = wire.clone();
    stray["version"] = 5.into();
    reject(&mut restored, stray, "stray composite roots in v5");

    // Failed restores never changed any state.
    assert_eq!(
        (
            restored.angular_state(composite),
            restored.composite_state(composite),
            restored.angular_state(box_owner),
            restored.capsule_state(capsule),
            restored.sphere_state(ball)
        ),
        before
    );

    // Legacy version restores with composites: a build-time (unstepped) scene
    // keeps identity composite parts on the translation-only layout while
    // oriented boxes/capsules still pick v4/v5. These are the save shapes
    // produced by earlier rounds (v1-v5) and must restore, validate and remain
    // idempotent on the legacy composite layout.
    let build_legacy = |scene: &SceneGraph, max: usize| Scene3dPhysics::build(scene, max).unwrap();

    // v5: identity composite + oriented box + tilted capsule (before any tick).
    let mut scene = SceneGraph::new(4);
    let _ground = floor(&mut scene);
    let composite = bar(&mut scene, [0.0, 0.5, 0.0], Quat::IDENTITY, 2.0, 0.6);
    let box_owner = box_at(
        &mut scene,
        [3.0, 2.0, 0.0],
        [1.0; 3],
        Quat::from_rotation_z(0.4),
        1.0,
        0.6,
    );
    let capsule = capsule_at(
        &mut scene,
        [5.0, 2.0, 0.0],
        Quat::from_rotation_x(0.8),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let physics = build_legacy(&scene, 8);
    let identify = |node: NodeId| match node {
        n if n == composite => Some(ObjectId("frame".into())),
        n if n == box_owner => Some(ObjectId("box".into())),
        n if n == capsule => Some(ObjectId("tube".into())),
        _ => None,
    };
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "frame" => Some(composite),
        "box" => Some(box_owner),
        "tube" => Some(capsule),
        _ => None,
    };
    let legacy = physics.checkpoint(identify).unwrap();
    let legacy_wire = serde_json::to_value(&legacy).unwrap();
    assert_eq!(legacy_wire["version"], 5);
    assert!(legacy_wire.get("composite_roots").is_none());
    let frame = wire_record(&legacy_wire, "bodies", "frame");
    for part in frame["parts"].as_array().unwrap() {
        assert_eq!(
            part["orientation"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64().unwrap())
                .collect::<Vec<_>>(),
            [0.0_f64, 0.0, 0.0, 1.0].map(f64::to_bits).to_vec()
        );
        assert!(
            part["angular_velocity"]
                .as_array()
                .unwrap()
                .iter()
                .all(|v| v.as_u64().unwrap() == 0)
        );
    }
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored.restore(&legacy, resolve).unwrap();
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), legacy);
    let before = restored.composite_state(composite);
    for mutate in 0..3 {
        let mut bad = legacy_wire.clone();
        let part = &mut wire_record_mut(&mut bad, "bodies", "frame")["parts"][0];
        match mutate {
            0 => {
                let rotated = normalized(Quat::from_rotation_z(0.3));
                for axis in 0..4 {
                    part["orientation"][axis] = serde_json::json!(rotated[axis].to_bits());
                }
            }
            1 => part["angular_velocity"][2] = serde_json::json!(1.0_f64.to_bits()),
            _ => {
                part.as_object_mut().unwrap().remove("orientation");
                part.as_object_mut().unwrap().remove("angular_velocity");
            }
        }
        let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
        assert!(
            restored.restore(&parsed, resolve).is_err(),
            "v5 composite angular tamper {mutate}"
        );
    }
    // A v5 save (which must not carry composite roots) rejects stray roots.
    let mut stray = legacy_wire.clone();
    stray["composite_roots"] = serde_json::json!([{
        "owner": "frame",
        "root": [0.0_f64.to_bits(), 0.5_f64.to_bits(), 0.0_f64.to_bits()],
    }]);
    assert!(
        restored
            .restore(&serde_json::from_value(stray).unwrap(), resolve)
            .is_err()
    );
    assert_eq!(restored.composite_state(composite), before);

    // v4: identity composite + oriented box (no capsules or spheres).
    let mut scene = SceneGraph::new(3);
    let _ground = floor(&mut scene);
    let composite = bar(&mut scene, [0.0, 0.5, 0.0], Quat::IDENTITY, 2.0, 0.6);
    let box_owner = box_at(
        &mut scene,
        [3.0, 2.0, 0.0],
        [1.0; 3],
        Quat::from_rotation_z(0.4),
        1.0,
        0.6,
    );
    let physics = build_legacy(&scene, 8);
    let identify = |node: NodeId| match node {
        n if n == composite => Some(ObjectId("frame".into())),
        n if n == box_owner => Some(ObjectId("box".into())),
        _ => None,
    };
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "frame" => Some(composite),
        "box" => Some(box_owner),
        _ => None,
    };
    let legacy = physics.checkpoint(identify).unwrap();
    assert_eq!(serde_json::to_value(&legacy).unwrap()["version"], 4);
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored.restore(&legacy, resolve).unwrap();
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), legacy);

    // v3: identity composite + sphere (legacy path, no oriented state).
    let mut scene = SceneGraph::new(3);
    let _ground = floor(&mut scene);
    let composite = bar(&mut scene, [0.0, 0.5, 0.0], Quat::IDENTITY, 2.0, 0.6);
    let ball = sphere_at(&mut scene, [3.0, 2.0, 0.0], 0.4, 1.0);
    let physics = build_legacy(&scene, 8);
    assert!(!physics.use_oriented_step());
    let identify = |node: NodeId| match node {
        n if n == composite => Some(ObjectId("frame".into())),
        n if n == ball => Some(ObjectId("ball".into())),
        _ => None,
    };
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "frame" => Some(composite),
        "ball" => Some(ball),
        _ => None,
    };
    let legacy = physics.checkpoint(identify).unwrap();
    assert_eq!(serde_json::to_value(&legacy).unwrap()["version"], 3);
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored.restore(&legacy, resolve).unwrap();
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), legacy);

    // v2: identity composite only.
    let mut scene = SceneGraph::new(2);
    let _ground = floor(&mut scene);
    let composite = bar(&mut scene, [0.0, 0.5, 0.0], Quat::IDENTITY, 2.0, 0.6);
    let physics = build_legacy(&scene, 8);
    let identify = |node: NodeId| (node == composite).then(|| ObjectId("frame".into()));
    let resolve = |id: &ObjectId| (id.0 == "frame").then_some(composite);
    let legacy = physics.checkpoint(identify).unwrap();
    let legacy_wire = serde_json::to_value(&legacy).unwrap();
    assert_eq!(legacy_wire["version"], 2);
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored.restore(&legacy, resolve).unwrap();
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), legacy);

    // v1: legacy one-velocity-per-owner record fans out to every composite part.
    let v1: Scene3dPhysicsCheckpoint = serde_json::from_value(serde_json::json!({
        "version": 1,
        "bodies": [{"owner": "frame", "velocity": [1.5, -2.0, 0.5], "sleeping": true}],
    }))
    .unwrap();
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored.restore(&v1, resolve).unwrap();
    for index in [0, 1] {
        assert_eq!(restored.bodies[index].body.velocity, [1.5, -2.0, 0.5]);
        assert!(restored.bodies[index].body.sleeping);
    }
    assert_eq!(
        restored.composite_state(composite).unwrap().0,
        [0.0, 0.5, 0.0]
    );
    restored.validate_scene_positions(&scene).unwrap();
}

#[test]
#[allow(clippy::too_many_lines)]
fn composite_identity_reset_publishes_and_stays_v6_across_rebind() {
    let mut scene = SceneGraph::new(3);
    let _ground = floor(&mut scene);
    let composite = bar(
        &mut scene,
        [0.0, 2.0, 0.0],
        Quat::from_rotation_x(0.5),
        2.0,
        0.6,
    );
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(
        physics
            .apply_torque(composite, [0.0, 0.0, 3.0], 0.2)
            .unwrap()
    );
    for _ in 0..20 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    assert!(
        scene
            .local(composite)
            .unwrap()
            .rotation
            .angle_between(Quat::IDENTITY)
            .abs()
            > 0.2
    );
    // Reset to identity with zero angular velocity: the next tick must publish
    // the reset orientation, validate and stay on the v6 composite layout.
    assert!(
        physics
            .set_orientation(composite, [0.0, 0.0, 0.0, 1.0])
            .unwrap()
    );
    assert!(physics.set_angular_velocity(composite, [0.0; 3]).unwrap());
    physics
        .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
        .unwrap();
    assert!(
        scene
            .local(composite)
            .unwrap()
            .rotation
            .angle_between(Quat::IDENTITY)
            .abs()
            < 1e-9,
        "stale scene rotation: {:?}",
        scene.local(composite).unwrap().rotation
    );
    assert_eq!(
        physics.angular_state(composite),
        Some(([0.0; 3], [0.0, 0.0, 0.0, 1.0]))
    );
    physics.validate_scene_positions(&scene).unwrap();
    let identify = |node: NodeId| (node == composite).then(|| ObjectId("frame".into()));
    let saved = physics.checkpoint(identify).unwrap();
    let wire = serde_json::to_value(&saved).unwrap();
    assert_eq!(wire["version"], 6, "identity reset must stay v6");
    for part in wire_record(&wire, "bodies", "frame")["parts"]
        .as_array()
        .unwrap()
    {
        assert!(part.get("orientation").is_some());
        assert!(
            part["orientation"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64().unwrap())
                .eq([0.0_f64, 0.0, 0.0, 1.0].map(f64::to_bits))
        );
    }
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored
        .restore(&saved, |id| (id.0 == "frame").then_some(composite))
        .unwrap();
    assert_eq!(
        restored.angular_state(composite),
        Some(([0.0; 3], [0.0, 0.0, 0.0, 1.0]))
    );
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);

    // The sticky composite-oriented flag survives a topology rebind even though
    // the reset composite is identity/zero at the rebind: without the carried
    // flag the checkpoint would fall back to the v2/v4 layout.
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
        6,
        "rebind must keep the sticky v6 composite layout"
    );
    let mut restored_rebound = Scene3dPhysics::build(&scene, 8).unwrap();
    restored_rebound
        .restore(&rebound, |id| (id.0 == "frame").then_some(composite))
        .unwrap();
    assert_eq!(restored_rebound.checkpoint(identify).unwrap(), rebound);
    restored_rebound.validate_scene_positions(&scene).unwrap();
}

#[test]
#[allow(clippy::too_many_lines)]
fn oriented_composite_queries_cover_rotated_dynamic_and_static_parts() {
    use crate::RaycastTarget;

    // Dynamic single-part composite rotated 0.6 rad about Z.
    let mut scene = SceneGraph::new(1);
    let dynamic = single_composite(
        &mut scene,
        [0.0, 0.0, 0.0],
        Quat::from_rotation_z(0.6),
        1.0,
        0.5,
    );
    let mut physics = Scene3dPhysics::build(&scene, 2).unwrap();
    assert!(physics.use_oriented_step());
    let theta = 0.6_f64;
    let entry = 0.5 / theta.cos();
    let hit = physics
        .raycast([5.0, 0.0, 0.0], [-1.0, 0.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.owner, Some(dynamic));
    assert_eq!(hit.target, RaycastTarget::Body(dynamic));
    assert!(
        (hit.distance - (5.0 - entry)).abs() < 1e-6,
        "hit={hit:?} expected={}",
        5.0 - entry
    );
    assert!(
        (hit.normal[0] - theta.cos()).abs() < 1e-6
            && (hit.normal[1] - theta.sin()).abs() < 1e-6
            && hit.normal[2].abs() < 1e-9,
        "normal={:?}",
        hit.normal
    );
    // A ray at y = 0.66 enters the rotated cube at x = (0.5 - y*sin)/cos,
    // well before the conservative AABB face at x = 0.695.
    let y = 0.66_f64;
    let x_entry = (0.5 - y * theta.sin()) / theta.cos();
    let hit = physics
        .raycast([5.0, y, 0.0], [-1.0, 0.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.owner, Some(dynamic));
    assert!(
        (hit.distance - (5.0 - x_entry)).abs() < 1e-6,
        "hit={hit:?} expected={}",
        5.0 - x_entry
    );
    assert!(
        hit.distance > 4.5,
        "true rotated entry must be closer than the AABB entry: {hit:?}"
    );
    // Overlap queries also use the true rotated part: the AABB corner is
    // empty, the centre is inside.
    let hits = physics.overlap_sphere([0.66, 0.66, 0.0], 0.05, 8).unwrap();
    assert!(hits.iter().all(|hit| hit.owner != Some(dynamic)));
    let hits = physics.overlap_sphere([0.0, 0.6, 0.0], 0.05, 8).unwrap();
    assert!(hits.iter().any(|hit| hit.owner == Some(dynamic)));
    let hits = physics
        .overlap_box([0.66, 0.66, 0.0], [0.05; 3], 8)
        .unwrap();
    assert!(hits.iter().all(|hit| hit.owner != Some(dynamic)));
    let hits = physics.overlap_box([0.0, 0.6, 0.0], [0.05; 3], 8).unwrap();
    assert!(hits.iter().any(|hit| hit.owner == Some(dynamic)));
    let hits = physics
        .overlap_capsule([0.7, 0.7, 0.0], 0.1, 0.05, 8)
        .unwrap();
    assert!(hits.iter().all(|hit| hit.owner != Some(dynamic)));
    let hits = physics
        .overlap_capsule([0.0, 0.55, 0.0], 0.2, 0.05, 8)
        .unwrap();
    assert!(hits.iter().any(|hit| hit.owner == Some(dynamic)));

    // Queries follow the accepted solver state: moving the composite in Y
    // moves its exact query footprint.
    assert!(
        physics
            .set_linear_velocity(dynamic, [0.0, 2.0, 0.0])
            .unwrap()
    );
    physics.step(&mut scene, [0.0; 3], 0.5, 8).unwrap();
    let (center, _, _) = physics.composite_state(dynamic).unwrap();
    assert!((center[1] - 1.0).abs() < 1e-9, "center={center:?}");
    assert!(
        physics
            .raycast([5.0, 0.0, 0.0], [-1.0, 0.0, 0.0], 100.0)
            .unwrap()
            .is_none()
    );
    let hit = physics
        .raycast([5.0, 1.0, 0.0], [-1.0, 0.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.owner, Some(dynamic));
    assert!((hit.distance - (5.0 - entry)).abs() < 1e-6, "hit={hit:?}");
    physics.validate_scene_positions(&scene).unwrap();

    // Static composites: a 90-degree rotated two-part compound stacked along Y,
    // a 0.6-rad rotated single-part compound and an identity regression.
    let mut scene = SceneGraph::new(3);
    let stacked = static_composite(
        &mut scene,
        [5.0, 0.0, 0.0],
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        vec![([0.0; 3], [1.0; 3]), ([1.0, 0.0, 0.0], [1.0; 3])],
    );
    let rotated = static_composite(
        &mut scene,
        [10.0, 0.0, 0.0],
        Quat::from_rotation_z(0.6),
        vec![([0.0; 3], [1.0; 3])],
    );
    let identity = static_composite(
        &mut scene,
        [15.0, 0.0, 0.0],
        Quat::IDENTITY,
        vec![([0.0; 3], [1.0; 3])],
    );
    let physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(physics.use_oriented_step());
    // Stacked parts are at y = 0 and y = 1 after the 90-degree rotation, so a
    // downward ray at x = 5 hits the top face at y = 1.5.
    let hit = physics
        .raycast([5.0, 5.0, 0.0], [0.0, -1.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.owner, Some(stacked));
    assert_eq!(hit.target, RaycastTarget::Static);
    assert!((hit.distance - 3.5).abs() < 1e-6, "hit={hit:?}");
    // The rotated single-part compound's top face is crossed at
    // y = 0.5 / cos(0.6) = 0.6055 (the conservative AABB would be 0.695).
    let hit = physics
        .raycast([10.0, 5.0, 0.0], [0.0, -1.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.owner, Some(rotated));
    assert_eq!(hit.target, RaycastTarget::Static);
    assert!(
        (hit.distance - (5.0 - entry)).abs() < 1e-6,
        "hit={hit:?} expected={}",
        5.0 - entry
    );
    // Identity composite keeps the AABB-equivalent result.
    let hit = physics
        .raycast([15.0, 5.0, 0.0], [0.0, -1.0, 0.7], 100.0)
        .unwrap();
    if let Some(hit) = hit {
        assert_eq!(hit.owner, Some(identity));
    }
    let hit = physics
        .raycast([15.0, 5.0, 0.0], [0.0, -1.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.owner, Some(identity));
    assert!((hit.distance - 4.5).abs() < 1e-6, "hit={hit:?}");
    // Overlap: the AABB corner of the 0.6-rad rotated static part is empty
    // while its centre hits; the stacked compound hits at y = 0.9 and misses
    // below its bottom part.
    let hits = physics.overlap_sphere([10.66, 0.66, 0.0], 0.05, 8).unwrap();
    assert!(hits.iter().all(|hit| hit.owner != Some(rotated)));
    let hits = physics.overlap_sphere([10.0, 0.6, 0.0], 0.05, 8).unwrap();
    assert!(hits.iter().any(|hit| hit.owner == Some(rotated)));
    let hits = physics.overlap_sphere([15.0, 0.4, 0.0], 0.05, 8).unwrap();
    assert!(hits.iter().any(|hit| hit.owner == Some(identity)));
    let hits = physics.overlap_box([5.0, 0.9, 0.0], [0.1; 3], 8).unwrap();
    assert!(hits.iter().any(|hit| hit.owner == Some(stacked)));
    let hits = physics.overlap_box([5.0, -0.9, 0.0], [0.1; 3], 8).unwrap();
    assert!(hits.iter().all(|hit| hit.owner != Some(stacked)));
    let hits = physics
        .overlap_capsule([5.0, 0.9, 0.0], 0.1, 0.05, 8)
        .unwrap();
    assert!(hits.iter().any(|hit| hit.owner == Some(stacked)));
    let hits = physics
        .overlap_capsule([5.0, 2.0, 0.0], 0.1, 0.05, 8)
        .unwrap();
    assert!(hits.iter().all(|hit| hit.owner != Some(stacked)));
}

#[test]
#[allow(clippy::too_many_lines)]
fn composite_mixed_scene_fallback_and_rotated_rejection() {
    // An unconvertible (degenerate) triangle mesh keeps the scene legacy-only.
    // A rotated box, tilted capsule and identity composite stay on the legacy
    // path with angular disabled.
    let mut scene = SceneGraph::new(6);
    let _ground = floor(&mut scene);
    let _mesh = legacy_triangle_mesh(&mut scene, [100.0, 0.0, 0.0]);
    let composite = bar(&mut scene, [0.0, 0.5, 0.0], Quat::IDENTITY, 2.0, 0.6);
    let body = box_at(
        &mut scene,
        [3.0, 2.0, 0.0],
        [1.0; 3],
        Quat::from_rotation_z(0.5),
        1.0,
        0.6,
    );
    let capsule = capsule_at(
        &mut scene,
        [6.0, 2.0, 0.0],
        Quat::from_rotation_z(1.0),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(!physics.use_oriented_step());
    for owner in [composite, body, capsule] {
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
    for _ in 0..120 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let (composite_center, _, _) = physics.composite_state(composite).unwrap();
    assert!(
        (composite_center[1] - 0.5).abs() < 0.06,
        "composite={composite_center:?}"
    );
    assert_eq!(scene.local(composite).unwrap().rotation, Quat::IDENTITY);
    // Rotated box and tilted capsule fall back to conservative bounds.
    let (box_center, _, _) = physics.body_state(body).unwrap();
    let aabb_half = 0.5 * (0.5_f64.cos() + 0.5_f64.sin());
    assert!(
        (box_center[1] - aabb_half).abs() < 0.06,
        "box={box_center:?} half={aabb_half}"
    );
    let (capsule_center, _, _) = physics.capsule_state(capsule).unwrap();
    let rest = 0.5 * 1.0_f64.cos() + 0.3 + 0.5 * 1.0_f64.sin();
    assert!(
        (capsule_center[1] - rest).abs() < 0.08,
        "capsule={capsule_center:?} expected={rest}"
    );
    assert_eq!(
        scene.local(body).unwrap().rotation,
        Quat::from_rotation_z(0.5)
    );
    assert_eq!(
        scene.local(capsule).unwrap().rotation,
        Quat::from_rotation_z(1.0)
    );
    physics.validate_scene_positions(&scene).unwrap();
    // Queries still use the true oriented geometry in the mixed scene.
    let hits = physics
        .overlap_sphere([3.0 + 0.707, 0.0, 0.0], 0.05, 8)
        .unwrap();
    assert!(hits.iter().all(|hit| hit.owner != Some(body)));
    let hits = physics.overlap_sphere([6.0, 0.15, 0.0], 0.05, 8).unwrap();
    assert!(hits.iter().all(|hit| hit.owner != Some(capsule)));
    let hits = physics.overlap_sphere([0.0, 0.5, 0.0], 0.05, 8).unwrap();
    assert!(hits.iter().any(|hit| hit.owner == Some(composite)));
    // Legacy-mixed checkpoint: v5 from the tilted capsule, identity composite
    // parts, no composite roots; restore and validate.
    let identify = |node: NodeId| match node {
        n if n == composite => Some(ObjectId("frame".into())),
        n if n == body => Some(ObjectId("box".into())),
        n if n == capsule => Some(ObjectId("tube".into())),
        _ => None,
    };
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "frame" => Some(composite),
        "box" => Some(body),
        "tube" => Some(capsule),
        _ => None,
    };
    let saved = physics.checkpoint(identify).unwrap();
    let wire = serde_json::to_value(&saved).unwrap();
    assert_eq!(wire["version"], 5);
    assert!(wire.get("composite_roots").is_none());
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored.restore(&saved, resolve).unwrap();
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);
    // A rotated static composite in a legacy-only (degenerate-mesh) scene is
    // allowed and conservative:
    // the sphere rests on the enclosing AABB; queries still use the true OBB.
    let mut scene = SceneGraph::new(3);
    let _mesh = legacy_triangle_mesh(&mut scene, [100.0, 0.0, 0.0]);
    let slab = static_composite(
        &mut scene,
        [0.0, 0.0, 0.0],
        Quat::from_rotation_z(0.4),
        vec![([0.0; 3], [8.0, 1.0, 8.0])],
    );
    let ball = sphere_at(&mut scene, [2.0, 4.0, 0.0], 0.5, 1.0);
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(!physics.use_oriented_step());
    for _ in 0..180 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let aabb_half = 4.0 * 0.4_f64.sin() + 0.5 * 0.4_f64.cos();
    let (ball_center, _, ball_sleeping) = physics.sphere_state(ball).unwrap();
    assert!(
        (ball_center[1] - (aabb_half + 0.5)).abs() < 0.08,
        "sphere={ball_center:?} expected={}",
        aabb_half + 0.5
    );
    assert!(ball_sleeping);
    assert_eq!(
        scene.local(slab).unwrap().rotation,
        Quat::from_rotation_z(0.4)
    );
    physics.validate_scene_positions(&scene).unwrap();
    let hit = physics
        .raycast([0.0, 5.0, 0.0], [0.0, -1.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.owner, Some(slab));
    let true_top = 0.5 / 0.4_f64.cos();
    assert!(
        (hit.distance - (5.0 - true_top)).abs() < 1e-5,
        "legacy query should use the true OBB: hit={hit:?} expected={}",
        5.0 - true_top
    );
    assert!(
        hit.distance > 4.0,
        "true slab top must not be replaced by the conservative AABB: {hit:?}"
    );
    let hits = physics.overlap_sphere([0.0, 1.2, 0.0], 0.1, 8).unwrap();
    assert!(
        hits.iter().all(|hit| hit.owner != Some(slab)),
        "AABB-only overlap would hit; true OBB must not"
    );

    // A rotated dynamic composite is rejected in a legacy-only scene (an
    // unconvertible mesh).
    let mut scene = SceneGraph::new(2);
    let _mesh = legacy_triangle_mesh(&mut scene, [100.0, 0.0, 0.0]);
    let _composite = bar(
        &mut scene,
        [0.0, 2.0, 0.0],
        Quat::from_rotation_x(0.4),
        2.0,
        0.6,
    );
    assert!(Scene3dPhysics::build(&scene, 4).is_err());
    // A rotated composite with a joint now runs the oriented joint solver:
    // the weld holds the root and the composite keeps full angular state and
    // the v8 joint layout.
    let make_joint_scene = |rotation: Quat| {
        let mut scene = SceneGraph::new(3);
        let anchor = static_box_at(&mut scene, [0.0, 0.0, 0.0], [0.5; 3], Quat::IDENTITY);
        let composite = bar(&mut scene, [0.0, 3.0, 0.0], rotation, 2.0, 0.6);
        scene
            .insert_component(
                composite,
                crate::PhysicsJoint {
                    target: ObjectId("anchor".into()),
                    target_anchor: [0.0; 3],
                    local_anchor: [0.0; 3],
                    kind: crate::PhysicsJointKind::DistanceSpring {
                        rest_length: 3.0,
                        stiffness: 20.0,
                        damping: 2.0,
                    },
                },
            )
            .unwrap();
        (scene, anchor, composite)
    };
    let (mut scene, anchor, composite) = make_joint_scene(Quat::from_rotation_x(0.4));
    let resolve = |id: &ObjectId| (id.0 == "anchor").then_some(anchor);
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 4, resolve).unwrap();
    assert!(
        physics.use_oriented_step(),
        "a rotated jointed composite enters oriented joint mode"
    );
    assert!(physics.angular_state(composite).unwrap().1 != QUAT_IDENTITY);
    assert!(
        physics
            .apply_torque(composite, [1.0, 0.0, 0.0], 0.1)
            .unwrap()
    );
    for _ in 0..30 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    }
    assert_close(
        physics.composite_state(composite).unwrap().0,
        [0.0, 3.0, 0.0],
        0.02,
        "joint-held composite root",
    );
    assert!(
        physics.angular_state(composite).unwrap().0[0].abs() > 0.05,
        "oriented joint path integrates torque on the composite"
    );
    physics.validate_scene_positions(&scene).unwrap();
    let identify = |node: NodeId| (node == composite).then(|| ObjectId("frame".into()));
    let saved = physics.checkpoint(identify).unwrap();
    assert_eq!(serde_json::to_value(&saved).unwrap()["version"], 8);
    let mut restored = Scene3dPhysics::build_with_joints(&scene, 4, resolve).unwrap();
    restored
        .restore(&saved, |id| (id.0 == "frame").then_some(composite))
        .unwrap();
    assert!(restored.use_oriented_step());
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);

    // The same joint scene with an identity composite and no oriented state
    // keeps the legacy compound path and the historical v2 layout.
    let (mut scene, anchor, composite) = make_joint_scene(Quat::IDENTITY);
    let resolve = |id: &ObjectId| (id.0 == "anchor").then_some(anchor);
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 4, resolve).unwrap();
    assert!(!physics.use_oriented_step());
    // The scene is oriented-capable, so angular state is readable, but the
    // legacy path owns this tick until an angular command or oriented edit
    // enters oriented joint mode (not issued here so the legacy layout stays
    // v2).
    assert_eq!(
        physics.angular_state(composite),
        Some(([0.0; 3], QUAT_IDENTITY))
    );
    for _ in 0..30 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    }
    assert!(!physics.use_oriented_step());
    assert_close(
        physics.composite_state(composite).unwrap().0,
        [0.0, 3.0, 0.0],
        0.02,
        "joint-held legacy composite root",
    );
    physics.validate_scene_positions(&scene).unwrap();
    let identify = |node: NodeId| (node == composite).then(|| ObjectId("frame".into()));
    let saved = physics.checkpoint(identify).unwrap();
    assert_eq!(serde_json::to_value(&saved).unwrap()["version"], 2);
    let mut restored = Scene3dPhysics::build_with_joints(&scene, 4, resolve).unwrap();
    restored
        .restore(&saved, |id| (id.0 == "frame").then_some(composite))
        .unwrap();
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);

    // Rotating a composite through a scene edit is rejected by sync in a
    // legacy-only scene; angular commands stay unavailable there.
    let mut scene = SceneGraph::new(2);
    let _mesh = legacy_triangle_mesh(&mut scene, [100.0, 0.0, 0.0]);
    let composite = bar(&mut scene, [0.0, 2.0, 0.0], Quat::IDENTITY, 2.0, 0.6);
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(
        !physics
            .apply_torque(composite, [1.0, 0.0, 0.0], 0.1)
            .unwrap()
    );
    let mut local = scene.local(composite).unwrap();
    local.rotation = Quat::from_rotation_x(0.3);
    scene.set_local(composite, local).unwrap();
    assert!(physics.sync_from_scene(&scene).is_err());
    assert!(physics.angular_state(composite).is_none());
    assert!(
        !physics
            .apply_torque(composite, [1.0, 0.0, 0.0], 0.1)
            .unwrap()
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn composite_precise_translation_sync_and_rebind() {
    // Precise f64 root translation survives oriented rotation publishing and
    // checkpoint v6 continuation bit for bit.
    let mut scene = SceneGraph::new(1);
    let composite = bar(
        &mut scene,
        [0.0, 0.0, 0.0],
        Quat::from_rotation_z(0.2),
        2.0,
        0.6,
    );
    let center = glam::DVec3::new(100_000_000.125, 3.0, 8_000_000.75);
    scene.set_precise_translation(composite, center).unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 2).unwrap();
    assert!(
        physics
            .set_angular_velocity(composite, [0.0, 0.0, 2.0])
            .unwrap()
    );
    assert!(
        physics
            .set_linear_velocity(composite, [0.25, 0.0, 0.0])
            .unwrap()
    );
    for _ in 0..4 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 4).unwrap();
    }
    assert!(scene.precise_translation_bits(composite).unwrap().is_some());
    let positioned = scene.local_translation_f64(composite).unwrap();
    assert_eq!(
        positioned,
        glam::DVec3::from_array(physics.composite_state(composite).unwrap().0)
    );
    let dx = positioned.x - center.x;
    assert!(
        dx > 0.015 && dx < 0.018,
        "precise root should move by 0.25 * 4/60: dx={dx}"
    );
    assert_eq!(positioned.y, center.y);
    assert_eq!(positioned.z, center.z);
    assert!(
        scene
            .local(composite)
            .unwrap()
            .rotation
            .angle_between(Quat::from_rotation_z(0.2))
            .abs()
            > 0.05
    );
    physics.validate_scene_positions(&scene).unwrap();
    let identify = |node: NodeId| (node == composite).then(|| ObjectId("frame".into()));
    let resolve = |id: &ObjectId| (id.0 == "frame").then_some(composite);
    let saved = physics.checkpoint(identify).unwrap();
    let wire = serde_json::to_value(&saved).unwrap();
    assert_eq!(wire["version"], 6);
    assert_eq!(
        wire["composite_roots"][0]["root"][0].as_u64().unwrap(),
        positioned.x.to_bits()
    );
    let mut restored = Scene3dPhysics::build(&scene, 2).unwrap();
    restored.restore(&saved, resolve).unwrap();
    assert_eq!(
        restored.composite_state(composite).unwrap().0,
        physics.composite_state(composite).unwrap().0
    );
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
    assert!(scene.precise_translation_bits(composite).unwrap().is_some());
    assert_eq!(
        scene.local_translation_f64(composite).unwrap().to_array(),
        restored.composite_state(composite).unwrap().0
    );

    // sync_from_scene reads an edited composite root rotation: part centres
    // follow the rotated offsets while angular velocity is kept.
    let mut scene = SceneGraph::new(3);
    let _ground = floor(&mut scene);
    let composite = bar(&mut scene, [0.0, 1.5, 0.0], Quat::IDENTITY, 2.0, 0.6);
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(!physics.use_oriented_step());
    assert!(
        physics
            .apply_angular_impulse(composite, [0.0, 0.0, 0.5])
            .unwrap()
    );
    assert!(
        physics
            .set_angular_velocity(composite, [0.0, 0.0, 1.5])
            .unwrap()
    );
    let edit = Quat::from_rotation_z(0.2);
    let mut local = scene.local(composite).unwrap();
    local.rotation = edit;
    scene.set_local(composite, local).unwrap();
    physics.sync_from_scene(&scene).unwrap();
    assert!(physics.use_oriented_step());
    let (omega, orientation) = physics.angular_state(composite).unwrap();
    assert_eq!(omega, [0.0, 0.0, 1.5]);
    assert!(quat_angle_between(orientation, normalized(edit)) < 1e-6);
    assert_eq!(
        physics.composite_state(composite).unwrap().0,
        [0.0, 1.5, 0.0]
    );
    let group = &physics.groups[0];
    for (slot, &index) in group.body_indices.iter().enumerate() {
        let offset = quat_rotate(orientation, group.offsets[slot]);
        assert_close(
            physics.bodies[index].body.center,
            std::array::from_fn(|axis| [0.0, 1.5, 0.0][axis] + offset[axis]),
            1e-12,
            "synced part",
        );
        assert_eq!(physics.bodies[index].body.orientation, orientation);
    }
    physics.validate_scene_positions(&scene).unwrap();
    // Validation detects a scene rotation mismatch until the tick publishes.
    let saved_local = scene.local(composite).unwrap();
    let mut mismatch = saved_local;
    mismatch.rotation = Quat::from_rotation_x(-0.5);
    scene.set_local(composite, mismatch).unwrap();
    assert!(physics.validate_scene_positions(&scene).is_err());
    scene.set_local(composite, saved_local).unwrap();
    physics
        .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
        .unwrap();
    physics.validate_scene_positions(&scene).unwrap();
    // Rebind carries the composite pose, angular state and root origin.
    let (before_center, before_velocity, _) = physics.composite_state(composite).unwrap();
    let before_angular = physics.angular_state(composite);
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
    let (after_center, after_velocity, _) = physics.composite_state(composite).unwrap();
    assert_close(after_center, before_center, 1e-9, "rebound root");
    assert_close(after_velocity, before_velocity, 1e-9, "rebound velocity");
    let after_angular = physics.angular_state(composite);
    assert!(quat_angle_between(after_angular.unwrap().1, before_angular.unwrap().1) < 1e-9);
    let identify = |node: NodeId| (node == composite).then(|| ObjectId("frame".into()));
    let saved = physics.checkpoint(identify).unwrap();
    assert_eq!(serde_json::to_value(&saved).unwrap()["version"], 6);
    let mut restored = Scene3dPhysics::build(&scene, 4).unwrap();
    restored
        .restore(&saved, |id| (id.0 == "frame").then_some(composite))
        .unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);
    restored.validate_scene_positions(&scene).unwrap();
}

#[test]
fn composite_scene_is_deterministic() {
    let run = || {
        let mut scene = SceneGraph::new(5);
        let _ground = floor(&mut scene);
        let composite = bar(
            &mut scene,
            [0.0, 1.8, 0.0],
            Quat::from_rotation_x(0.6),
            2.0,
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
        let capsule = capsule_at(
            &mut scene,
            [-2.5, 1.6, 0.0],
            Quat::from_rotation_z(0.7),
            0.3,
            0.5,
            1.0,
            0.6,
        );
        let ball = sphere_at(&mut scene, [-4.5, 1.4, 0.0], 0.4, 1.0);
        let mut physics = Scene3dPhysics::build(&scene, 10).unwrap();
        assert!(
            physics
                .apply_torque(composite, [0.0, 0.0, 1.5], 0.2)
                .unwrap()
        );
        assert!(
            physics
                .apply_torque(box_owner, [0.0, 0.0, 1.0], 0.2)
                .unwrap()
        );
        assert!(physics.apply_torque(capsule, [1.0, 0.0, 0.0], 0.2).unwrap());
        for _ in 0..120 {
            physics
                .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 10)
                .unwrap();
        }
        let identify = |node: NodeId| match node {
            n if n == composite => Some(ObjectId("frame".into())),
            n if n == box_owner => Some(ObjectId("box".into())),
            n if n == capsule => Some(ObjectId("tube".into())),
            n if n == ball => Some(ObjectId("ball".into())),
            _ => None,
        };
        physics.checkpoint(identify).unwrap()
    };
    assert_eq!(run(), run());
}
