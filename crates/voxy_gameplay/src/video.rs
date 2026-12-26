//! Image-sequence video playback for screen UI elements.
//!
//! This is a deliberately small first step toward Unity's `VideoPlayer` for UI:
//! an authored [`VideoPlayerElement`] (`game.video-player.v1`) names a bounded
//! list of texture keys and a [`SceneVideoRuntime`] advances that list in fixed
//! time steps, writing the current key into the same owner's [`UiImage`]. A
//! non-`no_scaling` [`VideoPlayerElement::aspect_ratio`] also writes the
//! matching `UiImage.aspect_fit` (and optional `source_size`) on the same
//! image. The host's existing UI image cache/draw path decides how those keys
//! are loaded, sampled, aspect-fitted and 9-sliced, so playback automatically
//! flows through every host that polls [`crate::SceneUiSnapshot`] images.
//!
//! Limits and non-goals:
//! - No video-container parsing (mp4/webm/mov), no video codec and no audio
//!   decoding. Every frame is an independent texture asset key resolved by the
//!   host's UI image pipeline, or one cell of an authored sprite-sheet atlas.
//!   Animated GIF clips are supported through that image pipeline: the host
//!   decodes the GIF into one RGBA8 auto-grid atlas and the sheet selects its
//!   cells (see the GIF atlas workflow below); this is not a general video
//!   decoder. Voxy has no audio output path: a player has no audio tracks
//!   unless `audio_track_count` metadata declares them, and audio metadata
//!   never decodes, mixes or plays anything. No subtitles, URL/stream
//!   sources, blending, render textures or Unity object API. Video aspect
//!   modes are implemented by writing the matching `UiImage.aspect_fit` (and
//!   optional `source_size`) into the same-owner image; see
//!   [`VideoPlayerElement::aspect_ratio`].
//! - Events are a bounded, runtime-only log (no callbacks). [`VideoPlayerEvent`]
//!   records `Played`, `Paused`, `Stopped`, `Seeked`, the step-driven frame
//!   change `FrameReady`, `Looped` and `Completed`. Events are edge-triggered:
//!   calls that leave a player's clock and status unchanged record nothing, and
//!   discovery (including `autoplay`) is initial state, not an event. At most
//!   [`MAX_VIDEO_EVENTS`] events are retained, oldest dropped first. The log is
//!   never checkpointed; see the checkpoint note at the end of this header.
//! - Frame keys are ordinary UI image keys and share the host's UI texture
//!   count/byte budgets. Hosts that preload authored UI textures (the browser
//!   project player) must include `frames` keys and a sheet's `texture` in
//!   that preload; hosts that refresh their UI image cache from the snapshot
//!   pick up video frames as they appear.
//! - Automatic time advances only through [`SceneVideoRuntime::step`] (manual
//!   whole-frame transport goes through [`SceneVideoRuntime::step_frames`]).
//!   A host calls `step` from its fixed simulation tick, after scene mutations
//!   and before the UI snapshot refresh: editor `App::advance_game_frame`
//!   closure, native `StandaloneRuntime::step_simulation` closure, browser
//!   `simulation::Dynamics::tick`. [`SceneUiRuntime::refresh`](crate::SceneUiRuntime::refresh)
//!   validates video descriptors but has no clock of its own. Every playing
//!   step advances each player by `dt * playback_speed`; see
//!   [`VideoPlayerElement::playback_speed`].
//! - Absolute clip time is exposed in seconds by [`SceneVideoRuntime::time`],
//!   [`SceneVideoRuntime::duration_seconds`] and
//!   [`SceneVideoRuntime::seek_time`]. Time-based seeks clamp at the clip end
//!   and keep the current playing/paused/stopped status.
//!   [`SceneVideoRuntime::clock_time`] is the Unity-named alias of `time`, and
//!   [`SceneVideoRuntime::seek_relative`] seeks by a signed offset from the
//!   current `time` (clamped to `[0, duration]`).
//! - [`SceneVideoRuntime::step_frames`] is manual whole-frame stepping (Unity
//!   `VideoPlayer.Step`-like): `frames` may be negative and every playback
//!   status accepts the call while keeping its status. The fractional
//!   `elapsed` phase is preserved. A looping player wraps modulo its frame
//!   count; a non-looping player clamps to the first/last frame. It records
//!   `FrameReady` when the displayed frame changes, followed by `Looped` when
//!   a looping step crossed a clip boundary and `Completed` when a non-looping
//!   forward step requested a frame past the end. Unlike the fixed-step
//!   `step`, manual stepping never changes `status`.
//! - Authored metadata is descriptor-derived on every sync/step/restore and
//!   never checkpointed (all modes are reported by [`VideoPlayerState`] and
//!   the matching `SceneVideoRuntime` getters): `time_update_mode`
//!   (`game_time` default or `unscaled_game_time`), `render_mode` (`api_only`
//!   default, `render_texture`, `material_override`, `camera_far_plane`,
//!   `camera_near_plane`), `time_reference` (`freerun` default,
//!   `internal_time`, `external_time`), `wait_for_first_frame` (default
//!   `false`) and `skip_on_drop` (default `true`). This fixed-step runtime has
//!   no timescale, render targets, decoder startup wait or external clock: all
//!   modes advance by the same `dt` and always jump to the target frame, so
//!   `skip_on_drop = false` is accepted metadata that cannot be honoured.
//!   Audio metadata is derived the same way: `audio_output_mode` (`none`
//!   default, `audio_source`, `direct`), `audio_track_count` (default `0`: no
//!   audio tracks unless metadata declares them), `controlled_audio_track_count`
//!   (default `0`, `<= audio_track_count`), `controlled_audio_tracks`
//!   (per-slot indices `< audio_track_count`, at most
//!   `controlled_audio_track_count` entries; unlisted slots map to
//!   themselves), `mute` (default `false`) and `volume` (default `1.0`,
//!   `0..=1`). Voxy decodes no audio: audio metadata changes no clock, picture
//!   or event and is never checkpointed.
//! - `loop` wraps to frame 0 (not to `start_frame`); `start_frame` selects the
//!   initial frame and is where [`SceneVideoRuntime::stop`] rewinds to.
//! - Event order is deterministic. Manual API events are appended at call time,
//!   before any later step events. A [`SceneVideoRuntime::step`] visits owners
//!   in `NodeId` order and, for each owner, records `FrameReady` (when the
//!   displayed frame index differs from before the call) followed by at most
//!   one `Looped` or `Completed`. A manual
//!   [`SceneVideoRuntime::step_frames`] call appends its own `FrameReady`
//!   first, then at most one `Looped` or `Completed`. Settings reconciliation
//!   and [`SceneVideoRuntime::sync`] alone record no events.
//! - Disabled owners (`UiElement.enabled == false` anywhere on the UI ancestor
//!   chain) and inactive owners (`SceneGraph::active_in_hierarchy == false`)
//!   keep their state and texture but do not consume time. Tab pages and closed
//!   dropdowns are presentation-only hide rules and are not replicated here.
//! - `autoplay` is applied when a player is first discovered. `loop` and
//!   `playback_speed` are read live; changing `frames`, `frames_per_second`,
//!   `playback_speed` or `start_frame` resyncs the clock in place (see
//!   [`SceneVideoRuntime::step`]).
//! - An optional [`VideoSpriteSheet`] (`sheet`) replaces the `frames` list
//!   with one atlas texture and a row-major grid. When present, `frames` is
//!   ignored and may be empty or omitted; the runtime writes
//!   `UiImage.texture = sheet.texture` plus the current cell's `uv_min` and
//!   `uv_max`. Legacy frame-list players leave `UiImage` UVs untouched.
//! - Animated GIF atlas workflow: a `sheet.texture` key may resolve to GIF
//!   bytes. The editor, native and web UI image loaders all call
//!   `voxy_render::ImageAsset::decode`, which detects `GIF87a`/`GIF89a`,
//!   composites every frame (sub-rectangles, transparency, disposal) and
//!   packs them row-major into one RGBA8 auto-grid atlas:
//!   `columns = ceil(sqrt(frame_count))`,
//!   `rows = ceil(frame_count / columns)` (1 -> 1x1, 5 -> 3x2, 7 -> 3x3;
//!   at most 240 frames, unused trailing cells transparent). The decoded
//!   grid, cell dimensions and per-frame centisecond delays are exposed by
//!   `voxy_render::ImageAsset::gif()` / `GifAtlasInfo`; the helper
//!   `decode_gif_atlas` also returns the info directly. Author a sheet such as
//!   `sheet: { texture: "ui/clip.gif", columns: 3, rows: 2, frame_count: 5 }`
//!   with the decoder's grid, set `frames_per_second` (the player timing is
//!   constant fps; per-frame GIF delays are metadata only, so author the
//!   clip's average rate) and set `source_size` to one frame's pixel size
//!   `[frame_width, frame_height]` (directly on [`UiImage`], or on the
//!   player together with a non-`no_scaling` `aspect_ratio`, which writes it
//!   into the image; the UV-span fallback covers the whole atlas, not one
//!   cell). The existing sheet path then writes the cell UVs unchanged;
//!   `loop`, `autoplay`, `start_frame`, seeking and checkpoint behave exactly
//!   as for any other sheet. No player or codec change is involved.
//! - `aspect_ratio` and `source_size` are synchronised into the same-owner
//!   `UiImage` by every `sync`/`step` (and by `restore`). `no_scaling` never
//!   writes aspect metadata: the authored `UiImage` fields stay exactly as
//!   authored (the legacy behaviour). A fit mode writes the matching
//!   `UiImage.aspect_fit` and the player's `source_size` (falling back to the
//!   authored `UiImage.source_size`); returning to `no_scaling` restores the
//!   aspect fields captured when the player was first discovered. The
//!   checkpoint format is unchanged: aspect metadata is derived from the
//!   descriptor and re-applied on restore.
//!
//! Checkpoint embedding: add
//! `#[serde(default, skip_serializing_if = "Option::is_none")] video: Option<SceneVideoRuntimeCheckpoint>`
//! to the host checkpoint. Missing `video` (legacy JSON) restores nothing, and
//! `{}` also parses as an empty [`SceneVideoRuntimeCheckpoint`].
//! The event log is runtime-only and never serialized: `checkpoint` ignores it,
//! and a successful `restore` clears it while replacing the clock state.
use crate::{GameplayError, UiElement, UiImage, UiImageAspectFit};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use voxy_scene::{NodeId, ObjectId, SceneGraph};

#[path = "ui_runtime/video/controls.rs"]
mod controls;
#[path = "ui_runtime/video/metadata.rs"]
mod metadata;
use metadata::VideoMetadata;
pub use metadata::{
    MAX_VIDEO_AUDIO_TRACKS, MAX_VIDEO_VOLUME, MIN_VIDEO_VOLUME, VideoAspectRatio,
    VideoAudioOutputMode, VideoRenderMode, VideoTimeReference, VideoTimeUpdateMode,
};
#[path = "ui_runtime/video/sheet.rs"]
mod sheet;
pub use sheet::{MAX_VIDEO_SHEET_AXIS, VideoSpriteSheet};
#[path = "ui_runtime/video/state.rs"]
mod state;
use state::video_state;
pub use state::{VideoEventKind, VideoPlaybackStatus, VideoPlayerEvent, VideoPlayerState};

/// Schema name for an authored image-sequence video player.
pub const VIDEO_PLAYER_SCHEMA: &str = "game.video-player.v1";
/// Maximum number of frames in one authored player.
pub const MAX_VIDEO_FRAMES: usize = 240;
/// Maximum UTF-8 byte length of one frame texture key. Matches the existing
/// `UiImage` texture key limit so every accepted frame stays resolvable.
pub const MAX_VIDEO_FRAME_KEY_BYTES: usize = crate::MAX_UI_IMAGE_TEXTURE_KEY_BYTES;
/// Maximum UTF-8 byte length of the optional player name.
pub const MAX_VIDEO_NAME_BYTES: usize = 128;
/// Maximum number of live players admitted by one runtime.
pub const MAX_VIDEO_PLAYERS: usize = 64;
/// Maximum number of playback events retained by one runtime. When the log is
/// full, a newly recorded event drops the oldest one first.
pub const MAX_VIDEO_EVENTS: usize = 64;
/// Lowest accepted authored frame rate.
pub const MIN_VIDEO_FPS: f32 = 0.1;
/// Highest accepted authored frame rate.
pub const MAX_VIDEO_FPS: f32 = 120.0;
/// Lowest accepted authored playback speed multiplier.
pub const MIN_VIDEO_PLAYBACK_SPEED: f32 = 0.05;
/// Highest accepted authored playback speed multiplier.
pub const MAX_VIDEO_PLAYBACK_SPEED: f32 = 16.0;
/// Smallest accepted [`VideoPlayerElement::source_size`] axis. Matches the
/// `UiImage.source_size` lower bound, so every accepted video source size is
/// also a valid descriptor field after the runtime writes it through.
pub const MIN_VIDEO_SOURCE_DIMENSION: f32 = 1.0;
/// Largest accepted [`VideoPlayerElement::source_size`] axis. Matches
/// `UiImage.source_size`.
pub const MAX_VIDEO_SOURCE_DIMENSION: f32 = crate::MAX_UI_IMAGE_SOURCE_DIMENSION;
/// Current checkpoint wire version.
pub const VIDEO_CHECKPOINT_VERSION: u32 = 1;

const fn default_video_loop() -> bool {
    true
}

const fn default_video_checkpoint_version() -> u32 {
    VIDEO_CHECKPOINT_VERSION
}

const fn default_video_playback_speed() -> f32 {
    1.0
}

const fn default_video_playback_speed_bits() -> u32 {
    1.0_f32.to_bits()
}

/// Authored image-sequence player attached to the same owner as a `UiElement`
/// and a `UiImage`. It only names texture keys and timing settings; runtime
/// progress lives in [`SceneVideoRuntime`]. Playback never mutates the
/// descriptor; [`SceneVideoRuntime::set_playback_speed`] explicitly updates
/// `playback_speed` in place. A non-`NoScaling` `aspect_ratio` is applied by
/// writing into the same-owner `UiImage` during runtime sync, following the
/// existing texture-write pattern; see [`VideoPlayerElement::aspect_ratio`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VideoPlayerElement {
    /// Texture asset keys or direct project paths, one per displayed frame.
    /// Ignored (and may be empty or omitted) when [`Self::sheet`] is present.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub frames: Vec<String>,
    /// Frames per second; finite and within `0.1..=120`.
    pub frames_per_second: f32,
    /// Optional texture-atlas source. When present it takes precedence over
    /// `frames` and the runtime writes the atlas texture plus the current
    /// cell's `uv_min`/`uv_max` into the same-owner `UiImage`.
    /// `frames_per_second` still drives timing, and `source_size`/`aspect_ratio`
    /// keep their existing meaning (a sheet does not derive a source aspect).
    /// The texture key may resolve to GIF bytes decoded by the host into an
    /// auto-grid atlas: use the decoded `columns`/`rows`/`frame_count` here
    /// and set `source_size` to `[frame_width, frame_height]` for aspect fits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<VideoSpriteSheet>,
    /// Playback speed multiplier; finite and within `0.05..=16`. Defaults to
    /// `1.0`. The runtime reads it live, so a speed edit keeps the current
    /// frame and fractional phase.
    #[serde(default = "default_video_playback_speed")]
    pub playback_speed: f32,
    /// Aspect-fit mode applied to the same-owner `UiImage` on every runtime
    /// sync. `no_scaling` (default) never writes aspect metadata and keeps the
    /// authored `UiImage` fields exactly (legacy behaviour). Other modes write
    /// the matching [`UiImageAspectFit`] and, when present, `source_size` into
    /// `UiImage` so every host letterboxes or crops through the shared
    /// `ui_image_patches` geometry. Switching back to `no_scaling` restores the
    /// `UiImage` aspect fields captured when the player was first discovered.
    #[serde(
        default,
        skip_serializing_if = "metadata::video_aspect_ratio_is_default"
    )]
    pub aspect_ratio: VideoAspectRatio,
    /// Optional source pixel dimensions used as the aspect source for the
    /// aspect-fit modes. Each axis must be finite and within `1..=16384` (the
    /// same bounds as `UiImage.source_size`). When absent the runtime keeps
    /// the authored `UiImage.source_size` in place, and the fit geometry falls
    /// back to `UiImage.aspect_ratio` or the UV-span aspect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_size: Option<[f32; 2]>,
    /// Wrap to frame 0 after the last frame. Defaults to `true`.
    #[serde(rename = "loop", default = "default_video_loop")]
    pub looping: bool,
    /// Start playing as soon as the runtime discovers this player. Defaults to
    /// `false`, which discovers it stopped on `start_frame`.
    #[serde(default)]
    pub autoplay: bool,
    /// Zero-based frame shown initially and by [`SceneVideoRuntime::stop`].
    #[serde(default)]
    pub start_frame: usize,
    /// Optional authoring label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Unity `VideoPlayer.timeUpdateMode`-like clock selection metadata:
    /// `game_time` (default) or `unscaled_game_time`. This fixed-step runtime
    /// has no engine timescale, so [`SceneVideoRuntime::step`] advances both
    /// identically; the value is preserved in descriptor JSON and reported by
    /// [`SceneVideoRuntime::time_update_mode`]/[`VideoPlayerState`]. The
    /// default is omitted from JSON, keeping legacy descriptors byte-identical.
    #[serde(
        default,
        skip_serializing_if = "metadata::video_time_update_mode_is_default"
    )]
    pub time_update_mode: VideoTimeUpdateMode,
    /// Unity `VideoPlayer.renderMode`-like output target metadata: `api_only`
    /// (default), `render_texture`, `material_override`, `camera_far_plane` or
    /// `camera_near_plane`. Voxy has no host render targets, material
    /// overrides or camera planes: frames always go to the same-owner
    /// `UiImage`, so this is metadata only. The default is omitted from JSON.
    #[serde(
        default,
        skip_serializing_if = "metadata::video_render_mode_is_default"
    )]
    pub render_mode: VideoRenderMode,
    /// Unity `VideoPlayer.timeReference`-like clock source metadata: `freerun`
    /// (default), `internal_time` or `external_time`. The fixed-step clock is
    /// the only time source: `freerun`/`internal_time` are identical and
    /// `external_time` receives no external clock, so all advance by `dt`.
    /// The default is omitted from JSON.
    #[serde(
        default,
        skip_serializing_if = "metadata::video_time_reference_is_default"
    )]
    pub time_reference: VideoTimeReference,
    /// Unity `VideoPlayer.waitForFirstFrame` metadata (default `false`,
    /// omitted from JSON). Frame keys are directly addressed, so the first
    /// frame is ready at discovery; `true` is accepted but does not defer the
    /// initial picture write (metadata only).
    #[serde(default, skip_serializing_if = "metadata::is_false")]
    pub wait_for_first_frame: bool,
    /// Unity `VideoPlayer.skipOnDrop` metadata (default `true`, omitted from
    /// JSON). Voxy's fixed-step clock always jumps to the target frame of a
    /// multi-frame step, matching `true`; `false` is accepted but cannot be
    /// honoured (metadata only).
    #[serde(
        default = "metadata::default_video_skip_on_drop",
        skip_serializing_if = "metadata::is_true"
    )]
    pub skip_on_drop: bool,
    /// Unity `VideoPlayer.audioOutputMode` metadata: `none` (default),
    /// `audio_source` or `direct`. Voxy decodes no audio, so this only
    /// describes the intended host output and changes no clock or picture.
    #[serde(
        default,
        skip_serializing_if = "metadata::video_audio_output_mode_is_default"
    )]
    pub audio_output_mode: VideoAudioOutputMode,
    /// Number of audio tracks the clip declares (the Unity `audioTrackCount`
    /// analogue, authored here because Voxy has no container parser). `0`
    /// (default) means no audio tracks; omitted from JSON.
    #[serde(default, skip_serializing_if = "metadata::is_zero_u16")]
    pub audio_track_count: u16,
    /// Number of audio tracks the player controls (Unity
    /// `controlledAudioTrackCount`), `0..=audio_track_count`; default `0`,
    /// omitted from JSON.
    #[serde(default, skip_serializing_if = "metadata::is_zero_u16")]
    pub controlled_audio_track_count: u16,
    /// Explicit per-slot controlled track indices (Unity
    /// `controlledAudioTrack(i)`): each must be `< audio_track_count` and at
    /// most `controlled_audio_track_count` entries may be listed; unlisted
    /// slots map to themselves. Empty by default and omitted from JSON.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub controlled_audio_tracks: Vec<u16>,
    /// Unity Video Player component `mute` metadata; default `false`, omitted
    /// from JSON. No audio is decoded, mixed or output.
    #[serde(default, skip_serializing_if = "metadata::is_false")]
    pub mute: bool,
    /// Unity Video Player component `volume` metadata, finite and in
    /// `0.0..=1.0`; default `1.0`, omitted from JSON. No audio is decoded,
    /// mixed or output.
    #[serde(
        default = "metadata::default_video_volume",
        skip_serializing_if = "metadata::is_one"
    )]
    pub volume: f32,
}

fn valid_video_frame_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= MAX_VIDEO_FRAME_KEY_BYTES && !key.chars().any(char::is_control)
}

fn valid_video_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= MAX_VIDEO_NAME_BYTES && !name.chars().any(char::is_control)
}

impl VideoPlayerElement {
    /// Rejects malformed frame lists or sheets, rates, start indices, names and
    /// audio metadata (counts, controlled track indices, volume). Owner
    /// requirements (a same-owner `UiElement` and `UiImage`) are checked by
    /// [`validate_video_player_descriptors`]. Metadata enums and bools have no
    /// invalid Rust values; unknown enum spellings and wrong JSON types are
    /// rejected during deserialization.
    #[must_use]
    pub fn valid(&self) -> bool {
        let source_valid = self.sheet.as_ref().map_or_else(
            || {
                !self.frames.is_empty()
                    && self.frames.len() <= MAX_VIDEO_FRAMES
                    && self.frames.iter().all(|frame| valid_video_frame_key(frame))
            },
            VideoSpriteSheet::valid,
        );
        source_valid
            && self.frames_per_second.is_finite()
            && (MIN_VIDEO_FPS..=MAX_VIDEO_FPS).contains(&self.frames_per_second)
            && self.playback_speed.is_finite()
            && (MIN_VIDEO_PLAYBACK_SPEED..=MAX_VIDEO_PLAYBACK_SPEED).contains(&self.playback_speed)
            && self.source_size.is_none_or(|[width, height]| {
                width.is_finite()
                    && height.is_finite()
                    && (MIN_VIDEO_SOURCE_DIMENSION..=MAX_VIDEO_SOURCE_DIMENSION).contains(&width)
                    && (MIN_VIDEO_SOURCE_DIMENSION..=MAX_VIDEO_SOURCE_DIMENSION).contains(&height)
            })
            && self.start_frame < self.frame_count()
            && self.name.as_deref().is_none_or(valid_video_name)
            && metadata::video_audio_metadata_valid(self)
    }

    /// Number of authored frames in this clip: the sheet's `frame_count` when
    /// a sheet is present, otherwise `frames.len()`.
    #[must_use]
    pub fn frame_count(&self) -> usize {
        self.sheet
            .as_ref()
            .map_or(self.frames.len(), |sheet| sheet.frame_count as usize)
    }

    /// Clip length in seconds at the authored frame rate (independent of
    /// `playback_speed`).
    #[must_use]
    pub fn duration_seconds(&self) -> f64 {
        self.frame_count() as f64 / f64::from(self.frames_per_second)
    }
}

/// Validates every authored `game.video-player.v1` descriptor, including
/// inactive nodes, and requires a same-owner `UiElement` and `UiImage`.
///
/// This is the pure preflight counterpart of extraction; hosts should call it
/// from their common descriptor validation path next to `extract_scene_ui`.
/// # Errors
/// Rejects malformed descriptor values or missing same-owner UI components.
pub fn validate_video_player_descriptors(scene: &SceneGraph) -> Result<(), GameplayError> {
    for (owner, descriptor) in scene.components::<VideoPlayerElement>() {
        if !descriptor.valid() {
            return Err("invalid game.video-player.v1 descriptor".into());
        }
        if scene.component::<UiElement>(owner)?.is_none()
            || scene.component::<UiImage>(owner)?.is_none()
        {
            return Err("game.video-player.v1 requires same-owner UiElement and UiImage".into());
        }
    }
    Ok(())
}

/// Per-owner clock state. Only indices/bits are stored; the frame list stays in
/// the authored descriptor, so runtime memory is independent of frame count.
#[derive(Clone, Debug)]
struct VideoEntry {
    frame: usize,
    elapsed: f64,
    status: VideoPlaybackStatus,
    frames_len: usize,
    fps: f32,
    start_frame: usize,
    playback_speed: f32,
    looping: bool,
    metadata: VideoMetadata,
    aspect: VideoAspectState,
}

/// `UiImage` aspect metadata captured when a player is first discovered, plus
/// the last fit mode the runtime wrote. This lets a `no_scaling` edit restore
/// the authored fields without ever touching them on a player that was
/// `no_scaling` from the start (legacy bit-identical behaviour).
#[derive(Clone, Copy, Debug)]
struct VideoAspectState {
    authored_fit: Option<UiImageAspectFit>,
    authored_ratio: Option<f32>,
    authored_source_size: Option<[f32; 2]>,
    applied_fit: Option<UiImageAspectFit>,
}

impl VideoAspectState {
    fn capture(image: &UiImage) -> Self {
        Self {
            authored_fit: image.aspect_fit,
            authored_ratio: image.aspect_ratio,
            authored_source_size: image.source_size,
            applied_fit: None,
        }
    }
}

fn reconcile_video_entry(
    entry: &mut VideoEntry,
    frames_len: usize,
    fps: f32,
    start_frame: usize,
    playback_speed: f32,
    looping: bool,
    metadata: VideoMetadata,
) {
    if entry.start_frame != start_frame {
        entry.frame = start_frame;
        entry.elapsed = 0.0;
        entry.start_frame = start_frame;
    }
    if entry.fps != fps {
        // Keep fractional progress through the current frame across a rate edit.
        let phase = (entry.elapsed * f64::from(entry.fps)).clamp(0.0, 1.0 - 1e-9);
        entry.elapsed = phase / f64::from(fps);
        entry.fps = fps;
    }
    if entry.playback_speed != playback_speed {
        // Speed only scales future deltas; frame and elapsed already identify
        // the fractional phase through the clip, so they stay untouched.
        entry.playback_speed = playback_speed;
    }
    // `loop` and authored metadata are metadata-only here (the fixed-step
    // clock has no timescale); keep the snapshot getters current without
    // moving time.
    entry.looping = looping;
    entry.metadata = metadata;
    if entry.frames_len != frames_len {
        if entry.frame >= frames_len {
            entry.frame = frames_len - 1;
            entry.elapsed = 0.0;
        }
        entry.frames_len = frames_len;
    }
    let duration = 1.0 / f64::from(fps);
    if !entry.elapsed.is_finite() || entry.elapsed < 0.0 || entry.elapsed >= duration {
        entry.elapsed = if entry.elapsed.is_finite() && entry.elapsed > 0.0 {
            duration * (1.0 - 1e-9)
        } else {
            0.0
        };
    }
    if entry.frame >= frames_len {
        entry.frame = frames_len - 1;
        entry.elapsed = 0.0;
    }
}

/// What one `advance_video_entry` call did, for the step event log.
#[derive(Clone, Copy, Debug, Default)]
struct VideoStepOutcome {
    /// The step crossed the end of a looping clip (at least once).
    wrapped: bool,
    /// The step ended a non-looping clip on its last frame.
    completed: bool,
}

fn advance_video_entry(entry: &mut VideoEntry, dt: f64, looping: bool) -> VideoStepOutcome {
    let duration = 1.0 / f64::from(entry.fps);
    let total = entry.elapsed + dt;
    let steps = (total / duration).floor();
    if steps <= 0.0 {
        entry.elapsed = total.min(duration * (1.0 - 1e-9));
        return VideoStepOutcome::default();
    }
    let mut rem = total - steps * duration;
    if !rem.is_finite() || rem < 0.0 {
        rem = 0.0;
    }
    rem = rem.min(duration * (1.0 - 1e-9));
    if looping {
        let wrapped = entry.frame as f64 + steps >= entry.frames_len as f64;
        let advance = (steps % (entry.frames_len as f64)) as usize;
        entry.frame = (entry.frame + advance) % entry.frames_len;
        entry.elapsed = rem;
        VideoStepOutcome {
            wrapped,
            completed: false,
        }
    } else {
        let target = entry.frame as f64 + steps;
        if target >= entry.frames_len as f64 {
            entry.frame = entry.frames_len - 1;
            entry.elapsed = 0.0;
            entry.status = VideoPlaybackStatus::Stopped;
            VideoStepOutcome {
                wrapped: false,
                completed: true,
            }
        } else {
            entry.frame = target as usize;
            entry.elapsed = rem;
            VideoStepOutcome::default()
        }
    }
}

fn push_video_event(events: &mut Vec<VideoPlayerEvent>, event: VideoPlayerEvent) {
    if events.len() >= MAX_VIDEO_EVENTS {
        events.remove(0);
    }
    events.push(event);
}

fn video_event(owner: NodeId, entry: &VideoEntry, kind: VideoEventKind) -> VideoPlayerEvent {
    VideoPlayerEvent {
        owner,
        kind,
        frame: entry.frame,
        time: entry.frame as f64 / f64::from(entry.fps) + entry.elapsed,
    }
}

/// Every ancestor `UiElement` must be enabled for the owner to consume time.
fn ui_enabled(scene: &SceneGraph, owner: NodeId) -> Result<bool, GameplayError> {
    let mut enabled = true;
    let mut current = Some(owner);
    while let Some(node) = current {
        if let Some(element) = scene.component::<UiElement>(node)? {
            enabled &= element.enabled;
        }
        current = scene.parent(node)?;
    }
    Ok(enabled)
}

