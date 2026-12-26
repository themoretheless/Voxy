//! CPU-only 2D scene extraction check: no window or GPU is required.
use glam::Vec2;
use voxy_gameplay::{
    Scene2dOptions, Sprite2D, Tile2D, TileMap2D, extract_scene_2d, sprite_transform_2d,
};
use voxy_render::{Sprite, SpriteBatch};
use voxy_scene::SceneGraph;

fn main() {
    let mut scene = SceneGraph::new(8);
    let sprite = scene
        .spawn(
            None,
            sprite_transform_2d(Vec2::new(20.0, 30.0), Vec2::new(2.0, 2.0), 0.0),
        )
        .expect("sprite node");
    scene
        .insert_component(
            sprite,
            Sprite2D {
                texture: "atlas".into(),
                size: [8.0, 8.0],
                pivot: [0.5, 0.5],
                uv_min: [0.0, 0.0],
                uv_max: [0.5, 0.5],
                color: [1.0; 4],
                layer: 2,
                order: 0,
                flip_x: false,
                flip_y: false,
            },
        )
        .expect("sprite component");
    let tiles = scene.spawn(None, Default::default()).expect("tile node");
    scene
        .insert_component(
            tiles,
            TileMap2D {
                texture: "tiles".into(),
                width: 2,
                height: 2,
                tile_size: [16.0, 16.0],
                origin: [0.0, 0.0],
                layer: 1,
                order: 0,
                tiles: vec![
                    None,
                    Some(Tile2D {
                        uv_min: [0.0, 0.0],
                        uv_max: [0.5, 0.5],
                        color: [1.0; 4],
                    }),
                    Some(Tile2D {
                        uv_min: [0.5, 0.0],
                        uv_max: [1.0, 0.5],
                        color: [0.8, 0.9, 1.0, 1.0],
                    }),
                    None,
                ],
            },
        )
        .expect("tile-map component");

    let snapshot = extract_scene_2d(
        &scene,
        Scene2dOptions {
            camera: [-100.0, -100.0, 100.0, 100.0],
            max_quads: 16,
            pixels_per_unit: 1.0,
        },
    )
    .expect("2D extraction");
    assert_eq!(snapshot.quads.len(), 3);
    assert_eq!(snapshot.quads[0].texture, "tiles");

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
            .expect("sprite admission");
    }
    let mesh = batch.mesh().expect("2D mesh");
    println!(
        "scene2d: {} quads, {} vertices, {} indices",
        snapshot.quads.len(),
        mesh.vertices().len(),
        mesh.indices().len()
    );
}
