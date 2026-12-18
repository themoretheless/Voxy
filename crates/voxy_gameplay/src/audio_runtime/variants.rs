//! `game.audio-random-container.v1` variant selection and loop-wrap handoff.
//!
//! A container source owns one `VariantState`: the ordered playback asset keys
//! (mirroring [`crate::AudioSourceSnapshot::playback_assets`]), every resolved
//! variant clip, the selected variant index, and a deterministic 64-bit
//! RNG. Selection happens *only* at a new playback start and at a loop wrap:
//! synchronization without a playback-identity change never reselects or
//! restarts a voice, and a loop wrap is detected from the mixer's exact
//! `voice_loop_wraps` counter so the next variant clip is installed at the
//! boundary (the output frame after the wrap is the new variant's first
//! sample) without replacing the mixer voice or resetting its filter/spatial
//! history.
//!
//! Determinism: the initial RNG state is seeded from the authored `seed`, the
//! source's ordinal in the snapshot and a hash of the asset list, so it never
//! depends on the process-local `NodeId` or on the legacy particle RNG stream.
//! Random selection draws `rng % len`; with `avoid_repeating` the same index is
//! excluded by redrawing uniformly among the other `len - 1` variants.
//! Sequential selection starts at `start_index` and advances in authored
//! order, wrapping around; it naturally cycles (and ignores `avoid_repeating`).
//!
//! Playback-identity changes (published revision of any variant, looping flag,
//! legacy bus, or the container asset list/seed) restart the voice. A restart
//! keeps the sequence advancing, except that a capacity-deferred retry keeps
//! the selection that was already waiting to start.
//!
//! Checkpoints persist the container definition plus `selected`/`rng` as an
//! optional `container` wire on the source; legacy (non-container) sources omit
//! it entirely so their checkpoint JSON stays byte-identical.

use super::*;
use crate::audio_scene::{AudioRandomContainerElement, AudioRandomPlaybackMode};
use serde::{Deserialize, Serialize};

/// SplitMix64 increment (2^64 / golden ratio).
const RNG_GOLDEN: u64 = 0x9e37_79b9_7f4a_7c15;

/// Ordered playback asset keys of one snapshot source: the container's
/// authored variants, or the single legacy `descriptor.asset`.
///
/// A container snapshot must validate and its `assets` must equal
/// `playback_assets` (extraction always sets both). A legacy source ignores
/// the informational snapshot list and keeps using `descriptor.asset`, so
/// post-extraction descriptor edits behave exactly like before containers
/// existed.
pub(super) fn playback_assets_for(
    source: &crate::AudioSourceSnapshot,
) -> Result<Vec<String>, GameplayError> {
    match &source.random_container {
        Some(container) => {
            if container.valid() && container.assets == source.playback_assets {
                Ok(container.assets.clone())
            } else {
                Err("invalid scene audio random container playback assets".into())
            }
        }
        None => Ok(vec![source.descriptor.asset.clone()]),
    }
}

/// Resolves every playback variant clip and validates the mixer sample rate.
pub(super) fn resolve_clips(
    assets: &[String],
    resolve: &mut impl FnMut(&str) -> Result<Clip, GameplayError>,
    rate: u32,
) -> Result<Vec<Clip>, GameplayError> {
    let mut clips = Vec::with_capacity(assets.len());
    for asset in assets {
        let clip = resolve(asset)?;
        if clip.sample_rate() != rate {
            return Err("scene audio clip sample rate mismatch".into());
        }
        clips.push(clip);
    }
    Ok(clips)
}

