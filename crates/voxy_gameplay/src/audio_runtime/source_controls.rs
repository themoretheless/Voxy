//! Per-source controls and introspection for [`SceneAudioRuntime`].
//!
//! Split from `audio_runtime.rs` to keep the runtime production line count
//! within the source budget. Behaviour is unchanged.
use super::*;

impl SceneAudioRuntime {
    /// Changes looping for one active source without restarting it. Enabling
    /// looping while a non-looping ITD voice is in its drain tail cancels the
    /// tail, restarts the loop at cursor 0 and keeps ITD delay history; the
    /// descriptor and mixer looping state agree and checkpoint invariants hold.
    /// # Errors
    /// Rejects mixer failures for valid voices.
    pub fn set_source_looping(
        &mut self,
        owner: NodeId,
        looping: bool,
    ) -> Result<bool, GameplayError> {
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        if let Some(voice) = entry.voice {
            self.mixer
                .set_looping(voice, looping)
                .map_err(|error| error.to_string())?;
        }
        entry.descriptor.looping = looping;
        Ok(true)
    }

    /// Returns whether one active source loops.
    #[must_use]
    pub fn source_looping(&self, owner: NodeId) -> Option<bool> {
        let voice = self.sources.get(&owner)?.voice?;
        self.mixer.looping(voice)
    }

    /// Changes the base/user pitch for one active source.
    ///
    /// The base pitch is independent of the Doppler multiplier derived by
    /// [`Self::synchronize_at`]/[`Self::synchronize_published_at`]. The effective
    /// mixer speed becomes `clamp(base_pitch * doppler, 0.25..=4.0)`, applied
    /// without restarting the voice. The base pitch persists while the source
    /// owner remains active (including across publication replacement), is saved
    /// in checkpoints, and resets to `1.0` when the source is removed/re-added.
    ///
    /// Returns `Ok(false)` without changing the base pitch when the owner is
    /// absent or has no active mixer voice (for example after
    /// [`Self::stop_source`], until a publication change creates a new voice).
    /// The mixer speed is applied before the base pitch is stored, so a mixer
    /// failure leaves both the base pitch and effective speed unchanged.
    /// # Errors
    /// Rejects nonfinite base pitches outside `0.25..=4` or mixer failures.
    pub fn set_source_pitch(&mut self, owner: NodeId, speed: f32) -> Result<bool, GameplayError> {
        if !speed.is_finite() || !(0.25..=4.0).contains(&speed) {
            return Err("source pitch must be within 0.25..=4".into());
        }
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        let Some(voice) = entry.voice else {
            return Ok(false);
        };
        let effective = effective_pitch(speed, entry.doppler_pitch);
        self.mixer
            .set_speed(voice, effective)
            .map_err(|error| error.to_string())?;
        entry.base_pitch = speed;
        Ok(true)
    }

    /// Effective playback speed of one active source: base pitch multiplied by
    /// the last Doppler multiplier and clamped to `0.25..=4.0`. Without Doppler
    /// this equals the value set by [`Self::set_source_pitch`] (default `1.0`).
    /// Use [`Self::source_base_pitch`] for the authored/user pitch and
    /// [`Self::source_doppler_pitch`] for the Doppler multiplier.
    #[must_use]
    pub fn source_pitch(&self, owner: NodeId) -> Option<f32> {
        let voice = self.sources.get(&owner)?.voice?;
        self.mixer.speed(voice)
    }

    /// Authored/user base pitch of one active source (default `1.0`), excluding
    /// Doppler; this is the value saved by checkpoints.
    #[must_use]
    pub fn source_base_pitch(&self, owner: NodeId) -> Option<f32> {
        self.sources.get(&owner).map(|entry| entry.base_pitch)
    }

    /// Last Doppler multiplier of one active source (`1.0` before any
    /// elapsed-time sync, while stationary, or for non-spatial/listenerless
    /// sources). Includes the `doppler_level` and `spatial_blend` scaling
    /// (`1 + level * spatial_weight * (raw - 1)`).
    #[must_use]
    pub fn source_doppler_pitch(&self, owner: NodeId) -> Option<f32> {
        self.sources.get(&owner).map(|entry| entry.doppler_pitch)
    }

    /// Derived world-space velocity of one active source in m/s, as computed by
    /// the most recent synchronization; zero for the first/spawn/invalid-dt sync.
    #[must_use]
    pub fn source_velocity(&self, owner: NodeId) -> Option<[f32; 3]> {
        self.sources.get(&owner).map(|entry| entry.velocity)
    }

    /// Derived world-space velocity of the active listener in m/s from the most
    /// recent synchronization, or `None` when there is no listener. Zero for the
    /// first sync, invalid elapsed time, or a listener that just appeared.
    #[must_use]
    pub fn listener_velocity(&self) -> Option<[f32; 3]> {
        self.listener.map(|_| self.listener_velocity)
    }

    /// Authored master volume of the active listener in `[0, 1]`, or `None`
    /// when there is no active listener. With no listener the runtime uses the
    /// legacy bypass value `1.0`.
    #[must_use]
    pub fn listener_volume(&self) -> Option<f32> {
        self.listener.map(|listener| listener.volume)
    }

    /// Authored metadata-only listener `velocity_update_mode` (`Auto` by
    /// default), or `None` when there is no active listener. Voxy derives
    /// Doppler velocity from positions identically for every mode.
    #[must_use]
    pub fn listener_velocity_update_mode(&self) -> Option<AudioVelocityUpdateMode> {
        self.listener.map(|listener| listener.velocity_update_mode)
    }

