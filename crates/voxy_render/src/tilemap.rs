//! Bounded tile-map batching for a shared texture atlas.
//!
//! A tile map owns only immutable tile descriptors; the caller provides the
//! world-space view and the shared [`SpriteBatch`]. Empty cells are skipped,
//! visible cells are emitted in painter order, and insertion never mutates the
//! map. Pixel snapping is explicit so a logical 2D layer can share the same
//! convention as UI and text.
use crate::{Sprite, SpriteBatch, SpriteBatchError};
use glam::Vec2;

/// Atlas rectangle and tint for one tile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub uv_min: Vec2,
    pub uv_max: Vec2,
    pub color: [f32; 4],
}

impl Tile {
    /// # Errors
    /// Rejects nonfinite/reversed UVs or a tint outside finite `[0, 1]`.
    pub fn new(uv_min: Vec2, uv_max: Vec2, color: [f32; 4]) -> Result<Self, TileMapError> {
        let tile = Self {
            uv_min,
            uv_max,
            color,
        };
        if tile.valid() {
            Ok(tile)
        } else {
            Err(TileMapError::InvalidGeometry)
        }
    }

    fn valid(self) -> bool {
        self.uv_min.is_finite()
            && self.uv_max.is_finite()
            && (self.uv_max - self.uv_min).min_element() > 0.0
            && self
                .color
                .into_iter()
                .all(|channel| channel.is_finite() && (0.0..=1.0).contains(&channel))
    }
}

/// World-space camera bounds, map origin and optional pixel grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TileMapView {
    /// `[min_x, min_y, max_x, max_y]` in world units.
    pub bounds: [f32; 4],
    /// World-space position of the map's top-left corner.
    pub origin: Vec2,
    /// Logical pixels per world unit. `0.0` disables snapping.
    pub pixels_per_unit: f32,
}

impl TileMapView {
    fn valid(self) -> bool {
        self.bounds.iter().all(|value| value.is_finite())
            && self.bounds[0] <= self.bounds[2]
            && self.bounds[1] <= self.bounds[3]
            && self.origin.is_finite()
            && self.pixels_per_unit.is_finite()
            && self.pixels_per_unit >= 0.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TileMapError {
    InvalidGeometry,
    Capacity,
    OutOfBounds,
    Batch(SpriteBatchError),
}

impl std::fmt::Display for TileMapError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidGeometry => write!(f, "invalid tile-map geometry"),
            Self::Capacity => write!(f, "tile-map capacity exceeded"),
            Self::OutOfBounds => write!(f, "tile-map coordinate out of bounds"),
            Self::Batch(error) => write!(f, "tile-map batch error: {error}"),
        }
    }
}

impl std::error::Error for TileMapError {}

impl From<SpriteBatchError> for TileMapError {
    fn from(error: SpriteBatchError) -> Self {
        Self::Batch(error)
    }
}

/// Row-major grid of optional atlas tiles with a fixed world-space tile size.
#[derive(Debug)]
pub struct TileMap {
    width: usize,
    height: usize,
    tile_size: Vec2,
    tiles: Vec<Option<Tile>>,
}

impl TileMap {
    /// # Errors
    /// Rejects zero dimensions, nonpositive/nonfinite tile size and a grid
    /// larger than `max_tiles`.
    pub fn new(
        width: usize,
        height: usize,
        tile_size: Vec2,
        max_tiles: usize,
    ) -> Result<Self, TileMapError> {
        let count = width.checked_mul(height).ok_or(TileMapError::Capacity)?;
        if width == 0
            || height == 0
            || count > max_tiles
            || !tile_size.is_finite()
            || tile_size.min_element() <= 0.0
        {
            return Err(TileMapError::Capacity);
        }
        Ok(Self {
            width,
            height,
            tile_size,
            tiles: vec![None; count],
        })
    }

    #[must_use]
    pub fn width(&self) -> usize {
        self.width
    }

    #[must_use]
    pub fn height(&self) -> usize {
        self.height
    }