/// Aggregated publication revision over every playback variant, so a new
/// publication of any variant restarts the source (same rule as a legacy
/// asset's revision). Legacy single-asset sources keep using the raw revision.
pub(super) fn aggregate_revision(
    assets: &[String],
    revision: &mut impl FnMut(&str) -> Result<u64, GameplayError>,
) -> Result<u64, GameplayError> {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for asset in assets {
        let value = revision(asset)?;
        for byte in value.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    Ok(hash)
}

/// Optional checkpoint wire for a container source. `None` (the whole field is
/// omitted) is the legacy single-asset path; a present wire carries the
/// authored container definition and the exact deterministic selection state.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ContainerWire {
    pub(super) assets: Vec<String>,
    #[serde(default)]
    pub(super) playback_mode: AudioRandomPlaybackMode,
    #[serde(default)]
    pub(super) avoid_repeating: bool,
    #[serde(default)]
    pub(super) start_index: u16,
    #[serde(default)]
    pub(super) seed: u64,
    pub(super) selected: u16,
    pub(super) rng: u64,
}

/// Selection state for one random-container source.
#[derive(Clone, Debug)]
pub(super) struct VariantState {
    pub(super) assets: Vec<String>,
    pub(super) clips: Vec<Clip>,
    /// Index of the variant currently selected for playback.
    pub(super) selected: usize,
    /// Deterministic PRNG state after the draw that produced `selected`.
    pub(super) rng: u64,
    /// Authored RNG seed (also part of the container playback identity).
    pub(super) seed: u64,
    pub(super) mode: AudioRandomPlaybackMode,
    pub(super) avoid_repeating: bool,
    pub(super) start_index: u16,
    /// Mixer loop wraps already consumed for the current voice.
    pub(super) wraps: u64,
}

impl VariantState {
    /// Starts a fresh selection sequence for a container source: sequential
    /// playback begins at `start_index`, random playback draws the first
    /// variant from the seeded RNG.
    pub(super) fn start(
        container: &AudioRandomContainerElement,
        clips: Vec<Clip>,
        ordinal: usize,
    ) -> Self {
        let mut state = Self {
            assets: container.assets.clone(),
            clips,
            selected: 0,
            rng: initial_rng(container.seed, ordinal, &container.assets),
            seed: container.seed,
            mode: container.playback_mode,
            avoid_repeating: container.avoid_repeating,
            start_index: container.start_index,
            wraps: 0,
        };
        state.selected = state.choose(None);
        state
    }

    /// Restarts playback after a playback-identity change (same assets/seed)
    /// with freshly resolved clips. The deterministic sequence keeps going
    /// (`advance == true`) except for a capacity-deferred retry, which keeps
    /// the selection that was already waiting to start.
    pub(super) fn restarted(
        &self,
        container: &AudioRandomContainerElement,
        clips: Vec<Clip>,
        advance: bool,
    ) -> Self {
        let mut state = Self {
            assets: container.assets.clone(),
            clips,
            selected: self.selected,
            rng: self.rng,
            seed: container.seed,
            mode: container.playback_mode,
            avoid_repeating: container.avoid_repeating,
            start_index: container.start_index,
            wraps: 0,
        };
        if advance {
            state.selected = state.choose(Some(state.selected));
        }
        state
    }

    /// Restarts playback with the clips already resolved for this source (the
    /// explicit-play path has no snapshot resolver available). `advance` keeps
    /// the existing selection semantics: a fresh playback start advances the
    /// sequence, while a never-started or capacity-deferred source keeps the
    /// pick that was already waiting to start. Loop-wrap state resets to zero
    /// for the new voice.
    pub(super) fn replayed(&self, advance: bool) -> Self {
        let mut state = Self {
            assets: self.assets.clone(),
            clips: self.clips.clone(),
            selected: self.selected,
            rng: self.rng,
            seed: self.seed,
            mode: self.mode,
            avoid_repeating: self.avoid_repeating,
            start_index: self.start_index,
            wraps: 0,
        };
        if advance {
            state.selected = state.choose(Some(state.selected));
        }
        state
    }

    /// Applies authored option changes without reselecting; selection happens
    /// only at a playback start or loop wrap.
    pub(super) fn reconfigure(&mut self, container: &AudioRandomContainerElement) {
        self.mode = container.playback_mode;
        self.avoid_repeating = container.avoid_repeating;
        self.start_index = container.start_index;
    }

