//! World-space 2D sprite and tile-map descriptors with bounded extraction.
//!
//! A 2D layer stays separate from the 3D scene renderer: descriptors are
//! validated in the scene, extraction produces owned quads sorted by layer and
//! order, and a presentation adapter builds sprite geometry. Only Z-axis node
//! rotation and positive X/Y scale are accepted; a sheared or tilted 3D
//! transform is rejected instead of being silently projected.
use crate::GameplayError;
use glam::{Mat4, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};
use voxy_scene::{NodeId, SceneGraph};

const MAX_TEXTURE_ID_BYTES: usize = 1024;
const MAX_SPRITE_SIZE: f32 = 16_384.0;
const MAX_TILEMAP_CELLS: usize = 65_536;

fn default_pivot() -> [f32; 2] {
    [0.5, 0.5]
}
fn default_uv_min() -> [f32; 2] {
    [0.0, 0.0]
}
fn default_uv_max() -> [f32; 2] {
    [1.0, 1.0]
}
fn default_color() -> [f32; 4] {
    [1.0; 4]
}

fn valid_texture(texture: &str) -> bool {
    !texture.is_empty()
        && texture.len() <= MAX_TEXTURE_ID_BYTES
        && !texture.chars().any(char::is_control)
}

/// One atlas sprite anchored at the owning node's translation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sprite2D {
    pub texture: String,
    pub size: [f32; 2],
    #[serde(default = "default_pivot")]
    pub pivot: [f32; 2],
    #[serde(default = "default_uv_min")]
    pub uv_min: [f32; 2],
    #[serde(default = "default_uv_max")]
    pub uv_max: [f32; 2],
    #[serde(default = "default_color")]
    pub color: [f32; 4],
    #[serde(default)]
    pub layer: i16,
    #[serde(default)]
    pub order: i32,
    #[serde(default)]
    pub flip_x: bool,
    #[serde(default)]
    pub flip_y: bool,
}

impl Sprite2D {
    #[must_use]
    pub fn valid(&self) -> bool {
        valid_texture(&self.texture)
            && self.size.iter().all(|value| value.is_finite())
            && self.size.iter().all(|value| *value > 0.0)
            && self.size.iter().all(|value| *value <= MAX_SPRITE_SIZE)
            && self
                .pivot
                .iter()
                .all(|value| value.is_finite() && (0.0..=1.0).contains(value))
            && self.uv_min.iter().all(|value| value.is_finite())
            && self.uv_max.iter().all(|value| value.is_finite())
            && self.uv_min[0] < self.uv_max[0]
            && self.uv_min[1] < self.uv_max[1]
            && self
                .color
                .iter()
                .all(|value| value.is_finite() && (0.0..=1.0).contains(value))
    }
}

/// One atlas cell in a [`TileMap2D`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tile2D {
    pub uv_min: [f32; 2],
    pub uv_max: [f32; 2],
    #[serde(default = "default_color")]
    pub color: [f32; 4],
}

impl Tile2D {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.uv_min.iter().all(|value| value.is_finite())
            && self.uv_max.iter().all(|value| value.is_finite())
            && self.uv_min[0] < self.uv_max[0]
            && self.uv_min[1] < self.uv_max[1]
            && self
                .color
                .iter()
                .all(|value| value.is_finite() && (0.0..=1.0).contains(value))
    }
}

/// Row-major tile grid in the owning node's local space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TileMap2D {
    pub texture: String,
    pub width: u32,
    pub height: u32,
    pub tile_size: [f32; 2],
    #[serde(default)]
    pub origin: [f32; 2],
    #[serde(default)]
    pub layer: i16,
    #[serde(default)]
    pub order: i32,
    /// `width * height` cells in row-major order; `None` is an empty cell.
    pub tiles: Vec<Option<Tile2D>>,
}

impl TileMap2D {
    #[must_use]
    pub fn valid(&self) -> bool {
        let Some(count) = (self.width as usize).checked_mul(self.height as usize) else {
            return false;
        };
        valid_texture(&self.texture)
            && self.width > 0
            && self.height > 0
            && count <= MAX_TILEMAP_CELLS
            && self.tiles.len() == count
            && self.tile_size.iter().all(|value| value.is_finite())
            && self.tile_size.iter().all(|value| *value > 0.0)
            && self.tile_size.iter().all(|value| *value <= MAX_SPRITE_SIZE)
            && self.origin.iter().all(|value| value.is_finite())
            && self.tiles.iter().flatten().all(Tile2D::valid)
    }
}

