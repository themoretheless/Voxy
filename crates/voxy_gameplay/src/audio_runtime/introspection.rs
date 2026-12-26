//! Runtime introspection getters for source mixer, priority and spatial state.

use super::*;

impl SceneAudioRuntime {
    /// Sample rate shared by the mixer and every clip it accepts. Clip sample
    /// rates are validated against this value on resolution and restore, so
    /// [`Self::source_time_samples`] is always expressed at this rate.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.rate
    }

    /// Effective linear gain of one active source from the latest sync:
    /// authored `gain` × mixer-group chain product (including the selected
    /// snapshot's overrides, runtime trims and duck envelope factors). Mute is
    /// reported separately by
    /// [`Self::source_muted`] and drives the voice gain to `0` without changing
    /// this value. Legacy ungrouped sources report their authored gain.
    #[must_use]
    pub fn source_effective_gain(&self, owner: NodeId) -> Option<f32> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.gain * entry.mixer_gain)
    }

    /// Mixer-group chain product currently applied to one active source (`1.0`
    /// for legacy ungrouped sources), including the selected snapshot override,
    /// runtime trims and duck envelope factors.
    #[must_use]
    pub fn source_mixer_gain(&self, owner: NodeId) -> Option<f32> {
        self.sources.get(&owner).map(|entry| entry.mixer_gain)
    }

    /// Mixer group name currently routing one active source, or `None` for
    /// legacy ungrouped sources.
    #[must_use]
    pub fn source_mixer_group(&self, owner: NodeId) -> Option<&str> {
        self.sources
            .get(&owner)
            .and_then(|entry| entry.descriptor.mixer_group.as_deref())
    }

    /// Name of the currently selected mixer snapshot, or `None` when no
    /// snapshot is selected. This is the runtime snapshot override when one is
    /// active, otherwise the authored selector from the last successful sync.
    /// The first sync applies the selected snapshot immediately; later
    /// selection changes (authored or runtime) ramp gains over the transition
    /// duration. See [`Self::authored_mixer_snapshot`] and
    /// [`Self::runtime_mixer_snapshot_override`].
    #[must_use]
    pub fn active_mixer_snapshot(&self) -> Option<&str> {
        self.active_mixer_snapshot.as_deref()
    }

    /// Whether one active source is muted (`Some(false)` for legacy/default
    /// sources). Muting drives the voice gain to zero without stopping the
    /// cursor or clearing filter state.
    #[must_use]
    pub fn source_muted(&self, owner: NodeId) -> Option<bool> {
        self.sources.get(&owner).map(|entry| entry.descriptor.mute)
    }

    /// Changes the mute flag for one active source without restarting it.
    /// The voice gain becomes `0` while muted and returns to the authored
    /// `gain` when unmuted; the cursor keeps advancing throughout.
    /// # Errors
    /// Rejects mixer failures for a valid voice.
    pub fn set_source_mute(&mut self, owner: NodeId, mute: bool) -> Result<bool, GameplayError> {
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        let gain = if mute {
            0.0
        } else {
            entry.descriptor.gain * entry.mixer_gain
        };
        if let Some(voice) = entry.voice {
            self.mixer
                .ramp_voice_gain(voice, gain, 0)
                .map_err(|error| error.to_string())?;
        }
        entry.descriptor.mute = mute;
        entry.voice_gain_target = gain;
        Ok(true)
    }

    /// Authored Unity-style priority of one active source (`0` = highest,
    /// `256` = lowest).
    #[must_use]
    pub fn source_priority(&self, owner: NodeId) -> Option<u16> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.priority)
    }

    /// Authored Unity-style `playOnAwake` switch of one active source
    /// (`true` for legacy/default sources), or `None` when the owner is absent.
    /// `false` prevents automatic admission on a first sync; an explicit
    /// [`Self::play_source`] still starts the source.
    #[must_use]
    pub fn source_play_on_awake(&self, owner: NodeId) -> Option<bool> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.play_on_awake)
    }

    /// Raw authored `AudioSource::ignore_listener_pause` flag of one active
    /// source, or `None` when the owner is absent. The default `false` keeps the
    /// legacy pause behaviour; `true` keeps the source's live voice advancing
    /// and rendering while `listener.pause` is set. The effective gate also
    /// treats `bypass_listener_effects` as an ignore (see
    /// [`Self::source_bypass_listener_effects`]).
    #[must_use]
    pub fn source_ignore_listener_pause(&self, owner: NodeId) -> Option<bool> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.ignore_listener_pause)
    }

    /// Raw authored `AudioSource::ignore_listener_volume` flag of one active
    /// source, or `None` when the owner is absent. The default `false` applies
    /// `listener.volume`; `true` exempts the source's rendered contribution
    /// from that attenuation. The effective gate also treats
    /// `bypass_listener_effects` as an ignore (see
    /// [`Self::source_bypass_listener_effects`]).
    #[must_use]
    pub fn source_ignore_listener_volume(&self, owner: NodeId) -> Option<bool> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.ignore_listener_volume)
    }

    /// Whether one active source currently wants to play: `Some(true)` for a
    /// live (playing or paused) voice and for a capacity-deferred source,
    /// `Some(false)` for an explicitly stopped, consumed one-shot or
    /// never-woken `play_on_awake: false` source, and `None` for an unknown
    /// owner. Distinct from [`Self::is_source_playing`], which also requires a
    /// non-paused live voice.
    #[must_use]
    pub fn source_wants_play(&self, owner: NodeId) -> Option<bool> {
        self.sources
            .get(&owner)
            .map(|entry| entry.playback.is_playing())
    }

    /// Alias for [`Self::is_source_playing`].
    #[must_use]
    pub fn source_playing(&self, owner: NodeId) -> bool {
        self.is_source_playing(owner)
    }

    /// Whether `owner` is currently audibly playing: it owns a live mixer voice
    /// that is not paused. Explicit pause, scene-inactive/listenerless sync
    /// pause, a capacity-deferred voice, a stopped source, a completed one-shot
    /// and an unknown source all report `false`. Use [`Self::source_has_voice`]
    /// to test seat occupancy (paused voices still hold a seat).
    #[must_use]
    pub fn is_source_playing(&self, owner: NodeId) -> bool {
        self.source_voice_id(owner)
            .is_some_and(|voice| self.mixer.paused(voice) == Some(false))
    }

    /// Whether `owner` currently owns a live mixer voice seat. Paused voices
    /// still hold their seat, so they report `true`; capacity-deferred,
    /// stopped, completed one-shot and unknown sources report `false`. Use
    /// [`Self::deferred_sources`] to tell a deferred source apart from a
    /// silent/consumed one.
    #[must_use]
    pub fn source_has_voice(&self, owner: NodeId) -> bool {
        self.source_voice_id(owner).is_some()
    }

    /// Live mixer voice bound to `owner`, or `None` when the source has no live
    /// voice (unknown, deferred, stopped, completed or evicted). After a steal
    /// the victim's old id is gone and the admitted source carries its new id.
    #[must_use]
    pub fn source_voice_id(&self, owner: NodeId) -> Option<VoiceId> {
        let voice = self.sources.get(&owner)?.voice?;
        self.mixer.voice_time(voice).map(|_| voice)
    }

    /// Owners waiting for a voice after being rejected or evicted by priority
    /// admission, sorted by `NodeId`. Deferred sources are retried on every
    /// `synchronize` (free seat, better priority, or newer than an equal
    /// priority active voice) and can be cleared with [`Self::stop_source`].
    #[must_use]
    pub fn deferred_sources(&self) -> Vec<NodeId> {
        let mut owners: Vec<NodeId> = self
            .sources
            .iter()
            .filter(|(_, entry)| entry.deferred)
            .map(|(owner, _)| *owner)
            .collect();
        owners.sort_unstable();
        owners
    }

    /// Configured mixer voice capacity (`SceneAudioRuntime::new` value or the
    /// restored mixer slot count).
    #[must_use]
    pub fn voice_capacity(&self) -> usize {
        self.capacity
    }

    /// Number of live mixer voices stopped by priority admission (stolen).
    /// Sources rejected before ever holding a voice are deferred instead and
    /// do not increment this counter.
    #[must_use]
    pub fn voice_evictions(&self) -> u64 {
        self.voice_evictions
    }

    /// Whether one active source bypasses its authored filter chain.
    #[must_use]
    pub fn source_bypass(&self, owner: NodeId) -> Option<bool> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.bypass)
    }

    /// Authored distance attenuation mode of one active source.
    #[must_use]
    pub fn source_rolloff_mode(&self, owner: NodeId) -> Option<AudioRolloffMode> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.rolloff_mode)
    }

    /// Authored distance-rolloff power-law exponent of one active source
    /// (`0.1..=10.0`, legacy default `1.0`; higher values fade faster).
    #[must_use]
    pub fn source_rolloff_factor(&self, owner: NodeId) -> Option<f32> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.rolloff_factor)
    }

    /// Authored custom rolloff anchors of one active source (default empty),
    /// or `None` when the owner is absent. Up to 32 uniform anchors in `0..=1`;
    /// only read for [`AudioRolloffMode::Custom`] (other modes ignore the
    /// curve for attenuation). The returned slice borrows the runtime
    /// descriptor.
    #[must_use]
    pub fn source_rolloff_custom_curve(&self, owner: NodeId) -> Option<&[f32]> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.rolloff_custom_curve.as_slice())
    }

    /// Authored minimum distance attenuation of one active source
    /// (`0.0..=1.0`, legacy default `0.0`). Applied before cone/occlusion.
    #[must_use]
    pub fn source_min_volume(&self, owner: NodeId) -> Option<f32> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.min_volume)
    }

    /// Authored maximum distance attenuation of one active source
    /// (`0.0..=1.0`, legacy default `1.0`). Applied before cone/occlusion.
    #[must_use]
    pub fn source_max_volume(&self, owner: NodeId) -> Option<f32> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.max_volume)
    }

    /// Authored metadata-only Unity `velocityUpdateMode` of one active source
    /// (`Auto` by default). Voxy derives Doppler velocity from synchronized
    /// positions identically for all modes.
    #[must_use]
    pub fn source_velocity_update_mode(&self, owner: NodeId) -> Option<AudioVelocityUpdateMode> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.velocity_update_mode)
    }

    /// Current spatial flag of one active source.
    #[must_use]
    pub fn source_spatial(&self, owner: NodeId) -> Option<bool> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.spatial)
    }

    /// Authored metadata-only Unity `AudioSource.spatialize` flag of one active
    /// source (default `false`), or `None` when the owner is absent. Voxy's
    /// analytic spatializer is used for a nonzero spatial weight unless an
    /// enabled listener `game.audio-hrtf-profile.v1` selects an FIR HRTF cue;
    /// no plug-in HRTF is loaded and this flag changes no calculation.
    #[must_use]
    pub fn source_spatialize(&self, owner: NodeId) -> Option<bool> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.spatialize)
    }

    /// Authored metadata-only Unity `AudioSource.spatializePostEffects` flag of
    /// one active source (default `false`), or `None` when the owner is
    /// absent. Voxy has no post-effect spatial stage, so it changes no
    /// calculation.
    #[must_use]
    pub fn source_spatialize_post_effects(&self, owner: NodeId) -> Option<bool> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.spatialize_post_effects)
    }

    /// Authored stereo balance of one active source (`-1.0` = full left,
    /// `1.0` = full right, default `0.0` = centre).
    #[must_use]
    pub fn source_pan_stereo(&self, owner: NodeId) -> Option<f32> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.pan_stereo)
    }

    /// Authored Unity-style stereo spread of one active source in degrees
    /// (`0.0` = legacy point source, `360.0` = equal-level diffuse stereo
    /// image), or `None` when the owner is absent.
    #[must_use]
    pub fn source_spread(&self, owner: NodeId) -> Option<f32> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.spread)
    }

    /// Authored optional continuous 2D↔3D spatial blend of one active source.
    /// `None` is the legacy boolean `spatial` behaviour; `Some(weight)` is the
    /// continuous blend (`0.0` = 2D, `1.0` = full 3D), only read while
    /// `spatial == true`.
    #[must_use]
    pub fn source_spatial_blend(&self, owner: NodeId) -> Option<Option<f32>> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.spatial_blend)
    }

    /// Effective 3D spatial weight of one active source: `0.0` for a
    /// non-spatial source, otherwise `spatial_blend.unwrap_or(1.0)`.
    #[must_use]
    pub fn source_spatial_weight(&self, owner: NodeId) -> Option<f32> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.spatial_weight())
    }

    /// Authored Doppler scale of one active source (`0.0` = disabled,
    /// `1.0` = full acoustic shift, legacy default).
    #[must_use]
    pub fn source_doppler_level(&self, owner: NodeId) -> Option<f32> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.doppler_level)
    }

    /// Current near/far range of one active source.
    #[must_use]
    pub fn source_range(&self, owner: NodeId) -> Option<(f32, f32)> {
        self.sources
            .get(&owner)
            .map(|entry| (entry.descriptor.near, entry.descriptor.far))
    }

    /// Effective playable clip interval `(start_seconds, end_seconds)` in
    /// absolute clip seconds for one active source, or `None` when the owner or
    /// voice is absent. Unrestricted legacy sources report `(0, clip duration)`;
    /// ranged sources report the mixer's frame-rounded range bounds.
    #[must_use]
    pub fn source_playback_range(&self, owner: NodeId) -> Option<(f32, f32)> {
        let voice = self.sources.get(&owner)?.voice?;
        let range = self.mixer.voice_range(voice)?;
        Some((range.start_seconds, range.end_seconds))
    }

    /// Sample-frame count of the clip currently backing one source, or `None`
    /// when the owner is unknown or no clip frame count is known (for example
    /// a restored stopped source with no pending seek). A live voice reports
    /// its mixer clip frame count; stopped/deferred/completed sources report
    /// the last resolved clip length. Sample frames at [`Self::sample_rate`]
    /// equal Unity's `AudioClip.samples` (one per stereo frame).
    #[must_use]
    pub fn source_clip_frames(&self, owner: NodeId) -> Option<u64> {
        let entry = self.sources.get(&owner)?;
        if let Some(voice) = entry.voice
            && let Some(frames) = self.mixer.voice_clip_frames(voice)
        {
            return Some(frames as u64);
        }
        (entry.clip_frames > 0).then_some(entry.clip_frames as u64)
    }

    /// Pending absolute clip sample-frame seek remembered for one source, or
    /// `None` when there is no pending seek (including after it was applied to
    /// a live voice, after [`Self::stop_source`], or for an unknown owner).
    /// Pending seeks exist only while no live mixer voice exists, e.g. for a
    /// capacity-deferred, stopped or completed one-shot source; the next
    /// started voice consumes the target.
    #[must_use]
    pub fn source_pending_seek_samples(&self, owner: NodeId) -> Option<u64> {
        self.sources.get(&owner)?.pending_seek
    }

    /// Current combined low-pass cutoff of one active source in Hz, or `None`
    /// when bypassed (non-spatial, no listener, `spatial_blend: Some(0.0)`, or
    /// unoccluded inside `near` with no custom cutoff curve). The combination is
    /// `min(air absorption, occlusion muffle, custom cutoff curve)` clamped to
    /// the Nyquist-safe spatial ceiling. A non-empty authored
    /// `custom_cutoff_curve` resolves `clamp(cutoff_hz * curve(t), 10..=20000)`
    /// (`t = 0` at `near`, `t = 1` at `far`) and engages this spatial low-pass
    /// even inside `near`; an empty curve keeps the exact legacy
    /// air/occlusion-only behavior. A partial `spatial_blend` reports the
    /// logarithmically blended cutoff between the spatial ceiling and the 3D
    /// cutoff. Restored checkpoints keep their saved cutoff and filter history
    /// until the next `synchronize` re-derives it.
    #[must_use]
    pub fn source_lowpass(&self, owner: NodeId) -> Option<f32> {
        let voice = self.sources.get(&owner)?.voice?;
        self.mixer.voice_lowpass(voice)
    }

    /// Combined scene-static/voxel occlusion gain of one active source from the
    /// latest snapshot in `[0, 1]`. Restored checkpoints report `1.0` until the
    /// next `synchronize` re-derives occlusion from scene geometry (including
    /// authored voxel cells when present).
    #[must_use]
    pub fn source_occlusion(&self, owner: NodeId) -> Option<f32> {
        self.sources.get(&owner).map(|entry| entry.occlusion_gain)
    }

    /// Front/back + elevation pinna cutoff in Hz for one active source, or
    /// `None` when bypassed (level front-hemisphere/center, non-spatial,
    /// listenerless, coincident) or unknown. Restored checkpoints keep their
    /// saved pinna cutoff/memory until the next `synchronize` re-derives the
    /// cue from listener/source geometry.
    #[must_use]
    pub fn source_pinna_cutoff(&self, owner: NodeId) -> Option<f32> {
        let voice = self.sources.get(&owner)?.voice?;
        self.mixer.pinna(voice)
    }

    /// Full front/back + elevation pinna cue for one source. `None` when every
    /// cue is bypassed (level front-hemisphere/center, non-spatial,
    /// listenerless, coincident, `spatial_blend: Some(0.0)`) or unknown. A
    /// partial `spatial_blend` reports the applied blended cue (logarithmic
    /// cutoff, linearly scaled notch/elevation cues). A restored legacy
    /// cutoff-only checkpoint reports `Some` with zero notch/elevation
    /// components until the next sync re-derives the cue from scene geometry.
    #[must_use]
    pub fn source_pinna_cue(&self, owner: NodeId) -> Option<PinnaCue> {
        self.sources.get(&owner)?.pinna
    }

    /// Selected HRTF profile direction index for one source from the latest
    /// synchronize (`game.audio-hrtf-profile.v1`), or `None` when no profile
    /// cue matched, the owner is unknown, or the runtime was restored from a
    /// checkpoint before another synchronize. The reported index is the
    /// primary nearest direction; when the listener profile sets
    /// `interpolate: true` the installed taps are the angular-proximity blend
    /// of this direction and `source_hrtf_blend(owner).second_direction_index`.
    /// The cue is applied only for an effective spatial weight above zero;
    /// `spatial_blend` crossfades the profile taps toward the identity response.
    #[must_use]
    pub fn source_hrtf_direction(&self, owner: NodeId) -> Option<usize> {
        Some(self.sources.get(&owner)?.hrtf_blend?.direction_index)
    }

    /// Nearest-two HRTF direction selection and angular-proximity weights for
    /// one source from the latest synchronize, or `None` when no profile cue
    /// matched, the owner is unknown, or a checkpoint restore preceded the
    /// next synchronize. For `interpolate: false`, an exact direction hit or a
    /// single-direction profile, `direction_weight` is `1.0` and
    /// `second_direction_index` is `None`; a blended selection reports both
    /// indices and weights summing to `1.0`.
    #[must_use]
    pub fn source_hrtf_blend(&self, owner: NodeId) -> Option<HrtfDirectionBlend> {
        self.sources.get(&owner)?.hrtf_blend
    }

    /// `[primary, secondary]` HRTF direction weights for one source from the
    /// latest synchronize, or `None` when no profile cue matched, the owner is
    /// unknown, or a checkpoint restore preceded the next synchronize. The
    /// pair sums to `1.0`; nearest-only selection reports `[1.0, 0.0]`.
    #[must_use]
    pub fn source_hrtf_direction_weights(&self, owner: NodeId) -> Option<[f32; 2]> {
        Some(self.sources.get(&owner)?.hrtf_blend?.weights())
    }

    /// Effective per-ear HRTF taps currently installed on one source's voice,
    /// or `None` when HRTF is bypassed (no profile cue, effective weight zero,
    /// or no live voice). Restored checkpoints keep their saved taps and
    /// convolution history until the next synchronize re-derives the selection.
    #[must_use]
    pub fn source_hrtf_taps(&self, owner: NodeId) -> Option<HrtfTaps> {
        let voice = self.sources.get(&owner)?.voice?;
        self.mixer.voice_hrtf(voice)
    }

    /// Directional cone gain of one source from the latest snapshot in `[0, 1]`.
    /// `1.0` for a missing cone/forward, non-spatial source, listenerless
    /// source, or `outer_cone_degrees >= 360`. Restored checkpoints report `1.0`
    /// until the next `synchronize` re-derives the forward axis and cone from
    /// scene geometry (saved channel gains still carry the last applied gain).
    #[must_use]
    pub fn source_cone_gain(&self, owner: NodeId) -> Option<f32> {
        self.sources.get(&owner).map(|entry| entry.cone_gain)
    }

    /// Current post-mix reverb settings installed in the mixer, or `None` when
    /// bypassed. Restored checkpoints keep their saved reverb state/config until
    /// the next `synchronize` re-derives it from the scene.
    #[must_use]
    pub fn reverb(&self) -> Option<ReverbSettings> {
        self.mixer.reverb()
    }

    /// Playback asset currently selected for one source, or `None` for an
    /// unknown owner.
    ///
    /// Legacy sources report their authored (or localized snapshot)
    /// `descriptor.asset`. A `game.audio-random-container.v1` source reports
    /// the variant selected for the current voice: the first choice after a
    /// sync and the next sequential/random choice after each loop wrap (a new
    /// playback start also selects a new variant). Selection state is exposed
    /// for diagnostics and does not restart or reselect anything.
    #[must_use]
    pub fn source_current_asset(&self, owner: NodeId) -> Option<&str> {
        let entry = self.sources.get(&owner)?;
        match &entry.variants {
            Some(state) => state.assets.get(state.selected).map(String::as_str),
            None => Some(entry.descriptor.asset.as_str()),
        }
    }

    /// Alias for [`Self::source_current_asset`].
    #[must_use]
    pub fn source_asset(&self, owner: NodeId) -> Option<&str> {
        self.source_current_asset(owner)
    }
}
