//! Sidechain ducking: deterministic envelope state, source-group activity and
//! runtime getters.
//!
//! A `game.audio-mixer-duck.v1` descriptor links a source mixer group to a
//! distinct target group. The source group counts as active while at least one
//! *audible* post-sync voice is routed to it or to one of its descendants:
//! the source has a live mixer voice (admitted, not deferred/stopped/completed
//! and not a stale handle), is not muted by its authored descriptor and is not
//! paused by an explicit pause override, scene inactivity or the
//! spatial-without-listener gate. Listener pause is a render-time gate and
//! does not change duck activity; a source whose voice is audible but has zero
//! gain still counts (gain is not a mute).
//!
//! Each duck owns a normalized linear envelope `level` in `0..=1`
//! (`0` = no duck, `1` = full `amount`). While the source group is active,
//! `level` rises at `1 / attack_seconds` until it reaches `1`; while inactive
//! it falls at `1 / release_seconds` until it reaches `0`. The envelope is
//! advanced only by [`SceneAudioRuntime::synchronize_at`] /
//! [`SceneAudioRuntime::synchronize_published_at`] `elapsed_seconds` (a
//! non-positive or nonfinite value advances no time; the non-elapsed
//! `synchronize` variants use `dt = 0`). A zero attack/release duration snaps
//! immediately. The envelope is time-delta based, so a checkpoint only has to
//! persist the level and activity target: no absolute clock is stored.
//! Envelope level persists by duck name across synchronizes and restores;
//! changed `amount`/attack/release fields apply to the carried level, while a
//! removed, disabled or inactive duck drops its state and a later re-add
//! starts again at level `0`.
//!
//! The duck factor is `1 - amount * level`. Every duck factor targeting one
//! group is multiplied into that group's effective gain after the authored
//! gain, the selected snapshot override and the runtime group trim:
//! `effective = base * runtime_trim * product(duck factors)`. Because the
//! ordinary chain product multiplies effective gains from the group to the
//! root, the target group's descendants inherit the factor while the target's
//! ancestors and the source group stay unchanged. Multiple ducks on the same
//! target combine multiplicatively. Ducks only scale gains (never route or
//! restart voices) and activity is derived from the post-sync voice state, so
//! there is no ducking feedback loop. A source group that is itself a
//! descendant of the target naturally sees the target's attenuation through
//! the chain product (a hierarchy overlap, not a special case); activity
//! depends only on voice liveness, never on the resulting gains.
use super::*;
use crate::audio_scene::{
    AUDIO_MIXER_MAX_GROUP_DEPTH, AudioMixerDuckSnapshot, AudioMixerGroupSnapshot,
};
use std::collections::BTreeMap;

/// One active sidechain duck from the last successful synchronization together
/// with its deterministic envelope state.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct DuckRuntimeState {
    pub(super) duck: AudioMixerDuckSnapshot,
    /// Normalized envelope depth (`0.0` = no duck, `1.0` = full `amount`).
    pub(super) level: f32,
    /// Source-group activity observed at the last synchronize (the envelope
    /// target used for the last advance).
    pub(super) active: bool,
}

impl DuckRuntimeState {
    pub(super) fn new(duck: AudioMixerDuckSnapshot) -> Self {
        Self {
            duck,
            level: 0.0,
            active: false,
        }
    }

    /// Current envelope multiplier for this duck: `1 - amount * level`.
    #[must_use]
    pub(super) fn factor(&self) -> f32 {
        1.0 - self.duck.amount * self.level
    }

    /// Advances the linear attack/release envelope by `elapsed_seconds` toward
    /// `active`. Non-positive/nonfinite elapsed time leaves `level` unchanged
    /// (the `active` target is still updated); zero duration snaps immediately.
    pub(super) fn advance(&mut self, active: bool, elapsed_seconds: f64) {
        self.active = active;
        let dt = if elapsed_seconds.is_finite() && elapsed_seconds > 0.0 {
            elapsed_seconds
        } else {
            0.0
        };
        if active {
            self.level = if self.duck.attack_seconds <= 0.0 {
                1.0
            } else {
                // Convert the elapsed fraction to f32 before accumulating so
                // exact wall-time fractions (for example 0.2 s of a 0.4 s
                // release) land on the expected f32 endpoint instead of
                // leaving an f32-vs-f64 representation residue.
                let step = (dt / f64::from(self.duck.attack_seconds)) as f32;
                (self.level + step).min(1.0)
            };
        } else {
            self.level = if self.duck.release_seconds <= 0.0 {
                0.0
            } else {
                let step = (dt / f64::from(self.duck.release_seconds)) as f32;
                (self.level - step).max(0.0)
            };
        }
        self.level = self.level.clamp(0.0, 1.0);
    }
}

/// Whether `group` is `ancestor` itself or one of its descendants in the
/// active mixer group hierarchy.
fn group_is_descendant(groups: &[AudioMixerGroupSnapshot], group: &str, ancestor: &str) -> bool {
    let mut cursor = Some(group);
    let mut steps = 0_usize;
    while let Some(name) = cursor {
        if name == ancestor {
            return true;
        }
        steps += 1;
        if steps > AUDIO_MIXER_MAX_GROUP_DEPTH {
            break;
        }
        cursor = groups
            .iter()
            .find(|candidate| candidate.name == name)
            .and_then(|candidate| candidate.parent.as_deref());
    }
    false
}