    /// Sets the active listener's metadata-only `velocity_update_mode` and
    /// returns `Ok(true)`; `Ok(false)` when no active listener exists. The
    /// setting lasts until the next `synchronize` re-derives the listener from
    /// its authored scene descriptor. Doppler calculations are unchanged.
    /// # Errors
    /// Never fails for a known listener.
    pub fn set_listener_velocity_update_mode(
        &mut self,
        mode: AudioVelocityUpdateMode,
    ) -> Result<bool, GameplayError> {
        let Some(listener) = self.listener.as_mut() else {
            return Ok(false);
        };
        listener.velocity_update_mode = mode;
        Ok(true)
    }

    /// Sets the active listener's master output volume in `[0, 1]` immediately.
    /// `1.0` is the exact legacy bypass. Returns `Ok(false)` when no active
    /// listener exists. The setting lasts until the next `synchronize` re-derives
    /// the listener from its authored scene descriptor.
    /// # Errors
    /// Rejects nonfinite or out-of-range volume.
    pub fn set_listener_volume(&mut self, volume: f32) -> Result<bool, GameplayError> {
        if !volume.is_finite() || !(0.0..=1.0).contains(&volume) {
            return Err("audio listener volume must be within 0..=1".into());
        }
        let Some(listener) = self.listener.as_mut() else {
            return Ok(false);
        };
        listener.volume = volume;
        Ok(true)
    }

    /// Whether the active listener is paused, or `None` when there is no
    /// active listener. Pausing freezes the entire mixer (cursors, ramps,
    /// filters and reverb tails) while rendering silence; resuming continues
    /// the saved timeline bit-exactly.
    #[must_use]
    pub fn listener_paused(&self) -> Option<bool> {
        self.listener.map(|listener| listener.pause)
    }

    /// Sets the active listener pause flag immediately. Returns `Ok(false)`
    /// when no active listener exists. Paused renders emit stereo silence and
    /// do not advance the mixer; unpausing resumes from the same state.
    pub fn set_listener_paused(&mut self, paused: bool) -> Result<bool, GameplayError> {
        let Some(listener) = self.listener.as_mut() else {
            return Ok(false);
        };
        listener.pause = paused;
        Ok(true)
    }

    /// Alias for [`Self::listener_paused`] matching the authored `pause` field.
    #[must_use]
    pub fn listener_pause(&self) -> Option<bool> {
        self.listener_paused()
    }

    /// Alias for [`Self::set_listener_paused`].
    /// # Errors
    /// Same as [`Self::set_listener_paused`].
    pub fn set_listener_pause(&mut self, pause: bool) -> Result<bool, GameplayError> {
        self.set_listener_paused(pause)
    }

    /// Sets the authored per-source post-mix reverb send in `[0, 1]` for one
    /// active source without restarting it. This is the raw Voxy `reverb_send`
    /// factor; the mixer receives [`AudioSource::effective_reverb_send`]
    /// (`reverb_send * reverb_zone_mix`, clamped, zero while a reverb bypass is
    /// set). Dry bus output is unaffected; `1.0` is the legacy full send and
    /// `0.0` removes the source from the wet input (existing shared reverb tail
    /// is unaffected). Returns `Ok(false)` when the owner is absent.
    /// # Errors
    /// Rejects nonfinite/out-of-range sends or mixer failures.
    pub fn set_source_reverb_send(
        &mut self,
        owner: NodeId,
        send: f32,
    ) -> Result<bool, GameplayError> {
        if !send.is_finite() || !(0.0..=1.0).contains(&send) {
            return Err("audio reverb send must be 0..1".into());
        }
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        entry.descriptor.reverb_send = send;
        self.reapply_source_reverb_send(owner)
    }

