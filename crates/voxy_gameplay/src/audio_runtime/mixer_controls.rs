//! Unity-style runtime mixer controls: snapshot selection and group gain trims.
//!
//! [`SceneAudioRuntime`] keeps the mixer group/snapshot model from the last
//! successful synchronization and applies runtime overrides on top of the
//! authored selection without requiring a scene sync:
//!
//! * [`SceneAudioRuntime::set_mixer_snapshot`] selects any active snapshot by
//!   name and reuses the authored snapshot transition machinery (linear gain
//!   ramps over the snapshot's `transition_seconds`, or an explicit bounded
//!   duration). It never restarts a voice and never resets an in-flight ramp
//!   for the already selected snapshot.
//! * [`SceneAudioRuntime::set_mixer_group_gain`] installs a multiplicative
//!   runtime trim for one active group (`0..=1`, `1.0` clears it). The trim
//!   composes with the selected snapshot's absolute group override and with
//!   per-source gain/mute; it applies immediately (or through
//!   [`SceneAudioRuntime::ramp_mixer_group_gain`] /
//!   [`SceneAudioRuntime::fade_mixer_group_gain`]).
//!
//! Precedence: a runtime snapshot override persists across `synchronize` calls
//! while the authored snapshot selector is unchanged. A sync whose authored
//! selector changed (including removal) drops the runtime snapshot override
//! and ramps to the new authored selection exactly like the legacy selector
//! switch. Runtime group trims persist across syncs and snapshot changes, and
//! are pruned only when their group leaves the active mixer model. Selecting
//! the authored snapshot is canonicalized to "no snapshot override".
use super::ducking::DuckRuntimeState;
use super::*;
use crate::audio_scene::{
    AUDIO_MIXER_MAX_GROUP_DEPTH, AUDIO_MIXER_MAX_TRANSITION_SECONDS, AudioMixerGroupSnapshot,
    AudioMixerSnapshotDefinition, valid_mixer_name,
};
use std::collections::BTreeMap;

/// Runtime-owned mixer model: the active group hierarchy and snapshot
/// definitions from the last successful synchronization plus the runtime
/// snapshot/group overrides applied on top of the authored selection.
///
/// `groups` carries the authored `gain` plus the *current* `effective_gain`
/// and `chain_gain` (authored gain, selected snapshot's absolute override,
/// runtime group trim and sidechain duck factor); `snapshots` are the authored
/// snapshot definitions.
#[derive(Debug, Default)]
pub(super) struct MixerRuntimeModel {
    /// Active groups in parent-before-child order (`(depth, name)`).
    pub(super) groups: Vec<AudioMixerGroupSnapshot>,
    /// Active snapshot definitions sorted by name.
    pub(super) snapshots: Vec<AudioMixerSnapshotDefinition>,
    /// Authored selector at the last successful sync (`None` = no selector).
    pub(super) authored_snapshot: Option<String>,
    /// Canonical runtime snapshot override; `None` follows the authored
    /// selection. Never equal to `authored_snapshot`.
    pub(super) snapshot_override: Option<String>,
    /// Multiplicative runtime group trims (`1.0` entries are never stored).
    pub(super) group_overrides: BTreeMap<String, f32>,
    /// Active sidechain ducks from the last successful sync with their
    /// deterministic envelope state, sorted by name. Empty for legacy scenes
    /// and legacy checkpoint restores.
    pub(super) duck_states: Vec<DuckRuntimeState>,
}

impl MixerRuntimeModel {
    /// Snapshot name currently selected: runtime override, else authored.
    pub(super) fn selected_snapshot_name(&self) -> Option<&str> {
        self.snapshot_override
            .as_deref()
            .or(self.authored_snapshot.as_deref())
    }

    /// Definition of the currently selected snapshot, if any.
    pub(super) fn selected_snapshot(&self) -> Option<&AudioMixerSnapshotDefinition> {
        let name = self.selected_snapshot_name()?;
        self.snapshots.iter().find(|snapshot| snapshot.name == name)
    }

