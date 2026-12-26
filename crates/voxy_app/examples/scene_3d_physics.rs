//! CPU-only 3D scene rigid-box stack check.
use voxy_gameplay::{RigidBody3D, Scene3dPhysics, StaticBody3D, body_transform_3d};
use voxy_scene::SceneGraph;

fn body() -> RigidBody3D {
    RigidBody3D {
        size: [1.0; 3],
        mass: 1.0,
        restitution: 0.0,
        friction: 0.6,
    }
}

fn main() {
    let mut scene = SceneGraph::new(3);
    let floor = scene
        .spawn(None, body_transform_3d([0.0, -0.5, 0.0]))
        .expect("floor");
    scene
        .insert_component(
            floor,
            StaticBody3D {
                size: [10.0, 1.0, 10.0],
                restitution: 0.0,
                friction: 0.8,
            },
        )
        .expect("static");
    let lower = scene
        .spawn(None, body_transform_3d([0.0, 2.5, 0.0]))
        .expect("lower");
    scene.insert_component(lower, body()).expect("body");
    let upper = scene
        .spawn(None, body_transform_3d([0.0, 4.5, 0.0]))
        .expect("upper");
    scene.insert_component(upper, body()).expect("body");

    let mut physics = Scene3dPhysics::build(&scene, 8).expect("physics");
    for _ in 0..240 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .expect("step");
    }
    let lower = physics.body_state(lower).expect("lower state");
    let upper = physics.body_state(upper).expect("upper state");
    assert!((lower.0[1] - 0.5).abs() < 0.05);
    assert!(upper.0[1] > lower.0[1] + 0.9);
    println!(
        "scene3d: lower_y={:.3} upper_y={:.3} sleeping={}",
        lower.0[1],
        upper.0[1],
        lower.2 && upper.2
    );
}