    /// Per-source post-mix reverb send (the raw authored
    /// [`AudioSource::reverb_send`]), or `None` when the owner is absent. Use
    /// [`Self::source_effective_reverb_send`] for the value actually installed
    /// in the mixer after `reverb_zone_mix` and bypasses.
    #[must_use]
    pub fn source_reverb_send(&self, owner: NodeId) -> Option<f32> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.reverb_send)
    }

    /// Authored Unity-style `reverbZoneMix` scale in `0..=1` for one active
    /// source (legacy/default `1.0`), or `None` when the owner is absent.
    #[must_use]
    pub fn source_reverb_zone_mix(&self, owner: NodeId) -> Option<f32> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.reverb_zone_mix)
    }

    /// Effective per-source reverb send derived from the descriptor:
    /// `reverb_send * reverb_zone_mix` clamped to `0..=1`, or `0.0` when
    /// `bypass_reverb_zones` or `bypass_listener_effects` is set. `None` for an
    /// unknown owner.
    #[must_use]
    pub fn source_effective_reverb_send(&self, owner: NodeId) -> Option<f32> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.effective_reverb_send())
    }

    /// Whether one active source currently bypasses reverb zones
    /// ([`AudioSource::bypass_reverb_zones`]), or `None` for an unknown owner.
    #[must_use]
    pub fn source_bypass_reverb_zones(&self, owner: NodeId) -> Option<bool> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.bypass_reverb_zones)
    }

    /// Whether one active source currently bypasses listener-level effects
    /// ([`AudioSource::bypass_listener_effects`]), or `None` for an unknown
    /// owner.
    #[must_use]
    pub fn source_bypass_listener_effects(&self, owner: NodeId) -> Option<bool> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.bypass_listener_effects)
    }

    /// Changes the authored `reverb_zone_mix` in `[0, 1]` for one active source
    /// and re-applies the effective mixer send without restarting its voice.
    /// `1.0` restores the raw `reverb_send`; `0.0` keeps the source dry-only.
    /// Returns `Ok(false)` for an absent owner.
    /// # Errors
    /// Rejects nonfinite/out-of-range values or mixer failures.
    pub fn set_source_reverb_zone_mix(
        &mut self,
        owner: NodeId,
        mix: f32,
    ) -> Result<bool, GameplayError> {
        if !mix.is_finite() || !(0.0..=1.0).contains(&mix) {
            return Err("audio reverb zone mix must be 0..1".into());
        }
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        entry.descriptor.reverb_zone_mix = mix;
        self.reapply_source_reverb_send(owner)
    }

    /// Toggles `bypass_reverb_zones` for one active source and re-applies the
    /// effective reverb send without restarting its voice. `true` zeroes only
    /// the wet send; dry output, filters, listener pause/volume and spatial
    /// cues are untouched. Returns `Ok(false)` for an absent owner.
    /// # Errors
    /// Rejects mixer failures.
    pub fn set_source_bypass_reverb_zones(
        &mut self,
        owner: NodeId,
        bypass: bool,
    ) -> Result<bool, GameplayError> {
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        entry.descriptor.bypass_reverb_zones = bypass;
        self.reapply_source_reverb_send(owner)
    }

    /// Toggles the `bypass_listener_effects` umbrella for one active source and
    /// re-applies the effective reverb send without restarting its voice. `true`
    /// makes the source ignore listener pause and listener volume (as if both
    /// `ignore_listener_*` flags were set) and zeroes its reverb send; source
    /// filters, spatial propagation, bus/mixer gains and mute are untouched.
    /// The other listener effects apply from the next render. Returns
    /// `Ok(false)` for an absent owner.
    /// # Errors
    /// Rejects mixer failures.
    pub fn set_source_bypass_listener_effects(
        &mut self,
        owner: NodeId,
        bypass: bool,
    ) -> Result<bool, GameplayError> {
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        entry.descriptor.bypass_listener_effects = bypass;
        self.reapply_source_reverb_send(owner)
    }

    /// Installs the descriptor's effective reverb send on the live voice
    /// without restarting it. Returns `Ok(false)` when the owner is absent.
    fn reapply_source_reverb_send(&mut self, owner: NodeId) -> Result<bool, GameplayError> {
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        let send = entry.descriptor.effective_reverb_send();
        if let Some(voice) = entry.voice {
            self.mixer
                .set_reverb_send(voice, send)
                .map_err(|error| error.to_string())?;
        }
        Ok(true)
    }

    /// Applied authored source filter chain of one active source: distortion →
    /// low-pass → high-pass → chorus → echo → per-voice reverb filter, with the
    /// default empty chain reported when no filter component is authored. `None`
    /// when the owner or its mixer voice is absent. For a low-pass with a
    /// non-empty authored `custom_cutoff_curve`, `cutoff_hz` stays the authored
    /// base cutoff, `custom_cutoff_curve` is carried, and `applied_cutoff_hz`
    /// is the distance-resolved cutoff currently installed in the biquad
    /// (`None` for the legacy empty-curve path, where `cutoff_hz` applies).
    #[must_use]
    pub fn source_filters(&self, owner: NodeId) -> Option<voxy_audio::AudioFilterSettings> {
        let voice = self.sources.get(&owner)?.voice?;
        self.mixer.voice_filters(voice)
    }

    /// Applied per-voice reverb filter of one active source, or `None` when the
    /// owner/voice is absent or has no `AudioReverbFilter` component. The
    /// descriptor is re-derived from the scene on every sync; parameter-only
    /// changes retune the restored voice and a `room`/pre-delay change rebuilds
    /// only the reverb delay lines.
    #[must_use]
    pub fn source_reverb_filter(
        &self,
        owner: NodeId,
    ) -> Option<voxy_audio::AudioReverbFilterSettings> {
        let voice = self.sources.get(&owner)?.voice?;
        self.mixer.voice_reverb_filter(voice)
    }

    /// Derived signed Woodworth ITD seconds for one active source, or `None`
    /// when the owner/voice is absent. Positive means the source is to the
    /// listener's right (right ear leads, left ear delayed); center/front/back,
    /// non-spatial and listenerless sources report `0.0`. A partial
    /// `spatial_blend` scales the combined elevation + Woodworth ITD by its
    /// effective weight (`source_itd` reports the applied value).
    #[must_use]
    pub fn source_itd(&self, owner: NodeId) -> Option<f32> {
        let entry = self.sources.get(&owner)?;
        let voice = entry.voice?;
        self.mixer.voice_itd(voice)
    }

    /// Derived head-shadow strength in `[0, 1]` for one active source, or `None`
    /// when the owner/voice is absent. `0` for center/front/back, non-spatial
    /// and listenerless sources; `1` at ±90°. A partial `spatial_blend` scales
    /// the applied strength by its effective weight.
    #[must_use]
    pub fn source_head_shadow(&self, owner: NodeId) -> Option<f32> {
        let entry = self.sources.get(&owner)?;
        let voice = entry.voice?;
        self.mixer.head_shadow(voice)
    }

    /// Seeks one source to an absolute clip time in seconds (Unity
    /// `AudioSource.time` parity). Returns `Ok(false)` for an unknown owner.
    ///
    /// Seeks use absolute clip time, never an `AudioRange` start: seconds are
    /// rounded to the nearest clip sample frame at the runtime/clip sample rate
    /// and clamped like [`Self::set_source_time_samples`]. Rounding (half away
    /// from zero) makes `set_source_time(owner, source_time(owner)?)` return to
    /// the same frame instead of drifting one sample low; use
    /// [`Self::set_source_time_samples`] for an exact frame target. A ranged
    /// source clamps into `[range.start, range.end - 1]`; otherwise the
    /// target clamps into `[0, clip frames - 1]`. Targets at/past the playable
    /// end therefore seek to the last playable frame for both looping and
    /// non-looping sources. The seek itself never modulo-wraps: a looping
    /// voice wraps on its next frame advance, and a one-shot releases after
    /// playing that last frame. `seconds == 0.0` is valid; negative or
    /// non-finite times are rejected before any state changes.
    ///
    /// A live voice (playing or paused) has its cursor moved in place:
    /// the mixer voice id, looping state, range, gain, pitch, filter/spatial
    /// settings are preserved while filter/delay histories are reset as a
    /// playback discontinuity. When the owner exists but has no live voice
    /// (capacity-deferred, stopped, or a completed one-shot), the target is
    /// remembered as a pending seek that [`Self::source_time`] and
    /// [`Self::source_time_samples`] report immediately and that the next
    /// started voice applies. Explicit [`Self::stop_source`] discards a
    /// pending seek; an absent owner leaves no pending state.
    ///
    /// This is an alias for [`Self::set_source_time`].
    /// # Errors
    /// Rejects negative/non-finite times or mixer failures for a live voice.
    pub fn seek_source(&mut self, owner: NodeId, seconds: f64) -> Result<bool, GameplayError> {
        self.set_source_time(owner, seconds)
    }

    /// Seeks one source to an absolute clip time in seconds (Unity
    /// `AudioSource.time` parity). See [`Self::seek_source`] for the complete
    /// playing, paused, deferred, stopped and range/clamping semantics.
    /// # Errors
    /// Rejects negative/non-finite times or mixer failures for a live voice.
    pub fn set_source_time(&mut self, owner: NodeId, seconds: f64) -> Result<bool, GameplayError> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err("audio source time must be finite and nonnegative".into());
        }
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        // Rounding keeps `set_source_time(owner, source_time(owner)?)`
        // idempotent at the sample level (frame/f64 rounding can land a hair
        // below the original frame). A finite huge time saturates to u64::MAX
        // here and is clamped to the last playable frame by the mixer (or by
        // the pending-seek clamp).
        let frame = (seconds * f64::from(self.rate)).round() as u64;
        apply_source_seek(&mut self.mixer, entry, self.rate, frame)?;
        Ok(true)
    }

    /// Seeks one source to an absolute clip sample-frame index (Unity
    /// `AudioSource.timeSamples` parity). Returns `Ok(false)` for an unknown
    /// owner.
    ///
    /// Frames are sample positions at the clip's sample rate (one per stereo
    /// frame, matching Unity's `AudioClip.samples`/`AudioSource.timeSamples`,
    /// not one per channel value). The runtime only accepts clips whose rate
    /// equals its own, so the clip rate is always the runtime rate. Out-of-
    /// bounds targets clamp exactly like [`Self::set_source_time`] (including
    /// active `AudioRange` bounds); the actual cursor is readable through
    /// [`Self::source_time_samples`]. The same playing/paused/deferred/
    /// stopped pending-seek rules apply.
    ///
    /// This is an alias for [`Self::set_source_time_samples`].
    /// # Errors
    /// Rejects mixer failures for a live voice.
    pub fn seek_source_samples(
        &mut self,
        owner: NodeId,
        samples: u64,
    ) -> Result<bool, GameplayError> {
        self.set_source_time_samples(owner, samples)
    }

    /// Seeks one source to an absolute clip sample-frame index (Unity
    /// `AudioSource.timeSamples` parity). See [`Self::seek_source_samples`]
    /// for the frame unit and clamping semantics.
    /// # Errors
    /// Rejects mixer failures for a live voice.
    pub fn set_source_time_samples(
        &mut self,
        owner: NodeId,
        samples: u64,
    ) -> Result<bool, GameplayError> {
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        apply_source_seek(&mut self.mixer, entry, self.rate, samples)?;
        Ok(true)
    }

    /// Current absolute clip time in seconds for one source, or `None` when
    /// the owner has no live voice and no pending seek.
    ///
    /// For a live (playing or paused) voice this is the exact sample cursor
    /// divided by the clip sample rate in `f64`; a one-shot draining its
    /// filter/ITD tail reports its end time. Without a live voice it reports
    /// the pending seek target recorded by [`Self::set_source_time`] /
    /// [`Self::set_source_time_samples`]; stopped, completed and
    /// capacity-deferred sources without a pending seek return `None`.
    /// `AudioRange` is not subtracted: values stay absolute clip seconds in
    /// `0..=clip duration`.
    #[must_use]
    pub fn source_time(&self, owner: NodeId) -> Option<f64> {
        self.source_time_samples(owner)
            .map(|samples| samples as f64 / f64::from(self.rate))
    }

    /// Current absolute clip sample-frame index for one source, or `None`
    /// when the owner has no live voice and no pending seek.
    ///
    /// Frames are per-channel sample positions at the clip sample rate (the
    /// runtime rejects clips whose rate differs from its own, so this is the
    /// runtime rate): the same unit as Unity's `AudioSource.timeSamples` and
    /// `AudioClip.samples`. A live (playing or paused) voice reports its mixer
    /// cursor, including the playable end while a one-shot drains its tail;
    /// without a live voice the pending seek target is reported (possibly
    /// clamped to the playable range when the clip is known).
    #[must_use]
    pub fn source_time_samples(&self, owner: NodeId) -> Option<u64> {
        let entry = self.sources.get(&owner)?;
        if let Some(voice) = entry.voice
            && let Some(cursor) = self.mixer.voice_cursor(voice)
        {
            return Some(cursor);
        }
        entry.pending_seek
    }

    /// Whether one active source is paused.
    #[must_use]
    pub fn source_paused(&self, owner: NodeId) -> Option<bool> {
        self.sources.get(&owner).map(|entry| entry.paused_override)
    }

    /// Authored gain of one active source (local gain overrides included).
    #[must_use]
    pub fn source_gain(&self, owner: NodeId) -> Option<f32> {
        self.sources.get(&owner).map(|entry| entry.descriptor.gain)
    }

    /// Routes one active source to another mixer bus.
    /// # Errors
    /// Rejects invalid buses or mixer failures.
    pub fn set_source_bus(&mut self, owner: NodeId, bus: usize) -> Result<bool, GameplayError> {
        if bus >= self.buses {
            return Err("invalid audio bus".into());
        }
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        if let Some(voice) = entry.voice {
            self.mixer
                .set_voice_bus(voice, bus)
                .map_err(|error| error.to_string())?;
        }
        entry.descriptor.bus = u16::try_from(bus).unwrap_or(u16::MAX);
        // Keep the effective output bus in step for a source that has no live
        // voice: `play_source` uses it to start the new voice on the bus last
        // chosen by this setter (the next sync re-derives it from the snapshot).
        entry.output_bus = u16::try_from(bus).unwrap_or(u16::MAX);
        Ok(true)
    }

    /// Current bus of one active source.
    #[must_use]
    pub fn source_bus(&self, owner: NodeId) -> Option<usize> {
        let voice = self.sources.get(&owner)?.voice?;
        self.mixer.voice_bus(voice)
    }

    /// Ramps one active source gain over output frames.
    /// # Errors
    /// Rejects invalid gains or mixer failures.
    pub fn ramp_source_gain(
        &mut self,
        owner: NodeId,
        gain: f32,
        frames: u32,
    ) -> Result<bool, GameplayError> {
        if !gain.is_finite() || !(0.0..=1.0).contains(&gain) {
            return Err("invalid audio source gain".into());
        }
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        let target = if entry.descriptor.mute {
            0.0
        } else {
            gain * entry.mixer_gain
        };
        if let Some(voice) = entry.voice {
            self.mixer
                .ramp_voice_gain(voice, target, frames)
                .map_err(|error| error.to_string())?;
        }
        entry.descriptor.gain = gain;
        entry.voice_gain_target = target;
        Ok(true)
    }

    /// Ramps one active source gain over wall-clock seconds.
    /// # Errors
    /// Rejects invalid gains/times or mixer failures.
    pub fn fade_source_gain(
        &mut self,
        owner: NodeId,
        gain: f32,
        seconds: f32,
    ) -> Result<bool, GameplayError> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err("invalid audio fade duration".into());
        }
        let frames = (seconds * self.rate as f32).round().max(0.0) as u32;
        self.ramp_source_gain(owner, gain, frames)
    }

    /// Enables or disables spatial routing for one active source, reapplying
    /// stereo gains, the latest snapshot's cone and occlusion gains, and the
    /// combined air-absorption/occlusion-muffle low-pass, signed Woodworth ITD,
    /// head-shadow strength and front/back+elevation pinna cue for the current
    /// geometry. A locally enabled source uses its stored snapshot forward,
    /// cone, and occlusion until the next `synchronize` re-derives them; a
    /// restored checkpoint has no stored forward/cone until that sync, so cone
    /// gain is `1.0` in the meantime.
    /// # Errors
    /// Rejects mixer failures for valid voices.
    pub fn set_source_spatial(
        &mut self,
        owner: NodeId,
        spatial: bool,
    ) -> Result<bool, GameplayError> {
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        entry.descriptor.spatial = spatial;
        self.reapply_source_spatial_route(owner)
    }

    /// Changes spatial near/far range for one active source and re-applies gains,
    /// the latest snapshot's cone and occlusion gains, the combined
    /// air-absorption and occlusion-muffle low-pass, the derived signed
    /// Woodworth ITD, the head-shadow strength and the pinna cue.
    /// # Errors
    /// Rejects invalid ranges or mixer failures.
    pub fn set_source_range(
        &mut self,
        owner: NodeId,
        near: f32,
        far: f32,
    ) -> Result<bool, GameplayError> {
        if !near.is_finite() || !far.is_finite() || near < 0.0 || far <= near {
            return Err("invalid audio source range".into());
        }
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        entry.descriptor.near = near;
        entry.descriptor.far = far;
        self.reapply_source_spatial_route(owner)
    }

    /// Changes the Unity-style stereo spread of one active source in degrees
    /// (`0..=360`) and re-applies its stereo gains for the current geometry
    /// without restarting the voice. `0` keeps the exact legacy point-source
    /// route; positive values power-average the equal-power azimuthal gain
    /// pair over virtual directions spanning the source azimuth `± spread / 2`,
    /// widening the image to an equal-level diffuse pair at `360`. The
    /// effective spatial weight, rolloff, cone, occlusion and actual-azimuth
    /// ITD/head-shadow/pinna/low-pass cues are unchanged (a non-spatial or
    /// `spatial_blend: Some(0.0)` source ignores spread). Returns `Ok(false)`
    /// when the owner is absent.
    /// # Errors
    /// Rejects nonfinite spreads outside `0..=360` or mixer failures.
    pub fn set_source_spread(&mut self, owner: NodeId, spread: f32) -> Result<bool, GameplayError> {
        if !spread_valid(spread) {
            return Err("audio source spread must be within 0..=360".into());
        }
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        entry.descriptor.spread = spread;
        self.reapply_source_spatial_route(owner)
    }

    /// Changes the distance-rolloff power-law exponent in `0.1..=10.0` for one
    /// active source and re-applies its spatial gains (the distance attenuation
    /// stage, then cone/occlusion/spread/blend/pan) without restarting the
    /// voice. `1.0` is the exact legacy curve. Returns `Ok(false)` when the
    /// owner is absent.
    /// # Errors
    /// Rejects nonfinite/out-of-range factors or mixer failures.
    pub fn set_source_rolloff_factor(
        &mut self,
        owner: NodeId,
        rolloff_factor: f32,
    ) -> Result<bool, GameplayError> {
        if !rolloff_factor.is_finite()
            || !(AUDIO_SOURCE_ROLLOFF_FACTOR_MIN..=AUDIO_SOURCE_ROLLOFF_FACTOR_MAX)
                .contains(&rolloff_factor)
        {
            return Err("audio source rolloff factor must be within 0.1..=10".into());
        }
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        entry.descriptor.rolloff_factor = rolloff_factor;
        self.reapply_source_spatial_route(owner)
    }

    /// Changes the distance-rolloff mode for one active source and re-applies
    /// its spatial gains (distance attenuation, then spread/cone/occlusion/
    /// blend/pan) without restarting the voice. Switching to
    /// [`AudioRolloffMode::Custom`] requires a non-empty
    /// [`AudioSource::rolloff_custom_curve`]; switching back to `Legacy`,
    /// `Linear` or `Logarithmic` ignores (but keeps) the authored curve.
    /// Returns `Ok(false)` when the owner is absent.
    /// # Errors
    /// Rejects `Custom` without a non-empty curve or mixer failures.
    pub fn set_source_rolloff_mode(
        &mut self,
        owner: NodeId,
        mode: AudioRolloffMode,
    ) -> Result<bool, GameplayError> {
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        if mode == AudioRolloffMode::Custom && entry.descriptor.rolloff_custom_curve.is_empty() {
            return Err("audio source custom rolloff requires a non-empty curve".into());
        }
        entry.descriptor.rolloff_mode = mode;
        self.reapply_source_spatial_route(owner)
    }

    /// Replaces the custom rolloff anchors for one active source and re-applies
    /// its spatial gains without restarting the voice. Accepts up to 32 finite
    /// anchors in `0..=1`; a non-empty curve is required while the source's
    /// mode is [`AudioRolloffMode::Custom`], while non-custom modes accept an
    /// empty curve and ignore non-empty anchors for attenuation. Returns
    /// `Ok(false)` when the owner is absent.
    /// # Errors
    /// Rejects invalid anchors, an empty curve in `Custom` mode or mixer
    /// failures.
    pub fn set_source_rolloff_custom_curve(
        &mut self,
        owner: NodeId,
        curve: &[f32],
    ) -> Result<bool, GameplayError> {
        if !rolloff_custom_curve_valid(curve) {
            return Err(
                "audio source rolloff custom curve must hold at most 32 finite anchors within 0..=1"
                    .into(),
            );
        }
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        if entry.descriptor.rolloff_mode == AudioRolloffMode::Custom && curve.is_empty() {
            return Err("audio source custom rolloff requires a non-empty curve".into());
        }
        entry.descriptor.rolloff_custom_curve = curve.to_vec();
        self.reapply_source_spatial_route(owner)
    }

    /// Changes the minimum distance attenuation floor in `0.0..=1.0` for one
    /// active source and re-applies its spatial gains without restarting the
    /// voice. The floor applies to the distance stage only (cone/occlusion can
    /// multiply below it); it must not exceed the current `max_volume`.
    /// Returns `Ok(false)` for an absent owner.
    /// # Errors
    /// Rejects nonfinite/out-of-range values, `min_volume > max_volume` or
    /// mixer failures.
    pub fn set_source_min_volume(
        &mut self,
        owner: NodeId,
        min_volume: f32,
    ) -> Result<bool, GameplayError> {
        if !min_volume.is_finite() || !(0.0..=1.0).contains(&min_volume) {
            return Err("audio source min volume must be within 0..=1".into());
        }
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        if min_volume > entry.descriptor.max_volume {
            return Err("audio source min volume must not exceed max volume".into());
        }
        entry.descriptor.min_volume = min_volume;
        self.reapply_source_spatial_route(owner)
    }

    /// Changes the maximum distance attenuation cap in `0.0..=1.0` for one
    /// active source and re-applies its spatial gains without restarting the
    /// voice. The cap applies to the distance stage only (authored gain, mute,
    /// pan and mixer gain are never capped); it must not fall below the current
    /// `min_volume`. Returns `Ok(false)` for an absent owner.
    /// # Errors
    /// Rejects nonfinite/out-of-range values, `max_volume < min_volume` or
    /// mixer failures.
    pub fn set_source_max_volume(
        &mut self,
        owner: NodeId,
        max_volume: f32,
    ) -> Result<bool, GameplayError> {
        if !max_volume.is_finite() || !(0.0..=1.0).contains(&max_volume) {
            return Err("audio source max volume must be within 0..=1".into());
        }
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        if max_volume < entry.descriptor.min_volume {
            return Err("audio source max volume must not be below min volume".into());
        }
        entry.descriptor.max_volume = max_volume;
        self.reapply_source_spatial_route(owner)
    }

    /// Changes the metadata-only Unity `velocityUpdateMode` of one active
    /// source (`auto`, `fixed_update`, `dynamic_update`) without restarting the
    /// voice. Voxy derives Doppler velocity from synchronized positions
    /// identically for every mode, so the calculation is unchanged.
    /// # Errors
    /// Never fails for a known owner.
    pub fn set_source_velocity_update_mode(
        &mut self,
        owner: NodeId,
        mode: AudioVelocityUpdateMode,
    ) -> Result<bool, GameplayError> {
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        entry.descriptor.velocity_update_mode = mode;
        Ok(true)
    }

    /// Changes the metadata-only Unity `AudioSource.spatialize` flag for one
    /// active source without restarting or re-routing it. Voxy's deterministic
    /// analytic spatializer remains authoritative for every source with a
    /// nonzero effective spatial weight unless an enabled listener
    /// `game.audio-hrtf-profile.v1` selects an FIR HRTF cue; no plug-in HRTF is
    /// loaded and the calculation is unchanged. Returns `Ok(false)` for an
    /// absent owner.
    /// # Errors
    /// Never fails for a known owner.
    pub fn set_source_spatialize(
        &mut self,
        owner: NodeId,
        spatialize: bool,
    ) -> Result<bool, GameplayError> {
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        entry.descriptor.spatialize = spatialize;
        Ok(true)
    }

    /// Changes the metadata-only Unity `AudioSource.spatializePostEffects`
    /// flag for one active source without restarting or re-routing it. Voxy
    /// has no plug-in spatializer or post-effect spatial stage, so the
    /// calculation is unchanged. Returns `Ok(false)` for an absent owner.
    /// # Errors
    /// Never fails for a known owner.
    pub fn set_source_spatialize_post_effects(
        &mut self,
        owner: NodeId,
        spatialize_post_effects: bool,
    ) -> Result<bool, GameplayError> {
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        entry.descriptor.spatialize_post_effects = spatialize_post_effects;
        Ok(true)
    }

    /// Recomputes and applies the full spatial route from the entry's current
    /// descriptor (used by local spatial/range/spread/rolloff/volume setters).
    fn reapply_source_spatial_route(&mut self, owner: NodeId) -> Result<bool, GameplayError> {
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        let position = self.positions.get(&owner).copied();
        let listener = self.listener;
        let curve_cutoff_hz =
            custom_lowpass_cutoff_hz(&entry.filters, listener, position, &entry.descriptor);
        if let Some(cutoff_hz) = curve_cutoff_hz
            && let Some(low_pass) = entry.filters.low_pass.as_mut()
        {
            low_pass.applied_cutoff_hz = Some(cutoff_hz);
        }
        let hrtf_weight = entry.descriptor.spatial_weight();
        let hrtf = if hrtf_weight > 0.0 {
            match &entry.hrtf_raw {
                Some(raw) => Some(blend_hrtf_raw_taps(raw.left(), raw.right(), hrtf_weight)?),
                None => entry.hrtf.clone(),
            }
        } else {
            None
        };
        let (channel_gains, lowpass, cone_gain, itd, head_shadow, pinna) =
            spatial_route(SpatialRouteInput {
                listener,
                position,
                forward: entry.forward,
                cone: entry.cone,
                descriptor: &entry.descriptor,
                occlusion_gain: entry.occlusion_gain,
                rate: self.rate,
                custom_lowpass_cutoff_hz: curve_cutoff_hz,
                hrtf: hrtf.is_some(),
            })?;
        entry.cone_gain = cone_gain;
        entry.pinna = pinna;
        entry.pinna_extended = pinna.is_some();
        if let Some(voice) = entry.voice {
            self.mixer
                .ramp_channel_gains(voice, channel_gains, 0)
                .map_err(|error| error.to_string())?;
            if self.mixer.voice_lowpass(voice) != lowpass {
                self.mixer.set_voice_lowpass(voice, lowpass)?;
            }
            let filters = entry.filters.clone();
            if self.mixer.voice_filters(voice).as_ref() != Some(&filters) {
                self.mixer.set_voice_filters(voice, &filters)?;
            }
            if let Some(hrtf) = hrtf.as_ref()
                && self.mixer.voice_hrtf(voice).as_ref() != Some(hrtf)
            {
                self.mixer.set_voice_hrtf(voice, Some(hrtf.clone()))?;
            }
            if self.mixer.voice_itd(voice) != Some(itd) {
                self.mixer.set_voice_itd(voice, itd)?;
            }
            if self.mixer.head_shadow(voice) != Some(head_shadow) {
                self.mixer.set_voice_head_shadow(voice, head_shadow)?;
            }
            let pinna_cutoff = pinna.map(|cue| cue.cutoff_hz);
            if self.mixer.pinna(voice) != pinna_cutoff {
                self.mixer.set_voice_pinna(voice, pinna_cutoff)?;
            }
            let pinna_notch = pinna.map_or(0.0, |cue| cue.notch_depth);
            if self.mixer.pinna_notch(voice).unwrap_or(0.0) != pinna_notch {
                self.mixer.set_voice_pinna_notch(voice, pinna_notch)?;
            }
            if hrtf.is_none() && self.mixer.voice_hrtf(voice).is_some() {
                self.mixer.set_voice_hrtf(voice, None)?;
            }
        }
        entry.hrtf = hrtf;
        Ok(true)
    }

    /// Changes one active source gain without restarting its voice.
    /// # Errors
    /// Rejects gains outside `0..=1` or mixer failures.
    pub fn set_source_gain(&mut self, owner: NodeId, gain: f32) -> Result<bool, GameplayError> {
        if !gain.is_finite() || !(0.0..=1.0).contains(&gain) {
            return Err("invalid audio source gain".into());
        }
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        let target = if entry.descriptor.mute {
            0.0
        } else {
            gain * entry.mixer_gain
        };
        if let Some(voice) = entry.voice {
            self.mixer.ramp_voice_gain(voice, target, 0)?;
        }
        entry.descriptor.gain = gain;
        entry.voice_gain_target = target;
        Ok(true)
    }

    /// Pauses or resumes one source without dropping its cursor. An explicit
    /// pause still stops a source whose descriptor sets
    /// `ignore_listener_pause`; the override composes with listener pause.
    /// # Errors
    /// Rejects mixer failures.
    pub fn set_source_paused(
        &mut self,
        owner: NodeId,
        paused: bool,
    ) -> Result<bool, GameplayError> {
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        if let Some(voice) = entry.voice {
            self.mixer.pause(voice, paused)?;
        }
        entry.paused_override = paused;
        Ok(true)
    }

    /// Changes whether one active source ignores the active listener pause
    /// without restarting its voice or changing its mixer voice id. Takes
    /// effect on the next `render`: `true` keeps the source advancing while
    /// `listener.pause` is set, while every other source keeps the legacy
    /// freeze/silence. This is the raw `ignore_listener_pause` flag; the
    /// `bypass_listener_effects` umbrella is OR-ed into the effective
    /// behaviour. An explicit [`Self::set_source_paused`] override, scene
    /// inactivity and the spatial-without-listener gate still pause the source.
    /// Like other local setters, the authored snapshot value replaces this on
    /// the next `synchronize`. Returns `Ok(false)` for an unknown owner.
    /// # Errors
    /// Never fails for a known owner.
    pub fn set_source_ignore_listener_pause(
        &mut self,
        owner: NodeId,
        ignore: bool,
    ) -> Result<bool, GameplayError> {
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        entry.descriptor.ignore_listener_pause = ignore;
        Ok(true)
    }

    /// Changes whether one active source ignores the active listener master
    /// volume without restarting its voice or changing its mixer voice id.
    /// Takes effect on the next `render`; the default `false` applies
    /// `listener.volume` to the source. This is the raw `ignore_listener_volume`
    /// flag; the `bypass_listener_effects` umbrella is OR-ed into the effective
    /// behaviour. Like other local setters, the authored snapshot value
    /// replaces this on the next `synchronize`. Returns `Ok(false)` for an
    /// unknown owner.
    /// # Errors
    /// Never fails for a known owner.
    pub fn set_source_ignore_listener_volume(
        &mut self,
        owner: NodeId,
        ignore: bool,
    ) -> Result<bool, GameplayError> {
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        entry.descriptor.ignore_listener_volume = ignore;
        Ok(true)
    }

    /// Stops and drops the voice for one source and marks its playback intent
    /// `Stopped`. The source stays silent on later synchronizations until
    /// [`Self::play_source`] is called, `play_on_awake` changes from `false` to
    /// `true`, or its playback identity (asset/revision/looping/bus) changes
    /// again (legacy-compatible restart). A pending seek is discarded, matching
    /// Unity `Stop()`; a following `play_source` starts from the playable
    /// beginning (or from a new pending seek set after the stop).
    /// # Errors
    /// Rejects mixer failures for valid voices.
    pub fn stop_source(&mut self, owner: NodeId) -> Result<bool, GameplayError> {
        let voice = {
            let Some(entry) = self.sources.get_mut(&owner) else {
                return Ok(false);
            };
            entry.paused_override = false;
            entry.playback = PlaybackState::Stopped;
            // An explicit stop resets the remembered playhead (Unity `Stop`
            // semantics): a pending seek does not survive it.
            entry.pending_seek = None;
            // An explicit stop is not a capacity deferral: stay silent until
            // the playback identity changes instead of retrying on resync.
            entry.deferred = false;
            entry.voice.take()
        };
        self.stop_voice(voice)?;
        Ok(true)
    }
}

