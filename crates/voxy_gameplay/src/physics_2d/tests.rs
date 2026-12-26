//! Tests for the scene 2D rigid-body binding, orientation publishing,
//! angular commands, versioned checkpoints and oriented queries.
use super::*;
use physics::oriented_2d::box_inertia_2d;
use voxy_scene::{ObjectId, Transform};

fn body(size: [f32; 2], mass: f32) -> RigidBody2D {
    RigidBody2D {
        size,
        mass,
        restitution: 0.0,
        friction: 0.6,
    }
}

#[test]
fn swept_2d_impact_stops_at_a_thin_floor_and_preserves_the_render_layer() {
    let mut scene = SceneGraph::new(2);
    let floor = scene.spawn(None, body_transform_2d([0., 0.])).unwrap();
    scene
        .insert_component(
            floor,
            StaticBody2D {
                size: [10., 0.03125],
                restitution: 0.,
                friction: 0.,
            },
        )
        .unwrap();
    let mut local = body_transform_2d([0., 3.]);
    local.translation.z = 7.;
    let actor = scene.spawn(None, local).unwrap();
    scene.insert_component(actor, body([0.5, 0.5], 1.)).unwrap();
    let mut physics = Scene2dPhysics::build(&scene, 2).unwrap();
    physics.set_linear_velocity(actor, [6., -600.]).unwrap();
    physics.step(&mut scene, [0.; 2], 1. / 60., 8).unwrap();
    let (center, velocity) = physics.body_state(actor).unwrap();
    assert!((center[0] - 0.1).abs() < 1e-12);
    assert_eq!(center[1], 0.265625);
    assert_eq!(velocity, [6., 0.]);
    assert_eq!(scene.local(actor).unwrap().translation.z, 7.);
}

#[test]
fn falling_body_writes_back_to_the_scene_and_rests() {
    let mut scene = SceneGraph::new(2);
    let floor = scene.spawn(None, body_transform_2d([0.0, -0.5])).unwrap();
    scene
        .insert_component(
            floor,
            StaticBody2D {
                size: [10.0, 1.0],
                restitution: 0.0,
                friction: 0.8,
            },
        )
        .unwrap();
    let body_node = scene.spawn(None, body_transform_2d([0.0, 4.0])).unwrap();
    scene
        .insert_component(body_node, body([1.0, 1.0], 1.0))
        .unwrap();
    let mut physics = Scene2dPhysics::build(&scene, 8).unwrap();
    for _ in 0..180 {
        physics
            .step(&mut scene, [0.0, -9.81], 1.0 / 60.0, 8)
            .unwrap();
    }
    assert!((scene.local(body_node).unwrap().translation.y - 0.5).abs() < 0.02);
    assert_eq!(physics.body_count(), 1);
    assert_eq!(physics.static_count(), 1);
    let (_, velocity) = physics.body_state(body_node).unwrap();
    assert!(velocity[1].abs() < 0.1);
}

#[test]
fn checkpoint_restores_velocity_by_durable_identity() {
    let mut scene = SceneGraph::new(1);
    let node = scene.spawn(None, body_transform_2d([0.0, 4.0])).unwrap();
    scene.insert_component(node, body([1.0, 1.0], 1.0)).unwrap();
    let mut physics = Scene2dPhysics::build(&scene, 8).unwrap();
    physics
        .step(&mut scene, [0.0, -9.81], 1.0 / 60.0, 4)
        .unwrap();
    let saved = physics
        .checkpoint(|owner| (owner == node).then(|| ObjectId("faller".into())))
        .unwrap();
    let mut restored = Scene2dPhysics::build(&scene, 8).unwrap();
    restored
        .restore(&saved, |id| {
            (id == &ObjectId("faller".into())).then_some(node)
        })
        .unwrap();
    let restored_velocity = restored.body_state(node).unwrap().1;
    let saved_velocity = physics.body_state(node).unwrap().1;
    assert!((restored_velocity[0] - saved_velocity[0]).abs() < 1e-6);
    assert!((restored_velocity[1] - saved_velocity[1]).abs() < 1e-6);
    let empty = Scene2dPhysicsCheckpoint {
        version: 1,
        bodies: Vec::new(),
        angular: Vec::new(),
    };
    assert!(restored.restore(&empty, |_| None).is_err());
}