fn write_video_frame(
    scene: &mut SceneGraph,
    owner: NodeId,
    frame: usize,
) -> Result<(), GameplayError> {
    let sheet = scene
        .component::<VideoPlayerElement>(owner)?
        .ok_or("missing game.video-player.v1 descriptor")?
        .sheet
        .clone();
    if let Some(sheet) = sheet {
        return sheet::write_video_sheet_frame(scene, owner, &sheet, frame);
    }
    let key = {
        let player = scene
            .component::<VideoPlayerElement>(owner)?
            .ok_or("missing game.video-player.v1 descriptor")?;
        player
            .frames
            .get(frame)
            .cloned()
            .ok_or("invalid video frame index")?
    };
    if scene
        .component::<UiImage>(owner)?
        .is_some_and(|image| image.texture == key)
    {
        return Ok(());
    }
    let image = scene
        .component_mut::<UiImage>(owner)?
        .ok_or("game.video-player.v1 requires a same-owner UiImage")?;
    image.texture = key;
    Ok(())
}

/// Writes the descriptor's aspect-fit mode into the same-owner `UiImage`.
///
/// A fit mode sets `UiImage.aspect_fit` and `UiImage.source_size` (the
/// player's `source_size`, falling back to the authored value) so the shared
/// `ui_image_patches` geometry letterboxes or crops the frame. `no_scaling`
/// leaves a never-fitted image untouched; when the descriptor returns to
/// `no_scaling` after a fit mode, the authored aspect fields captured at
/// discovery are restored.
fn apply_video_aspect(
    scene: &mut SceneGraph,
    owner: NodeId,
    mut state: VideoAspectState,
    mode: VideoAspectRatio,
    source_size: Option<[f32; 2]>,
) -> Result<VideoAspectState, GameplayError> {
    let fit = mode.ui_image_aspect_fit();
    // `no_scaling` on a never-fitted image writes nothing at all: no aspect
    // mutation and no `component_mut` revision bump (legacy bit-identical).
    if fit.is_none() && state.applied_fit.is_none() {
        return Ok(state);
    }
    let image = scene
        .component::<UiImage>(owner)?
        .ok_or("game.video-player.v1 requires a same-owner UiImage")?;
    let desired_fit = fit.or(state.authored_fit);
    let desired_source_size = if fit.is_some() {
        source_size.or(state.authored_source_size)
    } else {
        state.authored_source_size
    };
    let desired_ratio = if fit.is_some() {
        image.aspect_ratio
    } else {
        state.authored_ratio
    };
    if image.aspect_fit != desired_fit
        || image.source_size != desired_source_size
        || image.aspect_ratio != desired_ratio
    {
        let image = scene
            .component_mut::<UiImage>(owner)?
            .ok_or("game.video-player.v1 requires a same-owner UiImage")?;
        image.aspect_fit = desired_fit;
        image.source_size = desired_source_size;
        image.aspect_ratio = desired_ratio;
    }
    state.applied_fit = fit;
    Ok(state)
}

/// Bounded per-scene video player runtime. It stores exactly one small clock
/// entry per authored player and never copies frame lists. All writes go
/// through `SceneGraph::component_mut::<UiImage>`: a legacy frame-list player
/// replaces the `texture` key and leaves `uv_min`/`uv_max` untouched, while a
/// sheet player writes `sheet.texture` plus the current cell's UVs. A
/// non-`no_scaling` aspect mode also writes `UiImage.aspect_fit` and
/// `source_size`. Borders, tint and every other authored field are preserved;
/// a `no_scaling` player never writes aspect metadata.
/// A bounded [`VideoPlayerEvent`] log (at most [`MAX_VIDEO_EVENTS`] entries) is
/// kept in memory only and is not checkpointed.
#[derive(Debug)]
pub struct SceneVideoRuntime {
    entries: BTreeMap<NodeId, VideoEntry>,
    events: Vec<VideoPlayerEvent>,
    capacity: usize,
}

impl Default for SceneVideoRuntime {
    fn default() -> Self {
        Self::new(MAX_VIDEO_PLAYERS)
    }
}

impl SceneVideoRuntime {
    /// Creates an empty runtime. The capacity is clamped to
    /// [`MAX_VIDEO_PLAYERS`]; a zero capacity admits no players.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: BTreeMap::new(),
            events: Vec::new(),
            capacity: capacity.min(MAX_VIDEO_PLAYERS),
        }
    }

    /// Creates a runtime and performs the initial discovery/texture write
    /// (including any non-`no_scaling` aspect-fit metadata) without advancing
    /// any clock. Discovery records no events, so the event log starts empty.
    /// # Errors
    /// Rejects malformed descriptors, missing UI components, invalid owners or
    /// a capacity overflow.
    pub fn build(scene: &mut SceneGraph, capacity: usize) -> Result<Self, GameplayError> {
        let mut runtime = Self::new(capacity);
        runtime.sync(scene)?;
        Ok(runtime)
    }

    /// Admitted player count.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Owner handles of all tracked players in stable scene slot order.
    pub fn owners(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.entries.keys().copied()
    }

    /// All tracked states in stable scene slot order.
    pub fn states(&self) -> impl Iterator<Item = VideoPlayerState> + '_ {
        self.entries
            .iter()
            .map(|(owner, entry)| video_state(*owner, entry))
    }

    /// Current state of one tracked player.
    #[must_use]
    pub fn state(&self, owner: NodeId) -> Option<VideoPlayerState> {
        let entry = self.entries.get(&owner)?;
        Some(video_state(owner, entry))
    }

    /// Current absolute frame index of one tracked player.
    #[must_use]
    pub fn frame(&self, owner: NodeId) -> Option<usize> {
        self.entries.get(&owner).map(|entry| entry.frame)
    }

    /// Clip length of one tracked player in seconds at its current authored
    /// frame rate (independent of playback speed).
    #[must_use]
    pub fn duration_seconds(&self, owner: NodeId) -> Option<f64> {
        self.entries
            .get(&owner)
            .map(|entry| entry.frames_len as f64 / f64::from(entry.fps))
    }

    /// Number of frames in one tracked player's clip.
    #[must_use]
    pub fn frame_count(&self, owner: NodeId) -> Option<usize> {
        self.entries.get(&owner).map(|entry| entry.frames_len)
    }

    /// Most recent recorded event, or `None` when the log is empty.
    #[must_use]
    pub fn event(&self) -> Option<&VideoPlayerEvent> {
        self.events.last()
    }

    /// Recorded events, oldest first.
    ///
    /// At most [`MAX_VIDEO_EVENTS`] entries are retained; when a step or API
    /// call records more, the oldest entries are discarded so the most recent
    /// events survive. `drain_events` and `clear_events` reset the log; events
    /// of owners whose descriptor was removed are dropped on the next
    /// [`Self::sync`] or [`Self::step`].
    #[must_use]
    pub fn events(&self) -> &[VideoPlayerEvent] {
        &self.events
    }

    /// Empties the event log and returns its previous contents, oldest first.
    /// Playback clocks and statuses are unchanged.
    pub fn drain_events(&mut self) -> Vec<VideoPlayerEvent> {
        std::mem::take(&mut self.events)
    }

    /// Drops every recorded event without touching playback state.
    pub fn clear_events(&mut self) {
        self.events.clear();
    }

    /// Discovers new `VideoPlayerElement`s, drops entries whose descriptor was
    /// removed with its owner, reconciles edited settings, writes the current
    /// frame key into each `UiImage` and synchronises the descriptor's
    /// aspect-fit metadata. Does not advance any clock and records no events;
    /// pending events of dropped owners are discarded.
    /// # Errors
    /// Rejects malformed descriptors, missing same-owner `UiElement`/`UiImage`,
    /// invalid owners or a capacity overflow.
    pub fn sync(&mut self, scene: &mut SceneGraph) -> Result<(), GameplayError> {
        self.advance(scene, None)
    }

    /// Fixed-step clock advance.
    ///
    /// A playing, active and enabled owner accumulates `dt * playback_speed`.
    /// `dt` must be finite and non-negative; zero is a valid no-op step. Every
    /// tracked player's current frame key is written into its `UiImage.texture`
    /// and the descriptor's aspect-fit metadata is synchronised into the same
    /// image.
    ///
    /// Settings edits are reconciled on the same call: a `start_frame` change
    /// restarts at the new start, a rate or `playback_speed` change preserves
    /// fractional progress through the current frame, and a shorter `frames`
    /// list clamps the frame to the new last frame. Newly discovered players
    /// start at `start_frame`
    /// (`Playing` with `autoplay`, otherwise `Stopped`). A looping player wraps
    /// to frame 0; a non-looping player stops on its last frame. Entries for
    /// owners without a `VideoPlayerElement` are dropped.
    ///
    /// This call records the step-driven events. Per owner, in `NodeId` order,
    /// `FrameReady` is recorded when the frame index displayed after the call
    /// differs from the one displayed before it (clock advance or reconciled
    /// settings), followed by `Looped` when a looping clip crossed its end and
    /// `Completed` when a non-looping clip stopped on its last frame. One
    /// `Looped`/`Completed` is recorded per step regardless of how many frames
    /// or cycles the step crossed. Settings reconciliation and `sync` alone do
    /// not record events, and a step that changes nothing records nothing.
    /// # Errors
    /// Rejects nonfinite or negative `dt`, malformed descriptors, missing
    /// same-owner UI components, invalid owners or a capacity overflow.
    pub fn step(&mut self, scene: &mut SceneGraph, dt: f32) -> Result<(), GameplayError> {
        if !dt.is_finite() || dt < 0.0 {
            return Err("invalid video step delta".into());
        }
        self.advance(scene, Some(dt))
    }

    #[expect(
        clippy::too_many_lines,
        reason = "discovery, clock reconciliation, aspect sync and event ordering stay in one pass"
    )]
    fn advance(&mut self, scene: &mut SceneGraph, dt: Option<f32>) -> Result<(), GameplayError> {
        validate_video_player_descriptors(scene)?;
        let present: BTreeSet<NodeId> = scene
            .components::<VideoPlayerElement>()
            .map(|(owner, _)| owner)
            .collect();
        self.entries.retain(|owner, _| present.contains(owner));
        self.events.retain(|event| present.contains(&event.owner));
        let new_owners = present
            .iter()
            .filter(|owner| !self.entries.contains_key(owner))
            .count();
        if self.entries.len().saturating_add(new_owners) > self.capacity {
            return Err("scene video player capacity".into());
        }
        for owner in present {
            let (
                frames_len,
                fps,
                start_frame,
                looping,
                autoplay,
                playback_speed,
                metadata,
                aspect_ratio,
                source_size,
            ) = {
                let descriptor = scene
                    .component::<VideoPlayerElement>(owner)?
                    .ok_or("missing game.video-player.v1 descriptor")?;
                (
                    descriptor.frame_count(),
                    descriptor.frames_per_second,
                    descriptor.start_frame,
                    descriptor.looping,
                    descriptor.autoplay,
                    descriptor.playback_speed,
                    VideoMetadata::from_descriptor(descriptor),
                    descriptor.aspect_ratio,
                    descriptor.source_size,
                )
            };
            let aspect = match self.entries.get(&owner) {
                Some(entry) => entry.aspect,
                None => {
                    let image = scene
                        .component::<UiImage>(owner)?
                        .ok_or("game.video-player.v1 requires a same-owner UiImage")?;
                    VideoAspectState::capture(image)
                }
            };
            // Frame shown before this call; a newly discovered player's initial
            // frame is `start_frame` (discovery itself records no event).
            let previous_frame = self
                .entries
                .get(&owner)
                .map_or(start_frame, |entry| entry.frame);
            let (frame, time, outcome) = {
                let entry = self.entries.entry(owner).or_insert_with(|| VideoEntry {
                    frame: start_frame,
                    elapsed: 0.0,
                    status: if autoplay {
                        VideoPlaybackStatus::Playing
                    } else {
                        VideoPlaybackStatus::Stopped
                    },
                    frames_len,
                    fps,
                    start_frame,
                    playback_speed,
                    looping,
                    metadata: metadata.clone(),
                    aspect,
                });
                reconcile_video_entry(
                    entry,
                    frames_len,
                    fps,
                    start_frame,
                    playback_speed,
                    looping,
                    metadata,
                );
                let outcome = if let Some(dt) = dt
                    && entry.status == VideoPlaybackStatus::Playing
                    && scene.active_in_hierarchy(owner)?
                    && ui_enabled(scene, owner)?
                {
                    advance_video_entry(
                        entry,
                        f64::from(dt) * f64::from(entry.playback_speed),
                        looping,
                    )
                } else {
                    VideoStepOutcome::default()
                };
                let time = entry.frame as f64 / f64::from(entry.fps) + entry.elapsed;
                (entry.frame, time, outcome)
            };
            let aspect = apply_video_aspect(scene, owner, aspect, aspect_ratio, source_size)?;
            if let Some(entry) = self.entries.get_mut(&owner) {
                entry.aspect = aspect;
            }
            write_video_frame(scene, owner, frame)?;
            if dt.is_some() && frame != previous_frame {
                push_video_event(
                    &mut self.events,
                    VideoPlayerEvent {
                        owner,
                        kind: VideoEventKind::FrameReady,
                        frame,
                        time,
                    },
                );
            }
            if outcome.wrapped {
                push_video_event(
                    &mut self.events,
                    VideoPlayerEvent {
                        owner,
                        kind: VideoEventKind::Looped,
                        frame,
                        time,
                    },
                );
            }
            if outcome.completed {
                push_video_event(
                    &mut self.events,
                    VideoPlayerEvent {
                        owner,
                        kind: VideoEventKind::Completed,
                        frame,
                        time,
                    },
                );
            }
        }
        Ok(())
    }

    /// Starts or resumes playback for one tracked owner.
    ///
    /// A paused player resumes from its current frame and elapsed time. A
    /// stopped player continues from its current frame, except a non-looping
    /// player sitting on its last frame (a naturally finished clip), which
    /// restarts from `start_frame`. Returns `false` for an untracked owner.
    ///
    /// Records [`VideoEventKind::Played`] when the call changes the player to
    /// `Playing`. Calling `play` on an already playing player returns `true`
    /// without recording an event.
    /// # Errors
    /// Rejects malformed descriptors or missing UI components; may discover
    /// new players (and their autoplay state) first.
    pub fn play(&mut self, scene: &mut SceneGraph, owner: NodeId) -> Result<bool, GameplayError> {
        self.sync(scene)?;
        let event = {
            let Some(entry) = self.entries.get_mut(&owner) else {
                return Ok(false);
            };
            let (frames_len, looping, start_frame) = {
                let descriptor = scene
                    .component::<VideoPlayerElement>(owner)?
                    .ok_or("missing game.video-player.v1 descriptor")?;
                (
                    descriptor.frame_count(),
                    descriptor.looping,
                    descriptor.start_frame,
                )
            };
            let (frame_before, elapsed_before, status_before) =
                (entry.frame, entry.elapsed, entry.status);
            if entry.status == VideoPlaybackStatus::Stopped
                && !looping
                && entry.frame + 1 >= frames_len
            {
                entry.frame = start_frame;
                entry.elapsed = 0.0;
            }
            entry.status = VideoPlaybackStatus::Playing;
            let frame = entry.frame;
            let changed = entry.frame != frame_before
                || entry.elapsed != elapsed_before
                || entry.status != status_before;
            write_video_frame(scene, owner, frame)?;
            changed.then(|| video_event(owner, entry, VideoEventKind::Played))
        };
        if let Some(event) = event {
            push_video_event(&mut self.events, event);
        }
        Ok(true)
    }

    /// Pauses a playing owner, keeping its frame and elapsed time. Pausing a
    /// stopped or already paused player leaves the status unchanged. Returns
    /// `false` for an untracked owner. Records [`VideoEventKind::Paused`] only
    /// when a playing player actually moves to `Paused`.
    pub fn pause(&mut self, owner: NodeId) -> bool {
        let Some(entry) = self.entries.get_mut(&owner) else {
            return false;
        };
        if entry.status == VideoPlaybackStatus::Playing {
            entry.status = VideoPlaybackStatus::Paused;
            let event = video_event(owner, entry, VideoEventKind::Paused);
            push_video_event(&mut self.events, event);
        }
        true
    }

    /// Stops one tracked owner and rewinds it to the authored `start_frame`,
    /// writing that frame key to its `UiImage`. Returns `false` for an
    /// untracked owner. Records [`VideoEventKind::Stopped`] when the call
    /// changes the player's status, frame or elapsed time; stopping an already
    /// stopped player at its start frame is silent.
    /// # Errors
    /// Rejects malformed descriptors or missing UI components.
    pub fn stop(&mut self, scene: &mut SceneGraph, owner: NodeId) -> Result<bool, GameplayError> {
        self.sync(scene)?;
        let event = {
            let Some(entry) = self.entries.get_mut(&owner) else {
                return Ok(false);
            };
            let start_frame = scene
                .component::<VideoPlayerElement>(owner)?
                .ok_or("missing game.video-player.v1 descriptor")?
                .start_frame;
            let (frame_before, elapsed_before, status_before) =
                (entry.frame, entry.elapsed, entry.status);
            entry.frame = start_frame;
            entry.elapsed = 0.0;
            entry.status = VideoPlaybackStatus::Stopped;
            let changed = entry.frame != frame_before
                || entry.elapsed != elapsed_before
                || entry.status != status_before;
            write_video_frame(scene, owner, start_frame)?;
            changed.then(|| video_event(owner, entry, VideoEventKind::Stopped))
        };
        if let Some(event) = event {
            push_video_event(&mut self.events, event);
        }
        Ok(true)
    }

    /// Scrubs one tracked owner to `frame` (an absolute index in `frames`),
    /// zeroing elapsed time and preserving the current playing/paused/stopped
    /// status. Returns `false` for an untracked owner. Records
    /// [`VideoEventKind::Seeked`] when the frame or elapsed phase changes;
    /// seeking to the exact current position is silent.
    /// # Errors
    /// Rejects out-of-range frame indices, malformed descriptors and missing
    /// UI components.
    pub fn seek(
        &mut self,
        scene: &mut SceneGraph,
        owner: NodeId,
        frame: usize,
    ) -> Result<bool, GameplayError> {
        self.sync(scene)?;
        if !self.entries.contains_key(&owner) {
            return Ok(false);
        }
        let frames_len = scene
            .component::<VideoPlayerElement>(owner)?
            .ok_or("missing game.video-player.v1 descriptor")?
            .frame_count();
        if frame >= frames_len {
            return Err("invalid video frame index".into());
        }
        let event = {
            let entry = self
                .entries
                .get_mut(&owner)
                .ok_or("missing video player state")?;
            let changed = entry.frame != frame || entry.elapsed != 0.0;
            entry.frame = frame;
            entry.elapsed = 0.0;
            write_video_frame(scene, owner, frame)?;
            changed.then(|| video_event(owner, entry, VideoEventKind::Seeked))
        };
        if let Some(event) = event {
            push_video_event(&mut self.events, event);
        }
        Ok(true)
    }

    /// Scrubs one tracked owner to `seconds` in the clip, preserving the
    /// current playing/paused/stopped status. Fractional seconds select the
    /// containing frame and its elapsed phase. Values at or beyond the clip
    /// duration clamp to the end of the last frame; nonfinite or negative
    /// values are rejected. Returns `false` for an untracked owner. Records
    /// [`VideoEventKind::Seeked`] when the selected frame or elapsed phase
    /// changes; seeking to the exact current position is silent.
    /// # Errors
    /// Rejects nonfinite or negative times, malformed descriptors and missing
    /// UI components.
    pub fn seek_time(
        &mut self,
        scene: &mut SceneGraph,
        owner: NodeId,
        seconds: f64,
    ) -> Result<bool, GameplayError> {
        self.sync(scene)?;
        if !self.entries.contains_key(&owner) {
            return Ok(false);
        }
        if !seconds.is_finite() || seconds < 0.0 {
            return Err("invalid video seek time".into());
        }
        let (frames_len, fps) = {
            let descriptor = scene
                .component::<VideoPlayerElement>(owner)?
                .ok_or("missing game.video-player.v1 descriptor")?;
            (descriptor.frame_count(), descriptor.frames_per_second)
        };
        let frame_duration = 1.0 / f64::from(fps);
        let duration = frames_len as f64 * frame_duration;
        let max_elapsed = frame_duration * (1.0 - 1e-9);
        let (frame, elapsed) = if seconds >= duration {
            (frames_len - 1, max_elapsed)
        } else {
            let frame = ((seconds * f64::from(fps)).floor() as usize).min(frames_len - 1);
            let elapsed = (seconds - frame as f64 * frame_duration).clamp(0.0, max_elapsed);
            (frame, elapsed)
        };
        let event = {
            let entry = self
                .entries
                .get_mut(&owner)
                .ok_or("missing video player state")?;
            let changed = entry.frame != frame || entry.elapsed != elapsed;
            entry.frame = frame;
            entry.elapsed = elapsed;
            write_video_frame(scene, owner, frame)?;
            changed.then(|| video_event(owner, entry, VideoEventKind::Seeked))
        };
        if let Some(event) = event {
            push_video_event(&mut self.events, event);
        }
        Ok(true)
    }

    /// Captures clock state by durable owner identity. The runtime-only event
    /// log is not part of the checkpoint and does not affect its byte budget.
    /// # Errors
    /// Rejects unidentified owners, JSON serialization failures or exceeding
    /// `max_bytes`.
    pub fn checkpoint(
        &self,
        identify: impl Fn(NodeId) -> Option<ObjectId>,
        max_bytes: usize,
    ) -> Result<SceneVideoRuntimeCheckpoint, GameplayError> {
        let mut entries = Vec::with_capacity(self.entries.len());
        for (owner, entry) in &self.entries {
            entries.push(VideoPlayerCheckpoint {
                owner: identify(*owner).ok_or("unidentified video player owner")?,
                frame: entry.frame,
                elapsed_bits: entry.elapsed.to_bits(),
                status: entry.status,
                fps_bits: entry.fps.to_bits(),
                frames_len: entry.frames_len,
                start_frame: entry.start_frame,
                playback_speed_bits: entry.playback_speed.to_bits(),
            });
        }
        let saved = SceneVideoRuntimeCheckpoint {
            version: VIDEO_CHECKPOINT_VERSION,
            entries,
        };
        saved.validate()?;
        let json = serde_json::to_string(&saved)?;
        if json.len() > max_bytes {
            return Err("video checkpoint byte budget".into());
        }
        Ok(saved)
    }

    /// Replaces the runtime state from a checkpoint and resolves durable
    /// owners through `resolve`. Settings saved in the checkpoint are reconciled
    /// against the current descriptors (rate phase, clamped frame, changed
    /// start), and the restored frame key plus the descriptor's aspect-fit
    /// metadata are written to each `UiImage`. Authored metadata
    /// (`time_update_mode`, `render_mode`, `time_reference`,
    /// `wait_for_first_frame`, `skip_on_drop`) is derived from the current
    /// descriptor; the checkpoint never stores it. On success the runtime-only
    /// event log is cleared: restoring replaces the clock state and does not
    /// replay or persist events.
    /// # Errors
    /// Rejects corrupt/out-of-range checkpoints, duplicate or foreign owners,
    /// missing descriptors/UI components, unidentified runtime capacity overflow
    /// and unresolved owners.
    pub fn restore(
        &mut self,
        scene: &mut SceneGraph,
        saved: &SceneVideoRuntimeCheckpoint,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
    ) -> Result<(), GameplayError> {
        saved.validate()?;
        if saved.entries.len() > self.capacity {
            return Err("video checkpoint capacity".into());
        }
        validate_video_player_descriptors(scene)?;
        let mut entries = BTreeMap::new();
        for saved_entry in &saved.entries {
            let owner = resolve(&saved_entry.owner).ok_or("missing video checkpoint owner")?;
            if entries.contains_key(&owner) {
                return Err("duplicate video checkpoint owner".into());
            }
            let (
                frames_len,
                fps,
                start_frame,
                playback_speed,
                looping,
                metadata,
                aspect_ratio,
                source_size,
            ) = {
                let descriptor = scene
                    .component::<VideoPlayerElement>(owner)?
                    .ok_or("foreign video checkpoint owner")?;
                (
                    descriptor.frame_count(),
                    descriptor.frames_per_second,
                    descriptor.start_frame,
                    descriptor.playback_speed,
                    descriptor.looping,
                    VideoMetadata::from_descriptor(descriptor),
                    descriptor.aspect_ratio,
                    descriptor.source_size,
                )
            };
            let aspect = {
                let image = scene
                    .component::<UiImage>(owner)?
                    .ok_or("game.video-player.v1 requires a same-owner UiImage")?;
                VideoAspectState::capture(image)
            };
            let aspect = apply_video_aspect(scene, owner, aspect, aspect_ratio, source_size)?;
            let mut entry = VideoEntry {
                frame: saved_entry.frame,
                elapsed: f64::from_bits(saved_entry.elapsed_bits),
                status: saved_entry.status,
                frames_len: saved_entry.frames_len,
                fps: f32::from_bits(saved_entry.fps_bits),
                start_frame: saved_entry.start_frame,
                playback_speed: f32::from_bits(saved_entry.playback_speed_bits),
                looping,
                metadata: metadata.clone(),
                aspect,
            };
            reconcile_video_entry(
                &mut entry,
                frames_len,
                fps,
                start_frame,
                playback_speed,
                looping,
                metadata,
            );
            if entry.frame >= frames_len || entry.elapsed >= 1.0 / f64::from(fps) {
                return Err("invalid video checkpoint state".into());
            }
            write_video_frame(scene, owner, entry.frame)?;
            entries.insert(owner, entry);
        }
        self.entries = entries;
        self.events.clear();
        Ok(())
    }
}

/// Serializable clock state of one [`SceneVideoRuntime`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneVideoRuntimeCheckpoint {
    #[serde(default = "default_video_checkpoint_version")]
    version: u32,
    #[serde(default)]
    entries: Vec<VideoPlayerCheckpoint>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct VideoPlayerCheckpoint {
    owner: ObjectId,
    frame: usize,
    #[serde(default)]
    elapsed_bits: u64,
    #[serde(default)]
    status: VideoPlaybackStatus,
    #[serde(default)]
    fps_bits: u32,
    #[serde(default)]
    frames_len: usize,
    #[serde(default)]
    start_frame: usize,
    /// Authored playback speed multiplier in effect when this entry was
    /// captured. Legacy checkpoints without the field default to `1.0`.
    #[serde(default = "default_video_playback_speed_bits")]
    playback_speed_bits: u32,
}

impl Default for SceneVideoRuntimeCheckpoint {
    fn default() -> Self {
        Self {
            version: VIDEO_CHECKPOINT_VERSION,
            entries: Vec::new(),
        }
    }
}

impl SceneVideoRuntimeCheckpoint {
    /// True when no players were recorded (also the decoding result for a
    /// legacy checkpoint without a video section).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Validates the checkpoint version, entry count, owner identity, frame
    /// ranges, clock, fps and playback speed.
    /// # Errors
    /// Rejects corrupt or out-of-range state.
    pub fn validate(&self) -> Result<(), GameplayError> {
        if self.version != VIDEO_CHECKPOINT_VERSION {
            return Err("invalid video checkpoint version".into());
        }
        if self.entries.len() > MAX_VIDEO_PLAYERS {
            return Err("video checkpoint capacity".into());
        }
        let mut owners = BTreeSet::new();
        for entry in &self.entries {
            if entry.owner.0.is_empty() {
                return Err("invalid video checkpoint owner".into());
            }
            if !owners.insert(&entry.owner) {
                return Err("duplicate video checkpoint owner".into());
            }
            if entry.frames_len == 0
                || entry.frames_len > MAX_VIDEO_FRAMES
                || entry.start_frame >= entry.frames_len
                || entry.frame >= entry.frames_len
            {
                return Err("invalid video checkpoint frame".into());
            }
            let fps = f32::from_bits(entry.fps_bits);
            if !fps.is_finite() || !(MIN_VIDEO_FPS..=MAX_VIDEO_FPS).contains(&fps) {
                return Err("invalid video checkpoint fps".into());
            }
            let elapsed = f64::from_bits(entry.elapsed_bits);
            if !elapsed.is_finite() || elapsed < 0.0 || elapsed >= 1.0 / f64::from(fps) {
                return Err("invalid video checkpoint clock".into());
            }
            let playback_speed = f32::from_bits(entry.playback_speed_bits);
            if !playback_speed.is_finite()
                || !(MIN_VIDEO_PLAYBACK_SPEED..=MAX_VIDEO_PLAYBACK_SPEED).contains(&playback_speed)
            {
                return Err("invalid video checkpoint playback speed".into());
            }
        }
        Ok(())
    }

    /// Serializes the checkpoint with a byte budget.
    /// # Errors
    /// Rejects oversized output or serialization failures.
    pub fn to_json(&self, max_bytes: usize) -> Result<String, GameplayError> {
        self.validate()?;
        let json = serde_json::to_string(self)?;
        if json.len() > max_bytes {
            return Err("video checkpoint byte budget".into());
        }
        Ok(json)
    }

