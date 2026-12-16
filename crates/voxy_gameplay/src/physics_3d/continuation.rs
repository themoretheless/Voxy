use super::*;

fn dynamic(scene: &mut SceneGraph, center: [f32; 3]) -> NodeId {
    let node = scene.spawn(None, body_transform_3d(center)).unwrap();
    scene
        .insert_component(
            node,
            RigidBody3D {
                size: [0.5; 3],
                mass: 1.,
                restitution: 0.,
                friction: 0.6,
            },
        )
        .unwrap();
    node
}

fn asymmetric(scene: &mut SceneGraph) -> NodeId {
    let node = scene.spawn(None, body_transform_3d([3., 2., 1.])).unwrap();
    scene
        .insert_component(
            node,
            RigidComposite3D {
                parts: [0., 2.]
                    .map(|x| CompositePart3D {
                        center: [x, 0., 0.],
                        size: [0.5; 3],
                        ..Default::default()
                    })
                    .to_vec(),
                mass: 4.,
                restitution: 0.,
                friction: 0.6,
            },
        )
        .unwrap();
    node
}

#[test]
fn precision_and_runtime_edits_survive_json_and_owner_reordering() {
    let mut scene = SceneGraph::new(2);
    let b = dynamic(&mut scene, [0., 5., 0.]);
    let a = dynamic(&mut scene, [5., 3., 0.]);
    let mut before = Scene3dPhysics::build(&scene, 2).unwrap();
    before.set_mass(b, 2.3).unwrap();
    before.set_material(b, 0.31, 0.65).unwrap();
    before.apply_impulse(a, [0., -1.73, 0.]).unwrap();
    for _ in 0..17 {
        before
            .step(&mut scene, [0., -9.81, 0.], 1. / 60., 8)
            .unwrap();
    }
    let identity = |node| Some(ObjectId(if node == a { "a" } else { "b" }.into()));
    let saved = before.checkpoint(identity).unwrap();
    let bytes = serde_json::to_vec(&saved).unwrap();
    let saved = serde_json::from_slice(&bytes).unwrap();
    let mut after = Scene3dPhysics::build(&scene, 2).unwrap();
    after
        .restore(&saved, |id| Some(if id.0 == "a" { a } else { b }))
        .unwrap();
    for node in [a, b] {
        assert_eq!(before.body_state(node), after.body_state(node));
    }
    assert_eq!(after.checkpoint(identity).unwrap(), saved);
    for _ in 0..20 {
        for physics in [&mut before, &mut after] {
            physics
                .step(&mut scene, [0., -9.81, 0.], 1. / 60., 8)
                .unwrap();
        }
        assert_eq!(
            before.checkpoint(identity).unwrap(),
            after.checkpoint(identity).unwrap()
        );
    }
}

#[test]
fn legacy_motion_loads_but_a_missing_capsule_cannot_partially_overwrite_a_box() {
    let mut scene = SceneGraph::new(2);
    let b = dynamic(&mut scene, [0., 5., 0.]);
    let c = scene.spawn(None, body_transform_3d([3., 2., 1.])).unwrap();
    scene
        .insert_component(
            c,
            RigidCapsule3D {
                radius: 0.25,
                half_height: 0.5,
                mass: 1.,
                restitution: 0.,
                friction: 0.3,
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 2).unwrap();
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "box" => Some(b),
        "tube" => Some(c),
        _ => None,
    };
    let mut old = serde_json::json!({"version":1,"bodies":[{"owner":"box","velocity":[1.,2.,3.]}],
        "capsules":[{"owner":"tube","velocity":[4.,5.,6.],"sleeping":true}]});
    let restore =
        |p: &mut Scene3dPhysics, json| p.restore(&serde_json::from_value(json).unwrap(), resolve);
    restore(&mut physics, old.clone()).unwrap();
    assert_eq!(physics.body_state(b).unwrap().1, [1., 2., 3.]);
    assert_eq!(physics.capsule_state(c).unwrap().1, [4., 5., 6.]);
    assert!(physics.is_sleeping(c).unwrap());
    old["bodies"][0]["velocity"][1] = 8.into();
    old["capsules"][0]["owner"] = "missing".into();
    assert!(restore(&mut physics, old).is_err());
    assert_eq!(physics.body_state(b).unwrap().1, [1., 2., 3.]);
    let current = physics
        .checkpoint(|n| Some(ObjectId(if n == b { "box" } else { "tube" }.into())))
        .unwrap();
    let mut wire = serde_json::to_value(current).unwrap();
    wire["bodies"][0]["parts"][0]["velocity"][1] = 55_f64.to_bits().into();
    wire["capsules"][0]["parts"][0]["center"][0] = f64::NAN.to_bits().into();
    assert!(restore(&mut physics, wire).is_err());
    assert_eq!(physics.body_state(b).unwrap().1, [1., 2., 3.]);
}

