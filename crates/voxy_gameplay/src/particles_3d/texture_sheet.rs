//! Unity `TextureSheetAnimation`-style UV atlas selection for particle billboards.
//!
//! A [`ParticleTextureSheet3D`] describes a row-major grid of `tiles_x * tiles_y`
//! equal cells over one particle texture. Cells are numbered from `0` in
//! row-major order; row `0` is the top row of the image. The returned UV
//! rectangle is `[u_min, v_min, u_max, v_max]` with `v = 0` at the texture's
//! top edge, matching the `SpriteBatch` / UI image UV convention used by the
//! native player and editor.
//!
//! # Playback
//!
//! The sequence is the `frame_count` consecutive cells starting at
//! `frame_start`; valid descriptors keep `frame_start + frame_count` inside
//! the grid. For a particle of `age` and `lifetime` the local step is:
//!
//! - `frames_per_second: None`: `floor(progress * frame_count)` with
//!   `progress = (age / lifetime).clamp(0, 1)`, so the sequence plays once
//!   across the particle lifetime and holds the final frame.
//! - `frames_per_second: Some(fps)`: `floor(age * fps)`, so the sequence
//!   advances at a fixed rate independent of lifetime.
//! - `looping: false` (default): a step at or past `frame_count` is clamped to
//!   the final frame (`frame_count - 1`), i.e. the animation stops on the last
//!   cell.
//! - `looping: true`: the step wraps modulo `frame_count`, so the animation
//!   loops through the sequence for as long as the particle lives. (A
//!   lifetime-driven sequence only reaches the wrap point at `age == lifetime`,
//!   where the particle has already expired, so its visible frames are the
//!   same one-pass sequence.)
//! - `random_start: true`: every particle receives a deterministic offset in
//!   `0..frame_count` that is added to the step before the loop/clamp rule.
//!   The offset is derived from a dedicated per-particle key
//!   (`ParticleSystem`'s sprite key sequence), never from the legacy particle
//!   RNG stream. Offsetting defers wrapping for looping playback and shortens
//!   the one-pass sequence for non-looping playback, which stops on the final
//!   frame.
//!
//! Ages that are negative or non-finite are treated as `0`; a non-positive or
//! non-finite lifetime keeps the first frame for lifetime-driven playback.
//! Selection is pure: [`ParticleSystem::sprite_frame`](super::ParticleSystem::sprite_frame)
//! derives the UV from the live particle's `age`/`lifetime` each call and never
//! mutates the simulation or draws a random number.
//!
//! # Legacy compatibility
//!
//! Untextured emitters (`texture: None`) keep the existing white billboard path
//! and [`ParticleSystem::sprite_frame`](super::ParticleSystem::sprite_frame)
//! returns `None`. `texture` and `texture_sheet` are skipped in serialization
//! when absent, so legacy JSON is byte-identical and the legacy particle RNG
//! stream is unchanged.

use serde::{Deserialize, Serialize};

use super::module_step::mix32;

/// Maximum UTF-8 byte length of one authored particle texture key.
///
/// This matches the UI image texture key bound
/// ([`crate::MAX_UI_IMAGE_TEXTURE_KEY_BYTES`]).
pub const MAX_PARTICLE_TEXTURE_KEY_BYTES: usize = crate::MAX_UI_IMAGE_TEXTURE_KEY_BYTES;
/// Maximum number of tiles along either atlas axis.
pub const MAX_PARTICLE_TEXTURE_TILES: u32 = 16;
/// Smallest accepted `frames_per_second`.
pub const MIN_PARTICLE_TEXTURE_FRAMES_PER_SECOND: f32 = 0.1;
/// Largest accepted `frames_per_second`.
pub const MAX_PARTICLE_TEXTURE_FRAMES_PER_SECOND: f32 = 120.0;

fn default_tiles() -> u32 {
    1
}
fn default_frame_count() -> u32 {
    1
}
#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_false(value: &bool) -> bool {
    !*value
}

/// Row-major atlas grid and deterministic playback for a textured particle
/// billboard. See the module documentation for playback semantics.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParticleTextureSheet3D {
    /// Atlas columns, `1..=16`.
    #[serde(default = "default_tiles")]
    pub tiles_x: u32,
    /// Atlas rows, `1..=16`. Row `0` is the top row.
    #[serde(default = "default_tiles")]
    pub tiles_y: u32,
    /// Consecutive sequence length, `1..=tiles_x * tiles_y`.
    #[serde(default = "default_frame_count")]
    pub frame_count: u32,
    /// Linear row-major index of the sequence's first cell. Valid descriptors
    /// keep `frame_start + frame_count <= tiles_x * tiles_y`.
    #[serde(default)]
    pub frame_start: u32,
    /// Fixed playback rate in frames per second; absent animates across the
    /// particle lifetime.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frames_per_second: Option<f32>,
    /// Add a deterministic per-particle start offset in `0..frame_count`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub random_start: bool,
    /// Wrap the sequence modulo `frame_count` instead of stopping on its final
    /// frame.
    #[serde(default, skip_serializing_if = "is_false")]
    pub looping: bool,
}