#[test]
fn rejects_parented_non_planar_or_capacity_but_accepts_z_rotation() {
    let mut scene = SceneGraph::new(3);
    let parent = scene.spawn(None, Transform::default()).unwrap();
    let child = scene
        .spawn(Some(parent), body_transform_2d([0.0; 2]))
        .unwrap();
    scene
        .insert_component(child, body([1.0, 1.0], 1.0))
        .unwrap();
    assert!(Scene2dPhysics::build(&scene, 8).is_err());

    let mut scene = SceneGraph::new(2);
    let root = scene
        .spawn(None, body_transform_2d_oriented([0.0; 2], 0.5))
        .unwrap();
    scene.insert_component(root, body([1.0, 1.0], 1.0)).unwrap();
    let physics = Scene2dPhysics::build(&scene, 8).unwrap();
    let (omega, angle) = physics.angular_state(root).unwrap();
    assert_eq!(omega, 0.0);
    assert!((angle - 0.5).abs() < 1e-6, "angle={angle}");
    assert!(Scene2dPhysics::build(&scene, 0).is_err());

    // Rotation outside the XY plane is not a valid 2D orientation.
    let mut local = scene.local(root).unwrap();
    local.rotation = Quat::from_rotation_x(0.5);
    scene.set_local(root, local).unwrap();
    assert!(Scene2dPhysics::build(&scene, 8).is_err());
}

#[test]
fn inactive_bodies_are_not_sampled() {
    let mut scene = SceneGraph::new(1);
    let node = scene.spawn(None, body_transform_2d([0.0; 2])).unwrap();
    scene.insert_component(node, body([1.0, 1.0], 1.0)).unwrap();
    scene.set_active(node, false).unwrap();
    let physics = Scene2dPhysics::build(&scene, 1).unwrap();
    assert_eq!(physics.body_count(), 0);
}

#[test]
fn transform_and_scene_mismatch_are_rejected() {
    let mut scene = SceneGraph::new(1);
    let node = scene.spawn(None, body_transform_2d([0.0; 2])).unwrap();
    scene.insert_component(node, body([1.0, 1.0], 1.0)).unwrap();
    let mut physics = Scene2dPhysics::build(&scene, 1).unwrap();
    let mut foreign = SceneGraph::new(1);
    assert!(physics.sync_from_scene(&foreign).is_err());
    assert!(
        physics
            .step(&mut foreign, [0.0, -9.81], 1.0 / 60.0, 8)
            .is_err()
    );
    assert!(physics.step(&mut scene, [0.0, -9.81], 0.0, 8).is_err());
    assert!(physics.body_state(node).is_some());
}

fn rigid(size: [f32; 2], mass: f32, restitution: f32, friction: f32) -> RigidBody2D {
    RigidBody2D {
        size,
        mass,
        restitution,
        friction,
    }
}

fn static_box(
    scene: &mut SceneGraph,
    center: [f32; 2],
    angle: f32,
    size: [f32; 2],
    restitution: f32,
    friction: f32,
) -> NodeId {
    let owner = scene
        .spawn(None, body_transform_2d_oriented(center, angle))
        .unwrap();
    scene
        .insert_component(
            owner,
            StaticBody2D {
                size,
                restitution,
                friction,
            },
        )
        .unwrap();
    owner
}

fn dynamic_box(
    scene: &mut SceneGraph,
    center: [f32; 2],
    angle: f32,
    size: [f32; 2],
    mass: f32,
    restitution: f32,
    friction: f32,
) -> NodeId {
    let owner = scene
        .spawn(None, body_transform_2d_oriented(center, angle))
        .unwrap();
    scene
        .insert_component(owner, rigid(size, mass, restitution, friction))
        .unwrap();
    owner
}

fn floor(scene: &mut SceneGraph, friction: f32) -> NodeId {
    static_box(scene, [0.0, -0.5], 0.0, [40.0, 1.0], 0.0, friction)
}

#[test]
fn builds_from_scene_rotation_and_keeps_authored_orientation_at_rest() {
    let mut scene = SceneGraph::new(8);
    let ground = floor(&mut scene, 0.6);
    let body = dynamic_box(&mut scene, [0.0, 2.0], 0.6, [1.0, 1.0], 1.0, 0.0, 0.6);
    let slab = static_box(&mut scene, [3.0, 0.0], 0.4, [2.0, 1.0], 0.0, 0.5);
    let mut physics = Scene2dPhysics::build(&scene, 8).unwrap();
    assert_eq!(physics.body_count(), 1);
    assert_eq!(physics.static_count(), 2);
    let (omega, angle) = physics.angular_state(body).unwrap();
    assert_eq!(omega, 0.0);
    assert!((angle - 0.6).abs() < 1e-6, "angle={angle}");
    assert!(physics.angular_state(ground).is_none());
    assert!(physics.angular_state(slab).is_none());
    // Free flight at zero gravity: no contact and no angular velocity, so
    // the authored rotation bits stay untouched.
    let before = scene.local(body).unwrap();
    physics.step(&mut scene, [0.0; 2], 1.0 / 60.0, 8).unwrap();
    assert_eq!(scene.local(body).unwrap().rotation, before.rotation);
    assert_eq!(physics.angular_state(body).unwrap().1, angle);
    physics.validate_scene_positions(&scene).unwrap();
}