    /// Recomputes `effective_gain` and `chain_gain` for every group from the
    /// authored gains, the selected snapshot's absolute overrides and the
    /// runtime trims, multiplied by the current per-group duck factors
    /// (`effective = base * trim * product(duck factors)`). The multiplication
    /// order matches scene extraction (the group then its parent chain), so
    /// authored-only state is bit-identical to the extracted snapshot.
    pub(super) fn recompute_gains(&mut self) {
        let selected = self
            .selected_snapshot_name()
            .and_then(|name| self.snapshots.iter().find(|snapshot| snapshot.name == name))
            .cloned();
        let duck_factors = self.duck_group_factors();
        recompute_mixer_gains(
            &mut self.groups,
            selected.as_ref(),
            &self.group_overrides,
            &duck_factors,
        );
    }

    /// Current mixer-group chain product for a source (`1.0` when ungrouped).
    pub(super) fn source_chain_gain(&self, mixer_group: Option<&str>) -> f32 {
        let Some(name) = mixer_group else {
            return 1.0;
        };
        self.groups
            .iter()
            .find(|group| group.name == name)
            .map_or(1.0, |group| group.chain_gain)
    }
}

/// Recomputes group effective and chain gains in place.
pub(super) fn recompute_mixer_gains(
    groups: &mut [AudioMixerGroupSnapshot],
    snapshot: Option<&AudioMixerSnapshotDefinition>,
    overrides: &BTreeMap<String, f32>,
    duck_factors: &BTreeMap<String, f32>,
) {
    for group in groups.iter_mut() {
        let base = snapshot
            .and_then(|snapshot| snapshot.group_gains.get(&group.name).copied())
            .unwrap_or(group.gain);
        let mut effective = base * overrides.get(&group.name).copied().unwrap_or(1.0);
        if let Some(factor) = duck_factors.get(&group.name) {
            effective *= factor;
        }
        group.effective_gain = effective;
    }
    for index in 0..groups.len() {
        let mut chain = 1.0_f32;
        let mut cursor = index;
        let mut steps = 0_usize;
        loop {
            chain *= groups[cursor].effective_gain;
            steps += 1;
            if steps > AUDIO_MIXER_MAX_GROUP_DEPTH {
                break;
            }
            let Some(parent) = groups[cursor].parent.as_deref() else {
                break;
            };
            let Some(next) = groups.iter().position(|group| group.name == parent) else {
                break;
            };
            cursor = next;
        }
        groups[index].chain_gain = chain;
    }
}

/// Converts a bounded transition duration in seconds to rounded mixer frames.
pub(super) fn mixer_frames_for_seconds(seconds: f32, rate: u32) -> u32 {
    (seconds * rate as f32).round().max(0.0) as u32
}

impl SceneAudioRuntime {
    /// Computes the mixer model for an incoming sync snapshot: the new
    /// authored group/snapshot definitions with the previous runtime trims
    /// retained (pruned to groups that still exist) and the previous snapshot
    /// override retained only while the authored selector is unchanged.
    pub(super) fn next_mixer_runtime_model(
        &self,
        snapshot: &SceneAudioSnapshot,
        authored_snapshot: Option<&str>,
    ) -> MixerRuntimeModel {
        let duck_states: Vec<DuckRuntimeState> = snapshot
            .mixer_ducks
            .iter()
            .map(|duck| {
                let mut state = DuckRuntimeState::new(duck.clone());
                if let Some(previous) = self
                    .mixer_runtime
                    .duck_states
                    .iter()
                    .find(|previous| previous.duck.name == duck.name)
                {
                    state.level = previous.level;
                    state.active = previous.active;
                }
                state
            })
            .collect();
        let mut next = MixerRuntimeModel {
            groups: snapshot.mixer_groups.clone(),
            snapshots: snapshot.mixer_snapshots.clone(),
            authored_snapshot: authored_snapshot.map(str::to_owned),
            snapshot_override: self.mixer_runtime.snapshot_override.clone(),
            group_overrides: self.mixer_runtime.group_overrides.clone(),
            duck_states,
        };
        let authored_changed = self.mixer_initialized
            && authored_snapshot != self.mixer_runtime.authored_snapshot.as_deref();
        if authored_changed {
            next.snapshot_override = None;
        }
        next.group_overrides
            .retain(|name, _| next.groups.iter().any(|group| &group.name == name));
        if next
            .snapshot_override
            .as_deref()
            .is_some_and(|name| !next.snapshots.iter().any(|snapshot| snapshot.name == name))
            || next.snapshot_override.as_deref() == authored_snapshot
        {
            next.snapshot_override = None;
        }
        next.recompute_gains();
        next
    }