    /// Advances to the next variant (loop wrap) and returns its index.
    pub(super) fn advance(&mut self) -> usize {
        self.selected = self.choose(Some(self.selected));
        self.selected
    }

    fn choose(&mut self, previous: Option<usize>) -> usize {
        let len = self.assets.len();
        if len == 0 {
            return 0;
        }
        match self.mode {
            AudioRandomPlaybackMode::Sequential => match previous {
                None => usize::from(self.start_index).min(len - 1),
                Some(previous) => (previous + 1) % len,
            },
            AudioRandomPlaybackMode::Random => {
                if len == 1 {
                    return 0;
                }
                let pick = (next_rng(&mut self.rng) % len as u64) as usize;
                if self.avoid_repeating && previous == Some(pick) {
                    // Uniformly choose among the other `len - 1` variants.
                    let other = (next_rng(&mut self.rng) % (len as u64 - 1)) as usize;
                    if other >= pick { other + 1 } else { other }
                } else {
                    pick
                }
            }
        }
    }

    /// Checkpoint wire with the container definition and exact selection state.
    pub(super) fn to_wire(&self) -> ContainerWire {
        ContainerWire {
            assets: self.assets.clone(),
            playback_mode: self.mode,
            avoid_repeating: self.avoid_repeating,
            start_index: self.start_index,
            seed: self.seed,
            selected: u16::try_from(self.selected).unwrap_or(u16::MAX),
            rng: self.rng,
        }
    }

    /// Rebuilds restored state, validating every saved field and the resolved
    /// variant clips. `wraps` starts at zero because a restored mixer voice's
    /// loop-wrap counter also starts at zero.
    pub(super) fn from_wire(
        wire: &ContainerWire,
        clips: Vec<Clip>,
        rate: u32,
    ) -> Result<Self, GameplayError> {
        let container = AudioRandomContainerElement {
            assets: wire.assets.clone(),
            playback_mode: wire.playback_mode,
            avoid_repeating: wire.avoid_repeating,
            start_index: wire.start_index,
            seed: wire.seed,
        };
        if !container.valid()
            || clips.len() != wire.assets.len()
            || clips.iter().any(|clip| clip.sample_rate() != rate)
            || usize::from(wire.selected) >= wire.assets.len()
        {
            return Err("invalid audio random container checkpoint".into());
        }
        Ok(Self {
            assets: wire.assets.clone(),
            clips,
            selected: usize::from(wire.selected),
            rng: wire.rng,
            seed: wire.seed,
            mode: wire.playback_mode,
            avoid_repeating: wire.avoid_repeating,
            start_index: wire.start_index,
            wraps: 0,
        })
    }
}

