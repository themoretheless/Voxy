use super::*;
use crate::{PhysicsJoint, PhysicsJointKind, PlatformMotion, step_scene_physics_joints};

fn fixed(target_anchor: [f32; 3], local_anchor: [f32; 3]) -> PhysicsJoint {
    PhysicsJoint {
        target: ObjectId("anchor".into()),
        target_anchor,
        local_anchor,
        kind: PhysicsJointKind::Fixed {
            relative_rotation: Quat::IDENTITY.to_array(),
        },
    }
}

fn post(scene: &mut SceneGraph, target: NodeId, dt: f64) {
    step_scene_physics_joints(
        scene,
        |_| Some(target),
        dt as f32,
        &mut PlatformMotion::default(),
    )
    .unwrap();
}

fn sphere(scene: &mut SceneGraph, pos: [f32; 3]) -> NodeId {
    let node = scene.spawn(None, body_transform_3d(pos)).unwrap();
    scene
        .insert_component(
            node,
            RigidSphere3D {
                radius: 0.25,
                mass: 2.,
                friction: 0.6,
                restitution: 0.,
            },
        )
        .unwrap();
    node
}

#[test]
fn fixed_body_supports_weight_and_both_scaled_anchors() {
    let mut scene = SceneGraph::new(3);
    let mut transform = body_transform_3d([0.; 3]);
    transform.scale.y = 3.;
    let post = scene.spawn(None, transform).unwrap();
    scene
        .insert_component(
            post,
            StaticBody3D {
                size: [0.5; 3],
                restitution: 0.,
                friction: 0.6,
            },
        )
        .unwrap();
    let bob = dynamic(&mut scene, [0., 4., 0.]);
    let mut transform = scene.local(bob).unwrap();
    transform.scale.y = 2.;
    scene.set_local(bob, transform).unwrap();
    scene
        .insert_component(bob, fixed([0., 1., 0.], [0., -0.5, 0.]))
        .unwrap();
    let mut solver = Scene3dPhysics::build_with_joints(&scene, 2, |_| Some(post)).unwrap();
    for _ in 0..120 {
        solver
            .step(&mut scene, [0., -9.81, 0.], 1. / 60., 4)
            .unwrap();
        let (x, v, _) = solver.body_state(bob).unwrap();
        assert_eq!(x, [0., 4., 0.]);
        assert_eq!(
            v, [0.; 3],
            "unbounded velocity while welded to a fixed support"
        );
        assert_eq!(scene.local(bob).unwrap(), transform);
    }
}

#[test]
fn post_phase_cannot_apply_a_second_spring_or_desync_the_scene() {
    let mut scene = SceneGraph::new(2);
    let a = dynamic(&mut scene, [-2., 0., 0.]);
    let b = dynamic(&mut scene, [2., 0., 0.]);
    scene
        .insert_component(
            a,
            PhysicsJoint {
                kind: PhysicsJointKind::DistanceSpring {
                    rest_length: 2.,
                    stiffness: 20.,
                    damping: 2.,
                },
                ..fixed([0.; 3], [0.; 3])
            },
        )
        .unwrap();
    let mut solver = Scene3dPhysics::build_with_joints(&scene, 2, |_| Some(b)).unwrap();
    let dt = 1. / 60.;
    solver.step(&mut scene, [0.; 3], dt, 8).unwrap();
    let stamp = scene.change_token();
    post(&mut scene, b, dt);
    assert_eq!(stamp, scene.change_token());
    let (x, v, _) = solver.body_state(a).unwrap();
    let (y, w, _) = solver.body_state(b).unwrap();
    let impulse = dt * 20. * 2. / (1. + 2. * dt * (2. + 20. * dt));
    assert!((v[0] - impulse).abs() < 1e-12, "{v:?}");
    assert!((x[0] + 2. - dt * impulse).abs() < 1e-12);
    assert_eq!(v[0], -w[0]);
    assert_eq!(x[0], -y[0]);
    assert_eq!(scene.local(a).unwrap().translation, vec3_f32(x));
}

#[test]
fn sphere_weld_uses_compound_mass_and_authored_origin() {
    let mut scene = SceneGraph::new(2);
    let a = asymmetric(&mut scene);
    let b = sphere(&mut scene, [-3., 2., 1.]);
    scene
        .insert_component(b, fixed([-2., 0., 0.], [1., 0., 0.]))
        .unwrap();
    let mut solver = Scene3dPhysics::build_with_joints(&scene, 3, |_| Some(a)).unwrap();
    assert_eq!(solver.joint_count(), 1);
    solver.step(&mut scene, [0.; 3], 1. / 60., 8).unwrap();
    // Centre of mass in origin coordinates is x=1. Anchors impose a gap of 3.
    assert_eq!(solver.composite_state(a).unwrap().0, [2., 2., 1.]);
    assert_eq!(solver.sphere_state(b).unwrap().0, [-1., 2., 1.]);
    assert_eq!(solver.bodies[1].body.center, [4., 2., 1.]);
}

