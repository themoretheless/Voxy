//! Per-source playback intent: `playOnAwake`, `Play()` and `Stop()` parity.
//!
//! `AudioSource::play_on_awake` decides whether a source is admitted on its
//! first synchronization. An explicit [`SceneAudioRuntime::play_source`]
//! starts or restarts a source regardless of that flag; [`SceneAudioRuntime::stop_source`]
//! ends playback. To keep those intents distinct from "no voice right now",
//! every `SourceVoice` carries a [`PlaybackState`] and a `started` bit, keeps
//! its last resolved clip, active/filter state, and knows whether it was paused
//! by the scene rather than by the user. That lets `play_source` start a
//! source with no snapshot resolver in the middle of a frame.

use super::*;
use serde::{Deserialize, Serialize};

/// Per-source playback intent (Unity `AudioSource.Play`/`Stop` parity).
///
/// `Playing` means the source wants a live mixer voice: it either owns one or
/// is queued as `deferred` for a seat. `Stopped` covers an explicit
/// `stop_source`, a source not yet woken because `play_on_awake` is false, and
/// a consumed one-shot. `Playing` and `Stopped` both persist across `synchronize`
/// without a playback-identity change; only an explicit `play_source`, a
/// `play_on_awake` false→true wake, or a descriptor revision/looping/bus/asset
/// change turns a stopped source back on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum PlaybackState {
    /// The source wants to be playing (live voice or capacity-deferred).
    Playing,
    /// Explicitly stopped, never woken, or a consumed one-shot.
    Stopped,
}

impl PlaybackState {
    pub(super) fn is_playing(self) -> bool {
        self == Self::Playing
    }
}

/// Optional checkpoint wire for a source whose playback intent cannot be
/// inferred from the legacy checkpoint fields (live/tombstone voice, deferred,
/// and `descriptor.play_on_awake`). Legacy wires omit the whole field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PlaybackWire {
    /// Whether the source wants to play: a live voice or a capacity-deferred
    /// queue entry. Must equal `live_voice || deferred`.
    pub(super) playing: bool,
    /// Whether playback has ever been woken/requested for this owner. Never
    /// false for a live/deferred source, a tombstone voice, or
    /// `descriptor.play_on_awake == true`.
    pub(super) started: bool,
}

/// Serializes the optional playback wire only when it cannot be inferred from
/// the legacy wire fields. This keeps every legacy/default checkpoint JSON
/// byte-identical: a default-awake source (live, deferred, stopped or
/// completed) and a never-started `play_on_awake: false` source are all
/// reconstructed from the legacy fields alone.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the wire decision reads independent legacy checkpoint booleans"
)]
pub(super) fn playback_wire(
    state: PlaybackState,
    started: bool,
    play_on_awake: bool,
    live_voice: bool,
    has_voice: bool,
    deferred: bool,
) -> Option<PlaybackWire> {
    let (inferred_playing, inferred_started) =
        legacy_playback(play_on_awake, live_voice, has_voice, deferred);
    (state.is_playing() != inferred_playing || started != inferred_started).then_some(
        PlaybackWire {
            playing: state.is_playing(),
            started,
        },
    )
}

/// Infers `(playing, started)` for a legacy wire that has no `playback` field.
/// A live/deferred source wants to play; a tombstone voice means playback
/// started (and ended); `play_on_awake: true` means the source was
/// automatically woken on its first sync.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "legacy wire inference reads four independent checkpoint booleans"
)]
pub(super) fn legacy_playback(
    play_on_awake: bool,
    live_voice: bool,
    has_voice: bool,
    deferred: bool,
) -> (bool, bool) {
    (
        live_voice || deferred,
        play_on_awake || has_voice || deferred,
    )
}