    #[must_use]
    pub fn tile_size(&self) -> Vec2 {
        self.tile_size
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tiles.iter().all(Option::is_none)
    }

    /// # Errors
    /// Rejects out-of-bounds coordinates and invalid tile descriptors.
    pub fn set(&mut self, x: usize, y: usize, tile: Option<Tile>) -> Result<(), TileMapError> {
        if x >= self.width || y >= self.height {
            return Err(TileMapError::OutOfBounds);
        }
        if tile.is_some_and(|tile| !tile.valid()) {
            return Err(TileMapError::InvalidGeometry);
        }
        let index = self.index(x, y);
        self.tiles[index] = tile;
        Ok(())
    }

    #[must_use]
    pub fn get(&self, x: usize, y: usize) -> Option<Tile> {
        if x >= self.width || y >= self.height {
            return None;
        }
        self.tiles[self.index(x, y)]
    }

    /// World-space rectangle `[min_x, min_y, width, height]` for one cell after
    /// optional pixel snapping.
    #[must_use]
    pub fn tile_rect(&self, x: usize, y: usize, view: TileMapView) -> Option<[f32; 4]> {
        if x >= self.width || y >= self.height || !view.valid() {
            return None;
        }
        let center =
            view.origin + (Vec2::new(x as f32, y as f32) + Vec2::splat(0.5)) * self.tile_size;
        let center = if view.pixels_per_unit > 0.0 {
            (center * view.pixels_per_unit).round() / view.pixels_per_unit
        } else {
            center
        };
        let half = self.tile_size * 0.5;
        Some([
            center.x - half.x,
            center.y - half.y,
            self.tile_size.x,
            self.tile_size.y,
        ])
    }

    /// Appends every non-empty visible tile in row-major order. The batch is
    /// preflighted, so a capacity failure leaves it unchanged.
    /// # Errors
    /// Rejects invalid views and a batch without room for every visible tile.
    pub fn push_visible(
        &self,
        batch: &mut SpriteBatch,
        view: TileMapView,
    ) -> Result<usize, TileMapError> {
        if !view.valid() {
            return Err(TileMapError::InvalidGeometry);
        }
        let (x0, y0, x1, y1) = self.visible_range(view);
        let mut visible = 0_usize;
        for y in y0..y1 {
            for x in x0..x1 {
                if self.tiles[self.index(x, y)].is_some() {
                    visible += 1;
                }
            }
        }
        if batch.remaining() < visible {
            return Err(TileMapError::Capacity);
        }
        let mut pushed = 0_usize;
        for y in y0..y1 {
            for x in x0..x1 {
                let Some(tile) = self.tiles[self.index(x, y)] else {
                    continue;
                };
                let Some(rect) = self.tile_rect(x, y, view) else {
                    return Err(TileMapError::InvalidGeometry);
                };
                batch.push(Sprite {
                    center: Vec2::new(rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5),
                    size: Vec2::new(rect[2], rect[3]),
                    rotation: 0.0,
                    uv_min: tile.uv_min,
                    uv_max: tile.uv_max,
                    color: tile.color,
                })?;
                pushed += 1;
            }
        }
        Ok(pushed)
    }

    fn index(&self, x: usize, y: usize) -> usize {
        y * self.width + x
    }

