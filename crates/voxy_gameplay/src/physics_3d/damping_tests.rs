//! Tests for Unity `Rigidbody.drag` / `angularDrag` parity (`RigidDamping3D`).
use super::*;
use crate::{KinematicBody, PhysicsJoint, PhysicsJointKind};

fn box_body() -> RigidBody3D {
    RigidBody3D {
        size: [1.0; 3],
        mass: 1.0,
        restitution: 0.0,
        friction: 0.5,
    }
}

fn spawn_box(scene: &mut SceneGraph, center: [f32; 3]) -> NodeId {
    let node = scene.spawn(None, body_transform_3d(center)).unwrap();
    scene.insert_component(node, box_body()).unwrap();
    node
}

fn spawn_sphere(scene: &mut SceneGraph, center: [f32; 3]) -> NodeId {
    let node = scene.spawn(None, body_transform_3d(center)).unwrap();
    scene
        .insert_component(
            node,
            RigidSphere3D {
                radius: 0.5,
                mass: 1.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    node
}

fn spawn_capsule(scene: &mut SceneGraph, center: [f32; 3], rotation: Quat) -> NodeId {
    let mut local = body_transform_3d(center);
    local.rotation = rotation;
    let node = scene.spawn(None, local).unwrap();
    scene
        .insert_component(
            node,
            RigidCapsule3D {
                radius: 0.3,
                half_height: 0.5,
                mass: 1.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    node
}

fn spawn_composite(scene: &mut SceneGraph, center: [f32; 3], rotation: Quat) -> NodeId {
    let mut local = body_transform_3d(center);
    local.rotation = rotation;
    let node = scene.spawn(None, local).unwrap();
    scene
        .insert_component(
            node,
            RigidComposite3D {
                parts: vec![
                    CompositePart3D {
                        center: [-0.5, 0.0, 0.0],
                        size: [1.0; 3],
                        ..Default::default()
                    },
                    CompositePart3D {
                        center: [0.5, 0.0, 0.0],
                        size: [1.0; 3],
                        ..Default::default()
                    },
                ],
                mass: 2.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    node
}

fn spawn_extended_composite(scene: &mut SceneGraph, center: [f32; 3]) -> NodeId {
    let node = scene.spawn(None, body_transform_3d(center)).unwrap();
    scene
        .insert_component(
            node,
            RigidComposite3D {
                parts: vec![
                    CompositePart3D {
                        center: [-0.4, 0.0, 0.0],
                        size: [0.6; 3],
                        ..Default::default()
                    },
                    CompositePart3D {
                        center: [0.4, 0.0, 0.0],
                        shape: CompositePartShape3D::Capsule,
                        radius: 0.25,
                        half_height: 0.5,
                        ..Default::default()
                    },
                ],
                mass: 2.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    node
}

fn add_damping(scene: &mut SceneGraph, owner: NodeId, linear: f32, angular: f32) {
    scene
        .insert_component(
            owner,
            RigidDamping3D {
                linear_damping: linear,
                angular_damping: angular,
            },
        )
        .unwrap();
}

fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "expected {expected} within {tolerance} of {actual}"
    );
}

fn flat_floor_mesh(scene: &mut SceneGraph) -> NodeId {
    let owner = scene.spawn(None, body_transform_3d([0.0; 3])).unwrap();
    scene
        .insert_component(
            owner,
            TriangleMesh3D {
                triangles: vec![
                    [[-5.0, 0.0, -5.0], [5.0, 0.0, -5.0], [5.0, 0.0, 5.0]],
                    [[-5.0, 0.0, -5.0], [5.0, 0.0, 5.0], [-5.0, 0.0, 5.0]],
                ],
            },
        )
        .unwrap();
    owner
}

#[test]
fn serde_defaults_bounds_and_unknown_fields() {
    let zero: RigidDamping3D = serde_json::from_str("{}").unwrap();
    assert_eq!(zero, RigidDamping3D::default());
    assert_eq!(zero.linear_damping, 0.0);
    assert_eq!(zero.angular_damping, 0.0);
    let partial: RigidDamping3D = serde_json::from_str(r#"{"linear_damping":1.5}"#).unwrap();
    assert_eq!(partial.linear_damping, 1.5);
    assert_eq!(partial.angular_damping, 0.0);
    let both: RigidDamping3D =
        serde_json::from_str(r#"{"linear_damping":0.25,"angular_damping":2.0}"#).unwrap();
    assert_eq!(both.linear_damping, 0.25);
    assert_eq!(both.angular_damping, 2.0);
    assert!(serde_json::from_str::<RigidDamping3D>(r#"{"linear_damping":0.1,"extra":1}"#).is_err());
    assert!(serde_json::from_str::<RigidDamping3D>(r#"{"linearDamping":0.1}"#).is_err());
    assert_eq!(
        serde_json::to_value(RigidDamping3D::default()).unwrap(),
        serde_json::json!({"linear_damping": 0.0, "angular_damping": 0.0})
    );
    assert_eq!(MAX_RIGID_DAMPING_3D, 100.0);
    for good in [0.0, 0.5, 100.0] {
        assert!(
            RigidDamping3D {
                linear_damping: good,
                angular_damping: good,
            }
            .valid()
        );
    }
    for bad in [-0.01, 100.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(
            !RigidDamping3D {
                linear_damping: bad,
                angular_damping: 0.0,
            }
            .valid()
        );
        assert!(
            !RigidDamping3D {
                linear_damping: 0.0,
                angular_damping: bad,
            }
            .valid()
        );
    }
}

#[test]
fn validation_requires_dynamic_owner_and_validates_inactive_descriptors() {
    // A valid dynamic-owner descriptor passes both preflight and build.
    let mut valid = SceneGraph::new(8);
    let valid_owner = spawn_box(&mut valid, [0.0, 2.0, 0.0]);
    add_damping(&mut valid, valid_owner, 1.0, 0.5);
    assert!(crate::validate_authoring_game_descriptors(&valid, 8).is_ok());
    assert!(crate::validate_game_descriptors(&valid, 8).is_ok());
    assert!(Scene3dPhysics::build(&valid, 8).is_ok());

    // Descriptor bounds on an otherwise valid dynamic owner are rejected by
    // both the runtime build and the authoring preflight.
    for bad in [-0.5, 100.5, f32::NAN] {
        let mut scene = SceneGraph::new(8);
        let node = spawn_box(&mut scene, [0.0, 2.0, 0.0]);
        add_damping(&mut scene, node, bad, 0.0);
        let error = Scene3dPhysics::build(&scene, 8).unwrap_err().to_string();
        assert!(
            error.contains("invalid game.rigid-damping-3d.v1 descriptor"),
            "{error}"
        );
        let error = crate::validate_authoring_game_descriptors(&scene, 8)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("invalid game.rigid-damping-3d.v1 descriptor"),
            "{error}"
        );
    }

    // Static, kinematic and empty owners are rejected.
    let mut scene = SceneGraph::new(8);
    let fixed = scene.spawn(None, body_transform_3d([0.0; 3])).unwrap();
    scene
        .insert_component(
            fixed,
            StaticBody3D {
                size: [2.0; 3],
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    add_damping(&mut scene, fixed, 1.0, 1.0);
    let error = Scene3dPhysics::build(&scene, 8).unwrap_err().to_string();
    assert!(
        error.contains("same-owner dynamic 3D rigid body"),
        "{error}"
    );
    assert!(error.contains("game.rigid-damping-3d.v1"), "{error}");
    let error = crate::validate_authoring_game_descriptors(&scene, 8)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("same-owner dynamic 3D rigid body"),
        "{error}"
    );

    let mut scene = SceneGraph::new(8);
    let kin = scene.spawn(None, body_transform_3d([0.0; 3])).unwrap();
    scene
        .insert_component(
            kin,
            KinematicBody {
                velocity_m_s: [1.0, 0.0, 0.0],
            },
        )
        .unwrap();
    add_damping(&mut scene, kin, 1.0, 0.0);
    let error = Scene3dPhysics::build(&scene, 8).unwrap_err().to_string();
    assert!(
        error.contains("same-owner dynamic 3D rigid body"),
        "{error}"
    );

    let mut scene = SceneGraph::new(8);
    let empty = scene.spawn(None, body_transform_3d([0.0; 3])).unwrap();
    add_damping(&mut scene, empty, 1.0, 0.0);
    let error = Scene3dPhysics::build(&scene, 8).unwrap_err().to_string();
    assert!(
        error.contains("same-owner dynamic 3D rigid body"),
        "{error}"
    );

    // Validation covers inactive nodes: an invalid descriptor or invalid owner
    // still fails, while a valid inactive damping owner builds and is ignored.
    let mut scene = SceneGraph::new(8);
    let hidden = spawn_box(&mut scene, [0.0, 2.0, 0.0]);
    scene.set_active(hidden, false).unwrap();
    add_damping(&mut scene, hidden, 1.0, 0.0);
    assert!(Scene3dPhysics::build(&scene, 8).is_ok());

    scene
        .component_mut::<RigidDamping3D>(hidden)
        .unwrap()
        .unwrap()
        .linear_damping = f32::NAN;
    assert!(Scene3dPhysics::build(&scene, 8).is_err());

    let mut scene = SceneGraph::new(8);
    let hidden_fixed = scene.spawn(None, body_transform_3d([0.0; 3])).unwrap();
    scene
        .insert_component(
            hidden_fixed,
            StaticBody3D {
                size: [1.0; 3],
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    scene.set_active(hidden_fixed, false).unwrap();
    add_damping(&mut scene, hidden_fixed, 1.0, 0.0);
    assert!(Scene3dPhysics::build(&scene, 8).is_err());
}

#[test]
fn every_dynamic_body_kind_accepts_damping() {
    let mut scene = SceneGraph::new(16);
    let box_node = spawn_box(&mut scene, [0.0, 2.0, 0.0]);
    let sphere = spawn_sphere(&mut scene, [3.0, 2.0, 0.0]);
    let capsule = spawn_capsule(&mut scene, [6.0, 2.0, 0.0], Quat::IDENTITY);
    let composite = spawn_composite(&mut scene, [9.0, 2.0, 0.0], Quat::IDENTITY);
    let extended = spawn_extended_composite(&mut scene, [12.0, 2.0, 0.0]);
    for node in [box_node, sphere, capsule, composite, extended] {
        add_damping(&mut scene, node, 1.0, 0.5);
    }
    let mut physics = Scene3dPhysics::build(&scene, 16).unwrap();
    for node in [box_node, sphere, capsule] {
        assert!(physics.set_linear_velocity(node, [2.0, 0.0, 0.0]).unwrap());
    }
    for node in [composite, extended] {
        assert!(physics.set_linear_velocity(node, [2.0, 0.0, 0.0]).unwrap());
    }
    physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    let factor = (-(f64::from(1.0_f32)) / 60.0).exp();
    assert_close(
        physics.body_state(box_node).unwrap().1[0],
        2.0 * factor,
        1e-12,
    );
    assert_close(
        physics.sphere_state(sphere).unwrap().1[0],
        2.0 * factor,
        1e-12,
    );
    assert_close(
        physics.capsule_state(capsule).unwrap().1[0],
        2.0 * factor,
        1e-12,
    );
    assert_close(
        physics.composite_state(composite).unwrap().1[0],
        2.0 * factor,
        1e-12,
    );
    assert_close(
        physics.composite_state(extended).unwrap().1[0],
        2.0 * factor,
        1e-12,
    );
}

#[test]
fn legacy_box_horizontal_velocity_decays_exactly() {
    let mut scene = SceneGraph::new(8);
    let node = spawn_box(&mut scene, [0.0, 2.0, 0.0]);
    add_damping(&mut scene, node, 1.5, 0.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics.set_linear_velocity(node, [4.0, 0.0, 0.0]).unwrap();
    let dt: f64 = 1.0 / 60.0;
    physics.step(&mut scene, [0.0; 3], dt, 8).unwrap();
    let (center, velocity, _) = physics.body_state(node).unwrap();
    let expected = 4.0 * (-1.5 * dt).exp();
    assert_close(velocity[0], expected, 1e-12);
    assert_close(velocity[1], 0.0, 0.0);
    assert_close(velocity[2], 0.0, 0.0);
    // Damping runs before solving, so the free body integrates the damped
    // velocity for this step.
    assert_close(center[0], expected * dt, 1e-9);
    assert_close(center[1], 2.0, 1e-12);
}

#[test]
fn box_damping_applies_before_gravity_acceleration() {
    let dt: f64 = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let k = 2.0_f64;
    let factor = (-k * dt).exp();
    let mut scene = SceneGraph::new(8);
    let node = spawn_box(&mut scene, [0.0, 2.0, 0.0]);
    add_damping(&mut scene, node, 2.0, 0.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics.step(&mut scene, gravity, dt, 8).unwrap();
    let v1 = physics.body_state(node).unwrap().1;
    // v0 = 0: damping of the zero velocity changes nothing and gravity still
    // accelerates during this step.
    assert_close(v1[1], gravity[1] * dt, 1e-12);
    physics.step(&mut scene, gravity, dt, 8).unwrap();
    let v2 = physics.body_state(node).unwrap().1;
    assert_close(v2[1], v1[1] * factor + gravity[1] * dt, 1e-12);
    physics.step(&mut scene, gravity, dt, 8).unwrap();
    let v3 = physics.body_state(node).unwrap().1;
    assert_close(v3[1], v2[1] * factor + gravity[1] * dt, 1e-12);
}

#[test]
fn sphere_linear_and_angular_damping() {
    let dt: f64 = 1.0 / 60.0;
    let mut scene = SceneGraph::new(8);
    let node = spawn_sphere(&mut scene, [0.0, 2.0, 0.0]);
    add_damping(&mut scene, node, 0.75, 1.25);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics.set_linear_velocity(node, [3.0, 0.0, 0.0]).unwrap();
    physics.set_angular_velocity(node, [0.0, 4.0, 0.0]).unwrap();
    physics.step(&mut scene, [0.0; 3], dt, 8).unwrap();
    let velocity = physics.sphere_state(node).unwrap().1;
    assert_close(velocity[0], 3.0 * (-0.75 * dt).exp(), 1e-12);
    let (omega, _) = physics.angular_state(node).unwrap();
    assert_close(omega[1], 4.0 * (-1.25 * dt).exp(), 1e-12);
    assert_close(omega[0], 0.0, 0.0);
    physics.step(&mut scene, [0.0; 3], dt, 8).unwrap();
    let velocity = physics.sphere_state(node).unwrap().1;
    assert_close(velocity[0], 3.0 * (-0.75 * 2.0 * dt).exp(), 1e-12);
    let (omega, _) = physics.angular_state(node).unwrap();
    assert_close(omega[1], 4.0 * (-1.25 * 2.0 * dt).exp(), 1e-12);
}

#[test]
fn capsule_linear_damping_covers_legacy_and_oriented_paths() {
    let dt: f64 = 1.0 / 60.0;
    let factor = (-f64::from(0.8_f32) * dt).exp();

    // Vertical, identity capsule: legacy mixed solver.
    let mut scene = SceneGraph::new(8);
    let node = spawn_capsule(&mut scene, [0.0, 2.0, 0.0], Quat::IDENTITY);
    add_damping(&mut scene, node, 0.8, 0.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics.set_linear_velocity(node, [2.5, 0.0, 0.0]).unwrap();
    physics.step(&mut scene, [0.0; 3], dt, 8).unwrap();
    assert_close(
        physics.capsule_state(node).unwrap().1[0],
        2.5 * factor,
        1e-12,
    );

    // Tilted capsule with angular velocity: oriented capsule solver.
    let mut scene = SceneGraph::new(8);
    let node = spawn_capsule(&mut scene, [0.0, 2.0, 0.0], Quat::from_rotation_z(0.4));
    add_damping(&mut scene, node, 0.8, 1.1);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics.set_linear_velocity(node, [2.5, 0.0, 0.0]).unwrap();
    physics.set_angular_velocity(node, [0.0, 3.0, 0.0]).unwrap();
    physics.step(&mut scene, [0.0; 3], dt, 8).unwrap();
    assert_close(
        physics.capsule_state(node).unwrap().1[0],
        2.5 * factor,
        1e-12,
    );
    let (omega, _) = physics.angular_state(node).unwrap();
    assert_close(omega[1], 3.0 * (-f64::from(1.1_f32) * dt).exp(), 1e-12);
}

#[test]
fn oriented_box_and_identity_composite_angular_damping() {
    let dt: f64 = 1.0 / 60.0;
    let linear = (-f64::from(1.1_f32) * dt).exp();
    let angular = (-f64::from(0.9_f32) * dt).exp();

    // Rotated single box selects the oriented box/sphere/capsule solver.
    let mut scene = SceneGraph::new(8);
    let mut local = body_transform_3d([0.0, 2.0, 0.0]);
    local.rotation = Quat::from_rotation_z(0.5);
    let node = scene.spawn(None, local).unwrap();
    scene.insert_component(node, box_body()).unwrap();
    add_damping(&mut scene, node, 1.1, 0.9);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics.set_linear_velocity(node, [3.0, 0.0, 0.0]).unwrap();
    physics.set_angular_velocity(node, [0.0, 5.0, 0.0]).unwrap();
    physics.step(&mut scene, [0.0; 3], dt, 8).unwrap();
    assert_close(physics.body_state(node).unwrap().1[0], 3.0 * linear, 1e-12);
    let (omega, _) = physics.angular_state(node).unwrap();
    assert_close(omega[1], 5.0 * angular, 1e-12);

    // Identity box composite: angular command enters the composite-oriented
    // solver and damping must apply once to the shared part velocity.
    let mut scene = SceneGraph::new(8);
    let node = spawn_composite(&mut scene, [0.0, 2.0, 0.0], Quat::IDENTITY);
    add_damping(&mut scene, node, 1.1, 0.9);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics.set_linear_velocity(node, [3.0, 0.0, 0.0]).unwrap();
    physics.set_angular_velocity(node, [0.0, 5.0, 0.0]).unwrap();
    physics.step(&mut scene, [0.0; 3], dt, 8).unwrap();
    assert_close(
        physics.composite_state(node).unwrap().1[0],
        3.0 * linear,
        1e-12,
    );
    let (omega, _) = physics.angular_state(node).unwrap();
    assert_close(omega[1], 5.0 * angular, 1e-12);
}

#[test]
fn extended_composite_damping_uses_group_state_once() {
    let dt: f64 = 1.0 / 60.0;
    let linear = (-f64::from(0.6_f32) * dt).exp();
    let angular = (-f64::from(1.4_f32) * dt).exp();
    let mut scene = SceneGraph::new(8);
    let node = spawn_extended_composite(&mut scene, [0.0, 2.0, 0.0]);
    add_damping(&mut scene, node, 0.6, 1.4);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics.set_linear_velocity(node, [2.0, 0.0, 0.0]).unwrap();
    physics.set_angular_velocity(node, [0.0, 3.0, 0.0]).unwrap();
    physics.step(&mut scene, [0.0; 3], dt, 8).unwrap();
    assert_close(
        physics.composite_state(node).unwrap().1[0],
        2.0 * linear,
        1e-12,
    );
    let (omega, _) = physics.angular_state(node).unwrap();
    assert_close(omega[1], 3.0 * angular, 1e-12);
    // A second step applies the factor exactly once more.
    physics.step(&mut scene, [0.0; 3], dt, 8).unwrap();
    assert_close(
        physics.composite_state(node).unwrap().1[0],
        2.0 * linear * linear,
        1e-12,
    );
    let (omega, _) = physics.angular_state(node).unwrap();
    assert_close(omega[1], 3.0 * angular * angular, 1e-12);
}

#[test]
fn zero_damping_is_bit_exact_legacy() {
    let mut plain = SceneGraph::new(8);
    let mut damped = SceneGraph::new(8);
    let build_scene = |scene: &mut SceneGraph| -> NodeId { spawn_box(scene, [0.0, 4.0, 0.0]) };
    let a = build_scene(&mut plain);
    let b = build_scene(&mut damped);
    add_damping(&mut damped, b, 0.0, 0.0);
    let mut a_physics = Scene3dPhysics::build(&plain, 8).unwrap();
    let mut b_physics = Scene3dPhysics::build(&damped, 8).unwrap();
    for _ in 0..120 {
        a_physics
            .step(&mut plain, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
        b_physics
            .step(&mut damped, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
        assert_eq!(a_physics.body_state(a), b_physics.body_state(b));
        assert_eq!(
            plain.local(a).unwrap().translation,
            damped.local(b).unwrap().translation
        );
    }
    let a_wire = serde_json::to_string(
        &a_physics
            .checkpoint(|_| Some(ObjectId("body".into())))
            .unwrap(),
    )
    .unwrap();
    let b_wire = serde_json::to_string(
        &b_physics
            .checkpoint(|_| Some(ObjectId("body".into())))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(a_wire, b_wire);
    assert!(!a_wire.contains("damping"));
    assert!(!b_wire.contains("damping"));
}

#[test]
fn sleeping_body_stays_asleep_with_damping() {
    let mut scene = SceneGraph::new(8);
    let floor = scene
        .spawn(None, body_transform_3d([0.0, -0.5, 0.0]))
        .unwrap();
    scene
        .insert_component(
            floor,
            StaticBody3D {
                size: [10.0, 1.0, 10.0],
                restitution: 0.0,
                friction: 0.8,
            },
        )
        .unwrap();
    let node = spawn_box(&mut scene, [0.0, 2.0, 0.0]);
    add_damping(&mut scene, node, 2.0, 1.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    let mut slept = false;
    for _ in 0..600 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
        if physics.is_sleeping(node) == Some(true) {
            slept = true;
            break;
        }
    }
    assert!(slept, "damped resting box should reach sleep");
    let rest = physics.body_state(node).unwrap();
    assert_close(rest.1[1], 0.0, 0.0);
    let center = rest.0;
    for _ in 0..30 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
        assert_eq!(physics.is_sleeping(node), Some(true));
    }
    assert_eq!(physics.body_state(node).unwrap().0, center);
}

#[test]
fn two_owners_have_independent_damping_and_removal_stops_it() {
    let dt: f64 = 1.0 / 60.0;
    let mut scene = SceneGraph::new(8);
    let heavy = spawn_box(&mut scene, [0.0, 2.0, 0.0]);
    let light = spawn_box(&mut scene, [3.0, 2.0, 0.0]);
    add_damping(&mut scene, heavy, 2.0, 0.0);
    add_damping(&mut scene, light, 0.25, 0.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics.set_linear_velocity(heavy, [4.0, 0.0, 0.0]).unwrap();
    physics.set_linear_velocity(light, [4.0, 0.0, 0.0]).unwrap();
    physics.step(&mut scene, [0.0; 3], dt, 8).unwrap();
    assert_close(
        physics.body_state(heavy).unwrap().1[0],
        4.0 * (-2.0 * dt).exp(),
        1e-12,
    );
    assert_close(
        physics.body_state(light).unwrap().1[0],
        4.0 * (-0.25 * dt).exp(),
        1e-12,
    );
    let before = physics.body_state(light).unwrap().1[0];

    // Removing the scene-side component stops damping on the next step.
    scene.remove_component::<RigidDamping3D>(light).unwrap();
    physics.step(&mut scene, [0.0; 3], dt, 8).unwrap();
    assert_close(physics.body_state(light).unwrap().1[0], before, 1e-12);
    // The other owner keeps its damping.
    assert_close(
        physics.body_state(heavy).unwrap().1[0],
        4.0 * (-2.0 * dt).exp() * (-2.0 * dt).exp(),
        1e-12,
    );

    // Editing a value through the scene graph also takes effect immediately.
    scene
        .component_mut::<RigidDamping3D>(heavy)
        .unwrap()
        .unwrap()
        .linear_damping = 0.0;
    let before = physics.body_state(heavy).unwrap().1[0];
    physics.step(&mut scene, [0.0; 3], dt, 8).unwrap();
    assert_close(physics.body_state(heavy).unwrap().1[0], before, 1e-12);
}

#[test]
fn damping_applies_once_per_step_not_per_iteration() {
    let dt: f64 = 0.1;
    let expected = 4.0 * (-1.25 * dt).exp();
    for iterations in [1, 4, 16] {
        let mut scene = SceneGraph::new(8);
        let node = spawn_box(&mut scene, [0.0, 2.0, 0.0]);
        add_damping(&mut scene, node, 1.25, 0.0);
        let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
        physics.set_linear_velocity(node, [4.0, 0.0, 0.0]).unwrap();
        physics.step(&mut scene, [0.0; 3], dt, iterations).unwrap();
        assert_close(physics.body_state(node).unwrap().1[0], expected, 1e-12);
    }

    // Ten small steps match one step of the same total duration (the factor is
    // applied once per step, not per solver iteration).
    let mut scene = SceneGraph::new(8);
    let node = spawn_box(&mut scene, [0.0, 2.0, 0.0]);
    add_damping(&mut scene, node, 1.25, 0.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics.set_linear_velocity(node, [4.0, 0.0, 0.0]).unwrap();
    for _ in 0..10 {
        physics.step(&mut scene, [0.0; 3], 0.01, 8).unwrap();
    }
    assert_close(physics.body_state(node).unwrap().1[0], expected, 1e-9);
}

#[test]
fn damping_continuation_matches_across_checkpoint() {
    let dt: f64 = 1.0 / 60.0;
    let mut scene = SceneGraph::new(8);
    let box_node = spawn_box(&mut scene, [0.0, 2.0, 0.0]);
    let sphere = spawn_sphere(&mut scene, [3.0, 2.0, 0.0]);
    let composite = spawn_extended_composite(&mut scene, [6.0, 2.0, 0.0]);
    add_damping(&mut scene, box_node, 0.8, 0.4);
    add_damping(&mut scene, sphere, 0.5, 1.3);
    add_damping(&mut scene, composite, 1.1, 0.7);
    let mut before = Scene3dPhysics::build(&scene, 16).unwrap();
    before
        .set_linear_velocity(box_node, [2.0, 0.5, 0.0])
        .unwrap();
    before
        .set_linear_velocity(sphere, [1.0, 0.25, 0.0])
        .unwrap();
    before
        .set_linear_velocity(composite, [0.75, 0.0, 0.0])
        .unwrap();
    before
        .set_angular_velocity(sphere, [0.0, 2.0, 0.0])
        .unwrap();
    before
        .set_angular_velocity(composite, [0.0, 1.5, 0.0])
        .unwrap();
    for _ in 0..20 {
        before.step(&mut scene, [0.0, -9.81, 0.0], dt, 8).unwrap();
    }
    let identity = |node: NodeId| -> Option<ObjectId> {
        if node == box_node {
            Some(ObjectId("box".into()))
        } else if node == sphere {
            Some(ObjectId("sphere".into()))
        } else if node == composite {
            Some(ObjectId("composite".into()))
        } else {
            None
        }
    };
    let resolve = |id: &ObjectId| -> Option<NodeId> {
        match id.0.as_str() {
            "box" => Some(box_node),
            "sphere" => Some(sphere),
            "composite" => Some(composite),
            _ => None,
        }
    };
    let saved = before.checkpoint(identity).unwrap();
    let mut after = Scene3dPhysics::build(&scene, 16).unwrap();
    after.restore(&saved, resolve).unwrap();
    for node in [box_node, sphere, composite] {
        assert_eq!(before.body_state(node), after.body_state(node));
    }
    for step in 0..30 {
        before.step(&mut scene, [0.0, -9.81, 0.0], dt, 8).unwrap();
        after.step(&mut scene, [0.0, -9.81, 0.0], dt, 8).unwrap();
        assert_eq!(
            before.checkpoint(identity).unwrap(),
            after.checkpoint(identity).unwrap(),
            "checkpoint diverged at continuation step {step}"
        );
    }
}

#[test]
fn mesh_scene_damping_covers_legacy_and_oriented_paths() {
    let dt: f64 = 1.0 / 60.0;
    let linear = (-f64::from(1.0_f32) * dt).exp();

    // Identity box on a mesh keeps the legacy mixed path; damping still runs.
    let mut scene = SceneGraph::new(8);
    flat_floor_mesh(&mut scene);
    let node = spawn_box(&mut scene, [0.0, 4.0, 0.0]);
    add_damping(&mut scene, node, 1.0, 0.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics.set_linear_velocity(node, [2.0, 0.0, 0.0]).unwrap();
    physics.step(&mut scene, [0.0; 3], dt, 8).unwrap();
    assert_close(physics.body_state(node).unwrap().1[0], 2.0 * linear, 1e-12);

    // An angular command enters the oriented mesh path; both linear and angular
    // damping apply exactly once there as well.
    let mut scene = SceneGraph::new(8);
    flat_floor_mesh(&mut scene);
    let node = spawn_box(&mut scene, [0.0, 4.0, 0.0]);
    add_damping(&mut scene, node, 1.0, 0.8);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics.set_linear_velocity(node, [2.0, 0.0, 0.0]).unwrap();
    physics.set_angular_velocity(node, [0.0, 3.0, 0.0]).unwrap();
    physics.step(&mut scene, [0.0; 3], dt, 8).unwrap();
    assert_close(physics.body_state(node).unwrap().1[0], 2.0 * linear, 1e-12);
    let (omega, _) = physics.angular_state(node).unwrap();
    assert_close(omega[1], 3.0 * (-f64::from(0.8_f32) * dt).exp(), 1e-12);
}

#[test]
fn invalid_timestep_behaviour_is_unchanged_with_damping() {
    let dt: f64 = 1.0 / 60.0;
    let mut scene = SceneGraph::new(8);
    let node = spawn_box(&mut scene, [0.0, 2.0, 0.0]);
    add_damping(&mut scene, node, 2.0, 1.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics.set_linear_velocity(node, [3.0, 0.0, 0.0]).unwrap();
    let before = physics.body_state(node).unwrap();
    for bad_dt in [0.0, -dt, 1.5, f64::NAN, f64::INFINITY] {
        let error = physics.step(&mut scene, [0.0; 3], bad_dt, 8).unwrap_err();
        assert!(error.to_string().contains("invalid 3D step"), "{error}");
        assert_eq!(physics.body_state(node).unwrap(), before);
    }
    // The valid timestep still damps normally afterwards.
    physics.step(&mut scene, [0.0; 3], dt, 8).unwrap();
    assert_close(
        physics.body_state(node).unwrap().1[0],
        3.0 * (-2.0 * dt).exp(),
        1e-12,
    );
}

#[test]
fn oriented_joint_scene_damps_a_dynamic_bystander_once() {
    let dt: f64 = 1.0 / 60.0;
    let mut scene = SceneGraph::new(8);
    let anchor = scene.spawn(None, body_transform_3d([0.0; 3])).unwrap();
    let owner = spawn_box(&mut scene, [0.0, -1.0, 0.0]);
    scene
        .insert_component(
            owner,
            PhysicsJoint {
                target: ObjectId("anchor".into()),
                target_anchor: [0.0; 3],
                local_anchor: [0.0, 1.0, 0.0],
                kind: PhysicsJointKind::Hinge {
                    axis: [0.0, 0.0, 1.0],
                    min_angle_rad: -0.4,
                    max_angle_rad: 0.4,
                    motor_target_velocity: 0.0,
                    motor_max_torque: 0.0,
                },
            },
        )
        .unwrap();
    let bystander = spawn_box(&mut scene, [10.0, 2.0, 0.0]);
    add_damping(&mut scene, owner, 0.9, 0.6);
    add_damping(&mut scene, bystander, 0.9, 0.6);
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 8, |id| {
        (id == &ObjectId("anchor".into())).then_some(anchor)
    })
    .unwrap();
    assert_eq!(physics.joint_count(), 1);
    assert!(physics.use_oriented_step());
    physics
        .set_linear_velocity(bystander, [4.0, 0.0, 0.0])
        .unwrap();
    physics
        .set_angular_velocity(bystander, [0.0, 2.0, 0.0])
        .unwrap();
    physics.step(&mut scene, [0.0; 3], dt, 8).unwrap();
    assert_close(
        physics.body_state(bystander).unwrap().1[0],
        4.0 * (-f64::from(0.9_f32) * dt).exp(),
        1e-12,
    );
    let (omega, _) = physics.angular_state(bystander).unwrap();
    assert_close(omega[1], 2.0 * (-f64::from(0.6_f32) * dt).exp(), 1e-12);
}