#[test]
fn stepping_publishes_orientation_and_rebuild_reads_it() {
    let mut scene = SceneGraph::new(4);
    let body = dynamic_box(&mut scene, [0.0, 2.0], 0.3, [1.0, 1.0], 1.0, 0.0, 0.5);
    let mut physics = Scene2dPhysics::build(&scene, 4).unwrap();
    let initial_angle = physics.angular_state(body).unwrap().1;
    assert!((initial_angle - 0.3).abs() < 1e-6);
    physics.set_angular_velocity(body, 3.0).unwrap();
    physics.step(&mut scene, [0.0; 2], 1.0 / 60.0, 8).unwrap();
    let (omega, angle) = physics.angular_state(body).unwrap();
    assert_eq!(omega, 3.0);
    assert!(
        (angle - (initial_angle + 3.0 / 60.0)).abs() < 1e-12,
        "angle={angle}"
    );
    let local = scene.local(body).unwrap();
    assert!(
        local
            .rotation
            .angle_between(Quat::from_rotation_z(angle as f32))
            .abs()
            < 1e-5,
        "{local:?}"
    );
    physics.validate_scene_positions(&scene).unwrap();

    // A rebuilt solver reads the published rotation back.
    let rebuilt = Scene2dPhysics::build(&scene, 4).unwrap();
    let (rebuilt_omega, rebuilt_angle) = rebuilt.angular_state(body).unwrap();
    assert_eq!(rebuilt_omega, 0.0);
    assert!(
        (rebuilt_angle - angle).abs() < 1e-5,
        "{rebuilt_angle} vs {angle}"
    );
    rebuilt.validate_scene_positions(&scene).unwrap();

    // Further rotation keeps publishing.
    let first = local.rotation;
    physics.set_angular_velocity(body, 30.0).unwrap();
    physics.step(&mut scene, [0.0; 2], 1.0 / 60.0, 8).unwrap();
    let second = scene.local(body).unwrap().rotation;
    assert!(first.angle_between(second).abs() > 0.1);
    physics.validate_scene_positions(&scene).unwrap();
}

#[test]
fn rotated_body_falls_settles_sleeps_and_wakes() {
    let mut scene = SceneGraph::new(4);
    let ground = floor(&mut scene, 0.6);
    let body = dynamic_box(&mut scene, [0.0, 2.0], 0.5, [1.0, 1.0], 1.0, 0.0, 0.6);
    let mut physics = Scene2dPhysics::build(&scene, 4).unwrap();
    for _ in 0..300 {
        physics
            .step(&mut scene, [0.0, -9.81], 1.0 / 60.0, 12)
            .unwrap();
    }
    assert_eq!(physics.is_sleeping(body), Some(true));
    let local = scene.local(body).unwrap();
    assert!((local.translation.y - 0.5).abs() < 0.02, "{local:?}");
    assert!(
        local.rotation.angle_between(Quat::IDENTITY).abs() < 0.05,
        "{local:?}"
    );
    physics.validate_scene_positions(&scene).unwrap();
    // Static floor rotation is never touched.
    assert_eq!(scene.local(ground).unwrap().rotation, Quat::IDENTITY);

    // A sleeping body stays put; an angular command wakes and rotates it.
    let resting = scene.local(body).unwrap();
    for _ in 0..30 {
        physics
            .step(&mut scene, [0.0, -9.81], 1.0 / 60.0, 12)
            .unwrap();
    }
    assert_eq!(scene.local(body).unwrap(), resting);
    assert!(physics.apply_torque(body, 2.0, 0.25).unwrap());
    assert_eq!(physics.is_sleeping(body), Some(false));
    let (omega, _) = physics.angular_state(body).unwrap();
    assert!(omega.abs() > 0.1, "omega={omega}");
    physics
        .step(&mut scene, [0.0, -9.81], 1.0 / 60.0, 12)
        .unwrap();
    assert!(
        scene
            .local(body)
            .unwrap()
            .rotation
            .angle_between(resting.rotation)
            .abs()
            > 0.005
    );
    physics.validate_scene_positions(&scene).unwrap();
}