    /// Parses and range-checks a checkpoint with a byte budget. Missing
    /// optional fields (`version`, `entries`) default to version 1 with an
    /// empty entry list so legacy/host JSON without video state still parses.
    /// # Errors
    /// Rejects oversized input, malformed JSON or corrupt/out-of-range state.
    pub fn from_json(json: &str, max_bytes: usize) -> Result<Self, GameplayError> {
        if json.len() > max_bytes {
            return Err("video checkpoint byte budget".into());
        }
        let saved: Self = serde_json::from_str(json)?;
        saved.validate()?;
        Ok(saved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_scene::Transform;

    fn ui_element(enabled: bool) -> UiElement {
        UiElement {
            origin: [0.0; 2],
            size: [1.0; 2],
            color: [0.2, 0.3, 0.4, 1.0],
            layer: 0,
            enabled,
            action: None,
            text: None,
        }
    }

    fn ui_image() -> UiImage {
        UiImage {
            texture: "ui/base".into(),
            uv_min: [0.1, 0.2],
            uv_max: [0.9, 0.8],
            borders: [1.0, 2.0, 3.0, 4.0],
            tint: [0.5, 0.25, 0.75, 1.0],
            ..Default::default()
        }
    }

    fn player(frames: &[&str], fps: f32) -> VideoPlayerElement {
        VideoPlayerElement {
            frames: frames.iter().map(|frame| (*frame).to_owned()).collect(),
            frames_per_second: fps,
            playback_speed: 1.0,
            time_update_mode: VideoTimeUpdateMode::GameTime,
            render_mode: VideoRenderMode::ApiOnly,
            time_reference: VideoTimeReference::Freerun,
            wait_for_first_frame: false,
            skip_on_drop: true,
            audio_output_mode: VideoAudioOutputMode::None,
            audio_track_count: 0,
            controlled_audio_track_count: 0,
            controlled_audio_tracks: Vec::new(),
            mute: false,
            volume: 1.0,
            looping: true,
            autoplay: true,
            start_frame: 0,
            aspect_ratio: VideoAspectRatio::NoScaling,
            source_size: None,
            name: None,
            sheet: None,
        }
    }

    fn spawn_ui(scene: &mut SceneGraph) -> NodeId {
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, ui_element(true)).unwrap();
        scene.insert_component(owner, ui_image()).unwrap();
        owner
    }

    fn one_player(frames: &[&str], fps: f32) -> (SceneGraph, NodeId, SceneVideoRuntime) {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        scene.insert_component(owner, player(frames, fps)).unwrap();
        let runtime = SceneVideoRuntime::build(&mut scene, 8).unwrap();
        (scene, owner, runtime)
    }

    fn texture(scene: &SceneGraph, owner: NodeId) -> String {
        scene
            .component::<UiImage>(owner)
            .unwrap()
            .unwrap()
            .texture
            .clone()
    }

    fn close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-6,
            "expected {expected}, got {actual}"
        );
    }

    fn kinds(events: &[VideoPlayerEvent]) -> Vec<VideoEventKind> {
        events.iter().map(|event| event.kind).collect()
    }

    #[test]
    fn descriptor_schema_defaults_validate_and_roundtrip() {
        let minimal: VideoPlayerElement = serde_json::from_value(serde_json::json!({
            "frames": ["ui/f0", "ui/f1"],
            "frames_per_second": 24.0
        }))
        .unwrap();
        assert!(minimal.valid());
        assert!(minimal.looping);
        assert!(!minimal.autoplay);
        assert_eq!(minimal.start_frame, 0);
        assert_eq!(minimal.name, None);
        assert_eq!(minimal.playback_speed, 1.0);
        assert_eq!(minimal.aspect_ratio, VideoAspectRatio::NoScaling);
        assert_eq!(minimal.source_size, None);
        assert_eq!(minimal.time_update_mode, VideoTimeUpdateMode::GameTime);

        let encoded = serde_json::to_value(&minimal).unwrap();
        assert_eq!(encoded["loop"], true);
        assert_eq!(encoded["autoplay"], false);
        assert_eq!(encoded["start_frame"], 0);
        assert_eq!(encoded["playback_speed"], 1.0);
        assert!(encoded.get("name").is_none());
        assert!(encoded.get("aspect_ratio").is_none());
        assert!(encoded.get("source_size").is_none());
        assert!(encoded.get("time_update_mode").is_none());

        let full = VideoPlayerElement {
            frames: vec!["ui/f0".into(), "ui/f1".into()],
            frames_per_second: 12.5,
            playback_speed: 2.5,
            time_update_mode: VideoTimeUpdateMode::UnscaledGameTime,
            render_mode: VideoRenderMode::CameraFarPlane,
            time_reference: VideoTimeReference::InternalTime,
            wait_for_first_frame: true,
            skip_on_drop: false,
            audio_output_mode: VideoAudioOutputMode::AudioSource,
            audio_track_count: 2,
            controlled_audio_track_count: 2,
            controlled_audio_tracks: vec![1, 0],
            mute: true,
            volume: 0.5,
            looping: false,
            autoplay: true,
            start_frame: 1,
            aspect_ratio: VideoAspectRatio::FitOutside,
            source_size: Some([640.0, 360.0]),
            name: Some("intro".into()),
            sheet: None,
        };
        let text = serde_json::to_string(&full).unwrap();
        assert!(text.contains("\"loop\":false"));
        assert!(text.contains("\"playback_speed\":2.5"));
        assert!(text.contains("\"aspect_ratio\":\"fit_outside\""));
        assert!(text.contains("\"source_size\":[640.0,360.0]"));
        assert!(text.contains("\"time_update_mode\":\"unscaled_game_time\""));
        assert!(text.contains("\"render_mode\":\"camera_far_plane\""));
        assert!(text.contains("\"time_reference\":\"internal_time\""));
        assert!(text.contains("\"wait_for_first_frame\":true"));
        assert!(text.contains("\"skip_on_drop\":false"));
        assert!(text.contains("\"audio_output_mode\":\"audio_source\""));
        assert!(text.contains("\"audio_track_count\":2"));
        assert!(text.contains("\"controlled_audio_track_count\":2"));
        assert!(text.contains("\"controlled_audio_tracks\":[1,0]"));
        assert!(text.contains("\"mute\":true"));
        assert!(text.contains("\"volume\":0.5"));
        assert_eq!(
            serde_json::from_str::<VideoPlayerElement>(&text).unwrap(),
            full
        );

        let unknown = serde_json::from_value::<VideoPlayerElement>(serde_json::json!({
            "frames": ["ui/f0"],
            "frames_per_second": 24.0,
            "speed": 2.0
        }));
        assert!(unknown.is_err());
        let missing_rate = serde_json::from_value::<VideoPlayerElement>(serde_json::json!({
            "frames": ["ui/f0"]
        }));
        assert!(missing_rate.is_err());
        assert_eq!(VIDEO_PLAYER_SCHEMA, "game.video-player.v1");
    }

    #[test]
    fn descriptor_value_validation_rejects_malformed_fields() {
        let base = player(&["ui/f0", "ui/f1"], 24.0);
        assert!(base.valid());

        for mutate in [
            (|p: &mut VideoPlayerElement| p.frames.clear()) as fn(&mut VideoPlayerElement),
            |p| p.frames[0].clear(),
            |p| p.frames[0] = "bad\nkey".into(),
            |p| p.frames[0] = "x".repeat(MAX_VIDEO_FRAME_KEY_BYTES + 1),
            |p| p.frames = vec!["ui/f".into(); MAX_VIDEO_FRAMES + 1],
            |p| p.frames_per_second = 0.0,
            |p| p.frames_per_second = 0.099,
            |p| p.frames_per_second = 120.1,
            |p| p.frames_per_second = f32::NAN,
            |p| p.frames_per_second = f32::INFINITY,
            |p| p.frames_per_second = -24.0,
            |p| p.playback_speed = 0.0,
            |p| p.playback_speed = 0.049,
            |p| p.playback_speed = 16.1,
            |p| p.playback_speed = f32::NAN,
            |p| p.playback_speed = f32::INFINITY,
            |p| p.playback_speed = -1.0,
            |p| p.source_size = Some([0.0, 10.0]),
            |p| p.source_size = Some([0.5, 10.0]),
            |p| p.source_size = Some([10.0, 0.0]),
            |p| p.source_size = Some([-1.0, 10.0]),
            |p| p.source_size = Some([MAX_VIDEO_SOURCE_DIMENSION + 1.0, 10.0]),
            |p| p.source_size = Some([10.0, MAX_VIDEO_SOURCE_DIMENSION + 1.0]),
            |p| p.source_size = Some([f32::NAN, 10.0]),
            |p| p.source_size = Some([10.0, f32::INFINITY]),
            |p| p.start_frame = 2,
            |p| p.name = Some(String::new()),
            |p| p.name = Some("bad\nname".into()),
            |p| p.name = Some("x".repeat(MAX_VIDEO_NAME_BYTES + 1)),
        ] {
            let mut candidate = base.clone();
            mutate(&mut candidate);
            assert!(!candidate.valid());
        }

        let mut edges = base.clone();
        edges.frames_per_second = MIN_VIDEO_FPS;
        edges.start_frame = 1;
        assert!(edges.valid());
        edges.frames_per_second = MAX_VIDEO_FPS;
        assert!(edges.valid());
        edges.playback_speed = MIN_VIDEO_PLAYBACK_SPEED;
        assert!(edges.valid());
        edges.playback_speed = MAX_VIDEO_PLAYBACK_SPEED;
        assert!(edges.valid());
        edges.source_size = Some([MIN_VIDEO_SOURCE_DIMENSION, MAX_VIDEO_SOURCE_DIMENSION]);
        assert!(edges.valid());
        edges.source_size = Some([MAX_VIDEO_SOURCE_DIMENSION, MIN_VIDEO_SOURCE_DIMENSION]);
        assert!(edges.valid());
        edges.frames = vec!["ui/f".into(); MAX_VIDEO_FRAMES];
        edges.frames[0] = "x".repeat(MAX_VIDEO_FRAME_KEY_BYTES);
        edges.start_frame = MAX_VIDEO_FRAMES - 1;
        edges.name = Some("é".repeat(MAX_VIDEO_NAME_BYTES / 2));
        assert!(edges.valid());
    }

    #[test]
    fn validation_requires_same_owner_ui_element_and_image_even_when_inactive() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        scene
            .insert_component(owner, player(&["ui/f0", "ui/f1"], 10.0))
            .unwrap();
        validate_video_player_descriptors(&scene).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        assert_eq!(runtime.len(), 1);

        // Descriptor only, no UI components.
        let orphan = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(orphan, player(&["ui/f0"], 10.0))
            .unwrap();
        assert!(validate_video_player_descriptors(&scene).is_err());
        assert!(runtime.step(&mut scene, 0.0).is_err());
        scene
            .remove_component::<VideoPlayerElement>(orphan)
            .unwrap();

        // Same owner, but missing UiImage.
        scene.remove_component::<UiImage>(owner).unwrap();
        assert!(validate_video_player_descriptors(&scene).is_err());
        assert_eq!(
            runtime.step(&mut scene, 0.0).unwrap_err().to_string(),
            "game.video-player.v1 requires same-owner UiElement and UiImage"
        );
        scene.insert_component(owner, ui_image()).unwrap();
        runtime.step(&mut scene, 0.0).unwrap();

        // Same owner, but missing UiElement.
        scene.remove_component::<UiElement>(owner).unwrap();
        assert!(validate_video_player_descriptors(&scene).is_err());
        scene.insert_component(owner, ui_element(true)).unwrap();
        runtime.step(&mut scene, 0.0).unwrap();

        // Malformed values reject even when the owner is inactive.
        scene.set_active(owner, false).unwrap();
        let mut bad = scene
            .component::<VideoPlayerElement>(owner)
            .unwrap()
            .unwrap()
            .clone();
        bad.frames_per_second = f32::NAN;
        scene.insert_component(owner, bad).unwrap();
        assert!(validate_video_player_descriptors(&scene).is_err());
        assert_eq!(
            runtime.step(&mut scene, 0.016).unwrap_err().to_string(),
            "invalid game.video-player.v1 descriptor"
        );
    }

    #[test]
    fn initial_sync_applies_autoplay_and_start_frame_and_only_writes_texture() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let element_before = scene
            .component::<UiElement>(owner)
            .unwrap()
            .unwrap()
            .clone();
        let mut descriptor = player(&["ui/f0", "ui/f1", "ui/f2"], 10.0);
        descriptor.autoplay = false;
        descriptor.start_frame = 2;
        descriptor.looping = false;
        scene.insert_component(owner, descriptor.clone()).unwrap();

        let mut runtime = SceneVideoRuntime::new(4);
        runtime.sync(&mut scene).unwrap();
        let state = runtime.state(owner).unwrap();
        assert_eq!(state.frame, 2);
        assert_eq!(state.status, VideoPlaybackStatus::Stopped);
        assert_eq!(state.elapsed, 0.0);
        assert_eq!(runtime.frame(owner), Some(2));
        assert_eq!(texture(&scene, owner), "ui/f2");
        assert_eq!(
            scene.component::<VideoPlayerElement>(owner).unwrap(),
            Some(&descriptor)
        );
        assert_eq!(
            scene.component::<UiElement>(owner).unwrap(),
            Some(&element_before)
        );
        let image = scene.component::<UiImage>(owner).unwrap().unwrap();
        assert_eq!(image.texture, "ui/f2");
        assert_eq!(image.uv_min, [0.1, 0.2]);
        assert_eq!(image.uv_max, [0.9, 0.8]);
        assert_eq!(image.borders, [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(image.tint, [0.5, 0.25, 0.75, 1.0]);

        // Not autoplaying: time does not move until play.
        runtime.step(&mut scene, 5.0).unwrap();
        assert_eq!(runtime.state(owner).unwrap().frame, 2);
        assert_eq!(
            runtime.state(owner).unwrap().status,
            VideoPlaybackStatus::Stopped
        );

        runtime.play(&mut scene, owner).unwrap();
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(
            runtime.state(owner).unwrap().status,
            VideoPlaybackStatus::Stopped
        );
        assert_eq!(runtime.state(owner).unwrap().frame, 2);

        // A fresh autoplay player starts playing on first discovery and uses dt.
        let other = spawn_ui(&mut scene);
        let mut auto = player(&["ui/a", "ui/b"], 2.0);
        auto.start_frame = 1;
        scene.insert_component(other, auto).unwrap();
        runtime.step(&mut scene, 0.0).unwrap();
        let state = runtime.state(other).unwrap();
        assert_eq!(state.status, VideoPlaybackStatus::Playing);
        assert_eq!(state.frame, 1);
        assert_eq!(texture(&scene, other), "ui/b");
        runtime.step(&mut scene, 0.25).unwrap();
        assert_eq!(runtime.state(other).unwrap().frame, 1);
        close(runtime.state(other).unwrap().elapsed, 0.25);
        runtime.step(&mut scene, 0.25).unwrap();
        assert_eq!(runtime.state(other).unwrap().frame, 0);
        assert_eq!(texture(&scene, other), "ui/a");
    }

    #[test]
    fn playback_timing_advances_frames_by_fixed_dt_with_fractional_remainder() {
        let (mut scene, owner, mut runtime) = one_player(&["f0", "f1", "f2", "f3"], 2.0);
        assert_eq!(
            runtime.state(owner).unwrap().status,
            VideoPlaybackStatus::Playing
        );
        assert_eq!(texture(&scene, owner), "f0");

        runtime.step(&mut scene, 0.25).unwrap();
        assert_eq!(runtime.frame(owner), Some(0));
        close(runtime.state(owner).unwrap().elapsed, 0.25);
        assert_eq!(texture(&scene, owner), "f0");

        runtime.step(&mut scene, 0.25).unwrap();
        assert_eq!(runtime.frame(owner), Some(1));
        close(runtime.state(owner).unwrap().elapsed, 0.0);
        assert_eq!(texture(&scene, owner), "f1");

        runtime.step(&mut scene, 0.5).unwrap();
        assert_eq!(runtime.frame(owner), Some(2));
        close(runtime.state(owner).unwrap().elapsed, 0.0);
        assert_eq!(texture(&scene, owner), "f2");

        // A single large dt crosses several frames at once.
        runtime.step(&mut scene, 0.75).unwrap();
        assert_eq!(runtime.frame(owner), Some(3));
        close(runtime.state(owner).unwrap().elapsed, 0.25);
        assert_eq!(texture(&scene, owner), "f3");

        // Zero dt is valid and changes nothing.
        runtime.step(&mut scene, 0.0).unwrap();
        assert_eq!(runtime.frame(owner), Some(3));
        close(runtime.state(owner).unwrap().elapsed, 0.25);
    }

    #[test]
    fn fps_extremes_and_repeated_fractional_steps_are_deterministic() {
        // Minimum rate: one frame every ten seconds.
        let (mut scene, owner, mut runtime) = one_player(&["f0", "f1"], 0.1);
        runtime.step(&mut scene, 5.0).unwrap();
        assert_eq!(runtime.frame(owner), Some(0));
        close(runtime.state(owner).unwrap().elapsed, 5.0);
        runtime.step(&mut scene, 5.0).unwrap();
        assert_eq!(runtime.frame(owner), Some(1));
        close(runtime.state(owner).unwrap().elapsed, 0.0);

        // Maximum rate: a 1/120 s dt is one frame.
        let (mut scene, owner, mut runtime) = one_player(&["f0", "f1", "f2"], 120.0);
        runtime.step(&mut scene, 1.0 / 120.0).unwrap();
        assert_eq!(runtime.frame(owner), Some(1));
        assert!(runtime.state(owner).unwrap().elapsed < 1e-6);

        // 60 Hz stepping at 30 fps: one second is 30 frames (loop wraps).
        let frames: Vec<String> = (0..60).map(|index| format!("f{index}")).collect();
        let refs: Vec<&str> = frames.iter().map(String::as_str).collect();
        let (mut scene, owner, mut runtime) = one_player(&refs, 30.0);
        for _ in 0..60 {
            runtime.step(&mut scene, 1.0 / 60.0).unwrap();
        }
        assert_eq!(runtime.frame(owner), Some(30));
        assert!(runtime.state(owner).unwrap().elapsed < 1e-5);
    }

    #[test]
    fn loop_wraps_to_frame_zero_and_continues() {
        let (mut scene, owner, mut runtime) = one_player(&["f0", "f1", "f2"], 10.0);
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(runtime.frame(owner), Some(1));
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(runtime.frame(owner), Some(2));
        assert_eq!(texture(&scene, owner), "f2");
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(runtime.frame(owner), Some(0));
        assert_eq!(
            runtime.state(owner).unwrap().status,
            VideoPlaybackStatus::Playing
        );
        assert_eq!(texture(&scene, owner), "f0");

        // Three whole frames in one step wrap back with the remainder intact.
        runtime.step(&mut scene, 0.35).unwrap();
        assert_eq!(runtime.frame(owner), Some(0));
        close(runtime.state(owner).unwrap().elapsed, 0.05);

        // Looping starts at start_frame but wraps the whole list to frame 0.
        let (mut scene, owner, _runtime) = one_player(&["f0", "f1", "f2"], 10.0);
        let mut descriptor = scene
            .component::<VideoPlayerElement>(owner)
            .unwrap()
            .unwrap()
            .clone();
        descriptor.start_frame = 1;
        scene.insert_component(owner, descriptor).unwrap();
        let mut runtime2 = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        assert_eq!(runtime2.frame(owner), Some(1));
        assert_eq!(texture(&scene, owner), "f1");
        runtime2.step(&mut scene, 0.1).unwrap();
        assert_eq!(runtime2.frame(owner), Some(2));
        runtime2.step(&mut scene, 0.1).unwrap();
        assert_eq!(runtime2.frame(owner), Some(0));
        runtime2.step(&mut scene, 0.1).unwrap();
        assert_eq!(runtime2.frame(owner), Some(1));
    }

    #[test]
    fn non_loop_stops_on_last_frame_and_play_restarts_finished_clip() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut descriptor = player(&["f0", "f1", "f2"], 10.0);
        descriptor.looping = false;
        scene.insert_component(owner, descriptor).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();

        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(runtime.frame(owner), Some(1));
        runtime.step(&mut scene, 0.1).unwrap();
        let last = runtime.state(owner).unwrap();
        assert_eq!(last.frame, 2);
        assert_eq!(last.status, VideoPlaybackStatus::Playing);
        assert_eq!(texture(&scene, owner), "f2");

        // The last frame is held for its full duration before stopping.
        runtime.step(&mut scene, 0.05).unwrap();
        assert_eq!(
            runtime.state(owner).unwrap().status,
            VideoPlaybackStatus::Playing
        );
        runtime.step(&mut scene, 0.05).unwrap();
        let ended = runtime.state(owner).unwrap();
        assert_eq!(ended.frame, 2);
        assert_eq!(ended.status, VideoPlaybackStatus::Stopped);
        assert_eq!(ended.elapsed, 0.0);
        runtime.step(&mut scene, 1.0).unwrap();
        assert_eq!(runtime.state(owner).unwrap().frame, 2);
        assert_eq!(texture(&scene, owner), "f2");

        // Playing a naturally finished clip rewinds to start_frame.
        runtime.play(&mut scene, owner).unwrap();
        let restarted = runtime.state(owner).unwrap();
        assert_eq!(restarted.frame, 0);
        assert_eq!(restarted.status, VideoPlaybackStatus::Playing);
        assert_eq!(texture(&scene, owner), "f0");

        // A single-frame non-loop clip plays for one frame duration then stops.
        let one = spawn_ui(&mut scene);
        let mut single = player(&["only"], 20.0);
        single.looping = false;
        scene.insert_component(one, single).unwrap();
        runtime.step(&mut scene, 0.0).unwrap();
        assert_eq!(
            runtime.state(one).unwrap().status,
            VideoPlaybackStatus::Playing
        );
        runtime.step(&mut scene, 0.05).unwrap();
        assert_eq!(
            runtime.state(one).unwrap().status,
            VideoPlaybackStatus::Stopped
        );
        assert_eq!(runtime.frame(one), Some(0));
        assert_eq!(texture(&scene, one), "only");
    }

    #[test]
    fn pause_blocks_time_seek_scrubs_and_stop_rewinds_to_start() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut descriptor = player(&["f0", "f1", "f2", "f3"], 2.0);
        descriptor.start_frame = 1;
        scene.insert_component(owner, descriptor).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        assert_eq!(runtime.frame(owner), Some(1));
        assert_eq!(texture(&scene, owner), "f1");

        runtime.step(&mut scene, 0.25).unwrap();
        close(runtime.state(owner).unwrap().elapsed, 0.25);
        assert!(runtime.pause(owner));
        assert_eq!(
            runtime.state(owner).unwrap().status,
            VideoPlaybackStatus::Paused
        );
        runtime.step(&mut scene, 10.0).unwrap();
        let paused = runtime.state(owner).unwrap();
        assert_eq!(paused.frame, 1);
        close(paused.elapsed, 0.25);
        assert_eq!(texture(&scene, owner), "f1");

        runtime.play(&mut scene, owner).unwrap();
        runtime.step(&mut scene, 0.25).unwrap();
        assert_eq!(runtime.frame(owner), Some(2));
        assert_eq!(texture(&scene, owner), "f2");

        // Seek is absolute, zeroes elapsed and preserves the playing status.
        assert!(runtime.seek(&mut scene, owner, 3).unwrap());
        let sought = runtime.state(owner).unwrap();
        assert_eq!(sought.frame, 3);
        assert_eq!(sought.elapsed, 0.0);
        assert_eq!(sought.status, VideoPlaybackStatus::Playing);
        assert_eq!(texture(&scene, owner), "f3");
        assert!(runtime.seek(&mut scene, owner, 4).is_err());
        assert_eq!(runtime.frame(owner), Some(3));

        runtime.pause(owner);
        runtime.seek(&mut scene, owner, 0).unwrap();
        assert_eq!(
            runtime.state(owner).unwrap().status,
            VideoPlaybackStatus::Paused
        );
        runtime.step(&mut scene, 0.5).unwrap();
        assert_eq!(runtime.frame(owner), Some(0));
        assert_eq!(texture(&scene, owner), "f0");

        runtime.play(&mut scene, owner).unwrap();
        runtime.step(&mut scene, 0.5).unwrap();
        assert_eq!(runtime.frame(owner), Some(1));

        assert!(runtime.stop(&mut scene, owner).unwrap());
        let stopped = runtime.state(owner).unwrap();
        assert_eq!(stopped.frame, 1);
        assert_eq!(stopped.elapsed, 0.0);
        assert_eq!(stopped.status, VideoPlaybackStatus::Stopped);
        assert_eq!(texture(&scene, owner), "f1");
        runtime.step(&mut scene, 1.0).unwrap();
        assert_eq!(runtime.frame(owner), Some(1));

        // Play after stop begins from the rewound start frame.
        runtime.play(&mut scene, owner).unwrap();
        assert_eq!(
            runtime.state(owner).unwrap().status,
            VideoPlaybackStatus::Playing
        );
        runtime.step(&mut scene, 0.25).unwrap();
        close(runtime.state(owner).unwrap().elapsed, 0.25);

        // Pausing an unknown owner and seeking/stopping/playing unknown owners
        // are harmless.
        let stranger = scene.spawn(None, Transform::default()).unwrap();
        assert!(!runtime.pause(stranger));
        assert!(!runtime.play(&mut scene, stranger).unwrap());
        assert!(!runtime.stop(&mut scene, stranger).unwrap());
        assert!(!runtime.seek(&mut scene, stranger, 0).unwrap());
        assert!(runtime.state(stranger).is_none());
    }

    #[test]
    fn invalid_dt_is_rejected_before_any_state_changes() {
        let (mut scene, owner, mut runtime) = one_player(&["f0", "f1"], 4.0);
        runtime.step(&mut scene, 0.125).unwrap();
        let before = runtime.state(owner).unwrap();
        for dt in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.001, -1.0] {
            assert!(runtime.step(&mut scene, dt).is_err(), "dt {dt}");
            assert_eq!(runtime.state(owner).unwrap(), before);
        }
        assert_eq!(texture(&scene, owner), "f0");
        // Huge but finite dt stays bounded and terminates.
        runtime.step(&mut scene, f32::MAX).unwrap();
        assert!(runtime.frame(owner).unwrap() < 2);
    }

    #[test]
    fn removed_owners_are_dropped_and_readded_players_restart() {
        let (mut scene, owner, mut runtime) = one_player(&["f0", "f1", "f2"], 10.0);
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(runtime.frame(owner), Some(1));
        assert_eq!(runtime.len(), 1);

        let removed = scene.remove_component::<VideoPlayerElement>(owner).unwrap();
        assert!(removed.is_some());
        runtime.step(&mut scene, 1.0).unwrap();
        assert!(runtime.is_empty());
        assert!(runtime.state(owner).is_none());
        assert_eq!(runtime.frame(owner), None);
        assert_eq!(texture(&scene, owner), "f1");

        // Re-adding discovers it afresh from start_frame.
        scene
            .insert_component(owner, player(&["f0", "f1", "f2"], 10.0))
            .unwrap();
        runtime.step(&mut scene, 0.0).unwrap();
        assert_eq!(runtime.frame(owner), Some(0));
        assert_eq!(texture(&scene, owner), "f0");

        // Despawning the node drops the entry without a stale-owner error.
        let count = scene.remove_subtree(owner).unwrap();
        assert_eq!(count, 1);
        runtime.step(&mut scene, 0.1).unwrap();
        assert!(runtime.is_empty());
    }

    #[test]
    fn capacity_is_bounded_and_overflow_is_rejected() {
        let mut scene = SceneGraph::new(4);
        let first = spawn_ui(&mut scene);
        let second = spawn_ui(&mut scene);
        scene.insert_component(first, player(&["a"], 10.0)).unwrap();
        scene
            .insert_component(second, player(&["b"], 10.0))
            .unwrap();

        let mut runtime = SceneVideoRuntime::new(1);
        assert_eq!(runtime.capacity(), 1);
        assert_eq!(
            runtime.step(&mut scene, 0.0).unwrap_err().to_string(),
            "scene video player capacity"
        );
        assert!(runtime.is_empty());
        assert_eq!(SceneVideoRuntime::new(999).capacity(), MAX_VIDEO_PLAYERS);
        assert_eq!(SceneVideoRuntime::default().capacity(), MAX_VIDEO_PLAYERS);
        assert_eq!(SceneVideoRuntime::new(0).capacity(), 0);

        let mut runtime = SceneVideoRuntime::new(2);
        runtime.step(&mut scene, 0.0).unwrap();
        assert_eq!(runtime.len(), 2);
        assert_eq!(runtime.owners().count(), 2);
        assert_eq!(runtime.states().count(), 2);

        let mut empty = SceneVideoRuntime::new(0);
        empty.step(&mut scene, 0.0).unwrap_err();
        let mut blank = SceneGraph::new(1);
        empty.step(&mut blank, 0.0).unwrap();
        assert_eq!(empty.len(), 0);
    }

    #[test]
    fn disabled_and_inactive_owners_freeze_and_resume_without_losing_time() {
        let mut scene = SceneGraph::new(4);
        let parent = scene.spawn(None, Transform::default()).unwrap();
        let mut parent_element = ui_element(false);
        parent_element.action = Some("parent".into());
        scene.insert_component(parent, parent_element).unwrap();
        let owner = scene.spawn(Some(parent), Transform::default()).unwrap();
        scene.insert_component(owner, ui_element(true)).unwrap();
        scene.insert_component(owner, ui_image()).unwrap();
        scene
            .insert_component(owner, player(&["f0", "f1", "f2"], 10.0))
            .unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();

        // A disabled UI ancestor freezes the clock.
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(runtime.frame(owner), Some(0));
        assert_eq!(
            runtime.state(owner).unwrap().status,
            VideoPlaybackStatus::Playing
        );
        scene
            .component_mut::<UiElement>(parent)
            .unwrap()
            .unwrap()
            .enabled = true;
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(runtime.frame(owner), Some(1));

        // The owner's own enabled flag also freezes the clock.
        scene
            .component_mut::<UiElement>(owner)
            .unwrap()
            .unwrap()
            .enabled = false;
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(runtime.frame(owner), Some(1));
        scene
            .component_mut::<UiElement>(owner)
            .unwrap()
            .unwrap()
            .enabled = true;

        // Inactive scene hierarchy freezes the clock; reactivating resumes.
        scene.set_active(parent, false).unwrap();
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(runtime.frame(owner), Some(1));
        assert_eq!(
            runtime.state(owner).unwrap().status,
            VideoPlaybackStatus::Playing
        );
        scene.set_active(parent, true).unwrap();
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(runtime.frame(owner), Some(2));
    }

    #[test]
    fn edited_settings_resync_and_clamp_instead_of_mutating_the_descriptor() {
        let (mut scene, owner, mut runtime) = one_player(&["f0", "f1", "f2"], 4.0);
        runtime.step(&mut scene, 0.125).unwrap();
        close(runtime.state(owner).unwrap().elapsed, 0.125);
        assert_eq!(runtime.frame(owner), Some(0));

        // Rate change keeps half of the current frame's progress.
        let mut descriptor = scene
            .component::<VideoPlayerElement>(owner)
            .unwrap()
            .unwrap()
            .clone();
        descriptor.frames_per_second = 8.0;
        scene.insert_component(owner, descriptor.clone()).unwrap();
        runtime.step(&mut scene, 0.0).unwrap();
        close(runtime.state(owner).unwrap().elapsed, 0.0625);
        assert_eq!(runtime.frame(owner), Some(0));
        runtime.step(&mut scene, 0.0625).unwrap();
        assert_eq!(runtime.frame(owner), Some(1));
        assert_eq!(
            scene.component::<VideoPlayerElement>(owner).unwrap(),
            Some(&descriptor)
        );

        // A same-length edit of the frame keys takes effect on the next write.
        descriptor.frames[1] = "ui/replaced".into();
        scene.insert_component(owner, descriptor.clone()).unwrap();
        runtime.step(&mut scene, 0.0).unwrap();
        assert_eq!(texture(&scene, owner), "ui/replaced");

        // Shrinking the frame list clamps a now-invalid frame to the new end.
        runtime.step(&mut scene, 0.125).unwrap();
        assert_eq!(runtime.frame(owner), Some(2));
        descriptor.frames.truncate(1);
        descriptor.frames[0] = "ui/only".into();
        scene.insert_component(owner, descriptor.clone()).unwrap();
        runtime.step(&mut scene, 0.0).unwrap();
        assert_eq!(runtime.frame(owner), Some(0));
        assert_eq!(runtime.state(owner).unwrap().elapsed, 0.0);
        assert_eq!(texture(&scene, owner), "ui/only");
        assert_eq!(
            scene.component::<VideoPlayerElement>(owner).unwrap(),
            Some(&descriptor)
        );

        // start_frame edits rewind to the new anchor.
        let mut grown = player(&["g0", "g1", "g2"], 4.0);
        grown.start_frame = 1;
        scene.insert_component(owner, grown).unwrap();
        runtime.step(&mut scene, 0.0).unwrap();
        assert_eq!(runtime.frame(owner), Some(1));
        assert_eq!(runtime.state(owner).unwrap().elapsed, 0.0);
        assert_eq!(texture(&scene, owner), "g1");

        // An invalid edited descriptor is rejected, not silently clamped.
        scene
            .component_mut::<VideoPlayerElement>(owner)
            .unwrap()
            .unwrap()
            .start_frame = 9;
        assert!(runtime.step(&mut scene, 0.1).is_err());
    }

    #[test]
    fn loop_and_autoplay_edits_are_read_live() {
        let (mut scene, owner, mut runtime) = one_player(&["f0", "f1"], 10.0);
        assert_eq!(
            runtime.state(owner).unwrap().status,
            VideoPlaybackStatus::Playing
        );
        // Turning loop off mid-play makes the next end stop on the last frame.
        scene
            .component_mut::<VideoPlayerElement>(owner)
            .unwrap()
            .unwrap()
            .looping = false;
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(runtime.frame(owner), Some(1));
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(
            runtime.state(owner).unwrap().status,
            VideoPlaybackStatus::Stopped
        );

        // Flipping autoplay on never restarts an already discovered player.
        runtime.stop(&mut scene, owner).unwrap();
        scene
            .component_mut::<VideoPlayerElement>(owner)
            .unwrap()
            .unwrap()
            .autoplay = true;
        runtime.step(&mut scene, 0.5).unwrap();
        assert_eq!(
            runtime.state(owner).unwrap().status,
            VideoPlaybackStatus::Stopped
        );
    }

    struct Trace(Vec<(usize, u64, VideoPlaybackStatus, String)>);

    fn trace(frames: &[&str], fps: f32) -> Trace {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        scene.insert_component(owner, player(frames, fps)).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        let mut out = Vec::new();
        for index in 0..25 {
            let dt = [0.0_f32, 0.016, 0.033, 0.071, 0.004][index % 5];
            runtime.step(&mut scene, dt).unwrap();
            let state = runtime.state(owner).unwrap();
            out.push((
                state.frame,
                state.elapsed.to_bits(),
                state.status,
                texture(&scene, owner),
            ));
        }
        Trace(out)
    }

    #[test]
    fn repeated_runs_are_bit_deterministic() {
        let frames = ["a", "b", "c", "d", "e"];
        let first = trace(&frames, 24.0);
        let second = trace(&frames, 24.0);
        assert_eq!(first.0, second.0);
        assert!(first.0.iter().any(|entry| entry.0 > 0));
        let looping = trace(&frames, 7.0);
        assert_eq!(looping.0, trace(&frames, 7.0).0);
    }

    #[test]
    fn checkpoint_roundtrips_restores_playback_and_writes_the_saved_texture() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut descriptor = player(&["f0", "f1", "f2", "f3"], 4.0);
        descriptor.start_frame = 1;
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        runtime.step(&mut scene, 0.375).unwrap();
        assert_eq!(runtime.frame(owner), Some(2));
        let before = runtime.state(owner).unwrap();

        let saved = runtime
            .checkpoint(
                |node| (node == owner).then(|| ObjectId("video-owner".into())),
                4096,
            )
            .unwrap();
        let json = saved.to_json(4096).unwrap();
        assert!(json.contains("\"status\":\"playing\""));
        let decoded = SceneVideoRuntimeCheckpoint::from_json(&json, 4096).unwrap();
        assert_eq!(decoded, saved);
        assert!(!decoded.is_empty());

        // A fresh scene owner with a stale texture receives the saved frame.
        let mut restored_scene = SceneGraph::new(4);
        let restored_owner = spawn_ui(&mut restored_scene);
        restored_scene
            .insert_component(restored_owner, descriptor)
            .unwrap();
        let mut restored = SceneVideoRuntime::new(4);
        restored
            .restore(&mut restored_scene, &decoded, |id| {
                (id.0 == "video-owner").then_some(restored_owner)
            })
            .unwrap();
        assert_eq!(
            restored.state(restored_owner).unwrap(),
            VideoPlayerState {
                owner: restored_owner,
                ..before
            }
        );
        assert_eq!(texture(&restored_scene, restored_owner), "f2");

        // Both sides continue identically after the restore.
        for dt in [0.05, 0.2, 0.3, 0.04] {
            runtime.step(&mut scene, dt).unwrap();
            restored.step(&mut restored_scene, dt).unwrap();
            let a = runtime.state(owner).unwrap();
            let b = restored.state(restored_owner).unwrap();
            assert_eq!(a.frame, b.frame);
            assert_eq!(a.elapsed.to_bits(), b.elapsed.to_bits());
            assert_eq!(a.status, b.status);
            assert_eq!(
                texture(&scene, owner),
                texture(&restored_scene, restored_owner)
            );
        }

        // Checkpoint byte budgets and unidentified owners fail.
        assert!(saved.to_json(4).is_err());
        assert!(SceneVideoRuntimeCheckpoint::from_json(&json, 4).is_err());
        assert!(runtime.checkpoint(|_| None, 4096).is_err());
    }

    #[test]
    fn checkpoint_accepts_legacy_json_and_rejects_corruption_and_ranges() {
        // Legacy host JSON without a video field: `{}` and a version-only
        // object both decode to an empty, valid checkpoint.
        for legacy in ["{}", "{\"version\":1}", "{\"version\":1,\"entries\":[]}"] {
            let saved = SceneVideoRuntimeCheckpoint::from_json(legacy, 4096).unwrap();
            assert!(saved.is_empty());
            assert_eq!(saved, SceneVideoRuntimeCheckpoint::default());
        }
        // A host struct may add this as an optional field with serde defaults.
        #[derive(Default, Serialize, Deserialize)]
        struct HostCheckpoint {
            version: u32,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            video: Option<SceneVideoRuntimeCheckpoint>,
        }
        let legacy_host: HostCheckpoint = serde_json::from_str(r#"{"version":1}"#).unwrap();
        assert!(legacy_host.video.is_none());
        let with_video: HostCheckpoint =
            serde_json::from_str(r#"{"version":1,"video":{"entries":[]}}"#).unwrap();
        assert!(with_video.video.unwrap().is_empty());
        let encoded = serde_json::to_string(&HostCheckpoint::default()).unwrap();
        assert!(!encoded.contains("video"));

        assert!(SceneVideoRuntimeCheckpoint::from_json("{\"version\":2}", 4096).is_err());
        assert!(
            SceneVideoRuntimeCheckpoint::from_json("{\"version\":1,\"extra\":true}", 4096).is_err()
        );
        assert!(SceneVideoRuntimeCheckpoint::from_json("not json", 4096).is_err());

        // Build a valid checkpoint then corrupt one field at a time.
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        scene
            .insert_component(owner, player(&["f0", "f1"], 10.0))
            .unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        runtime.step(&mut scene, 0.21).unwrap();
        let saved = runtime
            .checkpoint(|_| Some(ObjectId("owner".into())), 4096)
            .unwrap();
        let value = serde_json::to_value(&saved).unwrap();
        for (pointer, replacement) in [
            ("/version", serde_json::json!(2)),
            ("/entries/0/owner", serde_json::json!("")),
            ("/entries/0/frame", serde_json::json!(2)),
            ("/entries/0/start_frame", serde_json::json!(2)),
            ("/entries/0/frames_len", serde_json::json!(0)),
            (
                "/entries/0/frames_len",
                serde_json::json!(MAX_VIDEO_FRAMES + 1),
            ),
            ("/entries/0/fps_bits", serde_json::json!(0u32)),
            ("/entries/0/fps_bits", serde_json::json!(f32::NAN.to_bits())),
            (
                "/entries/0/elapsed_bits",
                serde_json::json!(f64::NAN.to_bits()),
            ),
            (
                "/entries/0/elapsed_bits",
                serde_json::json!(5.0f64.to_bits()),
            ),
            (
                "/entries/0/elapsed_bits",
                serde_json::json!((-1.0f64).to_bits()),
            ),
            ("/entries/0/status", serde_json::json!("running")),
            ("/entries/0/playback_speed_bits", serde_json::json!(0u32)),
            (
                "/entries/0/playback_speed_bits",
                serde_json::json!(f32::NAN.to_bits()),
            ),
            (
                "/entries/0/playback_speed_bits",
                serde_json::json!((MAX_VIDEO_PLAYBACK_SPEED + 1.0).to_bits()),
            ),
        ] {
            let mut corrupt = value.clone();
            *corrupt.pointer_mut(pointer).unwrap() = replacement;
            assert!(
                SceneVideoRuntimeCheckpoint::from_json(&corrupt.to_string(), 4096).is_err(),
                "corruption at {pointer} accepted"
            );
        }

        // Duplicate owners are rejected at shape validation.
        let mut duplicate = value.clone();
        let entry = duplicate["entries"][0].clone();
        duplicate["entries"].as_array_mut().unwrap().push(entry);
        assert!(SceneVideoRuntimeCheckpoint::from_json(&duplicate.to_string(), 4096).is_err());

        // Restoring an unresolved or foreign owner fails.
        let mut other = SceneGraph::new(4);
        let foreign = spawn_ui(&mut other);
        let mut fresh = SceneVideoRuntime::new(4);
        assert!(fresh.restore(&mut other, &saved, |_| None).is_err());
        assert!(
            fresh
                .restore(&mut other, &saved, |_| Some(foreign))
                .is_err()
        );
        assert!(fresh.is_empty());

        // Restoring into a smaller-capacity runtime is rejected.
        let mut tiny = SceneVideoRuntime::new(0);
        assert!(tiny.restore(&mut scene, &saved, |_| Some(owner)).is_err());
    }

    #[test]
    fn ui_runtime_refresh_validates_video_players_and_sees_frame_updates() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut bad = player(&["f0"], 10.0);
        bad.frames_per_second = 0.0;
        scene.insert_component(owner, bad).unwrap();
        let mut ui = crate::SceneUiRuntime::new(8);
        assert!(ui.refresh(&scene, [100.0, 100.0]).is_err());
        assert!(ui.snapshot().is_none());

        scene
            .insert_component(owner, player(&["f0", "f1"], 10.0))
            .unwrap();
        ui.refresh(&scene, [100.0, 100.0]).unwrap();
        let image_texture = |ui: &crate::SceneUiRuntime| {
            ui.snapshot().unwrap().elements[0]
                .image
                .as_ref()
                .unwrap()
                .texture
                .clone()
        };
        assert_eq!(image_texture(&ui), "ui/base");
        let mut video = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        let state = video.state(owner).unwrap();
        assert_eq!(state.frame, 0);
        assert_eq!(state.status, VideoPlaybackStatus::Playing);
        ui.refresh(&scene, [100.0, 100.0]).unwrap();
        assert_eq!(image_texture(&ui), "f0");
        video.step(&mut scene, 0.1).unwrap();
        ui.refresh(&scene, [100.0, 100.0]).unwrap();
        assert_eq!(image_texture(&ui), "f1");
    }

    #[test]
    fn checkpoint_restore_reconciles_changed_descriptor_settings() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        scene
            .insert_component(owner, player(&["f0", "f1", "f2"], 4.0))
            .unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        runtime.step(&mut scene, 0.375).unwrap();
        assert_eq!(runtime.frame(owner), Some(1));
        let saved = runtime
            .checkpoint(|_| Some(ObjectId("owner".into())), 4096)
            .unwrap();

        // The clip shrank and the rate doubled since the checkpoint was saved:
        // restore clamps into range and converts elapsed by saved/current fps.
        let mut edited = player(&["n0", "n1"], 8.0);
        edited.start_frame = 0;
        scene.insert_component(owner, edited).unwrap();
        let mut restored = SceneVideoRuntime::new(4);
        restored
            .restore(&mut scene, &saved, |_| Some(owner))
            .unwrap();
        let state = restored.state(owner).unwrap();
        assert_eq!(state.frame, 1);
        assert!(state.elapsed < 1.0 / 8.0);
        assert_eq!(texture(&scene, owner), "n1");
        restored.step(&mut scene, 0.1).unwrap();
        assert!(restored.frame(owner).unwrap() < 2);
    }

    #[test]
    fn playback_speed_scales_step_time_and_loops_deterministically() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut descriptor = player(&["f0", "f1", "f2"], 4.0);
        descriptor.playback_speed = 2.0;
        scene.insert_component(owner, descriptor).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        let state = runtime.state(owner).unwrap();
        assert_eq!(state.playback_speed, 2.0);
        assert_eq!(state.time, 0.0);
        close(runtime.duration_seconds(owner).unwrap(), 0.75);
        assert_eq!(runtime.frame_count(owner), Some(3));

        // 0.125 s wall time at x2 is 0.25 clip seconds: one 4 fps frame.
        runtime.step(&mut scene, 0.125).unwrap();
        let state = runtime.state(owner).unwrap();
        assert_eq!(state.frame, 1);
        close(state.time, 0.25);
        close(state.elapsed, 0.0);
        assert_eq!(texture(&scene, owner), "f1");

        // Half a frame of wall time is a quarter frame of clip time.
        runtime.step(&mut scene, 0.0625).unwrap();
        let state = runtime.state(owner).unwrap();
        assert_eq!(state.frame, 1);
        close(state.elapsed, 0.125);
        close(state.time, 0.375);
        close(runtime.time(owner).unwrap(), 0.375);

        // Two more scaled frames loop to frame zero with the remainder intact.
        runtime.step(&mut scene, 0.25).unwrap();
        let state = runtime.state(owner).unwrap();
        assert_eq!(state.frame, 0);
        close(state.time, 0.125);
        assert_eq!(texture(&scene, owner), "f0");
        assert_eq!(state.status, VideoPlaybackStatus::Playing);

        // A non-looping clip running at x2 still stops on its last frame.
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut descriptor = player(&["g0", "g1", "g2"], 4.0);
        descriptor.playback_speed = 2.0;
        descriptor.looping = false;
        scene.insert_component(owner, descriptor).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        runtime.step(&mut scene, 0.5).unwrap();
        let ended = runtime.state(owner).unwrap();
        assert_eq!(ended.frame, 2);
        assert_eq!(ended.status, VideoPlaybackStatus::Stopped);
        assert_eq!(ended.elapsed, 0.0);
        close(ended.time, 0.5);
        runtime.step(&mut scene, 1.0).unwrap();
        assert_eq!(runtime.state(owner).unwrap(), ended);
    }

    #[test]
    fn speed_edits_and_runtime_setter_preserve_phase() {
        let (mut scene, owner, mut runtime) = one_player(&["f0", "f1", "f2", "f3"], 4.0);
        runtime.step(&mut scene, 0.375).unwrap();
        let before = runtime.state(owner).unwrap();
        assert_eq!(before.frame, 1);
        close(before.elapsed, 0.125);
        close(before.time, 0.375);

        // A live descriptor speed edit keeps frame, elapsed and time intact.
        scene
            .component_mut::<VideoPlayerElement>(owner)
            .unwrap()
            .unwrap()
            .playback_speed = 2.0;
        runtime.step(&mut scene, 0.0).unwrap();
        let edited = runtime.state(owner).unwrap();
        assert_eq!(edited.playback_speed, 2.0);
        assert_eq!(edited.frame, before.frame);
        assert_eq!(edited.elapsed.to_bits(), before.elapsed.to_bits());
        assert_eq!(edited.time.to_bits(), before.time.to_bits());
        runtime.step(&mut scene, 0.0625).unwrap();
        assert_eq!(runtime.frame(owner), Some(2));
        assert_eq!(runtime.state(owner).unwrap().elapsed, 0.0);

        // The explicit runtime setter writes the authored field and preserves phase.
        let before = runtime.state(owner).unwrap();
        assert!(runtime.set_playback_speed(&mut scene, owner, 0.5).unwrap());
        let after = runtime.state(owner).unwrap();
        assert_eq!(after.playback_speed, 0.5);
        assert_eq!(after.frame, before.frame);
        assert_eq!(after.elapsed.to_bits(), before.elapsed.to_bits());
        assert_eq!(after.time.to_bits(), before.time.to_bits());
        assert_eq!(after.status, before.status);
        assert_eq!(
            scene
                .component::<VideoPlayerElement>(owner)
                .unwrap()
                .unwrap()
                .playback_speed,
            0.5
        );
        runtime.step(&mut scene, 0.5).unwrap();
        assert_eq!(runtime.frame(owner), Some(3));

        let held = runtime.state(owner).unwrap();
        for speed in [0.0, 0.049, 16.1, f32::NAN, f32::INFINITY, -2.0] {
            assert!(
                runtime
                    .set_playback_speed(&mut scene, owner, speed)
                    .is_err(),
                "speed {speed} accepted"
            );
            assert_eq!(runtime.state(owner).unwrap(), held);
            assert_eq!(
                scene
                    .component::<VideoPlayerElement>(owner)
                    .unwrap()
                    .unwrap()
                    .playback_speed,
                0.5
            );
        }
        let stranger = scene.spawn(None, Transform::default()).unwrap();
        assert!(
            !runtime
                .set_playback_speed(&mut scene, stranger, 2.0)
                .unwrap()
        );
        assert_eq!(runtime.state(stranger), None);

        // Editing the descriptor to an invalid speed is rejected, not clamped.
        scene
            .component_mut::<VideoPlayerElement>(owner)
            .unwrap()
            .unwrap()
            .playback_speed = 0.0;
        assert!(runtime.step(&mut scene, 0.0).is_err());
        assert_eq!(runtime.state(owner).unwrap(), held);
    }

    #[test]
    fn time_queries_and_seek_time_validate_and_clamp() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut descriptor = player(&["f0", "f1", "f2", "f3"], 4.0);
        descriptor.autoplay = false;
        assert_eq!(descriptor.frame_count(), 4);
        close(descriptor.duration_seconds(), 1.0);
        scene.insert_component(owner, descriptor).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        assert_eq!(runtime.time(owner), Some(0.0));
        close(runtime.duration_seconds(owner).unwrap(), 1.0);
        assert_eq!(runtime.frame_count(owner), Some(4));

        runtime.play(&mut scene, owner).unwrap();
        runtime.step(&mut scene, 0.125).unwrap();
        close(runtime.time(owner).unwrap(), 0.125);
        close(runtime.state(owner).unwrap().time, 0.125);

        // Fractional clip time selects the containing frame and elapsed phase.
        assert!(runtime.seek_time(&mut scene, owner, 0.375).unwrap());
        let sought = runtime.state(owner).unwrap();
        assert_eq!(sought.frame, 1);
        close(sought.elapsed, 0.125);
        close(sought.time, 0.375);
        assert_eq!(sought.status, VideoPlaybackStatus::Playing);
        assert_eq!(texture(&scene, owner), "f1");
        assert!(runtime.seek_time(&mut scene, owner, 0.5).unwrap());
        assert_eq!(runtime.frame(owner), Some(2));
        assert_eq!(runtime.state(owner).unwrap().elapsed, 0.0);

        // Times beyond the clip clamp to the end of the last frame.
        assert!(runtime.seek_time(&mut scene, owner, 99.0).unwrap());
        let clamped = runtime.state(owner).unwrap();
        assert_eq!(clamped.frame, 3);
        assert!(clamped.elapsed < 0.25);
        assert!(clamped.time < 1.0);
        assert!(clamped.time > 0.999);
        assert_eq!(texture(&scene, owner), "f3");
        assert!(runtime.seek_time(&mut scene, owner, 1.0).unwrap());
        close(runtime.time(owner).unwrap(), 1.0);
        assert!(runtime.time(owner).unwrap() < 1.0);

        // A looping player wraps on the next positive step from the clamped end.
        runtime.step(&mut scene, 0.25).unwrap();
        assert_eq!(runtime.frame(owner), Some(0));

        let before = runtime.state(owner).unwrap();
        for time in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.001] {
            assert!(
                runtime.seek_time(&mut scene, owner, time).is_err(),
                "time {time} accepted"
            );
            assert_eq!(runtime.state(owner).unwrap(), before);
        }

        // Seeking keeps the paused status, and duration ignores speed.
        assert!(runtime.seek_time(&mut scene, owner, 0.0).unwrap());
        runtime.pause(owner);
        assert!(runtime.seek_time(&mut scene, owner, 0.75).unwrap());
        let paused = runtime.state(owner).unwrap();
        assert_eq!(paused.frame, 3);
        assert_eq!(paused.status, VideoPlaybackStatus::Paused);
        close(paused.time, 0.75);
        runtime.step(&mut scene, 1.0).unwrap();
        assert_eq!(runtime.state(owner).unwrap(), paused);
        runtime.set_playback_speed(&mut scene, owner, 2.0).unwrap();
        close(runtime.duration_seconds(owner).unwrap(), 1.0);
        assert_eq!(runtime.frame_count(owner), Some(4));

        let stranger = scene.spawn(None, Transform::default()).unwrap();
        assert!(!runtime.seek_time(&mut scene, stranger, 0.5).unwrap());
        assert_eq!(runtime.time(stranger), None);
        assert_eq!(runtime.duration_seconds(stranger), None);
        assert_eq!(runtime.frame_count(stranger), None);
    }

    #[test]
    fn video_checkpoint_carries_speed_and_defaults_legacy_entries_to_one() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut descriptor = player(&["f0", "f1", "f2", "f3"], 4.0);
        descriptor.playback_speed = 2.0;
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        runtime.step(&mut scene, 0.3).unwrap();
        let before = runtime.state(owner).unwrap();
        assert_eq!(before.playback_speed, 2.0);

        let saved = runtime
            .checkpoint(|_| Some(ObjectId("owner".into())), 4096)
            .unwrap();
        let value = serde_json::to_value(&saved).unwrap();
        assert_eq!(
            value["entries"][0]["playback_speed_bits"].as_u64(),
            Some(u64::from(2.0_f32.to_bits()))
        );
        saved.validate().unwrap();

        // The same descriptor restores the exact state and continues identically.
        let mut restored_scene = SceneGraph::new(4);
        let restored_owner = spawn_ui(&mut restored_scene);
        restored_scene
            .insert_component(restored_owner, descriptor.clone())
            .unwrap();
        let mut restored = SceneVideoRuntime::new(4);
        restored
            .restore(&mut restored_scene, &saved, |_| Some(restored_owner))
            .unwrap();
        let restored_before = restored.state(restored_owner).unwrap();
        assert_eq!(restored_before.frame, before.frame);
        assert_eq!(restored_before.elapsed.to_bits(), before.elapsed.to_bits());
        assert_eq!(restored_before.time.to_bits(), before.time.to_bits());
        assert_eq!(restored_before.playback_speed, 2.0);
        for dt in [0.04, 0.13, 0.31] {
            runtime.step(&mut scene, dt).unwrap();
            restored.step(&mut restored_scene, dt).unwrap();
            let a = runtime.state(owner).unwrap();
            let b = restored.state(restored_owner).unwrap();
            assert_eq!(a.frame, b.frame);
            assert_eq!(a.elapsed.to_bits(), b.elapsed.to_bits());
            assert_eq!(a.time.to_bits(), b.time.to_bits());
            assert_eq!(a.playback_speed, b.playback_speed);
            assert_eq!(
                texture(&scene, owner),
                texture(&restored_scene, restored_owner)
            );
        }

        // Legacy entries without playback_speed_bits decode as speed 1.0 and
        // keep the saved phase against a current descriptor also at speed 1.0.
        let mut legacy_value = value.clone();
        legacy_value["entries"][0]
            .as_object_mut()
            .unwrap()
            .remove("playback_speed_bits")
            .unwrap();
        let legacy =
            SceneVideoRuntimeCheckpoint::from_json(&legacy_value.to_string(), 4096).unwrap();
        let mut legacy_scene = SceneGraph::new(4);
        let legacy_owner = spawn_ui(&mut legacy_scene);
        legacy_scene
            .insert_component(legacy_owner, player(&["n0", "n1", "n2", "n3"], 4.0))
            .unwrap();
        let mut legacy_runtime = SceneVideoRuntime::new(4);
        legacy_runtime
            .restore(&mut legacy_scene, &legacy, |_| Some(legacy_owner))
            .unwrap();
        let legacy_state = legacy_runtime.state(legacy_owner).unwrap();
        assert_eq!(legacy_state.playback_speed, 1.0);
        assert_eq!(legacy_state.frame, before.frame);
        assert_eq!(legacy_state.elapsed.to_bits(), before.elapsed.to_bits());

        // A changed descriptor speed reconciles without moving the saved phase.
        let mut changed_scene = SceneGraph::new(4);
        let changed_owner = spawn_ui(&mut changed_scene);
        let mut changed = descriptor;
        changed.playback_speed = 4.0;
        changed_scene
            .insert_component(changed_owner, changed)
            .unwrap();
        let mut changed_runtime = SceneVideoRuntime::new(4);
        changed_runtime
            .restore(&mut changed_scene, &saved, |_| Some(changed_owner))
            .unwrap();
        let state = changed_runtime.state(changed_owner).unwrap();
        assert_eq!(state.playback_speed, 4.0);
        assert_eq!(state.frame, before.frame);
        assert_eq!(state.elapsed.to_bits(), before.elapsed.to_bits());
        assert_eq!(state.time.to_bits(), before.time.to_bits());
    }

    #[test]
    fn manual_api_events_cover_play_pause_stop_and_seek() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut descriptor = player(&["f0", "f1", "f2"], 10.0);
        descriptor.autoplay = false;
        scene.insert_component(owner, descriptor).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        let stranger = scene.spawn(None, Transform::default()).unwrap();

        // Discovery is initial state: no events, and the getters reflect it.
        assert!(runtime.events().is_empty());
        assert_eq!(runtime.event(), None);
        assert_eq!(runtime.status(owner), Some(VideoPlaybackStatus::Stopped));
        assert_eq!(runtime.elapsed(owner), Some(0.0));
        assert_eq!(runtime.playback_speed(owner), Some(1.0));
        assert!(!runtime.is_playing(owner));
        assert!(!runtime.is_paused(owner));
        assert_eq!(runtime.status(stranger), None);
        assert!(!runtime.is_playing(stranger));
        assert!(!runtime.is_paused(stranger));

        // Stopping a player already stopped at start_frame is a silent no-op.
        assert!(runtime.stop(&mut scene, owner).unwrap());
        assert!(runtime.events().is_empty());

        // Played, with the post-call frame/time.
        assert!(runtime.play(&mut scene, owner).unwrap());
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::Played]);
        let played = *runtime.event().unwrap();
        assert_eq!((played.owner, played.frame), (owner, 0));
        assert_eq!(played.time, 0.0);
        assert!(runtime.is_playing(owner));
        assert!(!runtime.is_paused(owner));
        // Repeating play while playing records nothing.
        assert!(runtime.play(&mut scene, owner).unwrap());
        assert_eq!(runtime.events().len(), 1);

        // FrameReady, then Paused.
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(
            kinds(runtime.events()),
            vec![VideoEventKind::Played, VideoEventKind::FrameReady]
        );
        runtime.pause(owner);
        let paused = *runtime.event().unwrap();
        assert_eq!(paused.kind, VideoEventKind::Paused);
        assert_eq!(paused.frame, 1);
        close(paused.time, 0.1);
        assert_eq!(runtime.status(owner), Some(VideoPlaybackStatus::Paused));
        assert!(runtime.is_paused(owner));
        assert!(!runtime.is_playing(owner));
        // Pausing again and stepping while paused record nothing.
        assert!(runtime.pause(owner));
        runtime.step(&mut scene, 0.5).unwrap();
        assert_eq!(runtime.events().len(), 3);
        assert_eq!(runtime.frame(owner), Some(1));

        // Played again on resume, then Seeked from both seek APIs.
        assert!(runtime.play(&mut scene, owner).unwrap());
        assert_eq!(runtime.event().unwrap().kind, VideoEventKind::Played);
        assert_eq!(runtime.event().unwrap().frame, 1);
        assert!(runtime.seek(&mut scene, owner, 2).unwrap());
        let sought_frame = *runtime.event().unwrap();
        assert_eq!(sought_frame.kind, VideoEventKind::Seeked);
        assert_eq!(sought_frame.frame, 2);
        close(sought_frame.time, 0.2);
        assert!(runtime.seek_time(&mut scene, owner, 0.25).unwrap());
        let sought_time = *runtime.event().unwrap();
        assert_eq!(sought_time.kind, VideoEventKind::Seeked);
        assert_eq!(sought_time.frame, 2);
        close(sought_time.time, 0.25);
        close(runtime.elapsed(owner).unwrap(), 0.05);

        // Stopped, with the rewind reflected in frame and time.
        assert!(runtime.stop(&mut scene, owner).unwrap());
        let stopped = *runtime.event().unwrap();
        assert_eq!(stopped.kind, VideoEventKind::Stopped);
        assert_eq!((stopped.frame, stopped.time), (0, 0.0));
        assert_eq!(runtime.status(owner), Some(VideoPlaybackStatus::Stopped));
        assert!(!runtime.is_playing(owner));
        assert!(!runtime.is_paused(owner));
    }

    #[test]
    fn noop_and_rejected_calls_leave_the_event_log_unchanged() {
        // 8 fps gives an exact 0.125 s frame duration in f32 and f64.
        let (mut scene, owner, mut runtime) = one_player(&["f0", "f1", "f2"], 8.0);
        runtime.step(&mut scene, 0.125).unwrap(); // frame 1, FrameReady
        runtime.clear_events();
        assert!(runtime.play(&mut scene, owner).unwrap()); // already playing
        assert!(runtime.seek(&mut scene, owner, 1).unwrap()); // same frame, elapsed 0
        assert!(runtime.seek_time(&mut scene, owner, 0.125).unwrap()); // same phase
        runtime.step(&mut scene, 0.0).unwrap();
        assert!(runtime.events().is_empty());

        runtime.pause(owner);
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::Paused]);
        assert!(runtime.pause(owner));
        runtime.step(&mut scene, 5.0).unwrap(); // paused: no event
        assert_eq!(runtime.events().len(), 1);

        let snapshot = runtime.events().to_vec();
        let stranger = scene.spawn(None, Transform::default()).unwrap();
        assert!(!runtime.pause(stranger));
        assert!(!runtime.play(&mut scene, stranger).unwrap());
        assert!(!runtime.stop(&mut scene, stranger).unwrap());
        assert!(!runtime.seek(&mut scene, stranger, 0).unwrap());
        assert!(!runtime.seek_time(&mut scene, stranger, 0.0).unwrap());
        assert!(
            !runtime
                .set_playback_speed(&mut scene, stranger, 2.0)
                .unwrap()
        );
        assert!(runtime.seek(&mut scene, owner, 3).is_err());
        assert!(runtime.seek_time(&mut scene, owner, f64::NAN).is_err());
        assert!(runtime.step(&mut scene, -0.1).is_err());
        assert!(runtime.step(&mut scene, f32::INFINITY).is_err());
        assert!(runtime.set_playback_speed(&mut scene, owner, 0.0).is_err());
        assert_eq!(runtime.events(), snapshot.as_slice());
    }

    #[test]
    fn step_records_frame_ready_before_looped_and_only_on_frame_change() {
        let (mut scene, owner, mut runtime) = one_player(&["f0", "f1", "f2"], 10.0);
        assert!(runtime.events().is_empty());

        runtime.step(&mut scene, 0.1).unwrap(); // 0 -> 1
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::FrameReady]);
        let ready = runtime.events()[0];
        assert_eq!((ready.owner, ready.frame), (owner, 1));
        close(ready.time, 0.1);

        runtime.clear_events();
        runtime.step(&mut scene, 0.0).unwrap(); // no change: no event
        assert!(runtime.events().is_empty());

        runtime.step(&mut scene, 0.2).unwrap(); // 1 -> 0 wraps
        assert_eq!(
            kinds(runtime.events()),
            vec![VideoEventKind::FrameReady, VideoEventKind::Looped]
        );
        assert_eq!(runtime.events()[0].frame, 0);
        assert_eq!(runtime.events()[1].frame, 0);
        close(runtime.events()[0].time, 0.0);
        close(runtime.events()[1].time, 0.0);

        // A whole cycle that lands on the same frame records only Looped.
        runtime.clear_events();
        runtime.step(&mut scene, 0.3).unwrap();
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::Looped]);
        close(runtime.event().unwrap().time, 0.0);

        // A multi-cycle step records one FrameReady (final frame) then one Looped.
        runtime.clear_events();
        runtime.step(&mut scene, 1.0).unwrap(); // 10 frames across 3-frame loop: 0 -> 1
        assert_eq!(runtime.frame(owner), Some(1));
        assert_eq!(
            kinds(runtime.events()),
            vec![VideoEventKind::FrameReady, VideoEventKind::Looped]
        );
        assert_eq!(runtime.events()[0].frame, 1);
        assert_eq!(runtime.events()[1].frame, 1);
        close(runtime.events()[0].time, 0.1);
        close(runtime.events()[1].time, 0.1);

        // A one-frame loop wraps without changing the displayed frame.
        let (mut scene, _owner, mut runtime) = one_player(&["only"], 10.0);
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::Looped]);
    }

    #[test]
    fn non_loop_step_records_frame_ready_before_completed() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut descriptor = player(&["f0", "f1", "f2"], 10.0);
        descriptor.looping = false;
        scene.insert_component(owner, descriptor).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();

        runtime.step(&mut scene, 0.2).unwrap(); // 0 -> 2
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::FrameReady]);
        runtime.clear_events();
        runtime.step(&mut scene, 0.05).unwrap(); // holds the last frame: no event
        assert!(runtime.events().is_empty());
        runtime.step(&mut scene, 0.05).unwrap(); // completes on the same last frame
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::Completed]);
        let done = runtime.events()[0];
        assert_eq!((done.owner, done.frame), (owner, 2));
        close(done.time, 0.2);
        assert_eq!(runtime.status(owner), Some(VideoPlaybackStatus::Stopped));
        runtime.clear_events();
        runtime.step(&mut scene, 1.0).unwrap(); // stopped: silent
        assert!(runtime.events().is_empty());

        // Playing a naturally finished clip rewinds and records Played at
        // start_frame; a step jumping from frame 0 to the end records
        // FrameReady then Completed.
        runtime.play(&mut scene, owner).unwrap();
        let restarted = *runtime.event().unwrap();
        assert_eq!(restarted.kind, VideoEventKind::Played);
        assert_eq!((restarted.frame, restarted.time), (0, 0.0));
        runtime.clear_events();
        runtime.step(&mut scene, 1.0).unwrap();
        assert_eq!(
            kinds(runtime.events()),
            vec![VideoEventKind::FrameReady, VideoEventKind::Completed]
        );
        assert_eq!(runtime.events()[0].frame, 2);
        assert_eq!(runtime.events()[1].frame, 2);
        close(runtime.events()[1].time, 0.2);

        // A single-frame non-loop clip completes without changing the frame.
        let mut scene = SceneGraph::new(2);
        let owner = spawn_ui(&mut scene);
        let mut single = player(&["only"], 10.0);
        single.looping = false;
        scene.insert_component(owner, single).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 2).unwrap();
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::Completed]);
        assert_eq!(runtime.event().unwrap().frame, 0);
    }

    #[test]
    fn step_events_keep_owner_order_and_follow_manual_api_events() {
        let mut scene = SceneGraph::new(4);
        let first = spawn_ui(&mut scene);
        let second = spawn_ui(&mut scene);
        let mut a = player(&["a0", "a1", "a2"], 10.0);
        a.autoplay = false;
        let mut b = player(&["b0", "b1"], 10.0);
        b.autoplay = false;
        scene.insert_component(first, a).unwrap();
        scene.insert_component(second, b).unwrap();
        assert!(first < second, "NodeId order follows scene slot order");
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        assert!(runtime.events().is_empty());

        runtime.play(&mut scene, second).unwrap();
        runtime.play(&mut scene, first).unwrap();
        assert_eq!(
            kinds(runtime.events()),
            vec![VideoEventKind::Played, VideoEventKind::Played]
        );
        assert_eq!(
            runtime.events().iter().map(|e| e.owner).collect::<Vec<_>>(),
            vec![second, first]
        );
        assert_eq!(runtime.events()[0].frame, 0);
        assert_eq!(runtime.events()[0].time, 0.0);

        // Both advance: owners are visited in NodeId order.
        runtime.clear_events();
        runtime.step(&mut scene, 0.1).unwrap(); // a: 0 -> 1, b: 0 -> 1
        assert_eq!(
            kinds(runtime.events()),
            vec![VideoEventKind::FrameReady, VideoEventKind::FrameReady]
        );
        assert_eq!(
            runtime.events().iter().map(|e| e.owner).collect::<Vec<_>>(),
            vec![first, second]
        );

        // a: 1 -> 2; b: 1 -> 0 wraps (FrameReady then Looped for that owner).
        runtime.clear_events();
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(
            kinds(runtime.events()),
            vec![
                VideoEventKind::FrameReady,
                VideoEventKind::FrameReady,
                VideoEventKind::Looped
            ]
        );
        assert_eq!(
            runtime.events().iter().map(|e| e.owner).collect::<Vec<_>>(),
            vec![first, second, second]
        );

        // Per-owner grouping: a wraps before b's frame change is recorded.
        runtime.clear_events();
        runtime.step(&mut scene, 0.1).unwrap(); // a: 2 -> 0 wraps, b: 0 -> 1
        assert_eq!(
            kinds(runtime.events()),
            vec![
                VideoEventKind::FrameReady,
                VideoEventKind::Looped,
                VideoEventKind::FrameReady
            ]
        );
        assert_eq!(
            runtime.events().iter().map(|e| e.owner).collect::<Vec<_>>(),
            vec![first, first, second]
        );

        // A manual call appends its event before later step events.
        runtime.clear_events();
        runtime.pause(second);
        runtime.step(&mut scene, 0.1).unwrap(); // a: 0 -> 1; b paused
        assert_eq!(
            kinds(runtime.events()),
            vec![VideoEventKind::Paused, VideoEventKind::FrameReady]
        );
        assert_eq!(
            runtime.events().iter().map(|e| e.owner).collect::<Vec<_>>(),
            vec![second, first]
        );
        runtime.clear_events();
        runtime.seek(&mut scene, first, 0).unwrap();
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(
            kinds(runtime.events()),
            vec![VideoEventKind::Seeked, VideoEventKind::FrameReady]
        );
        assert_eq!(runtime.events()[0].owner, first);
        assert_eq!(runtime.events()[1].owner, first);
    }

    #[test]
    fn event_log_is_capped_and_drops_the_oldest_events() {
        let frames: Vec<String> = (0..100).map(|index| format!("f{index}")).collect();
        let refs: Vec<&str> = frames.iter().map(String::as_str).collect();
        let (mut scene, owner, mut runtime) = one_player(&refs, 10.0);
        assert_eq!(runtime.frame_count(owner), Some(100));
        for _ in 0..70 {
            runtime.step(&mut scene, 0.1).unwrap();
        }
        assert_eq!(runtime.events().len(), MAX_VIDEO_EVENTS);
        let first_kept = 70 - MAX_VIDEO_EVENTS + 1;
        assert_eq!(runtime.events()[0].frame, first_kept);
        close(runtime.events()[0].time, first_kept as f64 / 10.0);
        let last = runtime.events().last().unwrap();
        assert_eq!(last.frame, 70);
        close(last.time, 7.0);
        assert!(
            runtime
                .events()
                .windows(2)
                .all(|pair| pair[0].frame < pair[1].frame)
        );

        // Many events from one step also keep only the newest MAX_VIDEO_EVENTS.
        let mut scene = SceneGraph::new(64);
        let mut owners = Vec::new();
        for _ in 0..40 {
            let owner = spawn_ui(&mut scene);
            let mut descriptor = player(&["x0", "x1"], 10.0);
            descriptor.autoplay = false;
            scene.insert_component(owner, descriptor).unwrap();
            owners.push(owner);
        }
        let mut runtime = SceneVideoRuntime::build(&mut scene, 64).unwrap();
        for owner in &owners {
            runtime.play(&mut scene, *owner).unwrap(); // 40 Played events
        }
        assert_eq!(runtime.events().len(), 40);
        runtime.step(&mut scene, 0.1).unwrap(); // 40 FrameReady: 16 oldest dropped
        assert_eq!(runtime.events().len(), MAX_VIDEO_EVENTS);
        assert_eq!(runtime.events()[0].owner, owners[16]);
        assert_eq!(runtime.events()[0].kind, VideoEventKind::Played);
        assert_eq!(runtime.events()[24].owner, owners[0]);
        assert_eq!(runtime.events()[24].kind, VideoEventKind::FrameReady);
        assert_eq!(runtime.events()[24].frame, 1);
        assert!(
            runtime.events()[24..]
                .iter()
                .all(|e| e.kind == VideoEventKind::FrameReady)
        );
    }

    #[test]
    fn drain_clear_new_and_removed_owners_reset_events_without_touching_state() {
        assert!(SceneVideoRuntime::new(4).events().is_empty());
        assert_eq!(SceneVideoRuntime::default().event(), None);

        let (mut scene, owner, mut runtime) = one_player(&["f0", "f1", "f2"], 10.0);
        runtime.step(&mut scene, 0.1).unwrap();
        runtime.pause(owner);
        assert_eq!(
            kinds(runtime.events()),
            vec![VideoEventKind::FrameReady, VideoEventKind::Paused]
        );
        let before = runtime.state(owner).unwrap();

        let drained = runtime.drain_events();
        assert_eq!(
            kinds(&drained),
            vec![VideoEventKind::FrameReady, VideoEventKind::Paused]
        );
        assert!(runtime.events().is_empty());
        assert_eq!(runtime.event(), None);
        assert_eq!(runtime.state(owner).unwrap(), before);
        assert!(runtime.drain_events().is_empty());
        assert_eq!(runtime.state(owner).unwrap(), before);

        runtime.play(&mut scene, owner).unwrap();
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(
            kinds(runtime.events()),
            vec![VideoEventKind::Played, VideoEventKind::FrameReady]
        );
        let held = runtime.state(owner).unwrap();
        runtime.clear_events();
        assert!(runtime.events().is_empty());
        assert_eq!(runtime.state(owner).unwrap(), held);

        // Removal drops that owner's pending events on the next step while
        // keeping other owners' events; re-adding does not resurrect them.
        let other = spawn_ui(&mut scene);
        scene
            .insert_component(other, player(&["g0", "g1"], 10.0))
            .unwrap();
        runtime.step(&mut scene, 0.0).unwrap(); // discovery only: no event
        assert!(runtime.events().is_empty());
        runtime.step(&mut scene, 0.1).unwrap(); // owner wraps; other advances
        assert_eq!(
            kinds(runtime.events()),
            vec![
                VideoEventKind::FrameReady,
                VideoEventKind::Looped,
                VideoEventKind::FrameReady
            ]
        );
        assert!(
            runtime.events()[..2]
                .iter()
                .all(|event| event.owner == owner)
        );
        assert_eq!(runtime.events()[2].owner, other);

        scene.remove_component::<VideoPlayerElement>(owner).unwrap();
        runtime.step(&mut scene, 0.0).unwrap();
        assert_eq!(runtime.events().len(), 1);
        assert_eq!(runtime.events()[0].owner, other);
        assert_eq!(runtime.events()[0].kind, VideoEventKind::FrameReady);
        assert!(runtime.state(owner).is_none());
        assert!(runtime.events().iter().all(|event| event.owner != owner));

        scene
            .insert_component(owner, player(&["f0", "f1", "f2"], 10.0))
            .unwrap();
        runtime.step(&mut scene, 0.0).unwrap();
        assert_eq!(runtime.frame(owner), Some(0));
        assert_eq!(runtime.events().len(), 1);
        assert!(runtime.events().iter().all(|event| event.owner == other));

        scene.remove_component::<VideoPlayerElement>(other).unwrap();
        runtime.sync(&mut scene).unwrap();
        assert!(runtime.events().is_empty());
        assert_eq!(runtime.len(), 1);
        scene.remove_component::<VideoPlayerElement>(owner).unwrap();
        runtime.sync(&mut scene).unwrap();
        assert!(runtime.is_empty());
    }

    #[test]
    fn step_records_frame_ready_for_discovery_and_reconciliation_changes() {
        // A newly discovered autoplay player advances within its discovery
        // step: the change from start_frame records FrameReady; discovery alone
        // records nothing.
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut descriptor = player(&["n0", "n1", "n2"], 10.0);
        descriptor.start_frame = 1;
        scene.insert_component(owner, descriptor).unwrap();
        let mut runtime = SceneVideoRuntime::new(4);
        assert!(runtime.events().is_empty());
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(runtime.frame(owner), Some(2));
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::FrameReady]);
        assert_eq!(runtime.event().unwrap().frame, 2);
        close(runtime.event().unwrap().time, 0.2);

        runtime.clear_events();
        let other = spawn_ui(&mut scene);
        let mut fresh = player(&["m0", "m1"], 10.0);
        fresh.start_frame = 1;
        scene.insert_component(other, fresh).unwrap();
        runtime.step(&mut scene, 0.0).unwrap();
        assert!(runtime.events().is_empty());
        assert_eq!(runtime.frame(other), Some(1));

        // Reconciliation by sync alone changes the frame silently ...
        let mut descriptor = scene
            .component::<VideoPlayerElement>(owner)
            .unwrap()
            .unwrap()
            .clone();
        descriptor.start_frame = 0;
        scene.insert_component(owner, descriptor).unwrap();
        runtime.sync(&mut scene).unwrap();
        assert_eq!(runtime.frame(owner), Some(0));
        assert!(runtime.events().is_empty());

        // ... while a step that reconciles a frame change records FrameReady.
        let mut descriptor = scene
            .component::<VideoPlayerElement>(owner)
            .unwrap()
            .unwrap()
            .clone();
        descriptor.start_frame = 2;
        scene.insert_component(owner, descriptor).unwrap();
        runtime.step(&mut scene, 0.0).unwrap();
        assert_eq!(runtime.frame(owner), Some(2));
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::FrameReady]);
        assert_eq!(runtime.event().unwrap().frame, 2);
        close(runtime.event().unwrap().time, 0.2);
    }

    #[test]
    fn event_log_is_runtime_only_and_restore_clears_it() {
        let (mut scene, _owner, mut runtime) = one_player(&["f0", "f1", "f2"], 10.0);
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::FrameReady]);
        let saved = runtime
            .checkpoint(|_| Some(ObjectId("owner".into())), 4096)
            .unwrap();
        let json = saved.to_json(4096).unwrap();
        assert!(json.contains("\"entries\""));
        assert!(!json.contains("event"));
        assert!(!json.contains("FrameReady"));
        assert!(!json.contains("frame_ready"));
        // Checkpointing leaves the live log intact.
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::FrameReady]);

        let mut restored_scene = SceneGraph::new(4);
        let restored_owner = spawn_ui(&mut restored_scene);
        restored_scene
            .insert_component(restored_owner, player(&["f0", "f1", "f2"], 10.0))
            .unwrap();
        let mut restored = SceneVideoRuntime::build(&mut restored_scene, 4).unwrap();
        restored.step(&mut restored_scene, 0.1).unwrap();
        assert_eq!(kinds(restored.events()), vec![VideoEventKind::FrameReady]);
        restored
            .restore(&mut restored_scene, &saved, |_| Some(restored_owner))
            .unwrap();
        assert!(restored.events().is_empty());
        assert_eq!(restored.event(), None);
        assert_eq!(restored.frame(restored_owner), Some(1));
        assert_eq!(restored.state(restored_owner).unwrap().frame, 1);
        assert_eq!(texture(&restored_scene, restored_owner), "f1");
    }

    fn aspect_player(
        frames: &[&str],
        fps: f32,
        mode: VideoAspectRatio,
        source_size: Option<[f32; 2]>,
    ) -> VideoPlayerElement {
        let mut descriptor = player(frames, fps);
        descriptor.aspect_ratio = mode;
        descriptor.source_size = source_size;
        descriptor
    }

    fn image_at(scene: &SceneGraph, owner: NodeId) -> UiImage {
        scene.component::<UiImage>(owner).unwrap().unwrap().clone()
    }

    #[test]
    fn video_aspect_ratio_modes_serde_and_ui_image_mapping() {
        assert_eq!(VideoAspectRatio::default(), VideoAspectRatio::NoScaling);
        for (text, mode, mapped) in [
            ("no_scaling", VideoAspectRatio::NoScaling, None),
            (
                "fit_inside",
                VideoAspectRatio::FitInside,
                Some(UiImageAspectFit::FitInside),
            ),
            (
                "fit_outside",
                VideoAspectRatio::FitOutside,
                Some(UiImageAspectFit::FitOutside),
            ),
            (
                "fit_horizontally",
                VideoAspectRatio::FitHorizontally,
                Some(UiImageAspectFit::FitHorizontally),
            ),
            (
                "fit_vertically",
                VideoAspectRatio::FitVertically,
                Some(UiImageAspectFit::FitVertically),
            ),
            (
                "stretch",
                VideoAspectRatio::Stretch,
                Some(UiImageAspectFit::Stretch),
            ),
        ] {
            let parsed: VideoAspectRatio = serde_json::from_value(serde_json::json!(text)).unwrap();
            assert_eq!(parsed, mode);
            assert_eq!(serde_json::to_value(mode).unwrap(), serde_json::json!(text));
            assert_eq!(mode.ui_image_aspect_fit(), mapped);
        }
        assert!(serde_json::from_value::<VideoAspectRatio>(serde_json::json!("cover")).is_err());
    }

    #[test]
    fn video_aspect_fit_writes_matching_ui_image_metadata_for_each_mode() {
        for (mode, mapped) in [
            (VideoAspectRatio::FitInside, UiImageAspectFit::FitInside),
            (VideoAspectRatio::FitOutside, UiImageAspectFit::FitOutside),
            (
                VideoAspectRatio::FitHorizontally,
                UiImageAspectFit::FitHorizontally,
            ),
            (
                VideoAspectRatio::FitVertically,
                UiImageAspectFit::FitVertically,
            ),
            (VideoAspectRatio::Stretch, UiImageAspectFit::Stretch),
        ] {
            let mut scene = SceneGraph::new(4);
            let owner = spawn_ui(&mut scene);
            let before = image_at(&scene, owner);
            scene
                .insert_component(
                    owner,
                    aspect_player(&["f0", "f1"], 10.0, mode, Some([1600.0, 900.0])),
                )
                .unwrap();
            let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
            let mut expected = before.clone();
            expected.texture = "f0".into();
            expected.aspect_fit = Some(mapped);
            expected.source_size = Some([1600.0, 900.0]);
            assert_eq!(image_at(&scene, owner), expected, "{mode:?}");
            assert!(image_at(&scene, owner).valid());
            // A repeat sync with unchanged values is a no-op for the scene.
            let token = scene.change_token();
            runtime.sync(&mut scene).unwrap();
            assert_eq!(scene.change_token(), token, "{mode:?}");

            // Frame changes keep the written aspect metadata in place.
            runtime.step(&mut scene, 0.15).unwrap();
            expected.texture = "f1".into();
            assert_eq!(image_at(&scene, owner), expected, "{mode:?}");
            assert!(image_at(&scene, owner).valid());
        }

        // An absent video source_size keeps the authored UiImage.source_size.
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut authored = image_at(&scene, owner);
        authored.source_size = Some([4.0, 3.0]);
        scene.insert_component(owner, authored).unwrap();
        scene
            .insert_component(
                owner,
                aspect_player(&["f0"], 10.0, VideoAspectRatio::FitInside, None),
            )
            .unwrap();
        let _runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        let image = image_at(&scene, owner);
        assert_eq!(image.aspect_fit, Some(UiImageAspectFit::FitInside));
        assert_eq!(image.source_size, Some([4.0, 3.0]));
    }

    #[test]
    fn no_scaling_preserves_authored_ui_image_aspect_fields_exactly() {
        for (fit, ratio, source) in [
            (None, None, None),
            (
                Some(UiImageAspectFit::FitVertically),
                Some(1.25),
                Some([4.0, 3.0]),
            ),
        ] {
            let mut scene = SceneGraph::new(4);
            let owner = spawn_ui(&mut scene);
            let mut authored = image_at(&scene, owner);
            authored.aspect_fit = fit;
            authored.aspect_ratio = ratio;
            authored.source_size = source;
            scene.insert_component(owner, authored.clone()).unwrap();
            // A NoScaling player's own source_size must be ignored too.
            scene
                .insert_component(
                    owner,
                    aspect_player(
                        &["f0", "f1"],
                        10.0,
                        VideoAspectRatio::NoScaling,
                        Some([1920.0, 1080.0]),
                    ),
                )
                .unwrap();
            let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
            let mut expected = authored.clone();
            expected.texture = "f0".into();
            assert_eq!(image_at(&scene, owner), expected);
            // A no-op legacy step must not mutate the scene at all.
            let token = scene.change_token();
            runtime.step(&mut scene, 0.0).unwrap();
            assert_eq!(scene.change_token(), token);

            runtime.step(&mut scene, 0.15).unwrap();
            expected.texture = "f1".into();
            assert_eq!(image_at(&scene, owner), expected);
        }
    }

    #[test]
    fn video_aspect_descriptor_edits_resync_and_no_scaling_restores_authored_fields() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut authored = image_at(&scene, owner);
        authored.aspect_fit = Some(UiImageAspectFit::FitVertically);
        authored.aspect_ratio = Some(1.25);
        authored.source_size = Some([4.0, 3.0]);
        scene.insert_component(owner, authored.clone()).unwrap();
        let mut descriptor = aspect_player(
            &["f0", "f1"],
            10.0,
            VideoAspectRatio::FitInside,
            Some([16.0, 9.0]),
        );
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        let image = image_at(&scene, owner);
        assert_eq!(image.aspect_fit, Some(UiImageAspectFit::FitInside));
        assert_eq!(image.source_size, Some([16.0, 9.0]));
        // The authored direct ratio is retained while source_size drives geometry.
        assert_eq!(image.aspect_ratio, Some(1.25));
        assert!(image.valid());

        descriptor.aspect_ratio = VideoAspectRatio::FitOutside;
        descriptor.source_size = Some([8.0, 3.0]);
        scene.insert_component(owner, descriptor.clone()).unwrap();
        runtime.sync(&mut scene).unwrap();
        let image = image_at(&scene, owner);
        assert_eq!(image.aspect_fit, Some(UiImageAspectFit::FitOutside));
        assert_eq!(image.source_size, Some([8.0, 3.0]));
        assert!(image.valid());

        // Removing the video source_size falls back to the authored image source.
        descriptor.source_size = None;
        scene.insert_component(owner, descriptor.clone()).unwrap();
        runtime.sync(&mut scene).unwrap();
        let image = image_at(&scene, owner);
        assert_eq!(image.aspect_fit, Some(UiImageAspectFit::FitOutside));
        assert_eq!(image.source_size, Some([4.0, 3.0]));

        // Returning to no_scaling restores every authored aspect field exactly.
        descriptor.aspect_ratio = VideoAspectRatio::NoScaling;
        scene.insert_component(owner, descriptor).unwrap();
        runtime.sync(&mut scene).unwrap();
        authored.texture = "f0".into();
        assert_eq!(image_at(&scene, owner), authored);

        // Staying on no_scaling never rewrites the restored fields again.
        runtime.sync(&mut scene).unwrap();
        assert_eq!(image_at(&scene, owner), authored);
    }

    #[test]
    fn checkpoint_restore_reapplies_aspect_fit_and_legacy_stays_untouched() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        scene
            .insert_component(
                owner,
                aspect_player(
                    &["f0", "f1", "f2"],
                    4.0,
                    VideoAspectRatio::FitInside,
                    Some([1920.0, 1080.0]),
                ),
            )
            .unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        runtime.step(&mut scene, 0.375).unwrap();
        assert_eq!(runtime.frame(owner), Some(1));
        assert_eq!(
            image_at(&scene, owner).aspect_fit,
            Some(UiImageAspectFit::FitInside)
        );
        let saved = runtime
            .checkpoint(|_| Some(ObjectId("owner".into())), 4096)
            .unwrap();
        let json = saved.to_json(4096).unwrap();
        // Aspect metadata is derived from the descriptor, not checkpoint state.
        assert!(!json.contains("aspect"));
        assert!(!json.contains("source_size"));

        let mut fresh = SceneGraph::new(4);
        let restored_owner = spawn_ui(&mut fresh);
        fresh
            .insert_component(
                restored_owner,
                aspect_player(
                    &["f0", "f1", "f2"],
                    4.0,
                    VideoAspectRatio::FitInside,
                    Some([1920.0, 1080.0]),
                ),
            )
            .unwrap();
        let mut restored = SceneVideoRuntime::new(4);
        restored
            .restore(&mut fresh, &saved, |_| Some(restored_owner))
            .unwrap();
        let image = image_at(&fresh, restored_owner);
        assert_eq!(image.texture, "f1");
        assert_eq!(image.aspect_fit, Some(UiImageAspectFit::FitInside));
        assert_eq!(image.source_size, Some([1920.0, 1080.0]));
        assert!(image.valid());
        runtime.step(&mut scene, 0.25).unwrap();
        restored.step(&mut fresh, 0.25).unwrap();
        assert_eq!(
            image_at(&scene, owner).texture,
            image_at(&fresh, restored_owner).texture
        );
        assert_eq!(
            image_at(&fresh, restored_owner).aspect_fit,
            Some(UiImageAspectFit::FitInside)
        );

        // NoScaling: checkpoint/restore leaves authored image aspects intact.
        let mut legacy_scene = SceneGraph::new(4);
        let legacy_owner = spawn_ui(&mut legacy_scene);
        let mut authored = image_at(&legacy_scene, legacy_owner);
        authored.aspect_fit = Some(UiImageAspectFit::FitVertically);
        authored.aspect_ratio = Some(1.5);
        authored.source_size = Some([4.0, 3.0]);
        legacy_scene
            .insert_component(legacy_owner, authored.clone())
            .unwrap();
        legacy_scene
            .insert_component(legacy_owner, player(&["f0", "f1"], 4.0))
            .unwrap();
        let mut legacy = SceneVideoRuntime::build(&mut legacy_scene, 4).unwrap();
        legacy.step(&mut legacy_scene, 0.3).unwrap();
        let saved = legacy
            .checkpoint(|_| Some(ObjectId("legacy".into())), 4096)
            .unwrap();
        let mut fresh = SceneGraph::new(4);
        let fresh_owner = spawn_ui(&mut fresh);
        fresh
            .insert_component(fresh_owner, authored.clone())
            .unwrap();
        fresh
            .insert_component(fresh_owner, player(&["f0", "f1"], 4.0))
            .unwrap();
        let mut restored = SceneVideoRuntime::new(4);
        restored
            .restore(&mut fresh, &saved, |_| Some(fresh_owner))
            .unwrap();
        let mut expected = authored;
        expected.texture = "f1".into();
        assert_eq!(image_at(&fresh, fresh_owner), expected);
    }

    #[test]
    fn video_aspect_fit_is_visible_through_extracted_ui_snapshot_geometry() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut authored = image_at(&scene, owner);
        authored.borders = [0.0; 4];
        authored.mode = crate::UiImageMode::Simple;
        scene.insert_component(owner, authored).unwrap();
        scene
            .insert_component(
                owner,
                aspect_player(
                    &["f0", "f1"],
                    10.0,
                    VideoAspectRatio::FitInside,
                    Some([1600.0, 900.0]),
                ),
            )
            .unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        let mut ui = crate::SceneUiRuntime::new(8);
        ui.refresh(&scene, [100.0, 100.0]).unwrap();
        let snapshot = ui.snapshot().unwrap();
        let element = &snapshot.elements[0];
        let image = element.image.as_ref().unwrap();
        assert_eq!(image.aspect_fit, Some(UiImageAspectFit::FitInside));
        assert_eq!(image.source_size, Some([1600.0, 900.0]));
        let patches = image.patches(element.rect, element.clip.unwrap());
        assert_eq!(patches.len(), 1);
        close(f64::from(patches[0].rect[0]), 0.0);
        close(f64::from(patches[0].rect[1]), (100.0 - 56.25) * 0.5);
        close(f64::from(patches[0].rect[2]), 100.0);
        close(f64::from(patches[0].rect[3]), 56.25);

        runtime.step(&mut scene, 0.15).unwrap();
        ui.refresh(&scene, [100.0, 100.0]).unwrap();
        let snapshot = ui.snapshot().unwrap();
        let image = snapshot.elements[0].image.as_ref().unwrap();
        assert_eq!(image.texture, "f1");
        assert_eq!(image.aspect_fit, Some(UiImageAspectFit::FitInside));
    }

    #[test]
    fn time_update_mode_metadata_defaults_serde_validation_and_legacy_json() {
        assert_eq!(
            VideoTimeUpdateMode::default(),
            VideoTimeUpdateMode::GameTime
        );
        let legacy = r#"{"frames":["ui/f0","ui/f1"],"frames_per_second":10.0,"playback_speed":1.0,"loop":true,"autoplay":false,"start_frame":0}"#;
        let descriptor: VideoPlayerElement = serde_json::from_str(legacy).unwrap();
        assert!(descriptor.valid());
        assert_eq!(descriptor.time_update_mode, VideoTimeUpdateMode::GameTime);
        assert_eq!(serde_json::to_string(&descriptor).unwrap(), legacy);
        assert!(
            serde_json::to_value(&descriptor)
                .unwrap()
                .get("time_update_mode")
                .is_none()
        );

        for (name, mode) in [
            ("game_time", VideoTimeUpdateMode::GameTime),
            ("unscaled_game_time", VideoTimeUpdateMode::UnscaledGameTime),
        ] {
            let parsed: VideoPlayerElement = serde_json::from_value(serde_json::json!({
                "frames": ["ui/f0"],
                "frames_per_second": 10.0,
                "time_update_mode": name,
            }))
            .unwrap();
            assert!(parsed.valid());
            assert_eq!(parsed.time_update_mode, mode);
            let encoded = serde_json::to_value(&parsed).unwrap();
            if mode == VideoTimeUpdateMode::GameTime {
                assert!(encoded.get("time_update_mode").is_none());
            } else {
                assert_eq!(encoded["time_update_mode"], name);
            }
        }

        // Spelling the default explicitly still serializes legacy-exact.
        let explicit: VideoPlayerElement = serde_json::from_value(serde_json::json!({
            "frames": ["ui/f0"],
            "frames_per_second": 10.0,
            "time_update_mode": "game_time",
        }))
        .unwrap();
        assert!(
            serde_json::to_value(&explicit)
                .unwrap()
                .get("time_update_mode")
                .is_none()
        );

        for bad in [
            serde_json::json!("dsp_time"),
            serde_json::json!("Capture"),
            serde_json::json!("gameTime"),
            serde_json::json!(0),
        ] {
            let candidate = serde_json::json!({
                "frames": ["ui/f0"],
                "frames_per_second": 10.0,
                "time_update_mode": bad,
            });
            assert!(
                serde_json::from_value::<VideoPlayerElement>(candidate).is_err(),
                "invalid time_update_mode accepted"
            );
        }

        // Both variants are valid descriptors; serde enumerates the variants.
        let mut unscaled = player(&["ui/f0"], 10.0);
        unscaled.time_update_mode = VideoTimeUpdateMode::UnscaledGameTime;
        assert!(unscaled.valid());
    }

    #[test]
    fn time_update_mode_is_metadata_only_in_state_getters_and_sync() {
        fn trace(mode: VideoTimeUpdateMode) -> VideoPlayerState {
            let mut scene = SceneGraph::new(4);
            let owner = spawn_ui(&mut scene);
            let mut descriptor = player(&["f0", "f1", "f2"], 10.0);
            descriptor.time_update_mode = mode;
            scene.insert_component(owner, descriptor).unwrap();
            let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
            assert_eq!(runtime.time_update_mode(owner), Some(mode));
            assert_eq!(runtime.state(owner).unwrap().time_update_mode, mode);
            assert_eq!(runtime.states().next().unwrap().time_update_mode, mode);
            for dt in [0.03, 0.07, 0.11, 0.4, 0.05] {
                runtime.step(&mut scene, dt).unwrap();
            }
            runtime.state(owner).unwrap()
        }

        // There is no engine timescale: both authored modes advance by the
        // same dt and produce bit-identical clock state.
        let game = trace(VideoTimeUpdateMode::GameTime);
        let unscaled = trace(VideoTimeUpdateMode::UnscaledGameTime);
        assert_eq!(game.frame, unscaled.frame);
        assert_eq!(game.elapsed.to_bits(), unscaled.elapsed.to_bits());
        assert_eq!(game.status, unscaled.status);
        assert_eq!(game.time.to_bits(), unscaled.time.to_bits());
        assert_eq!(game.time_update_mode, VideoTimeUpdateMode::GameTime);
        assert_eq!(
            unscaled.time_update_mode,
            VideoTimeUpdateMode::UnscaledGameTime
        );

        // An authored mode edit is reconciled by sync without moving the clock.
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        scene
            .insert_component(owner, player(&["f0", "f1", "f2"], 10.0))
            .unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        runtime.step(&mut scene, 0.1).unwrap();
        let before = runtime.state(owner).unwrap();
        runtime.clear_events();
        let mut edited = player(&["f0", "f1", "f2"], 10.0);
        edited.time_update_mode = VideoTimeUpdateMode::UnscaledGameTime;
        scene.insert_component(owner, edited).unwrap();
        runtime.sync(&mut scene).unwrap();
        let after = runtime.state(owner).unwrap();
        assert_eq!(
            after.time_update_mode,
            VideoTimeUpdateMode::UnscaledGameTime
        );
        assert_eq!(after.frame, before.frame);
        assert_eq!(after.elapsed.to_bits(), before.elapsed.to_bits());
        assert_eq!(after.status, before.status);
        assert_eq!(after.time.to_bits(), before.time.to_bits());
        assert!(runtime.events().is_empty());
        assert_eq!(
            runtime.time_update_mode(owner),
            Some(VideoTimeUpdateMode::UnscaledGameTime)
        );

        let stranger = scene.spawn(None, Transform::default()).unwrap();
        assert_eq!(runtime.time_update_mode(stranger), None);
        assert_eq!(runtime.is_looping(stranger), None);
        assert_eq!(runtime.clock_time(stranger), None);
        assert_eq!(runtime.state(stranger), None);
    }

    #[test]
    fn clock_time_loop_and_clip_metadata_getters() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut descriptor = player(&["f0", "f1", "f2", "f3"], 4.0);
        descriptor.autoplay = false;
        scene.insert_component(owner, descriptor).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        assert_eq!(runtime.clock_time(owner), Some(0.0));
        assert_eq!(runtime.clock_time(owner), runtime.time(owner));
        assert_eq!(runtime.elapsed(owner), Some(0.0));
        assert_eq!(runtime.frame_count(owner), Some(4));
        close(runtime.duration_seconds(owner).unwrap(), 1.0);
        assert_eq!(runtime.is_looping(owner), Some(true));
        assert_eq!(runtime.playback_speed(owner), Some(1.0));
        assert_eq!(
            runtime.time_update_mode(owner),
            Some(VideoTimeUpdateMode::GameTime)
        );

        runtime.seek_time(&mut scene, owner, 0.375).unwrap();
        close(runtime.clock_time(owner).unwrap(), 0.375);
        assert_eq!(runtime.clock_time(owner), runtime.time(owner));

        // `loop` edits are read on sync without disturbing the clock.
        let mut non_looping = player(&["f0", "f1", "f2", "f3"], 4.0);
        non_looping.autoplay = false;
        non_looping.looping = false;
        scene.insert_component(owner, non_looping).unwrap();
        runtime.sync(&mut scene).unwrap();
        assert_eq!(runtime.is_looping(owner), Some(false));
        assert_eq!(runtime.frame(owner), Some(1));
        close(runtime.clock_time(owner).unwrap(), 0.375);
    }

    #[test]
    fn manual_step_frames_forward_backward_wrap_and_clamp() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut descriptor = player(&["f0", "f1", "f2", "f3"], 10.0);
        descriptor.autoplay = false;
        scene.insert_component(owner, descriptor).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        assert!(runtime.events().is_empty());
        assert_eq!(runtime.status(owner), Some(VideoPlaybackStatus::Stopped));

        assert!(runtime.step_frames(&mut scene, owner, 1).unwrap());
        assert_eq!(runtime.frame(owner), Some(1));
        assert_eq!(runtime.elapsed(owner), Some(0.0));
        close(runtime.time(owner).unwrap(), 0.1);
        assert_eq!(texture(&scene, owner), "f1");
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::FrameReady]);
        let ready = runtime.events()[0];
        assert_eq!((ready.owner, ready.frame), (owner, 1));
        close(ready.time, 0.1);
        assert_eq!(runtime.status(owner), Some(VideoPlaybackStatus::Stopped));

        runtime.clear_events();
        assert!(runtime.step_frames(&mut scene, owner, 2).unwrap());
        assert_eq!(runtime.frame(owner), Some(3));
        close(runtime.time(owner).unwrap(), 0.3);
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::FrameReady]);
        assert_eq!(runtime.events()[0].frame, 3);
        assert_eq!(texture(&scene, owner), "f3");

        // Forward wrap: FrameReady precedes Looped; both carry the wrapped state.
        runtime.clear_events();
        assert!(runtime.step_frames(&mut scene, owner, 1).unwrap());
        assert_eq!(runtime.frame(owner), Some(0));
        assert_eq!(
            kinds(runtime.events()),
            vec![VideoEventKind::FrameReady, VideoEventKind::Looped]
        );
        assert!(runtime.events().iter().all(|event| event.frame == 0));
        close(runtime.events()[0].time, 0.0);
        close(runtime.events()[1].time, 0.0);
        assert_eq!(texture(&scene, owner), "f0");

        // Backward wrap also lands on the last frame and emits Looped.
        runtime.clear_events();
        assert!(runtime.step_frames(&mut scene, owner, -1).unwrap());
        assert_eq!(runtime.frame(owner), Some(3));
        assert_eq!(
            kinds(runtime.events()),
            vec![VideoEventKind::FrameReady, VideoEventKind::Looped]
        );
        assert!(runtime.events().iter().all(|event| event.frame == 3));
        close(runtime.events()[0].time, 0.3);

        // A whole-cycle step keeps the frame and records only Looped.
        for frames in [-4, 4, -8, 8] {
            runtime.clear_events();
            assert!(runtime.step_frames(&mut scene, owner, frames).unwrap());
            assert_eq!(runtime.frame(owner), Some(3));
            assert_eq!(kinds(runtime.events()), vec![VideoEventKind::Looped]);
            close(runtime.event().unwrap().time, 0.3);
        }

        // Zero frames is a silent no-op; unknown owners report false.
        runtime.clear_events();
        assert!(runtime.step_frames(&mut scene, owner, 0).unwrap());
        assert!(runtime.events().is_empty());
        let stranger = scene.spawn(None, Transform::default()).unwrap();
        assert!(!runtime.step_frames(&mut scene, stranger, 1).unwrap());
        assert!(!runtime.step_frames(&mut scene, stranger, 0).unwrap());
        assert!(runtime.events().is_empty());

        // A one-frame looping clip wraps without FrameReady.
        let (mut scene, owner, mut runtime) = one_player(&["only"], 10.0);
        runtime.clear_events();
        assert!(runtime.step_frames(&mut scene, owner, 1).unwrap());
        assert_eq!(runtime.frame(owner), Some(0));
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::Looped]);
    }

    #[test]
    fn manual_step_frames_non_looping_clamps_and_completes() {
        // Non-looping: clamps both ways and records Completed after FrameReady
        // when a forward step asks for a frame past the last frame.
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut descriptor = player(&["f0", "f1", "f2", "f3"], 10.0);
        descriptor.autoplay = false;
        descriptor.looping = false;
        scene.insert_component(owner, descriptor).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();

        assert!(runtime.step_frames(&mut scene, owner, 2).unwrap());
        assert_eq!(runtime.frame(owner), Some(2));
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::FrameReady]);
        runtime.clear_events();
        assert!(runtime.step_frames(&mut scene, owner, 1).unwrap());
        assert_eq!(runtime.frame(owner), Some(3));
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::FrameReady]);
        runtime.clear_events();
        assert!(runtime.step_frames(&mut scene, owner, 1).unwrap());
        assert_eq!(runtime.frame(owner), Some(3));
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::Completed]);
        close(runtime.event().unwrap().time, 0.3);
        assert_eq!(runtime.status(owner), Some(VideoPlaybackStatus::Stopped));

        runtime.clear_events();
        assert!(runtime.step_frames(&mut scene, owner, -1).unwrap());
        assert_eq!(runtime.frame(owner), Some(2));
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::FrameReady]);

        runtime.clear_events();
        assert!(runtime.step_frames(&mut scene, owner, -10).unwrap());
        assert_eq!(runtime.frame(owner), Some(0));
        assert!(
            !runtime
                .events()
                .iter()
                .any(|event| event.kind == VideoEventKind::Completed),
            "backward clamping must not record Completed"
        );
        assert_eq!(texture(&scene, owner), "f0");

        runtime.clear_events();
        assert!(runtime.step_frames(&mut scene, owner, -1).unwrap());
        assert!(runtime.events().is_empty());
        assert_eq!(runtime.frame(owner), Some(0));

        runtime.clear_events();
        assert!(runtime.step_frames(&mut scene, owner, 10).unwrap());
        assert_eq!(runtime.frame(owner), Some(3));
        assert_eq!(
            kinds(runtime.events()),
            vec![VideoEventKind::FrameReady, VideoEventKind::Completed]
        );
        assert!(runtime.events().iter().all(|event| event.frame == 3));
        close(runtime.events()[1].time, 0.3);
        assert_eq!(texture(&scene, owner), "f3");

        // A non-looping one-frame clip completes without changing the frame.
        let mut scene = SceneGraph::new(2);
        let owner = spawn_ui(&mut scene);
        let mut single = player(&["only"], 10.0);
        single.looping = false;
        scene.insert_component(owner, single).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 2).unwrap();
        assert!(runtime.step_frames(&mut scene, owner, 1).unwrap());
        assert_eq!(runtime.frame(owner), Some(0));
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::Completed]);
    }

    #[test]
    fn manual_step_preserves_status_and_elapsed_phase() {
        // 8 fps gives an exact 0.125 s frame duration.
        let (mut scene, owner, mut runtime) = one_player(&["f0", "f1", "f2", "f3"], 8.0);
        runtime.step(&mut scene, 0.05).unwrap();
        let phase = runtime.elapsed(owner).unwrap();
        assert_eq!(runtime.frame(owner), Some(0));
        close(phase, 0.05);
        close(runtime.time(owner).unwrap(), 0.05);
        runtime.clear_events();

        // A playing player stays playing; the fractional phase is preserved.
        assert!(runtime.step_frames(&mut scene, owner, 2).unwrap());
        let state = runtime.state(owner).unwrap();
        assert_eq!(state.frame, 2);
        assert_eq!(state.elapsed.to_bits(), phase.to_bits());
        close(state.time, 0.3);
        assert_eq!(state.status, VideoPlaybackStatus::Playing);
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::FrameReady]);

        runtime.clear_events();
        runtime.step(&mut scene, 0.10).unwrap();
        let phase = runtime.elapsed(owner).unwrap();
        assert_eq!(runtime.frame(owner), Some(3));
        close(phase, 0.025);
        close(runtime.time(owner).unwrap(), 0.4);
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::FrameReady]);

        runtime.clear_events();
        assert!(runtime.step_frames(&mut scene, owner, -1).unwrap());
        let state = runtime.state(owner).unwrap();
        assert_eq!(state.frame, 2);
        assert_eq!(state.elapsed.to_bits(), phase.to_bits());
        close(state.time, 0.275);
        assert_eq!(state.status, VideoPlaybackStatus::Playing);
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::FrameReady]);

        // A paused player accepts a wrapping step and stays paused with its
        // phase intact; a dt step while paused still consumes no time.
        assert!(runtime.pause(owner));
        runtime.clear_events();
        assert!(runtime.step_frames(&mut scene, owner, 3).unwrap()); // 2 -> 1
        let state = runtime.state(owner).unwrap();
        assert_eq!(state.frame, 1);
        assert_eq!(state.elapsed.to_bits(), phase.to_bits());
        close(state.time, 0.15);
        assert_eq!(state.status, VideoPlaybackStatus::Paused);
        assert_eq!(
            kinds(runtime.events()),
            vec![VideoEventKind::FrameReady, VideoEventKind::Looped]
        );
        let paused = runtime.state(owner).unwrap();
        runtime.clear_events();
        runtime.step(&mut scene, 1.0).unwrap();
        assert_eq!(runtime.state(owner).unwrap(), paused);
        assert!(runtime.events().is_empty());

        // Resuming continues from the manually stepped position.
        assert!(runtime.play(&mut scene, owner).unwrap());
        runtime.clear_events();
        assert!(runtime.step_frames(&mut scene, owner, -3).unwrap()); // 1 -> 2
        let state = runtime.state(owner).unwrap();
        assert_eq!(state.frame, 2);
        assert_eq!(state.status, VideoPlaybackStatus::Playing);
        assert_eq!(state.elapsed.to_bits(), phase.to_bits());
        assert_eq!(
            kinds(runtime.events()),
            vec![VideoEventKind::FrameReady, VideoEventKind::Looped]
        );

        // A stopped player accepts manual stepping and stays stopped.
        assert!(runtime.stop(&mut scene, owner).unwrap());
        runtime.clear_events();
        assert!(runtime.step_frames(&mut scene, owner, 1).unwrap());
        let state = runtime.state(owner).unwrap();
        assert_eq!(state.frame, 1);
        assert_eq!(state.status, VideoPlaybackStatus::Stopped);
        assert_eq!(state.elapsed, 0.0);
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::FrameReady]);
    }

    #[test]
    fn manual_step_event_log_is_capped_and_newest_events_survive() {
        let (mut scene, owner, mut runtime) = one_player(&["f0", "f1", "f2"], 10.0);
        for _ in 0..60 {
            runtime.step_frames(&mut scene, owner, 1).unwrap();
        }
        // 60 steps over a 3-frame loop: 60 FrameReady + 20 Looped > 64 cap.
        assert_eq!(runtime.events().len(), MAX_VIDEO_EVENTS);
        assert_eq!(runtime.frame(owner), Some(0));
        let last = *runtime.event().unwrap();
        assert_eq!(last.kind, VideoEventKind::Looped);
        assert_eq!((last.owner, last.frame), (owner, 0));
        assert_eq!(
            runtime.events()[MAX_VIDEO_EVENTS - 2].kind,
            VideoEventKind::FrameReady
        );
    }

    #[test]
    fn seek_relative_seeks_from_current_time_clamps_and_preserves_status() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut descriptor = player(&["f0", "f1", "f2", "f3"], 4.0);
        descriptor.autoplay = false;
        scene.insert_component(owner, descriptor).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();

        runtime.seek_time(&mut scene, owner, 0.375).unwrap(); // frame 1, elapsed 0.125
        runtime.clear_events();
        assert!(runtime.seek_relative(&mut scene, owner, 0.125).unwrap());
        let state = runtime.state(owner).unwrap();
        assert_eq!(state.frame, 2);
        assert_eq!(state.elapsed, 0.0);
        close(state.time, 0.5);
        assert_eq!(state.status, VideoPlaybackStatus::Stopped);
        assert_eq!(texture(&scene, owner), "f2");
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::Seeked]);
        let sought = *runtime.event().unwrap();
        assert_eq!((sought.owner, sought.frame), (owner, 2));
        close(sought.time, 0.5);

        runtime.clear_events();
        assert!(runtime.seek_relative(&mut scene, owner, -0.25).unwrap());
        let state = runtime.state(owner).unwrap();
        assert_eq!(state.frame, 1);
        assert_eq!(state.elapsed, 0.0);
        close(state.time, 0.25);
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::Seeked]);

        // Relative seeks clamp at both clip boundaries.
        runtime.clear_events();
        assert!(runtime.seek_relative(&mut scene, owner, -100.0).unwrap());
        assert_eq!(runtime.frame(owner), Some(0));
        assert_eq!(runtime.elapsed(owner), Some(0.0));
        close(runtime.time(owner).unwrap(), 0.0);
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::Seeked]);
        assert_eq!(texture(&scene, owner), "f0");

        runtime.clear_events();
        assert!(runtime.seek_relative(&mut scene, owner, 0.0).unwrap());
        assert!(runtime.events().is_empty());

        runtime.clear_events();
        assert!(runtime.seek_relative(&mut scene, owner, 100.0).unwrap());
        let end = runtime.state(owner).unwrap();
        assert_eq!(end.frame, 3);
        assert!(end.time < 1.0);
        assert!(end.time > 0.999);
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::Seeked]);
        assert_eq!(texture(&scene, owner), "f3");

        // The relative offset is measured from the fractional current time.
        runtime.clear_events();
        assert!(runtime.seek_relative(&mut scene, owner, -0.125).unwrap());
        let back = runtime.state(owner).unwrap();
        assert_eq!(back.frame, 3);
        close(back.elapsed, 0.125);
        close(back.time, 0.875);
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::Seeked]);
        assert_eq!(texture(&scene, owner), "f3");

        // Status is preserved and the next step continues from the new time.
        runtime.play(&mut scene, owner).unwrap();
        runtime.clear_events();
        assert!(runtime.seek_relative(&mut scene, owner, -0.5).unwrap());
        let playing = runtime.state(owner).unwrap();
        assert_eq!(playing.frame, 1);
        close(playing.time, 0.375);
        assert_eq!(playing.status, VideoPlaybackStatus::Playing);
        runtime.pause(owner);
        runtime.clear_events();
        assert!(runtime.seek_relative(&mut scene, owner, 0.25).unwrap());
        let paused = runtime.state(owner).unwrap();
        assert_eq!(paused.frame, 2);
        close(paused.time, 0.625);
        assert_eq!(paused.status, VideoPlaybackStatus::Paused);
        assert_eq!(kinds(runtime.events()), vec![VideoEventKind::Seeked]);

        // Nonfinite offsets are rejected before any state changes.
        let before = runtime.state(owner).unwrap();
        for seconds in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(runtime.seek_relative(&mut scene, owner, seconds).is_err());
            assert_eq!(runtime.state(owner).unwrap(), before);
        }

        let stranger = scene.spawn(None, Transform::default()).unwrap();
        assert!(!runtime.seek_relative(&mut scene, stranger, 0.5).unwrap());
        runtime.clear_events();
        assert!(
            !runtime
                .seek_relative(&mut scene, stranger, f64::NAN)
                .unwrap()
        );
        assert!(runtime.events().is_empty());
    }

    #[test]
    fn time_update_mode_is_not_checkpointed_and_restore_uses_descriptor_metadata() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut descriptor = player(&["f0", "f1", "f2", "f3"], 4.0);
        descriptor.time_update_mode = VideoTimeUpdateMode::UnscaledGameTime;
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        runtime.step(&mut scene, 0.3).unwrap();
        let before = runtime.state(owner).unwrap();
        assert_eq!(
            before.time_update_mode,
            VideoTimeUpdateMode::UnscaledGameTime
        );
        let saved = runtime
            .checkpoint(|_| Some(ObjectId("owner".into())), 4096)
            .unwrap();
        let json = saved.to_json(4096).unwrap();
        assert!(!json.contains("time_update_mode"));
        let value = serde_json::to_value(&saved).unwrap();
        assert!(value["entries"][0].get("time_update_mode").is_none());
        let decoded = SceneVideoRuntimeCheckpoint::from_json(&json, 4096).unwrap();
        assert_eq!(decoded, saved);

        // Same descriptor mode: the full state is restored.
        let mut same_scene = SceneGraph::new(4);
        let same_owner = spawn_ui(&mut same_scene);
        same_scene
            .insert_component(same_owner, descriptor.clone())
            .unwrap();
        let mut restored = SceneVideoRuntime::new(4);
        restored
            .restore(&mut same_scene, &decoded, |_| Some(same_owner))
            .unwrap();
        let state = restored.state(same_owner).unwrap();
        assert_eq!(state.frame, before.frame);
        assert_eq!(state.elapsed.to_bits(), before.elapsed.to_bits());
        assert_eq!(state.time.to_bits(), before.time.to_bits());
        assert_eq!(
            state.time_update_mode,
            VideoTimeUpdateMode::UnscaledGameTime
        );
        assert_eq!(
            restored.time_update_mode(same_owner),
            Some(VideoTimeUpdateMode::UnscaledGameTime)
        );
        assert_eq!(restored.is_looping(same_owner), Some(true));
        assert_eq!(restored.clock_time(same_owner), Some(state.time));

        // The checkpoint has no mode: restore derives it from the current
        // descriptor without disturbing the saved clock.
        let mut edited_scene = SceneGraph::new(4);
        let edited_owner = spawn_ui(&mut edited_scene);
        let mut game_time = descriptor;
        game_time.time_update_mode = VideoTimeUpdateMode::GameTime;
        edited_scene
            .insert_component(edited_owner, game_time)
            .unwrap();
        let mut edited = SceneVideoRuntime::new(4);
        edited
            .restore(&mut edited_scene, &decoded, |_| Some(edited_owner))
            .unwrap();
        let state = edited.state(edited_owner).unwrap();
        assert_eq!(state.time_update_mode, VideoTimeUpdateMode::GameTime);
        assert_eq!(state.frame, before.frame);
        assert_eq!(state.elapsed.to_bits(), before.elapsed.to_bits());
        assert_eq!(state.time.to_bits(), before.time.to_bits());
    }

    fn sheet_source(texture: &str, columns: u32, rows: u32, frame_count: u32) -> VideoSpriteSheet {
        VideoSpriteSheet {
            texture: texture.into(),
            columns,
            rows,
            frame_count,
        }
    }

    fn sheet_player(
        texture: &str,
        columns: u32,
        rows: u32,
        frame_count: u32,
        fps: f32,
    ) -> VideoPlayerElement {
        let mut descriptor = player(&[], fps);
        descriptor.sheet = Some(sheet_source(texture, columns, rows, frame_count));
        descriptor
    }

    fn uv_pair(scene: &SceneGraph, owner: NodeId) -> ([f32; 2], [f32; 2]) {
        let image = image_at(scene, owner);
        (image.uv_min, image.uv_max)
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers sheet serde, precedence and every validation boundary"
    )]
    fn video_sprite_sheet_serde_and_validation_boundaries() {
        let minimal: VideoPlayerElement = serde_json::from_value(serde_json::json!({
            "frames_per_second": 10.0,
            "sheet": {"texture": "atlas/hero", "columns": 3, "rows": 2, "frame_count": 5}
        }))
        .unwrap();
        assert!(minimal.frames.is_empty());
        assert_eq!(minimal.sheet, Some(sheet_source("atlas/hero", 3, 2, 5)));
        assert!(minimal.valid());
        assert_eq!(minimal.frame_count(), 5);
        assert_eq!(minimal.duration_seconds(), 0.5);
        let text = serde_json::to_string(&minimal).unwrap();
        assert!(!text.contains("\"frames\""));
        assert!(text.contains(
            "\"sheet\":{\"texture\":\"atlas/hero\",\"columns\":3,\"rows\":2,\"frame_count\":5}"
        ));

        // Legacy serialization is unchanged: no `sheet` field, `frames` stays.
        let legacy = player(&["f0", "f1"], 10.0);
        let text = serde_json::to_string(&legacy).unwrap();
        assert!(!text.contains("sheet"));
        assert!(text.contains("\"frames\":[\"f0\",\"f1\"]"));
        assert_eq!(
            serde_json::from_str::<VideoPlayerElement>(&text).unwrap(),
            legacy
        );

        // Unknown fields are rejected at both levels; sheet fields are required.
        assert!(
            serde_json::from_value::<VideoPlayerElement>(serde_json::json!({
                "frames_per_second": 10.0,
                "sheet": {"texture": "atlas/hero", "columns": 3, "rows": 2, "frame_count": 5, "extra": 1}
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<VideoPlayerElement>(serde_json::json!({
                "frames_per_second": 10.0,
                "sheet": {"texture": "atlas/hero", "columns": 3, "rows": 2}
            }))
            .is_err()
        );

        // Without a sheet the legacy frame list is required again.
        let no_frames = serde_json::from_value::<VideoPlayerElement>(serde_json::json!({
            "frames_per_second": 10.0
        }))
        .unwrap();
        assert!(no_frames.frames.is_empty());
        assert!(!no_frames.valid());

        // The sheet takes precedence: arbitrarily bad frames are ignored.
        let mut precedence = sheet_player("atlas/hero", 3, 2, 5, 10.0);
        precedence.frames =
            vec!["\u{1}".repeat(MAX_VIDEO_FRAME_KEY_BYTES + 1); MAX_VIDEO_FRAMES + 2];
        assert!(precedence.valid());
        assert_eq!(precedence.frame_count(), 5);

        // Texture key bounds mirror the legacy frame key.
        let max_texture = "x".repeat(MAX_VIDEO_FRAME_KEY_BYTES);
        assert!(sheet_source(&max_texture, 1, 1, 1).valid());
        for texture in [
            String::new(),
            "a\u{1}b".into(),
            "x".repeat(MAX_VIDEO_FRAME_KEY_BYTES + 1),
        ] {
            assert!(!sheet_source(&texture, 1, 1, 1).valid());
        }

        // Grid and frame_count bounds (`columns * rows` caps the cell count).
        for (columns, rows, frame_count) in [
            (0, 1, 1),
            (17, 1, 1),
            (1, 0, 1),
            (1, 17, 1),
            (3, 2, 0),
            (3, 2, 7),
            (16, 16, 241),
            (16, 16, 256),
            (2, 2, 5),
        ] {
            assert!(
                !sheet_source("atlas/hero", columns, rows, frame_count).valid(),
                "{columns}x{rows} f{frame_count}"
            );
        }
        assert!(sheet_source("atlas/hero", 16, 16, 240).valid());
        assert!(sheet_source("atlas/hero", 3, 2, 6).valid());
        assert!(sheet_source("atlas/hero", 1, 1, 1).valid());

        // start_frame follows the effective frame count.
        let mut boundary = sheet_player("atlas/hero", 3, 2, 5, 10.0);
        boundary.start_frame = 4;
        assert!(boundary.valid());
        boundary.start_frame = 5;
        assert!(!boundary.valid());
        boundary.sheet = None;
        boundary.frames = vec![
            "f0".into(),
            "f1".into(),
            "f2".into(),
            "f3".into(),
            "f4".into(),
        ];
        boundary.start_frame = 4;
        assert!(boundary.valid());
        boundary.start_frame = 5;
        assert!(!boundary.valid());

        // A sheet round-trips even when ignored legacy frames are retained.
        let mut both = sheet_player("atlas/hero", 3, 2, 5, 10.0);
        both.frames = vec!["unused".into()];
        assert!(both.valid());
        let text = serde_json::to_string(&both).unwrap();
        assert_eq!(
            serde_json::from_str::<VideoPlayerElement>(&text).unwrap(),
            both
        );
    }

    #[test]
    fn video_sprite_sheet_frame_uv_maps_row_major_from_top_left() {
        let grid = sheet_source("atlas/hero", 3, 2, 5);
        for (frame, uv_min, uv_max) in [
            (0usize, [0.0, 0.0], [1.0 / 3.0, 0.5]),
            (1, [1.0 / 3.0, 0.0], [2.0 / 3.0, 0.5]),
            (2, [2.0 / 3.0, 0.0], [1.0, 0.5]),
            (3, [0.0, 0.5], [1.0 / 3.0, 1.0]),
            (4, [1.0 / 3.0, 0.5], [2.0 / 3.0, 1.0]),
        ] {
            assert_eq!(grid.frame_uv(frame), Some([uv_min, uv_max]));
        }
        assert_eq!(grid.frame_uv(5), None);
        assert_eq!(grid.frame_uv(usize::MAX), None);

        // Odd grid, non-square cells and unused trailing cells.
        let odd = sheet_source("atlas/odd", 5, 3, 11);
        assert_eq!(
            odd.frame_uv(7),
            Some([[2.0 / 5.0, 1.0 / 3.0], [3.0 / 5.0, 2.0 / 3.0]])
        );
        assert_eq!(odd.frame_uv(10), Some([[0.0, 2.0 / 3.0], [1.0 / 5.0, 1.0]]));
        assert_eq!(odd.frame_uv(11), None);
        for frame in 0..odd.frame_count as usize {
            let [uv_min, uv_max] = odd.frame_uv(frame).unwrap();
            assert!(uv_min[0] < uv_max[0] && uv_min[1] < uv_max[1]);
            assert!(
                uv_min
                    .iter()
                    .chain(uv_max.iter())
                    .all(|value| (0.0..=1.0).contains(value))
            );
        }

        // 1x1 fills the whole texture; a 16x16 240-frame atlas ends at cell
        // (15, 14).
        assert_eq!(
            sheet_source("atlas/one", 1, 1, 1).frame_uv(0),
            Some([[0.0, 0.0], [1.0, 1.0]])
        );
        assert_eq!(
            sheet_source("atlas/grid", 16, 16, 240).frame_uv(239),
            Some([[15.0 / 16.0, 14.0 / 16.0], [1.0, 15.0 / 16.0]])
        );

        // Invalid descriptors produce no UVs.
        assert_eq!(sheet_source("atlas/hero", 3, 2, 7).frame_uv(0), None);
    }

    #[test]
    fn video_sheet_sync_step_seek_and_step_frames_write_texture_and_cell_uvs() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut descriptor = sheet_player("atlas/hero", 3, 2, 5, 10.0);
        descriptor.autoplay = true;
        descriptor.start_frame = 1;
        scene.insert_component(owner, descriptor).unwrap();
        let before = image_at(&scene, owner);
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();

        // Discovery sync writes frame 1's cell over the authored image.
        let image = image_at(&scene, owner);
        assert_eq!(image.texture, "atlas/hero");
        assert_eq!(
            (image.uv_min, image.uv_max),
            ([1.0 / 3.0, 0.0], [2.0 / 3.0, 0.5])
        );
        assert_eq!(image.borders, before.borders);
        assert_eq!(image.tint, before.tint);
        assert_eq!(image.aspect_fit, before.aspect_fit);
        assert_eq!(image.source_size, before.source_size);
        assert_eq!(image.aspect_ratio, before.aspect_ratio);
        assert_eq!(runtime.frame_count(owner), Some(5));
        assert_eq!(runtime.duration_seconds(owner), Some(0.5));

        runtime.step(&mut scene, 0.1).unwrap(); // frame 2
        assert_eq!(runtime.frame(owner), Some(2));
        assert_eq!(uv_pair(&scene, owner), ([2.0 / 3.0, 0.0], [1.0, 0.5]));

        runtime.step(&mut scene, 0.15).unwrap(); // frame 3, elapsed .05
        assert_eq!(runtime.frame(owner), Some(3));
        assert_eq!(uv_pair(&scene, owner), ([0.0, 0.5], [1.0 / 3.0, 1.0]));

        // Seeking by index and seconds writes the selected cell.
        runtime.seek(&mut scene, owner, 4).unwrap();
        assert_eq!(uv_pair(&scene, owner), ([1.0 / 3.0, 0.5], [2.0 / 3.0, 1.0]));
        runtime.seek_time(&mut scene, owner, 0.25).unwrap(); // frame 2
        assert_eq!(runtime.frame(owner), Some(2));
        assert_eq!(uv_pair(&scene, owner), ([2.0 / 3.0, 0.0], [1.0, 0.5]));
        runtime.seek_time(&mut scene, owner, 100.0).unwrap(); // clamps to frame 4
        assert_eq!(runtime.frame(owner), Some(4));
        assert_eq!(uv_pair(&scene, owner), ([1.0 / 3.0, 0.5], [2.0 / 3.0, 1.0]));

        // Manual stepping rewrites the cell too (wrapping and clamping).
        runtime.step_frames(&mut scene, owner, 2).unwrap(); // 4 -> 1 (wrap)
        assert_eq!(runtime.frame(owner), Some(1));
        assert_eq!(uv_pair(&scene, owner), ([1.0 / 3.0, 0.0], [2.0 / 3.0, 0.5]));
        runtime.step_frames(&mut scene, owner, -3).unwrap(); // 1 -> 3 (wrap)
        assert_eq!(runtime.frame(owner), Some(3));
        assert_eq!(uv_pair(&scene, owner), ([0.0, 0.5], [1.0 / 3.0, 1.0]));
        runtime.pause(owner);
        runtime.step(&mut scene, 1.0).unwrap();
        assert_eq!(runtime.frame(owner), Some(3));
        assert_eq!(uv_pair(&scene, owner), ([0.0, 0.5], [1.0 / 3.0, 1.0]));

        // stop rewinds to start_frame and its cell.
        runtime.stop(&mut scene, owner).unwrap();
        assert_eq!(runtime.frame(owner), Some(1));
        assert_eq!(uv_pair(&scene, owner), ([1.0 / 3.0, 0.0], [2.0 / 3.0, 0.5]));
        assert_eq!(image_at(&scene, owner).texture, "atlas/hero");
    }

    #[test]
    fn video_sheet_loop_and_non_loop_completion_hold_or_wrap_cell_uvs() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut descriptor = sheet_player("atlas/hero", 2, 2, 3, 10.0);
        descriptor.autoplay = true;
        descriptor.looping = false;
        scene.insert_component(owner, descriptor).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        assert_eq!(runtime.frame(owner), Some(0));
        // 0 -> 1 -> 2, then completion clamps to the last cell (frame_count 3).
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(runtime.frame(owner), Some(1));
        assert_eq!(uv_pair(&scene, owner), ([0.5, 0.0], [1.0, 0.5]));
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(runtime.frame(owner), Some(2));
        assert_eq!(uv_pair(&scene, owner), ([0.0, 0.5], [0.5, 1.0]));
        runtime.step(&mut scene, 0.5).unwrap();
        let state = runtime.state(owner).unwrap();
        assert_eq!(state.status, VideoPlaybackStatus::Stopped);
        assert_eq!(state.frame, 2);
        assert_eq!(uv_pair(&scene, owner), ([0.0, 0.5], [0.5, 1.0]));
        assert_eq!(
            kinds(runtime.events()).last(),
            Some(&VideoEventKind::Completed)
        );
        // Further steps leave the completed frame and cell alone.
        runtime.step(&mut scene, 1.0).unwrap();
        assert_eq!(runtime.frame(owner), Some(2));
        assert_eq!(uv_pair(&scene, owner), ([0.0, 0.5], [0.5, 1.0]));

        // Looping wraps to frame 0 and writes its cell (3 -> 0).
        let loop_owner = spawn_ui(&mut scene);
        let mut looping = sheet_player("atlas/loop", 2, 2, 3, 10.0);
        looping.autoplay = true;
        scene.insert_component(loop_owner, looping).unwrap();
        runtime.sync(&mut scene).unwrap();
        runtime.seek(&mut scene, loop_owner, 2).unwrap();
        assert_eq!(uv_pair(&scene, loop_owner), ([0.0, 0.5], [0.5, 1.0]));
        runtime.clear_events();
        runtime.step(&mut scene, 0.1).unwrap();
        assert_eq!(runtime.frame(loop_owner), Some(0));
        assert_eq!(uv_pair(&scene, loop_owner), ([0.0, 0.0], [0.5, 0.5]));
        assert_eq!(
            kinds(runtime.events()),
            vec![VideoEventKind::FrameReady, VideoEventKind::Looped]
        );
    }

    #[test]
    fn video_sheet_checkpoint_roundtrip_restores_cell_uvs_after_step_and_seek() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut descriptor = sheet_player("atlas/hero", 3, 2, 5, 10.0);
        descriptor.autoplay = true;
        descriptor.start_frame = 1;
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        runtime.step(&mut scene, 0.25).unwrap(); // frame 3, elapsed .05
        let stepped = runtime.state(owner).unwrap();
        assert_eq!(stepped.frame, 3);
        close(stepped.elapsed, 0.05);
        assert_eq!(uv_pair(&scene, owner), ([0.0, 0.5], [1.0 / 3.0, 1.0]));
        let saved = runtime
            .checkpoint(|_| Some(ObjectId("owner".into())), 4096)
            .unwrap();
        let json = saved.to_json(4096).unwrap();
        // The sheet clock uses the same checkpoint shape as legacy frames.
        assert!(json.contains("\"frames_len\":5"));
        assert!(!json.contains("uv"));
        assert!(!json.contains("\"sheet\""));
        let decoded = SceneVideoRuntimeCheckpoint::from_json(&json, 4096).unwrap();

        // Restore into a fresh authored image: the runtime re-derives both the
        // atlas texture and the saved cell's UVs from the sheet descriptor.
        let mut restored_scene = SceneGraph::new(4);
        let restored_owner = spawn_ui(&mut restored_scene);
        restored_scene
            .insert_component(restored_owner, descriptor.clone())
            .unwrap();
        assert_eq!(image_at(&restored_scene, restored_owner).texture, "ui/base");
        let mut restored = SceneVideoRuntime::new(4);
        restored
            .restore(&mut restored_scene, &decoded, |_| Some(restored_owner))
            .unwrap();
        assert_eq!(restored.state(restored_owner).unwrap().frame, 3);
        assert_eq!(
            image_at(&restored_scene, restored_owner).texture,
            "atlas/hero"
        );
        assert_eq!(
            uv_pair(&restored_scene, restored_owner),
            ([0.0, 0.5], [1.0 / 3.0, 1.0])
        );

        // Continuation stays bit-identical.
        for dt in [0.03, 0.02, 0.17] {
            runtime.step(&mut scene, dt).unwrap();
            restored.step(&mut restored_scene, dt).unwrap();
            let a = runtime.state(owner).unwrap();
            let b = restored.state(restored_owner).unwrap();
            assert_eq!(a.frame, b.frame);
            assert_eq!(a.elapsed.to_bits(), b.elapsed.to_bits());
            assert_eq!(
                image_at(&scene, owner).texture,
                image_at(&restored_scene, restored_owner).texture
            );
            assert_eq!(
                uv_pair(&scene, owner),
                uv_pair(&restored_scene, restored_owner)
            );
        }

        // A checkpoint of a seek state restores that cell as well.
        let mut seek_scene = SceneGraph::new(4);
        let seek_owner = spawn_ui(&mut seek_scene);
        seek_scene
            .insert_component(seek_owner, descriptor.clone())
            .unwrap();
        let mut seek_runtime = SceneVideoRuntime::build(&mut seek_scene, 4).unwrap();
        seek_runtime.seek(&mut seek_scene, seek_owner, 4).unwrap();
        let saved_seek = seek_runtime
            .checkpoint(|_| Some(ObjectId("seek".into())), 4096)
            .unwrap();
        let mut seek_restore_scene = SceneGraph::new(4);
        let seek_restore_owner = spawn_ui(&mut seek_restore_scene);
        seek_restore_scene
            .insert_component(seek_restore_owner, descriptor)
            .unwrap();
        let mut seek_restored = SceneVideoRuntime::new(4);
        seek_restored
            .restore(&mut seek_restore_scene, &saved_seek, |_| {
                Some(seek_restore_owner)
            })
            .unwrap();
        assert_eq!(seek_restored.frame(seek_restore_owner), Some(4));
        assert_eq!(
            image_at(&seek_restore_scene, seek_restore_owner).texture,
            "atlas/hero"
        );
        assert_eq!(
            uv_pair(&seek_restore_scene, seek_restore_owner),
            ([1.0 / 3.0, 0.5], [2.0 / 3.0, 1.0])
        );
    }

    #[test]
    fn legacy_frame_playback_leaves_authored_uv_fields_untouched() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let descriptor = player(&["f0", "f1", "f2"], 10.0);
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let authored = image_at(&scene, owner);
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        let check = |scene: &SceneGraph| {
            let image = image_at(scene, owner);
            assert_eq!(image.uv_min, authored.uv_min);
            assert_eq!(image.uv_max, authored.uv_max);
            assert_eq!(image.borders, authored.borders);
            assert_eq!(image.tint, authored.tint);
        };
        check(&scene);
        runtime.step(&mut scene, 0.1).unwrap();
        check(&scene);
        runtime.seek(&mut scene, owner, 2).unwrap();
        check(&scene);
        runtime.seek_time(&mut scene, owner, 0.05).unwrap();
        check(&scene);
        runtime.step_frames(&mut scene, owner, 1).unwrap();
        check(&scene);
        runtime.stop(&mut scene, owner).unwrap();
        check(&scene);

        let saved = runtime
            .checkpoint(|_| Some(ObjectId("legacy".into())), 4096)
            .unwrap();
        let mut restored_scene = SceneGraph::new(4);
        let restored_owner = spawn_ui(&mut restored_scene);
        restored_scene
            .insert_component(restored_owner, descriptor)
            .unwrap();
        let authored_restored = image_at(&restored_scene, restored_owner);
        let mut restored = SceneVideoRuntime::new(4);
        restored
            .restore(&mut restored_scene, &saved, |_| Some(restored_owner))
            .unwrap();
        let image = image_at(&restored_scene, restored_owner);
        assert_eq!(image.uv_min, authored_restored.uv_min);
        assert_eq!(image.uv_max, authored_restored.uv_max);
    }

    #[test]
    fn snapshot_matches_layout_accepts_video_managed_texture_and_sheet_cell_uvs() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut descriptor = sheet_player("atlas/hero", 3, 2, 5, 10.0);
        descriptor.aspect_ratio = VideoAspectRatio::FitInside;
        descriptor.source_size = Some([320.0, 180.0]);
        scene.insert_component(owner, descriptor).unwrap();
        let admitted = crate::extract_scene_ui(&scene, [100.0, 100.0], 8).unwrap();
        let mut ui = crate::SceneUiRuntime::new(8);
        ui.refresh(&scene, [100.0, 100.0]).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        runtime.step(&mut scene, 0.15).unwrap(); // frame 1
        ui.refresh(&scene, [100.0, 100.0]).unwrap();
        let live = ui.snapshot().unwrap().elements[0].image.clone().unwrap();
        assert_eq!(live.texture, "atlas/hero");
        assert_eq!(
            (live.uv_min, live.uv_max),
            ([1.0 / 3.0, 0.0], [2.0 / 3.0, 0.5])
        );
        assert_eq!(live.aspect_fit, Some(UiImageAspectFit::FitInside));
        assert_ne!(ui.snapshot().unwrap(), &admitted);
        assert!(ui.snapshot_matches_layout(&admitted));

        // A real authored-field change is still detected.
        scene
            .component_mut::<UiImage>(owner)
            .unwrap()
            .unwrap()
            .borders[0] = 9.0;
        ui.refresh(&scene, [100.0, 100.0]).unwrap();
        assert!(!ui.snapshot_matches_layout(&admitted));

        // Legacy frame-list players ignore their runtime-written texture too.
        let mut legacy_scene = SceneGraph::new(4);
        let legacy_owner = spawn_ui(&mut legacy_scene);
        legacy_scene
            .insert_component(legacy_owner, player(&["f0", "f1"], 10.0))
            .unwrap();
        let legacy_admitted = crate::extract_scene_ui(&legacy_scene, [100.0, 100.0], 8).unwrap();
        let mut legacy_ui = crate::SceneUiRuntime::new(8);
        legacy_ui.refresh(&legacy_scene, [100.0, 100.0]).unwrap();
        let mut legacy_runtime = SceneVideoRuntime::build(&mut legacy_scene, 4).unwrap();
        legacy_runtime.step(&mut legacy_scene, 0.1).unwrap();
        legacy_ui.refresh(&legacy_scene, [100.0, 100.0]).unwrap();
        assert_ne!(legacy_ui.snapshot().unwrap(), &legacy_admitted);
        assert!(legacy_ui.snapshot_matches_layout(&legacy_admitted));

        // Legacy playback leaves UVs alone, so a UV edit remains a real change.
        legacy_scene
            .component_mut::<UiImage>(legacy_owner)
            .unwrap()
            .unwrap()
            .uv_min = [0.2, 0.3];
        legacy_ui.refresh(&legacy_scene, [100.0, 100.0]).unwrap();
        assert!(!legacy_ui.snapshot_matches_layout(&legacy_admitted));
    }

    #[test]
    fn video_sheet_unchanged_sync_does_not_bump_the_image_revision() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let descriptor = sheet_player("atlas/hero", 3, 2, 5, 10.0);
        scene.insert_component(owner, descriptor).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        let revision = scene.component_revision::<UiImage>(owner).unwrap();
        runtime.sync(&mut scene).unwrap();
        runtime.sync(&mut scene).unwrap();
        assert_eq!(
            scene.component_revision::<UiImage>(owner).unwrap(),
            revision
        );
        runtime.seek(&mut scene, owner, 1).unwrap();
        assert_ne!(
            scene.component_revision::<UiImage>(owner).unwrap(),
            revision
        );
        let moved = scene.component_revision::<UiImage>(owner).unwrap();
        runtime.seek(&mut scene, owner, 1).unwrap();
        assert_eq!(scene.component_revision::<UiImage>(owner).unwrap(), moved);
    }

    #[test]
    fn ui_checkpoint_carries_sheet_runtime_uv_and_refresh_rederives_it() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut descriptor = sheet_player("atlas/hero", 3, 2, 5, 10.0);
        descriptor.autoplay = true;
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        runtime.step(&mut scene, 0.15).unwrap(); // frame 1
        let mut ui = crate::SceneUiRuntime::new(8);
        ui.refresh(&scene, [100.0, 100.0]).unwrap();
        let saved = ui
            .checkpoint(|_| Some(ObjectId("owner".into())), 65536)
            .unwrap();
        let json = saved.to_json(65536).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        // The accepted snapshot stores the runtime-written sheet image, UVs
        // included; that image is valid checkpoint data.
        assert_eq!(value["elements"][0]["image"]["texture"], "atlas/hero");
        assert!(
            (value["elements"][0]["image"]["uv_min"][0].as_f64().unwrap() - 1.0 / 3.0).abs() < 1e-6
        );
        assert_eq!(value["elements"][0]["image"]["uv_max"][1], 0.5);
        let decoded = crate::SceneUiCheckpoint::from_json(&json, 65536).unwrap();
        let restored = decoded.prepare(&scene, |_| Some(owner), 8, 65536).unwrap();
        let image = restored.snapshot().unwrap().elements[0]
            .image
            .as_ref()
            .unwrap();
        assert_eq!(image.texture, "atlas/hero");
        assert_eq!(
            (image.uv_min, image.uv_max),
            ([1.0 / 3.0, 0.0], [2.0 / 3.0, 0.5])
        );

        // Restoring the video runtime re-derives the same cell from the sheet
        // descriptor, and a fresh refresh agrees with the restored snapshot.
        let saved_video = runtime
            .checkpoint(|_| Some(ObjectId("owner".into())), 4096)
            .unwrap();
        let mut restored_scene = SceneGraph::new(4);
        let restored_owner = spawn_ui(&mut restored_scene);
        restored_scene
            .insert_component(restored_owner, descriptor)
            .unwrap();
        let mut restored_video = SceneVideoRuntime::new(4);
        restored_video
            .restore(&mut restored_scene, &saved_video, |_| Some(restored_owner))
            .unwrap();
        assert_eq!(
            uv_pair(&restored_scene, restored_owner),
            ([1.0 / 3.0, 0.0], [2.0 / 3.0, 0.5])
        );
        let mut refreshed_ui = crate::SceneUiRuntime::new(8);
        refreshed_ui
            .refresh(&restored_scene, [100.0, 100.0])
            .unwrap();
        let refreshed = refreshed_ui.snapshot().unwrap().elements[0]
            .image
            .as_ref()
            .unwrap();
        assert_eq!(
            (refreshed.uv_min, refreshed.uv_max),
            ([1.0 / 3.0, 0.0], [2.0 / 3.0, 0.5])
        );
    }

    #[test]
    fn render_mode_and_time_reference_metadata_enums_serde_and_unknown_rejection() {
        assert_eq!(VideoRenderMode::default(), VideoRenderMode::ApiOnly);
        assert_eq!(VideoTimeReference::default(), VideoTimeReference::Freerun);
        for (name, mode) in [
            ("api_only", VideoRenderMode::ApiOnly),
            ("render_texture", VideoRenderMode::RenderTexture),
            ("material_override", VideoRenderMode::MaterialOverride),
            ("camera_far_plane", VideoRenderMode::CameraFarPlane),
            ("camera_near_plane", VideoRenderMode::CameraNearPlane),
        ] {
            let parsed: VideoRenderMode = serde_json::from_value(serde_json::json!(name)).unwrap();
            assert_eq!(parsed, mode);
            assert_eq!(serde_json::to_value(mode).unwrap(), serde_json::json!(name));
        }
        for bad in [
            serde_json::json!("api"),
            serde_json::json!("APIOnly"),
            serde_json::json!("RenderTexture"),
            serde_json::json!("camera_near"),
            serde_json::json!(0),
            serde_json::json!(null),
        ] {
            assert!(
                serde_json::from_value::<VideoRenderMode>(bad.clone()).is_err(),
                "render_mode accepted {bad}"
            );
        }
        for (name, reference) in [
            ("freerun", VideoTimeReference::Freerun),
            ("internal_time", VideoTimeReference::InternalTime),
            ("external_time", VideoTimeReference::ExternalTime),
        ] {
            let parsed: VideoTimeReference =
                serde_json::from_value(serde_json::json!(name)).unwrap();
            assert_eq!(parsed, reference);
            assert_eq!(
                serde_json::to_value(reference).unwrap(),
                serde_json::json!(name)
            );
        }
        for bad in [
            serde_json::json!("external"),
            serde_json::json!("Freerun"),
            serde_json::json!("internal"),
            serde_json::json!(1),
            serde_json::json!(null),
        ] {
            assert!(
                serde_json::from_value::<VideoTimeReference>(bad.clone()).is_err(),
                "time_reference accepted {bad}"
            );
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers legacy JSON, every metadata enum value, validation and unknown fields"
    )]
    fn video_metadata_descriptor_legacy_defaults_enum_roundtrip_and_validation() {
        let legacy = r#"{"frames":["ui/f0","ui/f1"],"frames_per_second":10.0,"playback_speed":1.0,"loop":true,"autoplay":false,"start_frame":0}"#;
        let descriptor: VideoPlayerElement = serde_json::from_str(legacy).unwrap();
        assert!(descriptor.valid());
        assert_eq!(descriptor.render_mode, VideoRenderMode::ApiOnly);
        assert_eq!(descriptor.time_reference, VideoTimeReference::Freerun);
        assert!(!descriptor.wait_for_first_frame);
        assert!(descriptor.skip_on_drop);
        assert_eq!(serde_json::to_string(&descriptor).unwrap(), legacy);

        // Spelling every default explicitly is still canonical legacy JSON.
        let explicit: VideoPlayerElement = serde_json::from_value(serde_json::json!({
            "frames": ["ui/f0", "ui/f1"],
            "frames_per_second": 10.0,
            "render_mode": "api_only",
            "time_reference": "freerun",
            "wait_for_first_frame": false,
            "skip_on_drop": true,
        }))
        .unwrap();
        assert_eq!(serde_json::to_string(&explicit).unwrap(), legacy);

        for (name, mode) in [
            ("api_only", VideoRenderMode::ApiOnly),
            ("render_texture", VideoRenderMode::RenderTexture),
            ("material_override", VideoRenderMode::MaterialOverride),
            ("camera_far_plane", VideoRenderMode::CameraFarPlane),
            ("camera_near_plane", VideoRenderMode::CameraNearPlane),
        ] {
            let parsed: VideoPlayerElement = serde_json::from_value(serde_json::json!({
                "frames": ["ui/f0"],
                "frames_per_second": 10.0,
                "render_mode": name,
            }))
            .unwrap();
            assert!(parsed.valid());
            assert_eq!(parsed.render_mode, mode);
            let encoded = serde_json::to_value(&parsed).unwrap();
            if mode == VideoRenderMode::ApiOnly {
                assert!(encoded.get("render_mode").is_none());
            } else {
                assert_eq!(encoded["render_mode"], name);
                assert_eq!(
                    serde_json::from_value::<VideoPlayerElement>(encoded).unwrap(),
                    parsed
                );
            }
        }
        for (name, reference) in [
            ("freerun", VideoTimeReference::Freerun),
            ("internal_time", VideoTimeReference::InternalTime),
            ("external_time", VideoTimeReference::ExternalTime),
        ] {
            let parsed: VideoPlayerElement = serde_json::from_value(serde_json::json!({
                "frames": ["ui/f0"],
                "frames_per_second": 10.0,
                "time_reference": name,
            }))
            .unwrap();
            assert!(parsed.valid());
            assert_eq!(parsed.time_reference, reference);
            let encoded = serde_json::to_value(&parsed).unwrap();
            if reference == VideoTimeReference::Freerun {
                assert!(encoded.get("time_reference").is_none());
            } else {
                assert_eq!(encoded["time_reference"], name);
                assert_eq!(
                    serde_json::from_value::<VideoPlayerElement>(encoded).unwrap(),
                    parsed
                );
            }
        }

        let mut full = player(&["ui/f0"], 10.0);
        full.render_mode = VideoRenderMode::MaterialOverride;
        full.time_reference = VideoTimeReference::ExternalTime;
        full.wait_for_first_frame = true;
        full.skip_on_drop = false;
        assert!(full.valid());
        let text = serde_json::to_string(&full).unwrap();
        assert!(text.contains("\"render_mode\":\"material_override\""));
        assert!(text.contains("\"time_reference\":\"external_time\""));
        assert!(text.contains("\"wait_for_first_frame\":true"));
        assert!(text.contains("\"skip_on_drop\":false"));
        assert_eq!(
            serde_json::from_str::<VideoPlayerElement>(&text).unwrap(),
            full
        );

        // Metadata does not bypass the existing descriptor validation.
        full.frames_per_second = 0.0;
        assert!(!full.valid());

        for (key, value) in [
            ("render_mode", serde_json::json!("camera")),
            ("render_mode", serde_json::json!("RenderTexture")),
            ("time_reference", serde_json::json!("dsp_time")),
            ("wait_for_first_frame", serde_json::json!("true")),
            ("skip_on_drop", serde_json::json!(1)),
        ] {
            let mut candidate = serde_json::json!({
                "frames": ["ui/f0"],
                "frames_per_second": 10.0,
            });
            candidate[key] = value;
            assert!(
                serde_json::from_value::<VideoPlayerElement>(candidate).is_err(),
                "invalid {key} metadata accepted"
            );
        }
        for key in [
            "renderMode",
            "timeReference",
            "waitForFirstFrame",
            "skipOnDrop",
        ] {
            let mut candidate = serde_json::json!({
                "frames": ["ui/f0"],
                "frames_per_second": 10.0,
            });
            candidate[key] = serde_json::json!(false);
            assert!(
                serde_json::from_value::<VideoPlayerElement>(candidate).is_err(),
                "unknown metadata key {key} accepted"
            );
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers all metadata combinations, state/getter sync and metadata-only clock"
    )]
    fn video_metadata_state_getters_sync_and_metadata_only_clock() {
        fn trace(
            render_mode: VideoRenderMode,
            time_reference: VideoTimeReference,
            wait_for_first_frame: bool,
            skip_on_drop: bool,
        ) -> VideoPlayerState {
            let mut scene = SceneGraph::new(4);
            let owner = spawn_ui(&mut scene);
            let mut descriptor = player(&["f0", "f1", "f2", "f3"], 4.0);
            descriptor.render_mode = render_mode;
            descriptor.time_reference = time_reference;
            descriptor.wait_for_first_frame = wait_for_first_frame;
            descriptor.skip_on_drop = skip_on_drop;
            scene.insert_component(owner, descriptor).unwrap();
            let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
            // `wait_for_first_frame = true` never defers the discovery picture.
            assert_eq!(texture(&scene, owner), "f0");
            let state = runtime.state(owner).unwrap();
            assert_eq!(state.render_mode, render_mode);
            assert_eq!(state.time_reference, time_reference);
            assert_eq!(state.wait_for_first_frame, wait_for_first_frame);
            assert_eq!(state.skip_on_drop, skip_on_drop);
            assert_eq!(runtime.render_mode(owner), Some(render_mode));
            assert_eq!(runtime.time_reference(owner), Some(time_reference));
            assert_eq!(
                runtime.wait_for_first_frame(owner),
                Some(wait_for_first_frame)
            );
            assert_eq!(runtime.skip_on_drop(owner), Some(skip_on_drop));
            assert_eq!(runtime.states().next().unwrap(), state);
            for dt in [0.03, 0.07, 0.11, 0.4, 0.05] {
                runtime.step(&mut scene, dt).unwrap();
            }
            // The 0.4 s step spans two frame durations (fps 4): the fixed-step
            // clock jumps 0 -> 2 even when `skip_on_drop = false`.
            assert_eq!(runtime.frame(owner), Some(2));
            assert_eq!(texture(&scene, owner), "f2");
            let state = runtime.state(owner).unwrap();
            assert_eq!(state.render_mode, render_mode);
            assert_eq!(state.time_reference, time_reference);
            assert_eq!(state.wait_for_first_frame, wait_for_first_frame);
            assert_eq!(state.skip_on_drop, skip_on_drop);
            state
        }

        let baseline = trace(
            VideoRenderMode::ApiOnly,
            VideoTimeReference::Freerun,
            false,
            true,
        );
        let mut checked = 0;
        for render_mode in [
            VideoRenderMode::ApiOnly,
            VideoRenderMode::RenderTexture,
            VideoRenderMode::MaterialOverride,
            VideoRenderMode::CameraFarPlane,
            VideoRenderMode::CameraNearPlane,
        ] {
            for time_reference in [
                VideoTimeReference::Freerun,
                VideoTimeReference::InternalTime,
                VideoTimeReference::ExternalTime,
            ] {
                for wait_for_first_frame in [false, true] {
                    for skip_on_drop in [false, true] {
                        let state = trace(
                            render_mode,
                            time_reference,
                            wait_for_first_frame,
                            skip_on_drop,
                        );
                        assert_eq!(state.frame, baseline.frame);
                        assert_eq!(state.elapsed.to_bits(), baseline.elapsed.to_bits());
                        assert_eq!(state.time.to_bits(), baseline.time.to_bits());
                        assert_eq!(state.status, baseline.status);
                        checked += 1;
                    }
                }
            }
        }
        assert_eq!(checked, 60);

        // A metadata edit is reconciled on sync without moving the clock or
        // recording an event; getters/state reflect the new descriptor.
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        scene
            .insert_component(owner, player(&["f0", "f1", "f2"], 10.0))
            .unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        runtime.step(&mut scene, 0.1).unwrap();
        runtime.clear_events();
        let before = runtime.state(owner).unwrap();
        let mut edited = player(&["f0", "f1", "f2"], 10.0);
        edited.render_mode = VideoRenderMode::CameraNearPlane;
        edited.time_reference = VideoTimeReference::ExternalTime;
        edited.wait_for_first_frame = true;
        edited.skip_on_drop = false;
        scene.insert_component(owner, edited).unwrap();
        runtime.sync(&mut scene).unwrap();
        let after = runtime.state(owner).unwrap();
        assert_eq!(after.render_mode, VideoRenderMode::CameraNearPlane);
        assert_eq!(after.time_reference, VideoTimeReference::ExternalTime);
        assert!(after.wait_for_first_frame);
        assert!(!after.skip_on_drop);
        assert_eq!(
            runtime.render_mode(owner),
            Some(VideoRenderMode::CameraNearPlane)
        );
        assert_eq!(
            runtime.time_reference(owner),
            Some(VideoTimeReference::ExternalTime)
        );
        assert_eq!(runtime.wait_for_first_frame(owner), Some(true));
        assert_eq!(runtime.skip_on_drop(owner), Some(false));
        assert_eq!(after.frame, before.frame);
        assert_eq!(after.elapsed.to_bits(), before.elapsed.to_bits());
        assert_eq!(after.status, before.status);
        assert_eq!(after.time.to_bits(), before.time.to_bits());
        assert!(runtime.events().is_empty());

        // A step reconciles metadata edits too.
        let mut stepped = player(&["f0", "f1", "f2"], 10.0);
        stepped.render_mode = VideoRenderMode::RenderTexture;
        stepped.time_reference = VideoTimeReference::InternalTime;
        stepped.wait_for_first_frame = true;
        stepped.skip_on_drop = false;
        scene.insert_component(owner, stepped).unwrap();
        runtime.step(&mut scene, 0.0).unwrap();
        let stepped_state = runtime.state(owner).unwrap();
        assert_eq!(stepped_state.render_mode, VideoRenderMode::RenderTexture);
        assert_eq!(
            stepped_state.time_reference,
            VideoTimeReference::InternalTime
        );
        assert!(stepped_state.wait_for_first_frame);
        assert!(!stepped_state.skip_on_drop);

        let stranger = scene.spawn(None, Transform::default()).unwrap();
        assert_eq!(runtime.render_mode(stranger), None);
        assert_eq!(runtime.time_reference(stranger), None);
        assert_eq!(runtime.wait_for_first_frame(stranger), None);
        assert_eq!(runtime.skip_on_drop(stranger), None);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers metadata absence in checkpoints and descriptor-derived restore"
    )]
    fn video_metadata_is_not_checkpointed_and_restore_derives_it_from_descriptor() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        let mut descriptor = player(&["f0", "f1", "f2", "f3"], 4.0);
        descriptor.render_mode = VideoRenderMode::MaterialOverride;
        descriptor.time_reference = VideoTimeReference::ExternalTime;
        descriptor.wait_for_first_frame = true;
        descriptor.skip_on_drop = false;
        descriptor.audio_output_mode = VideoAudioOutputMode::Direct;
        descriptor.audio_track_count = 3;
        descriptor.controlled_audio_track_count = 3;
        descriptor.controlled_audio_tracks = vec![2, 0];
        descriptor.mute = true;
        descriptor.volume = 0.25;
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        runtime.step(&mut scene, 0.3).unwrap();
        let before = runtime.state(owner).unwrap();
        assert_eq!(before.render_mode, VideoRenderMode::MaterialOverride);
        assert_eq!(before.time_reference, VideoTimeReference::ExternalTime);
        assert!(before.wait_for_first_frame);
        assert!(!before.skip_on_drop);
        assert_eq!(before.audio_output_mode, VideoAudioOutputMode::Direct);
        assert_eq!(before.audio_track_count, 3);
        assert_eq!(before.controlled_audio_track_count, 3);
        assert_eq!(before.controlled_audio_tracks, vec![2, 0]);
        assert!(before.mute);
        assert_eq!(before.volume, 0.25);

        let saved = runtime
            .checkpoint(|_| Some(ObjectId("owner".into())), 4096)
            .unwrap();
        let json = saved.to_json(4096).unwrap();
        let value = serde_json::to_value(&saved).unwrap();
        for key in [
            "time_update_mode",
            "render_mode",
            "time_reference",
            "wait_for_first_frame",
            "skip_on_drop",
            "audio_output_mode",
            "audio_track_count",
            "controlled_audio_track_count",
            "controlled_audio_tracks",
            "mute",
            "volume",
        ] {
            assert!(
                !json.contains(key),
                "{key} must not be serialized in the video checkpoint"
            );
            assert!(
                value["entries"][0].get(key).is_none(),
                "{key} must not be a checkpoint field"
            );
        }
        let decoded = SceneVideoRuntimeCheckpoint::from_json(&json, 4096).unwrap();
        assert_eq!(decoded, saved);
        let mut with_audio = value.clone();
        with_audio["entries"][0]["audio_output_mode"] = serde_json::json!("direct");
        assert!(
            SceneVideoRuntimeCheckpoint::from_json(&with_audio.to_string(), 4096).is_err(),
            "audio metadata must not be an accepted checkpoint field"
        );

        // Same descriptor: the saved clock is restored and metadata is derived
        // from that descriptor again.
        let mut same_scene = SceneGraph::new(4);
        let same_owner = spawn_ui(&mut same_scene);
        same_scene
            .insert_component(same_owner, descriptor.clone())
            .unwrap();
        let mut restored = SceneVideoRuntime::new(4);
        restored
            .restore(&mut same_scene, &decoded, |_| Some(same_owner))
            .unwrap();
        let state = restored.state(same_owner).unwrap();
        assert_eq!(state.frame, before.frame);
        assert_eq!(state.elapsed.to_bits(), before.elapsed.to_bits());
        assert_eq!(state.time.to_bits(), before.time.to_bits());
        assert_eq!(state.render_mode, VideoRenderMode::MaterialOverride);
        assert_eq!(state.time_reference, VideoTimeReference::ExternalTime);
        assert!(state.wait_for_first_frame);
        assert!(!state.skip_on_drop);
        assert_eq!(state.audio_output_mode, VideoAudioOutputMode::Direct);
        assert_eq!(state.audio_track_count, 3);
        assert_eq!(state.controlled_audio_track_count, 3);
        assert_eq!(state.controlled_audio_tracks, vec![2, 0]);
        assert!(state.mute);
        assert_eq!(state.volume, 0.25);
        assert_eq!(
            restored.render_mode(same_owner),
            Some(VideoRenderMode::MaterialOverride)
        );
        assert_eq!(
            restored.time_reference(same_owner),
            Some(VideoTimeReference::ExternalTime)
        );
        assert_eq!(restored.wait_for_first_frame(same_owner), Some(true));
        assert_eq!(restored.skip_on_drop(same_owner), Some(false));
        assert_eq!(
            restored.audio_output_mode(same_owner),
            Some(VideoAudioOutputMode::Direct)
        );
        assert_eq!(restored.audio_track_count(same_owner), Some(3));
        assert_eq!(restored.controlled_audio_track_count(same_owner), Some(3));
        assert_eq!(
            restored.controlled_audio_tracks(same_owner),
            Some([2u16, 0].as_slice())
        );
        assert_eq!(restored.controlled_audio_track(same_owner, 0), Some(2));
        assert_eq!(restored.controlled_audio_track(same_owner, 1), Some(0));
        assert_eq!(restored.controlled_audio_track(same_owner, 2), Some(2));
        assert_eq!(restored.controlled_audio_track(same_owner, 3), None);
        assert_eq!(restored.mute(same_owner), Some(true));
        assert_eq!(restored.volume(same_owner), Some(0.25));

        // The checkpoint stores no metadata: restore takes the edited
        // descriptor's values without disturbing the saved clock.
        let mut edited_scene = SceneGraph::new(4);
        let edited_owner = spawn_ui(&mut edited_scene);
        let mut edited = descriptor;
        edited.render_mode = VideoRenderMode::CameraNearPlane;
        edited.time_reference = VideoTimeReference::InternalTime;
        edited.wait_for_first_frame = false;
        edited.skip_on_drop = true;
        edited.audio_output_mode = VideoAudioOutputMode::AudioSource;
        edited.audio_track_count = 1;
        edited.controlled_audio_track_count = 1;
        edited.controlled_audio_tracks = vec![0];
        edited.mute = false;
        edited.volume = 1.0;
        edited_scene.insert_component(edited_owner, edited).unwrap();
        let mut changed = SceneVideoRuntime::new(4);
        changed
            .restore(&mut edited_scene, &decoded, |_| Some(edited_owner))
            .unwrap();
        let state = changed.state(edited_owner).unwrap();
        assert_eq!(state.render_mode, VideoRenderMode::CameraNearPlane);
        assert_eq!(state.time_reference, VideoTimeReference::InternalTime);
        assert!(!state.wait_for_first_frame);
        assert!(state.skip_on_drop);
        assert_eq!(state.audio_output_mode, VideoAudioOutputMode::AudioSource);
        assert_eq!(state.audio_track_count, 1);
        assert_eq!(state.controlled_audio_track_count, 1);
        assert_eq!(state.controlled_audio_tracks, vec![0]);
        assert!(!state.mute);
        assert_eq!(state.volume, 1.0);
        assert_eq!(
            changed.audio_output_mode(edited_owner),
            Some(VideoAudioOutputMode::AudioSource)
        );
        assert_eq!(changed.audio_track_count(edited_owner), Some(1));
        assert_eq!(changed.controlled_audio_track_count(edited_owner), Some(1));
        assert_eq!(
            changed.controlled_audio_tracks(edited_owner),
            Some([0u16].as_slice())
        );
        assert_eq!(changed.controlled_audio_track(edited_owner, 0), Some(0));
        assert_eq!(changed.controlled_audio_track(edited_owner, 1), None);
        assert_eq!(changed.mute(edited_owner), Some(false));
        assert_eq!(changed.volume(edited_owner), Some(1.0));
        assert_eq!(state.frame, before.frame);
        assert_eq!(state.elapsed.to_bits(), before.elapsed.to_bits());
        assert_eq!(state.time.to_bits(), before.time.to_bits());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers audio defaults, enum spellings, legacy JSON and unknown/wrong fields"
    )]
    fn video_audio_metadata_defaults_serde_validation_and_legacy_json() {
        assert_eq!(VideoAudioOutputMode::default(), VideoAudioOutputMode::None);
        let legacy = r#"{"frames":["ui/f0","ui/f1"],"frames_per_second":10.0,"playback_speed":1.0,"loop":true,"autoplay":false,"start_frame":0}"#;
        let descriptor: VideoPlayerElement = serde_json::from_str(legacy).unwrap();
        assert!(descriptor.valid());
        assert_eq!(descriptor.audio_output_mode, VideoAudioOutputMode::None);
        assert_eq!(descriptor.audio_track_count, 0);
        assert_eq!(descriptor.controlled_audio_track_count, 0);
        assert!(descriptor.controlled_audio_tracks.is_empty());
        assert!(!descriptor.mute);
        assert_eq!(descriptor.volume, 1.0);
        assert_eq!(serde_json::to_string(&descriptor).unwrap(), legacy);
        let encoded = serde_json::to_value(&descriptor).unwrap();
        for key in [
            "audio_output_mode",
            "audio_track_count",
            "controlled_audio_track_count",
            "controlled_audio_tracks",
            "mute",
            "volume",
        ] {
            assert!(encoded.get(key).is_none(), "default {key} must be omitted");
        }

        // Spelling every audio default explicitly is still canonical legacy JSON.
        let explicit: VideoPlayerElement = serde_json::from_value(serde_json::json!({
            "frames": ["ui/f0", "ui/f1"],
            "frames_per_second": 10.0,
            "audio_output_mode": "none",
            "audio_track_count": 0,
            "controlled_audio_track_count": 0,
            "controlled_audio_tracks": [],
            "mute": false,
            "volume": 1.0,
        }))
        .unwrap();
        assert!(explicit.valid());
        assert_eq!(serde_json::to_string(&explicit).unwrap(), legacy);

        for (name, mode) in [
            ("none", VideoAudioOutputMode::None),
            ("audio_source", VideoAudioOutputMode::AudioSource),
            ("direct", VideoAudioOutputMode::Direct),
        ] {
            let parsed: VideoPlayerElement = serde_json::from_value(serde_json::json!({
                "frames": ["ui/f0"],
                "frames_per_second": 10.0,
                "audio_output_mode": name,
            }))
            .unwrap();
            assert!(parsed.valid());
            assert_eq!(parsed.audio_output_mode, mode);
            let encoded = serde_json::to_value(&parsed).unwrap();
            if mode == VideoAudioOutputMode::None {
                assert!(encoded.get("audio_output_mode").is_none());
            } else {
                assert_eq!(encoded["audio_output_mode"], name);
                assert_eq!(
                    serde_json::from_value::<VideoPlayerElement>(encoded).unwrap(),
                    parsed
                );
            }
        }
        for bad in [
            serde_json::json!("AudioSource"),
            serde_json::json!("audioSource"),
            serde_json::json!("source"),
            serde_json::json!("Direct"),
            serde_json::json!(0),
            serde_json::json!(null),
        ] {
            let candidate = serde_json::json!({
                "frames": ["ui/f0"],
                "frames_per_second": 10.0,
                "audio_output_mode": bad,
            });
            assert!(
                serde_json::from_value::<VideoPlayerElement>(candidate).is_err(),
                "invalid audio_output_mode accepted"
            );
        }

        // Non-default audio metadata serializes and round-trips.
        let mut full = player(&["ui/f0", "ui/f1"], 10.0);
        full.audio_output_mode = VideoAudioOutputMode::Direct;
        full.audio_track_count = 2;
        full.controlled_audio_track_count = 2;
        full.controlled_audio_tracks = vec![1, 0];
        full.mute = true;
        full.volume = 0.25;
        assert!(full.valid());
        let text = serde_json::to_string(&full).unwrap();
        assert!(text.contains("\"audio_output_mode\":\"direct\""));
        assert!(text.contains("\"audio_track_count\":2"));
        assert!(text.contains("\"controlled_audio_track_count\":2"));
        assert!(text.contains("\"controlled_audio_tracks\":[1,0]"));
        assert!(text.contains("\"mute\":true"));
        assert!(text.contains("\"volume\":0.25"));
        assert_eq!(
            serde_json::from_str::<VideoPlayerElement>(&text).unwrap(),
            full
        );

        for key in [
            "audioOutputMode",
            "audioTrackCount",
            "controlledAudioTrackCount",
            "controlledAudioTracks",
        ] {
            let mut candidate = serde_json::json!({
                "frames": ["ui/f0"],
                "frames_per_second": 10.0,
            });
            candidate[key] = serde_json::json!(false);
            assert!(
                serde_json::from_value::<VideoPlayerElement>(candidate).is_err(),
                "unknown audio metadata key {key} accepted"
            );
        }
        for (key, value) in [
            ("audio_output_mode", serde_json::json!(1)),
            ("audio_track_count", serde_json::json!(-1)),
            ("audio_track_count", serde_json::json!(1.5)),
            ("controlled_audio_track_count", serde_json::json!("1")),
            ("controlled_audio_tracks", serde_json::json!(1)),
            ("mute", serde_json::json!(1)),
            ("volume", serde_json::json!("1")),
        ] {
            let mut candidate = serde_json::json!({
                "frames": ["ui/f0"],
                "frames_per_second": 10.0,
            });
            candidate[key] = value;
            assert!(
                serde_json::from_value::<VideoPlayerElement>(candidate).is_err(),
                "invalid {key} audio metadata accepted"
            );
        }
    }

    #[test]
    fn video_audio_metadata_validation_boundaries() {
        let audio = |track_count: u16, controlled: u16, tracks: Vec<u16>, volume: f32| {
            let mut descriptor = player(&["ui/f0"], 10.0);
            descriptor.audio_track_count = track_count;
            descriptor.controlled_audio_track_count = controlled;
            descriptor.controlled_audio_tracks = tracks;
            descriptor.volume = volume;
            descriptor
        };
        // Volume accepts the closed 0..=1 range and rejects non-finite values.
        for volume in [0.0, f32::MIN_POSITIVE, 0.5, 1.0] {
            assert!(audio(0, 0, vec![], volume).valid(), "volume {volume}");
        }
        for volume in [-0.001, 1.001, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(!audio(0, 0, vec![], volume).valid(), "volume {volume}");
        }
        // Track count is capped at Unity's 64 controlled-track maximum.
        assert!(audio(MAX_VIDEO_AUDIO_TRACKS, 0, vec![], 1.0).valid());
        assert!(!audio(MAX_VIDEO_AUDIO_TRACKS + 1, 0, vec![], 1.0).valid());
        // The controlled slot count cannot exceed the declared track count.
        assert!(audio(2, 2, vec![], 1.0).valid());
        assert!(!audio(2, 3, vec![], 1.0).valid());
        assert!(!audio(0, 1, vec![], 1.0).valid());
        // Each listed slot index must be a declared track and the list is at
        // most one entry per controlled slot. A shorter list leaves later slots
        // mapped to themselves; duplicate mappings are accepted as authored.
        assert!(audio(2, 2, vec![1, 0], 1.0).valid());
        assert!(audio(2, 2, vec![1, 1], 1.0).valid());
        assert!(!audio(2, 2, vec![0, 2], 1.0).valid());
        assert!(!audio(2, 1, vec![0, 1], 1.0).valid());
        assert!(audio(2, 2, vec![0], 1.0).valid());
        assert!(!audio(1, 1, vec![u16::MAX], 1.0).valid());
        let all: Vec<u16> = (0..MAX_VIDEO_AUDIO_TRACKS).rev().collect();
        assert!(
            audio(
                MAX_VIDEO_AUDIO_TRACKS,
                MAX_VIDEO_AUDIO_TRACKS,
                all.clone(),
                1.0
            )
            .valid()
        );
        let mut too_long = all;
        too_long.push(0);
        assert!(
            !audio(
                MAX_VIDEO_AUDIO_TRACKS,
                MAX_VIDEO_AUDIO_TRACKS,
                too_long,
                1.0
            )
            .valid()
        );
        // Audio metadata does not bypass the existing descriptor validation.
        let mut bad_fps = audio(2, 2, vec![1, 0], 0.5);
        bad_fps.frames_per_second = 0.0;
        assert!(!bad_fps.valid());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers audio metadata state/getter sync and metadata-only clock"
    )]
    fn video_audio_metadata_state_getters_sync_and_metadata_only_clock() {
        fn trace(mode: VideoAudioOutputMode, mute: bool, volume: f32) -> VideoPlayerState {
            let mut scene = SceneGraph::new(4);
            let owner = spawn_ui(&mut scene);
            let mut descriptor = player(&["f0", "f1", "f2", "f3"], 4.0);
            descriptor.audio_output_mode = mode;
            descriptor.audio_track_count = 3;
            descriptor.controlled_audio_track_count = 3;
            descriptor.controlled_audio_tracks = vec![2, 0];
            descriptor.mute = mute;
            descriptor.volume = volume;
            scene.insert_component(owner, descriptor).unwrap();
            let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
            let state = runtime.state(owner).unwrap();
            assert_eq!(state.audio_output_mode, mode);
            assert_eq!(state.audio_track_count, 3);
            assert_eq!(state.controlled_audio_track_count, 3);
            assert_eq!(state.controlled_audio_tracks, vec![2, 0]);
            assert_eq!(state.mute, mute);
            assert_eq!(state.volume, volume);
            assert_eq!(runtime.audio_output_mode(owner), Some(mode));
            assert_eq!(runtime.audio_track_count(owner), Some(3));
            assert_eq!(runtime.controlled_audio_track_count(owner), Some(3));
            assert_eq!(
                runtime.controlled_audio_tracks(owner),
                Some([2u16, 0].as_slice())
            );
            assert_eq!(runtime.controlled_audio_track(owner, 0), Some(2));
            assert_eq!(runtime.controlled_audio_track(owner, 1), Some(0));
            assert_eq!(runtime.controlled_audio_track(owner, 2), Some(2));
            assert_eq!(runtime.controlled_audio_track(owner, 3), None);
            assert_eq!(runtime.mute(owner), Some(mute));
            assert_eq!(runtime.volume(owner), Some(volume));
            assert_eq!(runtime.states().next().unwrap(), state);
            for dt in [0.03, 0.07, 0.11, 0.4, 0.05] {
                runtime.step(&mut scene, dt).unwrap();
            }
            let state = runtime.state(owner).unwrap();
            assert_eq!(state.audio_output_mode, mode);
            assert_eq!(state.audio_track_count, 3);
            assert_eq!(state.controlled_audio_track_count, 3);
            assert_eq!(state.controlled_audio_tracks, vec![2, 0]);
            assert_eq!(state.mute, mute);
            assert_eq!(state.volume, volume);
            state
        }

        let baseline = trace(VideoAudioOutputMode::None, false, 1.0);
        assert_eq!(baseline.frame, 2);
        let mut checked = 0;
        for mode in [
            VideoAudioOutputMode::None,
            VideoAudioOutputMode::AudioSource,
            VideoAudioOutputMode::Direct,
        ] {
            for mute in [false, true] {
                for volume in [0.0, 0.5, 1.0] {
                    let state = trace(mode, mute, volume);
                    assert_eq!(state.frame, baseline.frame);
                    assert_eq!(state.elapsed.to_bits(), baseline.elapsed.to_bits());
                    assert_eq!(state.time.to_bits(), baseline.time.to_bits());
                    assert_eq!(state.status, baseline.status);
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 18);

        // An audio metadata edit is reconciled on sync without moving the clock
        // or recording an event; getters and state reflect the new descriptor.
        let mut scene = SceneGraph::new(4);
        let owner = spawn_ui(&mut scene);
        scene
            .insert_component(owner, player(&["f0", "f1", "f2"], 10.0))
            .unwrap();
        let mut runtime = SceneVideoRuntime::build(&mut scene, 4).unwrap();
        runtime.step(&mut scene, 0.1).unwrap();
        runtime.clear_events();
        let before = runtime.state(owner).unwrap();
        assert_eq!(before.audio_output_mode, VideoAudioOutputMode::None);
        assert_eq!(runtime.controlled_audio_track(owner, 0), None);
        let mut edited = player(&["f0", "f1", "f2"], 10.0);
        edited.audio_output_mode = VideoAudioOutputMode::Direct;
        edited.audio_track_count = 3;
        edited.controlled_audio_track_count = 3;
        edited.controlled_audio_tracks = vec![2];
        edited.mute = true;
        edited.volume = 0.25;
        scene.insert_component(owner, edited).unwrap();
        runtime.sync(&mut scene).unwrap();
        let after = runtime.state(owner).unwrap();
        assert_eq!(after.audio_output_mode, VideoAudioOutputMode::Direct);
        assert_eq!(after.audio_track_count, 3);
        assert_eq!(after.controlled_audio_track_count, 3);
        assert_eq!(after.controlled_audio_tracks, vec![2]);
        assert!(after.mute);
        assert_eq!(after.volume, 0.25);
        assert_eq!(
            runtime.audio_output_mode(owner),
            Some(VideoAudioOutputMode::Direct)
        );
        assert_eq!(runtime.audio_track_count(owner), Some(3));
        assert_eq!(runtime.controlled_audio_track_count(owner), Some(3));
        assert_eq!(
            runtime.controlled_audio_tracks(owner),
            Some([2u16].as_slice())
        );
        assert_eq!(runtime.controlled_audio_track(owner, 0), Some(2));
        assert_eq!(runtime.controlled_audio_track(owner, 1), Some(1));
        assert_eq!(runtime.controlled_audio_track(owner, 2), Some(2));
        assert_eq!(runtime.mute(owner), Some(true));
        assert_eq!(runtime.volume(owner), Some(0.25));
        assert_eq!(after.frame, before.frame);
        assert_eq!(after.elapsed.to_bits(), before.elapsed.to_bits());
        assert_eq!(after.status, before.status);
        assert_eq!(after.time.to_bits(), before.time.to_bits());
        assert!(runtime.events().is_empty());

        // A step reconciles audio metadata edits too.
        let mut stepped = player(&["f0", "f1", "f2"], 10.0);
        stepped.audio_output_mode = VideoAudioOutputMode::AudioSource;
        stepped.audio_track_count = 1;
        stepped.controlled_audio_track_count = 1;
        stepped.mute = false;
        stepped.volume = 0.0;
        scene.insert_component(owner, stepped).unwrap();
        runtime.step(&mut scene, 0.0).unwrap();
        let stepped_state = runtime.state(owner).unwrap();
        assert_eq!(
            stepped_state.audio_output_mode,
            VideoAudioOutputMode::AudioSource
        );
        assert_eq!(stepped_state.audio_track_count, 1);
        assert_eq!(stepped_state.controlled_audio_track_count, 1);
        assert!(stepped_state.controlled_audio_tracks.is_empty());
        assert!(!stepped_state.mute);
        assert_eq!(stepped_state.volume, 0.0);

        let stranger = scene.spawn(None, Transform::default()).unwrap();
        assert_eq!(runtime.audio_output_mode(stranger), None);
        assert_eq!(runtime.audio_track_count(stranger), None);
        assert_eq!(runtime.controlled_audio_track_count(stranger), None);
        assert_eq!(runtime.controlled_audio_tracks(stranger), None);
        assert_eq!(runtime.controlled_audio_track(stranger, 0), None);
        assert_eq!(runtime.mute(stranger), None);
        assert_eq!(runtime.volume(stranger), None);
    }
}