    /// Recomputes the model's effective/chain gains for the selected runtime
    /// snapshot state and retargets every affected source voice over `frames`
    /// output frames. Voices whose target gain did not change are untouched, so
    /// a repeated selection never restarts an in-flight ramp.
    fn apply_runtime_mixer_gains(
        &mut self,
        next_override: Option<&str>,
        frames: u32,
    ) -> Result<(), GameplayError> {
        self.mixer_runtime.snapshot_override = next_override.map(str::to_owned);
        self.mixer_runtime.recompute_gains();
        self.active_mixer_snapshot = self
            .mixer_runtime
            .selected_snapshot_name()
            .map(str::to_owned);
        let updates: Vec<(NodeId, f32, f32)> = self
            .sources
            .iter()
            .map(|(owner, entry)| {
                let mixer_gain = self
                    .mixer_runtime
                    .source_chain_gain(entry.descriptor.mixer_group.as_deref());
                let target = source_voice_gain(&entry.descriptor, mixer_gain);
                (*owner, mixer_gain, target)
            })
            .collect();
        for (owner, mixer_gain, target) in updates {
            let entry = self.sources.get_mut(&owner).ok_or("missing audio source")?;
            let changed = entry.voice_gain_target.to_bits() != target.to_bits();
            entry.mixer_gain = mixer_gain;
            entry.voice_gain_target = target;
            if changed
                && let Some(voice) = entry.voice
                && self.mixer.voice_time(voice).is_some()
            {
                self.mixer.ramp_voice_gain(voice, target, frames)?;
            }
        }
        Ok(())
    }

    /// Applies a runtime group trim change over `frames` frames.
    fn apply_mixer_group_trim(
        &mut self,
        name: &str,
        gain: f32,
        frames: u32,
    ) -> Result<bool, GameplayError> {
        if !valid_mixer_name(name) {
            return Err("invalid audio mixer group name".into());
        }
        if !gain.is_finite() || !(0.0..=1.0).contains(&gain) {
            return Err("audio mixer group gain must be within 0..=1".into());
        }
        if !self
            .mixer_runtime
            .groups
            .iter()
            .any(|group| group.name == name)
        {
            return Ok(false);
        }
        // A 1.0 trim is the multiplicative identity: clear it so no override
        // (and no checkpoint wire) remains.
        if gain == 1.0 {
            if self.mixer_runtime.group_overrides.remove(name).is_none() {
                return Ok(true);
            }
        } else {
            self.mixer_runtime
                .group_overrides
                .insert(name.to_owned(), gain);
        }
        let next_override = self.mixer_runtime.snapshot_override.clone();
        self.apply_runtime_mixer_gains(next_override.as_deref(), frames)?;
        Ok(true)
    }
}