#[test]
fn stale_late_owner_does_not_publish_earlier_spheres_or_advance_solver_time() {
    let mut scene = SceneGraph::new(2);
    let b = dynamic(&mut scene, [0., 5., 0.]);
    let s = scene.spawn(None, body_transform_3d([3., 2., 1.])).unwrap();
    scene
        .insert_component(
            s,
            RigidSphere3D {
                radius: 0.5,
                mass: 1.,
                restitution: 0.,
                friction: 0.3,
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 2).unwrap();
    let original = physics.sphere_state(s);
    let transform = scene.local(s).unwrap();
    scene.remove_subtree(b).unwrap();
    let token = scene.change_token();
    assert!(
        physics
            .step(&mut scene, [0., -9.81, 0.], 1. / 60., 8)
            .is_err()
    );
    assert_eq!(scene.local(s).unwrap(), transform);
    assert_eq!(physics.sphere_state(s), original);
    assert_eq!(scene.change_token(), token);
}

#[test]
fn asymmetric_compound_preserves_authored_origin_after_each_projection() {
    let mut scene = SceneGraph::new(1);
    let node = asymmetric(&mut scene);
    let mut physics = Scene3dPhysics::build(&scene, 2).unwrap();
    let transform = scene.local(node).unwrap();
    for _ in 0..20 {
        physics.step(&mut scene, [0.; 3], 1. / 60., 8).unwrap();
        assert_eq!(scene.local(node).unwrap(), transform);
        assert_eq!(physics.composite_state(node).unwrap().0, [3., 2., 1.]);
        assert_eq!(physics.bodies[1].body.center, [5., 2., 1.]);
    }
}

#[test]
fn compound_commands_reach_every_part_and_preserve_offsets_and_total_mass() {
    let mut scene = SceneGraph::new(1);
    let node = asymmetric(&mut scene);
    let mut physics = Scene3dPhysics::build(&scene, 2).unwrap();
    assert!(physics.set_translation(node, [9., 4., 3.]).unwrap());
    assert!(physics.set_sleeping(node, true));
    assert!(physics.bodies.iter().all(|b| b.body.sleeping));
    assert!(physics.set_material(node, 0.4, 0.7).unwrap());
    assert!(physics.set_mass(node, 8.).unwrap());
    assert!(physics.set_linear_velocity(node, [1., 0., 0.]).unwrap());
    assert!(physics.apply_impulse(node, [0., 16., 0.]).unwrap());
    for (i, b) in physics.bodies.iter().enumerate() {
        let b = b.body;
        assert_eq!(b.center, [9. + 2. * i as f64, 4., 3.]);
        assert_eq!(b.velocity, [1., 2., 0.]);
        assert!(!b.sleeping);
        assert_eq!([b.mass, b.friction, b.restitution], [4., 0.4, 0.7]);
    }
}

#[test]
fn different_shape_families_share_one_admission_limit() {
    let mut scene = SceneGraph::new(2);
    let s = scene.spawn(None, body_transform_3d([0., 1., 0.])).unwrap();
    scene
        .insert_component(
            s,
            RigidSphere3D {
                radius: 0.5,
                mass: 1.,
                restitution: 0.,
                friction: 0.3,
            },
        )
        .unwrap();
    asymmetric(&mut scene);
    assert!(Scene3dPhysics::build(&scene, 2).is_err());
    assert!(Scene3dPhysics::build(&scene, 3).is_ok());
}

#[path = "continuation_joint.rs"]
mod joint_regressions;

#[test]
fn uniform_scale_reaches_spherical_and_capsule_colliders() {
    let mut scene = SceneGraph::new(4);
    let spawn = |scene: &mut SceneGraph, x| {
        let mut local = body_transform_3d([x, 2., 0.]);
        local.scale = Vec3::splat(1.5);
        scene.spawn(None, local).unwrap()
    };
    let a = spawn(&mut scene, 0.);
    let b = spawn(&mut scene, 4.);
    let c = spawn(&mut scene, 8.);
    let d = spawn(&mut scene, 12.);
    scene
        .insert_component(
            a,
            RigidSphere3D {
                radius: 0.25,
                mass: 2.,
                restitution: 0.,
                friction: 0.6,
            },
        )
        .unwrap();
    scene
        .insert_component(
            b,
            StaticSphere3D {
                radius: 0.25,
                restitution: 0.,
                friction: 0.6,
            },
        )
        .unwrap();
    scene
        .insert_component(
            c,
            RigidCapsule3D {
                radius: 0.25,
                half_height: 0.75,
                mass: 2.,
                restitution: 0.,
                friction: 0.6,
            },
        )
        .unwrap();
    scene
        .insert_component(
            d,
            StaticCapsule3D {
                radius: 0.25,
                half_height: 0.75,
                restitution: 0.,
                friction: 0.6,
            },
        )
        .unwrap();
    let p = Scene3dPhysics::build(&scene, 4).unwrap();
    assert_eq!(p.spheres[0].body.radius, 0.375);
    assert_eq!(p.sphere_statics[0].radius, 0.375);
    assert_eq!(p.capsules[0].body.radius, 0.375);
    assert_eq!(p.capsule_statics[0].radius, 0.375);
    assert_eq!(p.capsules[0].body.half_segment, 1.125);
    assert_eq!(p.capsule_statics[0].half_segment, 1.125);
    let mut local = scene.local(a).unwrap();
    local.scale.y = 2.;
    scene.set_local(a, local).unwrap();
    assert!(Scene3dPhysics::build(&scene, 4).is_err());
}

#[test]
fn precise_centres_survive_subpixel_motion_and_preserve_planar_depth() {
    let mut scene = SceneGraph::new(2);
    let b = dynamic(&mut scene, [0.; 3]);
    let c = scene.spawn(None, body_transform_3d([0.; 3])).unwrap();
    scene
        .insert_component(
            c,
            crate::RigidBody2D {
                size: [1.; 2],
                mass: 1.,
                friction: 0.4,
                restitution: 0.,
            },
        )
        .unwrap();
    let center = glam::DVec3::new(100_000_000.125, 3., 8_000_000.75);
    for node in [b, c] {
        scene.set_precise_translation(node, center).unwrap();
    }
    let mut physics = Scene3dPhysics::build(&scene, 2).unwrap();
    let mut planar = crate::Scene2dPhysics::build(&scene, 2).unwrap();
    assert_eq!(physics.body_state(b).unwrap().0, center.to_array());
    assert_eq!(
        planar.body_state(c).unwrap().0,
        center.truncate().to_array()
    );
    physics.set_linear_velocity(b, [0.25, 0., 0.]).unwrap();
    planar.set_linear_velocity(c, [0.25, 0.]).unwrap();
    for _ in 0..12 {
        physics.step(&mut scene, [0.; 3], 1. / 60., 4).unwrap();
        planar.step(&mut scene, [0.; 2], 1. / 60., 4).unwrap();
    }
    let p = scene.local_translation_f64(b).unwrap();
    assert!(p.x > center.x + 0.049);
    assert_eq!(p, scene.local_translation_f64(c).unwrap());
    assert_eq!(p.z, center.z);
    assert_eq!(p.to_array(), physics.body_state(b).unwrap().0);
}

#[test]
fn inconsistent_compound_checkpoint_never_changes_other_parts() {
    let mut scene = SceneGraph::new(1);
    let owner = asymmetric(&mut scene);
    let mut solver = Scene3dPhysics::build(&scene, 2).unwrap();
    let id = |_| Some(ObjectId("root".into()));
    let initial = solver.checkpoint(id).unwrap();
    for key in ["center", "velocity", "mass", "sleeping", "friction"] {
        let mut json = serde_json::to_value(&initial).unwrap();
        let part = &mut json["bodies"][0]["parts"][1];
        match key {
            "center" | "velocity" => part[key][0] = 12_f64.to_bits().into(),
            "sleeping" => part[key] = true.into(),
            _ => part[key] = 0.01_f64.to_bits().into(),
        }
        let changed = serde_json::from_value(json).unwrap();
        assert!(solver.restore(&changed, |_| Some(owner)).is_err(), "{key}");
        assert_eq!(solver.checkpoint(id).unwrap(), initial);
    }
}

#[test]
fn offset_static_composite_cannot_silently_use_an_unrelated_parent_space() {
    let mut scene = SceneGraph::new(2);
    let parent = scene.spawn(None, body_transform_3d([4., 0., 0.])).unwrap();
    let child = scene
        .spawn(Some(parent), body_transform_3d([0., 0., 0.]))
        .unwrap();
    scene
        .insert_component(
            child,
            CompositeCollider3D {
                parts: vec![CompositePart3D {
                    center: [1., 0., 0.],
                    size: [0.5; 3],
                    ..Default::default()
                }],
            },
        )
        .unwrap();
    let solver = Scene3dPhysics::build(&scene, 1).unwrap();
    assert_eq!(solver.statics[0].center, [5., 0., 0.]);
}