    fn visible_range(&self, view: TileMapView) -> (usize, usize, usize, usize) {
        let min = (Vec2::new(view.bounds[0], view.bounds[1]) - view.origin) / self.tile_size;
        let max = (Vec2::new(view.bounds[2], view.bounds[3]) - view.origin) / self.tile_size;
        let limit = Vec2::new(self.width as f32, self.height as f32);
        let clamp = |value: Vec2, round: fn(f32) -> f32| {
            Vec2::new(
                round(value.x).clamp(0.0, limit.x),
                round(value.y).clamp(0.0, limit.y),
            )
        };
        let min = clamp(min, f32::floor);
        let max = clamp(max, f32::ceil);
        (
            min.x as usize,
            min.y as usize,
            max.x as usize,
            max.y as usize,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile() -> Tile {
        Tile::new(Vec2::ZERO, Vec2::ONE, [1.0; 4]).unwrap()
    }

    fn view(bounds: [f32; 4]) -> TileMapView {
        TileMapView {
            bounds,
            origin: Vec2::ZERO,
            pixels_per_unit: 0.0,
        }
    }

    #[test]
    fn bounds_capacity_and_invalid_tiles_are_explicit() {
        assert!(TileMap::new(0, 1, Vec2::ONE, 1).is_err());
        assert!(TileMap::new(2, 2, Vec2::ZERO, 4).is_err());
        assert!(TileMap::new(2, 2, Vec2::ONE, 3).is_err());
        assert!(Tile::new(Vec2::ONE, Vec2::ZERO, [1.0; 4]).is_err());
        assert!(Tile::new(Vec2::ZERO, Vec2::ONE, [2.0; 4]).is_err());
        let mut map = TileMap::new(2, 2, Vec2::ONE, 4).unwrap();
        assert_eq!(map.set(2, 0, Some(tile())), Err(TileMapError::OutOfBounds));
        assert_eq!(map.get(2, 0), None);
        map.set(0, 0, Some(tile())).unwrap();
        assert!(!map.is_empty());
        assert_eq!(map.get(0, 0), Some(tile()));
        map.set(0, 0, None).unwrap();
        assert!(map.is_empty());
    }

    #[test]
    fn culls_empty_and_off_camera_cells() {
        let mut map = TileMap::new(8, 6, Vec2::ONE, 48).unwrap();
        for y in 0..6 {
            for x in 0..8 {
                map.set(x, y, Some(tile())).unwrap();
            }
        }
        map.set(1, 1, None).unwrap();
        assert_eq!(
            map.tile_rect(0, 0, view([0.0, 0.0, 3.0, 2.0])).unwrap(),
            [0.0, 0.0, 1.0, 1.0]
        );
        let mut batch = SpriteBatch::new(5);
        assert_eq!(
            map.push_visible(&mut batch, view([0.0, 0.0, 3.0, 2.0]))
                .unwrap(),
            5
        );
        assert_eq!(batch.len(), 5);
        let mut empty = SpriteBatch::new(16);
        map.set(0, 0, None).unwrap();
        map.set(1, 0, None).unwrap();
        map.set(2, 0, None).unwrap();
        map.set(0, 1, None).unwrap();
        map.set(1, 1, None).unwrap();
        map.set(2, 1, None).unwrap();
        assert_eq!(
            map.push_visible(&mut empty, view([0.0, 0.0, 3.0, 2.0]))
                .unwrap(),
            0
        );
    }

    #[test]
    fn capacity_preflight_does_not_publish_partial_geometry() {
        let mut map = TileMap::new(2, 1, Vec2::ONE, 2).unwrap();
        map.set(0, 0, Some(tile())).unwrap();
        map.set(1, 0, Some(tile())).unwrap();
        let mut batch = SpriteBatch::new(1);
        assert_eq!(
            map.push_visible(&mut batch, view([0.0, 0.0, 2.0, 1.0])),
            Err(TileMapError::Capacity)
        );
        assert!(batch.is_empty());
    }

    #[test]
    fn pixel_snapping_is_stable_and_explicit() {
        let map = TileMap::new(1, 1, Vec2::ONE, 1).unwrap();
        let snapped = TileMapView {
            bounds: [0.0, 0.0, 1.0, 1.0],
            origin: Vec2::new(0.25, 0.25),
            pixels_per_unit: 2.0,
        };
        assert_eq!(map.tile_rect(0, 0, snapped).unwrap(), [0.5, 0.5, 1.0, 1.0]);
        let unsnapped = TileMapView {
            pixels_per_unit: 0.0,
            ..snapped
        };
        assert_eq!(
            map.tile_rect(0, 0, unsnapped).unwrap(),
            [0.25, 0.25, 1.0, 1.0]
        );
        assert_eq!(
            map.tile_rect(1, 0, snapped),
            None,
            "out-of-bounds cells have no rectangle"
        );
    }
}