impl SceneAudioRuntime {
    /// Starts or restarts one active source (Unity `AudioSource.Play()` parity).
    ///
    /// The source's existing resolved clip (for a random container: its
    /// currently selected variant clip) is reused, so no asset resolver is
    /// needed. Playback starts from the remembered pending seek when one exists
    /// (a stopped, completed or capacity-deferred source with a seek), otherwise
    /// from the playable start of the clip or active `AudioRange`. The current
    /// descriptor is honoured: looping, gain/mute, pitch/Doppler, spatial
    /// routing, filters, reverb send, mixer group routing and priority.
    ///
    /// - A source with a live voice is **restarted**: its old voice is stopped
    ///   and a new voice starts at the beginning with a fresh container
    ///   selection (a no-op would not match Unity's `Play()`). A paused voice is
    ///   unpaused by the restart, and a user pause override is cleared.
    /// - A stopped or completed source enters the same priority admission as a
    ///   synchronization: with a free seat it starts immediately, otherwise it
    ///   competes by paused state, priority and admission order and may evict a
    ///   worse candidate (counting `voice_evictions`). If it loses it becomes
    ///   capacity-deferred (`deferred_sources`) without stealing.
    /// - A capacity-deferred source is retried with the selection that was
    ///   already waiting; if it still cannot be admitted it stays deferred.
    /// - `play_on_awake: false` never blocks an explicit `play_source`: it
    ///   starts (and `started` becomes true) but the authored flag stays false.
    ///   `play_on_awake` is only an auto-start switch for synchronization.
    ///
    /// Returns `Ok(false)` only when the owner is unknown. `Ok(true)` means
    /// the owner exists and now wants to play (it is playing, restarted, or
    /// remains queued for a seat); use [`Self::is_source_playing`],
    /// [`Self::source_wants_play`] and [`Self::deferred_sources`] to inspect
    /// the result.
    ///
    /// This is the primary name; [`Self::source_play`] and
    /// [`Self::restart_source`] are aliases.
    /// # Errors
    /// Rejects mixer failures for valid voices.
    pub fn play_source(&mut self, owner: NodeId) -> Result<bool, GameplayError> {
        if !self.sources.contains_key(&owner) {
            return Ok(false);
        }
        self.refresh_completed_sources();
        let Some(entry) = self.sources.get(&owner) else {
            return Ok(false);
        };
        let was_deferred = entry.deferred;
        let was_live = entry
            .voice
            .is_some_and(|voice| self.mixer.voice_time(voice).is_some());
        let started = entry.started;
        let live_voice = was_live
            .then(|| self.sources.get_mut(&owner).unwrap().voice.take())
            .flatten();
        {
            let entry = self.sources.get_mut(&owner).expect("checked above");
            entry.playback = PlaybackState::Playing;
            entry.deferred = false;
            entry.paused_override = false;
            entry.started = true;
        }
        if let Some(voice) = live_voice {
            self.stop_voice(Some(voice))?;
            self.replay_source_selection(owner, true);
            self.start_source_voice(owner)?;
            return Ok(true);
        }
        // A stopped/completed source is a fresh playback start (advance a
        // container's selection); a deferred retry or a never-started
        // play_on_awake=false source keeps the pick already waiting.
        self.replay_source_selection(owner, !was_deferred && started);
        let to_start = self.admit_playing_sources()?;
        for selected in to_start {
            self.start_source_voice(selected)?;
        }
        Ok(true)
    }

    /// Alias for [`Self::play_source`] matching the authored `playOnAwake` name.
    /// # Errors
    /// Same as [`Self::play_source`].
    pub fn source_play(&mut self, owner: NodeId) -> Result<bool, GameplayError> {
        self.play_source(owner)
    }

    /// Alias for [`Self::play_source`] emphasising restart of a live source.
    /// # Errors
    /// Same as [`Self::play_source`].
    pub fn restart_source(&mut self, owner: NodeId) -> Result<bool, GameplayError> {
        self.play_source(owner)
    }

    /// Converts `Playing` sources whose one-shot voice has ended into `Stopped`
    /// intent. Called after rendering and before sync/play so a consumed
    /// one-shot is never mistaken for a deferred source. The stale `VoiceId`
    /// stays until the next sync/start clears it, matching the existing
    /// checkpoint tombstone semantics.
    pub(super) fn refresh_completed_sources(&mut self) {
        let mixer = &self.mixer;
        for entry in self.sources.values_mut() {
            if entry.playback.is_playing()
                && !entry.deferred
                && entry
                    .voice
                    .is_none_or(|voice| mixer.voice_time(voice).is_none())
            {
                entry.playback = PlaybackState::Stopped;
            }
        }
    }

