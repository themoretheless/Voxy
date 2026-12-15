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
use voxy_scene::{NodeId, ObjectId, SceneGraph};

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

fn default_true() -> bool {
    true
}

/// One sprite-sheet frame, expressed in normalized atlas UVs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpriteFrame2D {
    #[serde(default = "default_uv_min")]
    pub uv_min: [f32; 2],
    #[serde(default = "default_uv_max")]
    pub uv_max: [f32; 2],
}

impl SpriteFrame2D {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.uv_min
            .iter()
            .chain(self.uv_max.iter())
            .all(|value| value.is_finite() && (0.0..=1.0).contains(value))
            && self.uv_min[0] < self.uv_max[0]
            && self.uv_min[1] < self.uv_max[1]
    }
}

/// Authored event fired when playback enters `frame`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpriteAnimationEvent {
    pub frame: usize,
    pub name: String,
}

impl SpriteAnimationEvent {
    #[must_use]
    pub fn valid(&self) -> bool {
        !self.name.is_empty() && self.name.len() <= 128 && !self.name.chars().any(char::is_control)
    }
}

/// One fired sprite-animation event in the current fixed tick.
#[derive(Clone, Debug, PartialEq)]
pub struct SpriteEventFired {
    pub owner: NodeId,
    pub name: String,
    /// Normalized frame phase in `0..=1` at which the event fired.
    pub phase: f64,
}

/// Authored sprite-sheet animation. The runtime writes the current frame into
/// the owning [`Sprite2D`] before presentation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpriteAnimation2D {
    pub frames: Vec<SpriteFrame2D>,
    pub fps: f32,
    #[serde(default = "default_speed")]
    pub speed: f32,
    #[serde(default = "default_true")]
    pub looping: bool,
    #[serde(default = "default_true")]
    pub playing: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<SpriteAnimationEvent>,
}

fn default_speed() -> f32 {
    1.0
}

impl SpriteAnimation2D {
    #[must_use]
    pub fn valid(&self) -> bool {
        !self.frames.is_empty()
            && self.frames.len() <= 256
            && self.fps.is_finite()
            && self.fps > 0.0
            && self.fps <= 240.0
            && self.speed.is_finite()
            && (0.0..=100.0).contains(&self.speed)
            && self.frames.iter().all(SpriteFrame2D::valid)
            && self.events.len() <= 64
            && self
                .events
                .iter()
                .all(|event| event.valid() && event.frame < self.frames.len())
    }
}

#[derive(Clone, Debug)]
struct AnimationEntry {
    owner: NodeId,
    elapsed: f32,
    frame: usize,
}

/// Bounded sprite-animation clocks sampled from one scene generation.
#[derive(Clone, Debug)]
pub struct Scene2dAnimation {
    entries: Vec<AnimationEntry>,
    events: Vec<SpriteEventFired>,
}

impl Scene2dAnimation {
    /// Samples active `SpriteAnimation2D` components.
    /// # Errors
    /// Rejects malformed descriptors or more than 256 animated sprites.
    pub fn build(scene: &SceneGraph) -> Result<Self, GameplayError> {
        let mut entries = Vec::new();
        for (owner, animation) in scene.components::<SpriteAnimation2D>() {
            if !animation.valid() {
                return Err("invalid game.sprite-animation-2d.v1 descriptor".into());
            }
            if !scene.active_in_hierarchy(owner)? {
                continue;
            }
            if entries.len() >= 256 {
                return Err("scene 2D animation capacity".into());
            }
            entries.push(AnimationEntry {
                owner,
                elapsed: 0.0,
                frame: 0,
            });
        }
        Ok(Self {
            entries,
            events: Vec::new(),
        })
    }