impl SceneAudioRuntime {
    /// Selects one active mixer snapshot at runtime (Unity
    /// `AudioMixer.SetSnapshot` / `TransitionToSnapshots` parity), without a
    /// scene sync.
    ///
    /// The snapshot's absolute group overrides are applied to every group and
    /// every affected source voice is retargeted on the mixer's existing
    /// linear voice-gain ramp: `transition_seconds` overrides the snapshot's
    /// authored `transition_seconds` when present (`Some(0.0)` is immediate),
    /// `None` uses the snapshot's authored duration. Durations outside
    /// `0..=5` seconds or nonfinite are rejected. Voice ids, cursors and all
    /// other voice state are preserved; sources without a live voice (deferred,
    /// stopped, completed) get the same target for their next start.
    ///
    /// `name` must name one active snapshot of the last synced model. An
    /// unknown (or pre-sync) name returns `Ok(false)` without changing state;
    /// syntactically invalid names are errors. Selecting the already active
    /// snapshot returns `Ok(true)` without restarting an in-flight ramp (an
    /// explicit duration is ignored for the already selected snapshot).
    ///
    /// The selection is a runtime override that survives later `synchronize`
    /// calls while the authored snapshot selector is unchanged. A sync whose
    /// authored selector changes (including removal) clears the runtime
    /// override and uses the new authored selection; selecting the authored
    /// snapshot canonicalizes to no override. Runtime group trims are unaffected
    /// and continue to compose multiplicatively.
    /// # Errors
    /// Rejects invalid snapshot names, invalid transition durations or mixer
    /// failures for a valid voice.
    pub fn set_mixer_snapshot(
        &mut self,
        name: &str,
        transition_seconds: Option<f32>,
    ) -> Result<bool, GameplayError> {
        if !valid_mixer_name(name) {
            return Err("invalid audio mixer snapshot name".into());
        }
        if let Some(seconds) = transition_seconds
            && (!seconds.is_finite()
                || !(0.0..=AUDIO_MIXER_MAX_TRANSITION_SECONDS).contains(&seconds))
        {
            return Err("audio mixer snapshot transition must be within 0..=5 seconds".into());
        }
        let Some(definition) = self
            .mixer_runtime
            .snapshots
            .iter()
            .find(|snapshot| snapshot.name == name)
            .cloned()
        else {
            return Ok(false);
        };
        let next_override = (self.mixer_runtime.authored_snapshot.as_deref() != Some(name))
            .then(|| name.to_owned());
        if self.active_mixer_snapshot.as_deref() == Some(name) {
            // Already selected (authored or runtime): apply no ramp and do not
            // restart a transition in flight. Only the override bookkeeping may
            // change (for example selecting the authored snapshot clears it).
            self.mixer_runtime.snapshot_override = next_override;
            return Ok(true);
        }
        let seconds = transition_seconds.unwrap_or(definition.transition_seconds);
        let frames = mixer_frames_for_seconds(seconds, self.rate);
        self.apply_runtime_mixer_gains(next_override.as_deref(), frames)?;
        Ok(true)
    }

    /// Applies a multiplicative runtime trim to one active mixer group's gain
    /// without restarting voices (Unity `AudioMixer.SetFloat` exposed-parameter
    /// parity).
    ///
    /// The trim is in `0..=1` and multiplies the group's selected effective
    /// gain (the selected snapshot's absolute override when listed, otherwise
    /// the authored group gain). Every source whose group chain includes
    /// `name` is retargeted immediately (`0`-frame ramp) to
    /// `authored gain × chain product`; mute still forces its voice to zero.
    /// `1.0` removes the trim. The trim composes with snapshot selection (a
    /// later snapshot change uses its base group gain × the trim) and with
    /// per-source gain/mute/pitch/priority controls; it persists across syncs
    /// and is dropped only when the group leaves the active mixer model.
    ///
    /// Returns `Ok(false)` for an unknown (or pre-sync) group without changing
    /// state. Returns `Ok(true)` for a known group (including when the trim is
    /// unchanged; the target-gain comparison then leaves any ramp untouched).
    /// # Errors
    /// Rejects invalid group names, gains outside `0..=1` or mixer failures.
    pub fn set_mixer_group_gain(&mut self, name: &str, gain: f32) -> Result<bool, GameplayError> {
        self.apply_mixer_group_trim(name, gain, 0)
    }