/// SplitMix64 step.
fn next_rng(state: &mut u64) -> u64 {
    *state = state.wrapping_add(RNG_GOLDEN);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Stable FNV-1a hash of the ordered asset list.
fn asset_hash(assets: &[String]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for asset in assets {
        for byte in asset.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Deterministic per-source initial RNG state: authored seed, source ordinal
/// within the snapshot and the ordered asset list. No legacy RNG is used.
fn initial_rng(seed: u64, ordinal: usize, assets: &[String]) -> u64 {
    let mut state =
        asset_hash(assets) ^ seed.rotate_left(17) ^ (ordinal as u64).wrapping_mul(RNG_GOLDEN);
    next_rng(&mut state)
}

impl SceneAudioRuntime {
    /// Overwrites caller-owned stereo output. Muted voices still advance;
    /// paused voices preserve their cursor. Finished voices release capacity
    /// after a bounded drain: `ceil(d)` trailing-ear ITD flush frames when ITD
    /// is active plus the authored echo/chorus/reverb filter tail (see
    /// [`voxy_audio::AudioFilterSettings::tail_frames`]). At release any
    /// residual far-ear head-shadow/pinna IIR state is truncated. The first
    /// output frame applies the first step of each active gain ramp.
    ///
    /// Listener pause freezes the mixer exactly as before unless at least one
    /// unpaused live voice belongs to a source with
    /// `AudioSource::ignore_listener_pause` (or the `bypass_listener_effects`
    /// umbrella): those voices keep rendering while every other unpaused live
    /// voice is temporarily paused for this render and restored afterwards
    /// (voice ids, ramp state and persisted paused flags are untouched). The
    /// shared mixer bus gain ramps and post-mix reverb still advance whenever
    /// an ignoring voice renders during listener pause; per-voice cursor, gain,
    /// filter and spatial history do not.
    ///
    /// Listener volume scales the final stereo output exactly as before while
    /// no unpaused live source sets `AudioSource::ignore_listener_volume` (or
    /// `bypass_listener_effects`). If one does, the mixer scales every other
    /// rendered voice's dry and reverb-send contribution by `volume` before the
    /// shared post-mix reverb and clamp instead; voices whose source ignores
    /// listener volume stay at unit scale. The shared reverb wet tail is
    /// therefore not rescaled retroactively when the volume changes mid-tail.
    ///
    /// A scene with a live AudioRandomContainer voice is mixed one frame at a
    /// time so loop wraps select and install the next variant clip at the
    /// exact boundary; legacy-only scenes keep the single mixer call.
    pub fn render(&mut self, output: &mut [[f32; 2]]) {
        let Some(listener) = self.listener else {
            self.render_audio(output);
            self.refresh_completed_sources();
            return;
        };
        if listener.pause && !self.has_advancing_ignore_listener_pause() {
            // Pausing does not consume mixer state: cursors, gain ramps,
            // filters, ITD history and reverb tails all resume unchanged.
            output.fill([0.0; 2]);
            return;
        }
        if listener.pause {
            self.render_while_listener_paused(output, listener.volume);
        } else {
            self.render_audio_for_listener_volume(output, listener.volume);
        }
        self.refresh_completed_sources();
    }

    /// Whether any voice that listener pause would otherwise freeze must keep
    /// advancing: its source sets `ignore_listener_pause`, the voice is live
    /// and not already paused by an explicit override, scene inactivity or the
    /// spatial-without-listener gate. Without such a voice the legacy pause
    /// path (silence and no mixer call) is kept exactly.
    fn has_advancing_ignore_listener_pause(&self) -> bool {
        self.sources.values().any(|entry| {
            entry.descriptor.ignores_listener_pause()
                && entry.voice.is_some_and(|voice| {
                    self.mixer.paused(voice) == Some(false)
                        && self.mixer.voice_time(voice).is_some()
                })
        })
    }

    /// Renders while the active listener is paused and at least one ignoring
    /// voice must advance. Every other unpaused live voice is paused in the
    /// mixer only for the duration of the render, so its cursor, ramps,
    /// filters and spatial history freeze exactly like the legacy paused path;
    /// its previous paused flag is restored immediately afterwards. The
    /// shared bus gain ramps and post-mix reverb still advance (mixer-global
    /// state), and the next unpaused render resumes into that shared state.
    fn render_while_listener_paused(&mut self, output: &mut [[f32; 2]], volume: f32) {
        let mut temporarily_paused = Vec::new();
        for entry in self.sources.values() {
            let Some(voice) = entry.voice else { continue };
            if entry.descriptor.ignores_listener_pause()
                || self.mixer.paused(voice) != Some(false)
                || self.mixer.voice_time(voice).is_none()
            {
                continue;
            }
            if self.mixer.pause(voice, true).is_ok() {
                temporarily_paused.push(voice);
            }
        }
        self.render_audio_for_listener_volume(output, volume);
        for voice in temporarily_paused {
            // Paused voices are skipped by the mixer, so they cannot finish
            // during this render; a stale handle is ignored defensively.
            let _ = self.mixer.pause(voice, false);
        }
    }

    /// Applies listener volume to the current block with the legacy path when
    /// possible: `volume == 1.0` or no unpaused live source sets
    /// `ignore_listener_volume` keeps the historical render + final
    /// post-multiply exactly. Otherwise the per-voice scaled mixer path is
    /// used (see [`Mixer::render_scaled`]).
    fn render_audio_for_listener_volume(&mut self, output: &mut [[f32; 2]], volume: f32) {
        if volume == 1.0 {
            self.render_audio(output);
            return;
        }
        let ignored = self.ignoring_listener_volume_voice_ids();
        if ignored.is_empty() {
            self.render_audio(output);
            for frame in output {
                frame[0] *= volume;
                frame[1] *= volume;
            }
            return;
        }
        self.render_audio_scaled(output, volume, &ignored);
    }

    /// Unpaused live voices of sources that set `ignore_listener_volume`.
    /// Called after any temporary listener-pause pausing, so only voices that
    /// actually render are listed; a paused ignoring voice must not switch the
    /// whole block to the scaled path.
    fn ignoring_listener_volume_voice_ids(&self) -> Vec<VoiceId> {
        self.sources
            .values()
            .filter(|entry| entry.descriptor.ignores_listener_volume())
            .filter_map(|entry| entry.voice)
            .filter(|voice| {
                self.mixer.voice_time(*voice).is_some() && self.mixer.paused(*voice) == Some(false)
            })
            .collect()
    }

    /// Per-voice listener-volume render: ignoring voices keep unit scale,
    /// every other rendered voice is scaled by `volume` before the shared sum
    /// and post-mix reverb. See [`Self::render`] for the listener-volume rules
    /// and the shared-reverb caveat.
    fn render_audio_scaled(&mut self, output: &mut [[f32; 2]], volume: f32, ignored: &[VoiceId]) {
        let variant_aware = self.sources.values().any(|entry| {
            entry.variants.is_some()
                && entry
                    .voice
                    .is_some_and(|voice| self.mixer.voice_time(voice).is_some())
        });
        if !variant_aware {
            self.mixer.render_scaled(output, |voice| {
                if ignored.contains(&voice) {
                    1.0
                } else {
                    volume
                }
            });
            return;
        }
        for frame in output {
            self.mixer
                .render_scaled(std::slice::from_mut(frame), |voice| {
                    if ignored.contains(&voice) {
                        1.0
                    } else {
                        volume
                    }
                });
            self.advance_variant_wraps();
        }
    }

    /// Renders one block. Legacy-only scenes (no container source with a live
    /// voice) take the historical single `Mixer::render` path bit-for-bit.
    /// Container scenes render frame by frame: the mixer exposes loop wraps
    /// only as a counter, so one frame is the finest boundary at which the
    /// next variant can be installed before the following sample.
    fn render_audio(&mut self, output: &mut [[f32; 2]]) {
        let variant_aware = self.sources.values().any(|entry| {
            entry.variants.is_some()
                && entry
                    .voice
                    .is_some_and(|voice| self.mixer.voice_time(voice).is_some())
        });
        if !variant_aware {
            self.mixer.render(output);
            return;
        }
        for frame in output {
            self.mixer.render(std::slice::from_mut(frame));
            self.advance_variant_wraps();
        }
    }

    /// Consumes loop wraps of container voices and installs the next variant
    /// clip. The first wrap of one output frame advances the selection exactly
    /// once (a frame can contain several wraps only at extreme speed).
    fn advance_variant_wraps(&mut self) {
        let owners: Vec<NodeId> = self
            .sources
            .iter()
            .filter_map(|(owner, entry)| {
                (entry.variants.is_some() && entry.voice.is_some()).then_some(*owner)
            })
            .collect();
        for owner in owners {
            let Some(entry) = self.sources.get_mut(&owner) else {
                continue;
            };
            let Some(voice) = entry.voice else {
                continue;
            };
            let Some(wraps) = self.mixer.voice_loop_wraps(voice) else {
                continue;
            };
            let Some(state) = entry.variants.as_mut() else {
                continue;
            };
            if wraps <= state.wraps {
                continue;
            }
            let range = entry.range;
            let mut next = state.clone();
            let selected = next.advance();
            let clip = next.clips[selected].clone();
            let frames = clip.frame_count();
            let stored_clip = clip.clone();
            if self.mixer.set_voice_clip(voice, clip, range).is_ok() {
                next.wraps = wraps;
                *state = next;
                entry.clip_frames = frames;
                entry.clip = Some(stored_clip);
            } else {
                // Acknowledge the wrap without selecting a clip the mixer could
                // not install; the following wrap retries the handoff.
                state.wraps = wraps;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn container(
        assets: &[&str],
        mode: AudioRandomPlaybackMode,
        avoid_repeating: bool,
        start_index: u16,
        seed: u64,
    ) -> AudioRandomContainerElement {
        AudioRandomContainerElement {
            assets: assets.iter().map(|asset| (*asset).into()).collect(),
            playback_mode: mode,
            avoid_repeating,
            start_index,
            seed,
        }
    }

    fn clips(len: usize) -> Vec<Clip> {
        (0..len)
            .map(|index| Clip::new(48_000, vec![[(index as f32 + 1.0) / 32.0; 2]; 4]).unwrap())
            .collect()
    }

    #[test]
    fn sequential_selection_starts_at_start_index_and_cycles() {
        let definition = container(
            &["a", "b", "c"],
            AudioRandomPlaybackMode::Sequential,
            true,
            2,
            99,
        );
        let mut state = VariantState::start(&definition, clips(3), 0);
        assert_eq!(state.selected, 2);
        assert_eq!(state.advance(), 0);
        assert_eq!(state.advance(), 1);
        assert_eq!(state.advance(), 2);
        assert_eq!(state.advance(), 0);
        // Sequential ignores avoid_repeating and seed; a different start_index
        // is only read for the initial pick.
        let other = container(
            &["a", "b", "c"],
            AudioRandomPlaybackMode::Sequential,
            false,
            0,
            0,
        );
        let mut state = VariantState::start(&other, clips(3), 7);
        assert_eq!(state.selected, 0);
        assert_eq!(state.advance(), 1);
        assert_eq!(state.advance(), 2);
        // A one-variant sequential container trivially repeats itself.
        let single = container(&["a"], AudioRandomPlaybackMode::Sequential, true, 0, 0);
        let mut state = VariantState::start(&single, clips(1), 0);
        assert_eq!(state.advance(), 0);
    }

    #[test]
    fn random_selection_is_deterministic_per_source_and_avoids_repeating() {
        let definition = container(
            &["a", "b", "c", "d"],
            AudioRandomPlaybackMode::Random,
            true,
            0,
            5,
        );
        let mut first = VariantState::start(&definition, clips(4), 0);
        let mut second = VariantState::start(&definition, clips(4), 0);
        let mut sequence = vec![first.selected];
        for _ in 0..31 {
            let picked = first.advance();
            assert_eq!(picked, second.advance());
            assert_ne!(picked, sequence.last().copied().unwrap());
            assert!(picked < 4);
            sequence.push(picked);
        }
        // All four variants are reachable and never adjacent-equal.
        for index in 0..4 {
            assert!(sequence.contains(&index), "variant {index} was never drawn");
        }
        assert!(sequence.windows(2).all(|pair| pair[0] != pair[1]));

        // A different source ordinal (or seed) yields a different stream, so
        // two sources with the same container do not simply mirror each other.
        let mut other_source = VariantState::start(&definition, clips(4), 1);
        let mut other_seed = VariantState::start(
            &container(
                &["a", "b", "c", "d"],
                AudioRandomPlaybackMode::Random,
                true,
                0,
                6,
            ),
            clips(4),
            0,
        );
        let same_source: Vec<usize> = (0..8).map(|_| first.advance()).collect();
        let other_source: Vec<usize> = (0..8).map(|_| other_source.advance()).collect();
        let other_seed: Vec<usize> = (0..8).map(|_| other_seed.advance()).collect();
        assert_ne!(same_source, other_source);
        assert_ne!(same_source, other_seed);
    }

    #[test]
    fn random_without_avoid_repeating_can_repeat_and_one_variant_is_stable() {
        let definition = container(&["a", "b"], AudioRandomPlaybackMode::Random, false, 0, 11);
        let mut state = VariantState::start(&definition, clips(2), 0);
        let sequence: Vec<usize> = (0..40).map(|_| state.advance()).collect();
        assert!(sequence.windows(2).any(|pair| pair[0] == pair[1]));
        assert!(sequence.iter().all(|index| *index < 2));

        let single = container(&["a"], AudioRandomPlaybackMode::Random, true, 0, 0);
        let mut state = VariantState::start(&single, clips(1), 0);
        for _ in 0..4 {
            assert_eq!(state.advance(), 0);
        }
    }

    #[test]
    fn restart_advances_sequence_but_deferred_retry_keeps_the_pending_pick() {
        let definition = container(
            &["a", "b", "c"],
            AudioRandomPlaybackMode::Sequential,
            false,
            0,
            0,
        );
        let state = VariantState::start(&definition, clips(3), 0);
        assert_eq!(state.selected, 0);
        let advanced = state.restarted(&definition, clips(3), true);
        assert_eq!(advanced.selected, 1);
        assert_eq!(advanced.wraps, 0);
        let retried = state.restarted(&definition, clips(3), false);
        assert_eq!(retried.selected, 0);
        assert_eq!(retried.wraps, 0);
        // Reconfiguring options does not reselect.
        let mut state = advanced;
        let mut reordered = definition.clone();
        reordered.start_index = 2;
        reordered.avoid_repeating = true;
        state.reconfigure(&reordered);
        assert_eq!(state.selected, 1);
        assert_eq!(state.advance(), 2);
    }

    #[test]
    fn container_wire_roundtrips_and_rejects_tampering() {
        let definition = container(
            &["a", "b", "c"],
            AudioRandomPlaybackMode::Random,
            true,
            0,
            17,
        );
        let mut state = VariantState::start(&definition, clips(3), 3);
        state.advance();
        state.advance();
        let wire = state.to_wire();
        assert_eq!(wire.selected as usize, state.selected);
        let json = serde_json::to_string(&wire).unwrap();
        let parsed: ContainerWire = serde_json::from_str(&json).unwrap();
        let restored = VariantState::from_wire(&parsed, clips(3), 48_000).unwrap();
        assert_eq!(restored.selected, state.selected);
        assert_eq!(restored.rng, state.rng);
        assert_eq!(restored.assets, state.assets);
        assert_eq!(restored.seed, state.seed);
        assert_eq!(restored.wraps, 0);
        // The next selections after restore match uninterrupted playback.
        let mut expected = state.clone();
        let continued: Vec<usize> = (0..6).map(|_| expected.advance()).collect();
        let mut restored = restored;
        assert_eq!(
            (0..6).map(|_| restored.advance()).collect::<Vec<_>>(),
            continued
        );

        let mut bad = parsed.clone();
        bad.selected = 3;
        assert!(VariantState::from_wire(&bad, clips(3), 48_000).is_err());
        let mut bad = parsed.clone();
        bad.assets[1] = bad.assets[0].clone();
        assert!(VariantState::from_wire(&bad, clips(3), 48_000).is_err());
        let mut bad = parsed.clone();
        bad.start_index = 9;
        assert!(VariantState::from_wire(&bad, clips(3), 48_000).is_err());
        assert!(VariantState::from_wire(&parsed, clips(2), 48_000).is_err());
        assert!(VariantState::from_wire(&parsed, clips(3), 44_100).is_err());
        assert!(serde_json::from_str::<ContainerWire>(&json).is_ok());
        assert!(
            serde_json::from_str::<ContainerWire>(
                r#"{"assets":["a"],"selected":0,"rng":0,"bogus":1}"#
            )
            .is_err()
        );
    }
}