#[test]
fn angular_commands_mirror_sphere_api_with_rectangular_inertia() {
    let mut scene = SceneGraph::new(6);
    let ground = floor(&mut scene, 0.6);
    let body = dynamic_box(&mut scene, [0.0, 3.0], 0.25, [2.0, 1.0], 2.0, 0.0, 0.5);
    let mut physics = Scene2dPhysics::build(&scene, 6).unwrap();
    let inertia = box_inertia_2d(2.0, [1.0, 0.5]);
    assert!((inertia - 5.0 / 6.0).abs() < 1e-15);
    let (omega, angle) = physics.angular_state(body).unwrap();
    assert_eq!(omega, 0.0);
    assert!((angle - 0.25).abs() < 1e-6);

    // torque * dt / inertia = 2 * 0.25 / (5/6) = 0.6
    assert!(physics.apply_torque(body, 2.0, 0.25).unwrap());
    let (omega, _) = physics.angular_state(body).unwrap();
    assert!((omega - 0.6).abs() < 1e-12, "{omega}");
    // angular impulse / inertia = (5/6) / (5/6) = 1
    assert!(physics.apply_angular_impulse(body, 5.0 / 6.0).unwrap());
    assert!((physics.angular_state(body).unwrap().0 - 1.6).abs() < 1e-12);
    assert!(physics.set_angular_velocity(body, -2.0).unwrap());
    assert_eq!(physics.angular_state(body).unwrap().0, -2.0);
    assert!(
        physics
            .set_orientation(body, std::f64::consts::TAU + 0.1)
            .unwrap()
    );
    assert!((physics.angular_state(body).unwrap().1 - 0.1).abs() < 1e-12);
    assert!(physics.set_angle(body, -0.3).unwrap());
    assert!((physics.angular_state(body).unwrap().1 + 0.3).abs() < 1e-12);
    let before = physics.angular_state(body);

    let ghost = {
        let mut other = SceneGraph::new(1);
        other.spawn(None, Transform::default()).unwrap()
    };
    for owner in [ground, ghost] {
        assert!(physics.angular_state(owner).is_none());
        assert!(!physics.set_angular_velocity(owner, 1.0).unwrap());
        assert!(!physics.apply_angular_impulse(owner, 1.0).unwrap());
        assert!(!physics.apply_torque(owner, 1.0, 0.1).unwrap());
        assert!(!physics.set_orientation(owner, 0.5).unwrap());
        assert!(!physics.set_angle(owner, 0.5).unwrap());
    }
    for result in [
        physics.set_angular_velocity(body, f64::NAN),
        physics.set_angular_velocity(body, f64::INFINITY),
        physics.apply_angular_impulse(body, f64::NAN),
        physics.apply_torque(body, f64::NAN, 0.1),
        physics.apply_torque(body, 1.0, 0.0),
        physics.apply_torque(body, 1.0, -0.1),
        physics.apply_torque(body, 1.0, f64::INFINITY),
        physics.apply_torque(body, f64::MAX, 2.0),
        physics.set_orientation(body, f64::NAN),
        physics.set_angle(body, f64::INFINITY),
    ] {
        assert!(result.is_err());
    }
    assert_eq!(physics.angular_state(body), before);

    // Commands wake a sleeping body and do not disturb the static floor.
    assert!(physics.set_sleeping(body, true));
    assert!(physics.apply_angular_impulse(body, 0.0).unwrap());
    assert_eq!(physics.is_sleeping(body), Some(false));
    assert_eq!(scene.local(ground).unwrap().rotation, Quat::IDENTITY);
}

#[test]
fn checkpoint_roundtrip_preserves_angular_state_and_continuation() {
    let mut scene = SceneGraph::new(4);
    let ground = floor(&mut scene, 0.6);
    let first = dynamic_box(&mut scene, [0.0, 2.0], 0.4, [1.0, 1.0], 1.0, 0.2, 0.6);
    let second = dynamic_box(&mut scene, [1.5, 3.0], -0.5, [1.2, 0.6], 2.0, 0.0, 0.4);
    let mut physics = Scene2dPhysics::build(&scene, 4).unwrap();
    physics.set_angular_velocity(first, 2.0).unwrap();
    physics.set_linear_velocity(second, [-1.0, 0.0]).unwrap();
    physics.set_angular_velocity(second, -4.0).unwrap();
    for _ in 0..8 {
        physics
            .step(&mut scene, [0.0, -9.81], 1.0 / 60.0, 12)
            .unwrap();
    }
    physics.validate_scene_positions(&scene).unwrap();

    let identify = |node: NodeId| {
        (node == first)
            .then(|| ObjectId("first".into()))
            .or_else(|| (node == second).then(|| ObjectId("second".into())))
    };
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "first" => Some(first),
        "second" => Some(second),
        _ => None,
    };
    let saved = physics.checkpoint(identify).unwrap();
    let wire = serde_json::to_value(&saved).unwrap();
    assert_eq!(wire["version"], 3);
    assert_eq!(wire["angular"].as_array().unwrap().len(), 2);
    let entry = &wire["angular"][0];
    assert_eq!(entry["owner"], "first");
    assert_eq!(
        f64::from_bits(entry["angle"].as_u64().unwrap()),
        physics.angular_state(first).unwrap().1
    );
    assert_eq!(
        f64::from_bits(entry["angular_velocity"].as_u64().unwrap()),
        physics.angular_state(first).unwrap().0
    );
    let decoded: Scene2dPhysicsCheckpoint = serde_json::from_value(wire).unwrap();
    assert_eq!(decoded, saved);

    let mut restored = Scene2dPhysics::build(&scene, 4).unwrap();
    restored.restore(&saved, resolve).unwrap();
    assert_eq!(restored.angular_state(first), physics.angular_state(first));
    assert_eq!(
        restored.angular_state(second),
        physics.angular_state(second)
    );
    assert_eq!(restored.body_state(first), physics.body_state(first));
    restored.validate_scene_positions(&scene).unwrap();
    for _ in 0..16 {
        for solver in [&mut physics, &mut restored] {
            solver
                .step(&mut scene, [0.0, -9.81], 1.0 / 60.0, 12)
                .unwrap();
        }
        assert_eq!(
            physics.checkpoint(identify).unwrap(),
            restored.checkpoint(identify).unwrap()
        );
    }
    let _ = ground;
}

