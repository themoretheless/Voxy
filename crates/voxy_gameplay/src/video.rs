//! Image-sequence video playback for screen UI elements.
//!
//! This is a deliberately small first step toward Unity's `VideoPlayer` for UI:
//! an authored [`VideoPlayerElement`] (`game.video-player.v1`) names a bounded
//! list of texture keys and a [`SceneVideoRuntime`] advances that list in fixed
//! time steps, writing the current key into the same owner's [`UiImage`]. The
//! host's existing UI image cache/draw path decides how those keys are loaded,
//! sampled and 9-sliced, so playback automatically flows through every host
//! that polls [`crate::SceneUiSnapshot`] images.
//!
//! Limits and non-goals:
//! - No container parsing and no codec decoding. Every frame is an independent
//!   texture asset key resolved by the host's UI image pipeline.
//! - No audio track, subtitles, URL/stream sources, blending,
//!   aspect-fit/letterboxing, render textures, events or Unity object API.
//! - Frame keys are ordinary UI image keys and share the host's UI texture
//!   count/byte budgets. Hosts that preload authored UI textures (the browser
//!   project player) must include `frames` keys in that preload; hosts that
//!   refresh their UI image cache from the snapshot pick up video frames as
//!   they appear.
//! - Time advances only through [`SceneVideoRuntime::step`]. A host calls it
//!   from its fixed simulation tick, after scene mutations and before the UI
//!   snapshot refresh: editor `App::advance_game_frame` closure, native
//!   `StandaloneRuntime::step_simulation` closure, browser
//!   `simulation::Dynamics::tick`. [`SceneUiRuntime::refresh`](crate::SceneUiRuntime::refresh)
//!   validates video descriptors but has no clock of its own. Every playing
//!   step advances each player by `dt * playback_speed`; see
//!   [`VideoPlayerElement::playback_speed`].
//! - Absolute clip time is exposed in seconds by [`SceneVideoRuntime::time`],
//!   [`SceneVideoRuntime::duration_seconds`] and
//!   [`SceneVideoRuntime::seek_time`]. Time-based seeks clamp at the clip end
//!   and keep the current playing/paused/stopped status.
//! - `loop` wraps to frame 0 (not to `start_frame`); `start_frame` selects the
//!   initial frame and is where [`SceneVideoRuntime::stop`] rewinds to.
//! - Disabled owners (`UiElement.enabled == false` anywhere on the UI ancestor
//!   chain) and inactive owners (`SceneGraph::active_in_hierarchy == false`)
//!   keep their state and texture but do not consume time. Tab pages and closed
//!   dropdowns are presentation-only hide rules and are not replicated here.
//! - `autoplay` is applied when a player is first discovered. `loop` and
//!   `playback_speed` are read live; changing `frames`, `frames_per_second`,
//!   `playback_speed` or `start_frame` resyncs the clock in place (see
//!   [`SceneVideoRuntime::step`]).
//!
//! Checkpoint embedding: add
//! `#[serde(default, skip_serializing_if = "Option::is_none")] video: Option<SceneVideoRuntimeCheckpoint>`
//! to the host checkpoint. Missing `video` (legacy JSON) restores nothing, and
//! `{}` also parses as an empty [`SceneVideoRuntimeCheckpoint`].
use crate::{GameplayError, UiElement, UiImage};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use voxy_scene::{NodeId, ObjectId, SceneGraph};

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
/// Lowest accepted authored frame rate.
pub const MIN_VIDEO_FPS: f32 = 0.1;
/// Highest accepted authored frame rate.
pub const MAX_VIDEO_FPS: f32 = 120.0;
/// Lowest accepted authored playback speed multiplier.
pub const MIN_VIDEO_PLAYBACK_SPEED: f32 = 0.05;
/// Highest accepted authored playback speed multiplier.
pub const MAX_VIDEO_PLAYBACK_SPEED: f32 = 16.0;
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
/// `playback_speed` in place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VideoPlayerElement {
    /// Texture asset keys or direct project paths, one per displayed frame.
    pub frames: Vec<String>,
    /// Frames per second; finite and within `0.1..=120`.
    pub frames_per_second: f32,
    /// Playback speed multiplier; finite and within `0.05..=16`. Defaults to
    /// `1.0`. The runtime reads it live, so a speed edit keeps the current
    /// frame and fractional phase.
    #[serde(default = "default_video_playback_speed")]
    pub playback_speed: f32,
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
}