    /// Advances all clocks and writes the selected current-frame UVs into the
    /// scene's `Sprite2D` components.
    /// # Errors
    /// Rejects nonfinite/negative `dt` or missing/invalid sprite components.
    pub fn step(&mut self, scene: &mut SceneGraph, dt: f32) -> Result<(), GameplayError> {
        if !dt.is_finite() || dt < 0.0 {
            return Err("invalid 2D animation delta".into());
        }
        self.events.clear();
        for entry in &mut self.entries {
            let Some(animation) = scene.component::<SpriteAnimation2D>(entry.owner)?.cloned()
            else {
                continue;
            };
            if animation.playing {
                entry.elapsed += dt * animation.speed;
            }
            let raw = (entry.elapsed * animation.fps).floor() as i64;
            let frame = if animation.looping {
                usize::try_from(raw.rem_euclid(animation.frames.len() as i64)).unwrap_or(0)
            } else {
                usize::try_from(raw.max(0))
                    .unwrap_or(usize::MAX)
                    .min(animation.frames.len() - 1)
            };
            let previous = entry.frame;
            let wrapped = previous > frame;
            let mut sequence = Vec::with_capacity(animation.frames.len());
            if frame > previous {
                sequence.extend(previous + 1..=frame);
            } else if wrapped {
                sequence.extend(previous + 1..animation.frames.len());
                sequence.extend(0..=frame);
            }
            for crossed in sequence {
                for event in &animation.events {
                    if event.frame == crossed && self.events.len() < 64 {
                        self.events.push(SpriteEventFired {
                            owner: entry.owner,
                            name: event.name.clone(),
                            phase: (crossed as f64 / animation.frames.len().max(1) as f64)
                                .clamp(0.0, 1.0),
                        });
                    }
                }
            }
            entry.frame = frame;
            let frame = &animation.frames[frame];
            let Some(sprite) = scene.component_mut::<Sprite2D>(entry.owner)? else {
                continue;
            };
            sprite.uv_min = frame.uv_min;
            sprite.uv_max = frame.uv_max;
        }
        Ok(())
    }

    /// Enables or disables playback for one animated sprite.
    /// # Errors
    /// Rejects missing animation components.
    pub fn set_playing(
        &mut self,
        scene: &mut SceneGraph,
        owner: NodeId,
        playing: bool,
    ) -> Result<bool, GameplayError> {
        let Some(animation) = scene.component_mut::<SpriteAnimation2D>(owner)? else {
            return Ok(false);
        };
        animation.playing = playing;
        Ok(true)
    }

    /// Sets a per-sprite speed multiplier in `[0, 100]`.
    /// # Errors
    /// Rejects nonfinite/out-of-range speed or missing animation components.
    pub fn set_speed(
        &mut self,
        scene: &mut SceneGraph,
        owner: NodeId,
        speed: f32,
    ) -> Result<bool, GameplayError> {
        if !speed.is_finite() || !(0.0..=100.0).contains(&speed) {
            return Err("invalid 2D animation speed".into());
        }
        let Some(animation) = scene.component_mut::<SpriteAnimation2D>(owner)? else {
            return Ok(false);
        };
        animation.speed = speed;
        Ok(true)
    }

    /// Scrubs one animated sprite to a zero-based frame and writes its UVs.
    /// # Errors
    /// Rejects out-of-range frames or missing animation components.
    pub fn set_frame(
        &mut self,
        scene: &mut SceneGraph,
        owner: NodeId,
        frame: usize,
    ) -> Result<bool, GameplayError> {
        let Some(animation) = scene.component::<SpriteAnimation2D>(owner)?.cloned() else {
            return Ok(false);
        };
        if frame >= animation.frames.len() {
            return Err("invalid 2D animation frame".into());
        }
        let Some(entry) = self.entries.iter_mut().find(|entry| entry.owner == owner) else {
            return Ok(false);
        };
        entry.elapsed = frame as f32 / animation.fps;
        entry.frame = frame;
        let frame = &animation.frames[frame];
        let Some(sprite) = scene.component_mut::<Sprite2D>(owner)? else {
            return Ok(false);
        };
        sprite.uv_min = frame.uv_min;
        sprite.uv_max = frame.uv_max;
        Ok(true)
    }

