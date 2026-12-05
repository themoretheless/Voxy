//! CPU-only tile-map batching check; no GPU or window is required.
use glam::Vec2;
use voxy_render::{SpriteBatch, Tile, TileMap, TileMapView};

fn main() {
    let tile_size = Vec2::new(16.0, 16.0);
    let mut map = TileMap::new(8, 4, tile_size, 32).expect("bounded map");
    let grass = Tile::new(Vec2::ZERO, Vec2::new(0.5, 0.5), [1.0; 4]).expect("tile");
    let stone = Tile::new(
        Vec2::new(0.5, 0.0),
        Vec2::new(1.0, 0.5),
        [0.8, 0.8, 0.8, 1.0],
    )
    .expect("tile");
    let mut filled = 0;
    for y in 0..4 {
        for x in 0..8 {
            if (x + y) % 3 != 0 {
                map.set(x, y, Some(if (x + y) % 2 == 0 { grass } else { stone }))
                    .expect("in-bounds tile");
                filled += 1;
            }
        }
    }
    let mut batch = SpriteBatch::new(32);
    let pushed = map
        .push_visible(
            &mut batch,
            TileMapView {
                bounds: [0.0, 0.0, 8.0 * tile_size.x, 4.0 * tile_size.y],
                origin: Vec2::ZERO,
                pixels_per_unit: 1.0,
            },
        )
        .expect("visible batch");
    assert_eq!(pushed, filled);
    let mesh = batch.mesh().expect("mesh");
    println!(
        "tilemap: {pushed}/{filled} visible tiles, {} vertices, {} indices",
        mesh.vertices().len(),
        mesh.indices().len()
    );
}
