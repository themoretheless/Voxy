//! Manual transport, seek and clock-metadata controls for `SceneVideoRuntime`.
//!
//! These inherent methods live in a child module so the parent `video.rs` stays
//! within the production line budget; they are called exactly like methods
//! declared in the parent module.

use super::*;

/// Unity `VideoPlayer.timeUpdateMode`-like clock selection metadata.
///
/// This runtime is a fixed-step image-sequence player: it has no engine
/// timescale, so both modes advance by exactly the `dt` passed to
/// [`SceneVideoRuntime::step`]. The value is authored metadata that lets
/// scenes and snapshots round-trip Unity's selection; a host that does have a
/// timescale can use [`VideoTimeUpdateMode::GameTime`] for scaled time and
/// [`VideoTimeUpdateMode::UnscaledGameTime`] for unscaled time. It never
/// changes this runtime's timing. Unity's `DSPTime`/`Capture` variants are not
/// modelled here because there is no DSP clock or capture pipeline.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoTimeUpdateMode {
    /// Advance with game time (Unity `GameTime`; the default).
    #[default]
    GameTime,
    /// Advance with unscaled game time (Unity `UnscaledGameTime`).
    UnscaledGameTime,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde skip_serializing_if predicate requires a reference argument"
)]
pub(super) fn video_time_update_mode_is_default(value: &VideoTimeUpdateMode) -> bool {
    *value == VideoTimeUpdateMode::GameTime
}

impl SceneVideoRuntime {
    /// Current playback status of one tracked player.
    #[must_use]
    pub fn status(&self, owner: NodeId) -> Option<VideoPlaybackStatus> {
        self.entries.get(&owner).map(|entry| entry.status)
    }

    /// Whether `owner` is tracked and currently `Playing`. Unknown, paused and
    /// stopped owners report `false`; [`Self::status`] distinguishes them.
    #[must_use]
    pub fn is_playing(&self, owner: NodeId) -> bool {
        self.status(owner) == Some(VideoPlaybackStatus::Playing)
    }

    /// Whether `owner` is tracked and currently `Paused`. Unknown, playing and
    /// stopped owners report `false`; [`Self::status`] distinguishes them.
    #[must_use]
    pub fn is_paused(&self, owner: NodeId) -> bool {
        self.status(owner) == Some(VideoPlaybackStatus::Paused)
    }

    /// Seconds accumulated toward the next frame transition of one tracked
    /// player; always in `[0, 1 / frames_per_second)`.
    #[must_use]
    pub fn elapsed(&self, owner: NodeId) -> Option<f64> {
        self.entries.get(&owner).map(|entry| entry.elapsed)
    }

    /// Current clip position of one tracked player in seconds:
    /// `frame / frames_per_second + elapsed`.
    #[must_use]
    pub fn time(&self, owner: NodeId) -> Option<f64> {
        self.entries
            .get(&owner)
            .map(|entry| entry.frame as f64 / f64::from(entry.fps) + entry.elapsed)
    }

    /// Unity `VideoPlayer.clockTime`-named alias of [`Self::time`]: the
    /// current clip position in seconds, `frame / frames_per_second + elapsed`.
    #[must_use]
    pub fn clock_time(&self, owner: NodeId) -> Option<f64> {
        self.time(owner)
    }

    /// Effective playback speed multiplier of one tracked player.
    #[must_use]
    pub fn playback_speed(&self, owner: NodeId) -> Option<f32> {
        self.entries.get(&owner).map(|entry| entry.playback_speed)
    }

    /// Whether one tracked player's clip currently loops (`loop` as reconciled
    /// by the latest [`Self::sync`]/[`Self::step`]/[`Self::step_frames`] or
    /// [`Self::restore`]).
    #[must_use]
    pub fn is_looping(&self, owner: NodeId) -> Option<bool> {
        self.entries.get(&owner).map(|entry| entry.looping)
    }

    /// Authored [`VideoTimeUpdateMode`] metadata of one tracked player, as
    /// reconciled from the descriptor. The fixed-step runtime has no timescale,
    /// so this does not change `step` or `step_frames` behaviour.
    #[must_use]
    pub fn time_update_mode(&self, owner: NodeId) -> Option<VideoTimeUpdateMode> {
        self.entries.get(&owner).map(|entry| entry.time_update_mode)
    }