/// Clamp an absolute clip sample-frame target into a source's current playable
/// bounds. When no clip is known (`clip_frames == 0`, e.g. a restored stopped
/// source) the target stays as given and the mixer's own clamp applies when the
/// pending seek is consumed by the next started voice.
fn clamp_source_seek_frame(entry: &SourceVoice, rate: u32, frame: u64) -> u64 {
    if entry.clip_frames == 0 {
        return frame;
    }
    let (start, end) = entry
        .range
        .and_then(|range| range.frame_bounds(rate, entry.clip_frames).ok())
        .unwrap_or((0, entry.clip_frames));
    let last = end.saturating_sub(1).max(start) as u64;
    frame.clamp(start as u64, last)
}

/// Apply an absolute sample-frame seek to one source for the runtime.
///
/// A live mixer voice (playing or paused) is seeked in place, which keeps the
/// same voice id and resets filter/delay histories. A source without a live
/// voice (stale, stopped, deferred or completed) stores a clamped pending
/// target applied by the next started voice. A stale `VoiceId` whose mixer
/// voice has already released is cleared instead of surfacing `InvalidVoice`.
fn apply_source_seek(
    mixer: &mut Mixer,
    entry: &mut SourceVoice,
    rate: u32,
    frame: u64,
) -> Result<(), GameplayError> {
    if let Some(voice) = entry.voice
        && mixer.voice_cursor(voice).is_some()
    {
        mixer
            .seek_frame(voice, frame)
            .map_err(|error| error.to_string())?;
        entry.pending_seek = None;
        return Ok(());
    }
    entry.voice = None;
    entry.pending_seek = Some(clamp_source_seek_frame(entry, rate, frame));
    Ok(())
}