impl Default for ParticleTextureSheet3D {
    fn default() -> Self {
        Self {
            tiles_x: default_tiles(),
            tiles_y: default_tiles(),
            frame_count: default_frame_count(),
            frame_start: 0,
            frames_per_second: None,
            random_start: false,
            looping: false,
        }
    }
}

impl ParticleTextureSheet3D {
    /// Number of cells in the atlas grid (saturating for manually constructed
    /// out-of-range descriptors).
    #[must_use]
    pub fn tile_count(&self) -> u32 {
        self.tiles_x.saturating_mul(self.tiles_y)
    }

    /// Rejects malformed sheets outside the bounded grid, sequence and
    /// playback-rate ranges.
    #[must_use]
    pub fn valid(&self) -> bool {
        if !(1..=MAX_PARTICLE_TEXTURE_TILES).contains(&self.tiles_x)
            || !(1..=MAX_PARTICLE_TEXTURE_TILES).contains(&self.tiles_y)
        {
            return false;
        }
        let total = self.tiles_x * self.tiles_y;
        if !(1..=total).contains(&self.frame_count) {
            return false;
        }
        let Some(end) = self.frame_start.checked_add(self.frame_count) else {
            return false;
        };
        if end > total {
            return false;
        }
        self.frames_per_second.is_none_or(|fps| {
            fps.is_finite()
                && (MIN_PARTICLE_TEXTURE_FRAMES_PER_SECOND..=MAX_PARTICLE_TEXTURE_FRAMES_PER_SECOND)
                    .contains(&fps)
        })
    }

    /// UV rectangle `[u_min, v_min, u_max, v_max]` of one linear row-major
    /// atlas cell, or `None` when the grid or cell index is out of range.
    #[must_use]
    pub fn uv_rect(&self, frame: u32) -> Option<[f32; 4]> {
        if !(1..=MAX_PARTICLE_TEXTURE_TILES).contains(&self.tiles_x)
            || !(1..=MAX_PARTICLE_TEXTURE_TILES).contains(&self.tiles_y)
            || frame >= self.tiles_x * self.tiles_y
        {
            return None;
        }
        let column = frame % self.tiles_x;
        let row = frame / self.tiles_x;
        let u_min = column as f32 / self.tiles_x as f32;
        let v_min = row as f32 / self.tiles_y as f32;
        let u_max = (column + 1) as f32 / self.tiles_x as f32;
        let v_max = (row + 1) as f32 / self.tiles_y as f32;
        Some([u_min, v_min, u_max, v_max])
    }

    /// Absolute row-major atlas cell used by a particle at `age`.
    ///
    /// `lifetime` is only read when `frames_per_second` is `None`;
    /// `random_key` is only read when `random_start` is set (the
    /// `ParticleSystem` passes its dedicated per-particle sprite key). Returns
    /// `0` for an invalid sheet; use [`Self::valid`] first when that matters.
    #[must_use]
    pub fn frame_at(&self, age: f32, lifetime: f32, random_key: u32) -> u32 {
        if !self.valid() {
            return 0;
        }
        let count = self.frame_count;
        let count_f = count as f32;
        let age = if age.is_finite() { age.max(0.0) } else { 0.0 };
        let raw = match self.frames_per_second {
            Some(fps) => (age * fps).floor(),
            None => {
                let progress = if lifetime.is_finite() && lifetime > 0.0 {
                    (age / lifetime).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                (progress * count_f).floor()
            }
        };
        // Non-finite (overflowed) steps stop on the final frame instead of
        // producing an undefined float-to-int cast.
        let raw = if raw.is_finite() {
            raw.max(0.0)
        } else {
            count_f - 1.0
        };
        let local = if self.looping {
            raw % count_f
        } else {
            raw.min(count_f - 1.0)
        };
        let mut local = local as u32;
        if self.random_start {
            let offset = mix32(random_key) % count;
            local = if self.looping {
                (local + offset) % count
            } else {
                (local + offset).min(count - 1)
            };
        }
        self.frame_start + local
    }

    /// UV rectangle used by a particle at `age` (see [`Self::frame_at`] and
    /// [`Self::uv_rect`]); `None` for an invalid sheet.
    #[must_use]
    pub fn uv_at(&self, age: f32, lifetime: f32, random_key: u32) -> Option<[f32; 4]> {
        if !self.valid() {
            return None;
        }
        self.uv_rect(self.frame_at(age, lifetime, random_key))
    }
}

/// Shared particle texture-key constraints: non-empty, at most
/// [`MAX_PARTICLE_TEXTURE_KEY_BYTES`] UTF-8 bytes and no control characters
/// (the same rules as UI image texture keys).
pub(super) fn valid_particle_texture_key(texture: &str) -> bool {
    !texture.is_empty()
        && texture.len() <= MAX_PARTICLE_TEXTURE_KEY_BYTES
        && !texture.chars().any(char::is_control)
}
