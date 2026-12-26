//! Texture-atlas (sprite-sheet) source for `game.video-player.v1`.
//!
//! A [`VideoSpriteSheet`] replaces the per-frame `frames` texture list with one
//! atlas texture and a row-major grid. Frame `i` selects the cell
//! `(i % columns, i / columns)` counted from the top-left, and the runtime
//! writes the same-owner `UiImage`'s `texture`, `uv_min` and `uv_max` for that
//! cell on every sync/step/seek/restore. Timing (`frames_per_second`, loop,
//! start frame, events and checkpoint clock) is shared with the legacy frame
//! list, which is ignored while a sheet is present.
//!
//! A sheet carries no atlas pixel dimensions, so aspect-fit modes keep the
//! existing `source_size` / `aspect_ratio` / UV-span fallback rules; author
//! `source_size` with the cell pixel size when non-square cells need an exact
//! fit aspect.
//!
//! Animated GIF workflow: the sheet texture key may resolve to GIF bytes. The
//! host's UI image loader decodes them with `voxy_render::ImageAsset::decode`
//! (or `decode_gif_atlas`) into one RGBA8 atlas over the deterministic auto
//! grid `columns = ceil(sqrt(frame_count))`,
//! `rows = ceil(frame_count / columns)` — 1 -> 1x1, 5 -> 3x2, 7 -> 3x3, at
//! most 240 frames, unused trailing cells transparent. Author the sheet with
//! that grid, e.g. `{ texture: "ui/clip.gif", columns: 3, rows: 2,
//! frame_count: 5 }`, set `frames_per_second` to the clip's average rate
//! (GIF per-frame delays are metadata only and the player uses constant fps),
//! and set `source_size` to the frame size returned by `ImageAsset::gif()`
//! (`frame_width`/`frame_height`). The existing sheet path then writes the
//! cell UVs unchanged for every host.

use super::*;
use crate::SceneUiRuntime;

/// Largest accepted sheet grid axis (`columns` and `rows`).
pub const MAX_VIDEO_SHEET_AXIS: u32 = 16;

/// Authored texture-atlas/sprite-sheet source for a [`VideoPlayerElement`].
///
/// When present it takes precedence over the player's `frames` list, which is
/// then ignored (it may be empty or omitted). Cells are addressed row-major
/// from the top-left: `col = frame % columns`, `row = frame / columns`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VideoSpriteSheet {
    /// Texture asset key or direct project path of the atlas. Same bounds as
    /// one legacy frame key.
    pub texture: String,
    /// Grid columns, `1..=16`.
    pub columns: u32,
    /// Grid rows, `1..=16`.
    pub rows: u32,
    /// Used frames, row-major from the top-left: `1..=240` and no more than
    /// `columns * rows`. Unused trailing cells are allowed. For a decoded GIF
    /// atlas this is `GifAtlasInfo::frame_count`, with `columns`/`rows` from
    /// the same auto grid.
    pub frame_count: u32,
}

impl VideoSpriteSheet {
    /// Rejects malformed atlas keys, grids and frame ranges.
    #[must_use]
    pub fn valid(&self) -> bool {
        valid_video_frame_key(&self.texture)
            && (1..=MAX_VIDEO_SHEET_AXIS).contains(&self.columns)
            && (1..=MAX_VIDEO_SHEET_AXIS).contains(&self.rows)
            && self.frame_count >= 1
            && self.frame_count as usize <= MAX_VIDEO_FRAMES
            && self.frame_count <= self.columns.saturating_mul(self.rows)
    }

    /// Top-left `[u, v]` and bottom-right `[u, v]` normalized UVs of one
    /// frame's cell.
    ///
    /// Row-major from the top-left: `uv_min = [col/columns, row/rows]`,
    /// `uv_max = [(col+1)/columns, (row+1)/rows]`. Returns `None` for an
    /// invalid sheet or a frame outside `0..frame_count`.
    #[must_use]
    pub fn frame_uv(&self, frame: usize) -> Option<[[f32; 2]; 2]> {
        if !self.valid() || frame >= self.frame_count as usize {
            return None;
        }
        let columns = self.columns as usize;
        let rows = self.rows as f32;
        let column = (frame % columns) as f32;
        let row = (frame / columns) as f32;
        let columns = columns as f32;
        Some([
            [column / columns, row / rows],
            [(column + 1.0) / columns, (row + 1.0) / rows],
        ])
    }
}

/// Writes one sheet frame into the same-owner `UiImage`: the atlas texture key
/// plus that frame's cell UVs. Other authored image fields are preserved, and
/// an unchanged image is not mutated (no revision bump).
pub(super) fn write_video_sheet_frame(
    scene: &mut SceneGraph,
    owner: NodeId,
    sheet: &VideoSpriteSheet,
    frame: usize,
) -> Result<(), GameplayError> {
    let [uv_min, uv_max] = sheet.frame_uv(frame).ok_or("invalid video frame index")?;
    let image = scene
        .component::<UiImage>(owner)?
        .ok_or("game.video-player.v1 requires a same-owner UiImage")?;
    if image.texture == sheet.texture && image.uv_min == uv_min && image.uv_max == uv_max {
        return Ok(());
    }
    let image = scene
        .component_mut::<UiImage>(owner)?
        .ok_or("game.video-player.v1 requires a same-owner UiImage")?;
    image.texture.clone_from(&sheet.texture);
    image.uv_min = uv_min;
    image.uv_max = uv_max;
    Ok(())
}

impl SceneUiRuntime {
    /// Refreshes the video-owner map consulted by `snapshot_matches_layout`:
    /// each owner's flag says whether its player uses a texture sheet (and
    /// therefore runtime-written cell UVs). Called after every accepted
    /// refresh and after a checkpoint restore.
    pub(crate) fn remember_video_layout(&mut self, scene: &SceneGraph) {
        self.video_layout = scene
            .components::<VideoPlayerElement>()
            .map(|(owner, player)| (owner, player.sheet.is_some()))
            .collect();
    }

    /// Layout comparison ignores the `UiImage` fields the video runtime
    /// writes for one owner: the current texture (legacy frames or sheet),
    /// aspect-fit metadata and, for a sheet player, the cell UVs. Every other
    /// field still detects a real edit.
    pub(crate) fn normalize_video_layout_image(
        &self,
        owner: NodeId,
        live: &mut Option<UiImage>,
        authored: Option<&UiImage>,
    ) {
        let Some(sheet) = self.video_layout.get(&owner) else {
            return;
        };
        let (Some(live), Some(authored)) = (live.as_mut(), authored) else {
            return;
        };
        live.texture.clone_from(&authored.texture);
        live.aspect_fit = authored.aspect_fit;
        live.aspect_ratio = authored.aspect_ratio;
        live.source_size = authored.source_size;
        if *sheet {
            live.uv_min = authored.uv_min;
            live.uv_max = authored.uv_max;
        }
    }
}