    /// Runs priority admission over every source that wants to play (live
    /// voices and queued intents), mirroring synchronization's ranking: paused
    /// candidates first, then ascending priority, then newest admission order,
    /// then owner. Returns the selected owners that have no live voice and
    /// must be started by the caller.
    fn admit_playing_sources(&mut self) -> Result<Vec<NodeId>, GameplayError> {
        let mut candidates: Vec<(NodeId, bool, u16, u64)> = self
            .sources
            .iter()
            .filter_map(|(owner, entry)| {
                let live = entry
                    .voice
                    .is_some_and(|voice| self.mixer.voice_time(voice).is_some());
                (entry.playback.is_playing() || live).then(|| {
                    let paused = entry.paused_override
                        || !entry.active
                        || (entry.descriptor.spatial_weight() > 0.0 && self.listener.is_none());
                    (
                        *owner,
                        paused,
                        entry.descriptor.priority,
                        entry.admission_order,
                    )
                })
            })
            .collect();
        candidates.sort_unstable_by_key(|candidate| candidate.0);
        let mut selected = HashSet::new();
        if candidates.len() <= self.capacity {
            selected.extend(candidates.iter().map(|candidate| candidate.0));
        } else {
            let mut ranked = candidates.clone();
            ranked.sort_by(|a, b| {
                a.1.cmp(&b.1)
                    .then_with(|| a.2.cmp(&b.2))
                    .then_with(|| b.3.cmp(&a.3))
                    .then_with(|| a.0.cmp(&b.0))
            });
            selected.extend(
                ranked
                    .into_iter()
                    .take(self.capacity)
                    .map(|candidate| candidate.0),
            );
        }
        let mut to_start = Vec::new();
        let mut stopped_voices = Vec::new();
        for &(owner, _, _, _) in &candidates {
            let entry = self.sources.get_mut(&owner).expect("candidate exists");
            if selected.contains(&owner) {
                let live = entry
                    .voice
                    .is_some_and(|voice| self.mixer.voice_time(voice).is_some());
                if live {
                    entry.playback = PlaybackState::Playing;
                    entry.deferred = false;
                } else if entry.playback.is_playing() {
                    to_start.push(owner);
                }
            } else {
                entry.deferred = true;
                if let Some(voice) = entry.voice.take()
                    && self.mixer.voice_time(voice).is_some()
                {
                    stopped_voices.push(voice);
                }
            }
        }
        for voice in stopped_voices {
            self.stop_voice(Some(voice))?;
            self.voice_evictions = self.voice_evictions.saturating_add(1);
        }
        Ok(to_start)
    }

    /// Applies a new playback start to a random-container source's selection
    /// without re-resolving clips. `advance` picks the next sequential/random
    /// variant; false keeps the waiting pick (deferred retry or first play of a
    /// never-started source).
    fn replay_source_selection(&mut self, owner: NodeId, advance: bool) {
        let Some(entry) = self.sources.get_mut(&owner) else {
            return;
        };
        let Some(state) = entry.variants.as_ref() else {
            return;
        };
        let next = state.replayed(advance);
        let clip = next.clips[next.selected].clone();
        entry.clip_frames = clip.frame_count();
        entry.clip = Some(clip);
        entry.variants = Some(next);
    }

