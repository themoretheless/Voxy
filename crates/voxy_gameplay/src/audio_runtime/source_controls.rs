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

    /// Sets the per-source post-mix reverb send in `[0, 1]` for one active source
    /// without restarting it. Dry bus output is unaffected; `1.0` is the legacy
    /// full send and `0.0` removes the source from the wet input (existing shared
    /// reverb tail is unaffected). Returns `Ok(false)` when the owner is absent.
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
        if let Some(voice) = entry.voice {
            self.mixer
                .set_reverb_send(voice, send)
                .map_err(|error| error.to_string())?;
        }
        entry.descriptor.reverb_send = send;
        Ok(true)
    }

    /// Per-source post-mix reverb send, or `None` when the owner is absent.
    #[must_use]
    pub fn source_reverb_send(&self, owner: NodeId) -> Option<f32> {
        self.sources
            .get(&owner)
            .map(|entry| entry.descriptor.reverb_send)
    }

    /// Applied authored source filter chain of one active source: distortion →
    /// low-pass → high-pass → chorus → echo → per-voice reverb filter, with the
    /// default empty chain reported when no filter component is authored. `None`
    /// when the owner or its mixer voice is absent.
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

    /// Seeks one active source to a wall-clock time in seconds.
    ///
    /// Seeks use absolute clip time (never relative to an `AudioRange` start).
    /// For a ranged source, targets before the range clamp to the range start
    /// and targets at/after the range end clamp to the last frame of the range;
    /// the returned time and [`Self::source_time`] stay absolute clip seconds.
    /// # Errors
    /// Rejects invalid times or mixer failures.
    pub fn seek_source(&mut self, owner: NodeId, seconds: f64) -> Result<bool, GameplayError> {
        let Some(entry) = self.sources.get_mut(&owner) else {
            return Ok(false);
        };
        let Some(voice) = entry.voice else {
            return Ok(false);
        };
        self.mixer
            .seek_seconds(voice, seconds)
            .map_err(|error| error.to_string())?;
        Ok(true)
    }

    /// Returns the current cursor time of one active source.
    #[must_use]
    pub fn source_time(&self, owner: NodeId) -> Option<f32> {
        let voice = self.sources.get(&owner)?.voice?;
        self.mixer.voice_time(voice)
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
        let (channel_gains, lowpass, cone_gain, itd, head_shadow, pinna) =
            spatial_route(SpatialRouteInput {
                listener: self.listener,
                position: self.positions.get(&owner).copied(),
                forward: entry.forward,
                cone: entry.cone,
                spatial,
                spatial_blend: entry.descriptor.spatial_blend,
                pan_stereo: entry.descriptor.pan_stereo,
                spread: entry.descriptor.spread,
                near: entry.descriptor.near,
                far: entry.descriptor.far,
                rolloff_mode: entry.descriptor.rolloff_mode,
                occlusion_gain: entry.occlusion_gain,
                rate: self.rate,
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
        }
        Ok(true)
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
        let (channel_gains, lowpass, cone_gain, itd, head_shadow, pinna) =
            spatial_route(SpatialRouteInput {
                listener: self.listener,
                position: self.positions.get(&owner).copied(),
                forward: entry.forward,
                cone: entry.cone,
                spatial: entry.descriptor.spatial,
                spatial_blend: entry.descriptor.spatial_blend,
                pan_stereo: entry.descriptor.pan_stereo,
                spread: entry.descriptor.spread,
                near,
                far,
                rolloff_mode: entry.descriptor.rolloff_mode,
                occlusion_gain: entry.occlusion_gain,
                rate: self.rate,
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
        }
        Ok(true)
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
        let (channel_gains, lowpass, cone_gain, itd, head_shadow, pinna) =
            spatial_route(SpatialRouteInput {
                listener: self.listener,
                position: self.positions.get(&owner).copied(),
                forward: entry.forward,
                cone: entry.cone,
                spatial: entry.descriptor.spatial,
                spatial_blend: entry.descriptor.spatial_blend,
                pan_stereo: entry.descriptor.pan_stereo,
                spread,
                near: entry.descriptor.near,
                far: entry.descriptor.far,
                rolloff_mode: entry.descriptor.rolloff_mode,
                occlusion_gain: entry.occlusion_gain,
                rate: self.rate,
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
        }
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

    /// Pauses or resumes one source without dropping its cursor.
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

    /// Stops and drops the voice for one source; the source stays silent until
    /// its publication identity changes.
    /// # Errors
    /// Rejects mixer failures for valid voices.
    pub fn stop_source(&mut self, owner: NodeId) -> Result<bool, GameplayError> {
        let voice = {
            let Some(entry) = self.sources.get_mut(&owner) else {
                return Ok(false);
            };
            entry.paused_override = false;
            // An explicit stop is not a capacity deferral: stay silent until
            // the playback identity changes instead of retrying on resync.
            entry.deferred = false;
            entry.voice.take()
        };
        self.stop_voice(voice)?;
        Ok(true)
    }
}