    /// Manual whole-frame stepping (Unity `VideoPlayer.Step`-like) for one
    /// tracked owner.
    ///
    /// `frames` may be positive, negative or zero. Every playback status
    /// accepts the call and keeps its status: stepping while playing, paused or
    /// stopped never pauses, stops or starts the player. The fractional
    /// `elapsed` phase is preserved, so [`Self::time`] moves by
    /// `frames / frames_per_second` together with the wrapped/clamped frame. A
    /// looping player wraps modulo its frame count (forward past the last frame
    /// or backward before frame 0); a non-looping player clamps to the first or
    /// last frame.
    ///
    /// Records [`VideoEventKind::FrameReady`] when the displayed frame changes,
    /// followed by [`VideoEventKind::Looped`] when a looping step wrapped past
    /// either clip boundary and [`VideoEventKind::Completed`] when a
    /// non-looping forward step requested a frame past the last frame. Unlike
    /// [`Self::step`], manual stepping never marks the player `Stopped`.
    /// `frames == 0` is a silent no-op. Returns `false` for an untracked owner.
    ///
    /// # Errors
    /// Rejects malformed descriptors or missing UI components; may discover
    /// new players first.
    pub fn step_frames(
        &mut self,
        scene: &mut SceneGraph,
        owner: NodeId,
        frames: i32,
    ) -> Result<bool, GameplayError> {
        self.sync(scene)?;
        let Some(entry) = self.entries.get(&owner) else {
            return Ok(false);
        };
        let previous_frame = entry.frame;
        let elapsed = entry.elapsed;
        let fps = entry.fps;
        let frames_len = entry.frames_len;
        let looping = entry.looping;
        if frames == 0 {
            return Ok(true);
        }
        let requested = previous_frame as i64 + i64::from(frames);
        let (frame, wrapped, completed) = if looping {
            let wrapped = requested < 0 || requested >= frames_len as i64;
            (
                requested.rem_euclid(frames_len as i64) as usize,
                wrapped,
                false,
            )
        } else {
            let completed = requested >= frames_len as i64;
            (
                requested.clamp(0, frames_len as i64 - 1) as usize,
                false,
                completed,
            )
        };
        let time = frame as f64 / f64::from(fps) + elapsed;
        self.entries
            .get_mut(&owner)
            .ok_or("missing video player state")?
            .frame = frame;
        write_video_frame(scene, owner, frame)?;
        for kind in [
            (frame != previous_frame).then_some(VideoEventKind::FrameReady),
            wrapped.then_some(VideoEventKind::Looped),
            completed.then_some(VideoEventKind::Completed),
        ]
        .into_iter()
        .flatten()
        {
            push_video_event(
                &mut self.events,
                VideoPlayerEvent {
                    owner,
                    kind,
                    frame,
                    time,
                },
            );
        }
        Ok(true)
    }

    /// Seeks one tracked owner by `seconds` relative to its current
    /// [`Self::time`], preserving the current playing/paused/stopped status.
    ///
    /// `seconds` may be negative. The target is clamped to the clip: seeking
    /// before the start lands on frame 0 with zero elapsed, and seeking at or
    /// past the end clamps to the end of the last frame (as in
    /// [`Self::seek_time`]). Nonfinite values are rejected. Returns `false` for
    /// an untracked owner. The call is a thin relative wrapper around
    /// [`Self::seek_time`]: it records the same [`VideoEventKind::Seeked`]
    /// event and is silent when the target equals the current position.
    /// # Errors
    /// Rejects nonfinite times, malformed descriptors and missing UI
    /// components.
    pub fn seek_relative(
        &mut self,
        scene: &mut SceneGraph,
        owner: NodeId,
        seconds: f64,
    ) -> Result<bool, GameplayError> {
        self.sync(scene)?;
        if !self.entries.contains_key(&owner) {
            return Ok(false);
        }
        if !seconds.is_finite() {
            return Err("invalid video seek time".into());
        }
        let current = self.time(owner).ok_or("missing video player state")?;
        let duration = self
            .duration_seconds(owner)
            .ok_or("missing video player state")?;
        let target = (current + seconds).clamp(0.0, duration);
        self.seek_time(scene, owner, target)
    }

    /// Updates the authored `playback_speed` of one discovered player while
    /// preserving its current frame, elapsed time and status. The change takes
    /// effect on the next `step`. Returns `false` for an owner without a
    /// tracked video player. This call records no event.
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
}