#[test]
fn legacy_v1_and_v2_checkpoints_keep_scene_orientation_and_zero_angular_state() {
    let mut scene = SceneGraph::new(4);
    let _ground = floor(&mut scene, 0.6);
    let body = dynamic_box(&mut scene, [0.0, 2.0], 0.5, [1.0, 1.0], 1.0, 0.0, 0.6);
    let mut physics = Scene2dPhysics::build(&scene, 4).unwrap();
    physics.set_angular_velocity(body, 2.0).unwrap();
    for _ in 0..4 {
        physics
            .step(&mut scene, [0.0, -9.81], 1.0 / 60.0, 12)
            .unwrap();
    }
    let identify = |node: NodeId| (node == body).then(|| ObjectId("faller".into()));
    let resolve = |id: &ObjectId| (id.0 == "faller").then_some(body);
    let saved = physics.checkpoint(identify).unwrap();
    let scene_angle = rotation_2d(scene.local(body).unwrap().rotation).unwrap();
    assert!(
        angle_difference(physics.angular_state(body).unwrap().1, scene_angle)
            < SCENE_ANGLE_TOLERANCE
    );

    // Version 2: linear state exact, no angular records -> zero omega and
    // the orientation comes from the rebuilt scene transform.
    let mut wire = serde_json::to_value(&saved).unwrap();
    wire.as_object_mut().unwrap().remove("angular");
    wire["version"] = 2.into();
    let legacy_v2: Scene2dPhysicsCheckpoint = serde_json::from_value(wire).unwrap();
    let mut restored = Scene2dPhysics::build(&scene, 4).unwrap();
    restored.restore(&legacy_v2, resolve).unwrap();
    let (omega, angle) = restored.angular_state(body).unwrap();
    assert_eq!(omega, 0.0);
    assert!((angle - scene_angle).abs() < 1e-9);
    assert_eq!(
        restored.body_state(body).unwrap().0,
        physics.body_state(body).unwrap().0
    );
    restored.validate_scene_positions(&scene).unwrap();

    // Version 1: positions from the rebuilt scene, stored f32 velocity and
    // sleeping flag; zero angular state.
    let legacy_v1: Scene2dPhysicsCheckpoint = serde_json::from_value(serde_json::json!({
        "version": 1,
        "bodies": [{ "owner": "faller", "velocity": [0.25, -0.5], "sleeping": true }]
    }))
    .unwrap();
    let mut restored = Scene2dPhysics::build(&scene, 4).unwrap();
    restored.restore(&legacy_v1, resolve).unwrap();
    let (omega, angle) = restored.angular_state(body).unwrap();
    assert_eq!(omega, 0.0);
    assert!((angle - scene_angle).abs() < 1e-9);
    let (center, velocity) = restored.body_state(body).unwrap();
    assert_eq!(
        center,
        scene
            .local_translation_f64(body)
            .unwrap()
            .truncate()
            .to_array()
    );
    assert_eq!(velocity, [0.25, -0.5]);
    assert_eq!(restored.is_sleeping(body), Some(true));
    restored.validate_scene_positions(&scene).unwrap();

    // Legacy versions must not carry angular records.
    let mut bad = serde_json::to_value(&saved).unwrap();
    bad["version"] = 2.into();
    let bad: Scene2dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
    assert!(restored.restore(&bad, resolve).is_err());
    let bad_v1: Scene2dPhysicsCheckpoint = serde_json::from_value(serde_json::json!({
        "version": 1,
        "bodies": [{ "owner": "faller", "velocity": [0.25, -0.5], "sleeping": true }],
        "angular": [{ "owner": "faller", "angle": 0, "angular_velocity": 0 }]
    }))
    .unwrap();
    assert!(restored.restore(&bad_v1, resolve).is_err());
    assert_eq!(restored.angular_state(body).unwrap().0, 0.0);
}