#[test]
fn capsule_follows_nested_target_and_releases_when_target_is_inactive() {
    let mut scene = SceneGraph::new(3);
    let parent = scene.spawn(None, body_transform_3d([2., 0., 0.])).unwrap();
    let target = scene
        .spawn(Some(parent), body_transform_3d([0., 1., 0.]))
        .unwrap();
    let a = scene.spawn(None, body_transform_3d([5., 2., 1.])).unwrap();
    scene
        .insert_component(
            a,
            RigidCapsule3D {
                radius: 0.25,
                half_height: 0.5,
                mass: 2.,
                restitution: 0.,
                friction: 0.6,
            },
        )
        .unwrap();
    scene
        .insert_component(a, fixed([0., 1., 0.], [0.; 3]))
        .unwrap();
    let mut solver = Scene3dPhysics::build_with_joints(&scene, 1, |_| Some(target)).unwrap();
    assert_eq!(solver.joint_count(), 1);
    let mut tick = |s: &mut SceneGraph| {
        solver.step(s, [0., -9.81, 0.], 1. / 60., 8).unwrap();
        solver.capsule_state(a).unwrap().0
    };
    assert_eq!(tick(&mut scene), [2., 2., 0.]);
    scene
        .set_local(parent, body_transform_3d([5., 0., 0.]))
        .unwrap();
    assert_eq!(tick(&mut scene), [5., 2., 0.]);
    scene.set_active(parent, false).unwrap();
    assert!(tick(&mut scene)[1] < 2.);
}

#[test]
fn weld_with_authored_relative_rotation_runs_oriented_joints_and_v8() {
    // A mesh-free weld with a non-identity relative rotation is a valid
    // oriented joint: preflight accepts it, the owner is projected onto the
    // target anchor and rotated to `target_rotation * relative_rotation`, and
    // the scene checkpoints the v8 joint layout.
    let mut scene = SceneGraph::new(2);
    let target = scene.spawn(None, body_transform_3d([0.; 3])).unwrap();
    let owner = dynamic(&mut scene, [0., 2., 0.]);
    scene
        .insert_component(
            owner,
            PhysicsJoint {
                kind: PhysicsJointKind::Fixed {
                    relative_rotation: Quat::from_rotation_z(0.2).to_array(),
                },
                ..fixed([0.; 3], [0.; 3])
            },
        )
        .unwrap();
    crate::validate_physics_joints(&scene, |_| Some(target)).unwrap();
    let mut solver = Scene3dPhysics::build_with_joints(&scene, 2, |_| Some(target)).unwrap();
    assert!(solver.use_oriented_step());
    assert!(solver.angular_state(owner).is_some());
    solver.step(&mut scene, [0.; 3], 1. / 60., 8).unwrap();
    let (center, _, _) = solver.body_state(owner).unwrap();
    assert!(
        center[0].abs() < 0.02 && center[1].abs() < 0.02 && center[2].abs() < 0.02,
        "weld must bring the owner anchor onto the target anchor: {center:?}"
    );
    let (_, orientation) = solver.angular_state(owner).unwrap();
    let expected = Quat::from_rotation_z(0.2).to_array().map(f64::from);
    let dot = (0..4)
        .map(|i| orientation[i] * expected[i])
        .sum::<f64>()
        .abs();
    assert!(1.0 - dot < 1e-6, "weld orientation {orientation:?}");
    solver.validate_scene_positions(&scene).unwrap();
    let identify = |node: NodeId| (node == owner).then(|| ObjectId("owner".into()));
    let saved = solver.checkpoint(identify).unwrap();
    assert_eq!(serde_json::to_value(&saved).unwrap()["version"], 8);
    let mut restored = Scene3dPhysics::build_with_joints(&scene, 2, |_| Some(target)).unwrap();
    restored
        .restore(&saved, |id| (id.0 == "owner").then_some(owner))
        .unwrap();
    assert!(restored.use_oriented_step());
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);
}

#[test]
fn only_one_solver_owns_a_root() {
    let mut scene = SceneGraph::new(1);
    let a = sphere(&mut scene, [0., 2., 0.]);
    scene
        .insert_component(
            a,
            RigidBody3D {
                size: [0.5; 3],
                mass: 1.,
                restitution: 0.,
                friction: 0.6,
            },
        )
        .unwrap();
    assert!(Scene3dPhysics::build(&scene, 2).is_err());
    assert!(crate::validate_game_descriptors(&scene, 3).is_err());
}