fn valid_video_frame_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= MAX_VIDEO_FRAME_KEY_BYTES && !key.chars().any(char::is_control)
}

fn valid_video_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= MAX_VIDEO_NAME_BYTES && !name.chars().any(char::is_control)
}

impl VideoPlayerElement {
    /// Rejects malformed frame lists, rates, start indices and names. Owner
    /// requirements (a same-owner `UiElement` and `UiImage`) are checked by
    /// [`validate_video_player_descriptors`].
    #[must_use]
    pub fn valid(&self) -> bool {
        !self.frames.is_empty()
            && self.frames.len() <= MAX_VIDEO_FRAMES
            && self.frames.iter().all(|frame| valid_video_frame_key(frame))
            && self.frames_per_second.is_finite()
            && (MIN_VIDEO_FPS..=MAX_VIDEO_FPS).contains(&self.frames_per_second)
            && self.playback_speed.is_finite()
            && (MIN_VIDEO_PLAYBACK_SPEED..=MAX_VIDEO_PLAYBACK_SPEED).contains(&self.playback_speed)
            && self.start_frame < self.frames.len()
            && self.name.as_deref().is_none_or(valid_video_name)
    }

    /// Number of authored frames in this clip.
    #[must_use]
    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    /// Clip length in seconds at the authored frame rate (independent of
    /// `playback_speed`).
    #[must_use]
    pub fn duration_seconds(&self) -> f64 {
        self.frames.len() as f64 / f64::from(self.frames_per_second)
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

/// Playback clock state of one video player.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoPlaybackStatus {
    /// Not advancing. Stop rewinds to `start_frame`; `play` resumes or restarts.
    #[default]
    Stopped,
    /// Not advancing; `play` resumes from the current frame and elapsed time.
    Paused,
    /// Advancing every [`SceneVideoRuntime::step`], when active and enabled.
    Playing,
}

/// Snapshot of one video player's runtime state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VideoPlayerState {
    /// Owner of the `VideoPlayerElement`.
    pub owner: NodeId,
    /// Current absolute frame index in `frames`.
    pub frame: usize,
    /// Seconds accumulated toward the next frame transition; always in
    /// `[0, 1 / frames_per_second)`.
    pub elapsed: f64,
    /// Current playback status.
    pub status: VideoPlaybackStatus,
    /// Effective playback speed multiplier applied to `step` deltas.
    pub playback_speed: f32,
    /// Current clip position in seconds: `frame / frames_per_second + elapsed`.
    pub time: f64,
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
}

fn video_state(owner: NodeId, entry: &VideoEntry) -> VideoPlayerState {
    VideoPlayerState {
        owner,
        frame: entry.frame,
        elapsed: entry.elapsed,
        status: entry.status,
        playback_speed: entry.playback_speed,
        time: entry.frame as f64 / f64::from(entry.fps) + entry.elapsed,
    }
}

