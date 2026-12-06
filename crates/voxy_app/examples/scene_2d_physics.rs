//! CPU-only 2D scene physics + sprite extraction check.
use glam::Vec2;
use voxy_gameplay::{
    RigidBody2D, Scene2dOptions, Scene2dPhysics, Sprite2D, StaticBody2D, body_transform_2d,
    extract_scene_2d,
};
use voxy_render::{Sprite, SpriteBatch};
use voxy_scene::SceneGraph;

fn sprite() -> Sprite2D {
    Sprite2D {
        texture: "atlas".into(),
        size: [1.0, 1.0],
        pivot: [0.5, 0.5],
        uv_min: [0.0, 0.0],
        uv_max: [0.5, 0.5],
        color: [1.0; 4],
        layer: 0,
        order: 0,
        flip_x: false,
        flip_y: false,
    }
}

fn dynamic_body() -> RigidBody2D {
    RigidBody2D {
        size: [1.0, 1.0],
        mass: 1.0,
        restitution: 0.0,
        friction: 0.6,
    }
}

fn main() {
    let mut scene = SceneGraph::new(4);
    let floor = scene
        .spawn(None, body_transform_2d([0.0, -0.5]))
        .expect("floor");
    scene
        .insert_component(
            floor,
            StaticBody2D {
                size: [10.0, 1.0],
                restitution: 0.0,
                friction: 0.8,
            },
        )
        .expect("static");
    let lower = scene
        .spawn(None, body_transform_2d([0.0, 2.0]))
        .expect("lower");
    scene.insert_component(lower, dynamic_body()).expect("body");
    scene.insert_component(lower, sprite()).expect("sprite");
    let upper = scene
        .spawn(None, body_transform_2d([0.0, 4.0]))
        .expect("upper");
    scene.insert_component(upper, dynamic_body()).expect("body");
    scene.insert_component(upper, sprite()).expect("sprite");

    let mut physics = Scene2dPhysics::build(&scene, 8).expect("physics");
    for _ in 0..240 {
        physics
            .step(&mut scene, [0.0, -9.81], 1.0 / 60.0, 12)
            .expect("step");
    }
    let snapshot = extract_scene_2d(
        &scene,
        Scene2dOptions {
            camera: [-10.0, -10.0, 10.0, 10.0],
            max_quads: 8,
            pixels_per_unit: 1.0,
        },
    )
    .expect("extract");
    let mut batch = SpriteBatch::new(snapshot.quads.len());
    for quad in &snapshot.quads {
        batch
            .push(Sprite {
                center: Vec2::from_array(quad.center),
                size: Vec2::from_array(quad.size),
                rotation: quad.rotation,
                uv_min: Vec2::from_array(quad.uv_min),
                uv_max: Vec2::from_array(quad.uv_max),
                color: quad.color,
            })
            .expect("sprite");
    }
    let mesh = batch.mesh().expect("mesh");
    let lower_y = scene.local(lower).expect("lower").translation.y;
    let upper_y = scene.local(upper).expect("upper").translation.y;
    assert!((lower_y - 0.5).abs() < 0.05);
    assert!((upper_y - 1.5).abs() < 0.1);
    println!(
        "scene2d-physics: bodies={} statics={} quads={} vertices={}",
        physics.body_count(),
        physics.static_count(),
        snapshot.quads.len(),
        mesh.vertices().len()
    );
}