impl MixerRuntimeModel {
    /// Current per-group duck factors: the product of every duck targeting
    /// one group. Groups without a targeting duck are absent so their
    /// effective gain is computed by the exact legacy path.
    pub(super) fn duck_group_factors(&self) -> BTreeMap<String, f32> {
        let mut factors: BTreeMap<String, f32> = BTreeMap::new();
        for state in &self.duck_states {
            let factor = state.factor();
            factors
                .entry(state.duck.target_group.clone())
                .and_modify(|existing| *existing *= factor)
                .or_insert(factor);
        }
        factors
    }

    /// Advances every duck envelope from the post-sync per-source activity and
    /// recomputes the group chain gains. `active_sources` carries the mixer
    /// group (if any) of every audible post-sync source; a duck source group
    /// is active when any of them is the source group or a descendant.
    pub(super) fn advance_ducks(&mut self, active_sources: &[Option<&str>], elapsed_seconds: f64) {
        let activity: Vec<bool> =
            self.duck_states
                .iter()
                .map(|state| {
                    active_sources.iter().flatten().copied().any(|group| {
                        group_is_descendant(&self.groups, group, &state.duck.source_group)
                    })
                })
                .collect();
        for (state, active) in self.duck_states.iter_mut().zip(activity) {
            state.advance(active, elapsed_seconds);
        }
        self.recompute_gains();
    }
}

impl SceneAudioRuntime {
    /// Names of the active, enabled mixer ducks from the last successful sync,
    /// sorted by name. Empty before the first sync, for scenes without
    /// `game.audio-mixer-duck.v1` and for legacy checkpoint restores.
    #[must_use]
    pub fn mixer_duck_names(&self) -> Vec<&str> {
        self.mixer_runtime
            .duck_states
            .iter()
            .map(|state| state.duck.name.as_str())
            .collect()
    }

    /// Current deterministic envelope multiplier of one mixer duck:
    /// `1 - amount * level`. `1.0` before any attack and after a release
    /// completes; `1 - amount` at full duck. `None` for an unknown/pre-sync
    /// duck name.
    #[must_use]
    pub fn mixer_duck_factor(&self, name: &str) -> Option<f32> {
        self.mixer_runtime
            .duck_states
            .iter()
            .find(|state| state.duck.name == name)
            .map(DuckRuntimeState::factor)
    }

    /// Whether one mixer duck's source group was active at the last
    /// synchronize (the envelope's current target). This is the activity flag,
    /// not `level > 0`: it is `false` during a release tail. `None` for an
    /// unknown/pre-sync duck name.
    #[must_use]
    pub fn mixer_duck_active(&self, name: &str) -> Option<bool> {
        self.mixer_runtime
            .duck_states
            .iter()
            .find(|state| state.duck.name == name)
            .map(|state| state.active)
    }

    /// Current normalized envelope level (`0.0` = no duck, `1.0` = full
    /// `amount`) of one mixer duck, or `None` for an unknown/pre-sync name.
    #[must_use]
    pub fn mixer_duck_level(&self, name: &str) -> Option<f32> {
        self.mixer_runtime
            .duck_states
            .iter()
            .find(|state| state.duck.name == name)
            .map(|state| state.level)
    }

    /// Product of the current envelope multipliers of every active duck
    /// targeting one active mixer group (`1.0` when no duck targets it), or
    /// `None` for an unknown group. This factor is multiplied into the
    /// group's effective gain and inherited by its descendants through the
    /// chain product.
    #[must_use]
    pub fn mixer_duck_group_factor(&self, group: &str) -> Option<f32> {
        if !self
            .mixer_runtime
            .groups
            .iter()
            .any(|candidate| candidate.name == group)
        {
            return None;
        }
        let mut factor = 1.0_f32;
        for state in &self.mixer_runtime.duck_states {
            if state.duck.target_group == group {
                factor *= state.factor();
            }
        }
        Some(factor)
    }

    /// Source group name of one active mixer duck, or `None` when unknown.
    #[must_use]
    pub fn mixer_duck_source_group(&self, name: &str) -> Option<&str> {
        self.mixer_runtime
            .duck_states
            .iter()
            .find(|state| state.duck.name == name)
            .map(|state| state.duck.source_group.as_str())
    }

    /// Target group name of one active mixer duck, or `None` when unknown.
    #[must_use]
    pub fn mixer_duck_target_group(&self, name: &str) -> Option<&str> {
        self.mixer_runtime
            .duck_states
            .iter()
            .find(|state| state.duck.name == name)
            .map(|state| state.duck.target_group.as_str())
    }

    /// Authored `amount` (`0..=1`) of one active mixer duck, or `None` when
    /// unknown.
    #[must_use]
    pub fn mixer_duck_amount(&self, name: &str) -> Option<f32> {
        self.mixer_runtime
            .duck_states
            .iter()
            .find(|state| state.duck.name == name)
            .map(|state| state.duck.amount)
    }
}
