use super::*;
use voxy_scene::Transform;

#[test]
fn raycast_and_overlap_return_2d_owners() {
    let mut scene = SceneGraph::new(3);
    let floor = scene
        .spawn(
            None,
            Transform {
                translation: glam::Vec3::new(0.0, -0.5, 0.0),
                ..Default::default()
            },
        )
        .unwrap();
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
    let ball = scene
        .spawn(
            None,
            Transform {
                translation: glam::Vec3::new(0.0, 2.0, 0.0),
                ..Default::default()
            },
        )
        .unwrap();
    scene
        .insert_component(
            ball,
            RigidBody2D {
                size: [1.0, 1.0],
                mass: 1.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let physics = Scene2dPhysics::build(&scene, 8).unwrap();
    let hit = physics
        .raycast([0.0, 5.0], [0.0, -1.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.target, Ray2dTarget::Body(ball));
    assert_eq!(hit.owner, Some(ball));
    assert!((hit.distance - 2.5).abs() < 1e-9);
    let hits = physics.overlap_circle([0.0, 0.0], 0.5, 16).unwrap();
    assert!(hits.iter().any(|hit| hit.owner == Some(floor)));
    assert!(physics.raycast([0.0, 0.0], [0.0, 0.0], 1.0).is_err());
}
#[test]
fn impulses_and_velocity_update_2d_bodies() {
    let mut scene = SceneGraph::new(2);
    let ball = scene
        .spawn(
            None,
            Transform {
                translation: glam::Vec3::new(0.0, 2.0, 0.0),
                ..Default::default()
            },
        )
        .unwrap();
    scene
        .insert_component(
            ball,
            RigidBody2D {
                size: [1.0, 1.0],
                mass: 2.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    let mut physics = Scene2dPhysics::build(&scene, 4).unwrap();
    assert!(physics.set_linear_velocity(ball, [1.0, 0.0]).unwrap());
    assert_eq!(physics.body_state(ball).unwrap().1, [1.0, 0.0]);
    assert!(physics.apply_impulse(ball, [0.0, 4.0]).unwrap());
    assert_eq!(physics.body_state(ball).unwrap().1, [1.0, 2.0]);
    assert!(physics.apply_impulse(ball, [f64::NAN, 0.0]).is_err());
}
#[test]
fn teleporting_a_2d_body_updates_center_and_wakes_it() {
    let mut scene = SceneGraph::new(1);
    let owner = scene
        .spawn(
            None,
            Transform {
                translation: glam::Vec3::new(0.0, 2.0, 0.0),
                ..Default::default()
            },
        )
        .unwrap();
    scene
        .insert_component(
            owner,
            RigidBody2D {
                size: [1.0, 1.0],
                mass: 1.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    let mut physics = Scene2dPhysics::build(&scene, 2).unwrap();
    assert!(physics.set_translation(owner, [3.0, 4.0]).unwrap());
    assert_eq!(physics.body_state(owner).unwrap().0, [3.0, 4.0]);
    assert!(physics.set_translation(owner, [f64::NAN, 0.0]).is_err());
}
#[test]
fn sleeping_can_be_forced_on_and_off_in_2d() {
    let mut scene = SceneGraph::new(1);
    let owner = scene
        .spawn(
            None,
            Transform {
                translation: glam::Vec3::new(0.0, 2.0, 0.0),
                ..Default::default()
            },
        )
        .unwrap();
    scene
        .insert_component(
            owner,
            RigidBody2D {
                size: [1.0, 1.0],
                mass: 1.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    let mut physics = Scene2dPhysics::build(&scene, 2).unwrap();
    assert!(physics.set_sleeping(owner, true));
    assert!(physics.is_sleeping(owner).unwrap());
    assert!(physics.set_sleeping(owner, false));
    assert!(!physics.is_sleeping(owner).unwrap());
}
#[test]
fn material_and_mass_can_be_updated_in_2d() {
    let mut scene = SceneGraph::new(1);
    let owner = scene
        .spawn(
            None,
            Transform {
                translation: glam::Vec3::new(0.0, 2.0, 0.0),
                ..Default::default()
            },
        )
        .unwrap();
    scene
        .insert_component(
            owner,
            RigidBody2D {
                size: [1.0, 1.0],
                mass: 1.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    let mut physics = Scene2dPhysics::build(&scene, 2).unwrap();
    assert!(physics.set_material(owner, 0.9, 0.7).unwrap());
    assert!(physics.set_mass(owner, 3.0).unwrap());
    assert!(physics.set_material(owner, -1.0, 0.0).is_err());
    assert!(physics.set_mass(owner, 0.0).is_err());
}