#[test]
#[allow(clippy::too_many_lines)]
fn checkpoint_tamper_is_rejected_without_changing_state() {
    let mut scene = SceneGraph::new(4);
    let _ground = floor(&mut scene, 0.6);
    let first = dynamic_box(&mut scene, [0.0, 2.0], 0.4, [1.0, 1.0], 1.0, 0.0, 0.6);
    let second = dynamic_box(&mut scene, [1.5, 3.0], -0.5, [1.2, 0.6], 2.0, 0.0, 0.4);
    let mut physics = Scene2dPhysics::build(&scene, 4).unwrap();
    physics.set_angular_velocity(first, 2.0).unwrap();
    physics.set_angular_velocity(second, -4.0).unwrap();
    for _ in 0..5 {
        physics
            .step(&mut scene, [0.0, -9.81], 1.0 / 60.0, 12)
            .unwrap();
    }
    let identify = |node: NodeId| {
        (node == first)
            .then(|| ObjectId("first".into()))
            .or_else(|| (node == second).then(|| ObjectId("second".into())))
    };
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "first" => Some(first),
        "second" => Some(second),
        _ => None,
    };
    let saved = physics.checkpoint(identify).unwrap();
    let mut target = Scene2dPhysics::build(&scene, 4).unwrap();
    target.restore(&saved, resolve).unwrap();
    let before = target.checkpoint(identify).unwrap();
    let wire = serde_json::to_value(&saved).unwrap();

    let cases: Vec<(&str, Box<dyn Fn(&mut serde_json::Value)>)> = vec![
        ("version 4", Box::new(|v| v["version"] = 4.into())),
        ("v2 with angular", Box::new(|v| v["version"] = 2.into())),
        ("v1 with angular", Box::new(|v| v["version"] = 1.into())),
        (
            "missing angular entry",
            Box::new(|v| {
                v["angular"].as_array_mut().unwrap().pop();
            }),
        ),
        (
            "duplicate angular owner",
            Box::new(|v| {
                v["angular"][1]["owner"] = v["angular"][0]["owner"].clone();
            }),
        ),
        (
            "unknown angular owner",
            Box::new(|v| {
                v["angular"][0]["owner"] = "ghost".into();
            }),
        ),
        (
            "nan angle",
            Box::new(|v| {
                v["angular"][0]["angle"] = f64::NAN.to_bits().into();
            }),
        ),
        (
            "nan angular velocity",
            Box::new(|v| {
                v["angular"][0]["angular_velocity"] = f64::NAN.to_bits().into();
            }),
        ),
        (
            "infinite angle",
            Box::new(|v| {
                v["angular"][0]["angle"] = f64::INFINITY.to_bits().into();
            }),
        ),
        (
            "f32-overflow angular velocity",
            Box::new(|v| {
                v["angular"][0]["angular_velocity"] = 1e300_f64.to_bits().into();
            }),
        ),
        (
            "extra angular entry",
            Box::new(|v| {
                let extra = v["angular"][0].clone();
                v["angular"].as_array_mut().unwrap().push(extra);
            }),
        ),
    ];
    for (name, mutate) in cases {
        let mut tampered = wire.clone();
        mutate(&mut tampered);
        let tampered: Scene2dPhysicsCheckpoint =
            serde_json::from_value(tampered).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert!(target.restore(&tampered, resolve).is_err(), "{name}");
        assert_eq!(target.checkpoint(identify).unwrap(), before, "{name}");
    }

    // A finite but scene-inconsistent angle is rejected by the scene check.
    let mut tampered = wire.clone();
    let original_angle = f64::from_bits(tampered["angular"][0]["angle"].as_u64().unwrap());
    tampered["angular"][0]["angle"] = (original_angle + 0.5).to_bits().into();
    let tampered: Scene2dPhysicsCheckpoint = serde_json::from_value(tampered).unwrap();
    target.restore(&tampered, resolve).unwrap();
    assert!(target.validate_scene_positions(&scene).is_err());
    target.restore(&saved, resolve).unwrap();
    target.validate_scene_positions(&scene).unwrap();

    // An edited scene transform no longer matches the staged angle.
    let mut local = scene.local(first).unwrap();
    local.rotation = Quat::from_rotation_z(1.1);
    scene.set_local(first, local).unwrap();
    assert!(target.validate_scene_positions(&scene).is_err());
}

