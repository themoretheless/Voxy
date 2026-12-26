//! Runtime-visible snapshot and event types of the image-sequence video player.
//!
//! These types live in a child module so `video.rs` keeps its production line
//! budget; they are re-exported from the video module and the gameplay crate
//! root, so their public paths are unchanged.

use super::*;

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

/// What a [`VideoPlayerEvent`] records.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VideoEventKind {
    /// A tracked player's status changed to `Playing` through
    /// [`SceneVideoRuntime::play`].
    Played,
    /// A playing player was paused by [`SceneVideoRuntime::pause`].
    Paused,
    /// A tracked player was rewound and stopped by [`SceneVideoRuntime::stop`].
    Stopped,
    /// [`SceneVideoRuntime::seek`], [`SceneVideoRuntime::seek_time`] or
    /// [`SceneVideoRuntime::seek_relative`] repositioned a player.
    Seeked,
    /// A [`SceneVideoRuntime::step`] or [`SceneVideoRuntime::step_frames`]
    /// displayed a different frame index than the one shown before the call
    /// (clock advance, manual frame step or reconciled settings).
    FrameReady,
    /// A looping [`SceneVideoRuntime::step`] crossed the end of the clip, or a
    /// looping [`SceneVideoRuntime::step_frames`] wrapped past either boundary.
    Looped,
    /// A non-looping [`SceneVideoRuntime::step`] reached the end of the clip
    /// and stopped on its last frame, or a non-looping
    /// [`SceneVideoRuntime::step_frames`] requested a frame past the last frame
    /// (manual stepping keeps its status).
    Completed,
}

/// One runtime-only playback event recorded by [`SceneVideoRuntime`].
///
/// `frame` and `time` describe the player immediately after the transition:
/// after the step for `FrameReady`/`Looped`/`Completed`, and after the call for
/// a manual API event. Events are not serialized and are not part of
/// [`SceneVideoRuntimeCheckpoint`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VideoPlayerEvent {
    /// Owner of the `VideoPlayerElement`.
    pub owner: NodeId,
    /// What happened.
    pub kind: VideoEventKind,
    /// Frame index displayed immediately after the event.
    pub frame: usize,
    /// Clip position in seconds immediately after the event.
    pub time: f64,
}

/// Snapshot of one video player's runtime state.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoPlayerState {
    /// Owner of the `VideoPlayerElement`.
    pub owner: NodeId,
    /// Current absolute frame index in the selected source (`frames` or sheet cell).
    pub frame: usize,
    /// Seconds accumulated toward the next frame transition; always in
    /// `[0, 1 / frames_per_second)`.
    pub elapsed: f64,
    /// Current playback status.
    pub status: VideoPlaybackStatus,
    /// Effective playback speed multiplier applied to `step` deltas.
    pub playback_speed: f32,
    /// Authored [`VideoTimeUpdateMode`] metadata of the descriptor. This
    /// fixed-step runtime has no timescale, so it does not affect `step`.
    pub time_update_mode: VideoTimeUpdateMode,
    /// Authored [`VideoRenderMode`] metadata of the descriptor (metadata only:
    /// frames always go to the same-owner `UiImage`).
    pub render_mode: VideoRenderMode,
    /// Authored [`VideoTimeReference`] metadata of the descriptor (fixed-step
    /// clock only; no external clock is fed).
    pub time_reference: VideoTimeReference,
    /// Authored `wait_for_first_frame` metadata (frames are immediately ready).
    pub wait_for_first_frame: bool,
    /// Authored `skip_on_drop` metadata (the fixed-step clock always jumps to
    /// the target frame; `false` cannot be honoured).
    pub skip_on_drop: bool,
    /// Authored [`VideoAudioOutputMode`] metadata (`none` default). Voxy
    /// decodes no audio and has no audio output path.
    pub audio_output_mode: VideoAudioOutputMode,
    /// Authored number of audio tracks the clip declares (Unity
    /// `audioTrackCount` analogue); `0` means no audio tracks.
    pub audio_track_count: u16,
    /// Authored number of controlled audio track slots (Unity
    /// `controlledAudioTrackCount` analogue); `0..=audio_track_count`.
    pub controlled_audio_track_count: u16,
    /// Explicit controlled track indices, one per slot (Unity
    /// `controlledAudioTrack(i)` analogue); unlisted slots map to themselves.
    pub controlled_audio_tracks: Vec<u16>,
    /// Authored mute metadata. No audio is decoded, mixed or output.
    pub mute: bool,
    /// Authored volume metadata in `0.0..=1.0`. No audio is decoded, mixed or
    /// output.
    pub volume: f32,
    /// Current clip position in seconds: `frame / frames_per_second + elapsed`.
    pub time: f64,
}

pub(super) fn video_state(owner: NodeId, entry: &VideoEntry) -> VideoPlayerState {
    VideoPlayerState {
        owner,
        frame: entry.frame,
        elapsed: entry.elapsed,
        status: entry.status,
        playback_speed: entry.playback_speed,
        time_update_mode: entry.metadata.time_update_mode,
        render_mode: entry.metadata.render_mode,
        time_reference: entry.metadata.time_reference,
        wait_for_first_frame: entry.metadata.wait_for_first_frame,
        skip_on_drop: entry.metadata.skip_on_drop,
        audio_output_mode: entry.metadata.audio_output_mode,
        audio_track_count: entry.metadata.audio_track_count,
        controlled_audio_track_count: entry.metadata.controlled_audio_track_count,
        controlled_audio_tracks: entry.metadata.controlled_audio_tracks.clone(),
        mute: entry.metadata.mute,
        volume: entry.metadata.volume,
        time: entry.frame as f64 / f64::from(entry.fps) + entry.elapsed,
    }
}