    /// Restarts one animated sprite from frame zero.
    /// # Errors
    /// Rejects missing sprite components.
    pub fn restart(
        &mut self,
        scene: &mut SceneGraph,
        owner: NodeId,
    ) -> Result<bool, GameplayError> {
        self.set_frame(scene, owner, 0)
    }

    /// Takes events fired during the most recent `step`, bounded to 64.
    #[must_use]
    pub fn take_events(&mut self) -> Vec<SpriteEventFired> {
        std::mem::take(&mut self.events)
    }

    /// Current zero-based frame index for an owner.
    #[must_use]
    pub fn frame_index(&self, owner: NodeId) -> Option<usize> {
        self.entries
            .iter()
            .find(|entry| entry.owner == owner)
            .map(|entry| entry.frame)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Serializable progress of every 2D sprite animation in a runtime.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene2dAnimationCheckpoint {
    version: u32,
    entries: Vec<AnimationEntryCheckpoint>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnimationEntryCheckpoint {
    owner: ObjectId,
    elapsed_bits: u32,
    frame: usize,
}

impl Scene2dAnimation {
    /// Captures elapsed clocks and frame indices by durable owner identity.
    /// # Errors
    /// Rejects unidentified owners or oversized JSON.
    pub fn checkpoint(
        &self,
        identify: impl Fn(NodeId) -> Option<ObjectId>,
        max_bytes: usize,
    ) -> Result<Scene2dAnimationCheckpoint, GameplayError> {
        let mut entries = Vec::with_capacity(self.entries.len());
        for entry in &self.entries {
            entries.push(AnimationEntryCheckpoint {
                owner: identify(entry.owner).ok_or("unidentified 2D animation owner")?,
                elapsed_bits: entry.elapsed.to_bits(),
                frame: entry.frame,
            });
        }
        let saved = Scene2dAnimationCheckpoint {
            version: 1,
            entries,
        };
        let json = serde_json::to_string(&saved)?;
        if json.len() > max_bytes {
            return Err("2D animation checkpoint byte budget".into());
        }
        Ok(saved)
    }

    /// Restores a checkpoint onto a freshly built animation runtime.
    /// # Errors
    /// Rejects version/capacity/owner mismatches and nonfinite clocks.
    pub fn restore(
        &mut self,
        scene: &SceneGraph,
        saved: &Scene2dAnimationCheckpoint,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
        capacity: usize,
    ) -> Result<(), GameplayError> {
        if saved.version != 1 || saved.entries.len() > capacity || saved.entries.len() > 256 {
            return Err("invalid 2D animation checkpoint".into());
        }
        let mut entries = Vec::with_capacity(saved.entries.len());
        for entry in &saved.entries {
            let owner = resolve(&entry.owner).ok_or("missing 2D animation owner")?;
            if !self.entries.iter().any(|current| current.owner == owner) {
                return Err("foreign 2D animation owner".into());
            }
            let elapsed = f32::from_bits(entry.elapsed_bits);
            if !elapsed.is_finite() || elapsed < 0.0 {
                return Err("invalid 2D animation clock".into());
            }
            let frames = scene
                .component::<SpriteAnimation2D>(owner)?
                .ok_or("missing 2D animation component")?;
            if entry.frame >= frames.frames.len() {
                return Err("invalid 2D animation frame".into());
            }
            entries.push(AnimationEntry {
                owner,
                elapsed,
                frame: entry.frame,
            });
        }
        self.entries = entries;
        Ok(())
    }

    /// Serializes a checkpoint with a byte budget.
    /// # Errors
    /// Rejects oversized output or serialization failures.
    pub fn checkpoint_json(
        saved: &Scene2dAnimationCheckpoint,
        max_bytes: usize,
    ) -> Result<String, GameplayError> {
        let json = serde_json::to_string(saved)?;
        if json.len() > max_bytes {
            return Err("2D animation checkpoint byte budget".into());
        }
        Ok(json)
    }

    /// Parses a checkpoint with a byte budget.
    /// # Errors
    /// Rejects oversized input or malformed JSON.
    pub fn checkpoint_from_json(
        json: &str,
        max_bytes: usize,
    ) -> Result<Scene2dAnimationCheckpoint, GameplayError> {
        if json.len() > max_bytes {
            return Err("2D animation checkpoint byte budget".into());
        }
        Ok(serde_json::from_str(json)?)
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
    #[test]
    fn sprite_animation_advances_loops_and_stops() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                Sprite2D {
                    texture: "atlas".into(),
                    size: [1.0; 2],
                    pivot: [0.5; 2],
                    uv_min: [0.0; 2],
                    uv_max: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    order: 0,
                    flip_x: false,
                    flip_y: false,
                },
            )
            .unwrap();
        let frames = (0..3)
            .map(|index| SpriteFrame2D {
                uv_min: [index as f32 / 3.0, 0.0],
                uv_max: [(index + 1) as f32 / 3.0, 1.0],
            })
            .collect();
        scene
            .insert_component(
                owner,
                SpriteAnimation2D {
                    frames,
                    fps: 4.0,
                    speed: 1.0,
                    looping: true,
                    playing: true,
                    events: Vec::new(),
                },
            )
            .unwrap();
        let mut animation = Scene2dAnimation::build(&scene).unwrap();
        animation.step(&mut scene, 0.5).unwrap();
        assert_eq!(animation.frame_index(owner), Some(2));
        animation.step(&mut scene, 0.3).unwrap();
        assert_eq!(animation.frame_index(owner), Some(0));
        assert!(animation.step(&mut scene, f32::NAN).is_err());
    }

    #[test]
    fn sprite_animation_validation_rejects_bad_descriptors() {
        let frame = SpriteFrame2D {
            uv_min: [0.0; 2],
            uv_max: [1.0; 2],
        };
        assert!(
            !SpriteAnimation2D {
                frames: vec![frame.clone()],
                fps: 0.0,
                speed: 1.0,
                looping: true,
                playing: true,
                events: Vec::new(),
            }
            .valid()
        );
        assert!(
            SpriteAnimation2D {
                frames: vec![frame],
                fps: 10.0,
                speed: 1.0,
                looping: true,
                playing: true,
                events: Vec::new(),
            }
            .valid()
        );
    }
    #[test]
    fn animation_checkpoint_round_trips_elapsed_and_frame() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                Sprite2D {
                    texture: "atlas".into(),
                    size: [1.0; 2],
                    pivot: [0.5; 2],
                    uv_min: [0.0; 2],
                    uv_max: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    order: 0,
                    flip_x: false,
                    flip_y: false,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                SpriteAnimation2D {
                    frames: (0..3)
                        .map(|index| SpriteFrame2D {
                            uv_min: [index as f32 / 3.0, 0.0],
                            uv_max: [(index + 1) as f32 / 3.0, 1.0],
                        })
                        .collect(),
                    fps: 4.0,
                    speed: 1.0,
                    looping: true,
                    playing: true,
                    events: Vec::new(),
                },
            )
            .unwrap();
        let mut animation = Scene2dAnimation::build(&scene).unwrap();
        animation.step(&mut scene, 0.5).unwrap();
        let id = ObjectId("sprite".into());
        let saved = animation
            .checkpoint(|node| (node == owner).then(|| id.clone()), 65536)
            .unwrap();
        let json = Scene2dAnimation::checkpoint_json(&saved, 65536).unwrap();
        let parsed = Scene2dAnimation::checkpoint_from_json(&json, 65536).unwrap();
        let mut restored = Scene2dAnimation::build(&scene).unwrap();
        restored
            .restore(&scene, &parsed, |key| (key == &id).then_some(owner), 256)
            .unwrap();
        assert_eq!(restored.frame_index(owner), Some(2));
    }
    #[test]
    fn animation_playback_can_be_paused_scrubbed_and_restarted() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                Sprite2D {
                    texture: "atlas".into(),
                    size: [1.0; 2],
                    pivot: [0.5; 2],
                    uv_min: [0.0; 2],
                    uv_max: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    order: 0,
                    flip_x: false,
                    flip_y: false,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                SpriteAnimation2D {
                    frames: (0..3)
                        .map(|index| SpriteFrame2D {
                            uv_min: [index as f32 / 3.0, 0.0],
                            uv_max: [(index + 1) as f32 / 3.0, 1.0],
                        })
                        .collect(),
                    fps: 4.0,
                    speed: 1.0,
                    looping: true,
                    playing: true,
                    events: Vec::new(),
                },
            )
            .unwrap();
        let mut animation = Scene2dAnimation::build(&scene).unwrap();
        assert!(animation.set_frame(&mut scene, owner, 2).unwrap());
        assert_eq!(animation.frame_index(owner), Some(2));
        assert!(animation.set_playing(&mut scene, owner, false).unwrap());
        animation.step(&mut scene, 1.0).unwrap();
        assert_eq!(animation.frame_index(owner), Some(2));
        assert!(animation.restart(&mut scene, owner).unwrap());
        assert_eq!(animation.frame_index(owner), Some(0));
        assert!(animation.set_frame(&mut scene, owner, 3).is_err());
    }
    #[test]
    fn animation_speed_scales_elapsed_and_can_be_changed() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                Sprite2D {
                    texture: "atlas".into(),
                    size: [1.0; 2],
                    pivot: [0.5; 2],
                    uv_min: [0.0; 2],
                    uv_max: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    order: 0,
                    flip_x: false,
                    flip_y: false,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                SpriteAnimation2D {
                    frames: (0..3)
                        .map(|index| SpriteFrame2D {
                            uv_min: [index as f32 / 3.0, 0.0],
                            uv_max: [(index + 1) as f32 / 3.0, 1.0],
                        })
                        .collect(),
                    fps: 4.0,
                    speed: 1.0,
                    looping: true,
                    playing: true,
                    events: Vec::new(),
                },
            )
            .unwrap();
        let mut animation = Scene2dAnimation::build(&scene).unwrap();
        assert!(animation.set_speed(&mut scene, owner, 2.0).unwrap());
        animation.step(&mut scene, 0.25).unwrap();
        assert_eq!(animation.frame_index(owner), Some(2));
        assert!(animation.set_speed(&mut scene, owner, -1.0).is_err());
    }
    #[test]
    fn animation_events_fire_when_the_frame_is_entered() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                Sprite2D {
                    texture: "atlas".into(),
                    size: [1.0; 2],
                    pivot: [0.5; 2],
                    uv_min: [0.0; 2],
                    uv_max: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    order: 0,
                    flip_x: false,
                    flip_y: false,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                SpriteAnimation2D {
                    frames: (0..3)
                        .map(|index| SpriteFrame2D {
                            uv_min: [index as f32 / 3.0, 0.0],
                            uv_max: [(index + 1) as f32 / 3.0, 1.0],
                        })
                        .collect(),
                    fps: 4.0,
                    speed: 1.0,
                    looping: true,
                    playing: true,
                    events: vec![SpriteAnimationEvent {
                        frame: 2,
                        name: "jump".into(),
                    }],
                },
            )
            .unwrap();
        let mut animation = Scene2dAnimation::build(&scene).unwrap();
        animation.step(&mut scene, 0.5).unwrap();
        let events = animation.take_events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].name, "jump");
        assert_eq!(events[0].owner, owner);
        assert!((0.0..=1.0).contains(&events[0].phase));
        animation.step(&mut scene, 0.01).unwrap();
        assert!(animation.take_events().is_empty());
        animation.step(&mut scene, 0.25).unwrap();
        assert!(animation.take_events().is_empty());
        animation.step(&mut scene, 0.5).unwrap();
        assert_eq!(animation.take_events().len(), 1);
    }
}