    /// Like [`Self::set_mixer_group_gain`] but ramps every affected voice over
    /// `frames` output frames instead of applying immediately. An unchanged
    /// target leaves an in-flight ramp untouched.
    /// # Errors
    /// Same as [`Self::set_mixer_group_gain`].
    pub fn ramp_mixer_group_gain(
        &mut self,
        name: &str,
        gain: f32,
        frames: u32,
    ) -> Result<bool, GameplayError> {
        self.apply_mixer_group_trim(name, gain, frames)
    }

    /// Like [`Self::set_mixer_group_gain`] but ramps every affected voice over
    /// `seconds` of wall time (rounded to mixer frames). Negative or nonfinite
    /// durations are rejected.
    /// # Errors
    /// Same as [`Self::set_mixer_group_gain`] plus invalid durations.
    pub fn fade_mixer_group_gain(
        &mut self,
        name: &str,
        gain: f32,
        seconds: f32,
    ) -> Result<bool, GameplayError> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err("invalid audio fade duration".into());
        }
        let frames = mixer_frames_for_seconds(seconds, self.rate);
        self.apply_mixer_group_trim(name, gain, frames)
    }

    /// Clears every runtime mixer override (the snapshot selection override
    /// and all group gain trims) and reapplies the authored selection
    /// immediately. Returns `Ok(false)` when no runtime override was active.
    /// # Errors
    /// Rejects mixer failures for a valid voice.
    pub fn reset_mixer_runtime_overrides(&mut self) -> Result<bool, GameplayError> {
        if self.mixer_runtime.snapshot_override.is_none()
            && self.mixer_runtime.group_overrides.is_empty()
        {
            return Ok(false);
        }
        self.mixer_runtime.group_overrides.clear();
        self.apply_runtime_mixer_gains(None, 0)?;
        Ok(true)
    }

    /// Names of the active mixer snapshots from the last successful sync,
    /// sorted by name. Empty before the first sync, for scenes without snapshots
    /// and for checkpoints restored from legacy wires (they carry no model).
    #[must_use]
    pub fn mixer_snapshot_names(&self) -> Vec<&str> {
        self.mixer_runtime
            .snapshots
            .iter()
            .map(|snapshot| snapshot.name.as_str())
            .collect()
    }

    /// Names of the active mixer groups from the last successful sync in
    /// parent-before-child order (`depth`, then name). Empty before the first
    /// sync, for ungrouped scenes and for legacy checkpoint restores.
    #[must_use]
    pub fn mixer_group_names(&self) -> Vec<&str> {
        self.mixer_runtime
            .groups
            .iter()
            .map(|group| group.name.as_str())
            .collect()
    }

    /// Current effective absolute gain of one active mixer group: the selected
    /// snapshot's absolute override (or the authored gain when unlisted),
    /// multiplied by the runtime group trim and the product of the duck
    /// envelope factors targeting it. `None` for an unknown group.
    /// [`Self::mixer_group_authored_gain`] reports the authored value and
    /// [`Self::mixer_group_chain_gain`] the product up to the root.
    #[must_use]
    pub fn mixer_group_gain(&self, name: &str) -> Option<f32> {
        self.mixer_runtime
            .groups
            .iter()
            .find(|group| group.name == name)
            .map(|group| group.effective_gain)
    }

    /// Authored gain of one active mixer group (ignoring snapshot overrides and
    /// runtime trims), or `None` for an unknown group.
    #[must_use]
    pub fn mixer_group_authored_gain(&self, name: &str) -> Option<f32> {
        self.mixer_runtime
            .groups
            .iter()
            .find(|group| group.name == name)
            .map(|group| group.gain)
    }

    /// Current chain product of one active mixer group up to and including the
    /// root (effective group gains with snapshot overrides, runtime trims and
    /// duck factors applied), or `None` for an unknown group. This is the
    /// value reported by [`Self::source_mixer_gain`] for a source routed to
    /// that group.
    #[must_use]
    pub fn mixer_group_chain_gain(&self, name: &str) -> Option<f32> {
        self.mixer_runtime
            .groups
            .iter()
            .find(|group| group.name == name)
            .map(|group| group.chain_gain)
    }

    /// Root output bus (`0..16`) of one active mixer group, or `None` for an
    /// unknown group. Every group in a chain inherits the same root bus.
    #[must_use]
    pub fn mixer_group_bus(&self, name: &str) -> Option<u16> {
        self.mixer_runtime
            .groups
            .iter()
            .find(|group| group.name == name)
            .map(|group| group.bus)
    }

    /// Parent group name of one active mixer group; `None` for a root group or
    /// an unknown name.
    #[must_use]
    pub fn mixer_group_parent(&self, name: &str) -> Option<&str> {
        self.mixer_runtime
            .groups
            .iter()
            .find(|group| group.name == name)
            .and_then(|group| group.parent.as_deref())
    }

    /// `(depth, root bus)` of one active mixer group (a root has depth `1`), or
    /// `None` for an unknown group.
    #[must_use]
    pub fn mixer_group_depth(&self, name: &str) -> Option<(u8, u16)> {
        self.mixer_runtime
            .groups
            .iter()
            .find(|group| group.name == name)
            .map(|group| (group.depth, group.bus))
    }

    /// Authored absolute group gains overridden by one active mixer snapshot,
    /// or `None` for an unknown snapshot name. Unlisted groups keep their
    /// authored gain. Runtime group trims are not included.
    #[must_use]
    pub fn mixer_snapshot_group_gains(&self, name: &str) -> Option<&BTreeMap<String, f32>> {
        self.mixer_runtime
            .snapshots
            .iter()
            .find(|snapshot| snapshot.name == name)
            .map(|snapshot| &snapshot.group_gains)
    }

    /// Authored default transition duration in seconds (`0..=5`) of one active
    /// mixer snapshot, or `None` for an unknown snapshot name.
    #[must_use]
    pub fn mixer_snapshot_transition_seconds(&self, name: &str) -> Option<f32> {
        self.mixer_runtime
            .snapshots
            .iter()
            .find(|snapshot| snapshot.name == name)
            .map(|snapshot| snapshot.transition_seconds)
    }

    /// Authored snapshot selector from the last successful sync (`None` when no
    /// selector was active). A change of this authored selection on a later
    /// sync clears a runtime snapshot override.
    #[must_use]
    pub fn authored_mixer_snapshot(&self) -> Option<&str> {
        self.mixer_runtime.authored_snapshot.as_deref()
    }

    /// Runtime snapshot override currently in force, or `None` when the active
    /// snapshot is the authored selector (or no snapshot is selected). This is
    /// the canonical override; selecting the authored snapshot clears it.
    #[must_use]
    pub fn runtime_mixer_snapshot_override(&self) -> Option<&str> {
        self.mixer_runtime.snapshot_override.as_deref()
    }

    /// All runtime group gain trims, sorted by group name.
    #[must_use]
    pub fn mixer_group_overrides(&self) -> Vec<(&str, f32)> {
        self.mixer_runtime
            .group_overrides
            .iter()
            .map(|(name, gain)| (name.as_str(), *gain))
            .collect()
    }

    /// Runtime gain trim for one active mixer group, or `None` when no trim is
    /// active (or the group is unknown). A `1.0` trim is stored as no override.
    #[must_use]
    pub fn mixer_group_override(&self, name: &str) -> Option<f32> {
        self.mixer_runtime.group_overrides.get(name).copied()
    }
}