#[test]
fn synchronizing_an_invalid_tail_does_not_teleport_the_first_body() {
    let mut scene = SceneGraph::new(2);
    let a = dynamic(&mut scene, [0., 2., 0.]);
    let b = sphere(&mut scene, [5., 2., 0.]);
    let mut solver = Scene3dPhysics::build(&scene, 2).unwrap();
    scene.set_local(a, body_transform_3d([1., 2., 0.])).unwrap();
    scene.remove_subtree(b).unwrap();
    assert!(solver.sync_from_scene(&scene).is_err());
    assert_eq!(solver.body_state(a).unwrap().0, [0., 2., 0.]);
}

fn divider(scene: &mut SceneGraph) {
    let wall = scene.spawn(None, body_transform_3d([0.; 3])).unwrap();
    scene
        .insert_component(
            wall,
            StaticBody3D {
                size: [0.125, 4., 4.],
                restitution: 0.,
                friction: 0.,
            },
        )
        .unwrap();
}

#[test]
fn joint_sweep_a_stiff_spring_cannot_drag_its_owner_through_a_thin_wall() {
    let mut scene = SceneGraph::new(3);
    let post = scene.spawn(None, body_transform_3d([4., 0., 0.])).unwrap();
    let bob = sphere(&mut scene, [-3., 0., 0.]);
    divider(&mut scene);
    scene
        .insert_component(
            bob,
            PhysicsJoint {
                kind: PhysicsJointKind::DistanceSpring {
                    rest_length: 0.25,
                    stiffness: 1_000_000.,
                    damping: 2.,
                },
                ..fixed([0.; 3], [0.; 3])
            },
        )
        .unwrap();
    let mut solver = Scene3dPhysics::build_with_joints(&scene, 3, |_| Some(post)).unwrap();
    for _ in 0..10 {
        solver.step(&mut scene, [0.; 3], 1. / 60., 8).unwrap();
        let (x, v, _) = solver.sphere_state(bob).unwrap();
        assert!(
            (x[0] + 0.3125).abs() < 1e-12 && v[0].abs() < 1e-12,
            "{x:?} {v:?}"
        );
    }
}

#[test]
fn joint_sweep_an_impossible_target_leaves_scene_and_bodies_unchanged() {
    let mut scene = SceneGraph::new(4);
    let post = scene.spawn(None, body_transform_3d([-2., 0., 0.])).unwrap();
    let b = dynamic(&mut scene, [-2., 0., 0.]);
    let free = sphere(&mut scene, [4., 4., 0.]);
    divider(&mut scene);
    scene.insert_component(b, fixed([0.; 3], [0.; 3])).unwrap();
    let mut solver = Scene3dPhysics::build_with_joints(&scene, 4, |_| Some(post)).unwrap();
    solver.step(&mut scene, [0.; 3], 1. / 60., 8).unwrap();
    let state = solver.body_state(b);
    let free_state = solver.sphere_state(free);
    scene
        .set_local(post, body_transform_3d([3., 0., 0.]))
        .unwrap();
    let stamp = scene.change_token();
    assert!(
        solver
            .step(&mut scene, [0., -9.81, 0.], 1. / 60., 8)
            .is_err()
    );
    assert_eq!(solver.body_state(b), state);
    assert_eq!(solver.sphere_state(free), free_state);
    assert_eq!(stamp, scene.change_token());
    scene
        .set_local(post, body_transform_3d([-1., 0., 0.]))
        .unwrap();
    solver
        .step(&mut scene, [0., -9.81, 0.], 1. / 60., 8)
        .unwrap();
    assert_eq!(solver.body_state(b).unwrap().0, [-1., 0., 0.]);
}

#[test]
fn joint_sweep_impact_stops_the_whole_welded_pair() {
    let mut scene = SceneGraph::new(3);
    let back = dynamic(&mut scene, [-3., 0., 0.]);
    let front = sphere(&mut scene, [-2., 0., 0.]);
    divider(&mut scene);
    scene
        .insert_component(back, fixed([-1., 0., 0.], [0.; 3]))
        .unwrap();
    let mut solver = Scene3dPhysics::build_with_joints(&scene, 3, |_| Some(front)).unwrap();
    for id in [front, back] {
        assert!(solver.set_linear_velocity(id, [220., 0., 0.]).unwrap());
    }
    solver.step(&mut scene, [0.; 3], 1. / 60., 8).unwrap();
    let (a, v, _) = solver.sphere_state(front).unwrap();
    let (b, w, _) = solver.body_state(back).unwrap();
    assert!(
        (a[0] + 0.3125).abs() < 1e-12 && (b[0] + 1.3125).abs() < 1e-12,
        "{a:?} {b:?}"
    );
    assert_eq!(v, [0.; 3]);
    assert_eq!(w, v);
}