    /// Starts a freshly admitted (or restarted) voice for `owner` from its
    /// stored clip and current descriptor state, consuming any pending seek and
    /// applying the same settings a synchronization would apply.
    #[expect(
        clippy::too_many_lines,
        reason = "starts a voice and applies authored filters, the spatial route, gain and playback state"
    )]
    fn start_source_voice(&mut self, owner: NodeId) -> Result<(), GameplayError> {
        let Some(entry) = self.sources.get(&owner) else {
            return Err("missing audio source for playback".into());
        };
        // A container's variant state is authoritative after loop-wrap handoffs
        // (it installs a new selected clip in place); legacy sources use the
        // stored single-asset clip.
        let clip = entry
            .variants
            .as_ref()
            .and_then(|state| state.clips.get(state.selected).cloned())
            .or_else(|| entry.clip.clone());
        let Some(clip) = clip else {
            return Err("missing audio clip for source".into());
        };
        let clip_frames = clip.frame_count();
        let descriptor = entry.descriptor.clone();
        let range = entry.range;
        let pending_seek = entry.pending_seek;
        let old_voice = entry.voice;
        let target_gain = source_voice_gain(&descriptor, entry.mixer_gain);
        let routed_bus = usize::from(entry.output_bus);
        let paused = entry.paused_override
            || !entry.active
            || (descriptor.spatial_weight() > 0.0 && self.listener.is_none());
        let custom_cutoff_hz = custom_lowpass_cutoff_hz(
            &entry.filters,
            self.listener,
            self.positions.get(&owner).copied(),
            &descriptor,
        );
        let mut applied_filters = if descriptor.bypass {
            voxy_audio::AudioFilterSettings::default()
        } else {
            entry.filters.clone()
        };
        if let Some(cutoff_hz) = custom_cutoff_hz
            && let Some(low_pass) = applied_filters.low_pass.as_mut()
        {
            low_pass.applied_cutoff_hz = Some(cutoff_hz);
        }
        let effective = effective_pitch(entry.base_pitch, entry.doppler_pitch);
        let send = descriptor.effective_reverb_send();
        let desired_hrtf = entry
            .hrtf
            .clone()
            .filter(|_| descriptor.spatial_weight() > 0.0);
        let (channel_gains, lowpass, cone_gain, itd, head_shadow, pinna) =
            spatial_route(SpatialRouteInput {
                listener: self.listener,
                position: self.positions.get(&owner).copied(),
                forward: entry.forward,
                cone: entry.cone,
                descriptor: &descriptor,
                occlusion_gain: entry.occlusion_gain,
                rate: self.rate,
                custom_lowpass_cutoff_hz: custom_cutoff_hz,
                hrtf: desired_hrtf.is_some(),
            })?;
        // A stale tombstone or any old voice handle is released first; the old
        // mapping is cleared so later requests target only the new voice.
        if old_voice.is_some() {
            self.sources.get_mut(&owner).expect("checked above").voice = None;
            self.stop_voice(old_voice)?;
        }
        let voice =
            self.mixer
                .play_with_range(clip, routed_bus, target_gain, descriptor.looping, range)?;
        if let Some(frame) = pending_seek {
            self.mixer.seek_frame(voice, frame)?;
        }
        if paused {
            self.mixer.pause(voice, true)?;
        }
        self.mixer.ramp_channel_gains(voice, channel_gains, 0)?;
        if self.mixer.voice_lowpass(voice) != lowpass {
            self.mixer.set_voice_lowpass(voice, lowpass)?;
        }
        if desired_hrtf.is_some() && self.mixer.voice_hrtf(voice) != desired_hrtf {
            self.mixer.set_voice_hrtf(voice, desired_hrtf.clone())?;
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
        if self.mixer.speed(voice) != Some(effective) {
            self.mixer.set_speed(voice, effective)?;
        }
        if self.mixer.reverb_send(voice) != Some(send) {
            self.mixer.set_reverb_send(voice, send)?;
        }
        if self.mixer.voice_filters(voice).as_ref() != Some(&applied_filters) {
            self.mixer.set_voice_filters(voice, &applied_filters)?;
        }
        let entry = self.sources.get_mut(&owner).expect("checked above");
        entry.voice = Some(voice);
        entry.filters = applied_filters;
        entry.playback = PlaybackState::Playing;
        entry.deferred = false;
        entry.pending_seek = None;
        entry.clip_frames = clip_frames;
        entry.voice_gain_target = target_gain;
        entry.cone_gain = cone_gain;
        entry.pinna = pinna;
        entry.pinna_extended = pinna.is_some();
        Ok(())
    }
}