fn reconcile_video_entry(
    entry: &mut VideoEntry,
    frames_len: usize,
    fps: f32,
    start_frame: usize,
    playback_speed: f32,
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

fn advance_video_entry(entry: &mut VideoEntry, dt: f64, looping: bool) {
    let duration = 1.0 / f64::from(entry.fps);
    let total = entry.elapsed + dt;
    let steps = (total / duration).floor();
    if steps <= 0.0 {
        entry.elapsed = total.min(duration * (1.0 - 1e-9));
        return;
    }
    let mut rem = total - steps * duration;
    if !rem.is_finite() || rem < 0.0 {
        rem = 0.0;
    }
    rem = rem.min(duration * (1.0 - 1e-9));
    if looping {
        let advance = (steps % (entry.frames_len as f64)) as usize;
        entry.frame = (entry.frame + advance) % entry.frames_len;
        entry.elapsed = rem;
    } else {
        let target = entry.frame as f64 + steps;
        if target >= entry.frames_len as f64 {
            entry.frame = entry.frames_len - 1;
            entry.elapsed = 0.0;
            entry.status = VideoPlaybackStatus::Stopped;
        } else {
            entry.frame = target as usize;
            entry.elapsed = rem;
        }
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

/// Bounded per-scene video player runtime. It stores exactly one small clock
/// entry per authored player and never copies frame lists. All writes go
/// through `SceneGraph::component_mut::<UiImage>` and only replace the
/// `texture` key, preserving UVs, borders, tint and every other authored field.
#[derive(Debug)]
pub struct SceneVideoRuntime {
    entries: BTreeMap<NodeId, VideoEntry>,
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
            capacity: capacity.min(MAX_VIDEO_PLAYERS),
        }
    }

    /// Creates a runtime and performs the initial discovery/texture write
    /// without advancing any clock.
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

    /// Current clip position of one tracked player in seconds:
    /// `frame / frames_per_second + elapsed`.
    #[must_use]
    pub fn time(&self, owner: NodeId) -> Option<f64> {
        self.entries
            .get(&owner)
            .map(|entry| entry.frame as f64 / f64::from(entry.fps) + entry.elapsed)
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

    /// Discovers new `VideoPlayerElement`s, drops entries whose descriptor was
    /// removed with its owner, reconciles edited settings and writes the
    /// current frame key into each `UiImage`. Does not advance any clock.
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
    /// tracked player's current frame key is written into its `UiImage.texture`.
    ///
    /// Settings edits are reconciled on the same call: a `start_frame` change
    /// restarts at the new start, a rate or `playback_speed` change preserves
    /// fractional progress through the current frame, and a shorter `frames`
    /// list clamps the frame to the new last frame. Newly discovered players
    /// start at `start_frame`
    /// (`Playing` with `autoplay`, otherwise `Stopped`). A looping player wraps
    /// to frame 0; a non-looping player stops on its last frame. Entries for
    /// owners without a `VideoPlayerElement` are dropped.
    /// # Errors
    /// Rejects nonfinite or negative `dt`, malformed descriptors, missing
    /// same-owner UI components, invalid owners or a capacity overflow.
    pub fn step(&mut self, scene: &mut SceneGraph, dt: f32) -> Result<(), GameplayError> {
        if !dt.is_finite() || dt < 0.0 {
            return Err("invalid video step delta".into());
        }
        self.advance(scene, Some(dt))
    }

    fn advance(&mut self, scene: &mut SceneGraph, dt: Option<f32>) -> Result<(), GameplayError> {
        validate_video_player_descriptors(scene)?;
        let present: BTreeSet<NodeId> = scene
            .components::<VideoPlayerElement>()
            .map(|(owner, _)| owner)
            .collect();
        self.entries.retain(|owner, _| present.contains(owner));
        let new_owners = present
            .iter()
            .filter(|owner| !self.entries.contains_key(owner))
            .count();
        if self.entries.len().saturating_add(new_owners) > self.capacity {
            return Err("scene video player capacity".into());
        }
        for owner in present {
            let (frames_len, fps, start_frame, looping, autoplay, playback_speed) = {
                let descriptor = scene
                    .component::<VideoPlayerElement>(owner)?
                    .ok_or("missing game.video-player.v1 descriptor")?;
                (
                    descriptor.frames.len(),
                    descriptor.frames_per_second,
                    descriptor.start_frame,
                    descriptor.looping,
                    descriptor.autoplay,
                    descriptor.playback_speed,
                )
            };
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
            });
            reconcile_video_entry(entry, frames_len, fps, start_frame, playback_speed);
            if let Some(dt) = dt
                && entry.status == VideoPlaybackStatus::Playing
                && scene.active_in_hierarchy(owner)?
                && ui_enabled(scene, owner)?
            {
                advance_video_entry(
                    entry,
                    f64::from(dt) * f64::from(entry.playback_speed),
                    looping,
                );
            }
            let frame = entry.frame;
            write_video_frame(scene, owner, frame)?;
        }
        Ok(())
    }

    /// Starts or resumes playback for one tracked owner.
    ///
    /// A paused player resumes from its current frame and elapsed time. A
    /// stopped player continues from its current frame, except a non-looping
    /// player sitting on its last frame (a naturally finished clip), which
    /// restarts from `start_frame`. Returns `false` for an untracked owner.
    /// # Errors
    /// Rejects malformed descriptors or missing UI components; may discover
    /// new players (and their autoplay state) first.
    pub fn play(&mut self, scene: &mut SceneGraph, owner: NodeId) -> Result<bool, GameplayError> {
        self.sync(scene)?;
        let Some(entry) = self.entries.get_mut(&owner) else {
            return Ok(false);
        };
        let (frames_len, looping, start_frame) = {
            let descriptor = scene
                .component::<VideoPlayerElement>(owner)?
                .ok_or("missing game.video-player.v1 descriptor")?;
            (
                descriptor.frames.len(),
                descriptor.looping,
                descriptor.start_frame,
            )
        };
        if entry.status == VideoPlaybackStatus::Stopped && !looping && entry.frame + 1 >= frames_len
        {
            entry.frame = start_frame;
            entry.elapsed = 0.0;
        }
        entry.status = VideoPlaybackStatus::Playing;
        let frame = entry.frame;
        write_video_frame(scene, owner, frame)?;
        Ok(true)
    }

    /// Pauses a playing owner, keeping its frame and elapsed time. Pausing a
    /// stopped or already paused player leaves the status unchanged. Returns
    /// `false` for an untracked owner.
    pub fn pause(&mut self, owner: NodeId) -> bool {
        let Some(entry) = self.entries.get_mut(&owner) else {
            return false;
        };
        if entry.status == VideoPlaybackStatus::Playing {
            entry.status = VideoPlaybackStatus::Paused;
        }
        true
    }

    /// Stops one tracked owner and rewinds it to the authored `start_frame`,
    /// writing that frame key to its `UiImage`. Returns `false` for an
    /// untracked owner.
    /// # Errors
    /// Rejects malformed descriptors or missing UI components.
    pub fn stop(&mut self, scene: &mut SceneGraph, owner: NodeId) -> Result<bool, GameplayError> {
        self.sync(scene)?;
        let Some(entry) = self.entries.get_mut(&owner) else {
            return Ok(false);
        };
        let start_frame = scene
            .component::<VideoPlayerElement>(owner)?
            .ok_or("missing game.video-player.v1 descriptor")?
            .start_frame;
        entry.frame = start_frame;
        entry.elapsed = 0.0;
        entry.status = VideoPlaybackStatus::Stopped;
        write_video_frame(scene, owner, start_frame)?;
        Ok(true)
    }

    /// Scrubs one tracked owner to `frame` (an absolute index in `frames`),
    /// zeroing elapsed time and preserving the current playing/paused/stopped
    /// status. Returns `false` for an untracked owner.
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
            .frames
            .len();
        if frame >= frames_len {
            return Err("invalid video frame index".into());
        }
        let entry = self
            .entries
            .get_mut(&owner)
            .ok_or("missing video player state")?;
        entry.frame = frame;
        entry.elapsed = 0.0;
        write_video_frame(scene, owner, frame)?;
        Ok(true)
    }

    /// Scrubs one tracked owner to `seconds` in the clip, preserving the
    /// current playing/paused/stopped status. Fractional seconds select the
    /// containing frame and its elapsed phase. Values at or beyond the clip
    /// duration clamp to the end of the last frame; nonfinite or negative
    /// values are rejected. Returns `false` for an untracked owner.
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
            (descriptor.frames.len(), descriptor.frames_per_second)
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
        let entry = self
            .entries
            .get_mut(&owner)
            .ok_or("missing video player state")?;
        entry.frame = frame;
        entry.elapsed = elapsed;
        write_video_frame(scene, owner, frame)?;
        Ok(true)
    }

    /// Updates the authored `playback_speed` of one discovered player while
    /// preserving its current frame, elapsed time and status. The change takes
    /// effect on the next `step`. Returns `false` for an owner without a
    /// tracked video player.
    /// # Errors
    /// Rejects nonfinite or out-of-range speeds, malformed descriptors and
    /// missing UI components.
    pub fn set_playback_speed(
        &mut self,
        scene: &mut SceneGraph,
        owner: NodeId,
        speed: f32,
    ) -> Result<bool, GameplayError> {
        if !speed.is_finite()
            || !(MIN_VIDEO_PLAYBACK_SPEED..=MAX_VIDEO_PLAYBACK_SPEED).contains(&speed)
        {
            return Err("invalid video playback speed".into());
        }
        self.sync(scene)?;
        let Some(descriptor) = scene.component_mut::<VideoPlayerElement>(owner)? else {
            return Ok(false);
        };
        descriptor.playback_speed = speed;
        if let Some(entry) = self.entries.get_mut(&owner) {
            entry.playback_speed = speed;
        }
        Ok(true)
    }

    /// Captures clock state by durable owner identity.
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
    /// start), and the restored frame key is written to each `UiImage`.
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
            let (frames_len, fps, start_frame, playback_speed) = {
                let descriptor = scene
                    .component::<VideoPlayerElement>(owner)?
                    .ok_or("foreign video checkpoint owner")?;
                (
                    descriptor.frames.len(),
                    descriptor.frames_per_second,
                    descriptor.start_frame,
                    descriptor.playback_speed,
                )
            };
            let mut entry = VideoEntry {
                frame: saved_entry.frame,
                elapsed: f64::from_bits(saved_entry.elapsed_bits),
                status: saved_entry.status,
                frames_len: saved_entry.frames_len,
                fps: f32::from_bits(saved_entry.fps_bits),
                start_frame: saved_entry.start_frame,
                playback_speed: f32::from_bits(saved_entry.playback_speed_bits),
            };
            reconcile_video_entry(&mut entry, frames_len, fps, start_frame, playback_speed);
            if entry.frame >= frames_len || entry.elapsed >= 1.0 / f64::from(fps) {
                return Err("invalid video checkpoint state".into());
            }
            write_video_frame(scene, owner, entry.frame)?;
            entries.insert(owner, entry);
        }
        self.entries = entries;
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
            looping: true,
            autoplay: true,
            start_frame: 0,
            name: None,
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

        let encoded = serde_json::to_value(&minimal).unwrap();
        assert_eq!(encoded["loop"], true);
        assert_eq!(encoded["autoplay"], false);
        assert_eq!(encoded["start_frame"], 0);
        assert_eq!(encoded["playback_speed"], 1.0);
        assert!(encoded.get("name").is_none());

        let full = VideoPlayerElement {
            frames: vec!["ui/f0".into(), "ui/f1".into()],
            frames_per_second: 12.5,
            playback_speed: 2.5,
            looping: false,
            autoplay: true,
            start_frame: 1,
            name: Some("intro".into()),
        };
        let text = serde_json::to_string(&full).unwrap();
        assert!(text.contains("\"loop\":false"));
        assert!(text.contains("\"playback_speed\":2.5"));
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
}
