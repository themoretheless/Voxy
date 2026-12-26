//! Command barriers can run even when the frame contains no fixed steps.
use crate::{RigidBody2D, RigidBody3D, StaticBody3D, synchronize_rigid_bodies};
use crate::{Scene2dPhysics, Scene3dPhysics};
use voxy_scene::{NodeId, SceneGraph, Transform};

fn spatial(scene: &mut SceneGraph, y: f32) -> NodeId {
    let node = scene
        .spawn(
            None,
            Transform {
                translation: glam::Vec3::Y * y,
                ..Transform::default()
            },
        )
        .unwrap();
    scene
        .insert_component(
            node,
            RigidBody3D {
                size: [1.; 3],
                mass: 2.,
                restitution: 0.,
                friction: 0.5,
            },
        )
        .unwrap();
    node
}

#[test]
fn invalid_3d_growth_cannot_commit_a_prepared_planar_change() {
    let mut scene = SceneGraph::new(3);
    let first = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(
            first,
            RigidBody2D {
                size: [1.; 2],
                mass: 2.,
                restitution: 0.,
                friction: 0.5,
            },
        )
        .unwrap();
    let second = spatial(&mut scene, 2.);
    let extra = spatial(&mut scene, 4.);
    scene.set_active(extra, false).unwrap();
    let mut plane = Scene2dPhysics::build(&scene, 1).unwrap();
    let mut space = Scene3dPhysics::build(&scene, 1).unwrap();
    plane.set_linear_velocity(first, [0.25, -2.]).unwrap();
    space.set_linear_velocity(second, [0., 1., 0.]).unwrap();
    let flat = plane.body_state(first);
    let solid = space.body_state(second);
    scene.set_active(first, false).unwrap();
    scene.set_active(extra, true).unwrap();
    assert!(
        synchronize_rigid_bodies(&scene, Some(&mut plane), Some(&mut space), |_| None).is_err()
    );
    assert_eq!(plane.body_state(first), flat);
    assert_eq!(space.body_state(second), solid);
    assert!(space.body_state(extra).is_none());
    scene.set_active(extra, false).unwrap();
    synchronize_rigid_bodies(&scene, Some(&mut plane), Some(&mut space), |_| None).unwrap();
    assert!(plane.body_state(first).is_none());
    assert_eq!(space.body_state(second), solid);
    scene.set_active(first, true).unwrap();
    synchronize_rigid_bodies(&scene, Some(&mut plane), Some(&mut space), |_| None).unwrap();
    assert_eq!(plane.body_state(first).unwrap().1, [0.; 2]);
}

#[test]
fn owner_changes_preserve_unrelated_exact_state_and_runtime_edits() {
    let mut scene = SceneGraph::new(4);
    let flying = spatial(&mut scene, 3.);
    let extra = spatial(&mut scene, 9.);
    let ground = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(
            ground,
            StaticBody3D {
                size: [3., 0.5, 3.],
                restitution: 0.,
                friction: 0.5,
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    physics.set_mass(flying, 3.251).unwrap();
    physics.set_material(flying, 0.23, 0.65).unwrap();
    physics.apply_impulse(flying, [0.1, 0., 0.]).unwrap();
    physics
        .step(&mut scene, [0., -9.81, 0.], 1. / 60., 8)
        .unwrap();
    let state = physics.body_state(flying).unwrap();
    assert_ne!(state.0[1], scene.local_translation_f64(flying).unwrap().y);
    let identify = |node| {
        Some(voxy_scene::ObjectId(
            if node == flying { "a" } else { "b" }.into(),
        ))
    };
    let saved = physics.checkpoint(identify).unwrap();

    // No topology change. The static box moves in place.
    let revision = scene.structure_revision();
    let mut moved = scene.local(ground).unwrap();
    moved.translation.y = -10.;
    scene.set_local(ground, moved).unwrap();
    assert_eq!(revision, scene.structure_revision());
    synchronize_rigid_bodies(&scene, None, Some(&mut physics), |_| None).unwrap();
    assert_eq!(physics.checkpoint(identify).unwrap(), saved);
    for _ in 0..120 {
        physics
            .step(&mut scene, [0., -9.81, 0.], 1. / 60., 8)
            .unwrap();
        synchronize_rigid_bodies(&scene, None, Some(&mut physics), |_| None).unwrap();
    }
    assert!(physics.body_state(flying).unwrap().0[1] < -9.);

    // A descriptor changed through mutable access, also without a hierarchy edit.
    let retained = physics.body_state(flying);
    scene
        .component_mut::<RigidBody3D>(extra)
        .unwrap()
        .unwrap()
        .mass = 0.;
    assert_eq!(revision, scene.structure_revision());
    assert!(synchronize_rigid_bodies(&scene, None, Some(&mut physics), |_| None).is_err());
    assert_eq!(physics.body_state(flying), retained);
    scene
        .component_mut::<RigidBody3D>(extra)
        .unwrap()
        .unwrap()
        .mass = 4.;
    scene
        .set_precise_translation(extra, glam::DVec3::new(1., 100_000_000.125, -4.))
        .unwrap();
    synchronize_rigid_bodies(&scene, None, Some(&mut physics), |_| None).unwrap();
    assert_eq!(physics.body_state(flying), retained);
    let moved = physics.body_state(extra).unwrap();
    assert_eq!(moved.0, [1., 100_000_000.125, -4.]);
    assert_eq!(moved.1, [0.; 3]);
}
