//! Tests for Unity `Rigidbody.gravityScale` parity (`RigidGravityScale3D`).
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

fn spawn_oriented_box(scene: &mut SceneGraph, center: [f32; 3], rotation: Quat) -> NodeId {
    let mut local = body_transform_3d(center);
    local.rotation = rotation;
    let node = scene.spawn(None, local).unwrap();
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

fn spawn_static_box(scene: &mut SceneGraph, center: [f32; 3], size: [f32; 3]) -> NodeId {
    let node = scene.spawn(None, body_transform_3d(center)).unwrap();
    scene
        .insert_component(
            node,
            StaticBody3D {
                size,
                restitution: 0.0,
                friction: 0.8,
            },
        )
        .unwrap();
    node
}

fn add_gravity_scale(scene: &mut SceneGraph, owner: NodeId, gravity_scale: f32) {
    scene
        .insert_component(owner, RigidGravityScale3D { gravity_scale })
        .unwrap();
}

fn linear_velocity(physics: &Scene3dPhysics, node: NodeId) -> [f64; 3] {
    physics
        .body_state(node)
        .or_else(|| physics.sphere_state(node))
        .or_else(|| physics.capsule_state(node))
        .or_else(|| physics.composite_state(node))
        .unwrap_or_else(|| panic!("no dynamic body state for {node:?}"))
        .1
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
    let default: RigidGravityScale3D = serde_json::from_str("{}").unwrap();
    assert_eq!(default, RigidGravityScale3D::default());
    assert_eq!(default.gravity_scale, 1.0);
    let partial: RigidGravityScale3D = serde_json::from_str(r#"{"gravity_scale":2.5}"#).unwrap();
    assert_eq!(partial.gravity_scale, 2.5);
    assert!(
        serde_json::from_str::<RigidGravityScale3D>(r#"{"gravity_scale":0.5,"extra":1}"#).is_err()
    );
    assert!(serde_json::from_str::<RigidGravityScale3D>(r#"{"gravityScale":2.0}"#).is_err());
    assert_eq!(
        serde_json::to_value(RigidGravityScale3D::default()).unwrap(),
        serde_json::json!({"gravity_scale": 1.0})
    );
    assert_eq!(MIN_RIGID_GRAVITY_SCALE_3D, -10.0);
    assert_eq!(MAX_RIGID_GRAVITY_SCALE_3D, 10.0);
    for good in [-10.0, -1.0, 0.0, 0.5, 1.0, 10.0] {
        assert!(
            RigidGravityScale3D {
                gravity_scale: good,
            }
            .valid()
        );
    }
    for bad in [-10.01, 10.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(!RigidGravityScale3D { gravity_scale: bad }.valid());
    }
    let gravity = [1.0, -9.81, 0.5];
    let effective = RigidGravityScale3D { gravity_scale: 2.0 }.effective_gravity(gravity);
    assert_close(effective[0], 2.0, 1e-12);
    assert_close(effective[1], -19.62, 1e-12);
    assert_close(effective[2], 1.0, 1e-12);
    let cancelled = RigidGravityScale3D { gravity_scale: 0.0 }.effective_gravity(gravity);
    assert_eq!(cancelled, [0.0, 0.0, 0.0]);
}

#[test]
fn validation_requires_dynamic_owner_and_validates_inactive_descriptors() {
    // A valid dynamic-owner descriptor passes both preflight and build.
    let mut valid = SceneGraph::new(8);
    let valid_owner = spawn_box(&mut valid, [0.0, 2.0, 0.0]);
    add_gravity_scale(&mut valid, valid_owner, 0.5);
    assert!(crate::validate_authoring_game_descriptors(&valid, 8).is_ok());
    assert!(crate::validate_game_descriptors(&valid, 8).is_ok());
    assert!(Scene3dPhysics::build(&valid, 8).is_ok());

    // Bounds on an otherwise valid dynamic owner are rejected by runtime
    // build and authoring preflight.
    for bad in [-10.5, 10.5, f32::NAN] {
        let mut scene = SceneGraph::new(8);
        let node = spawn_box(&mut scene, [0.0, 2.0, 0.0]);
        add_gravity_scale(&mut scene, node, bad);
        let error = Scene3dPhysics::build(&scene, 8).unwrap_err().to_string();
        assert!(
            error.contains("invalid game.rigid-gravity-scale-3d.v1 descriptor"),
            "{error}"
        );
        let error = crate::validate_authoring_game_descriptors(&scene, 8)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("invalid game.rigid-gravity-scale-3d.v1 descriptor"),
            "{error}"
        );
    }

    // Static, kinematic and empty owners are rejected.
    let mut scene = SceneGraph::new(8);
    let fixed = spawn_static_box(&mut scene, [0.0; 3], [2.0; 3]);
    add_gravity_scale(&mut scene, fixed, 0.5);
    let error = Scene3dPhysics::build(&scene, 8).unwrap_err().to_string();
    assert!(
        error.contains("same-owner dynamic 3D rigid body"),
        "{error}"
    );
    assert!(error.contains("game.rigid-gravity-scale-3d.v1"), "{error}");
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
    add_gravity_scale(&mut scene, kin, 2.0);
    let error = Scene3dPhysics::build(&scene, 8).unwrap_err().to_string();
    assert!(
        error.contains("same-owner dynamic 3D rigid body"),
        "{error}"
    );

    let mut scene = SceneGraph::new(8);
    let empty = scene.spawn(None, body_transform_3d([0.0; 3])).unwrap();
    add_gravity_scale(&mut scene, empty, 2.0);
    let error = Scene3dPhysics::build(&scene, 8).unwrap_err().to_string();
    assert!(
        error.contains("same-owner dynamic 3D rigid body"),
        "{error}"
    );

    // Validation covers inactive nodes: an invalid descriptor or invalid owner
    // still fails, while a valid inactive owner builds and is ignored.
    let mut scene = SceneGraph::new(8);
    let hidden = spawn_box(&mut scene, [0.0, 2.0, 0.0]);
    scene.set_active(hidden, false).unwrap();
    add_gravity_scale(&mut scene, hidden, 2.0);
    assert!(Scene3dPhysics::build(&scene, 8).is_ok());

    scene
        .component_mut::<RigidGravityScale3D>(hidden)
        .unwrap()
        .unwrap()
        .gravity_scale = f32::NAN;
    assert!(Scene3dPhysics::build(&scene, 8).is_err());

    let mut scene = SceneGraph::new(8);
    let hidden_fixed = spawn_static_box(&mut scene, [0.0; 3], [1.0; 3]);
    scene.set_active(hidden_fixed, false).unwrap();
    add_gravity_scale(&mut scene, hidden_fixed, 2.0);
    assert!(Scene3dPhysics::build(&scene, 8).is_err());
}

#[test]
fn invalid_gravity_scale_rejects_the_next_step_without_touching_state() {
    let dt: f64 = 1.0 / 60.0;
    let mut scene = SceneGraph::new(8);
    let node = spawn_box(&mut scene, [0.0, 2.0, 0.0]);
    add_gravity_scale(&mut scene, node, 2.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics.set_linear_velocity(node, [3.0, 0.0, 0.0]).unwrap();
    let before = physics.body_state(node).unwrap();
    scene
        .component_mut::<RigidGravityScale3D>(node)
        .unwrap()
        .unwrap()
        .gravity_scale = f32::INFINITY;
    let error = physics
        .step(&mut scene, [0.0, -9.81, 0.0], dt, 8)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("invalid game.rigid-gravity-scale-3d.v1 descriptor"),
        "{error}"
    );
    assert_eq!(physics.body_state(node).unwrap(), before);
}

#[test]
fn free_fall_one_step_velocity_for_scales() {
    let dt: f64 = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    for scale in [0.0_f32, 0.5, 2.0, -1.0, -10.0, 10.0] {
        let mut scene = SceneGraph::new(8);
        let node = spawn_box(&mut scene, [0.0, 100.0, 0.0]);
        add_gravity_scale(&mut scene, node, scale);
        let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
        physics.step(&mut scene, gravity, dt, 8).unwrap();
        let (center, velocity, _) = physics.body_state(node).unwrap();
        let expected_velocity = f64::from(scale) * gravity[1] * dt;
        assert_close(velocity[1], expected_velocity, 1e-12);
        assert_close(velocity[0], 0.0, 0.0);
        assert_close(velocity[2], 0.0, 0.0);
        // The pre-step impulse is in the velocity the solver integrates, so the
        // free-fall displacement of this tick is also scaled.
        assert_close(center[1], 100.0 + expected_velocity * dt, 1e-9);
        assert_close(center[0], 0.0, 0.0);
        assert_close(center[2], 0.0, 0.0);
    }
}

#[test]
fn gravity_scale_impulse_is_applied_once_per_step_not_per_iteration() {
    let dt: f64 = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    for iterations in [1, 4, 16, 64] {
        let mut scene = SceneGraph::new(8);
        let node = spawn_box(&mut scene, [0.0, 100.0, 0.0]);
        add_gravity_scale(&mut scene, node, 2.0);
        let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
        physics.step(&mut scene, gravity, dt, iterations).unwrap();
        assert_close(
            linear_velocity(&physics, node)[1],
            2.0 * gravity[1] * dt,
            1e-12,
        );
    }
}

#[test]
fn linear_damping_then_gravity_scale_composition() {
    let dt: f64 = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let factor = (-2.0_f64 * dt).exp();
    let scale = 2.0_f64;
    let mut scene = SceneGraph::new(8);
    let node = spawn_box(&mut scene, [0.0, 100.0, 0.0]);
    scene
        .insert_component(
            node,
            RigidDamping3D {
                linear_damping: 2.0,
                angular_damping: 0.0,
            },
        )
        .unwrap();
    add_gravity_scale(&mut scene, node, 2.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics.set_linear_velocity(node, [3.0, 4.0, 0.0]).unwrap();
    physics.step(&mut scene, gravity, dt, 8).unwrap();
    let v1 = physics.body_state(node).unwrap().1;
    // Damping first (existing round-47 order), then the scaled gravity impulse,
    // then the solver's own gravity*dt: v' = v*exp(-k dt) + scale*g*dt.
    assert_close(v1[0], 3.0 * factor, 1e-12);
    assert_close(v1[1], 4.0 * factor + scale * gravity[1] * dt, 1e-12);
    physics.step(&mut scene, gravity, dt, 8).unwrap();
    let v2 = physics.body_state(node).unwrap().1;
    assert_close(v2[0], v1[0] * factor, 1e-12);
    assert_close(v2[1], v1[1] * factor + scale * gravity[1] * dt, 1e-12);
    // The other ordering (scale gravity before damping) would have produced
    // (4 + 2*g*dt)*factor; assert the observed value is the documented one.
    assert!(
        (v1[1] - (4.0 + scale * gravity[1] * dt) * factor).abs() > 1e-6,
        "gravity must be applied after damping: {v1:?}"
    );
    // From rest, damping of zero velocity leaves gravity scaling observable
    // exactly in the first tick.
    let mut rest = SceneGraph::new(8);
    let rest_node = spawn_box(&mut rest, [0.0, 100.0, 0.0]);
    rest.insert_component(
        rest_node,
        RigidDamping3D {
            linear_damping: 2.0,
            angular_damping: 0.0,
        },
    )
    .unwrap();
    add_gravity_scale(&mut rest, rest_node, 2.0);
    let mut rest_physics = Scene3dPhysics::build(&rest, 8).unwrap();
    rest_physics.step(&mut rest, gravity, dt, 8).unwrap();
    assert_close(
        rest_physics.body_state(rest_node).unwrap().1[1],
        2.0 * gravity[1] * dt,
        1e-12,
    );
}

#[test]
fn legacy_dynamic_kinds_scale_gravity_once() {
    let dt: f64 = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let mut scene = SceneGraph::new(16);
    let b = spawn_box(&mut scene, [0.0, 100.0, 0.0]);
    let s = spawn_sphere(&mut scene, [5.0, 100.0, 0.0]);
    let c = spawn_capsule(&mut scene, [10.0, 100.0, 0.0], Quat::IDENTITY);
    let comp = spawn_composite(&mut scene, [15.0, 100.0, 0.0], Quat::IDENTITY);
    for node in [b, s, c, comp] {
        add_gravity_scale(&mut scene, node, 0.0);
    }
    let mut physics = Scene3dPhysics::build(&scene, 16).unwrap();
    assert!(!physics.use_oriented_step());
    physics.step(&mut scene, gravity, dt, 8).unwrap();
    for node in [b, s, c, comp] {
        let velocity = linear_velocity(&physics, node);
        assert_eq!(velocity, [0.0, 0.0, 0.0], "zero scale must cancel {node:?}");
    }
    // Scale 2 doubles the next free-fall tick from rest for every legacy kind,
    // including the legacy composite part boxes (owner = composite root).
    for node in [b, s, c, comp] {
        scene
            .component_mut::<RigidGravityScale3D>(node)
            .unwrap()
            .unwrap()
            .gravity_scale = 2.0;
    }
    physics.step(&mut scene, gravity, dt, 8).unwrap();
    for node in [b, s, c, comp] {
        let velocity = linear_velocity(&physics, node);
        assert_close(velocity[1], 2.0 * gravity[1] * dt, 1e-12);
    }
}

#[test]
fn oriented_and_extended_composite_kinds_scale_gravity_once() {
    let dt: f64 = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];

    // Oriented box/sphere/capsule solver (rotated box and tilted capsule).
    let mut scene = SceneGraph::new(16);
    let b = spawn_oriented_box(&mut scene, [0.0, 100.0, 0.0], Quat::from_rotation_z(0.5));
    let c = spawn_capsule(&mut scene, [5.0, 100.0, 0.0], Quat::from_rotation_z(0.4));
    for node in [b, c] {
        add_gravity_scale(&mut scene, node, 0.0);
    }
    let mut physics = Scene3dPhysics::build(&scene, 16).unwrap();
    assert!(physics.use_oriented_step());
    physics.step(&mut scene, gravity, dt, 8).unwrap();
    for node in [b, c] {
        assert_eq!(linear_velocity(&physics, node), [0.0, 0.0, 0.0]);
    }
    for node in [b, c] {
        scene
            .component_mut::<RigidGravityScale3D>(node)
            .unwrap()
            .unwrap()
            .gravity_scale = 2.0;
    }
    physics.step(&mut scene, gravity, dt, 8).unwrap();
    for node in [b, c] {
        assert_close(
            linear_velocity(&physics, node)[1],
            2.0 * gravity[1] * dt,
            1e-12,
        );
    }

    // Composite-inclusive oriented solver: extended composite group velocity.
    let mut scene = SceneGraph::new(16);
    let ext = spawn_extended_composite(&mut scene, [0.0, 100.0, 0.0]);
    let comp = spawn_composite(&mut scene, [5.0, 100.0, 0.0], Quat::IDENTITY);
    add_gravity_scale(&mut scene, ext, 2.0);
    add_gravity_scale(&mut scene, comp, 0.0);
    let mut physics = Scene3dPhysics::build(&scene, 16).unwrap();
    assert!(physics.use_oriented_step());
    physics.step(&mut scene, gravity, dt, 8).unwrap();
    assert_close(
        linear_velocity(&physics, ext)[1],
        2.0 * gravity[1] * dt,
        1e-12,
    );
    assert_eq!(linear_velocity(&physics, comp), [0.0, 0.0, 0.0]);

    // Identity composite entering the composite solver through an angular
    // command must also get the impulse exactly once.
    let mut scene = SceneGraph::new(8);
    let comp = spawn_composite(&mut scene, [0.0, 100.0, 0.0], Quat::IDENTITY);
    add_gravity_scale(&mut scene, comp, 2.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics.set_angular_velocity(comp, [0.0, 0.2, 0.0]).unwrap();
    assert!(physics.use_oriented_step());
    physics.step(&mut scene, gravity, dt, 8).unwrap();
    assert_close(
        linear_velocity(&physics, comp)[1],
        2.0 * gravity[1] * dt,
        1e-12,
    );
}

#[test]
fn mesh_scene_gravity_scale_covers_legacy_and_oriented_paths() {
    let dt: f64 = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];

    // Identity box on a mesh keeps the legacy mixed path; the impulse still
    // runs in `step_with_platform` before dispatch.
    let mut scene = SceneGraph::new(8);
    flat_floor_mesh(&mut scene);
    let node = spawn_box(&mut scene, [0.0, 5.0, 0.0]);
    add_gravity_scale(&mut scene, node, 2.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(!physics.use_oriented_step());
    physics.step(&mut scene, gravity, dt, 8).unwrap();
    assert_close(
        linear_velocity(&physics, node)[1],
        2.0 * gravity[1] * dt,
        1e-12,
    );

    // An angular command enters the oriented mesh path; scale applies once.
    let mut scene = SceneGraph::new(8);
    flat_floor_mesh(&mut scene);
    let node = spawn_box(&mut scene, [0.0, 5.0, 0.0]);
    add_gravity_scale(&mut scene, node, 0.5);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics.set_angular_velocity(node, [0.0, 0.2, 0.0]).unwrap();
    assert!(physics.use_oriented_step());
    physics.step(&mut scene, gravity, dt, 8).unwrap();
    assert_close(
        linear_velocity(&physics, node)[1],
        0.5 * gravity[1] * dt,
        1e-12,
    );
}

fn hinge(target: ObjectId, target_anchor: [f32; 3], local_anchor: [f32; 3]) -> PhysicsJoint {
    PhysicsJoint {
        target,
        target_anchor,
        local_anchor,
        kind: PhysicsJointKind::Hinge {
            axis: [0.0, 0.0, 1.0],
            min_angle_rad: -2.5,
            max_angle_rad: 2.5,
            motor_target_velocity: 0.0,
            motor_max_torque: 0.0,
        },
    }
}

#[test]
fn oriented_joint_scene_gravity_scale_applies_once() {
    let dt: f64 = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];

    // A free bystander in a joint scene falls at scale * gravity, proving the
    // impulse is applied on the oriented joint path as well.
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
    add_gravity_scale(&mut scene, bystander, 2.0);
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 8, |id| {
        (id == &ObjectId("anchor".into())).then_some(anchor)
    })
    .unwrap();
    assert_eq!(physics.joint_count(), 1);
    assert!(physics.use_oriented_step());
    physics.step(&mut scene, gravity, dt, 8).unwrap();
    assert_close(
        linear_velocity(&physics, bystander)[1],
        2.0 * gravity[1] * dt,
        1e-12,
    );

    // A hinge whose pivot is offset from the centre of mass swings under
    // gravity; scale 0 removes that acceleration and the body stays at rest.
    let mut scene = SceneGraph::new(8);
    let anchor = scene.spawn(None, body_transform_3d([0.0; 3])).unwrap();
    let owner = spawn_box(&mut scene, [1.0, 0.0, 0.0]);
    scene
        .insert_component(
            owner,
            hinge(ObjectId("anchor".into()), [0.0; 3], [-1.0, 0.0, 0.0]),
        )
        .unwrap();
    add_gravity_scale(&mut scene, owner, 0.0);
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 8, |id| {
        (id == &ObjectId("anchor".into())).then_some(anchor)
    })
    .unwrap();
    assert!(physics.use_oriented_step());
    let (start_center, _, _) = physics.body_state(owner).unwrap();
    for _ in 0..60 {
        physics.step(&mut scene, gravity, dt, 8).unwrap();
    }
    let (center, velocity, _) = physics.body_state(owner).unwrap();
    let (omega, _) = physics.angular_state(owner).unwrap();
    assert_close(center[0], start_center[0], 1e-6);
    assert_close(center[1], start_center[1], 1e-6);
    assert_close(center[2], start_center[2], 1e-6);
    assert!(
        velocity.iter().all(|value| value.abs() < 1e-6),
        "{velocity:?}"
    );
    assert!(omega.iter().all(|value| value.abs() < 1e-6), "{omega:?}");

    // Control: the same hinge with scale 2 swings under gravity.
    let mut scene = SceneGraph::new(8);
    let anchor = scene.spawn(None, body_transform_3d([0.0; 3])).unwrap();
    let owner = spawn_box(&mut scene, [1.0, 0.0, 0.0]);
    scene
        .insert_component(
            owner,
            hinge(ObjectId("anchor".into()), [0.0; 3], [-1.0, 0.0, 0.0]),
        )
        .unwrap();
    add_gravity_scale(&mut scene, owner, 2.0);
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 8, |id| {
        (id == &ObjectId("anchor".into())).then_some(anchor)
    })
    .unwrap();
    for _ in 0..30 {
        physics.step(&mut scene, gravity, dt, 8).unwrap();
    }
    let (center, _, _) = physics.body_state(owner).unwrap();
    assert!(
        center[1] < -0.1,
        "the scaled hinge should swing down under gravity: {center:?}"
    );
}

#[test]
fn absent_and_unit_gravity_scale_are_bit_exact_legacy() {
    let mut plain = SceneGraph::new(16);
    let mut unit = SceneGraph::new(16);
    let build = |scene: &mut SceneGraph| -> NodeId {
        spawn_static_box(scene, [0.0, -0.5, 0.0], [10.0, 1.0, 10.0]);
        spawn_box(scene, [0.0, 4.0, 0.0])
    };
    let a = build(&mut plain);
    let b = build(&mut unit);
    add_gravity_scale(&mut unit, b, 1.0);
    let mut a_physics = Scene3dPhysics::build(&plain, 16).unwrap();
    let mut b_physics = Scene3dPhysics::build(&unit, 16).unwrap();
    for _ in 0..180 {
        a_physics
            .step(&mut plain, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
        b_physics
            .step(&mut unit, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
        assert_eq!(a_physics.body_state(a), b_physics.body_state(b));
        assert_eq!(
            plain.local(a).unwrap().translation,
            unit.local(b).unwrap().translation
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
    assert!(!a_wire.contains("gravity"));
}

#[test]
fn zero_gravity_world_skips_gravity_scale_work_and_stays_exact() {
    let mut plain = SceneGraph::new(8);
    let mut scaled = SceneGraph::new(8);
    let a = spawn_box(&mut plain, [0.0, 3.0, 0.0]);
    let b = spawn_box(&mut scaled, [0.0, 3.0, 0.0]);
    add_gravity_scale(&mut scaled, b, 2.0);
    let mut a_physics = Scene3dPhysics::build(&plain, 8).unwrap();
    let mut b_physics = Scene3dPhysics::build(&scaled, 8).unwrap();
    a_physics.set_linear_velocity(a, [1.5, 2.5, -0.5]).unwrap();
    b_physics.set_linear_velocity(b, [1.5, 2.5, -0.5]).unwrap();
    for _ in 0..60 {
        a_physics.step(&mut plain, [0.0; 3], 1.0 / 60.0, 8).unwrap();
        b_physics
            .step(&mut scaled, [0.0; 3], 1.0 / 60.0, 8)
            .unwrap();
        assert_eq!(a_physics.body_state(a), b_physics.body_state(b));
        assert_eq!(
            plain.local(a).unwrap().translation,
            scaled.local(b).unwrap().translation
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
}

fn assert_checkpoint_continuation(
    scene: &mut SceneGraph,
    owners: &[(NodeId, &str)],
    gravity: [f64; 3],
    dt: f64,
) {
    let mut before = Scene3dPhysics::build(scene, 16).unwrap();
    for _ in 0..20 {
        before.step(scene, gravity, dt, 8).unwrap();
    }
    let identity = |node: NodeId| -> Option<ObjectId> {
        owners
            .iter()
            .find(|(owner, _)| *owner == node)
            .map(|(_, name)| ObjectId((*name).to_owned()))
    };
    let resolve = |id: &ObjectId| -> Option<NodeId> {
        owners
            .iter()
            .find(|(_, name)| *name == id.0)
            .map(|(owner, _)| *owner)
    };
    let saved = before.checkpoint(identity).unwrap();
    let wire = serde_json::to_string(&saved).unwrap();
    assert!(!wire.contains("gravity_scale"), "{wire}");
    let mut after = Scene3dPhysics::build(scene, 16).unwrap();
    after.restore(&saved, resolve).unwrap();
    assert_eq!(
        before.checkpoint(identity).unwrap(),
        after.checkpoint(identity).unwrap()
    );
    for step in 0..30 {
        before.step(scene, gravity, dt, 8).unwrap();
        after.step(scene, gravity, dt, 8).unwrap();
        assert_eq!(
            before.checkpoint(identity).unwrap(),
            after.checkpoint(identity).unwrap(),
            "checkpoint diverged at continuation step {step}"
        );
    }
}

#[test]
fn gravity_scale_checkpoint_continuation_matches_across_checkpoint() {
    let dt: f64 = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];

    // Legacy mixed path: box, sphere and legacy composite.
    let mut scene = SceneGraph::new(16);
    let box_node = spawn_box(&mut scene, [0.0, 100.0, 0.0]);
    let sphere = spawn_sphere(&mut scene, [5.0, 100.0, 0.0]);
    let composite = spawn_composite(&mut scene, [10.0, 100.0, 0.0], Quat::IDENTITY);
    add_gravity_scale(&mut scene, box_node, 0.5);
    add_gravity_scale(&mut scene, sphere, 2.0);
    add_gravity_scale(&mut scene, composite, -1.0);
    assert_checkpoint_continuation(
        &mut scene,
        &[
            (box_node, "box"),
            (sphere, "sphere"),
            (composite, "composite"),
        ],
        gravity,
        dt,
    );

    // Oriented composite path: rotated box, tilted capsule, extended composite.
    let mut scene = SceneGraph::new(16);
    let box_node = spawn_oriented_box(&mut scene, [0.0, 100.0, 0.0], Quat::from_rotation_z(0.5));
    let capsule = spawn_capsule(&mut scene, [5.0, 100.0, 0.0], Quat::from_rotation_z(0.4));
    let composite = spawn_extended_composite(&mut scene, [10.0, 100.0, 0.0]);
    add_gravity_scale(&mut scene, box_node, 2.0);
    add_gravity_scale(&mut scene, capsule, 0.5);
    add_gravity_scale(&mut scene, composite, -1.0);
    assert_checkpoint_continuation(
        &mut scene,
        &[
            (box_node, "box"),
            (capsule, "capsule"),
            (composite, "composite"),
        ],
        gravity,
        dt,
    );
}

#[test]
fn gravity_scale_is_per_owner_and_edit_or_removal_applies_next_step() {
    let dt: f64 = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let mut scene = SceneGraph::new(8);
    let doubled = spawn_box(&mut scene, [0.0, 100.0, 0.0]);
    let halved = spawn_box(&mut scene, [10.0, 100.0, 0.0]);
    add_gravity_scale(&mut scene, doubled, 2.0);
    add_gravity_scale(&mut scene, halved, 0.5);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics.step(&mut scene, gravity, dt, 8).unwrap();
    let doubled_v = physics.body_state(doubled).unwrap().1[1];
    let halved_v = physics.body_state(halved).unwrap().1[1];
    assert_close(doubled_v, 2.0 * gravity[1] * dt, 1e-12);
    assert_close(halved_v, 0.5 * gravity[1] * dt, 1e-12);

    // Removing the scene-side component stops scaling on the next step while
    // the other owner keeps its own scale.
    scene
        .remove_component::<RigidGravityScale3D>(halved)
        .unwrap();
    physics.step(&mut scene, gravity, dt, 8).unwrap();
    assert_close(
        physics.body_state(halved).unwrap().1[1],
        halved_v + gravity[1] * dt,
        1e-12,
    );
    assert_close(
        physics.body_state(doubled).unwrap().1[1],
        doubled_v + 2.0 * gravity[1] * dt,
        1e-12,
    );

    // Editing a value through the scene graph also applies on the next step:
    // scale 0 cancels gravity and preserves the velocity reached so far.
    scene
        .component_mut::<RigidGravityScale3D>(doubled)
        .unwrap()
        .unwrap()
        .gravity_scale = 0.0;
    let preserved = physics.body_state(doubled).unwrap().1[1];
    physics.step(&mut scene, gravity, dt, 8).unwrap();
    assert_close(physics.body_state(doubled).unwrap().1[1], preserved, 1e-12);
    assert_close(
        physics.body_state(halved).unwrap().1[1],
        halved_v + 2.0 * gravity[1] * dt,
        1e-12,
    );
}

#[test]
fn zero_gravity_scale_body_rests_on_floor_and_sleeps_without_falling() {
    let dt: f64 = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let mut scene = SceneGraph::new(8);
    spawn_static_box(&mut scene, [0.0, -0.5, 0.0], [10.0, 1.0, 10.0]);
    let node = spawn_box(&mut scene, [0.0, 0.5, 0.0]);
    add_gravity_scale(&mut scene, node, 0.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    let start = physics.body_state(node).unwrap().0;
    for _ in 0..120 {
        physics.step(&mut scene, gravity, dt, 8).unwrap();
    }
    let (center, velocity, sleeping) = physics.body_state(node).unwrap();
    assert_close(center[0], start[0], 1e-9);
    assert_close(center[1], start[1], 1e-9);
    assert_close(center[2], start[2], 1e-9);
    assert!(
        velocity.iter().all(|value| value.abs() < 1e-9),
        "{velocity:?}"
    );
    assert!(
        sleeping,
        "a zero-gravity-scale resting box should still sleep"
    );

    // Also in free space: zero scale cancels gravity for as long as it lasts.
    let mut scene = SceneGraph::new(8);
    let node = spawn_box(&mut scene, [0.0, 5.0, 0.0]);
    add_gravity_scale(&mut scene, node, 0.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    for _ in 0..120 {
        physics.step(&mut scene, gravity, dt, 8).unwrap();
    }
    assert_eq!(physics.body_state(node).unwrap().0, [0.0, 5.0, 0.0]);
    assert_eq!(physics.body_state(node).unwrap().1, [0.0, 0.0, 0.0]);
}

#[test]
fn gravity_scale_edit_does_not_wake_a_sleeping_body() {
    let dt: f64 = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let mut scene = SceneGraph::new(8);
    spawn_static_box(&mut scene, [0.0, -0.5, 0.0], [10.0, 1.0, 10.0]);
    let node = spawn_box(&mut scene, [0.0, 2.0, 0.0]);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    let mut slept = false;
    for _ in 0..600 {
        physics.step(&mut scene, gravity, dt, 8).unwrap();
        if physics.is_sleeping(node) == Some(true) {
            slept = true;
            break;
        }
    }
    assert!(slept, "the resting box should reach sleep");
    let rest = physics.body_state(node).unwrap();

    // Adding a zero-scale descriptor to a sleeping body must not wake it or
    // move it: sleeping bodies skip the gravity-scale impulse (and the solver
    // skips gravity for them), matching the world-zero-gravity resting case.
    add_gravity_scale(&mut scene, node, 0.0);
    for _ in 0..30 {
        physics.step(&mut scene, gravity, dt, 8).unwrap();
        assert_eq!(physics.is_sleeping(node), Some(true));
    }
    assert_eq!(physics.body_state(node).unwrap().0, rest.0);

    // Editing the scale of a sleeping body up to 2 also leaves sleep and pose
    // untouched: a gravity-scale edit is not a wake event.
    scene
        .component_mut::<RigidGravityScale3D>(node)
        .unwrap()
        .unwrap()
        .gravity_scale = 2.0;
    for _ in 0..30 {
        physics.step(&mut scene, gravity, dt, 8).unwrap();
        assert_eq!(physics.is_sleeping(node), Some(true));
    }
    assert_eq!(physics.body_state(node).unwrap(), rest);

    // Existing wake semantics still apply: an explicit velocity setter wakes
    // the body, and the next tick uses the edited scale.
    physics.set_linear_velocity(node, [0.0, 0.0, 0.0]).unwrap();
    assert_eq!(physics.is_sleeping(node), Some(false));
    let mut slept = false;
    for _ in 0..120 {
        physics.step(&mut scene, gravity, dt, 8).unwrap();
        if physics.is_sleeping(node) == Some(true) {
            slept = true;
            break;
        }
    }
    assert!(slept, "the woken scale-2 resting box should sleep again");
}

#[test]
fn invalid_step_inputs_do_not_leak_the_gravity_scale_impulse() {
    let dt: f64 = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let mut scene = SceneGraph::new(8);
    let node = spawn_box(&mut scene, [0.0, 100.0, 0.0]);
    add_gravity_scale(&mut scene, node, 2.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics.set_linear_velocity(node, [3.0, 4.0, 0.0]).unwrap();
    let before = physics.body_state(node).unwrap();
    for bad_dt in [0.0, -dt, 1.5, f64::NAN, f64::INFINITY] {
        let error = physics.step(&mut scene, gravity, bad_dt, 8).unwrap_err();
        assert!(error.to_string().contains("invalid 3D step"), "{error}");
        assert_eq!(physics.body_state(node).unwrap(), before);
    }
    for bad_gravity in [[0.0, f64::NAN, 0.0], [f64::INFINITY, 0.0, 0.0]] {
        let error = physics.step(&mut scene, bad_gravity, dt, 8).unwrap_err();
        assert!(error.to_string().contains("invalid 3D step"), "{error}");
        assert_eq!(physics.body_state(node).unwrap(), before);
    }
    // Valid dt/gravity apply the impulse; the solver then rejects the invalid
    // iteration count, so the undo snapshot must restore pre-impulse velocity.
    for bad_iterations in [0, 65] {
        let error = physics
            .step(&mut scene, gravity, dt, bad_iterations)
            .unwrap_err();
        assert!(error.to_string().contains("invalid 3D step"), "{error}");
        assert_eq!(physics.body_state(node).unwrap(), before);
    }
    // The next valid tick still scales gravity from the untouched state.
    physics.step(&mut scene, gravity, dt, 8).unwrap();
    let velocity = physics.body_state(node).unwrap().1;
    assert_close(velocity[0], 3.0, 1e-12);
    assert_close(velocity[1], 4.0 + 2.0 * gravity[1] * dt, 1e-12);
}

#[test]
fn scaled_gravity_still_uses_continuous_collision_against_a_thin_floor() {
    let dt: f64 = 1.0 / 30.0;
    let gravity = [0.0, -9.81, 0.0];
    let mut scene = SceneGraph::new(8);
    // A thin (0.2 m) static floor below a fast, scale-2 falling box: the
    // per-step travel is well over the floor thickness, so only CCD catches it.
    spawn_static_box(&mut scene, [0.0, -0.1, 0.0], [10.0, 0.2, 10.0]);
    let node = spawn_box(&mut scene, [0.0, 5.0, 0.0]);
    add_gravity_scale(&mut scene, node, 2.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    let mut min_y = f64::INFINITY;
    for _ in 0..120 {
        physics.step(&mut scene, gravity, dt, 8).unwrap();
        min_y = min_y.min(physics.body_state(node).unwrap().0[1]);
    }
    let (center, velocity, _) = physics.body_state(node).unwrap();
    physics.validate_scene_positions(&scene).unwrap();
    assert!(
        min_y >= 0.5 - 1e-6 && (center[1] - 0.5).abs() < 1e-6,
        "scale-2 CCD body tunneled or failed to rest: min_y={min_y} center={center:?} velocity={velocity:?}"
    );
    assert!(
        velocity[1].abs() < 0.1,
        "the landed box should be at rest: {velocity:?}"
    );
}

#[test]
fn moving_platform_tick_applies_gravity_scale_once() {
    let dt: f64 = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    let mut scene = SceneGraph::new(16);
    let platform = scene
        .spawn(None, body_transform_3d([0.0, 3.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            platform,
            crate::BoxCollider {
                half_extents: [0.5, 0.25, 0.5],
            },
        )
        .unwrap();
    scene
        .insert_component(
            platform,
            KinematicBody {
                velocity_m_s: [0.6, 0.0, 0.0],
            },
        )
        .unwrap();
    let owner = spawn_box(&mut scene, [0.0, 2.0, 0.0]);
    scene
        .insert_component(
            owner,
            PhysicsJoint {
                target: ObjectId("platform".into()),
                target_anchor: [0.0; 3],
                local_anchor: [0.0, 1.0, 0.0],
                kind: PhysicsJointKind::Fixed {
                    relative_rotation: Quat::IDENTITY.to_array(),
                },
            },
        )
        .unwrap();
    let bystander = spawn_oriented_box(&mut scene, [10.0, 5.0, 0.0], Quat::from_rotation_z(0.5));
    add_gravity_scale(&mut scene, bystander, 2.0);
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 16, |id| {
        (id == &ObjectId("platform".into())).then_some(platform)
    })
    .unwrap();
    assert!(physics.use_oriented_step());
    let motion = crate::step_kinematic_bodies(&mut scene, None, dt).unwrap();
    assert!(physics.has_moving_support(&scene, Some(&motion)).unwrap());
    physics
        .step_with_platform(&mut scene, gravity, dt, 8, Some(&motion))
        .unwrap();
    assert_close(
        linear_velocity(&physics, bystander)[1],
        2.0 * gravity[1] * dt,
        1e-12,
    );
}

#[test]
fn multi_step_free_fall_uses_the_scale_every_tick() {
    let dt: f64 = 1.0 / 60.0;
    let gravity = [0.0, -9.81, 0.0];
    for scale in [0.0_f32, 0.5, 2.0, -1.0] {
        let mut scene = SceneGraph::new(8);
        let node = spawn_box(&mut scene, [0.0, 100.0, 0.0]);
        add_gravity_scale(&mut scene, node, scale);
        let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
        for _ in 0..10 {
            physics.step(&mut scene, gravity, dt, 8).unwrap();
        }
        let velocity = physics.body_state(node).unwrap().1;
        assert_close(
            velocity[1],
            10.0 * f64::from(scale) * gravity[1] * dt,
            1e-11,
        );
    }
}

#[test]
fn rejected_step_restores_damping_and_gravity_scale_impulses() {
    let dt: f64 = 1.0 / 60.0;
    let mut scene = SceneGraph::new(8);
    let node = spawn_sphere(&mut scene, [0.0, 100.0, 0.0]);
    scene
        .insert_component(
            node,
            RigidDamping3D {
                linear_damping: 2.0,
                angular_damping: 1.0,
            },
        )
        .unwrap();
    add_gravity_scale(&mut scene, node, 2.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics.set_linear_velocity(node, [3.0, 4.0, 0.0]).unwrap();
    physics.set_angular_velocity(node, [0.0, 2.0, 0.0]).unwrap();
    let before_linear = physics.sphere_state(node).unwrap();
    let before_angular = physics.angular_state(node).unwrap();
    // Valid dt/gravity apply both hooks; the solver then rejects iterations=0.
    let error = physics
        .step(&mut scene, [0.0, -9.81, 0.0], dt, 0)
        .unwrap_err();
    assert!(error.to_string().contains("invalid 3D step"), "{error}");
    assert_eq!(physics.sphere_state(node).unwrap(), before_linear);
    assert_eq!(physics.angular_state(node).unwrap(), before_angular);
    // The next valid tick applies damping to the old velocity and then the
    // scaled gravity, exactly as if the rejected tick had never run.
    physics.step(&mut scene, [0.0, -9.81, 0.0], dt, 8).unwrap();
    let factor = (-2.0_f64 * dt).exp();
    let angular_factor = (-dt).exp();
    let velocity = physics.sphere_state(node).unwrap().1;
    assert_close(velocity[0], 3.0 * factor, 1e-12);
    assert_close(velocity[1], 4.0 * factor + 2.0 * -9.81 * dt, 1e-12);
    let (omega, _) = physics.angular_state(node).unwrap();
    assert_close(omega[1], 2.0 * angular_factor, 1e-12);
}