/// Owned world-space quad ready for a sprite-batch adapter.
#[derive(Clone, Debug, PartialEq)]
pub struct SpriteQuad {
    pub owner: NodeId,
    pub texture: String,
    pub center: [f32; 2],
    pub size: [f32; 2],
    pub rotation: f32,
    pub uv_min: [f32; 2],
    pub uv_max: [f32; 2],
    pub color: [f32; 4],
    pub layer: i16,
    pub order: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scene2dSnapshot {
    /// `[min_x, min_y, max_x, max_y]` in world units.
    pub camera: [f32; 4],
    /// Painter order: layer, then order, then scene-slot order.
    pub quads: Vec<SpriteQuad>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scene2dOptions {
    pub camera: [f32; 4],
    pub max_quads: usize,
    /// Logical pixels per world unit; `0.0` disables center snapping.
    pub pixels_per_unit: f32,
}

impl Default for Scene2dOptions {
    fn default() -> Self {
        Self {
            camera: [0.0, 0.0, 1920.0, 1080.0],
            max_quads: 4096,
            pixels_per_unit: 1.0,
        }
    }
}

/// Extracts active sprites and tile-map cells into one bounded, sorted list.
///
/// Empty cells, inactive hierarchies and quads outside the camera are skipped.
/// The camera is an axis-aligned world-space rectangle; rotated quads use a
/// conservative expanded AABB for culling. The owned output does not borrow the
/// scene and can be published to a presentation owner.
/// # Errors
/// Rejects invalid options, malformed descriptors, non-Z transforms, layout
/// overflow and a quad count above `max_quads`.
pub fn extract_scene_2d(
    scene: &SceneGraph,
    options: Scene2dOptions,
) -> Result<Scene2dSnapshot, GameplayError> {
    if options.max_quads == 0
        || options.camera.iter().any(|value| !value.is_finite())
        || options.camera[0] > options.camera[2]
        || options.camera[1] > options.camera[3]
        || !options.pixels_per_unit.is_finite()
        || options.pixels_per_unit < 0.0
    {
        return Err("invalid 2D extraction options".into());
    }
    for (_, sprite) in scene.components::<Sprite2D>() {
        if !sprite.valid() {
            return Err("invalid game.sprite-2d.v1".into());
        }
    }
    for (_, map) in scene.components::<TileMap2D>() {
        if !map.valid() {
            return Err("invalid game.tilemap-2d.v1".into());
        }
    }
    let mut quads = Vec::new();
    for (owner, _, _) in scene.nodes() {
        if !scene.active_in_hierarchy(owner)? {
            continue;
        }
        if let Some(sprite) = scene.component::<Sprite2D>(owner)? {
            let (center, scale, rotation) = node_2d_transform(scene.world_matrix(owner)?)?;
            if scale.min_element() <= 0.0 {
                continue;
            }
            let size = Vec2::from_array(sprite.size) * scale;
            let pivot = Vec2::from_array(sprite.pivot);
            let offset = rotate_2d((Vec2::splat(0.5) - pivot) * size, rotation);
            let center = snap_2d(center + offset, options.pixels_per_unit);
            if !visible(center, size, rotation, options.camera) {
                continue;
            }
            let (uv_min, uv_max) = flipped_uv(sprite);
            push_quad(
                &mut quads,
                SpriteQuad {
                    owner,
                    texture: sprite.texture.clone(),
                    center: center.to_array(),
                    size: size.to_array(),
                    rotation,
                    uv_min,
                    uv_max,
                    color: sprite.color,
                    layer: sprite.layer,
                    order: sprite.order,
                },
                options.max_quads,
            )?;
        }
        if let Some(map) = scene.component::<TileMap2D>(owner)? {
            let (origin, scale, rotation) = node_2d_transform(scene.world_matrix(owner)?)?;
            if scale.min_element() <= 0.0 {
                continue;
            }
            let tile_size = Vec2::from_array(map.tile_size);
            let local_origin = Vec2::from_array(map.origin);
            for y in 0..map.height as usize {
                for x in 0..map.width as usize {
                    let Some(tile) = map.tiles[y * map.width as usize + x] else {
                        continue;
                    };
                    let local = local_origin
                        + (Vec2::new(x as f32, y as f32) + Vec2::splat(0.5)) * tile_size;
                    let center = rotate_2d(local * scale, rotation) + Vec2::new(origin.x, origin.y);
                    let size = tile_size * scale;
                    let center = snap_2d(center, options.pixels_per_unit);
                    if !visible(center, size, rotation, options.camera) {
                        continue;
                    }
                    push_quad(
                        &mut quads,
                        SpriteQuad {
                            owner,
                            texture: map.texture.clone(),
                            center: center.to_array(),
                            size: size.to_array(),
                            rotation,
                            uv_min: tile.uv_min,
                            uv_max: tile.uv_max,
                            color: tile.color,
                            layer: map.layer,
                            order: map.order,
                        },
                        options.max_quads,
                    )?;
                }
            }
        }
    }
    quads.sort_by_key(|quad| (quad.layer, quad.order));
    Ok(Scene2dSnapshot {
        camera: options.camera,
        quads,
    })
}

fn push_quad(
    quads: &mut Vec<SpriteQuad>,
    quad: SpriteQuad,
    max_quads: usize,
) -> Result<(), GameplayError> {
    if quads.len() >= max_quads {
        return Err("2D quad capacity exceeded".into());
    }
    quads.push(quad);
    Ok(())
}

fn node_2d_transform(matrix: Mat4) -> Result<(Vec2, Vec2, f32), GameplayError> {
    let x = matrix.x_axis.truncate();
    let y = matrix.y_axis.truncate();
    let center = Vec2::new(matrix.w_axis.x, matrix.w_axis.y);
    if x.z.abs() > 1e-4 || y.z.abs() > 1e-4 || !x.is_finite() || !y.is_finite() {
        return Err("2D extraction requires Z-only node rotation".into());
    }
    let scale = Vec2::new(x.length(), y.length());
    if !scale.is_finite() || !center.is_finite() {
        return Err("2D extraction transform is not finite".into());
    }
    if scale.min_element() > 0.0 {
        let shear = (x / scale.x).dot(y / scale.y);
        if shear.abs() > 1e-3 {
            return Err("2D extraction requires an unsheared node transform".into());
        }
        if x.x * y.y - x.y * y.x < 0.0 {
            return Err("2D extraction requires positive node scale".into());
        }
    }
    let rotation = x.y.atan2(x.x);
    if !rotation.is_finite() {
        return Err("2D extraction rotation is not finite".into());
    }
    Ok((center, scale, rotation))
}

fn rotate_2d(value: Vec2, rotation: f32) -> Vec2 {
    let (sin, cos) = rotation.sin_cos();
    Vec2::new(cos * value.x - sin * value.y, sin * value.x + cos * value.y)
}

fn snap_2d(value: Vec2, pixels_per_unit: f32) -> Vec2 {
    if pixels_per_unit > 0.0 {
        (value * pixels_per_unit).round() / pixels_per_unit
    } else {
        value
    }
}

fn visible(center: Vec2, size: Vec2, rotation: f32, camera: [f32; 4]) -> bool {
    let half = size * 0.5;
    let (sin, cos) = rotation.sin_cos();
    let extent = Vec2::new(
        (cos * half.x).abs() + (sin * half.y).abs(),
        (sin * half.x).abs() + (cos * half.y).abs(),
    );
    center.x + extent.x >= camera[0]
        && center.x - extent.x <= camera[2]
        && center.y + extent.y >= camera[1]
        && center.y - extent.y <= camera[3]
}

fn flipped_uv(sprite: &Sprite2D) -> ([f32; 2], [f32; 2]) {
    let flip_x = sprite.flip_x;
    let flip_y = sprite.flip_y;
    (
        [
            if flip_x {
                sprite.uv_max[0]
            } else {
                sprite.uv_min[0]
            },
            if flip_y {
                sprite.uv_max[1]
            } else {
                sprite.uv_min[1]
            },
        ],
        [
            if flip_x {
                sprite.uv_min[0]
            } else {
                sprite.uv_max[0]
            },
            if flip_y {
                sprite.uv_min[1]
            } else {
                sprite.uv_max[1]
            },
        ],
    )
}

/// Authoring helper for a transform with Z rotation and positive scale.
#[must_use]
pub fn sprite_transform_2d(translation: Vec2, scale: Vec2, rotation: f32) -> voxy_scene::Transform {
    voxy_scene::Transform {
        translation: Vec3::new(translation.x, translation.y, 0.0),
        rotation: Quat::from_rotation_z(rotation),
        scale: Vec3::new(scale.x, scale.y, 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_scene::Transform;

    fn sprite(layer: i16, order: i32) -> Sprite2D {
        Sprite2D {
            texture: "atlas".into(),
            size: [4.0, 2.0],
            pivot: [0.5, 0.5],
            uv_min: [0.25, 0.25],
            uv_max: [0.75, 0.75],
            color: [1.0; 4],
            layer,
            order,
            flip_x: false,
            flip_y: false,
        }
    }

    fn tile_map(layer: i16) -> TileMap2D {
        TileMap2D {
            texture: "tiles".into(),
            width: 2,
            height: 1,
            tile_size: [16.0, 16.0],
            origin: [0.0, 0.0],
            layer,
            order: 0,
            tiles: vec![
                None,
                Some(Tile2D {
                    uv_min: [0.0, 0.0],
                    uv_max: [0.5, 1.0],
                    color: [1.0; 4],
                }),
            ],
        }
    }

    #[test]
    fn sorts_layers_and_applies_transform_pivot_and_flip() {
        let mut scene = SceneGraph::new(4);
        let sprite_node = scene
            .spawn(
                None,
                sprite_transform_2d(Vec2::new(10.0, 20.0), Vec2::new(2.0, 2.0), 0.0),
            )
            .unwrap();
        scene.insert_component(sprite_node, sprite(2, 0)).unwrap();
        let map_node = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(map_node, tile_map(1)).unwrap();
        let snapshot = extract_scene_2d(
            &scene,
            Scene2dOptions {
                camera: [-100.0, -100.0, 100.0, 100.0],
                max_quads: 8,
                pixels_per_unit: 0.0,
            },
        )
        .unwrap();
        assert_eq!(snapshot.quads.len(), 2);
        assert_eq!(snapshot.quads[0].texture, "tiles");
        assert_eq!(snapshot.quads[0].center, [24.0, 8.0]);
        assert_eq!(snapshot.quads[0].size, [16.0, 16.0]);
        assert_eq!(snapshot.quads[1].center, [10.0, 20.0]);
        assert_eq!(snapshot.quads[1].size, [8.0, 4.0]);
    }

    #[test]
    fn flips_uvs_and_rejects_tilted_or_invalid_descriptors() {
        let mut scene = SceneGraph::new(2);
        let node = scene.spawn(None, Transform::default()).unwrap();
        let mut descriptor = sprite(0, 0);
        descriptor.flip_x = true;
        descriptor.flip_y = true;
        scene.insert_component(node, descriptor).unwrap();
        let snapshot = extract_scene_2d(
            &scene,
            Scene2dOptions {
                camera: [-10.0, -10.0, 10.0, 10.0],
                ..Scene2dOptions::default()
            },
        )
        .unwrap();
        assert_eq!(snapshot.quads[0].uv_min, [0.75, 0.75]);
        assert_eq!(snapshot.quads[0].uv_max, [0.25, 0.25]);
        scene
            .set_local(
                node,
                Transform {
                    rotation: Quat::from_rotation_x(0.5),
                    ..Transform::default()
                },
            )
            .unwrap();
        assert!(extract_scene_2d(&scene, Scene2dOptions::default()).is_err());
        scene.set_local(node, Transform::default()).unwrap();
        scene.component_mut::<Sprite2D>(node).unwrap().unwrap().size = [0.0, 1.0];
        assert!(extract_scene_2d(&scene, Scene2dOptions::default()).is_err());
    }

    #[test]
    fn skips_inactive_and_off_camera_quads_and_enforces_capacity() {
        let mut scene = SceneGraph::new(3);
        let visible = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(visible, sprite(0, 0)).unwrap();
        let hidden = scene
            .spawn(
                None,
                sprite_transform_2d(Vec2::new(1000.0, 0.0), Vec2::ONE, 0.0),
            )
            .unwrap();
        scene.insert_component(hidden, sprite(0, 0)).unwrap();
        let mut options = Scene2dOptions {
            camera: [-10.0, -10.0, 10.0, 10.0],
            max_quads: 2,
            pixels_per_unit: 0.0,
        };
        assert_eq!(extract_scene_2d(&scene, options).unwrap().quads.len(), 1);
        scene.set_active(visible, false).unwrap();
        assert!(extract_scene_2d(&scene, options).unwrap().quads.is_empty());
        scene.set_active(visible, true).unwrap();
        options.max_quads = 1;
        let second = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(second, sprite(0, 0)).unwrap();
        assert!(extract_scene_2d(&scene, options).is_err());
    }

    #[test]
    fn tile_map_rejects_mismatched_grid() {
        let mut map = tile_map(0);
        map.tiles.pop();
        assert!(!map.valid());
    }

    #[test]
    fn defaults_are_valid_for_a_minimal_sprite() {
        let descriptor: Sprite2D =
            serde_json::from_str(r#"{"texture":"atlas","size":[1,1]}"#).unwrap();
        assert!(descriptor.valid());
        assert_eq!(descriptor.pivot, [0.5, 0.5]);
        assert_eq!(descriptor.uv_max, [1.0, 1.0]);
    }
}