#[test]
#[allow(clippy::too_many_lines)]
fn oriented_queries_cover_rotated_static_and_dynamic_targets() {
    let mut scene = SceneGraph::new(8);
    let diamond = static_box(
        &mut scene,
        [0.0, 0.0],
        std::f32::consts::FRAC_PI_4,
        [2.0, 2.0],
        0.0,
        0.5,
    );
    let slab = static_box(&mut scene, [6.0, 0.0], 0.4, [2.0, 1.0], 0.0, 0.5);
    let spinner = dynamic_box(&mut scene, [0.0, 3.0], 0.7, [1.0, 1.0], 1.0, 0.0, 0.5);
    let physics = Scene2dPhysics::build(&scene, 8).unwrap();
    // f32 scene rotations are read back as f64 angles; use those exact
    // values for the analytic expectations.
    let diamond_angle = rotation_2d(scene.local(diamond).unwrap().rotation).unwrap();
    let slab_angle = rotation_2d(scene.local(slab).unwrap().rotation).unwrap();
    let spinner_angle = rotation_2d(scene.local(spinner).unwrap().rotation).unwrap();
    let diamond_extent = diamond_angle.cos() + diamond_angle.sin();

    // Ray from the right through the rotated slab's centre (the diamond and
    // spinner are both behind it from this direction).
    let hit = physics
        .raycast([10.0, 0.0], [-1.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.owner, Some(slab));
    assert!(
        (hit.distance - (4.0 - 1.0 / slab_angle.cos())).abs() < 1e-9,
        "distance={}",
        hit.distance
    );
    assert!((hit.normal[0] - slab_angle.cos()).abs() < 1e-9);
    assert!((hit.normal[1] - slab_angle.sin()).abs() < 1e-9);

    // Ray through the diamond's left vertex (its extent along world X is
    // cos(angle) + sin(angle) for a unit half-extent square).
    let hit = physics
        .raycast([-5.0, 0.0], [1.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.owner, Some(diamond));
    // The f32-authored 45-degree square is a hair off exact symmetry, so the
    // ray enters one of the two faces meeting at the left vertex.
    assert!(
        (hit.distance - (5.0 - std::f64::consts::SQRT_2)).abs() < 1e-6,
        "distance={}",
        hit.distance
    );
    assert!((hit.normal[0].hypot(hit.normal[1]) - 1.0).abs() < 1e-12);
    assert!(hit.normal[0] < -0.6, "normal={:?}", hit.normal);
    assert!((hit.point[0] + std::f64::consts::SQRT_2).abs() < 1e-6);

    // Ray downward hits the dynamic rotated spinner before the diamond.
    let hit = physics
        .raycast([0.0, 10.0], [0.0, -1.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.owner, Some(spinner));
    assert_eq!(hit.target, Ray2dTarget::Body(spinner));
    let spinner_expected = 7.0 - 0.5 / spinner_angle.cos();
    assert!(
        (hit.distance - spinner_expected).abs() < 1e-9,
        "distance={} expected={spinner_expected}",
        hit.distance
    );
    assert!((hit.normal[0] + spinner_angle.sin()).abs() < 1e-9);
    assert!((hit.normal[1] - spinner_angle.cos()).abs() < 1e-9);

    // A ray above every rotated target misses (the diamond AABB would have
    // contained it at y = 2, but the oriented diamond does not).
    assert!(
        physics
            .raycast([-5.0, 2.0], [1.0, 0.0], 100.0)
            .unwrap()
            .is_none()
    );

    // Overlap: inside the diamond's old AABB but outside the diamond itself.
    assert!(
        physics
            .overlap_box([1.0, 1.0], [0.1, 0.1], 8)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_box([0.9, 0.1], [0.1, 0.1], 8).unwrap(),
        vec![Overlap2dHit {
            target: Ray2dTarget::Static,
            owner: Some(diamond),
        }]
    );
    assert!(
        physics
            .overlap_circle([1.0, 1.0], 0.2, 8)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_circle([1.0, 1.0], 0.5, 8).unwrap(),
        vec![Overlap2dHit {
            target: Ray2dTarget::Static,
            owner: Some(diamond),
        }]
    );
    let dynamic_hits = physics.overlap_box([0.0, 3.0], [0.1, 0.1], 8).unwrap();
    assert_eq!(
        dynamic_hits,
        vec![Overlap2dHit {
            target: Ray2dTarget::Body(spinner),
            owner: Some(spinner),
        }]
    );

    // Sweeping a box and a circle hits the diamond corner first.
    let cast = physics
        .sweep_box([-5.0, 0.0], [0.25, 0.25], [10.0, 0.0])
        .unwrap()
        .unwrap();
    assert_eq!(cast.owner, Some(diamond));
    assert!(
        (cast.fraction - (5.0 - (diamond_extent + 0.25)) / 10.0).abs() < 1e-9,
        "fraction={}",
        cast.fraction
    );
    assert!((cast.normal[0] + 1.0).abs() < 1e-9 && cast.normal[1].abs() < 1e-9);
    assert!((cast.point[0] + diamond_extent).abs() < 1e-9);

    let cast = physics
        .sweep_circle([-5.0, 0.0], 0.5, [10.0, 0.0])
        .unwrap()
        .unwrap();
    assert_eq!(cast.owner, Some(diamond));
    assert!(
        (cast.fraction - (5.0 - (diamond_extent + 0.5)) / 10.0).abs() < 1e-9,
        "fraction={}",
        cast.fraction
    );
    // The circle touches the rotated corner: its normal is radial from the
    // closest target point to the circle centre at impact, and the reported
    // point is exactly one radius away.
    let impact_center = [-5.0 + 10.0 * cast.fraction, 0.0];
    let radial = [
        impact_center[0] - cast.point[0],
        impact_center[1] - cast.point[1],
    ];
    assert!(
        (radial[0].hypot(radial[1]) - 0.5).abs() < 1e-9,
        "radial={radial:?}"
    );
    assert!((cast.normal[0] - radial[0] / 0.5).abs() < 1e-9);
    assert!((cast.normal[1] - radial[1] / 0.5).abs() < 1e-9);
    assert!((cast.point[0] + diamond_extent).abs() < 1e-6);

    // Sweeping at y = 2 clears both rotated static shapes.
    assert!(
        physics
            .sweep_box([-5.0, 2.0], [0.25, 0.25], [10.0, 0.0])
            .unwrap()
            .is_none()
    );
    assert!(
        physics
            .sweep_circle([-5.0, 2.0], 0.25, [10.0, 0.0])
            .unwrap()
            .is_none()
    );

    // The dynamic oriented target is sampled by sweeps as well.
    let cast = physics
        .sweep_box([-5.0, 3.0], [0.2, 0.2], [10.0, 0.0])
        .unwrap()
        .unwrap();
    assert_eq!(cast.owner, Some(spinner));
    assert!(
        (cast.point[0] + 0.5 * (spinner_angle.cos() + spinner_angle.sin())).abs() < 1e-9,
        "point={:?}",
        cast.point
    );
    assert!(
        (cast.point[1] - (3.0 + 0.5 * (spinner_angle.cos() - spinner_angle.sin()))).abs() < 1e-9,
        "point={:?}",
        cast.point
    );
    assert!((cast.normal[0] + 1.0).abs() < 1e-9 && cast.normal[1].abs() < 1e-9);
}

#[test]
fn precise_root_translation_survives_orientation_publishing() {
    let mut scene = SceneGraph::new(1);
    let body = dynamic_box(&mut scene, [0.0, 2.0], 0.2, [1.0, 1.0], 1.0, 0.0, 0.5);
    let center = glam::DVec3::new(100_000_000.125, 3.0, 8_000_000.75);
    scene.set_precise_translation(body, center).unwrap();
    let mut physics = Scene2dPhysics::build(&scene, 2).unwrap();
    physics.set_angular_velocity(body, 2.0).unwrap();
    for _ in 0..5 {
        physics.step(&mut scene, [0.0; 2], 1.0 / 60.0, 4).unwrap();
    }
    assert_eq!(scene.local_translation_f64(body).unwrap(), center);
    assert!(scene.precise_translation_bits(body).unwrap().is_some());
    assert!(
        scene
            .local(body)
            .unwrap()
            .rotation
            .angle_between(Quat::IDENTITY)
            .abs()
            > 1e-2
    );
    physics.validate_scene_positions(&scene).unwrap();
}

#[test]
fn sync_from_scene_and_rebind_preserve_angular_state() {
    let mut scene = SceneGraph::new(4);
    let _ground = floor(&mut scene, 0.6);
    let first = dynamic_box(&mut scene, [0.0, 2.0], 0.2, [1.0, 1.0], 1.0, 0.0, 0.5);
    let second = dynamic_box(&mut scene, [2.0, 2.0], -0.2, [1.0, 1.0], 1.0, 0.0, 0.5);
    let mut physics = Scene2dPhysics::build(&scene, 4).unwrap();
    physics.set_angular_velocity(first, 2.0).unwrap();
    physics.set_linear_velocity(second, [1.0, 0.0]).unwrap();
    for _ in 0..3 {
        physics
            .step(&mut scene, [0.0, -9.81], 1.0 / 60.0, 8)
            .unwrap();
    }
    let (_, before_angle) = physics.angular_state(first).unwrap();

    // Authored rotation is re-read by sync_from_scene while angular
    // velocity is kept.
    let mut local = scene.local(first).unwrap();
    local.rotation = Quat::from_rotation_z(0.45);
    scene.set_local(first, local).unwrap();
    physics.sync_from_scene(&scene).unwrap();
    let (omega, angle) = physics.angular_state(first).unwrap();
    assert_eq!(omega, 2.0);
    assert!((angle - 0.45).abs() < 1e-6, "angle={angle}");

    // Rebind after a topology change carries angular state for unchanged
    // owners (same component revision and pose).
    let carried_second = physics.body_state(second).unwrap();
    let (carried_omega, _) = physics.angular_state(second).unwrap();
    let extra = dynamic_box(&mut scene, [4.0, 2.0], 0.1, [1.0, 1.0], 1.0, 0.0, 0.5);
    crate::synchronize_rigid_bodies(&scene, Some(&mut physics), None, |_| None).unwrap();
    assert_eq!(physics.angular_state(second).unwrap().0, carried_omega);
    assert_eq!(physics.body_state(second).unwrap(), carried_second);
    assert!(physics.angular_state(extra).is_some());
    assert_eq!(physics.angular_state(extra).unwrap().0, 0.0);
    let _ = (before_angle, first);
}

#[test]
fn oriented_ownership_conflicts_are_rejected() {
    let mut scene = SceneGraph::new(2);
    let node = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(node, rigid([1.0, 1.0], 1.0, 0.0, 0.5))
        .unwrap();
    scene
        .insert_component(
            node,
            StaticBody2D {
                size: [1.0, 1.0],
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    assert!(Scene2dPhysics::build(&scene, 4).is_err());

    let mut scene = SceneGraph::new(2);
    let node = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(node, rigid([1.0, 1.0], 1.0, 0.0, 0.5))
        .unwrap();
    scene
        .insert_component(
            node,
            crate::RigidBody3D {
                size: [1.0; 3],
                mass: 1.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    assert!(Scene2dPhysics::build(&scene, 4).is_err());
}
