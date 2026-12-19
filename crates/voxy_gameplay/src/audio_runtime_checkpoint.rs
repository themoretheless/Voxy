//! Scene audio owner state plus bounded mixer wire representation. Derived
//! spatial low-pass cutoffs (including the occlusion muffle cutoff) and per-channel
//! biquad history travel inside each voice, so a restored runtime continues
//! bit-identically until the next `synchronize` retunes from scene geometry.
//! Current listener/source positions and `near`/`far` stay scene-owned; only the
//! minimal previous-position Doppler baseline is serialized (below). Combined
//! scene-static/voxel occlusion is derived from collider and voxel-world
//! geometry and is not stored in this wire: saved channel gains carry the last applied attenuation,
//! restored voices keep their saved cutoff/history, the restored occlusion getter
//! reports `1.0`, and the next `synchronize` re-derives occlusion and the combined
//! cutoff from the scene. Post-mix reverb settings and delay-buffer history are
//! stored on the mixer wire, so restored playback keeps its tail until the next
//! `synchronize` re-derives the selected containing/falloff-blended
//! [`crate::AudioReverb`] zone configuration; damping, pre-delay and their
//! state (filter/pre-delay rings) are optional/legacy-compatible, old wires
//! missing `pre_delay` restore `0.0` (legacy delay-only/damping-extended state),
//! and old wires without reverb restore as a dry bypass. Directional cone state
//! is likewise
//! scene-owned: saved channel gains carry the last cone × occlusion attenuation,
//! restored cone gain reports `1.0` until the next `synchronize` re-derives the
//! source forward axis and [`crate::AudioCone`] configuration from the scene.
//! The mixer wire's per-voice `speed` carries each source's base/user pitch, not
//! the Doppler-multiplied effective speed. The minimal Doppler motion baseline
//! is serialized as optional fields: each source carries its previous world
//! position, derived velocity and Doppler multiplier, and the checkpoint carries
//! the previous listener snapshot (position, right/forward/up axes) plus listener
//! velocity. Listener `forward`/`up` are optional for legacy wires; when both are
//! absent, a world-up basis (`forward = up × right`, `up = right × forward`) is
//! reconstructed from `right` so pre-pinna checkpoints keep restoring.
//! Restored voices resume at the saved effective speed and the first
//! post-restore elapsed-time sync derives the same velocities/Doppler as
//! uninterrupted playback. Older wires without these optional fields restore a
//! zero motion baseline and unit Doppler (the previous task-61 semantics); their
//! `speed` field already contained the user pitch and restores as base pitch.
//! Listener identity and current scene geometry remain scene-owned and are not
//! serialized: a swapped listener is positional motion from the saved previous
//! listener position, matching the runtime teleport semantics. Saved baselines
//! are bounded (positions/listener axes within `+/- 1e6 m`, velocities within the
//! Doppler `+/- 1e6 m/s` clamp) and checked for consistency: source baselines are
//! all-or-none, a listener baseline requires source baselines (when sources
//! exist), and each saved Doppler multiplier must match the value recomputed
//! from the saved positions/velocities for some atmosphere within the authored
//! `-50..=60 °C` speed-of-sound range (atmosphere is scene-owned and not on the
//! wire; the default 20 °C path recomputes at 343 m/s). Partial, inconsistent or
//! tampered motion baselines are rejected before a runtime is returned. They
//! carry no atmosphere either; a restored listener baseline uses the reference
//! 20 °C / 50 % / 101.325 kPa assumptions until the next sync re-derives the
//! active listener's authored atmosphere from the scene.
//! Per-voice interaural time delay travels in the mixer voice wire: `itd` is
//! the signed seconds bits and optional `itd_delay` is canonical base64 per-ear
//! delay-line history (oldest-to-newest, left then right) present iff `itd` is
//! nonzero. Legacy wires missing both restore zero ITD/empty history and stay on
//! the exact legacy path; a nonzero ITD is checked against the saved
//! source/listener baseline geometry over the authored atmosphere speed range
//! (zero ITD is always accepted, including center/front/back and legacy wires).
//! Legacy/partial wires with both baselines absent keep the documented nonzero
//! ITD acceptance, but a present source baseline without a listener baseline
//! rejects nonzero ITD because the lateral geometry cannot be verified; the
//! motion validator rejects a listener baseline without a source baseline.
//! The mixer validates ITD finiteness/range, delay-memory length/canonical
//! encoding/sample bounds, the ITD/delay presence invariant, and an optional
//! bounded `tail_frames` drain counter for one-shot voices whose clip ended
//! while a lagging-ear tail was pending (`cursor == clip length`, omitted when
//! zero and on legacy wires). Draining requires nonzero ITD/delay memory and
//! `looping == false`; enabling looping during drain cancels the tail, restarts
//! at cursor 0 and retains delay history, while setting ITD to zero mid-drain
//! cancels the silent tail and releases the voice immediately. Retuning ITD
//! mid-drain keeps `max(remaining, ceil(new d))` drain frames; the count is
//! ITD-only, so far-ear head-shadow IIR residue is truncated at release (looping
//! keeps it). Restored voices
//! resume their delayed tails bit-exactly; the next sync re-derives ITD from
//! scene geometry and listener atmosphere, using the restored reference-atmosphere
//! listener baseline if a local spatial/range setter runs before that sync.
//! Per-voice head shadow travels as `head_shadow` strength bits (legacy missing
//! → `0.0` bypass), optional `head_shadow_side` (`1` left / `2` right) and
//! optional `head_shadow_state` far-ear one-pole memory (`f64` bits). Nonzero
//! strength requires nonzero ITD/delay memory, the far-ear side opposite the
//! ITD sign, and finite bounded memory; strength 0 (or a pending strength with
//! zero ITD) requires no side/state. Legacy wires missing all three restore the
//! head-shadow bypass bit-exactly. Runtime additionally validates nonzero
//! strength against the saved baseline geometry (`|azimuth|/(pi/2)`; geometry
//! only, atmosphere-independent), rejecting source-baseline-without-listener
//! and non-spatial/zero-ITD cases while keeping the both-baselines-absent
//! partial-wire acceptance; zero strength is accepted as the legacy bypass.
//! Filtered far-ear tails continue bit-exactly across checkpoints; the next sync
//! re-derives strength and far side from scene geometry. Because the bounded
//! drain counter is ITD-only, a one-shot voice that releases at the end of its
//! ITD drain drops residual far-ear IIR state even though it is serialized while
//! the voice is alive.
//! Per-voice pinna front/back + elevation state travels as optional
//! `pinna_cutoff_hz` (bits, `(0, 20 kHz]`) and per-ear `pinna_state` memory
//! (`f64` bits, left then right), present together or both absent for the exact
//! level-front/center/legacy bypass. Legacy wires missing both restore the
//! bypass bit-exactly. The runtime validates a saved nonzero cutoff against the
//! saved listener/source baseline geometry (`source_pinna_cutoff_hz`, tolerance
//! `1e-2 Hz`), rejecting non-spatial, geometry-bypass, inconsistent and
//! source-baseline-without-listener cases while keeping both-baselines-absent
//! partial-wire acceptance; the next sync re-derives the cue from scene geometry.
//! Like the far-ear head-shadow one-pole, pinna memory is processed during the
//! bounded ITD drain tail and truncated at release; it survives seek resets and
//! is retained indefinitely for looping voices.
//! Per-voice playable sub-range frame bounds travel as optional
//! `range_start_frame`/`range_end_frame` fields (both absent for
//! legacy/unrestricted voices, keeping old wire JSON byte-compatible). Restored
//! bounds are validated against the resolved clip frame count
//! (`start < end <= clip length`) and the saved cursor/tail invariant
//! (`start <= cursor < end`, or `cursor == end` with `tail_frames > 0` for a
//! non-looping ranged one-shot draining its ITD tail). Range changes re-derived
//! by the next scene sync apply through the mixer range setter; checkpoint
//! continuation keeps the saved range active until then.
//! Per-voice authored filter state travels as optional `filters` (biquad,
//! distortion, echo and chorus parameter bits plus bounded base64 delay-line
//! history and chorus phase, and an optional `reverb_filter` object with all
//! f32 parameter bits plus one canonical base64 pre-delay/comb/all-pass/filter
//! state blob) and optional `filter_tail_frames` (the echo/chorus/reverb part
//! of the drain counter, omitted when zero). Legacy wires without both fields
//! restore the exact bypass; the saved chain is validated by the mixer
//! checkpoint (finite/bounded fields, buffer lengths, ring indices, phase
//! range and consistent drain counters) before a runtime is returned. Filter
//! components themselves are scene-owned: the next `synchronize` re-derives
//! them (identical settings are a state-preserving no-op, changed settings
//! retune the restored voice).
//! Scalar AudioSource parity fields (`pan_stereo`, `spatial_blend`, `spread`,
//! `doppler_level`, `rolloff_factor`, `rolloff_custom_curve`, `min_volume`,
//! `max_volume`, `velocity_update_mode`, `spatialize`, `spatialize_post_effects`,
//! `reverb_zone_mix`, `bypass_reverb_zones`, `bypass_listener_effects`) travel
//! inside the existing `descriptor` JSON with serde defaults: legacy wires
//! missing them restore the legacy values; defaults `spatial_blend: None`,
//! `rolloff_factor: 1.0`, `rolloff_custom_curve: []`, `min_volume: 0.0`,
//! `max_volume: 1.0`, `velocity_update_mode: auto`, `spatialize: false`,
//! `spatialize_post_effects: false`, `reverb_zone_mix: 1.0` and both bypass
//! flags `false` are omitted when serialized, so legacy no-blend wires remain
//! byte-compatible; a saved voice send must equal
//! `descriptor.effective_reverb_send()`. Listener `velocity_update_mode` is
//! carried as optional `listener_motion.velocity_update_mode` (omitted at
//! `auto`; legacy wires restore `auto`). `spread` only changes the saved
//! per-ear channel gains; ITD, head-shadow, pinna and Doppler values do
//! not depend on it, so it is validated through `AudioSource::valid()` but
//! does not alter the blend-weight consistency checks. Restored blended voice
//! state is validated against `descriptor.spatial_weight()`: nonzero saved ITD,
//! head-shadow strength and pinna cues must match the geometry-derived values
//! scaled by the effective blend weight (pinna cutoff blended logarithmically,
//! notch/elevation cues linearly; legacy weight 1.0 keeps the historical
//! comparisons exactly), and the saved Doppler multiplier must lie within the
//! geometry-derived range scaled by `doppler_level * spatial_weight` (legacy
//! level 1 / weight 1 keeps the historical range check exactly). Changing
//! `spatial_blend` or `doppler_level` on a wire without the matching saved
//! voice state is therefore rejected as inconsistent.
//! Random-container sources add an optional per-source `container` wire with
//! the authored variant list, playback mode, avoid-repeating flag, start
//! index, seed, selected variant index and deterministic RNG state. It is
//! omitted when absent, so legacy checkpoint JSON stays byte-identical;
//! restore resolves every variant clip and validates the saved container
//! descriptor and selected index before a runtime is returned.
//! Procedural `game.audio-sample-provider.v1` sources add an optional
//! per-source `sample_provider` descriptor plus an owner-qualified synthetic
//! clip key in the existing mixer voice wire. Restore re-synthesizes the
//! deterministic clip from the saved descriptor at the checkpoint sample rate,
//! so no host clip lookup is required; legacy and asset-only wires omit the
//! field and stay byte-identical.
//! A pending clip sample-frame seek (recorded while a source had no live voice)
//! travels as the optional per-source `pending_seek_frame`; it is omitted when
//! absent so legacy JSON stays byte-identical. Restore validates the frame
//! against the resolved clip (the container's selected variant for random
//! containers), rejects a pending seek alongside a live voice, and the next
//! started voice applies the restored target. Live seek cursors already travel
//! in the mixer voice wire; no extra field is emitted for them.
//! Runtime mixer overrides add an optional `mixer_runtime` wire carrying the
//! last-sync group/snapshot model, authored selector baseline, snapshot
//! override and group gain trims. It is absent for legacy and override-free
//! checkpoints (byte-identical JSON), validated and reconstructed on restore,
//! and the saved active `mixer_snapshot` must agree with the runtime selection.
//! The same optional wire carries active sidechain duck definitions and their
//! deterministic envelope state: the saved normalized `level` (`0..=1`), the
//! last source-group `active` flag and the authored duck fields (source/target
//! group, amount, attack/release seconds) needed to validate the wire and
//! recompute ducked chain gains. Envelope advancement is delta-time based
//! (`synchronize_at` `elapsed_seconds`), so no absolute timestamp is stored;
//! the level and activity target continue the attack/release envelope exactly.
//! The wire is emitted for any active duck even without runtime overrides;
//! duck-free, override-free and legacy checkpoint JSON stays byte-identical.
use super::playback::{PlaybackState, PlaybackWire, legacy_playback, playback_wire};
use super::variants::ContainerWire;
use super::*;
use serde::{Deserialize, Serialize};
use voxy_audio::{
    GainCheckpoint, LowPassCheckpoint, MixerCheckpoint, ReverbCheckpoint, VoiceCheckpoint,
    VoiceRange,
};
use voxy_scene::{ObjectId, SceneGraph};

use crate::audio_scene::valid_mixer_name;

#[path = "audio_runtime_checkpoint/validation.rs"]
mod validation;
use validation::*;

#[path = "audio_runtime_checkpoint/filter_wire.rs"]
mod filter_wire;

#[path = "audio_runtime_checkpoint/mixer_runtime.rs"]
mod mixer_runtime;
use mixer_runtime::*;

/// Host output compatibility and admission policy; counts bound logical state.
#[derive(Clone, Copy, Debug)]
pub struct SceneAudioCheckpointLimits {
    pub sample_rate: u32,
    /// Maximum number of simultaneously voice-bearing sources (bounded by the
    /// host's voice capacity). Capacity-deferred source records (which hold no
    /// mixer voice) are additionally bounded by `max_bytes`; legacy no-steal
    /// checkpoints never contain any.
    pub max_sources: usize,
    pub max_buses: usize,
    pub max_bytes: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneAudioCheckpoint {
    version: u32,
    mixer: MixerWire,
    sources: Vec<Source>,
    authored_buses: Vec<usize>,
    /// Previous listener snapshot + derived velocity for the Doppler baseline.
    /// Absent on legacy wires; `#[serde(default)]` keeps them restorable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    listener_motion: Option<ListenerMotion>,
    /// Selected mixer snapshot name from the last successful sync. Absent for
    /// legacy/no-snapshot wires; restoring it keeps the next sync from treating
    /// an already-applied snapshot as a fresh transition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mixer_snapshot: Option<String>,
    /// Live-voice priority evictions performed before this checkpoint. Absent
    /// on legacy/no-steal wires (`0`); serialized only when nonzero.
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    voice_evictions: u64,
    /// Optional runtime mixer overrides with the last-sync group/snapshot
    /// model needed to validate and continue them, plus active sidechain duck
    /// definitions and their envelope levels/activity. Absent unless a runtime
    /// snapshot override or group gain trim is active or an active duck
    /// exists, so legacy, override-free and duck-free checkpoint JSON stays
    /// byte-identical.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mixer_runtime: Option<MixerRuntimeWire>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    owner: ObjectId,
    descriptor: AudioSource,
    voice: Option<u64>,
    revision: u64,
    /// Previous world-space position at the last successful sync (Doppler
    /// velocity baseline); absent on legacy wires.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    previous_position: Option<[f32; 3]>,
    /// Derived source velocity at the checkpoint; present iff the wire carries a
    /// new-format motion baseline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    velocity: Option<[f32; 3]>,
    /// Doppler multiplier bits at the checkpoint; legacy default is `1.0`.
    #[serde(default = "default_doppler_pitch_bits")]
    doppler_pitch: u32,
    /// Mixer-group chain product applied to this voice (f32 bits), present iff
    /// `descriptor.mixer_group` is set; legacy ungrouped wires omit it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mixer_gain: Option<u32>,
    /// Effective routed bus applied to this voice when grouped; present iff
    /// `descriptor.mixer_group` is set; legacy ungrouped wires omit it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mixer_bus: Option<usize>,
    /// Monotonic source admission order used for equal-priority eviction
    /// ties. Only serialized while stealing/deferral state is active
    /// (`voice_evictions` nonzero or a deferred source exists); legacy
    /// no-steal wires omit it and derive a deterministic order on restore.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    admission_order: Option<u64>,
    /// Source is waiting for a voice after being rejected or evicted by
    /// priority admission. Only serialized when true (stealing scenarios).
    #[serde(default, skip_serializing_if = "is_false")]
    deferred: bool,
    /// Optional playback intent for states that cannot be derived from the
    /// legacy wire (live/tombstone voice, deferred flag, `play_on_awake`).
    /// Omitted on every legacy/default wire so its JSON stays byte-identical.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    playback: Option<PlaybackWire>,
    /// Optional AudioRandomContainer state: authored container definition,
    /// selected variant index and deterministic RNG state. Absent for legacy
    /// single-asset sources so their checkpoint JSON stays byte-identical.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    container: Option<ContainerWire>,
    /// Optional procedural provider descriptor for `game.audio-sample-provider.v1`
    /// sources; omitted for legacy and asset-only sources.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sample_provider: Option<AudioSampleProviderElement>,
    /// Absolute clip sample-frame pending seek remembered while the source has
    /// no live voice (capacity-deferred, stopped or completed one-shot). Only
    /// serialized when a pending seek exists, so legacy JSON stays byte-
    /// identical; the next started voice consumes it. Restore validates the
    /// frame against the resolved clip and rejects it alongside a live voice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pending_seek_frame: Option<u64>,
}
#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_false(value: &bool) -> bool {
    !*value
}
#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_zero_u64(value: &u64) -> bool {
    *value == 0
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct GainWire {
    current: u64,
    target: u64,
    remaining: u32,
}
impl From<GainCheckpoint> for GainWire {
    fn from(g: GainCheckpoint) -> Self {
        Self {
            current: g.current,
            target: g.target,
            remaining: g.remaining,
        }
    }
}
impl From<GainWire> for GainCheckpoint {
    fn from(g: GainWire) -> Self {
        Self {
            current: g.current,
            target: g.target,
            remaining: g.remaining,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LowPassWire {
    cutoff_hz: u32,
    state: [[u64; 2]; 2],
}
impl From<LowPassCheckpoint> for LowPassWire {
    fn from(lowpass: LowPassCheckpoint) -> Self {
        Self {
            cutoff_hz: lowpass.cutoff_hz,
            state: lowpass.state,
        }
    }
}
impl From<LowPassWire> for LowPassCheckpoint {
    fn from(lowpass: LowPassWire) -> Self {
        Self {
            cutoff_hz: lowpass.cutoff_hz,
            state: lowpass.state,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FilterBiquadWire {
    cutoff_hz: u32,
    resonance: u32,
    state: [[u64; 2]; 2],
    /// Custom low-pass cutoff curve anchor bits; empty/omitted for legacy
    /// empty-curve wires and for high-pass.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    custom_cutoff_curve: Vec<u32>,
    /// Runtime-resolved low-pass cutoff bits; omitted when no curve is active.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    applied_cutoff_hz: Option<u32>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DistortionFilterWire {
    distortion_level: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EchoFilterWire {
    delay_ms: u32,
    decay_ratio: u32,
    wet_mix: u32,
    dry_mix: u32,
    index: usize,
    state: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChorusFilterWire {
    delay_ms: u32,
    rate_hz: u32,
    depth: u32,
    wet_mix: u32,
    dry_mix: u32,
    spread_degrees: u32,
    /// Chorus feedback bits; legacy wires omit it and restore legacy `0.0`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    feedback: Option<u32>,
    /// Second voice wet gain bits; legacy wires omit it and restore `0.0`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wet_mix_2: Option<u32>,
    /// Third voice wet gain bits; legacy wires omit it and restore `0.0`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wet_mix_3: Option<u32>,
    phase: u64,
    index: usize,
    state: String,
}
/// Per-voice Unity-style reverb filter wire: all f32 parameter bits plus the
/// canonical base64 delay/filter state. Legacy wires omit the field entirely
/// (no reverb filter).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReverbFilterWire {
    dry_level: u32,
    room: u32,
    room_hf: u32,
    decay_time: u32,
    decay_hf_ratio: u32,
    reflections_level: u32,
    reflections_delay: u32,
    reverb_level: u32,
    reverb_delay: u32,
    diffusion: u32,
    density: u32,
    hf_reference: u32,
    lf_reference: u32,
    state: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FiltersWire {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    low_pass: Option<FilterBiquadWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    high_pass: Option<FilterBiquadWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    distortion: Option<DistortionFilterWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    echo: Option<EchoFilterWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    chorus: Option<ChorusFilterWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reverb_filter: Option<ReverbFilterWire>,
}
fn default_speed_bits() -> u32 {
    1.0_f32.to_bits()
}
fn default_reverb_send_bits() -> u32 {
    1.0_f32.to_bits()
}
fn default_itd_bits() -> u32 {
    0.0_f32.to_bits()
}
fn default_head_shadow_bits() -> u32 {
    0.0_f32.to_bits()
}
#[allow(clippy::trivially_copy_pass_by_ref)] // Serde skip predicate borrows its field.
fn is_zero_tail_frames(value: &u32) -> bool {
    *value == 0
}
fn default_doppler_pitch_bits() -> u32 {
    1.0_f32.to_bits()
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct VoiceWire {
    serial: u64,
    clip: String,
    cursor: usize,
    #[serde(default)]
    fraction: u32,
    #[serde(default = "default_speed_bits")]
    speed: u32,
    /// Per-voice post-mix reverb send bits; legacy wires default to `1.0`.
    #[serde(default = "default_reverb_send_bits")]
    reverb_send: u32,
    /// Per-voice signed ITD seconds bits; legacy wires missing it restore `0.0`.
    #[serde(default = "default_itd_bits", alias = "itd_seconds")]
    itd: u32,
    /// Canonical base64 per-ear ITD delay-line history; absent for zero ITD and
    /// on legacy wires.
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "delay")]
    itd_delay: Option<String>,
    /// Remaining zero-input ITD drain frames for a non-looping voice at its clip
    /// end; omitted when zero (active voices and legacy wires).
    #[serde(
        default,
        skip_serializing_if = "is_zero_tail_frames",
        alias = "itd_tail_frames"
    )]
    tail_frames: u32,
    /// Portion of `tail_frames` during which the authored filter chain still
    /// drains an echo/chorus tail; omitted when zero (active voices, legacy
    /// wires and ITD-only drains).
    #[serde(default, skip_serializing_if = "is_zero_tail_frames")]
    filter_tail_frames: u32,
    /// Head-shadow strength bits in `[0, 1]`; legacy wires missing it restore
    /// `0.0` (exact bypass).
    #[serde(default = "default_head_shadow_bits", alias = "head_shadow_strength")]
    head_shadow: u32,
    /// Far-ear side for active head shadow (`1` left, `2` right); absent for
    /// bypass, pending strength without ITD, and legacy wires.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "head_shadow_far_ear"
    )]
    head_shadow_side: Option<u8>,
    /// Far-ear one-pole filter memory (`f64` bits); absent when no filter is
    /// active and on legacy wires.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "head_shadow_memory"
    )]
    head_shadow_state: Option<u64>,
    /// Pinna low-pass cutoff bits; absent for the level-front/center/legacy
    /// bypass and on legacy wires.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pinna_cutoff_hz: Option<u32>,
    /// Per-ear pinna one-pole memory (`f64` bits); present iff
    /// `pinna_cutoff_hz` is present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pinna_state: Option<[u64; 2]>,
    /// Front/back spectral-nitze notch depth bits in `(0, 1]`; absent for
    /// bypass/legacy cutoff-only wires.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pinna_notch_depth: Option<u32>,
    /// Per-ear notch biquad state `[z1, z2]` (left then right) as `f64` bits;
    /// present iff notch depth is nonzero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pinna_notch_state: Option<[u64; 4]>,
    /// Signed elevation ITD offset bits (`±0.00012 s`); absent on legacy
    /// cutoff-only wires and when the extended cue is bypassed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pinna_elevation_itd: Option<u32>,
    /// Signed elevation ILD magnitude bits (`±1.5 dB`); absent on legacy
    /// cutoff-only wires and when the lateral component is level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pinna_elevation_ild: Option<u32>,
    bus: usize,
    gain: GainWire,
    channels: [GainWire; 2],
    looping: bool,
    paused: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lowpass: Option<LowPassWire>,
    /// Optional authored filter chain (Unity-style source filters): settings
    /// and bounded delay-line/biquad state. Absent on legacy wires and for
    /// voices without authored filters (exact bypass).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    filters: Option<FiltersWire>,
    /// Optional per-ear FIR HRTF taps (`f32` bits) and canonical base64 mono
    /// input history; all three are absent on legacy wires and when HRTF is
    /// bypassed (the exact analytic cue path).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hrtf_left_taps: Option<Vec<u32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hrtf_right_taps: Option<Vec<u32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hrtf_state: Option<String>,
    /// Optional playable sub-range frame bounds `[start, end)` at the mixer
    /// rate; both absent on legacy/unrestricted voices. Restored bounds are
    /// validated against the resolved clip frame count by the mixer checkpoint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    range_start_frame: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    range_end_frame: Option<usize>,
}
impl From<VoiceCheckpoint> for VoiceWire {
    fn from(v: VoiceCheckpoint) -> Self {
        Self {
            serial: v.serial,
            clip: v.clip,
            cursor: v.cursor,
            fraction: v.fraction,
            speed: v.speed,
            reverb_send: v.reverb_send,
            itd: v.itd,
            itd_delay: v.itd_delay,
            tail_frames: v.tail_frames,
            filter_tail_frames: v.filter_tail_frames,
            head_shadow: v.head_shadow,
            head_shadow_side: v.head_shadow_side,
            head_shadow_state: v.head_shadow_state,
            pinna_cutoff_hz: v.pinna_cutoff_hz,
            pinna_state: v.pinna_state,
            pinna_notch_depth: v.pinna_notch_depth,
            pinna_notch_state: v.pinna_notch_state,
            pinna_elevation_itd: None,
            pinna_elevation_ild: None,
            bus: v.bus,
            gain: v.gain.into(),
            channels: v.channels.map(Into::into),
            looping: v.looping,
            paused: v.paused,
            lowpass: v.lowpass.map(Into::into),
            filters: v.filters.map(Into::into),
            hrtf_left_taps: v.hrtf_left_taps,
            hrtf_right_taps: v.hrtf_right_taps,
            hrtf_state: v.hrtf_state,
            range_start_frame: v.range_start_frame,
            range_end_frame: v.range_end_frame,
        }
    }
}
impl From<VoiceWire> for VoiceCheckpoint {
    fn from(v: VoiceWire) -> Self {
        Self {
            serial: v.serial,
            clip: v.clip,
            cursor: v.cursor,
            fraction: v.fraction,
            speed: v.speed,
            reverb_send: v.reverb_send,
            itd: v.itd,
            itd_delay: v.itd_delay,
            tail_frames: v.tail_frames,
            filter_tail_frames: v.filter_tail_frames,
            head_shadow: v.head_shadow,
            head_shadow_side: v.head_shadow_side,
            head_shadow_state: v.head_shadow_state,
            pinna_cutoff_hz: v.pinna_cutoff_hz,
            pinna_state: v.pinna_state,
            pinna_notch_depth: v.pinna_notch_depth,
            pinna_notch_state: v.pinna_notch_state,
            bus: v.bus,
            gain: v.gain.into(),
            channels: v.channels.map(Into::into),
            looping: v.looping,
            paused: v.paused,
            lowpass: v.lowpass.map(Into::into),
            filters: v.filters.map(Into::into),
            hrtf_left_taps: v.hrtf_left_taps,
            hrtf_right_taps: v.hrtf_right_taps,
            hrtf_state: v.hrtf_state,
            range_start_frame: v.range_start_frame,
            range_end_frame: v.range_end_frame,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReverbWire {
    rt60_seconds: u32,
    wet: u32,
    /// HF damping bits; legacy wires omit this and restore as `0.0` (undamped).
    #[serde(default)]
    damping: u32,
    /// Wet pre-delay bits; legacy wires omit this and restore `0.0`.
    #[serde(default)]
    pre_delay: u32,
    state: String,
}
impl From<ReverbCheckpoint> for ReverbWire {
    fn from(reverb: ReverbCheckpoint) -> Self {
        Self {
            rt60_seconds: reverb.rt60_seconds,
            wet: reverb.wet,
            damping: reverb.damping,
            pre_delay: reverb.pre_delay,
            state: reverb.state,
        }
    }
}
impl From<ReverbWire> for ReverbCheckpoint {
    fn from(reverb: ReverbWire) -> Self {
        Self {
            rt60_seconds: reverb.rt60_seconds,
            wet: reverb.wet,
            damping: reverb.damping,
            pre_delay: reverb.pre_delay,
            state: reverb.state,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MixerWire {
    version: u32,
    serial: u64,
    rate: u32,
    voices: Vec<Option<VoiceWire>>,
    buses: Vec<GainWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reverb: Option<ReverbWire>,
}
impl From<MixerCheckpoint> for MixerWire {
    fn from(m: MixerCheckpoint) -> Self {
        Self {
            version: m.version,
            serial: m.serial,
            rate: m.rate,
            voices: m.voices.into_iter().map(|v| v.map(Into::into)).collect(),
            buses: m.buses.into_iter().map(Into::into).collect(),
            reverb: m.reverb.map(Into::into),
        }
    }
}
impl From<MixerWire> for MixerCheckpoint {
    fn from(m: MixerWire) -> Self {
        Self {
            version: m.version,
            serial: m.serial,
            rate: m.rate,
            voices: m.voices.into_iter().map(|v| v.map(Into::into)).collect(),
            buses: m.buses.into_iter().map(Into::into).collect(),
            reverb: m.reverb.map(Into::into),
        }
    }
}
impl SceneAudioRuntime {
    /// # Errors
    /// Rejects unidentified/duplicate owners, clip revision keys and byte overflow.
    #[expect(
        clippy::too_many_lines,
        reason = "one pass serializes listener/source motion, position, head-shadow and pinna state with the mixer wire"
    )]
    pub fn checkpoint(
        &self,
        identify: impl Fn(NodeId) -> Option<ObjectId>,
        mut identify_clip: impl FnMut(&Clip) -> Option<String>,
        max_bytes: usize,
    ) -> Result<SceneAudioCheckpoint, GameplayError> {
        // Provider clips are identified by an owner-qualified synthetic key so
        // capture never depends on a host asset map; restore derives the same
        // PCM from the saved descriptor.
        let mut provider_clips: Vec<(Clip, String)> = Vec::new();
        for (owner, source) in &self.sources {
            let Some(provider) = &source.sample_provider else {
                continue;
            };
            let object = identify(*owner).ok_or("unidentified scene audio owner")?;
            if let Some(clip) = &source.clip {
                provider_clips.push((
                    clip.clone(),
                    crate::audio_scene::sample_provider::checkpoint_clip_key(&object.0, provider),
                ));
            }
        }
        let mut mixer = self.mixer.checkpoint(|clip| {
            provider_clips
                .iter()
                .find(|(own, _)| own.shares_pcm(clip))
                .map(|(_, key)| key.clone())
                .or_else(|| identify_clip(clip))
        })?;
        let mut base_pitches = HashMap::new();
        for source in self.sources.values() {
            if let Some(voice) = source.voice
                && let Ok(serial) = self.mixer.voice_reference_key(voice)
            {
                base_pitches.insert(serial, source.base_pitch);
            }
        }
        for voice in mixer.voices.iter_mut().flatten() {
            if let Some(base_pitch) = base_pitches.get(&voice.serial) {
                voice.speed = base_pitch.to_bits();
            }
        }
        let mut mixer: MixerWire = mixer.into();
        for source in self.sources.values() {
            let Some(voice) = source.voice else {
                continue;
            };
            let Ok(serial) = self.mixer.voice_reference_key(voice) else {
                continue;
            };
            if !source.pinna_extended {
                continue;
            }
            let Some(cue) = source.pinna else {
                continue;
            };
            if let Some(wire) = mixer
                .voices
                .iter_mut()
                .flatten()
                .find(|wire| wire.serial == serial)
            {
                wire.pinna_elevation_itd = Some(cue.elevation_itd_seconds.to_bits());
                wire.pinna_elevation_ild = Some(cue.elevation_ild_db.to_bits());
            }
        }
        let listener_motion = match self.listener {
            Some(listener) => {
                if !valid_motion_position(listener.position)
                    || !valid_listener_right(listener.right)
                    || !valid_motion_velocity(self.listener_velocity)
                    || !listener.volume.is_finite()
                    || !(0.0..=1.0).contains(&listener.volume)
                {
                    return Err("invalid audio listener motion baseline".into());
                }
                let Some(forward) = normalize_listener_axis(listener.forward) else {
                    return Err("invalid audio listener motion baseline".into());
                };
                let Some(up) = normalize_listener_axis(listener.up) else {
                    return Err("invalid audio listener motion baseline".into());
                };
                Some(ListenerMotion {
                    position: listener.position,
                    right: listener.right,
                    forward: Some(forward),
                    up: Some(up),
                    velocity: self.listener_velocity,
                    volume: (listener.volume != 1.0).then(|| listener.volume.to_bits()),
                    pause: listener.pause.then_some(true),
                    velocity_update_mode: (listener.velocity_update_mode
                        != AudioVelocityUpdateMode::Auto)
                        .then_some(listener.velocity_update_mode),
                })
            }
            None => {
                if self.listener_velocity != [0.0; 3] {
                    return Err("invalid audio listener motion baseline".into());
                }
                None
            }
        };
        let mut sources = Vec::new();
        let mut ids = HashSet::new();
        let mut saw_source_baseline = false;
        let mut saw_missing_source_baseline = false;
        // Admission orders are only needed for future equal-priority ties. Omit
        // them (and every other new field) for legacy no-steal checkpoints so
        // their JSON stays byte-identical.
        let persist_admission =
            self.voice_evictions > 0 || self.sources.values().any(|source| source.deferred);
        for (owner, source) in &self.sources {
            let node = *owner;
            let owner = identify(node).ok_or("unidentified scene audio owner")?;
            if owner.0.is_empty() || !ids.insert(owner.clone()) {
                return Err("duplicate scene audio owner".into());
            }
            let previous_position = self.positions.get(&node).copied();
            let (previous_position, velocity, doppler_pitch) =
                if let Some(position) = previous_position {
                    saw_source_baseline = true;
                    if !valid_motion_position(position)
                        || !valid_motion_velocity(source.velocity)
                        || !valid_doppler_pitch(source.doppler_pitch)
                    {
                        return Err("invalid audio source motion baseline".into());
                    }
                    (
                        Some(position),
                        Some(source.velocity),
                        source.doppler_pitch.to_bits(),
                    )
                } else {
                    saw_missing_source_baseline = true;
                    if listener_motion.is_some() {
                        return Err("invalid audio source motion baseline".into());
                    }
                    if source.doppler_pitch != 1.0 || source.velocity != [0.0; 3] {
                        return Err("invalid audio source motion baseline".into());
                    }
                    (None, None, default_doppler_pitch_bits())
                };
            let live_voice = source
                .voice
                .is_some_and(|voice| self.mixer.voice_time(voice).is_some());
            sources.push(Source {
                owner,
                descriptor: source.descriptor.clone(),
                voice: source
                    .voice
                    .map(|v| self.mixer.voice_reference_key(v))
                    .transpose()?,
                revision: source.revision,
                previous_position,
                velocity,
                doppler_pitch,
                mixer_gain: source
                    .descriptor
                    .mixer_group
                    .is_some()
                    .then(|| source.mixer_gain.to_bits()),
                mixer_bus: source.descriptor.mixer_group.is_some().then(|| {
                    source
                        .voice
                        .and_then(|voice| self.mixer.voice_bus(voice))
                        .unwrap_or(usize::from(source.output_bus))
                }),
                admission_order: persist_admission.then_some(source.admission_order),
                deferred: source.deferred,
                playback: playback_wire(
                    source.playback,
                    source.started,
                    source.descriptor.play_on_awake,
                    live_voice,
                    source.voice.is_some(),
                    source.deferred,
                ),
                container: source.variants.as_ref().map(VariantState::to_wire),
                sample_provider: source.sample_provider,
                pending_seek_frame: source.pending_seek,
            });
        }
        if saw_source_baseline && saw_missing_source_baseline {
            return Err("inconsistent audio motion baseline".into());
        }
        sources.sort_by(|a, b| a.owner.0.cmp(&b.owner.0));
        let mut authored_buses: Vec<_> = self.authored_buses.iter().copied().collect();
        authored_buses.sort_unstable();
        let saved = SceneAudioCheckpoint {
            version: 1,
            mixer,
            sources,
            authored_buses,
            listener_motion,
            mixer_snapshot: self.active_mixer_snapshot.clone(),
            voice_evictions: self.voice_evictions,
            mixer_runtime: mixer_runtime_wire(self),
        };
        saved.to_json(max_bytes)?;
        Ok(saved)
    }
}
impl SceneAudioCheckpoint {
    /// # Errors
    /// Rejects byte overflow.
    pub fn to_json(&self, max_bytes: usize) -> Result<String, GameplayError> {
        let json = serde_json::to_string(self)?;
        if json.len() > max_bytes {
            return Err("scene audio checkpoint byte budget".into());
        }
        Ok(json)
    }
    /// # Errors
    /// Rejects byte overflow and invalid encoding; prepare checks semantics.
    pub fn from_json(json: &str, max_bytes: usize) -> Result<Self, GameplayError> {
        if json.len() > max_bytes {
            return Err("scene audio checkpoint byte budget".into());
        }
        Ok(serde_json::from_str(json)?)
    }
    /// Resolves exact PCM revisions and scene identities into an independent owner.
    /// Accepted descriptors may precede a pending scene edit; next synchronize reconciles it.
    /// # Errors
    /// Rejects missing resources/owners, invalid state and caller limits.
    #[expect(
        clippy::too_many_lines,
        reason = "atomic restore of mixer, owners, motion baseline, limits and pitch"
    )]
    pub fn prepare(
        &self,
        scene: &SceneGraph,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
        mut resolve_clip: impl FnMut(&str) -> Option<Clip>,
        limits: SceneAudioCheckpointLimits,
    ) -> Result<SceneAudioRuntime, GameplayError> {
        self.to_json(limits.max_bytes)?;
        if self.version != 1
            || self
                .sources
                .iter()
                .filter(|source| source.voice.is_some())
                .count()
                > limits.max_sources
            || self.mixer.rate != limits.sample_rate
        {
            return Err("scene audio checkpoint capacity or version".into());
        }
        if self
            .mixer_snapshot
            .as_deref()
            .is_some_and(|name| !valid_mixer_name(name))
        {
            return Err("invalid audio mixer snapshot selection".into());
        }
        let wire: MixerCheckpoint = self.mixer.clone().into();
        // Re-synthesize deterministic provider clips before the mixer wire
        // resolves the synthetic voice clip keys.
        let mut provider_clips: HashMap<String, Clip> = HashMap::new();
        for saved in &self.sources {
            let Some(provider) = &saved.sample_provider else {
                continue;
            };
            if !provider.valid_for_clip()
                || saved.container.is_some()
                || saved.revision != provider.content_revision()
            {
                return Err("invalid audio sample provider checkpoint".into());
            }
            let clip = provider
                .synthesize_at_rate(wire.rate)
                .map_err(|_| "invalid audio sample provider checkpoint")?;
            provider_clips.insert(
                crate::audio_scene::sample_provider::checkpoint_clip_key(&saved.owner.0, provider),
                clip,
            );
        }
        let mut resolve_clip = |key: &str| {
            provider_clips
                .get(key)
                .cloned()
                .or_else(|| resolve_clip(key))
        };
        // Borrow (not move) the clip resolver so restored random-container
        // sources can also resolve every variant clip below.
        let mut mixer = wire.prepare(&mut resolve_clip, limits.max_sources, limits.max_buses)?;
        let restored_mixer = restore_mixer_runtime(
            self.mixer_runtime.as_ref(),
            self.mixer_snapshot.as_deref(),
            wire.buses.len(),
        )?;
        if let Some(model) = &restored_mixer {
            validate_restored_mixer_sources(model, &self.sources)?;
        }
        let listener_baseline = match &self.listener_motion {
            Some(motion) => {
                if !valid_motion_position(motion.position)
                    || !valid_listener_right(motion.right)
                    || !valid_motion_velocity(motion.velocity)
                {
                    return Err("invalid audio listener motion baseline".into());
                }
                let (forward, up) = match (motion.forward, motion.up) {
                    (Some(forward), Some(up))
                        if valid_listener_axis(forward) && valid_listener_axis(up) =>
                    {
                        (forward, up)
                    }
                    (None, None) => fallback_listener_basis(motion.right),
                    _ => return Err("invalid audio listener motion baseline".into()),
                };
                let volume = motion.volume.map_or(1.0, f32::from_bits);
                if !volume.is_finite() || !(0.0..=1.0).contains(&volume) {
                    return Err("invalid audio listener motion baseline".into());
                }
                let listener = AudioListenerSnapshot {
                    position: motion.position,
                    right: motion.right,
                    forward,
                    up,
                    // Atmosphere is scene-owned and not serialized; a restored
                    // motion baseline uses the legacy defaults until the next sync.
                    temperature_c: voxy_audio::AIR_ABSORPTION_REFERENCE_TEMP_C,
                    humidity_percent: voxy_audio::AIR_ABSORPTION_REFERENCE_RH_PCT,
                    pressure_kpa: voxy_audio::AIR_ABSORPTION_REFERENCE_PRESSURE_KPA,
                    volume,
                    pause: motion.pause.unwrap_or(false),
                    velocity_update_mode: motion
                        .velocity_update_mode
                        .unwrap_or(AudioVelocityUpdateMode::Auto),
                };
                if !listener.valid() {
                    return Err("invalid audio listener motion baseline".into());
                }
                Some((listener, motion.velocity))
            }
            None => None,
        };
        let mut authored_buses = HashSet::new();
        for bus in &self.authored_buses {
            if *bus >= wire.buses.len() || !authored_buses.insert(*bus) {
                return Err("invalid authored audio bus".into());
            }
        }
        let mut sources = HashMap::new();
        let mut positions = HashMap::new();
        let mut ids = HashSet::new();
        let mut references = HashSet::new();
        let mut saw_source_baseline = false;
        let mut saw_missing_source_baseline = false;
        let mut missing_admission = Vec::new();
        for saved in &self.sources {
            if saved.owner.0.is_empty()
                || !ids.insert(saved.owner.clone())
                || !saved
                    .descriptor
                    .valid_with_sample_provider(saved.sample_provider.is_some())
                || usize::from(saved.descriptor.bus) >= wire.buses.len()
                || saved.admission_order == Some(0)
                || (saved.deferred && saved.voice.is_some())
            {
                return Err("invalid scene audio source checkpoint".into());
            }
            let grouped = saved.descriptor.mixer_group.is_some();
            let mixer_gain = match (grouped, saved.mixer_gain) {
                (true, Some(bits)) => {
                    let gain = f32::from_bits(bits);
                    if !gain.is_finite() || !(0.0..=1.0).contains(&gain) {
                        return Err("invalid scene audio source checkpoint".into());
                    }
                    gain
                }
                (false, None) => 1.0,
                _ => return Err("invalid scene audio source checkpoint".into()),
            };
            let mixer_bus = match (grouped, saved.mixer_bus) {
                (true, Some(bus)) if bus < wire.buses.len() => bus,
                (false, None) => usize::from(saved.descriptor.bus),
                _ => return Err("invalid scene audio source checkpoint".into()),
            };
            let owner = resolve(&saved.owner).ok_or("missing scene audio owner")?;
            scene.local(owner)?;
            if sources.contains_key(&owner) {
                return Err("aliased scene audio owner".into());
            }
            // Restored random-container state resolves every variant clip (the
            // mixer wire only restores the clip of the current voice).
            let restored_container = match &saved.container {
                Some(container) => {
                    let mut clips = Vec::with_capacity(container.assets.len());
                    for asset in &container.assets {
                        let clip = resolve_clip(asset)
                            .ok_or("missing audio random container checkpoint clip")?;
                        clips.push(clip);
                    }
                    Some(variants::VariantState::from_wire(
                        container, clips, wire.rate,
                    )?)
                }
                None => None,
            };
            // Resolve legacy clips for restored sources when the host can
            // provide them so a stopped/completed source can call `play_source`
            // without another snapshot resolver. Legacy checkpoint restores of
            // voice-less sources remain accepted when the caller did not retain
            // every clip; such a source can play after the next sync supplies it.
            let legacy_clip = if let Some(provider) = &saved.sample_provider {
                let key = crate::audio_scene::sample_provider::checkpoint_clip_key(
                    &saved.owner.0,
                    provider,
                );
                let clip = provider_clips.get(&key).cloned();
                if clip
                    .as_ref()
                    .is_some_and(|clip| clip.sample_rate() != wire.rate)
                {
                    return Err("scene audio clip sample rate mismatch".into());
                }
                clip
            } else if saved.container.is_none() {
                match resolve_clip(&saved.descriptor.asset) {
                    Some(clip) => {
                        if clip.sample_rate() != wire.rate {
                            return Err("scene audio clip sample rate mismatch".into());
                        }
                        Some(clip)
                    }
                    None => None,
                }
            } else {
                None
            };
            let playback_clip = match &restored_container {
                Some(state) => Some(state.clips[state.selected].clone()),
                None => legacy_clip,
            };
            let playback_clip_frames = playback_clip
                .as_ref()
                .map_or(0, voxy_audio::Clip::frame_count);
            // A pending seek exists only while the source has no live voice.
            // Validate it against the clip that the next start would use: the
            // container's currently selected variant or the authored asset.
            let pending = match saved.pending_seek_frame {
                Some(frame) => {
                    if saved.voice.is_some() {
                        return Err("audio pending seek with live voice".into());
                    }
                    if playback_clip.is_none() || frame >= playback_clip_frames as u64 {
                        return Err("invalid audio pending seek".into());
                    }
                    Some((frame, playback_clip_frames))
                }
                None => None,
            };
            let raw_voice = saved.voice.and_then(|serial| {
                self.mixer
                    .voices
                    .iter()
                    .flatten()
                    .find(|voice| voice.serial == serial)
            });
            let voice = if let Some(serial) = saved.voice {
                if !references.insert(serial) {
                    return Err("aliased scene audio voice".into());
                }
                if let Some(v) = raw_voice
                    && (v.bus != mixer_bus
                        || v.looping != saved.descriptor.looping
                        || f32::from_bits(v.reverb_send)
                            != saved.descriptor.effective_reverb_send())
                {
                    return Err("incompatible scene audio voice".into());
                }
                if let Some(v) = raw_voice
                    && !valid_source_itd(
                        &saved.descriptor,
                        saved.previous_position,
                        listener_baseline.map(|(listener, _)| listener),
                        f32::from_bits(v.itd),
                        v.pinna_elevation_itd.map(f32::from_bits),
                    )
                {
                    return Err("inconsistent audio interaural delay".into());
                }
                if let Some(v) = raw_voice
                    && !valid_source_head_shadow(
                        &saved.descriptor,
                        saved.previous_position,
                        listener_baseline.map(|(listener, _)| listener),
                        f32::from_bits(v.itd),
                        f32::from_bits(v.head_shadow),
                    )
                {
                    return Err("inconsistent audio head shadow".into());
                }
                if let Some(v) = raw_voice
                    && !valid_source_pinna(
                        &saved.descriptor,
                        saved.previous_position,
                        listener_baseline.map(|(listener, _)| listener),
                        v,
                    )
                {
                    return Err("inconsistent audio pinna cue".into());
                }
                if let Some(v) = raw_voice
                    && !valid_source_hrtf(&saved.descriptor, v)
                {
                    return Err("inconsistent audio HRTF profile state".into());
                }
                Some(mixer.restore_voice_reference(serial)?)
            } else {
                None
            };
            // Playback intent: legacy wires derive it from the live/tombstone
            // voice, deferred flag and `play_on_awake`; an optional wire carries
            // the one non-derivable case (a `play_on_awake: false` source
            // stopped/consumed after an explicit Play).
            let live_voice = raw_voice.is_some();
            let (inferred_playing, inferred_started) = legacy_playback(
                saved.descriptor.play_on_awake,
                live_voice,
                saved.voice.is_some(),
                saved.deferred,
            );
            let (playing, started) = match saved.playback {
                Some(wire) => {
                    if wire.playing != inferred_playing
                        || (!wire.started
                            && (wire.playing
                                || saved.descriptor.play_on_awake
                                || saved.voice.is_some()
                                || saved.deferred))
                    {
                        return Err("invalid audio source playback state".into());
                    }
                    (wire.playing, wire.started)
                }
                None => (inferred_playing, inferred_started),
            };
            let base_pitch = saved.voice.map_or(1.0, |serial| {
                wire.voices
                    .iter()
                    .flatten()
                    .find(|voice| voice.serial == serial)
                    .map_or(1.0, |voice| f32::from_bits(voice.speed))
            });
            let (source_velocity, doppler_pitch, previous_position) = match saved.previous_position
            {
                Some(position) => {
                    saw_source_baseline = true;
                    if !valid_motion_position(position) {
                        return Err("invalid audio source motion baseline".into());
                    }
                    let Some(velocity) = saved.velocity else {
                        return Err("audio motion baseline missing source velocity".into());
                    };
                    let doppler_pitch = f32::from_bits(saved.doppler_pitch);
                    if !valid_motion_velocity(velocity) || !valid_doppler_pitch(doppler_pitch) {
                        return Err("invalid audio source motion baseline".into());
                    }
                    let spatial_weight = saved.descriptor.spatial_weight();
                    let expected_range = if saved.descriptor.spatial {
                        listener_baseline.map_or(
                            (1.0_f32, 1.0_f32),
                            |(listener, listener_velocity)| {
                                let at = |temperature_c| {
                                    let raw = crate::compute_doppler_pitch_shift(
                                        position,
                                        velocity,
                                        listener.position,
                                        listener_velocity,
                                        crate::atmospheric_speed_of_sound_m_s(temperature_c),
                                    );
                                    super::scale_doppler_pitch(
                                        raw,
                                        saved.descriptor.doppler_level,
                                        spatial_weight,
                                    )
                                };
                                let low = at(voxy_audio::ATMOSPHERE_MIN_TEMPERATURE_C);
                                let high = at(voxy_audio::ATMOSPHERE_MAX_TEMPERATURE_C);
                                (low.min(high), low.max(high))
                            },
                        )
                    } else {
                        (1.0_f32, 1.0_f32)
                    };
                    // Atmosphere is scene-owned and absent from the wire; accept
                    // any Doppler consistent with the authored atmosphere bounds.
                    if doppler_pitch < expected_range.0 - 1e-6
                        || doppler_pitch > expected_range.1 + 1e-6
                    {
                        return Err("inconsistent audio Doppler motion baseline".into());
                    }
                    (velocity, doppler_pitch, Some(position))
                }
                None => {
                    saw_missing_source_baseline = true;
                    if saved.velocity.is_some()
                        || saved.doppler_pitch != default_doppler_pitch_bits()
                        || listener_baseline.is_some()
                    {
                        return Err("invalid audio source motion baseline".into());
                    }
                    ([0.0; 3], 1.0, None)
                }
            };
            if let Some(position) = previous_position {
                positions.insert(owner, position);
            }
            if let Some(voice) = voice {
                let effective = super::effective_pitch(base_pitch, doppler_pitch);
                if let Some(current) = mixer.speed(voice)
                    && current != effective
                {
                    mixer.set_speed(voice, effective)?;
                }
            }
            let (restored_pinna, restored_pinna_extended) = raw_voice.map_or((None, false), |v| {
                let cutoff = v.pinna_cutoff_hz.map(f32::from_bits);
                let extended = extended_pinna_wire(v);
                let cue = cutoff.map(|cutoff_hz| PinnaCue {
                    cutoff_hz,
                    notch_depth: if extended {
                        v.pinna_notch_depth.map_or(0.0, f32::from_bits)
                    } else {
                        0.0
                    },
                    elevation_itd_seconds: if extended {
                        v.pinna_elevation_itd.map_or(0.0, f32::from_bits)
                    } else {
                        0.0
                    },
                    elevation_ild_db: if extended {
                        v.pinna_elevation_ild.map_or(0.0, f32::from_bits)
                    } else {
                        0.0
                    },
                });
                (cue, extended && cutoff.is_some())
            });
            let restored_range =
                raw_voice.and_then(|v| match (v.range_start_frame, v.range_end_frame) {
                    (Some(start), Some(end)) => Some(VoiceRange {
                        start_seconds: start as f32 / wire.rate as f32,
                        end_seconds: end as f32 / wire.rate as f32,
                    }),
                    _ => None,
                });
            let clip_frames = voice
                .and_then(|voice| mixer.voice_clip_frames(voice))
                .unwrap_or(playback_clip_frames);
            let restored_filters = voice
                .and_then(|voice| mixer.voice_filters(voice))
                .unwrap_or_default();
            let voice_gain_target = raw_voice.map_or(
                if saved.descriptor.mute {
                    0.0
                } else {
                    saved.descriptor.gain * mixer_gain
                },
                |v| f64::from_bits(v.gain.target) as f32,
            );
            let admission_order = saved.admission_order.unwrap_or(0);
            if saved.admission_order.is_none() {
                missing_admission.push((owner, saved.voice));
            }
            // Restored voices keep the saved effective HRTF taps and history;
            // the raw profile selection and direction index return on the next
            // successful synchronize.
            let restored_hrtf = voice.and_then(|voice| mixer.voice_hrtf(voice));
            sources.insert(
                owner,
                SourceVoice {
                    descriptor: saved.descriptor.clone(),
                    voice,
                    deferred: saved.deferred,
                    admission_order,
                    revision: saved.revision,
                    paused_override: false,
                    playback: if playing {
                        PlaybackState::Playing
                    } else {
                        PlaybackState::Stopped
                    },
                    started,
                    active: true,
                    clip: playback_clip,
                    filters: restored_filters,
                    occlusion_gain: 1.0,
                    forward: None,
                    cone: None,
                    cone_gain: 1.0,
                    pinna: restored_pinna,
                    pinna_extended: restored_pinna_extended,
                    hrtf: restored_hrtf,
                    hrtf_raw: None,
                    hrtf_direction: None,
                    base_pitch,
                    doppler_pitch,
                    velocity: source_velocity,
                    range: restored_range,
                    clip_frames,
                    pending_seek: pending.map(|(frame, _)| frame),
                    mixer_gain,
                    output_bus: u16::try_from(mixer_bus).unwrap_or(u16::MAX),
                    voice_gain_target,
                    variants: restored_container,
                    sample_provider: saved.sample_provider,
                },
            );
        }
        // Legacy no-steal wires carry no admission order. Derive a
        // deterministic one (oldest live voice serial first, then owner order
        // for voice-less sources); partial wires append missing orders after
        // the largest explicit value.
        let mut next_admission_order = sources
            .values()
            .map(|source| source.admission_order)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        if !missing_admission.is_empty() {
            missing_admission.sort_by(|a, b| {
                a.1.is_none()
                    .cmp(&b.1.is_none())
                    .then_with(|| a.1.cmp(&b.1))
                    .then_with(|| a.0.cmp(&b.0))
            });
            for (owner, _) in missing_admission {
                if let Some(entry) = sources.get_mut(&owner) {
                    entry.admission_order = next_admission_order;
                    next_admission_order = next_admission_order.saturating_add(1);
                }
            }
        }
        if saw_source_baseline && saw_missing_source_baseline {
            return Err("inconsistent audio motion baseline".into());
        }
        if wire
            .voices
            .iter()
            .flatten()
            .any(|v| !references.contains(&v.serial))
        {
            return Err("orphaned scene audio voice".into());
        }
        Ok(SceneAudioRuntime {
            mixer,
            sources,
            rate: wire.rate,
            capacity: wire.voices.len(),
            buses: wire.buses.len(),
            authored_buses,
            listener: listener_baseline.map(|(listener, _)| listener),
            positions,
            listener_velocity: listener_baseline.map_or([0.0; 3], |(_, velocity)| velocity),
            active_mixer_snapshot: self.mixer_snapshot.clone(),
            mixer_runtime: restored_mixer.unwrap_or_default(),
            mixer_initialized: true,
            next_admission_order,
            voice_evictions: self.voice_evictions,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AudioListener, AudioReverb, AudioReverbPreset};
    use glam::Vec3;
    use voxy_audio::OCCLUSION_MUFFLE_REFERENCE_CUTOFF_HZ;
    use voxy_scene::Transform;
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn json_audio_owner_continues_and_does_not_restart_completed_one_shot() {
        let mut source_scene = SceneGraph::new(2);
        let looping = source_scene.spawn(None, Transform::default()).unwrap();
        let once = source_scene.spawn(None, Transform::default()).unwrap();
        let descriptor = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 0.8,
            looping: true,
            spatial: false,
            near: 1.,
            far: 5.,
            reverb_send: 1.0,
            ..Default::default()
        };
        source_scene
            .insert_component(looping, descriptor.clone())
            .unwrap();
        let mut one = descriptor.clone();
        one.looping = false;
        source_scene.insert_component(once, one.clone()).unwrap();
        let clip = Clip::new(48000, vec![[0.1, -0.2], [0.3, -0.4], [0.5, -0.6]]).unwrap();
        let mut original = SceneAudioRuntime::new(48000, 2, 1).unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&source_scene, 2).unwrap(),
                |_| Ok(7),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        original.render(&mut [[0.; 2]; 5]);
        // The source still retains its completed VoiceId before the next synchronization.
        let identify = |n| Some(ObjectId(if n == looping { "loop" } else { "once" }.into()));
        let saved = original
            .checkpoint(identify, |_| Some("pcm-v7".into()), 65536)
            .unwrap();
        let json = saved.to_json(65536).unwrap();
        let saved = SceneAudioCheckpoint::from_json(&json, 65536).unwrap();
        let mut scene = SceneGraph::new(3);
        let _padding = scene.spawn(None, Transform::default()).unwrap();
        let fresh_loop = scene.spawn(None, Transform::default()).unwrap();
        let fresh_once = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(fresh_loop, descriptor).unwrap();
        scene.insert_component(fresh_once, one).unwrap();
        let resolve = |id: &ObjectId| match id.0.as_str() {
            "loop" => Some(fresh_loop),
            "once" => Some(fresh_once),
            _ => None,
        };
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48000,
            max_sources: 2,
            max_buses: 1,
            max_bytes: 65536,
        };
        let bytes = clip.to_pcm_bytes().unwrap();
        let mut restored = saved
            .prepare(
                &scene,
                resolve,
                |_| Clip::from_pcm_bytes(&bytes, 3).ok(),
                limits,
            )
            .unwrap();
        let identify_fresh = |n| {
            Some(ObjectId(
                if n == fresh_loop { "loop" } else { "once" }.into(),
            ))
        };
        assert_eq!(
            restored
                .checkpoint(identify_fresh, |_| Some("pcm-v7".into()), 65536)
                .unwrap()
                .to_json(65536)
                .unwrap(),
            json
        );
        for frame in 0..120 {
            original
                .synchronize_published(
                    &crate::extract_scene_audio(&source_scene, 2).unwrap(),
                    |_| Ok(7),
                    |_| panic!("unchanged publication must not restart"),
                )
                .unwrap();
            restored
                .synchronize_published(
                    &crate::extract_scene_audio(&scene, 2).unwrap(),
                    |_| Ok(7),
                    |_| panic!("restored publication must not restart"),
                )
                .unwrap();
            let mut a = vec![[0.; 2]; [1, 7, 0, 11][frame % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
            assert_eq!(
                original
                    .checkpoint(identify, |_| Some("pcm-v7".into()), 65536)
                    .unwrap()
                    .to_json(65536)
                    .unwrap(),
                restored
                    .checkpoint(identify_fresh, |_| Some("pcm-v7".into()), 65536)
                    .unwrap()
                    .to_json(65536)
                    .unwrap()
            );
        }
        assert!(
            saved
                .prepare(&scene, |_| None, |_| Some(clip.clone()), limits)
                .is_err()
        );
        assert!(saved.prepare(&scene, resolve, |_| None, limits).is_err());
        assert!(
            saved
                .prepare(
                    &scene,
                    resolve,
                    |_| Some(clip.clone()),
                    SceneAudioCheckpointLimits {
                        sample_rate: 44100,
                        ..limits
                    }
                )
                .is_err()
        );
        assert!(SceneAudioCheckpoint::from_json(&json, 1).is_err());
        let mut bad = saved;
        bad.sources[0].voice = Some(u64::MAX);
        assert!(
            bad.prepare(&scene, resolve, |_| Some(clip.clone()), limits)
                .is_err()
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers spatial filter checkpoint wire, legacy absence and bit-exact continuation"
    )]
    fn spatial_audio_checkpoint_continues_bit_exactly_with_air_absorption() {
        let mut scene = SceneGraph::new(3);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, crate::AudioListener::default())
            .unwrap();
        let descriptor = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 0.8,
            looping: true,
            spatial: true,
            near: 1.0,
            far: 10.0,
            reverb_send: 1.0,
            ..Default::default()
        };
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 4.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(owner, descriptor.clone()).unwrap();
        // A wall between listener and source exercises geometry-derived occlusion;
        // it is not stored in the checkpoint wire and must be re-derived on sync.
        let wall = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 2.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                wall,
                crate::BoxCollider {
                    half_extents: [0.1, 1.0, 1.0],
                },
            )
            .unwrap();
        let clip = Clip::new(
            48_000,
            (0..480)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 1_500.0 / 48_000.0).sin() * 0.6;
                    [x, x]
                })
                .collect(),
        )
        .unwrap();
        let mut original = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&scene, 2).unwrap(),
                |_| Ok(7),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        let cutoff = original.source_lowpass(owner).unwrap();
        // The wall's occlusion muffle cutoff (2400 Hz) is below air absorption.
        assert_eq!(cutoff, OCCLUSION_MUFFLE_REFERENCE_CUTOFF_HZ);
        assert_eq!(original.source_occlusion(owner), Some(0.5));
        original.render(&mut [[0.; 2]; 53]);
        let identify = |node| (node == owner).then(|| ObjectId("source".into()));
        let saved = original
            .checkpoint(identify, |_| Some("pcm-v7".into()), 65536)
            .unwrap();
        let json = saved.to_json(65536).unwrap();
        assert!(json.contains("\"lowpass\""), "{json}");
        let saved = SceneAudioCheckpoint::from_json(&json, 65536).unwrap();
        let mut target = SceneGraph::new(3);
        let fresh_listener = target.spawn(None, Transform::default()).unwrap();
        target
            .insert_component(fresh_listener, crate::AudioListener::default())
            .unwrap();
        let fresh_owner = target
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 4.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        target.insert_component(fresh_owner, descriptor).unwrap();
        let fresh_wall = target
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 2.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        target
            .insert_component(
                fresh_wall,
                crate::BoxCollider {
                    half_extents: [0.1, 1.0, 1.0],
                },
            )
            .unwrap();
        let resolve = |id: &ObjectId| (id.0 == "source").then_some(fresh_owner);
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 2,
            max_buses: 1,
            max_bytes: 65536,
        };
        let mut restored = saved
            .prepare(&target, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        assert_eq!(restored.source_lowpass(fresh_owner), Some(cutoff));
        // Occlusion is geometry-derived and not in the wire; it starts at unity
        // and the first synchronize re-derives it (and the combined cutoff) from
        // the wall, while the saved muffle cutoff/history is already active.
        assert_eq!(restored.source_occlusion(fresh_owner), Some(1.0));
        for block in 0..120 {
            original
                .synchronize_published(
                    &crate::extract_scene_audio(&scene, 2).unwrap(),
                    |_| Ok(7),
                    |_| panic!("unchanged publication must not restart"),
                )
                .unwrap();
            restored
                .synchronize_published(
                    &crate::extract_scene_audio(&target, 2).unwrap(),
                    |_| Ok(7),
                    |_| panic!("restored publication must not restart"),
                )
                .unwrap();
            let mut a = vec![[0.; 2]; [1, 7, 0, 11][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
            assert_eq!(
                original
                    .checkpoint(identify, |_| Some("pcm-v7".into()), 65536)
                    .unwrap()
                    .to_json(65536)
                    .unwrap(),
                restored
                    .checkpoint(
                        |node| (node == fresh_owner).then(|| ObjectId("source".into())),
                        |_| Some("pcm-v7".into()),
                        65536,
                    )
                    .unwrap()
                    .to_json(65536)
                    .unwrap()
            );
        }
        assert_eq!(restored.source_occlusion(fresh_owner), Some(0.5));
        assert_eq!(original.source_occlusion(owner), Some(0.5));
        // Older wire data without the optional lowpass field still restores.
        let mut legacy: serde_json::Value = serde_json::from_str(&json).unwrap();
        for voice in legacy["mixer"]["voices"].as_array_mut().unwrap() {
            if let Some(voice) = voice.as_object_mut() {
                voice.remove("lowpass");
            }
        }
        let legacy_json = serde_json::to_string(&legacy).unwrap();
        let legacy = SceneAudioCheckpoint::from_json(&legacy_json, 65536).unwrap();
        let restored_legacy = legacy
            .prepare(&target, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        assert_eq!(restored_legacy.source_lowpass(fresh_owner), None);
        assert_eq!(restored_legacy.source_occlusion(fresh_owner), Some(1.0));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers reverb checkpoint wire, bit-exact continuation and legacy dry restore"
    )]
    fn scene_reverb_checkpoint_continues_tail_bit_exactly_and_legacy_restores_dry() {
        let descriptor = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 0.8,
            looping: true,
            spatial: false,
            near: 1.0,
            far: 10.0,
            reverb_send: 1.0,
            ..Default::default()
        };
        let reverb = crate::AudioReverb {
            preset: None,
            room_size: [6.0, 3.0, 5.0],
            absorption: 0.4,
            wet: 0.6,
            damping: 0.6,
            pre_delay: 0.0,
            falloff: 0.0,
        };
        let expected_reverb = reverb.settings().unwrap();
        let clip = Clip::new(
            48_000,
            (0..480)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 330.0 / 48_000.0).sin() * 0.6;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let build_scene = |with_reverb: bool| {
            let mut scene = SceneGraph::new(4);
            let listener = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(listener, crate::AudioListener::default())
                .unwrap();
            let owner = scene.spawn(None, Transform::default()).unwrap();
            scene.insert_component(owner, descriptor.clone()).unwrap();
            // A larger overlapping zone is active too; the smaller `reverb` zone
            // must win listener containment selection.
            let large = with_reverb.then(|| scene.spawn(None, Transform::default()).unwrap());
            if let Some(node) = large {
                scene
                    .insert_component(
                        node,
                        crate::AudioReverb {
                            preset: None,
                            room_size: [8.0, 3.0, 10.0],
                            absorption: 0.3,
                            wet: 0.25,
                            damping: 0.0,
                            pre_delay: 0.0,
                            falloff: 0.0,
                        },
                    )
                    .unwrap();
            }
            let reverb_node = with_reverb.then(|| scene.spawn(None, Transform::default()).unwrap());
            if let Some(node) = reverb_node {
                scene.insert_component(node, reverb).unwrap();
            }
            let zones: Vec<_> = large.into_iter().chain(reverb_node).collect();
            (scene, owner, zones)
        };
        let (scene, owner, _) = build_scene(true);
        let mut original = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&scene, 2).unwrap(),
                |_| Ok(7),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        assert_eq!(original.reverb(), Some(expected_reverb));
        original.render(&mut [[0.; 2]; 53]);
        let identify = |node| (node == owner).then(|| ObjectId("source".into()));
        let saved = original
            .checkpoint(identify, |_| Some("pcm-v7".into()), 65536)
            .unwrap();
        let json = saved.to_json(65536).unwrap();
        assert!(json.contains("\"reverb\""), "{}", json.len());
        let saved = SceneAudioCheckpoint::from_json(&json, 65536).unwrap();
        let (target, fresh_owner, fresh_reverbs) = build_scene(true);
        let resolve = |id: &ObjectId| (id.0 == "source").then_some(fresh_owner);
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 2,
            max_buses: 1,
            max_bytes: 65536,
        };
        let mut restored = saved
            .prepare(&target, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        assert_eq!(restored.reverb(), Some(expected_reverb));
        for block in 0..120 {
            original
                .synchronize_published(
                    &crate::extract_scene_audio(&scene, 2).unwrap(),
                    |_| Ok(7),
                    |_| panic!("unchanged publication must not restart"),
                )
                .unwrap();
            restored
                .synchronize_published(
                    &crate::extract_scene_audio(&target, 2).unwrap(),
                    |_| Ok(7),
                    |_| panic!("restored publication must not restart"),
                )
                .unwrap();
            let mut a = vec![[0.; 2]; [1, 7, 0, 11][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
            assert_eq!(
                original
                    .checkpoint(identify, |_| Some("pcm-v7".into()), 65536)
                    .unwrap()
                    .to_json(65536)
                    .unwrap(),
                restored
                    .checkpoint(
                        |node| (node == fresh_owner).then(|| ObjectId("source".into())),
                        |_| Some("pcm-v7".into()),
                        65536,
                    )
                    .unwrap()
                    .to_json(65536)
                    .unwrap()
            );
        }
        // Removing damping from a damped wire cannot silently discard filter memory.
        let mut damped_legacy: serde_json::Value = serde_json::from_str(&json).unwrap();
        damped_legacy["mixer"]["reverb"]
            .as_object_mut()
            .unwrap()
            .remove("damping");
        let damped_legacy =
            SceneAudioCheckpoint::from_json(&damped_legacy.to_string(), 65536).unwrap();
        assert!(
            damped_legacy
                .prepare(
                    &target,
                    |id| (id.0 == "source").then_some(fresh_owner),
                    |_| Some(clip.clone()),
                    limits,
                )
                .is_err()
        );
        // Older wires without pre_delay still restore the damping-extended state
        // with pre_delay=0.
        let mut legacy_predelay: serde_json::Value = serde_json::from_str(&json).unwrap();
        legacy_predelay["mixer"]["reverb"]
            .as_object_mut()
            .unwrap()
            .remove("pre_delay");
        let legacy_predelay =
            SceneAudioCheckpoint::from_json(&legacy_predelay.to_string(), 65536).unwrap();
        let restored_predelay = legacy_predelay
            .prepare(&target, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        assert_eq!(restored_predelay.reverb(), Some(expected_reverb));
        // Older wires without reverb restore dry and continue like a dry mixer.
        let mut legacy: serde_json::Value = serde_json::from_str(&json).unwrap();
        legacy["mixer"].as_object_mut().unwrap().remove("reverb");
        let legacy_json = serde_json::to_string(&legacy).unwrap();
        let legacy = SceneAudioCheckpoint::from_json(&legacy_json, 65536).unwrap();
        let mut dry_target = target;
        for zone in fresh_reverbs {
            dry_target.remove_subtree(zone).unwrap();
        }
        let dry_snapshot = crate::extract_scene_audio(&dry_target, 2).unwrap();
        assert_eq!(dry_snapshot.reverb, None);
        let mut control = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        control
            .synchronize_published(&dry_snapshot, |_| Ok(7), |_| Ok(clip.clone()))
            .unwrap();
        control.render(&mut [[0.; 2]; 53]);
        let mut restored_legacy = legacy
            .prepare(&dry_target, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        assert_eq!(restored_legacy.reverb(), None);
        for block in 0..60 {
            control
                .synchronize_published(
                    &dry_snapshot,
                    |_| Ok(7),
                    |_| panic!("dry control must not restart"),
                )
                .unwrap();
            restored_legacy
                .synchronize_published(
                    &dry_snapshot,
                    |_| Ok(7),
                    |_| panic!("legacy restore must not restart"),
                )
                .unwrap();
            let mut a = vec![[0.; 2]; [1, 7, 0, 11][block % 4]];
            let mut b = a.clone();
            control.render(&mut a);
            restored_legacy.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
        }
        assert_eq!(restored_legacy.reverb(), None);
    }

    #[test]
    fn reverb_preset_checkpoint_roundtrips_effective_settings_and_continues() {
        let source = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 0.8,
            looping: true,
            spatial: false,
            near: 1.0,
            far: 10.0,
            reverb_send: 1.0,
            ..Default::default()
        };
        let preset = crate::AudioReverb::from_preset(AudioReverbPreset::Cave);
        // Misleading raw fields: the preset row must win in snapshot and wire.
        let zone_descriptor = crate::AudioReverb {
            wet: 0.99,
            damping: 0.99,
            room_size: [1.0; 3],
            ..preset
        };
        let expected = preset.settings().unwrap();
        let clip = Clip::new(
            48_000,
            (0..480)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 330.0 / 48_000.0).sin() * 0.6;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let build = || -> (SceneGraph, NodeId) {
            let mut scene = SceneGraph::new(3);
            let listener = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(listener, AudioListener::default())
                .unwrap();
            let owner = scene.spawn(None, Transform::default()).unwrap();
            scene.insert_component(owner, source.clone()).unwrap();
            let zone = scene.spawn(None, Transform::default()).unwrap();
            scene.insert_component(zone, zone_descriptor).unwrap();
            (scene, owner)
        };
        let (scene, owner) = build();
        let snapshot = crate::extract_scene_audio(&scene, 2).unwrap();
        assert_eq!(snapshot.reverb, Some(expected));
        let mut original = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        original
            .synchronize(&snapshot, |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(original.reverb(), Some(expected));
        original.render(&mut [[0.0; 2]; 53]);
        let identify = |node| (node == owner).then(|| ObjectId("source".into()));
        let json = original
            .checkpoint(identify, |_| Some("pcm-v7".into()), 262_144)
            .unwrap()
            .to_json(262_144)
            .unwrap();
        let wire: serde_json::Value = serde_json::from_str(&json).unwrap();
        for (field, bits) in [
            ("rt60_seconds", expected.rt60_seconds.to_bits()),
            ("wet", expected.wet.to_bits()),
            ("damping", expected.damping.to_bits()),
            ("pre_delay", expected.pre_delay.to_bits()),
        ] {
            assert_eq!(
                wire["mixer"]["reverb"][field],
                serde_json::json!(bits),
                "{field}"
            );
        }
        let (target, fresh_owner) = build();
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 2,
            max_buses: 1,
            max_bytes: 262_144,
        };
        let resolve = |id: &ObjectId| (id.0 == "source").then_some(fresh_owner);
        let mut restored = SceneAudioCheckpoint::from_json(&json, 262_144)
            .unwrap()
            .prepare(&target, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        assert_eq!(restored.reverb(), Some(expected));
        for block in 0..8 {
            let mut a = vec![[0.0; 2]; [1, 7, 0, 11][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers legacy missing-damping wire restore, continuation and tamper rejection"
    )]
    fn legacy_scene_reverb_wire_without_damping_restores_undamped_and_continues() {
        let descriptor = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 0.8,
            looping: true,
            spatial: false,
            near: 1.0,
            far: 10.0,
            reverb_send: 1.0,
            ..Default::default()
        };
        let zone = crate::AudioReverb {
            preset: None,
            room_size: [6.0, 3.0, 5.0],
            absorption: 0.4,
            wet: 0.6,
            damping: 0.0,
            pre_delay: 0.0,
            falloff: 0.0,
        };
        let expected_reverb = zone.settings().unwrap();
        let clip = Clip::new(
            48_000,
            (0..480)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 330.0 / 48_000.0).sin() * 0.6;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let build = |with_zone: bool| {
            let mut scene = SceneGraph::new(3);
            let listener = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(listener, crate::AudioListener::default())
                .unwrap();
            let owner = scene.spawn(None, Transform::default()).unwrap();
            scene.insert_component(owner, descriptor.clone()).unwrap();
            if with_zone {
                let node = scene.spawn(None, Transform::default()).unwrap();
                scene.insert_component(node, zone).unwrap();
            }
            (scene, owner)
        };
        let (scene, owner) = build(true);
        let mut original = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&scene, 2).unwrap(),
                |_| Ok(7),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        assert_eq!(original.reverb(), Some(expected_reverb));
        original.render(&mut [[0.; 2]; 37]);
        let identify = |node| (node == owner).then(|| ObjectId("source".into()));
        let saved = original
            .checkpoint(identify, |_| Some("pcm-v7".into()), 65536)
            .unwrap();
        let json = saved.to_json(65536).unwrap();
        assert!(json.contains("\"damping\""), "{}", json.len());
        // Remove the new damping and pre-delay fields from the wire; the
        // delay-only state and missing optional fields must restore as the
        // legacy undamped, zero-pre-delay configuration.
        let mut legacy_json: serde_json::Value = serde_json::from_str(&json).unwrap();
        legacy_json["mixer"]["reverb"]
            .as_object_mut()
            .unwrap()
            .remove("damping");
        legacy_json["mixer"]["reverb"]
            .as_object_mut()
            .unwrap()
            .remove("pre_delay");
        let legacy_json = serde_json::to_string(&legacy_json).unwrap();
        let legacy = SceneAudioCheckpoint::from_json(&legacy_json, 65536).unwrap();
        let (target, fresh_owner) = build(true);
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 2,
            max_buses: 1,
            max_bytes: 65536,
        };
        let mut restored = legacy
            .prepare(
                &target,
                |id| (id.0 == "source").then_some(fresh_owner),
                |_| Some(clip.clone()),
                limits,
            )
            .unwrap();
        assert_eq!(restored.reverb(), Some(expected_reverb));
        for block in 0..60 {
            original
                .synchronize_published(
                    &crate::extract_scene_audio(&scene, 2).unwrap(),
                    |_| Ok(7),
                    |_| panic!("unchanged publication must not restart"),
                )
                .unwrap();
            restored
                .synchronize_published(
                    &crate::extract_scene_audio(&target, 2).unwrap(),
                    |_| Ok(7),
                    |_| panic!("restored publication must not restart"),
                )
                .unwrap();
            let mut a = vec![[0.; 2]; [1, 7, 0, 11][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
            assert_eq!(
                original
                    .checkpoint(identify, |_| Some("pcm-v7".into()), 65536)
                    .unwrap()
                    .to_json(65536)
                    .unwrap(),
                restored
                    .checkpoint(
                        |node| (node == fresh_owner).then(|| ObjectId("source".into())),
                        |_| Some("pcm-v7".into()),
                        65536,
                    )
                    .unwrap()
                    .to_json(65536)
                    .unwrap()
            );
        }
        // Tampered damping bits on an otherwise legacy wire are rejected.
        for invalid in [f32::NAN, 1.5] {
            let mut bad_json: serde_json::Value = serde_json::from_str(&legacy_json).unwrap();
            bad_json["mixer"]["reverb"]["damping"] = serde_json::json!(invalid.to_bits());
            let bad = SceneAudioCheckpoint::from_json(&bad_json.to_string(), 65536).unwrap();
            assert!(
                bad.prepare(
                    &target,
                    |id| (id.0 == "source").then_some(fresh_owner),
                    |_| Some(clip.clone()),
                    limits,
                )
                .is_err()
            );
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers base-pitch wire encoding, restore continuation, baseline and post-restore Doppler"
    )]
    fn doppler_checkpoint_saves_base_pitch_and_restores_zero_velocity() {
        let mut source_scene = SceneGraph::new(2);
        let listener = source_scene.spawn(None, Transform::default()).unwrap();
        source_scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = source_scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(10.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let descriptor = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 0.8,
            looping: true,
            spatial: true,
            near: 1.0,
            far: 100.0,
            reverb_send: 1.0,
            ..Default::default()
        };
        source_scene
            .insert_component(owner, descriptor.clone())
            .unwrap();
        let clip = Clip::new(
            48_000,
            (0..48_000)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 330.0 / 48_000.0).sin() * 0.5;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let identify = |node| (node == owner).then(|| ObjectId("source".into()));
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 2,
            max_buses: 1,
            max_bytes: 65_536,
        };
        let mut original = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        let mut baseline = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        let snapshot0 = crate::extract_scene_audio(&source_scene, 2).unwrap();
        original
            .synchronize_published(&snapshot0, |_| Ok(7), |_| Ok(clip.clone()))
            .unwrap();
        baseline
            .synchronize_published(&snapshot0, |_| Ok(7), |_| Ok(clip.clone()))
            .unwrap();
        assert!(original.set_source_pitch(owner, 1.5).unwrap());
        assert!(baseline.set_source_pitch(owner, 1.5).unwrap());
        original.render(&mut [[0.0; 2]; 37]);
        baseline.render(&mut [[0.0; 2]; 37]);
        // Both runtimes share cursor/fraction/gain history; only `original`
        // applies elapsed-time Doppler after the source moves closer.
        source_scene
            .set_local(
                owner,
                Transform {
                    translation: Vec3::new(5.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let snapshot1 = crate::extract_scene_audio(&source_scene, 2).unwrap();
        original
            .synchronize_published_at(&snapshot1, 0.1, |_| Ok(7), |_| Ok(clip.clone()))
            .unwrap();
        baseline
            .synchronize_published(&snapshot1, |_| Ok(7), |_| Ok(clip.clone()))
            .unwrap();
        let doppler = original.source_doppler_pitch(owner).unwrap();
        assert!(doppler > 1.0);
        assert_eq!(
            original.source_pitch(owner),
            Some((1.5 * doppler).clamp(0.25, 4.0))
        );
        assert_eq!(baseline.source_pitch(owner), Some(1.5));
        let saved = original
            .checkpoint(identify, |_| Some("pcm-v7".into()), 65_536)
            .unwrap();
        let json = saved.to_json(65_536).unwrap();
        // Checkpoint wire stores base pitch in the existing speed field and no
        // derived velocity/Doppler state.
        let wire: serde_json::Value = serde_json::from_str(&json).unwrap();
        let saved_speed = wire["mixer"]["voices"]
            .as_array()
            .unwrap()
            .iter()
            .find_map(|voice| voice.get("speed").and_then(serde_json::Value::as_u64))
            .unwrap();
        assert_eq!(saved_speed, 1.5_f32.to_bits() as u64);
        // The new wire carries the base pitch plus the minimal motion baseline.
        assert!(json.contains("\"doppler_pitch\""));
        assert!(json.contains("\"velocity\""));
        assert!(json.contains("\"previous_position\""));
        assert!(json.contains("\"listener_motion\""));
        // Strip the optional motion fields to emulate a legacy wire: it must
        // restore with zero baseline and unit Doppler at base pitch.
        let mut legacy_wire: serde_json::Value = serde_json::from_str(&json).unwrap();
        legacy_wire
            .as_object_mut()
            .unwrap()
            .remove("listener_motion");
        for source in legacy_wire["sources"].as_array_mut().unwrap() {
            let source = source.as_object_mut().unwrap();
            source.remove("previous_position");
            source.remove("velocity");
            source.remove("doppler_pitch");
        }
        let legacy_json = serde_json::to_string(&legacy_wire).unwrap();
        let saved = SceneAudioCheckpoint::from_json(&legacy_json, 65_536).unwrap();
        let mut target = SceneGraph::new(3);
        let _padding = target.spawn(None, Transform::default()).unwrap();
        let target_listener = target.spawn(None, Transform::default()).unwrap();
        target
            .insert_component(target_listener, AudioListener::default())
            .unwrap();
        let fresh_owner = target
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(5.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        target.insert_component(fresh_owner, descriptor).unwrap();
        let mut restored = saved
            .prepare(
                &target,
                |id| (id.0 == "source").then_some(fresh_owner),
                |_| Some(clip.clone()),
                limits,
            )
            .unwrap();
        assert_eq!(restored.source_base_pitch(fresh_owner), Some(1.5));
        assert_eq!(restored.source_doppler_pitch(fresh_owner), Some(1.0));
        assert_eq!(restored.source_pitch(fresh_owner), Some(1.5));
        assert_eq!(restored.source_velocity(fresh_owner), Some([0.0; 3]));
        assert_eq!(restored.listener_velocity(), None);
        // Restored playback continues bit-identically at base pitch.
        for (block, frames) in [1usize, 7, 31, 0].into_iter().enumerate() {
            let mut a = vec![[0.0; 2]; frames];
            let mut b = a.clone();
            baseline.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "block {block}"
            );
        }
        // No previous positions/listener after restore: the first elapsed sync
        // only establishes a baseline, and the following elapsed sync applies
        // motion-derived Doppler on top of the restored base pitch.
        let snapshot1_target = crate::extract_scene_audio(&target, 2).unwrap();
        restored
            .synchronize_published_at(&snapshot1_target, 0.1, |_| Ok(7), |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(restored.source_doppler_pitch(fresh_owner), Some(1.0));
        assert_eq!(restored.source_pitch(fresh_owner), Some(1.5));
        assert_eq!(restored.source_velocity(fresh_owner), Some([0.0; 3]));
        assert_eq!(restored.listener_velocity(), Some([0.0; 3]));
        target
            .set_local(
                fresh_owner,
                Transform {
                    translation: Vec3::new(4.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let snapshot2_target = crate::extract_scene_audio(&target, 2).unwrap();
        restored
            .synchronize_published_at(&snapshot2_target, 0.1, |_| Ok(7), |_| Ok(clip.clone()))
            .unwrap();
        assert!(restored.source_doppler_pitch(fresh_owner).unwrap() > 1.0);
        assert!(restored.source_pitch(fresh_owner).unwrap() > 1.5);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers moving source+listener baseline, bit-exact immediate/post-sync continuation and tamper rejection"
    )]
    fn doppler_checkpoint_persists_motion_baseline_and_continues_bit_exactly() {
        let mut source_scene = SceneGraph::new(2);
        let listener = source_scene.spawn(None, Transform::default()).unwrap();
        let atmosphere = AudioListener {
            temperature_c: 35.0,
            humidity_percent: 20.0,
            pressure_kpa: 80.0,
            ..Default::default()
        };
        source_scene.insert_component(listener, atmosphere).unwrap();
        let owner = source_scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(10.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let descriptor = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 0.8,
            looping: true,
            spatial: true,
            near: 1.0,
            far: 100.0,
            reverb_send: 1.0,
            ..Default::default()
        };
        source_scene
            .insert_component(owner, descriptor.clone())
            .unwrap();
        let clip = Clip::new(
            48_000,
            (0..48_000)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 330.0 / 48_000.0).sin() * 0.5;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let identify = |node| (node == owner).then(|| ObjectId("source".into()));
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 2,
            max_buses: 1,
            max_bytes: 65_536,
        };
        let mut original = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        let snapshot0 = crate::extract_scene_audio(&source_scene, 2).unwrap();
        original
            .synchronize_published(&snapshot0, |_| Ok(7), |_| Ok(clip.clone()))
            .unwrap();
        assert!(original.set_source_pitch(owner, 1.5).unwrap());
        original.render(&mut [[0.0; 2]; 37]);
        // Move source 10 -> 5 m and listener 0 -> 1 m in 0.1 s.
        source_scene
            .set_local(
                owner,
                Transform {
                    translation: Vec3::new(5.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        source_scene
            .set_local(
                listener,
                Transform {
                    translation: Vec3::new(1.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let snapshot1 = crate::extract_scene_audio(&source_scene, 2).unwrap();
        original
            .synchronize_published_at(&snapshot1, 0.1, |_| Ok(7), |_| Ok(clip.clone()))
            .unwrap();
        let doppler = original.source_doppler_pitch(owner).unwrap();
        assert!(doppler > 1.0);
        let expected_hot = crate::compute_doppler_pitch_shift(
            [5.0, 0.0, 0.0],
            [-50.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            crate::atmospheric_speed_of_sound_m_s(35.0),
        );
        let expected_default = crate::compute_doppler_pitch_shift(
            [5.0, 0.0, 0.0],
            [-50.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            343.0,
        );
        assert!((doppler - expected_hot).abs() < 1e-6);
        assert!((expected_hot - expected_default).abs() > 1e-4);
        let effective = (1.5 * doppler).clamp(0.25, 4.0);
        assert_eq!(original.source_pitch(owner), Some(effective));
        assert_eq!(original.source_velocity(owner), Some([-50.0, 0.0, 0.0]));
        assert_eq!(original.listener_velocity(), Some([10.0, 0.0, 0.0]));
        let itd = original.source_itd(owner).unwrap();
        let expected_itd =
            crate::source_itd_seconds([1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [5.0, 0.0, 0.0], 35.0);
        assert_eq!(itd.to_bits(), expected_itd.to_bits());
        assert!(itd > 0.0);
        let saved = original
            .checkpoint(identify, |_| Some("pcm-v7".into()), 65_536)
            .unwrap();
        let json = saved.to_json(65_536).unwrap();
        // Atmosphere is scene-owned and must not enter the checkpoint wire.
        assert!(!json.contains("temperature_c"));
        assert!(!json.contains("humidity_percent"));
        assert!(!json.contains("pressure_kpa"));
        let wire: serde_json::Value = serde_json::from_str(&json).unwrap();
        let saved_speed = wire["mixer"]["voices"]
            .as_array()
            .unwrap()
            .iter()
            .find_map(|voice| voice.get("speed").and_then(serde_json::Value::as_u64))
            .unwrap();
        assert_eq!(saved_speed, 1.5_f32.to_bits() as u64);
        let saved_voice = wire["mixer"]["voices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|voice| voice.get("itd").is_some())
            .unwrap();
        assert_eq!(saved_voice["itd"], serde_json::json!(itd.to_bits()));
        assert!(
            saved_voice["itd_delay"]
                .as_str()
                .is_some_and(|state| !state.is_empty())
        );
        let source = &wire["sources"][0];
        assert_eq!(source["owner"], "source");
        assert_eq!(
            source["previous_position"],
            serde_json::json!([5.0, 0.0, 0.0])
        );
        assert_eq!(source["velocity"], serde_json::json!([-50.0, 0.0, 0.0]));
        assert_eq!(
            source["doppler_pitch"],
            serde_json::json!(doppler.to_bits())
        );
        let motion = &wire["listener_motion"];
        assert_eq!(motion["position"], serde_json::json!([1.0, 0.0, 0.0]));
        assert_eq!(motion["right"], serde_json::json!([1.0, 0.0, 0.0]));
        assert_eq!(motion["velocity"], serde_json::json!([10.0, 0.0, 0.0]));
        // Restore into an independent target scene at the same P1 geometry.
        let mut target = SceneGraph::new(3);
        let _padding = target.spawn(None, Transform::default()).unwrap();
        let target_listener = target
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(1.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        target
            .insert_component(target_listener, atmosphere)
            .unwrap();
        let fresh_owner = target
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(5.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        target.insert_component(fresh_owner, descriptor).unwrap();
        let saved = SceneAudioCheckpoint::from_json(&json, 65_536).unwrap();
        let mut restored = saved
            .prepare(
                &target,
                |id| (id.0 == "source").then_some(fresh_owner),
                |_| Some(clip.clone()),
                limits,
            )
            .unwrap();
        assert_eq!(restored.source_base_pitch(fresh_owner), Some(1.5));
        assert_eq!(restored.source_doppler_pitch(fresh_owner), Some(doppler));
        assert_eq!(restored.source_pitch(fresh_owner), Some(effective));
        assert_eq!(
            restored.source_velocity(fresh_owner),
            Some([-50.0, 0.0, 0.0])
        );
        assert_eq!(restored.listener_velocity(), Some([10.0, 0.0, 0.0]));
        assert_eq!(restored.source_itd(fresh_owner), Some(itd));
        let identify_fresh = |node| (node == fresh_owner).then(|| ObjectId("source".into()));
        // Immediate continuation before any sync matches uninterrupted playback.
        for (block, frames) in [1usize, 7, 31, 0].into_iter().enumerate() {
            let mut a = vec![[0.0; 2]; frames];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "immediate block {block}"
            );
            assert_eq!(
                original
                    .checkpoint(identify, |_| Some("pcm-v7".into()), 65_536)
                    .unwrap()
                    .to_json(65_536)
                    .unwrap(),
                restored
                    .checkpoint(identify_fresh, |_| Some("pcm-v7".into()), 65_536)
                    .unwrap()
                    .to_json(65_536)
                    .unwrap()
            );
        }
        // Move both scenes to P2 (source 4 m, listener 2 m) and elapsed-sync;
        // both derive velocity/Doppler from the persisted P1 baseline.
        source_scene
            .set_local(
                owner,
                Transform {
                    translation: Vec3::new(4.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        source_scene
            .set_local(
                listener,
                Transform {
                    translation: Vec3::new(2.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        target
            .set_local(
                fresh_owner,
                Transform {
                    translation: Vec3::new(4.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        target
            .set_local(
                target_listener,
                Transform {
                    translation: Vec3::new(2.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let snapshot2 = crate::extract_scene_audio(&source_scene, 2).unwrap();
        let snapshot2_target = crate::extract_scene_audio(&target, 2).unwrap();
        original
            .synchronize_published_at(&snapshot2, 0.1, |_| Ok(7), |_| Ok(clip.clone()))
            .unwrap();
        restored
            .synchronize_published_at(&snapshot2_target, 0.1, |_| Ok(7), |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(original.source_velocity(owner), Some([-10.0, 0.0, 0.0]));
        assert_eq!(
            restored.source_velocity(fresh_owner),
            Some([-10.0, 0.0, 0.0])
        );
        assert_eq!(restored.listener_velocity(), original.listener_velocity());
        assert_eq!(
            restored.source_doppler_pitch(fresh_owner),
            original.source_doppler_pitch(owner)
        );
        assert_eq!(
            restored.source_pitch(fresh_owner),
            original.source_pitch(owner)
        );
        assert!(restored.source_pitch(fresh_owner).unwrap() > 1.5);
        let expected_itd_p2 =
            crate::source_itd_seconds([2.0, 0.0, 0.0], [1.0, 0.0, 0.0], [4.0, 0.0, 0.0], 35.0);
        assert_eq!(
            original.source_itd(owner).unwrap().to_bits(),
            expected_itd_p2.to_bits()
        );
        assert_eq!(restored.source_itd(fresh_owner), original.source_itd(owner));
        for (block, frames) in [3usize, 11, 0].into_iter().enumerate() {
            let mut a = vec![[0.0; 2]; frames];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "post-sync block {block}"
            );
            assert_eq!(
                original
                    .checkpoint(identify, |_| Some("pcm-v7".into()), 65_536)
                    .unwrap()
                    .to_json(65_536)
                    .unwrap(),
                restored
                    .checkpoint(identify_fresh, |_| Some("pcm-v7".into()), 65_536)
                    .unwrap()
                    .to_json(65_536)
                    .unwrap()
            );
        }
        // Tampered or inconsistent motion baselines are rejected.
        let can_prepare = |value: &serde_json::Value| -> bool {
            SceneAudioCheckpoint::from_json(&value.to_string(), 65_536)
                .and_then(|saved| {
                    saved.prepare(
                        &target,
                        |id| (id.0 == "source").then_some(fresh_owner),
                        |_| Some(clip.clone()),
                        limits,
                    )
                })
                .is_ok()
        };
        assert!(can_prepare(&wire));
        let mut bad = wire.clone();
        bad["sources"][0]["previous_position"] = serde_json::json!([1.0e9, 0.0, 0.0]);
        assert!(!can_prepare(&bad), "source baseline position bound");
        let mut bad = wire.clone();
        bad["sources"][0]["velocity"] = serde_json::json!([2_000_000.0, 0.0, 0.0]);
        assert!(!can_prepare(&bad), "source velocity bound");
        let mut bad = wire.clone();
        bad["sources"][0]
            .as_object_mut()
            .unwrap()
            .remove("velocity");
        assert!(!can_prepare(&bad), "missing source velocity");
        let mut bad = wire.clone();
        bad["sources"][0]["doppler_pitch"] = serde_json::json!(f32::NAN.to_bits());
        assert!(!can_prepare(&bad), "nonfinite doppler bits");
        let mut bad = wire.clone();
        bad["sources"][0]["doppler_pitch"] = serde_json::json!((doppler + 0.5).to_bits());
        assert!(!can_prepare(&bad), "inconsistent doppler");
        let mut bad = wire.clone();
        bad["sources"][0]
            .as_object_mut()
            .unwrap()
            .remove("previous_position");
        assert!(!can_prepare(&bad), "source baseline missing");
        let mut bad = wire.clone();
        let source = bad["sources"][0].as_object_mut().unwrap();
        source.remove("previous_position");
        source.remove("velocity");
        source.remove("doppler_pitch");
        assert!(
            !can_prepare(&bad),
            "listener baseline without source baseline"
        );
        let mut bad = wire.clone();
        bad["listener_motion"]["position"] = serde_json::json!([1.0e9, 0.0, 0.0]);
        assert!(!can_prepare(&bad), "listener position bound");
        let mut bad = wire.clone();
        bad["listener_motion"]["velocity"] = serde_json::json!([2_000_000.0, 0.0, 0.0]);
        assert!(!can_prepare(&bad), "listener velocity bound");
        let mut bad = wire.clone();
        bad["listener_motion"]["right"] = serde_json::json!([0.0, 0.0, 0.0]);
        assert!(!can_prepare(&bad), "degenerate listener right");
        let mut bad = wire.clone();
        bad.as_object_mut().unwrap().remove("listener_motion");
        assert!(
            !can_prepare(&bad),
            "listener baseline missing for moving source"
        );
        let mut bad = wire.clone();
        bad["sources"][0]["owner"] = serde_json::json!("missing");
        assert!(!can_prepare(&bad), "unresolved baseline owner");
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers pre-delay+damping reverb state with moving Doppler baseline, continuation and wire tamper"
    )]
    fn reverb_pre_delay_damping_and_motion_checkpoint_continues_bit_exactly() {
        let mut source_scene = SceneGraph::new(3);
        let listener = source_scene.spawn(None, Transform::default()).unwrap();
        source_scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let owner = source_scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(10.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let descriptor = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 0.8,
            looping: true,
            spatial: true,
            near: 1.0,
            far: 100.0,
            reverb_send: 1.0,
            ..Default::default()
        };
        source_scene
            .insert_component(owner, descriptor.clone())
            .unwrap();
        let zone_descriptor = crate::AudioReverb {
            preset: None,
            room_size: [8.0, 3.0, 10.0],
            absorption: 0.4,
            wet: 0.6,
            damping: 0.6,
            pre_delay: 0.02,
            falloff: 0.0,
        };
        let expected_reverb = zone_descriptor.settings().unwrap();
        let zone = source_scene.spawn(None, Transform::default()).unwrap();
        source_scene
            .insert_component(zone, zone_descriptor)
            .unwrap();
        let clip = Clip::new(
            48_000,
            (0..48_000)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 330.0 / 48_000.0).sin() * 0.5;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let identify = |node| (node == owner).then(|| ObjectId("source".into()));
        let mut original = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        let snapshot0 = crate::extract_scene_audio(&source_scene, 2).unwrap();
        original
            .synchronize_published(&snapshot0, |_| Ok(7), |_| Ok(clip.clone()))
            .unwrap();
        original.render(&mut [[0.0; 2]; 37]);
        // Move source 10 -> 5 and listener 0 -> 1 in 0.1 s: Doppler active and
        // reverb zone still containing the listener.
        source_scene
            .set_local(
                owner,
                Transform {
                    translation: Vec3::new(5.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        source_scene
            .set_local(
                listener,
                Transform {
                    translation: Vec3::new(1.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let snapshot1 = crate::extract_scene_audio(&source_scene, 2).unwrap();
        original
            .synchronize_published_at(&snapshot1, 0.1, |_| Ok(7), |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(original.reverb(), Some(expected_reverb));
        assert!(original.source_doppler_pitch(owner).unwrap() > 1.0);
        let saved = original
            .checkpoint(identify, |_| Some("pcm-v7".into()), 262_144)
            .unwrap();
        let json = saved.to_json(262_144).unwrap();
        let wire: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            wire["mixer"]["reverb"]["pre_delay"],
            serde_json::json!(zone_descriptor.pre_delay.to_bits())
        );
        assert_eq!(
            wire["mixer"]["reverb"]["damping"],
            serde_json::json!(zone_descriptor.damping.to_bits())
        );
        assert!(wire["mixer"]["reverb"]["state"].as_str().unwrap().len() > 60_000);
        let mut target = SceneGraph::new(4);
        let _padding = target.spawn(None, Transform::default()).unwrap();
        let target_listener = target
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(1.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        target
            .insert_component(target_listener, AudioListener::default())
            .unwrap();
        let fresh_owner = target
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(5.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        target.insert_component(fresh_owner, descriptor).unwrap();
        let target_zone = target.spawn(None, Transform::default()).unwrap();
        target
            .insert_component(target_zone, zone_descriptor)
            .unwrap();
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 2,
            max_buses: 1,
            max_bytes: 262_144,
        };
        let saved = SceneAudioCheckpoint::from_json(&json, 262_144).unwrap();
        let mut restored = saved
            .prepare(
                &target,
                |id| (id.0 == "source").then_some(fresh_owner),
                |_| Some(clip.clone()),
                limits,
            )
            .unwrap();
        assert_eq!(restored.reverb(), Some(expected_reverb));
        assert_eq!(restored.source_base_pitch(fresh_owner), Some(1.0));
        assert!(restored.source_doppler_pitch(fresh_owner).unwrap() > 1.0);
        let identify_fresh = |node| (node == fresh_owner).then(|| ObjectId("source".into()));
        for (block, frames) in [1usize, 7, 31, 0].into_iter().enumerate() {
            let mut a = vec![[0.0; 2]; frames];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "immediate block {block}"
            );
            assert_eq!(
                original
                    .checkpoint(identify, |_| Some("pcm-v7".into()), 262_144)
                    .unwrap()
                    .to_json(262_144)
                    .unwrap(),
                restored
                    .checkpoint(identify_fresh, |_| Some("pcm-v7".into()), 262_144)
                    .unwrap()
                    .to_json(262_144)
                    .unwrap()
            );
        }
        // Next elapsed sync: both derive motion from the persisted baseline and
        // continue with the pre-delay/damping reverb state bit-exactly.
        source_scene
            .set_local(
                owner,
                Transform {
                    translation: Vec3::new(4.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        source_scene
            .set_local(
                listener,
                Transform {
                    translation: Vec3::new(2.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        target
            .set_local(
                fresh_owner,
                Transform {
                    translation: Vec3::new(4.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        target
            .set_local(
                target_listener,
                Transform {
                    translation: Vec3::new(2.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let snapshot2 = crate::extract_scene_audio(&source_scene, 2).unwrap();
        let snapshot2_target = crate::extract_scene_audio(&target, 2).unwrap();
        original
            .synchronize_published_at(&snapshot2, 0.1, |_| Ok(7), |_| Ok(clip.clone()))
            .unwrap();
        restored
            .synchronize_published_at(&snapshot2_target, 0.1, |_| Ok(7), |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(
            restored.source_doppler_pitch(fresh_owner),
            original.source_doppler_pitch(owner)
        );
        for (block, frames) in [3usize, 11, 0].into_iter().enumerate() {
            let mut a = vec![[0.0; 2]; frames];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "post-sync block {block}"
            );
            assert_eq!(
                original
                    .checkpoint(identify, |_| Some("pcm-v7".into()), 262_144)
                    .unwrap()
                    .to_json(262_144)
                    .unwrap(),
                restored
                    .checkpoint(identify_fresh, |_| Some("pcm-v7".into()), 262_144)
                    .unwrap()
                    .to_json(262_144)
                    .unwrap()
            );
        }
        // Tampered pre-delay fields/state are rejected.
        let can_prepare = |value: &serde_json::Value| -> bool {
            SceneAudioCheckpoint::from_json(&value.to_string(), 262_144)
                .and_then(|saved| {
                    saved.prepare(
                        &target,
                        |id| (id.0 == "source").then_some(fresh_owner),
                        |_| Some(clip.clone()),
                        limits,
                    )
                })
                .is_ok()
        };
        assert!(can_prepare(&wire));
        let mut bad = wire.clone();
        bad["mixer"]["reverb"]
            .as_object_mut()
            .unwrap()
            .remove("pre_delay");
        assert!(!can_prepare(&bad), "missing pre_delay with pre-delay state");
        for invalid in [f32::NAN, -0.1, 0.26] {
            let mut bad = wire.clone();
            bad["mixer"]["reverb"]["pre_delay"] = serde_json::json!(invalid.to_bits());
            assert!(!can_prepare(&bad), "invalid pre_delay bits");
        }
        let mut bad = wire.clone();
        let state = bad["mixer"]["reverb"]["state"].as_str().unwrap();
        bad["mixer"]["reverb"]["state"] = serde_json::json!(&state[..state.len() - 4]);
        assert!(!can_prepare(&bad), "truncated pre-delay state");
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers per-voice reverb send roundtrip, legacy default full send, inconsistency and tamper validation"
    )]
    fn voice_reverb_send_checkpoint_roundtrip_legacy_and_tamper() {
        let build = |send: f32| -> (SceneGraph, NodeId) {
            let mut scene = SceneGraph::new(3);
            let listener = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(listener, AudioListener::default())
                .unwrap();
            let owner = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 0.8,
                        looping: true,
                        spatial: false,
                        near: 1.0,
                        far: 10.0,
                        reverb_send: send,
                        ..Default::default()
                    },
                )
                .unwrap();
            let zone = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(
                    zone,
                    AudioReverb {
                        preset: None,
                        room_size: [8.0, 3.0, 10.0],
                        absorption: 0.3,
                        wet: 0.8,
                        damping: 0.0,
                        pre_delay: 0.0,
                        falloff: 0.0,
                    },
                )
                .unwrap();
            (scene, owner)
        };
        let clip = Clip::new(
            48_000,
            (0..480)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 330.0 / 48_000.0).sin() * 0.6;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 2,
            max_buses: 1,
            max_bytes: 65_536,
        };
        let (original_scene, owner) = build(0.25);
        let mut original = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&original_scene, 2).unwrap(),
                |_| Ok(7),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        original.render(&mut [[0.0; 2]; 53]);
        let identify = |node| (node == owner).then(|| ObjectId("source".into()));
        let saved = original
            .checkpoint(identify, |_| Some("pcm-v7".into()), 65_536)
            .unwrap();
        let json = saved.to_json(65_536).unwrap();
        let wire: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            wire["mixer"]["voices"][0]["reverb_send"],
            serde_json::json!(0.25_f32.to_bits())
        );
        assert_eq!(wire["sources"][0]["descriptor"]["reverb_send"], 0.25);
        let (target, fresh_owner) = build(0.25);
        let saved = SceneAudioCheckpoint::from_json(&json, 65_536).unwrap();
        let mut restored = saved
            .prepare(
                &target,
                |id| (id.0 == "source").then_some(fresh_owner),
                |_| Some(clip.clone()),
                limits,
            )
            .unwrap();
        assert_eq!(restored.source_reverb_send(fresh_owner), Some(0.25));
        for (block, frames) in [1usize, 7, 31, 0, 11, 3].into_iter().enumerate() {
            let mut a = vec![[0.0; 2]; frames];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "block {block}"
            );
            assert_eq!(
                original
                    .checkpoint(identify, |_| Some("pcm-v7".into()), 65_536)
                    .unwrap()
                    .to_json(65_536)
                    .unwrap(),
                restored
                    .checkpoint(
                        |node| (node == fresh_owner).then(|| ObjectId("source".into())),
                        |_| Some("pcm-v7".into()),
                        65_536,
                    )
                    .unwrap()
                    .to_json(65_536)
                    .unwrap()
            );
        }
        // Legacy wire missing both descriptor and voice send restores full send 1.0.
        let (legacy_scene, legacy_owner) = build(1.0);
        let mut control = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        control
            .synchronize_published(
                &crate::extract_scene_audio(&legacy_scene, 2).unwrap(),
                |_| Ok(7),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        control.render(&mut [[0.0; 2]; 53]);
        let control_json = control
            .checkpoint(
                |node| (node == legacy_owner).then(|| ObjectId("source".into())),
                |_| Some("pcm-v7".into()),
                65_536,
            )
            .unwrap()
            .to_json(65_536)
            .unwrap();
        let mut legacy_wire: serde_json::Value = serde_json::from_str(&control_json).unwrap();
        for voice in legacy_wire["mixer"]["voices"].as_array_mut().unwrap() {
            if let Some(voice) = voice.as_object_mut() {
                voice.remove("reverb_send");
            }
        }
        legacy_wire["sources"][0]["descriptor"]
            .as_object_mut()
            .unwrap()
            .remove("reverb_send");
        let legacy_saved =
            SceneAudioCheckpoint::from_json(&legacy_wire.to_string(), 65_536).unwrap();
        let (legacy_target, legacy_fresh) = build(1.0);
        let mut legacy_restored = legacy_saved
            .prepare(
                &legacy_target,
                |id| (id.0 == "source").then_some(legacy_fresh),
                |_| Some(clip.clone()),
                limits,
            )
            .unwrap();
        assert_eq!(legacy_restored.source_reverb_send(legacy_fresh), Some(1.0));
        for (block, frames) in [1usize, 7, 31, 0].into_iter().enumerate() {
            let mut a = vec![[0.0; 2]; frames];
            let mut b = a.clone();
            control.render(&mut a);
            legacy_restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "legacy block {block}"
            );
        }
        // Tampered/inconsistent send values are rejected.
        let can_prepare = |value: &serde_json::Value| -> bool {
            SceneAudioCheckpoint::from_json(&value.to_string(), 65_536)
                .and_then(|saved| {
                    saved.prepare(
                        &target,
                        |id| (id.0 == "source").then_some(fresh_owner),
                        |_| Some(clip.clone()),
                        limits,
                    )
                })
                .is_ok()
        };
        assert!(can_prepare(&wire));
        for invalid in [f32::NAN, -0.1, 1.1] {
            let mut bad = wire.clone();
            bad["mixer"]["voices"][0]["reverb_send"] = serde_json::json!(invalid.to_bits());
            assert!(!can_prepare(&bad), "invalid send bits");
        }
        let mut bad = wire.clone();
        bad["mixer"]["voices"][0]
            .as_object_mut()
            .unwrap()
            .remove("reverb_send");
        assert!(!can_prepare(&bad), "voice send mismatch");
        let mut bad = wire.clone();
        bad["mixer"]["voices"][0]["reverb_send"] = serde_json::json!(0.5_f32.to_bits());
        assert!(!can_prepare(&bad), "inconsistent descriptor/voice send");
        let mut bad = wire.clone();
        bad["sources"][0]["descriptor"]["reverb_send"] = serde_json::json!(1.5);
        assert!(!can_prepare(&bad), "invalid descriptor send");
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers ITD pending-delay continuation with motion/non-default atmosphere, legacy wires, and tamper/inconsistency validation"
    )]
    fn itd_checkpoint_continues_pending_delay_with_motion_legacy_and_tamper() {
        let impulse = {
            let mut frames = vec![[0.0; 2]; 480];
            frames[0] = [0.75, 0.75];
            Clip::new(48_000, frames).unwrap()
        };
        let atmosphere = AudioListener {
            temperature_c: 30.0,
            humidity_percent: 30.0,
            pressure_kpa: 90.0,
            ..Default::default()
        };
        let build = |atmosphere: AudioListener, position: Vec3| -> (SceneGraph, NodeId, NodeId) {
            let mut scene = SceneGraph::new(2);
            let listener = scene.spawn(None, Transform::default()).unwrap();
            scene.insert_component(listener, atmosphere).unwrap();
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: position,
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 1.0,
                        looping: false,
                        spatial: true,
                        near: 8.0,
                        far: 20.0,
                        reverb_send: 1.0,
                        ..Default::default()
                    },
                )
                .unwrap();
            (scene, owner, listener)
        };
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 2,
            max_buses: 1,
            max_bytes: 65_536,
        };
        let bits = |frames: &[[f32; 2]]| -> Vec<u32> {
            frames
                .iter()
                .flatten()
                .map(|sample| sample.to_bits())
                .collect()
        };
        let (mut original_scene, owner, _listener) = build(atmosphere, Vec3::new(5.0, 0.0, -5.0));
        let mut original = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&original_scene, 2).unwrap(),
                |_| Ok(7),
                |_| Ok(impulse.clone()),
            )
            .unwrap();
        let itd = original.source_itd(owner).unwrap();
        let expected_itd =
            crate::source_itd_seconds([0.0; 3], [1.0, 0.0, 0.0], [5.0, 0.0, -5.0], 30.0);
        assert_eq!(itd.to_bits(), expected_itd.to_bits());
        assert!(itd > 0.0);
        let delay = {
            let raw = (itd.abs() * 48_000.0)
                .min((voxy_audio::MAX_INTERAURAL_DELAY_SECONDS * 48_000.0).round());
            let nearest = raw.round();
            if (raw - nearest).abs() <= 1e-4 {
                nearest
            } else {
                raw
            }
        };
        let base = delay.floor() as usize;
        assert!(base > 5);
        let head_shadow = original.source_head_shadow(owner).unwrap();
        assert!((head_shadow - 0.5).abs() < 1e-6);
        assert_eq!(
            head_shadow.to_bits(),
            crate::source_head_shadow_strength([0.0; 3], [1.0, 0.0, 0.0], [5.0, 0.0, -5.0])
                .to_bits()
        );
        let mut prefix = vec![[0.0; 2]; 5];
        original.render(&mut prefix);
        // Right ear leads with the impulse; the left ear is still pending.
        assert!(prefix[0][1] != 0.0);
        assert!(prefix.iter().all(|frame| frame[0] == 0.0));
        let time = original.source_time(owner).unwrap();
        assert!((time - 5.0 / 48_000.0).abs() < 1e-6);
        let identify = |node| (node == owner).then(|| ObjectId("source".into()));
        let saved = original
            .checkpoint(identify, |_| Some("pcm-v7".into()), 65_536)
            .unwrap();
        let json = saved.to_json(65_536).unwrap();
        assert!(json.contains("\"itd\""));
        assert!(json.contains("\"itd_delay\""));
        assert!(json.contains("\"head_shadow\""));
        assert!(json.contains("\"head_shadow_side\""));
        assert!(json.contains("\"head_shadow_state\""));
        let wire: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(wire["mixer"]["voices"][0]["itd"], itd.to_bits());
        assert_eq!(
            wire["mixer"]["voices"][0]["head_shadow"],
            head_shadow.to_bits()
        );
        assert_eq!(wire["mixer"]["voices"][0]["head_shadow_side"], 1);
        assert!(
            wire["mixer"]["voices"][0]["head_shadow_state"]
                .as_u64()
                .is_some()
        );
        let delay_state = wire["mixer"]["voices"][0]["itd_delay"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(!delay_state.is_empty());
        let (mut target, fresh_owner, target_listener) =
            build(atmosphere, Vec3::new(5.0, 0.0, -5.0));
        let saved = SceneAudioCheckpoint::from_json(&json, 65_536).unwrap();
        let mut restored = saved
            .prepare(
                &target,
                |id| (id.0 == "source").then_some(fresh_owner),
                |_| Some(impulse.clone()),
                limits,
            )
            .unwrap();
        assert_eq!(restored.source_itd(fresh_owner), Some(itd));
        assert_eq!(restored.source_head_shadow(fresh_owner), Some(head_shadow));
        assert_eq!(restored.source_time(fresh_owner), Some(time));
        let mut a = vec![[0.0; 2]; 60];
        let mut b = a.clone();
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(bits(&a), bits(&b));
        // The delayed far-left impulse survives the checkpoint and arrives at
        // the same fractional continuation frames (floor(delay) and +1); the
        // near right-ear impulse already passed. Head shadow keeps the far ear
        // output attenuated and filtered.
        let pending = base - 5;
        assert!(pending < 60);
        assert!(base + 1 - 5 < 60);
        assert!(a[pending][0] != 0.0);
        assert!(a[pending + 1][0] != 0.0);
        assert_eq!(a[pending][1], 0.0);
        assert!(a[..pending].iter().all(|frame| frame[0] == 0.0));
        assert_eq!(
            original.source_time(owner),
            restored.source_time(fresh_owner)
        );
        assert_eq!(
            original
                .checkpoint(identify, |_| Some("pcm-v7".into()), 65_536)
                .unwrap()
                .to_json(65_536)
                .unwrap(),
            restored
                .checkpoint(
                    |node| (node == fresh_owner).then(|| ObjectId("source".into())),
                    |_| Some("pcm-v7".into()),
                    65_536,
                )
                .unwrap()
                .to_json(65_536)
                .unwrap()
        );
        // Move source and listener (crossing to the source's left) and elapsed-sync
        // both scenes: ITD is re-derived from the target scene while delayed
        // tails, cursors and Doppler baseline continue bit-exactly.
        original_scene
            .set_local(
                owner,
                Transform {
                    translation: Vec3::new(-5.0, 0.0, -5.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        original_scene
            .set_local(
                _listener,
                Transform {
                    translation: Vec3::new(1.0, 0.5, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        target
            .set_local(
                fresh_owner,
                Transform {
                    translation: Vec3::new(-5.0, 0.0, -5.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        target
            .set_local(
                target_listener,
                Transform {
                    translation: Vec3::new(1.0, 0.5, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        original
            .synchronize_published_at(
                &crate::extract_scene_audio(&original_scene, 2).unwrap(),
                0.1,
                |_| Ok(7),
                |_| Ok(impulse.clone()),
            )
            .unwrap();
        restored
            .synchronize_published_at(
                &crate::extract_scene_audio(&target, 2).unwrap(),
                0.1,
                |_| Ok(7),
                |_| Ok(impulse.clone()),
            )
            .unwrap();
        let elevation_itd = crate::source_pinna_cue(
            [1.0, 0.5, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, -1.0],
            [0.0, 1.0, 0.0],
            [-5.0, 0.0, -5.0],
        )
        .map_or(0.0, |cue| cue.elevation_itd_seconds);
        let moved_itd =
            (crate::source_itd_seconds([1.0, 0.5, 0.0], [1.0, 0.0, 0.0], [-5.0, 0.0, -5.0], 30.0)
                + elevation_itd)
                .clamp(
                    -voxy_audio::MAX_INTERAURAL_DELAY_SECONDS,
                    voxy_audio::MAX_INTERAURAL_DELAY_SECONDS,
                );
        assert!(moved_itd < 0.0);
        assert_eq!(
            original.source_itd(owner).unwrap().to_bits(),
            moved_itd.to_bits()
        );
        assert_eq!(restored.source_itd(fresh_owner), original.source_itd(owner));
        let moved_strength =
            crate::source_head_shadow_strength([1.0, 0.5, 0.0], [1.0, 0.0, 0.0], [-5.0, 0.0, -5.0]);
        assert_eq!(
            original.source_head_shadow(owner).unwrap().to_bits(),
            moved_strength.to_bits()
        );
        assert_eq!(
            restored.source_head_shadow(fresh_owner),
            original.source_head_shadow(owner)
        );
        assert_eq!(
            restored.source_time(fresh_owner),
            original.source_time(owner)
        );
        assert_eq!(
            restored.source_velocity(fresh_owner),
            original.source_velocity(owner)
        );
        for (block, frames) in [3usize, 11, 0].into_iter().enumerate() {
            let mut a = vec![[0.0; 2]; frames];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(bits(&a), bits(&b), "moved block {block}");
        }
        assert_eq!(
            original
                .checkpoint(identify, |_| Some("pcm-v7".into()), 65_536)
                .unwrap()
                .to_json(65_536)
                .unwrap(),
            restored
                .checkpoint(
                    |node| (node == fresh_owner).then(|| ObjectId("source".into())),
                    |_| Some("pcm-v7".into()),
                    65_536,
                )
                .unwrap()
                .to_json(65_536)
                .unwrap()
        );
        // Tampered, inconsistent or non-legacy partial wires are rejected.
        let can_prepare = |value: &serde_json::Value| -> bool {
            SceneAudioCheckpoint::from_json(&value.to_string(), 65_536)
                .and_then(|saved| {
                    saved.prepare(
                        &target,
                        |id| (id.0 == "source").then_some(fresh_owner),
                        |_| Some(impulse.clone()),
                        limits,
                    )
                })
                .is_ok()
        };
        assert!(can_prepare(&wire));
        for invalid in [f32::NAN, -0.002, 0.002, 0.01] {
            let mut bad = wire.clone();
            bad["mixer"]["voices"][0]["itd"] = serde_json::json!(invalid.to_bits());
            assert!(!can_prepare(&bad), "invalid ITD bits {invalid}");
        }
        let mut bad = wire.clone();
        bad["mixer"]["voices"][0]["itd"] = serde_json::json!((-itd).to_bits());
        assert!(!can_prepare(&bad), "ITD sign mismatch with geometry");
        let mut bad = wire.clone();
        bad["mixer"]["voices"][0]["itd"] = serde_json::json!(0.000_9_f32.to_bits());
        assert!(
            !can_prepare(&bad),
            "ITD magnitude inconsistent with geometry"
        );
        let mut bad = wire.clone();
        bad["sources"][0]["previous_position"] = serde_json::json!([0.0, 0.0, 0.0]);
        assert!(
            !can_prepare(&bad),
            "ITD inconsistent with baseline geometry"
        );
        let mut bad = wire.clone();
        bad["sources"][0]["descriptor"]["spatial"] = serde_json::json!(false);
        assert!(!can_prepare(&bad), "nonzero ITD on non-spatial source");
        // Head-shadow tamper: range/nonfinite strength, geometry mismatch,
        // wrong/invalid/missing far-ear side, missing/corrupt filter memory,
        // strength without/with mismatched side/state.
        for invalid in [f32::NAN, -0.1, 1.1] {
            let mut bad = wire.clone();
            bad["mixer"]["voices"][0]["head_shadow"] = serde_json::json!(invalid.to_bits());
            assert!(!can_prepare(&bad), "invalid head-shadow strength {invalid}");
        }
        let mut bad = wire.clone();
        bad["mixer"]["voices"][0]["head_shadow"] = serde_json::json!(0.25_f32.to_bits());
        assert!(
            !can_prepare(&bad),
            "head-shadow strength inconsistent with geometry"
        );
        let mut bad = wire.clone();
        bad["mixer"]["voices"][0]["head_shadow_side"] = serde_json::json!(2);
        assert!(!can_prepare(&bad), "wrong far-ear side");
        let mut bad = wire.clone();
        bad["mixer"]["voices"][0]["head_shadow_side"] = serde_json::json!(3);
        assert!(!can_prepare(&bad), "invalid far-ear side code");
        let mut bad = wire.clone();
        bad["mixer"]["voices"][0]
            .as_object_mut()
            .unwrap()
            .remove("head_shadow_side");
        assert!(!can_prepare(&bad), "missing far-ear side");
        let mut bad = wire.clone();
        bad["mixer"]["voices"][0]
            .as_object_mut()
            .unwrap()
            .remove("head_shadow_state");
        assert!(!can_prepare(&bad), "missing head-shadow filter memory");
        for invalid in [f64::NAN, f64::INFINITY, f64::MAX, -1.0e7] {
            let mut bad = wire.clone();
            bad["mixer"]["voices"][0]["head_shadow_state"] = serde_json::json!(invalid.to_bits());
            assert!(!can_prepare(&bad), "invalid head-shadow memory {invalid}");
        }
        let mut bad = wire.clone();
        bad["mixer"]["voices"][0]["head_shadow"] = serde_json::json!(0.0_f32.to_bits());
        assert!(!can_prepare(&bad), "zero strength with side/state");
        let mut bad = wire.clone();
        {
            let voice = bad["mixer"]["voices"][0].as_object_mut().unwrap();
            voice.insert("head_shadow".into(), serde_json::json!(0.5_f32.to_bits()));
            voice.insert("itd".into(), serde_json::json!(0.0_f32.to_bits()));
            voice.remove("itd_delay");
            voice.remove("head_shadow_side");
            voice.remove("head_shadow_state");
        }
        assert!(!can_prepare(&bad), "head shadow without ITD side");
        let mut bad = wire.clone();
        bad["mixer"]["voices"][0]["itd"] = serde_json::json!(0.0_f32.to_bits());
        assert!(!can_prepare(&bad), "zero ITD with delay memory");
        let mut bad = wire.clone();
        bad["mixer"]["voices"][0]
            .as_object_mut()
            .unwrap()
            .remove("itd_delay");
        assert!(!can_prepare(&bad), "nonzero ITD without delay memory");
        for corrupted in [
            delay_state[..delay_state.len() - 4].to_string(),
            format!("{delay_state}A"),
            format!("!{}", &delay_state[1..]),
        ] {
            let mut bad = wire.clone();
            bad["mixer"]["voices"][0]["itd_delay"] = serde_json::json!(corrupted);
            assert!(!can_prepare(&bad), "corrupted delay memory");
        }
        // A present source baseline without listener_motion rejects nonzero ITD
        // even when Doppler is neutral (1.0, no motion).
        let mut bad = wire.clone();
        bad.as_object_mut().unwrap().remove("listener_motion");
        assert!(
            !can_prepare(&bad),
            "nonzero ITD with source baseline but no listener baseline"
        );
        // Legacy/partial wires with both baselines absent still accept nonzero
        // ITD; ITD/delay memory survive and the next sync can rebuild motion.
        let mut legacy_motion = wire.clone();
        legacy_motion
            .as_object_mut()
            .unwrap()
            .remove("listener_motion");
        {
            let source = legacy_motion["sources"][0].as_object_mut().unwrap();
            source.remove("previous_position");
            source.remove("velocity");
            source.remove("doppler_pitch");
        }
        assert!(
            can_prepare(&legacy_motion),
            "both baselines absent legacy wire accepts nonzero ITD"
        );
        let legacy_motion_saved =
            SceneAudioCheckpoint::from_json(&legacy_motion.to_string(), 65_536).unwrap();
        let legacy_motion_restored = legacy_motion_saved
            .prepare(
                &target,
                |id| (id.0 == "source").then_some(fresh_owner),
                |_| Some(impulse.clone()),
                limits,
            )
            .unwrap();
        assert_eq!(legacy_motion_restored.source_itd(fresh_owner), Some(itd));
        assert_eq!(
            legacy_motion_restored.source_head_shadow(fresh_owner),
            Some(head_shadow)
        );
        assert_eq!(
            legacy_motion_restored.source_velocity(fresh_owner),
            Some([0.0; 3])
        );
        assert_eq!(legacy_motion_restored.listener_velocity(), None);
        assert_eq!(legacy_motion_restored.source_time(fresh_owner), Some(time));
        // Old wire (both fields absent) restores the zero-ITD legacy path: the
        // pending delayed impulse is gone and the cursor/baseline survive.
        let mut legacy_wire = wire.clone();
        legacy_wire["mixer"]["voices"][0]
            .as_object_mut()
            .unwrap()
            .remove("itd");
        legacy_wire["mixer"]["voices"][0]
            .as_object_mut()
            .unwrap()
            .remove("itd_delay");
        {
            let voice = legacy_wire["mixer"]["voices"][0].as_object_mut().unwrap();
            voice.remove("head_shadow");
            voice.remove("head_shadow_side");
            voice.remove("head_shadow_state");
        }
        assert!(can_prepare(&legacy_wire));
        let legacy_saved =
            SceneAudioCheckpoint::from_json(&legacy_wire.to_string(), 65_536).unwrap();
        let mut legacy_restored = legacy_saved
            .prepare(
                &target,
                |id| (id.0 == "source").then_some(fresh_owner),
                |_| Some(impulse.clone()),
                limits,
            )
            .unwrap();
        assert_eq!(legacy_restored.source_itd(fresh_owner), Some(0.0));
        assert_eq!(legacy_restored.source_head_shadow(fresh_owner), Some(0.0));
        assert_eq!(legacy_restored.source_time(fresh_owner), Some(time));
        let mut legacy_out = vec![[0.0; 2]; 60];
        legacy_restored.render(&mut legacy_out);
        assert!(legacy_out.iter().all(|frame| *frame == [0.0; 2]));
        // A pre-head-shadow wire keeps ITD but has no head-shadow fields: it
        // restores ITD with the far ear bypassing head shadow.
        let mut no_head_shadow = wire.clone();
        {
            let voice = no_head_shadow["mixer"]["voices"][0]
                .as_object_mut()
                .unwrap();
            voice.remove("head_shadow");
            voice.remove("head_shadow_side");
            voice.remove("head_shadow_state");
        }
        assert!(can_prepare(&no_head_shadow));
        let no_hs_saved =
            SceneAudioCheckpoint::from_json(&no_head_shadow.to_string(), 65_536).unwrap();
        let no_hs_restored = no_hs_saved
            .prepare(
                &target,
                |id| (id.0 == "source").then_some(fresh_owner),
                |_| Some(impulse.clone()),
                limits,
            )
            .unwrap();
        assert_eq!(no_hs_restored.source_itd(fresh_owner), Some(itd));
        assert_eq!(no_hs_restored.source_head_shadow(fresh_owner), Some(0.0));
        // A centered wire has no ITD/delay memory in the first place; stripping
        // the optional `itd` field is bit-exact legacy continuation.
        let (center_scene, center_owner, _) = build(atmosphere, Vec3::new(0.0, 0.0, -5.0));
        let mut center = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        center
            .synchronize_published(
                &crate::extract_scene_audio(&center_scene, 2).unwrap(),
                |_| Ok(7),
                |_| Ok(impulse.clone()),
            )
            .unwrap();
        assert_eq!(center.source_itd(center_owner), Some(0.0));
        assert_eq!(center.source_head_shadow(center_owner), Some(0.0));
        let mut center_prefix = vec![[0.0; 2]; 5];
        center.render(&mut center_prefix);
        assert!(center_prefix[0][0] != 0.0);
        let center_json = center
            .checkpoint(
                |node| (node == center_owner).then(|| ObjectId("source".into())),
                |_| Some("pcm-v7".into()),
                65_536,
            )
            .unwrap()
            .to_json(65_536)
            .unwrap();
        let mut center_wire: serde_json::Value = serde_json::from_str(&center_json).unwrap();
        assert_eq!(center_wire["mixer"]["voices"][0]["itd"], 0);
        assert!(center_wire["mixer"]["voices"][0].get("itd_delay").is_none());
        assert_eq!(center_wire["mixer"]["voices"][0]["head_shadow"], 0);
        assert!(
            center_wire["mixer"]["voices"][0]
                .get("head_shadow_side")
                .is_none()
        );
        assert!(
            center_wire["mixer"]["voices"][0]
                .get("head_shadow_state")
                .is_none()
        );
        center_wire["mixer"]["voices"][0]
            .as_object_mut()
            .unwrap()
            .remove("itd");
        center_wire["mixer"]["voices"][0]
            .as_object_mut()
            .unwrap()
            .remove("head_shadow");
        let (center_target, center_fresh, _) = build(atmosphere, Vec3::new(0.0, 0.0, -5.0));
        let center_legacy =
            SceneAudioCheckpoint::from_json(&center_wire.to_string(), 65_536).unwrap();
        let mut center_restored = center_legacy
            .prepare(
                &center_target,
                |id| (id.0 == "source").then_some(center_fresh),
                |_| Some(impulse.clone()),
                limits,
            )
            .unwrap();
        let mut center_a = vec![[0.0; 2]; 60];
        let mut center_b = center_a.clone();
        center.render(&mut center_a);
        center_restored.render(&mut center_b);
        assert_eq!(bits(&center_a), bits(&center_b));
        assert_eq!(
            center
                .checkpoint(
                    |node| (node == center_owner).then(|| ObjectId("source".into())),
                    |_| Some("pcm-v7".into()),
                    65_536,
                )
                .unwrap()
                .to_json(65_536)
                .unwrap(),
            center_restored
                .checkpoint(
                    |node| (node == center_fresh).then(|| ObjectId("source".into())),
                    |_| Some("pcm-v7".into()),
                    65_536,
                )
                .unwrap()
                .to_json(65_536)
                .unwrap()
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers fractional ITD + head shadow + reverb + moving source/listener + non-default atmosphere checkpoint continuation"
    )]
    fn head_shadow_fractional_itd_motion_atmosphere_reverb_checkpoint() {
        let impulse = {
            let mut frames = vec![[0.0; 2]; 4_800];
            frames[0] = [0.75, 0.75];
            Clip::new(48_000, frames).unwrap()
        };
        let atmosphere = AudioListener {
            temperature_c: 30.0,
            humidity_percent: 40.0,
            pressure_kpa: 90.0,
            ..Default::default()
        };
        let build = |position: Vec3| -> (SceneGraph, NodeId, NodeId) {
            let mut scene = SceneGraph::new(3);
            let listener = scene.spawn(None, Transform::default()).unwrap();
            scene.insert_component(listener, atmosphere).unwrap();
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: position,
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 1.0,
                        looping: false,
                        spatial: true,
                        near: 8.0,
                        far: 20.0,
                        reverb_send: 1.0,
                        ..Default::default()
                    },
                )
                .unwrap();
            let zone = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(
                    zone,
                    AudioReverb {
                        preset: None,
                        room_size: [8.0, 3.0, 10.0],
                        absorption: 0.3,
                        wet: 0.6,
                        damping: 0.5,
                        pre_delay: 0.01,
                        falloff: 0.0,
                    },
                )
                .unwrap();
            (scene, owner, listener)
        };
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 2,
            max_buses: 1,
            max_bytes: 65_536,
        };
        let bits = |frames: &[[f32; 2]]| -> Vec<u32> {
            frames
                .iter()
                .flatten()
                .map(|sample| sample.to_bits())
                .collect()
        };
        let (mut original_scene, owner, listener) = build(Vec3::new(5.0, 0.0, -5.0));
        let mut original = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&original_scene, 2).unwrap(),
                |_| Ok(7),
                |_| Ok(impulse.clone()),
            )
            .unwrap();
        let itd = original.source_itd(owner).unwrap();
        assert!(itd > 0.0);
        let head_shadow = original.source_head_shadow(owner).unwrap();
        assert!((head_shadow - 0.5).abs() < 1e-6);
        let delay = {
            let raw = (itd.abs() * 48_000.0)
                .min((voxy_audio::MAX_INTERAURAL_DELAY_SECONDS * 48_000.0).round());
            let nearest = raw.round();
            if (raw - nearest).abs() <= 1e-4 {
                nearest
            } else {
                raw
            }
        };
        let base = delay.floor() as usize;
        assert!(base > 5);
        let mut prefix = vec![[0.0; 2]; 5];
        original.render(&mut prefix);
        assert!(prefix[0][1] != 0.0);
        assert!(prefix.iter().all(|frame| frame[0] == 0.0));
        let time = original.source_time(owner).unwrap();
        let identify = |node| (node == owner).then(|| ObjectId("source".into()));
        let saved = original
            .checkpoint(identify, |_| Some("pcm-v7".into()), 65_536)
            .unwrap();
        let json = saved.to_json(65_536).unwrap();
        let wire: serde_json::Value = serde_json::from_str(&json).unwrap();
        let voice = &wire["mixer"]["voices"][0];
        assert_eq!(voice["itd"], itd.to_bits());
        assert_eq!(voice["head_shadow"], head_shadow.to_bits());
        assert_eq!(voice["head_shadow_side"], 1);
        assert!(voice["head_shadow_state"].as_u64().is_some());
        assert!(voice["itd_delay"].as_str().is_some_and(|s| !s.is_empty()));
        assert!(
            wire["mixer"]["reverb"]["state"]
                .as_str()
                .is_some_and(|s| !s.is_empty())
        );
        let (mut target, fresh_owner, target_listener) = build(Vec3::new(5.0, 0.0, -5.0));
        let saved = SceneAudioCheckpoint::from_json(&json, 65_536).unwrap();
        let mut restored = saved
            .prepare(
                &target,
                |id| (id.0 == "source").then_some(fresh_owner),
                |_| Some(impulse.clone()),
                limits,
            )
            .unwrap();
        assert_eq!(restored.source_itd(fresh_owner), Some(itd));
        assert_eq!(restored.source_head_shadow(fresh_owner), Some(head_shadow));
        assert_eq!(restored.source_time(fresh_owner), Some(time));
        let mut a = vec![[0.0; 2]; 3_000];
        let mut b = a.clone();
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(bits(&a), bits(&b));
        // The filtered far-ear fractional click and reverb tail both continue
        // bit-exactly; the far channel starts at floor(delay)-5.
        let pending = base - 5;
        assert!(a[pending][0] != 0.0);
        assert!(a[..pending].iter().all(|frame| frame[0] == 0.0));
        assert!(a[2_400..].iter().any(|frame| frame[0] != 0.0));
        assert_eq!(
            original
                .checkpoint(identify, |_| Some("pcm-v7".into()), 65_536)
                .unwrap()
                .to_json(65_536)
                .unwrap(),
            restored
                .checkpoint(
                    |node| (node == fresh_owner).then(|| ObjectId("source".into())),
                    |_| Some("pcm-v7".into()),
                    65_536,
                )
                .unwrap()
                .to_json(65_536)
                .unwrap()
        );
        // Move source and listener across the lateral axis: fractional ITD,
        // head-shadow side/strength and reverb all retune without restart and
        // continue bit-exactly from the checkpoint.
        original_scene
            .set_local(
                owner,
                Transform {
                    translation: Vec3::new(-5.0, 0.0, -5.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        original_scene
            .set_local(
                listener,
                Transform {
                    translation: Vec3::new(1.0, 0.5, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        target
            .set_local(
                fresh_owner,
                Transform {
                    translation: Vec3::new(-5.0, 0.0, -5.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        target
            .set_local(
                target_listener,
                Transform {
                    translation: Vec3::new(1.0, 0.5, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        original
            .synchronize_published_at(
                &crate::extract_scene_audio(&original_scene, 2).unwrap(),
                0.1,
                |_| Ok(7),
                |_| Ok(impulse.clone()),
            )
            .unwrap();
        restored
            .synchronize_published_at(
                &crate::extract_scene_audio(&target, 2).unwrap(),
                0.1,
                |_| Ok(7),
                |_| Ok(impulse.clone()),
            )
            .unwrap();
        let elevation_itd = crate::source_pinna_cue(
            [1.0, 0.5, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, -1.0],
            [0.0, 1.0, 0.0],
            [-5.0, 0.0, -5.0],
        )
        .map_or(0.0, |cue| cue.elevation_itd_seconds);
        let moved_itd =
            (crate::source_itd_seconds([1.0, 0.5, 0.0], [1.0, 0.0, 0.0], [-5.0, 0.0, -5.0], 30.0)
                + elevation_itd)
                .clamp(
                    -voxy_audio::MAX_INTERAURAL_DELAY_SECONDS,
                    voxy_audio::MAX_INTERAURAL_DELAY_SECONDS,
                );
        let moved_strength =
            crate::source_head_shadow_strength([1.0, 0.5, 0.0], [1.0, 0.0, 0.0], [-5.0, 0.0, -5.0]);
        assert!(moved_itd < 0.0);
        assert_eq!(
            original.source_itd(owner).unwrap().to_bits(),
            moved_itd.to_bits()
        );
        assert_eq!(
            original.source_head_shadow(owner).unwrap().to_bits(),
            moved_strength.to_bits()
        );
        assert_eq!(restored.source_itd(fresh_owner), original.source_itd(owner));
        assert_eq!(
            restored.source_head_shadow(fresh_owner),
            original.source_head_shadow(owner)
        );
        assert_eq!(
            restored.source_time(fresh_owner),
            original.source_time(owner)
        );
        for (block, frames) in [3usize, 11, 31, 0].into_iter().enumerate() {
            let mut a = vec![[0.0; 2]; frames];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(bits(&a), bits(&b), "moved block {block}");
            assert_eq!(
                original
                    .checkpoint(identify, |_| Some("pcm-v7".into()), 65_536)
                    .unwrap()
                    .to_json(65_536)
                    .unwrap(),
                restored
                    .checkpoint(
                        |node| (node == fresh_owner).then(|| ObjectId("source".into())),
                        |_| Some("pcm-v7".into()),
                        65_536,
                    )
                    .unwrap()
                    .to_json(65_536)
                    .unwrap()
            );
        }
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers one-frame click lagging-ear drain, mid-tail runtime checkpoint continuation and cursor/release equality"
    )]
    fn itd_one_frame_click_drains_and_checkpoints_mid_tail() {
        let click = Clip::new(48_000, vec![[0.75, 0.75]]).unwrap();
        let build = || -> (SceneGraph, NodeId) {
            let mut scene = SceneGraph::new(2);
            let listener = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(listener, AudioListener::default())
                .unwrap();
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::new(5.0, 0.0, -5.0),
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 1.0,
                        looping: false,
                        spatial: true,
                        near: 8.0,
                        far: 20.0,
                        reverb_send: 1.0,
                        ..Default::default()
                    },
                )
                .unwrap();
            (scene, owner)
        };
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 2,
            max_buses: 1,
            max_bytes: 65_536,
        };
        let (scene, owner) = build();
        let mut original = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&scene, 2).unwrap(),
                |_| Ok(7),
                |_| Ok(click.clone()),
            )
            .unwrap();
        let itd = original.source_itd(owner).unwrap();
        assert!(itd > 0.0);
        let delay = {
            let raw = (itd.abs() * 48_000.0)
                .min((voxy_audio::MAX_INTERAURAL_DELAY_SECONDS * 48_000.0).round());
            let nearest = raw.round();
            if (raw - nearest).abs() <= 1e-4 {
                nearest
            } else {
                raw
            }
        };
        let base = delay.floor() as usize;
        let tail = delay.ceil() as usize;
        assert!(base > 5);
        let head_shadow = original.source_head_shadow(owner).unwrap();
        assert!((head_shadow - 0.5).abs() < 1e-6);
        let mut prefix = vec![[0.0; 2]; 5];
        original.render(&mut prefix);
        // Frame 0 emits the leading right-ear click and ends the one-frame clip;
        // the left-ear click is still draining.
        assert!(prefix[0][1] != 0.0);
        assert!(prefix.iter().all(|frame| frame[0] == 0.0));
        let time = original.source_time(owner).unwrap();
        assert!((time - 1.0 / 48_000.0).abs() < 1e-9);
        let saved = original
            .checkpoint(
                |node| (node == owner).then(|| ObjectId("source".into())),
                |_| Some("pcm-v7".into()),
                65_536,
            )
            .unwrap();
        let json = saved.to_json(65_536).unwrap();
        let wire: serde_json::Value = serde_json::from_str(&json).unwrap();
        let voice = &wire["mixer"]["voices"][0];
        assert_eq!(voice["cursor"], 1);
        assert_eq!(voice["tail_frames"], tail - 4);
        assert_eq!(voice["itd"], itd.to_bits());
        assert!(voice["itd_delay"].as_str().is_some_and(|s| !s.is_empty()));
        assert_eq!(voice["head_shadow"], head_shadow.to_bits());
        assert_eq!(voice["head_shadow_side"], 1);
        assert!(voice["head_shadow_state"].as_u64().is_some());
        let (target, fresh_owner) = build();
        let saved = SceneAudioCheckpoint::from_json(&json, 65_536).unwrap();
        let mut restored = saved
            .prepare(
                &target,
                |id| (id.0 == "source").then_some(fresh_owner),
                |_| Some(click.clone()),
                limits,
            )
            .unwrap();
        assert_eq!(restored.source_itd(fresh_owner), Some(itd));
        assert_eq!(restored.source_head_shadow(fresh_owner), Some(head_shadow));
        let restored_time = restored.source_time(fresh_owner).unwrap();
        assert!((restored_time - time).abs() < 1e-9);
        let mut a = vec![[0.0; 2]; 60];
        let mut b = a.clone();
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(
            a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
        // The lagging far-left click arrives at continuation frames base-5 and
        // base-4 (floor/ceil fractional taps, head-shadow filtered); both
        // voices then drain out and release at the same frame.
        let pending = base - 5;
        assert_eq!(a[pending][0], b[pending][0]);
        assert!(a[pending][0] != 0.0);
        assert!(a[pending + 1][0] != 0.0);
        assert_eq!(a[pending][1], 0.0);
        assert!(a[..pending].iter().all(|frame| frame[0] == 0.0));
        assert_eq!(original.source_time(owner), None);
        assert_eq!(restored.source_time(fresh_owner), None);
        assert_eq!(
            original
                .checkpoint(
                    |node| (node == owner).then(|| ObjectId("source".into())),
                    |_| Some("pcm-v7".into()),
                    65_536,
                )
                .unwrap()
                .to_json(65_536)
                .unwrap(),
            restored
                .checkpoint(
                    |node| (node == fresh_owner).then(|| ObjectId("source".into())),
                    |_| Some("pcm-v7".into()),
                    65_536,
                )
                .unwrap()
                .to_json(65_536)
                .unwrap()
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers runtime looping toggle during ITD drain, checkpoint invariants, restore and continued loop continuation"
    )]
    fn itd_looping_toggle_during_drain_checkpoints_and_loops() {
        let click = Clip::new(48_000, vec![[0.75, 0.75]]).unwrap();
        let build = |looping: bool| -> (SceneGraph, NodeId) {
            let mut scene = SceneGraph::new(2);
            let listener = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(listener, AudioListener::default())
                .unwrap();
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::new(5.0, 0.0, -5.0),
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 1.0,
                        looping,
                        spatial: true,
                        near: 8.0,
                        far: 20.0,
                        reverb_send: 1.0,
                        ..Default::default()
                    },
                )
                .unwrap();
            (scene, owner)
        };
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 2,
            max_buses: 1,
            max_bytes: 65_536,
        };
        let (scene, owner) = build(false);
        let mut original = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&scene, 2).unwrap(),
                |_| Ok(7),
                |_| Ok(click.clone()),
            )
            .unwrap();
        let itd = original.source_itd(owner).unwrap();
        assert!(itd > 0.0);
        let delay = (itd * 48_000.0).round() as usize;
        assert!(delay > 1);
        // Frame 0 ends the one-frame non-looping clip and enters the ITD drain.
        original.render(&mut [[0.0; 2]; 1]);
        assert_eq!(original.source_looping(owner), Some(false));
        assert_eq!(original.source_time(owner), Some(1.0 / 48_000.0));
        // Enabling looping mid-drain restarts at cursor 0 and keeps ITD history;
        // source and mixer looping state agree and the checkpoint is restorable.
        assert!(original.set_source_looping(owner, true).unwrap());
        assert_eq!(original.source_looping(owner), Some(true));
        assert_eq!(original.source_time(owner), Some(0.0));
        assert_eq!(original.source_itd(owner), Some(itd));
        let saved = original
            .checkpoint(
                |node| (node == owner).then(|| ObjectId("source".into())),
                |_| Some("pcm-v7".into()),
                65_536,
            )
            .unwrap();
        let json = saved.to_json(65_536).unwrap();
        let wire: serde_json::Value = serde_json::from_str(&json).unwrap();
        let voice = &wire["mixer"]["voices"][0];
        assert_eq!(voice["looping"], true);
        assert_eq!(voice["cursor"], 0);
        assert!(voice.get("tail_frames").is_none());
        assert_eq!(voice["itd"], itd.to_bits());
        assert!(voice["itd_delay"].as_str().is_some_and(|s| !s.is_empty()));
        assert_eq!(wire["sources"][0]["descriptor"]["looping"], true);
        let (target, fresh_owner) = build(true);
        let saved = SceneAudioCheckpoint::from_json(&json, 65_536).unwrap();
        let mut restored = saved
            .prepare(
                &target,
                |id| (id.0 == "source").then_some(fresh_owner),
                |_| Some(click.clone()),
                limits,
            )
            .unwrap();
        assert_eq!(restored.source_looping(fresh_owner), Some(true));
        assert_eq!(restored.source_time(fresh_owner), Some(0.0));
        assert_eq!(restored.source_itd(fresh_owner), Some(itd));
        // Continued looping audio: the one-frame loop keeps emitting the lead
        // right-ear click; the lagging left ear follows the retained history.
        let mut a = vec![[0.0; 2]; 48];
        let mut b = a.clone();
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(
            a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
        assert!(a.iter().all(|frame| frame[1] != 0.0));
        assert!(a[delay - 1..].iter().all(|frame| frame[0] != 0.0));
        assert_eq!(original.source_looping(owner), Some(true));
        assert_eq!(restored.source_looping(fresh_owner), Some(true));
        assert_eq!(original.source_time(owner), Some(0.0));
        assert_eq!(restored.source_time(fresh_owner), Some(0.0));
        assert_eq!(
            original
                .checkpoint(
                    |node| (node == owner).then(|| ObjectId("source".into())),
                    |_| Some("pcm-v7".into()),
                    65_536,
                )
                .unwrap()
                .to_json(65_536)
                .unwrap(),
            restored
                .checkpoint(
                    |node| (node == fresh_owner).then(|| ObjectId("source".into())),
                    |_| Some("pcm-v7".into()),
                    65_536,
                )
                .unwrap()
                .to_json(65_536)
                .unwrap()
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers pan/blend/doppler checkpoint roundtrip, blended voice validation, continuation and tamper rejection"
    )]
    fn pan_blend_doppler_checkpoint_roundtrips_validates_and_continues() {
        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, crate::AudioListener::default())
            .unwrap();
        let descriptor = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 0.8,
            looping: true,
            spatial: true,
            near: 1.0,
            far: 20.0,
            reverb_send: 1.0,
            pan_stereo: -0.3,
            spatial_blend: Some(0.5),
            spread: 180.0,
            doppler_level: 0.5,
            ..Default::default()
        };
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(5.0, 4.0, 5.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let clip = Clip::new(
            48_000,
            (0..2048)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 440.0 / 48_000.0).sin() * 0.5;
                    [x, x]
                })
                .collect(),
        )
        .unwrap();
        let mut original = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        original
            .synchronize_at(&crate::extract_scene_audio(&scene, 1).unwrap(), 0.1, |_| {
                Ok(clip.clone())
            })
            .unwrap();
        assert_eq!(original.source_doppler_pitch(owner), Some(1.0));
        scene
            .set_local(
                owner,
                Transform {
                    translation: Vec3::new(3.0, 2.0, 3.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        original
            .synchronize_at(
                &crate::extract_scene_audio(&scene, 1).unwrap(),
                0.05,
                |_| Ok(clip.clone()),
            )
            .unwrap();
        let raw = crate::compute_doppler_pitch_shift(
            [3.0, 2.0, 3.0],
            [-40.0, -40.0, -40.0],
            [0.0; 3],
            [0.0; 3],
            343.0,
        );
        let expected_doppler = 1.0 + 0.5 * 0.5 * (raw - 1.0);
        let doppler = original.source_doppler_pitch(owner).unwrap();
        assert!((doppler - expected_doppler).abs() < 1e-6, "{doppler}");
        assert!(doppler > 1.0);
        let itd = original.source_itd(owner).unwrap();
        assert!(itd > 0.0);
        let shadow = original.source_head_shadow(owner).unwrap();
        assert!(shadow > 0.0);
        let cue = original.source_pinna_cue(owner).unwrap();
        assert!(cue.notch_depth > 0.0);
        let cutoff = original.source_lowpass(owner).unwrap();
        original.render(&mut [[0.0; 2]; 37]);
        let identify = |node: NodeId| (node == owner).then(|| ObjectId("source".into()));
        let saved = original
            .checkpoint(identify, |_| Some("pcm".into()), 65_536)
            .unwrap();
        let json = saved.to_json(65_536).unwrap();
        assert!(json.contains("\"pan_stereo\":-0.3"), "{json}");
        assert!(json.contains("\"spatial_blend\":0.5"), "{json}");
        assert!(json.contains("\"spread\":180.0"), "{json}");
        assert!(json.contains("\"doppler_level\":0.5"), "{json}");

        let mut target = SceneGraph::new(2);
        let fresh_listener = target.spawn(None, Transform::default()).unwrap();
        target
            .insert_component(fresh_listener, crate::AudioListener::default())
            .unwrap();
        let fresh_owner = target
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(3.0, 2.0, 3.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        target
            .insert_component(fresh_owner, descriptor.clone())
            .unwrap();
        let resolve = |id: &ObjectId| (id.0 == "source").then_some(fresh_owner);
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 1,
            max_buses: 1,
            max_bytes: 65_536,
        };
        let mut restored = SceneAudioCheckpoint::from_json(&json, 65_536)
            .unwrap()
            .prepare(&target, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        assert_eq!(restored.source_pan_stereo(fresh_owner), Some(-0.3));
        assert_eq!(restored.source_spatial_blend(fresh_owner), Some(Some(0.5)));
        assert_eq!(restored.source_spatial_weight(fresh_owner), Some(0.5));
        assert_eq!(restored.source_spread(fresh_owner), Some(180.0));
        assert_eq!(restored.source_doppler_level(fresh_owner), Some(0.5));
        assert_eq!(restored.source_itd(fresh_owner), Some(itd));
        assert_eq!(restored.source_head_shadow(fresh_owner), Some(shadow));
        assert_eq!(restored.source_pinna_cue(fresh_owner), Some(cue));
        assert_eq!(restored.source_lowpass(fresh_owner), Some(cutoff));
        assert_eq!(restored.source_doppler_pitch(fresh_owner), Some(doppler));
        for (block, frames) in [1usize, 7, 0, 11].into_iter().enumerate() {
            original
                .synchronize_at(
                    &crate::extract_scene_audio(&scene, 1).unwrap(),
                    0.05,
                    |_| Ok(clip.clone()),
                )
                .unwrap();
            restored
                .synchronize_at(
                    &crate::extract_scene_audio(&target, 1).unwrap(),
                    0.05,
                    |_| Ok(clip.clone()),
                )
                .unwrap();
            let mut a = vec![[0.0; 2]; frames];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "block {block}"
            );
        }

        let tamper = |mutate: &dyn Fn(&mut serde_json::Value)| {
            let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
            mutate(&mut value["sources"][0]["descriptor"]);
            let checkpoint = SceneAudioCheckpoint::from_json(&value.to_string(), 65_536).unwrap();
            assert!(
                checkpoint
                    .prepare(&target, resolve, |_| Some(clip.clone()), limits)
                    .is_err(),
                "tampered scalar descriptor wire was accepted"
            );
        };
        // A weight that no longer matches the saved blended ITD/head-shadow/
        // pinna state is rejected.
        tamper(&|descriptor| {
            descriptor["spatial_blend"] = serde_json::json!(1.0);
        });
        // Zero Doppler level expects a unit multiplier; the saved scaled
        // multiplier is nonzero.
        tamper(&|descriptor| {
            descriptor["doppler_level"] = serde_json::json!(0.0);
        });
        tamper(&|descriptor| {
            descriptor["pan_stereo"] = serde_json::json!(1.5);
        });
        tamper(&|descriptor| {
            descriptor["spread"] = serde_json::json!(361.0);
        });
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers legacy wire default restoration, flushed state and bit-exact continuation"
    )]
    fn legacy_checkpoint_wire_without_scalar_fields_restores_defaults_and_continues() {
        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, crate::AudioListener::default())
            .unwrap();
        let descriptor = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 0.8,
            looping: true,
            spatial: true,
            near: 1.0,
            far: 20.0,
            reverb_send: 1.0,
            ..Default::default()
        };
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(5.0, 0.0, 5.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let clip = Clip::new(
            48_000,
            (0..2048)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 440.0 / 48_000.0).sin() * 0.5;
                    [x, x]
                })
                .collect(),
        )
        .unwrap();
        let mut original = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        original
            .synchronize(&crate::extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        original.render(&mut [[0.0; 2]; 37]);
        let identify = |node: NodeId| (node == owner).then(|| ObjectId("source".into()));
        let saved = original
            .checkpoint(identify, |_| Some("pcm".into()), 65_536)
            .unwrap();
        let json = saved.to_json(65_536).unwrap();
        assert!(!json.contains("\"spatial_blend\""), "{json}");
        assert!(json.contains("\"pan_stereo\":0.0"), "{json}");
        assert!(json.contains("\"spread\":0.0"), "{json}");
        assert!(json.contains("\"doppler_level\":1.0"), "{json}");
        for field in [
            "rolloff_factor",
            "min_volume",
            "max_volume",
            "velocity_update_mode",
        ] {
            assert!(!json.contains(field), "{field} must be omitted: {json}");
        }
        // Strip the new fields to emulate a pre-scalar legacy wire.
        let mut legacy: serde_json::Value = serde_json::from_str(&json).unwrap();
        let source = legacy["sources"][0]["descriptor"].as_object_mut().unwrap();
        source.remove("pan_stereo");
        source.remove("spread");
        source.remove("doppler_level");
        let legacy_json = serde_json::to_string(&legacy).unwrap();
        let mut target = SceneGraph::new(2);
        let fresh_listener = target.spawn(None, Transform::default()).unwrap();
        target
            .insert_component(fresh_listener, crate::AudioListener::default())
            .unwrap();
        let fresh_owner = target
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(5.0, 0.0, 5.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        target
            .insert_component(fresh_owner, descriptor.clone())
            .unwrap();
        let resolve = |id: &ObjectId| (id.0 == "source").then_some(fresh_owner);
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 1,
            max_buses: 1,
            max_bytes: 65_536,
        };
        let mut restored = SceneAudioCheckpoint::from_json(&legacy_json, 65_536)
            .unwrap()
            .prepare(&target, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        assert_eq!(restored.source_pan_stereo(fresh_owner), Some(0.0));
        assert_eq!(restored.source_spatial_blend(fresh_owner), Some(None));
        assert_eq!(restored.source_spread(fresh_owner), Some(0.0));
        assert_eq!(restored.source_doppler_level(fresh_owner), Some(1.0));
        assert_eq!(restored.source_rolloff_factor(fresh_owner), Some(1.0));
        assert_eq!(restored.source_min_volume(fresh_owner), Some(0.0));
        assert_eq!(restored.source_max_volume(fresh_owner), Some(1.0));
        assert_eq!(
            restored.source_velocity_update_mode(fresh_owner),
            Some(AudioVelocityUpdateMode::Auto)
        );
        assert_eq!(restored.source_itd(fresh_owner), original.source_itd(owner));
        assert_eq!(
            restored.source_head_shadow(fresh_owner),
            original.source_head_shadow(owner)
        );
        assert_eq!(
            restored.source_pinna_cue(fresh_owner),
            original.source_pinna_cue(owner)
        );
        assert_eq!(
            restored.source_lowpass(fresh_owner),
            original.source_lowpass(owner)
        );
        let mut a = vec![[0.0; 2]; 256];
        let mut b = a.clone();
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(
            a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers new descriptor field serialization, bit-exact restore and tamper rejection"
    )]
    fn rolloff_factor_volume_bounds_and_velocity_mode_checkpoint_roundtrip() {
        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, crate::AudioListener::default())
            .unwrap();
        let descriptor = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 0.8,
            looping: true,
            spatial: true,
            near: 1.0,
            far: 20.0,
            reverb_send: 1.0,
            rolloff_mode: crate::AudioRolloffMode::Linear,
            rolloff_factor: 2.0,
            min_volume: 0.2,
            max_volume: 0.8,
            velocity_update_mode: AudioVelocityUpdateMode::FixedUpdate,
            ..Default::default()
        };
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(5.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(owner, descriptor.clone()).unwrap();
        let clip = Clip::new(
            48_000,
            (0..2048)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 440.0 / 48_000.0).sin() * 0.5;
                    [x, x]
                })
                .collect(),
        )
        .unwrap();
        let mut original = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        original
            .synchronize(&crate::extract_scene_audio(&scene, 1).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        original.render(&mut [[0.0; 2]; 37]);
        assert_eq!(original.source_rolloff_factor(owner), Some(2.0));
        assert_eq!(original.source_min_volume(owner), Some(0.2));
        assert_eq!(original.source_max_volume(owner), Some(0.8));
        assert_eq!(
            original.source_velocity_update_mode(owner),
            Some(AudioVelocityUpdateMode::FixedUpdate)
        );
        let identify = |node: NodeId| (node == owner).then(|| ObjectId("source".into()));
        let saved = original
            .checkpoint(identify, |_| Some("pcm".into()), 65_536)
            .unwrap();
        let json = saved.to_json(65_536).unwrap();
        for expected in [
            "\"rolloff_factor\":2.0",
            "\"min_volume\":0.2",
            "\"max_volume\":0.8",
            "\"velocity_update_mode\":\"fixed_update\"",
        ] {
            assert!(json.contains(expected), "{expected}: {json}");
        }

        let mut target = SceneGraph::new(2);
        let fresh_listener = target.spawn(None, Transform::default()).unwrap();
        target
            .insert_component(fresh_listener, crate::AudioListener::default())
            .unwrap();
        let fresh_owner = target
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(5.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        target
            .insert_component(fresh_owner, descriptor.clone())
            .unwrap();
        let resolve = |id: &ObjectId| (id.0 == "source").then_some(fresh_owner);
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 1,
            max_buses: 1,
            max_bytes: 65_536,
        };
        let mut restored = SceneAudioCheckpoint::from_json(&json, 65_536)
            .unwrap()
            .prepare(&target, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        assert_eq!(restored.source_rolloff_factor(fresh_owner), Some(2.0));
        assert_eq!(restored.source_min_volume(fresh_owner), Some(0.2));
        assert_eq!(restored.source_max_volume(fresh_owner), Some(0.8));
        assert_eq!(
            restored.source_velocity_update_mode(fresh_owner),
            Some(AudioVelocityUpdateMode::FixedUpdate)
        );
        assert_eq!(
            restored.source_rolloff_mode(fresh_owner),
            Some(crate::AudioRolloffMode::Linear)
        );
        assert_eq!(restored.source_muted(fresh_owner), Some(false));
        assert_eq!(restored.source_effective_gain(fresh_owner), Some(0.8));
        for frames in [1usize, 7, 0, 11, 256] {
            let mut a = vec![[0.0; 2]; frames];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "{frames}"
            );
        }

        // Invalid descriptor values in the wire are rejected by `prepare`.
        for (field, value) in [
            ("rolloff_factor", serde_json::json!(0.05)),
            ("rolloff_factor", serde_json::json!(f32::NAN)),
            ("min_volume", serde_json::json!(-0.1)),
            ("min_volume", serde_json::json!(0.9)),
            ("max_volume", serde_json::json!(1.1)),
        ] {
            let mut tampered: serde_json::Value = serde_json::from_str(&json).unwrap();
            tampered["sources"][0]["descriptor"][field] = value;
            let wire = tampered.to_string();
            let rejected = SceneAudioCheckpoint::from_json(&wire, 65_536)
                .and_then(|checkpoint| {
                    checkpoint.prepare(&target, resolve, |_| Some(clip.clone()), limits)
                })
                .is_err();
            assert!(rejected, "tampered {field} was accepted");
        }
        let mut bad_min_max: serde_json::Value = serde_json::from_str(&json).unwrap();
        bad_min_max["sources"][0]["descriptor"]["min_volume"] = serde_json::json!(0.9);
        bad_min_max["sources"][0]["descriptor"]["max_volume"] = serde_json::json!(0.5);
        let rejected = SceneAudioCheckpoint::from_json(&bad_min_max.to_string(), 65_536)
            .and_then(|checkpoint| {
                checkpoint.prepare(&target, resolve, |_| Some(clip.clone()), limits)
            })
            .is_err();
        assert!(rejected, "min_volume > max_volume was accepted");
        let mut bad_mode: serde_json::Value = serde_json::from_str(&json).unwrap();
        bad_mode["sources"][0]["descriptor"]["velocity_update_mode"] = serde_json::json!("fast");
        assert!(SceneAudioCheckpoint::from_json(&bad_mode.to_string(), 65_536).is_err());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers reverb zone/bypass descriptor and listener velocity mode checkpoint roundtrip, legacy defaults and tamper rejection"
    )]
    fn reverb_zone_flags_and_listener_velocity_mode_checkpoint_roundtrip() {
        let clip = Clip::new(
            48_000,
            (0..4096)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 330.0 / 48_000.0).sin() * 0.6;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let build = |mode: AudioVelocityUpdateMode| -> (SceneGraph, NodeId, NodeId) {
            let mut scene = SceneGraph::new(3);
            let listener = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(
                    listener,
                    AudioListener {
                        volume: 0.8,
                        velocity_update_mode: mode,
                        ..AudioListener::default()
                    },
                )
                .unwrap();
            let owner = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 0.8,
                        looping: true,
                        spatial: false,
                        near: 1.0,
                        far: 20.0,
                        reverb_send: 0.8,
                        reverb_zone_mix: 0.5,
                        ..Default::default()
                    },
                )
                .unwrap();
            let zone = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(
                    zone,
                    AudioReverb {
                        preset: None,
                        room_size: [8.0, 3.0, 10.0],
                        absorption: 0.3,
                        wet: 0.8,
                        damping: 0.0,
                        pre_delay: 0.0,
                        falloff: 0.0,
                    },
                )
                .unwrap();
            (scene, listener, owner)
        };
        let (scene, listener, owner) = build(AudioVelocityUpdateMode::DynamicUpdate);
        let (target, fresh_listener, fresh_owner) = build(AudioVelocityUpdateMode::DynamicUpdate);
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 2,
            max_buses: 1,
            max_bytes: 131_072,
        };
        let mut original = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        original
            .synchronize(&crate::extract_scene_audio(&scene, 2).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        original.render(&mut [[0.0; 2]; 37]);
        assert_eq!(
            original.listener_velocity_update_mode(),
            Some(AudioVelocityUpdateMode::DynamicUpdate)
        );
        assert_eq!(original.source_reverb_zone_mix(owner), Some(0.5));
        assert_eq!(original.source_effective_reverb_send(owner), Some(0.4));
        let voice = original.source_voice_id(owner).unwrap();
        assert_eq!(original.mixer.reverb_send(voice), Some(0.4));
        let identify = |node: NodeId| {
            Some(ObjectId(
                if node == listener {
                    "listener"
                } else {
                    "source"
                }
                .into(),
            ))
        };
        let saved = original
            .checkpoint(identify, |_| Some("pcm-v7".into()), 131_072)
            .unwrap();
        let json = saved.to_json(131_072).unwrap();
        let wire: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            wire["sources"][0]["descriptor"]["reverb_zone_mix"],
            serde_json::json!(0.5)
        );
        assert!(
            wire["sources"][0]["descriptor"]
                .get("bypass_reverb_zones")
                .is_none()
        );
        assert!(
            wire["sources"][0]["descriptor"]
                .get("bypass_listener_effects")
                .is_none()
        );
        assert_eq!(
            wire["listener_motion"]["velocity_update_mode"],
            serde_json::json!("dynamic_update")
        );
        assert!(
            wire["sources"][0]["descriptor"]
                .get("bypass_effects")
                .is_none()
        );
        let resolve = |id: &ObjectId| match id.0.as_str() {
            "listener" => Some(fresh_listener),
            "source" => Some(fresh_owner),
            _ => None,
        };
        let mut restored = SceneAudioCheckpoint::from_json(&json, 131_072)
            .unwrap()
            .prepare(&target, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        assert_eq!(
            restored.listener_velocity_update_mode(),
            Some(AudioVelocityUpdateMode::DynamicUpdate)
        );
        assert_eq!(restored.source_reverb_zone_mix(fresh_owner), Some(0.5));
        assert_eq!(
            restored.source_effective_reverb_send(fresh_owner),
            Some(0.4)
        );
        assert_eq!(restored.source_reverb_send(fresh_owner), Some(0.8));
        assert_eq!(
            restored.source_bypass_reverb_zones(fresh_owner),
            Some(false)
        );
        assert_eq!(
            restored.source_bypass_listener_effects(fresh_owner),
            Some(false)
        );
        let restored_voice = restored.source_voice_id(fresh_owner).unwrap();
        assert_eq!(restored.mixer.reverb_send(restored_voice), Some(0.4));
        for (block, frames) in [1usize, 7, 31, 0, 11, 256].into_iter().enumerate() {
            let mut a = vec![[0.0; 2]; frames];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "block {block}"
            );
        }
        let identify_fresh = |node: NodeId| {
            Some(ObjectId(
                if node == fresh_listener {
                    "listener"
                } else {
                    "source"
                }
                .into(),
            ))
        };
        assert_eq!(
            original
                .checkpoint(identify, |_| Some("pcm-v7".into()), 131_072)
                .unwrap()
                .to_json(131_072)
                .unwrap(),
            restored
                .checkpoint(identify_fresh, |_| Some("pcm-v7".into()), 131_072)
                .unwrap()
                .to_json(131_072)
                .unwrap()
        );

        // Bypass flags roundtrip through the checkpoint descriptor when the
        // saved voice send matches the effective zero send.
        let mut bypass_wire: serde_json::Value = serde_json::from_str(&json).unwrap();
        bypass_wire["sources"][0]["descriptor"]["bypass_reverb_zones"] = serde_json::json!(true);
        bypass_wire["sources"][0]["descriptor"]["bypass_listener_effects"] =
            serde_json::json!(true);
        bypass_wire["sources"][0]["descriptor"]["reverb_zone_mix"] = serde_json::json!(0.25);
        bypass_wire["mixer"]["voices"][0]["reverb_send"] = serde_json::json!(0.0_f32.to_bits());
        let mut bypass_restored =
            SceneAudioCheckpoint::from_json(&bypass_wire.to_string(), 131_072)
                .unwrap()
                .prepare(&target, resolve, |_| Some(clip.clone()), limits)
                .unwrap();
        assert_eq!(
            bypass_restored.source_bypass_reverb_zones(fresh_owner),
            Some(true)
        );
        assert_eq!(
            bypass_restored.source_bypass_listener_effects(fresh_owner),
            Some(true)
        );
        assert_eq!(
            bypass_restored.source_reverb_zone_mix(fresh_owner),
            Some(0.25)
        );
        assert_eq!(
            bypass_restored.source_effective_reverb_send(fresh_owner),
            Some(0.0)
        );
        let bypass_voice = bypass_restored.source_voice_id(fresh_owner).unwrap();
        assert_eq!(bypass_restored.mixer.reverb_send(bypass_voice), Some(0.0));
        let mut bypass_out = vec![[0.0; 2]; 64];
        bypass_restored.render(&mut bypass_out);
        assert!(bypass_out.iter().flatten().all(|value| value.is_finite()));

        // Legacy wire: missing reverb flags/mix restore 1.0/false/false and a
        // missing listener velocity mode restores Auto while the send continues.
        let mut legacy: serde_json::Value = serde_json::from_str(&json).unwrap();
        legacy["sources"][0]["descriptor"]["reverb_send"] = serde_json::json!(0.4);
        legacy["sources"][0]["descriptor"]
            .as_object_mut()
            .unwrap()
            .remove("reverb_zone_mix");
        legacy["listener_motion"]
            .as_object_mut()
            .unwrap()
            .remove("velocity_update_mode");
        let mut legacy_restored = SceneAudioCheckpoint::from_json(&legacy.to_string(), 131_072)
            .unwrap()
            .prepare(&target, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        assert_eq!(
            legacy_restored.listener_velocity_update_mode(),
            Some(AudioVelocityUpdateMode::Auto)
        );
        assert_eq!(
            legacy_restored.source_reverb_zone_mix(fresh_owner),
            Some(1.0)
        );
        assert_eq!(legacy_restored.source_reverb_send(fresh_owner), Some(0.4));
        assert_eq!(
            legacy_restored.source_effective_reverb_send(fresh_owner),
            Some(0.4)
        );
        assert_eq!(
            legacy_restored.source_bypass_reverb_zones(fresh_owner),
            Some(false)
        );
        assert_eq!(
            legacy_restored.source_bypass_listener_effects(fresh_owner),
            Some(false)
        );
        // Both runtimes start from the same saved checkpoint state and
        // effective send 0.4, so continuation must stay bit-exact.
        let mut control = SceneAudioCheckpoint::from_json(&json, 131_072)
            .unwrap()
            .prepare(&target, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        for frames in [1usize, 7, 31, 0, 11, 256] {
            let mut a = vec![[0.0; 2]; frames];
            let mut b = a.clone();
            control.render(&mut a);
            legacy_restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "legacy block {frames}"
            );
        }

        // Auto listener mode is omitted from the checkpoint wire.
        let (auto_scene, auto_listener, auto_owner) = build(AudioVelocityUpdateMode::Auto);
        let mut auto_runtime = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        auto_runtime
            .synchronize(&crate::extract_scene_audio(&auto_scene, 2).unwrap(), |_| {
                Ok(clip.clone())
            })
            .unwrap();
        let auto_json = auto_runtime
            .checkpoint(
                |node| {
                    Some(ObjectId(
                        if node == auto_listener {
                            "listener"
                        } else {
                            "source"
                        }
                        .into(),
                    ))
                },
                |_| Some("pcm-v7".into()),
                131_072,
            )
            .unwrap()
            .to_json(131_072)
            .unwrap();
        let auto_wire: serde_json::Value = serde_json::from_str(&auto_json).unwrap();
        assert!(
            auto_wire["listener_motion"]
                .get("velocity_update_mode")
                .is_none()
        );
        assert!(auto_wire["listener_motion"].get("position").is_some());
        assert_eq!(
            auto_runtime.listener_velocity_update_mode(),
            Some(AudioVelocityUpdateMode::Auto)
        );
        assert_eq!(
            auto_runtime.source_effective_reverb_send(auto_owner),
            Some(0.4)
        );

        // Tampered values and inconsistent effective sends are rejected.
        let can_prepare = |value: &serde_json::Value| -> bool {
            SceneAudioCheckpoint::from_json(&value.to_string(), 131_072)
                .and_then(|checkpoint| {
                    checkpoint.prepare(&target, resolve, |_| Some(clip.clone()), limits)
                })
                .is_ok()
        };
        assert!(can_prepare(&wire));
        for invalid in [serde_json::json!(1.5), serde_json::json!(-0.1)] {
            let mut bad = wire.clone();
            bad["sources"][0]["descriptor"]["reverb_zone_mix"] = invalid;
            assert!(!can_prepare(&bad), "invalid reverb_zone_mix was accepted");
        }
        let mut mismatch = wire.clone();
        mismatch["sources"][0]["descriptor"]["reverb_zone_mix"] = serde_json::json!(0.25);
        assert!(
            !can_prepare(&mismatch),
            "inconsistent descriptor/voice effective send was accepted"
        );
        let mut bogus_mode = wire.clone();
        bogus_mode["listener_motion"]["velocity_update_mode"] = serde_json::json!("fast");
        assert!(
            SceneAudioCheckpoint::from_json(&bogus_mode.to_string(), 131_072).is_err(),
            "invalid listener velocity_update_mode was accepted"
        );
        let mut bad_flag = wire.clone();
        bad_flag["sources"][0]["descriptor"]["bypass_reverb_zones"] = serde_json::json!("yes");
        assert!(
            SceneAudioCheckpoint::from_json(&bad_flag.to_string(), 131_072).is_err(),
            "non-boolean bypass flag was accepted"
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers live seek, stopped/deferred pending seeks, byte-exact restore, continuation and tamper rejection"
    )]
    fn seek_time_samples_and_pending_seek_checkpoint_roundtrip() {
        let rate = 48_000_u32;
        let samples: Vec<[f32; 2]> = (0..8)
            .map(|index| {
                let value = (index + 1) as f32 * 0.1;
                [value, -value]
            })
            .collect();
        let clip = Clip::new(rate, samples.clone()).unwrap();
        let source = |priority: u16| AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 1.0,
            looping: true,
            spatial: false,
            near: 1.0,
            far: 5.0,
            reverb_send: 1.0,
            priority,
            ..Default::default()
        };
        let mut scene = SceneGraph::new(4);
        let active = scene.spawn(None, Transform::default()).unwrap();
        let holder = scene.spawn(None, Transform::default()).unwrap();
        let deferred = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(active, source(10)).unwrap();
        scene.insert_component(holder, source(20)).unwrap();
        scene.insert_component(deferred, source(100)).unwrap();
        let snapshot = crate::extract_scene_audio(&scene, 4).unwrap();
        let mut original = SceneAudioRuntime::new(rate, 2, 1).unwrap();
        original
            .synchronize_published(&snapshot, |_| Ok(1), |_| Ok(clip.clone()))
            .unwrap();
        assert!(original.is_source_playing(active));
        assert!(original.is_source_playing(holder));
        assert_eq!(original.deferred_sources(), vec![deferred]);

        let identify = |node: NodeId| {
            Some(ObjectId(
                match node {
                    n if n == active => "active",
                    n if n == holder => "holder",
                    n if n == deferred => "deferred",
                    _ => "unknown",
                }
                .into(),
            ))
        };
        // No seek used yet: legacy JSON must not contain the optional field.
        let plain_json = original
            .checkpoint(identify, |_| Some("pcm".into()), 65_536)
            .unwrap()
            .to_json(65_536)
            .unwrap();
        assert!(!plain_json.contains("pending_seek_frame"), "{plain_json}");

        // Live seek, stopped pending seek and deferred pending seek together.
        assert!(original.set_source_time_samples(active, 3).unwrap());
        assert!(original.stop_source(holder).unwrap());
        assert!(original.set_source_time_samples(holder, 5).unwrap());
        assert!(original.set_source_time_samples(deferred, 6).unwrap());
        assert_eq!(original.source_time_samples(active), Some(3));
        assert_eq!(original.source_pending_seek_samples(holder), Some(5));
        assert_eq!(original.source_pending_seek_samples(deferred), Some(6));

        let saved = original
            .checkpoint(identify, |_| Some("pcm".into()), 65_536)
            .unwrap();
        let json = saved.to_json(65_536).unwrap();
        assert!(json.contains("\"pending_seek_frame\":5"), "{json}");
        assert!(json.contains("\"pending_seek_frame\":6"), "{json}");
        assert_eq!(
            saved
                .sources
                .iter()
                .filter(|source| source.pending_seek_frame.is_some())
                .count(),
            2
        );
        assert_eq!(
            saved
                .sources
                .iter()
                .find(|source| source.owner.0 == "active")
                .unwrap()
                .pending_seek_frame,
            None,
            "a live voice carries its cursor in the mixer wire, not as pending"
        );

        // Fresh scene graph with remapped owners.
        let mut target = SceneGraph::new(5);
        let fresh_active = target.spawn(None, Transform::default()).unwrap();
        let fresh_holder = target.spawn(None, Transform::default()).unwrap();
        let fresh_deferred = target.spawn(None, Transform::default()).unwrap();
        target.insert_component(fresh_active, source(10)).unwrap();
        target.insert_component(fresh_holder, source(20)).unwrap();
        target
            .insert_component(fresh_deferred, source(100))
            .unwrap();
        let target_snapshot = crate::extract_scene_audio(&target, 4).unwrap();
        let resolve = |id: &ObjectId| match id.0.as_str() {
            "active" => Some(fresh_active),
            "holder" => Some(fresh_holder),
            "deferred" => Some(fresh_deferred),
            _ => None,
        };
        let identify_fresh = |node: NodeId| {
            Some(ObjectId(
                match node {
                    n if n == fresh_active => "active",
                    n if n == fresh_holder => "holder",
                    n if n == fresh_deferred => "deferred",
                    _ => "unknown",
                }
                .into(),
            ))
        };
        let limits = SceneAudioCheckpointLimits {
            sample_rate: rate,
            max_sources: 2,
            max_buses: 1,
            max_bytes: 65_536,
        };
        let mut restored = SceneAudioCheckpoint::from_json(&json, 65_536)
            .unwrap()
            .prepare(&target, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        assert_eq!(restored.source_time_samples(fresh_active), Some(3));
        assert_eq!(restored.source_time_samples(fresh_holder), Some(5));
        assert_eq!(restored.source_time_samples(fresh_deferred), Some(6));
        assert_eq!(restored.source_pending_seek_samples(fresh_holder), Some(5));
        assert_eq!(
            restored.source_pending_seek_samples(fresh_deferred),
            Some(6)
        );
        assert_eq!(restored.deferred_sources(), vec![fresh_deferred]);
        let restored_json = restored
            .checkpoint(identify_fresh, |_| Some("pcm".into()), 65_536)
            .unwrap()
            .to_json(65_536)
            .unwrap();
        assert_eq!(restored_json, json);

        // The live seeked voice and pending-seek sources continue bit-exactly.
        let mut a = vec![[0.0; 2]; 12];
        let mut b = a.clone();
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(
            a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
        for (node, fresh) in [
            (active, fresh_active),
            (holder, fresh_holder),
            (deferred, fresh_deferred),
        ] {
            assert_eq!(
                original.source_time_samples(node),
                restored.source_time_samples(fresh)
            );
        }

        // Freeing the active seat admits the deferred source at its remembered
        // pending target on both runtimes.
        assert!(original.stop_source(active).unwrap());
        assert!(restored.stop_source(fresh_active).unwrap());
        original
            .synchronize_published(&snapshot, |_| Ok(1), |_| Ok(clip.clone()))
            .unwrap();
        restored
            .synchronize_published(&target_snapshot, |_| Ok(1), |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(original.source_time_samples(deferred), Some(6));
        assert_eq!(restored.source_time_samples(fresh_deferred), Some(6));
        assert_eq!(original.source_pending_seek_samples(deferred), None);
        assert_eq!(restored.source_pending_seek_samples(fresh_deferred), None);
        let mut a = vec![[0.0; 2]; 3];
        let mut b = a.clone();
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(
            a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
        assert_eq!(original.source_time_samples(deferred), Some(1));
        assert_eq!(restored.source_time_samples(fresh_deferred), Some(1));

        // A new publication revision restarts the stopped holder at its
        // checkpoint-restored pending target on both runtimes.
        original
            .synchronize_published(&snapshot, |_| Ok(2), |_| Ok(clip.clone()))
            .unwrap();
        restored
            .synchronize_published(&target_snapshot, |_| Ok(2), |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(original.source_time_samples(holder), Some(5));
        assert_eq!(restored.source_time_samples(fresh_holder), Some(5));
        let mut a = vec![[0.0; 2]; 4];
        let mut b = a.clone();
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(
            a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
        );

        // Tampered pending seeks are rejected: only voice-less sources may
        // carry one, and the frame must lie inside the resolved clip.
        let mut tampered = saved.clone();
        tampered
            .sources
            .iter_mut()
            .find(|source| source.owner.0 == "active")
            .unwrap()
            .pending_seek_frame = Some(0);
        assert!(
            tampered
                .prepare(&target, resolve, |_| Some(clip.clone()), limits)
                .is_err()
        );
        for bad in [8, u64::MAX] {
            let mut tampered = saved.clone();
            tampered
                .sources
                .iter_mut()
                .find(|source| source.owner.0 == "holder")
                .unwrap()
                .pending_seek_frame = Some(bad);
            assert!(
                tampered
                    .prepare(&target, resolve, |_| Some(clip.clone()), limits)
                    .is_err()
            );
        }
    }
}

#[cfg(test)]
mod archive_integration_tests {
    use super::*;
    use glam::Vec3;
    use voxy_assets::{
        AssetCatalog, AssetId, ImportInputs, ImportedArchiveLimits, ImportedAsset, InputError,
    };
    use voxy_audio::OCCLUSION_MUFFLE_REFERENCE_CUTOFF_HZ;
    use voxy_scene::Transform;
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn archived_publication_catalog_and_audio_continue_after_failed_reload() {
        let mut scene = SceneGraph::new(1);
        let node = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                node,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 0.5,
                    looping: true,
                    spatial: false,
                    near: 1.,
                    far: 5.,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut inputs = ImportInputs::new(1, 100);
        inputs
            .read(AssetId("tone.source".into()), |_, _| Ok(vec![1, 2, 3]))
            .unwrap();
        let imported = inputs
            .finish(
                Clip::new(48000, vec![[0.1; 2], [0.3; 2], [0.5; 2]]).unwrap(),
                |_, _| Ok(vec![1, 2, 3]),
            )
            .unwrap();
        let mut catalog = AssetCatalog::new(2, 1).unwrap();
        let id = AssetId("tone".into());
        let ticket = catalog.request(id.clone()).unwrap();
        catalog.complete(&ticket, Ok(imported)).unwrap();
        let mut audio = SceneAudioRuntime::new(48000, 1, 1).unwrap();
        let snapshot = crate::extract_scene_audio(&scene, 1).unwrap();
        crate::synchronize_audio_assets(&mut audio, &snapshot, &catalog).unwrap();
        audio.render(&mut [[0.; 2]; 7]);
        let ticket = catalog.request(id.clone()).unwrap();
        catalog
            .complete(&ticket, Err("failed reload".into()))
            .unwrap();
        let policy = ImportedArchiveLimits {
            max_inputs: 1,
            max_input_bytes: 100,
            max_archive_bytes: 4096,
        };
        let bytes = catalog
            .snapshot(&id)
            .unwrap()
            .to_checkpoint_bytes(
                |clip| {
                    clip.to_pcm_bytes()
                        .map_err(|e| InputError::Read(e.to_string()))
                },
                policy,
            )
            .unwrap();
        let saved_catalog = catalog
            .checkpoint(|_| Some("publication-1".into()))
            .unwrap();
        let loaded_catalog = saved_catalog
            .prepare(
                |_| {
                    Some(std::sync::Arc::new(
                        ImportedAsset::from_checkpoint_bytes(
                            &bytes,
                            |pcm| {
                                Clip::from_pcm_bytes(pcm, 3)
                                    .map_err(|e| InputError::Read(e.to_string()))
                            },
                            policy,
                        )
                        .unwrap(),
                    ))
                },
                2,
                1,
            )
            .unwrap();
        assert_eq!(loaded_catalog.status(&id), catalog.status(&id));
        assert_eq!(loaded_catalog.snapshot_with_revision(&id).unwrap().0, 1);
        let saved_audio = audio
            .checkpoint(
                |_| Some(ObjectId("source".into())),
                |_| Some("publication-1".into()),
                65536,
            )
            .unwrap();
        let saved_audio =
            SceneAudioCheckpoint::from_json(&saved_audio.to_json(65536).unwrap(), 65536).unwrap();
        let mut loaded = saved_audio
            .prepare(
                &scene,
                |_| Some(node),
                |_| Some(loaded_catalog.snapshot(&id).unwrap().value().clone()),
                SceneAudioCheckpointLimits {
                    sample_rate: 48000,
                    max_sources: 1,
                    max_buses: 1,
                    max_bytes: 65536,
                },
            )
            .unwrap();
        for _ in 0..120 {
            crate::synchronize_audio_assets(&mut audio, &snapshot, &catalog).unwrap();
            crate::synchronize_audio_assets(&mut loaded, &snapshot, &loaded_catalog).unwrap();
            let mut a = [[0.; 2]; 7];
            let mut b = a;
            audio.render(&mut a);
            loaded.render(&mut b);
            assert_eq!(
                a.map(|f| f.map(f32::to_bits)),
                b.map(|f| f.map(f32::to_bits))
            );
        }
    }
    #[test]
    fn checkpoint_roundtrip_preserves_seek_cursor() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: false,
                    near: 1.0,
                    far: 5.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let clip = Clip::new(48000, vec![[0.1; 2], [0.2; 2], [0.3; 2]]).unwrap();
        let mut original = SceneAudioRuntime::new(48000, 1, 1).unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&scene, 1).unwrap(),
                |_| Ok(1),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        let seconds = 2.0 / 48000.0;
        original.seek_source(owner, seconds).unwrap();
        original.set_source_pitch(owner, 2.0).unwrap();
        let identify = |n| (n == owner).then(|| ObjectId("tone".into()));
        let saved = original
            .checkpoint(identify, |_| Some("pcm-v1".into()), 65536)
            .unwrap();
        let json = saved.to_json(65536).unwrap();
        let saved = SceneAudioCheckpoint::from_json(&json, 65536).unwrap();
        let mut target = SceneGraph::new(2);
        let _padding = target.spawn(None, Transform::default()).unwrap();
        let fresh = target.spawn(None, Transform::default()).unwrap();
        target
            .insert_component(
                fresh,
                AudioSource {
                    asset: "tone".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 1.0,
                    looping: true,
                    spatial: false,
                    near: 1.0,
                    far: 5.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let resolve = |id: &ObjectId| (id.0 == "tone").then_some(fresh);
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48000,
            max_sources: 1,
            max_buses: 1,
            max_bytes: 65536,
        };
        let bytes = clip.to_pcm_bytes().unwrap();
        let restored = saved
            .prepare(
                &target,
                resolve,
                |_| Clip::from_pcm_bytes(&bytes, 3).ok(),
                limits,
            )
            .unwrap();
        assert!((restored.source_time(fresh).unwrap() - seconds).abs() < 1e-6);
        assert_eq!(restored.source_pitch(fresh), Some(2.0));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers cone checkpoint continuation, scene-owned wire, and legacy target"
    )]
    fn directional_cone_checkpoint_continues_and_is_rederived_from_scene() {
        let cone = crate::AudioCone {
            inner_cone_degrees: 30.0,
            outer_cone_degrees: 90.0,
            outer_gain: 0.25,
        };
        let build = |with_cone: bool| {
            let mut scene = SceneGraph::new(4);
            let listener = scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::new(0.0, 0.0, 2.0),
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(listener, crate::AudioListener::default())
                .unwrap();
            let owner = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 0.8,
                        looping: true,
                        spatial: true,
                        near: 1.0,
                        far: 10.0,
                        reverb_send: 1.0,
                        ..Default::default()
                    },
                )
                .unwrap();
            if with_cone {
                scene.insert_component(owner, cone).unwrap();
            }
            let wall = scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::new(0.0, 0.0, 1.0),
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    wall,
                    crate::BoxCollider {
                        half_extents: [0.5, 0.5, 0.1],
                    },
                )
                .unwrap();
            (scene, owner)
        };
        let clip = Clip::new(
            48_000,
            (0..480)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 330.0 / 48_000.0).sin() * 0.6;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let (scene, owner) = build(true);
        let mut original = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&scene, 2).unwrap(),
                |_| Ok(7),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        assert_eq!(original.source_cone_gain(owner), Some(0.25));
        assert_eq!(original.source_occlusion(owner), Some(0.5));
        assert_eq!(
            original.source_lowpass(owner),
            Some(OCCLUSION_MUFFLE_REFERENCE_CUTOFF_HZ)
        );
        original.render(&mut [[0.; 2]; 53]);
        let identify = |node| (node == owner).then(|| ObjectId("source".into()));
        let saved = original
            .checkpoint(identify, |_| Some("pcm-v7".into()), 65536)
            .unwrap();
        let json = saved.to_json(65536).unwrap();
        // Cone and source forward stay scene-owned; listener orientation is
        // part of the motion baseline used to validate/re-derive the pinna cue.
        let wire: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(wire["sources"][0].get("cone").is_none(), "{json}");
        assert!(wire["sources"][0].get("forward").is_none(), "{json}");
        assert!(wire["listener_motion"]["forward"].is_array());
        assert!(wire["listener_motion"]["up"].is_array());
        let saved = SceneAudioCheckpoint::from_json(&json, 65536).unwrap();
        let (target, fresh_owner) = build(true);
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 2,
            max_buses: 1,
            max_bytes: 65536,
        };
        let mut restored = saved
            .prepare(
                &target,
                |id| (id.0 == "source").then_some(fresh_owner),
                |_| Some(clip.clone()),
                limits,
            )
            .unwrap();
        // Derived geometry starts at unity/None until the first synchronize.
        assert_eq!(restored.source_cone_gain(fresh_owner), Some(1.0));
        assert_eq!(restored.source_occlusion(fresh_owner), Some(1.0));
        assert_eq!(
            restored.source_lowpass(fresh_owner),
            Some(OCCLUSION_MUFFLE_REFERENCE_CUTOFF_HZ)
        );
        for block in 0..120 {
            original
                .synchronize_published(
                    &crate::extract_scene_audio(&scene, 2).unwrap(),
                    |_| Ok(7),
                    |_| panic!("unchanged publication must not restart"),
                )
                .unwrap();
            restored
                .synchronize_published(
                    &crate::extract_scene_audio(&target, 2).unwrap(),
                    |_| Ok(7),
                    |_| panic!("restored publication must not restart"),
                )
                .unwrap();
            let mut a = vec![[0.; 2]; [1, 7, 0, 11][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
            assert_eq!(
                original
                    .checkpoint(identify, |_| Some("pcm-v7".into()), 65536)
                    .unwrap()
                    .to_json(65536)
                    .unwrap(),
                restored
                    .checkpoint(
                        |node| (node == fresh_owner).then(|| ObjectId("source".into())),
                        |_| Some("pcm-v7".into()),
                        65536,
                    )
                    .unwrap()
                    .to_json(65536)
                    .unwrap()
            );
        }
        assert_eq!(restored.source_cone_gain(fresh_owner), Some(0.25));
        assert_eq!(restored.source_occlusion(fresh_owner), Some(0.5));
        // A pre-cone/no-cone target keeps the old wire shape and derives full
        // sphere (1.0) after sync; saved gains already carried the last cone gain.
        let (legacy_scene, legacy_owner) = build(false);
        let mut legacy = saved
            .prepare(
                &legacy_scene,
                |id| (id.0 == "source").then_some(legacy_owner),
                |_| Some(clip.clone()),
                limits,
            )
            .unwrap();
        assert_eq!(legacy.source_cone_gain(legacy_owner), Some(1.0));
        legacy
            .synchronize_published(
                &crate::extract_scene_audio(&legacy_scene, 2).unwrap(),
                |_| Ok(7),
                |_| panic!("legacy target must not restart"),
            )
            .unwrap();
        assert_eq!(legacy.source_cone_gain(legacy_owner), Some(1.0));
        assert_eq!(legacy.source_occlusion(legacy_owner), Some(0.5));
        legacy.render(&mut [[0.; 2]; 16]);
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers voxel+static checkpoint wire, bit-exact continuation and re-derived occlusion in one fixture"
    )]
    fn voxel_occlusion_checkpoint_preserves_cutoff_and_rederives_combined_gain() {
        let build = || {
            let mut scene = SceneGraph::new(3);
            let listener = scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::new(0.5, 0.5, 0.5),
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(listener, crate::AudioListener::default())
                .unwrap();
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::new(4.5, 0.5, 4.5),
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 0.8,
                        looping: true,
                        spatial: true,
                        near: 1.0,
                        far: 10.0,
                        reverb_send: 1.0,
                        ..Default::default()
                    },
                )
                .unwrap();
            let cell = scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::new(2.5, 0.5, 2.5),
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene.insert_component(cell, crate::VoxelCell {}).unwrap();
            scene
                .insert_component(
                    cell,
                    crate::BoxCollider {
                        half_extents: [0.5; 3],
                    },
                )
                .unwrap();
            (scene, owner)
        };
        let clip = Clip::new(
            48_000,
            (0..480)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 330.0 / 48_000.0).sin() * 0.6;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let expected = 10.0_f32.powf(-crate::VOXEL_OCCLUSION_DB_PER_SOLID_VOXEL / 20.0);
        let (scene, owner) = build();
        let mut original = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&scene, 2).unwrap(),
                |_| Ok(7),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        assert!((original.source_occlusion(owner).unwrap() - expected).abs() < 1e-5);
        let cutoff = original.source_lowpass(owner).unwrap();
        original.render(&mut [[0.0; 2]; 53]);
        let identify = |node| (node == owner).then(|| ObjectId("source".into()));
        let saved = original
            .checkpoint(identify, |_| Some("pcm-v7".into()), 65_536)
            .unwrap();
        let json = saved.to_json(65_536).unwrap();
        let saved = SceneAudioCheckpoint::from_json(&json, 65_536).unwrap();
        let (target, fresh_owner) = build();
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 2,
            max_buses: 1,
            max_bytes: 65_536,
        };
        let mut restored = saved
            .prepare(
                &target,
                |id| (id.0 == "source").then_some(fresh_owner),
                |_| Some(clip.clone()),
                limits,
            )
            .unwrap();
        // Derived occlusion is scene-owned: saved gains/cutoff continue, the
        // getter reports unity and the next sync re-derives the voxel+static min.
        assert_eq!(restored.source_occlusion(fresh_owner), Some(1.0));
        assert_eq!(restored.source_lowpass(fresh_owner), Some(cutoff));
        for block in 0..80 {
            original
                .synchronize_published(
                    &crate::extract_scene_audio(&scene, 2).unwrap(),
                    |_| Ok(7),
                    |_| panic!("unchanged voxel publication must not restart"),
                )
                .unwrap();
            restored
                .synchronize_published(
                    &crate::extract_scene_audio(&target, 2).unwrap(),
                    |_| Ok(7),
                    |_| panic!("restored voxel publication must not restart"),
                )
                .unwrap();
            let mut a = vec![[0.0; 2]; [1, 7, 0, 11][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "voxel checkpoint block {block}"
            );
            assert_eq!(
                original
                    .checkpoint(identify, |_| Some("pcm-v7".into()), 65_536)
                    .unwrap()
                    .to_json(65_536)
                    .unwrap(),
                restored
                    .checkpoint(
                        |node| (node == fresh_owner).then(|| ObjectId("source".into())),
                        |_| Some("pcm-v7".into()),
                        65_536,
                    )
                    .unwrap()
                    .to_json(65_536)
                    .unwrap()
            );
        }
        assert!((restored.source_occlusion(fresh_owner).unwrap() - expected).abs() < 1e-5);
        assert_eq!(
            restored.source_lowpass(fresh_owner),
            original.source_lowpass(owner)
        );
        assert_eq!(original.source_cone_gain(owner), Some(1.0));
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers pinna wire state, continuation, front retune and geometry/tamper validation in one fixture"
    )]
    fn pinna_checkpoint_persists_state_rederives_and_rejects_geometry_tamper() {
        let build = |source_position: Vec3| {
            let mut scene = SceneGraph::new(2);
            let listener = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(listener, crate::AudioListener::default())
                .unwrap();
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: source_position,
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 0.8,
                        looping: true,
                        spatial: true,
                        near: 1.0,
                        far: 10.0,
                        reverb_send: 1.0,
                        ..Default::default()
                    },
                )
                .unwrap();
            (scene, listener, owner)
        };
        let clip = Clip::new(
            48_000,
            (0..480)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 2_400.0 / 48_000.0).sin() * 0.6;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let (mut scene, _listener, owner) = build(Vec3::new(0.0, 0.0, 5.0));
        let mut original = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&scene, 2).unwrap(),
                |_| Ok(7),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        assert_eq!(
            original.source_pinna_cutoff(owner),
            Some(voxy_audio::PINNA_REAR_CUTOFF_HZ)
        );
        original.render(&mut [[0.0; 2]; 53]);
        let identify = |node| (node == owner).then(|| ObjectId("source".into()));
        let saved = original
            .checkpoint(identify, |_| Some("pcm-v7".into()), 65_536)
            .unwrap();
        let json = saved.to_json(65_536).unwrap();
        let wire: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            wire["mixer"]["voices"][0]["pinna_cutoff_hz"],
            voxy_audio::PINNA_REAR_CUTOFF_HZ.to_bits()
        );
        assert_eq!(
            wire["mixer"]["voices"][0]["pinna_state"]
                .as_array()
                .map(Vec::len),
            Some(2)
        );
        assert!(wire["listener_motion"]["forward"].is_array());
        assert!(wire["listener_motion"]["up"].is_array());
        let saved = SceneAudioCheckpoint::from_json(&json, 65_536).unwrap();
        let (mut target, _target_listener, fresh_owner) = build(Vec3::new(0.0, 0.0, 5.0));
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 2,
            max_buses: 1,
            max_bytes: 65_536,
        };
        let mut restored = saved
            .prepare(
                &target,
                |id| (id.0 == "source").then_some(fresh_owner),
                |_| Some(clip.clone()),
                limits,
            )
            .unwrap();
        assert_eq!(
            restored.source_pinna_cutoff(fresh_owner),
            Some(voxy_audio::PINNA_REAR_CUTOFF_HZ)
        );
        for block in 0..50 {
            original
                .synchronize_published(
                    &crate::extract_scene_audio(&scene, 2).unwrap(),
                    |_| Ok(7),
                    |_| panic!("unchanged pinna publication must not restart"),
                )
                .unwrap();
            restored
                .synchronize_published(
                    &crate::extract_scene_audio(&target, 2).unwrap(),
                    |_| Ok(7),
                    |_| panic!("restored pinna publication must not restart"),
                )
                .unwrap();
            let mut a = vec![[0.0; 2]; [1, 7, 0, 11][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
            assert_eq!(
                original
                    .checkpoint(identify, |_| Some("pcm-v7".into()), 65_536)
                    .unwrap()
                    .to_json(65_536)
                    .unwrap(),
                restored
                    .checkpoint(
                        |node| (node == fresh_owner).then(|| ObjectId("source".into())),
                        |_| Some("pcm-v7".into()),
                        65_536,
                    )
                    .unwrap()
                    .to_json(65_536)
                    .unwrap()
            );
        }
        // Moving the source to the front drops the pinna cue to bypass without
        // restarting or moving the cursor; continuation/checkpoints stay equal.
        let front = Transform {
            translation: Vec3::new(0.0, 0.0, -5.0),
            ..Transform::default()
        };
        scene.set_local(owner, front).unwrap();
        target.set_local(fresh_owner, front).unwrap();
        let time = original.source_time(owner).unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&scene, 2).unwrap(),
                |_| Ok(7),
                |_| panic!("pinna front move must not restart"),
            )
            .unwrap();
        restored
            .synchronize_published(
                &crate::extract_scene_audio(&target, 2).unwrap(),
                |_| Ok(7),
                |_| panic!("restored pinna front move must not restart"),
            )
            .unwrap();
        assert_eq!(original.source_pinna_cutoff(owner), None);
        assert_eq!(restored.source_pinna_cutoff(fresh_owner), None);
        assert_eq!(original.source_time(owner), Some(time));
        assert_eq!(restored.source_time(fresh_owner), Some(time));
        for block in 0..20 {
            let mut a = vec![[0.0; 2]; [1, 7, 0, 11][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
        }
        // Geometry/presence tamper validation.
        let can_prepare = |value: &serde_json::Value| -> bool {
            SceneAudioCheckpoint::from_json(&value.to_string(), 65_536)
                .and_then(|saved| {
                    let (target, _, fresh_owner) = build(Vec3::new(0.0, 0.0, 5.0));
                    saved.prepare(
                        &target,
                        |id| (id.0 == "source").then_some(fresh_owner),
                        |_| Some(clip.clone()),
                        limits,
                    )
                })
                .is_ok()
        };
        assert!(can_prepare(&wire));
        let mut bad = wire.clone();
        bad["mixer"]["voices"][0]["pinna_cutoff_hz"] = serde_json::json!(6_000.0_f32.to_bits());
        assert!(
            !can_prepare(&bad),
            "pinna cutoff inconsistent with geometry"
        );
        let mut bad = wire.clone();
        bad["mixer"]["voices"][0]["pinna_cutoff_hz"] = serde_json::json!(f32::NAN.to_bits());
        assert!(!can_prepare(&bad), "nonfinite pinna cutoff");
        let mut bad = wire.clone();
        bad["mixer"]["voices"][0]
            .as_object_mut()
            .unwrap()
            .remove("pinna_state");
        assert!(!can_prepare(&bad), "pinna cutoff without memory");
        let mut bad = wire.clone();
        bad["sources"][0]["previous_position"] = serde_json::json!([0.0, 0.0, -5.0]);
        assert!(!can_prepare(&bad), "pinna cutoff mismatch with geometry");
        let mut bad = wire.clone();
        bad["listener_motion"]["forward"] = serde_json::json!([0.0, 0.0, 0.0]);
        assert!(!can_prepare(&bad), "degenerate listener forward");
        let mut bad = wire.clone();
        bad["listener_motion"]["up"] = serde_json::json!([0.0, 2.0, 0.0]);
        assert!(!can_prepare(&bad), "non-unit listener up");
        let mut bad = wire.clone();
        bad.as_object_mut().unwrap().remove("listener_motion");
        assert!(
            !can_prepare(&bad),
            "pinna with source baseline but no listener baseline"
        );
        // Extended-component tamper: notch depth, elevation ITD/ILD and notch
        // state must match the rear-level geometry (notch 0.9, elevation 0).
        let mut bad = wire.clone();
        bad["mixer"]["voices"][0]["pinna_notch_depth"] = serde_json::json!(0.4_f32.to_bits());
        assert!(!can_prepare(&bad), "notch depth inconsistent with geometry");
        let mut bad = wire.clone();
        bad["mixer"]["voices"][0]["pinna_elevation_itd"] =
            serde_json::json!(0.000_12_f32.to_bits());
        assert!(
            !can_prepare(&bad),
            "elevation ITD inconsistent with geometry"
        );
        let mut bad = wire.clone();
        bad["mixer"]["voices"][0]["pinna_elevation_ild"] = serde_json::json!(1.5_f32.to_bits());
        assert!(
            !can_prepare(&bad),
            "elevation ILD inconsistent with geometry"
        );
        let mut bad = wire.clone();
        {
            let voice = bad["mixer"]["voices"][0].as_object_mut().unwrap();
            voice.remove("pinna_notch_depth");
            voice.remove("pinna_notch_state");
        }
        assert!(
            !can_prepare(&bad),
            "extended wire missing the expected rear notch"
        );
        // Legacy strip: pre-pinna wires bypass the cue and remain restorable.
        let mut legacy = wire.clone();
        {
            let voice = legacy["mixer"]["voices"][0].as_object_mut().unwrap();
            voice.remove("pinna_cutoff_hz");
            voice.remove("pinna_state");
            voice.remove("pinna_notch_depth");
            voice.remove("pinna_notch_state");
            voice.remove("pinna_elevation_itd");
            voice.remove("pinna_elevation_ild");
        }
        assert!(can_prepare(&legacy));
        let legacy_restored = SceneAudioCheckpoint::from_json(&legacy.to_string(), 65_536).unwrap();
        let (legacy_target, _, legacy_owner) = build(Vec3::new(0.0, 0.0, 5.0));
        let mut legacy_restored = legacy_restored
            .prepare(
                &legacy_target,
                |id| (id.0 == "source").then_some(legacy_owner),
                |_| Some(clip.clone()),
                limits,
            )
            .unwrap();
        assert_eq!(legacy_restored.source_pinna_cutoff(legacy_owner), None);
        let mut legacy_out = [[0.0; 2]; 16];
        legacy_restored.render(&mut legacy_out);
        // Cutoff-only legacy (task-162 shape): cutoff/state remain valid but
        // notch/elevation are bypassed until the next sync; re-checkpointing
        // keeps the legacy shape.
        let mut cutoff_only = wire.clone();
        {
            let voice = cutoff_only["mixer"]["voices"][0].as_object_mut().unwrap();
            voice.remove("pinna_notch_depth");
            voice.remove("pinna_notch_state");
            voice.remove("pinna_elevation_itd");
            voice.remove("pinna_elevation_ild");
        }
        assert!(can_prepare(&cutoff_only));
        let cutoff_restored =
            SceneAudioCheckpoint::from_json(&cutoff_only.to_string(), 65_536).unwrap();
        let (cutoff_target, _, cutoff_owner) = build(Vec3::new(0.0, 0.0, 5.0));
        let mut cutoff_restored = cutoff_restored
            .prepare(
                &cutoff_target,
                |id| (id.0 == "source").then_some(cutoff_owner),
                |_| Some(clip.clone()),
                limits,
            )
            .unwrap();
        assert_eq!(
            cutoff_restored.source_pinna_cutoff(cutoff_owner),
            Some(voxy_audio::PINNA_REAR_CUTOFF_HZ)
        );
        assert_eq!(
            cutoff_restored.source_pinna_cue(cutoff_owner),
            Some(PinnaCue {
                cutoff_hz: voxy_audio::PINNA_REAR_CUTOFF_HZ,
                notch_depth: 0.0,
                elevation_itd_seconds: 0.0,
                elevation_ild_db: 0.0,
            })
        );
        let cutoff_again = cutoff_restored
            .checkpoint(
                |node| (node == cutoff_owner).then(|| ObjectId("source".into())),
                |_| Some("pcm-v7".into()),
                65_536,
            )
            .unwrap()
            .to_json(65_536)
            .unwrap();
        let cutoff_wire: serde_json::Value = serde_json::from_str(&cutoff_again).unwrap();
        assert!(
            cutoff_wire["mixer"]["voices"][0]
                .get("pinna_notch_depth")
                .is_none()
        );
        assert!(
            cutoff_wire["mixer"]["voices"][0]
                .get("pinna_elevation_itd")
                .is_none()
        );
        let mut cutoff_out = [[0.0; 2]; 16];
        cutoff_restored.render(&mut cutoff_out);
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers elevated rear+lateral pinna wire state, continuation, tamper and legacy cutoff-only restore"
    )]
    fn pinna_extended_elevation_checkpoint_persists_notch_itd_ild_and_tamper() {
        let source_position = Vec3::new(5.0, 5.0, 5.0);
        let build = |position: Vec3| {
            let mut scene = SceneGraph::new(2);
            let listener = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(listener, crate::AudioListener::default())
                .unwrap();
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: position,
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 0.8,
                        looping: true,
                        spatial: true,
                        near: 1.0,
                        far: 20.0,
                        reverb_send: 1.0,
                        ..Default::default()
                    },
                )
                .unwrap();
            (scene, owner)
        };
        let clip = Clip::new(
            48_000,
            (0..480)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 1_234.0 / 48_000.0).sin() * 0.6;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let (scene, owner) = build(source_position);
        let mut original = SceneAudioRuntime::new(48_000, 2, 1).unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&scene, 2).unwrap(),
                |_| Ok(7),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        let cue = original.source_pinna_cue(owner).unwrap();
        assert!(cue.notch_depth > 0.5);
        assert!(cue.elevation_itd_seconds > 0.0);
        assert!(cue.elevation_ild_db > 0.8);
        let horizontal_itd = crate::source_itd_seconds(
            [0.0; 3],
            [1.0, 0.0, 0.0],
            source_position.to_array(),
            voxy_audio::AIR_ABSORPTION_REFERENCE_TEMP_C,
        );
        assert!(
            original.source_itd(owner).unwrap() > horizontal_itd + 0.000_06,
            "elevation ITD should raise the lateral total"
        );
        original.render(&mut [[0.0; 2]; 31]);
        let identify = |node| (node == owner).then(|| ObjectId("source".into()));
        let saved = original
            .checkpoint(identify, |_| Some("pcm-v7".into()), 65_536)
            .unwrap();
        let json = saved.to_json(65_536).unwrap();
        let wire: serde_json::Value = serde_json::from_str(&json).unwrap();
        let voice = &wire["mixer"]["voices"][0];
        assert_eq!(voice["pinna_cutoff_hz"], cue.cutoff_hz.to_bits());
        assert_eq!(voice["pinna_notch_depth"], cue.notch_depth.to_bits());
        assert_eq!(
            voice["pinna_elevation_itd"],
            cue.elevation_itd_seconds.to_bits()
        );
        assert_eq!(voice["pinna_elevation_ild"], cue.elevation_ild_db.to_bits());
        assert!(voice["pinna_notch_state"].as_array().is_some());
        let saved = SceneAudioCheckpoint::from_json(&json, 65_536).unwrap();
        let (target, fresh_owner) = build(source_position);
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 2,
            max_buses: 1,
            max_bytes: 65_536,
        };
        let mut restored = saved
            .prepare(
                &target,
                |id| (id.0 == "source").then_some(fresh_owner),
                |_| Some(clip.clone()),
                limits,
            )
            .unwrap();
        assert_eq!(
            restored.source_pinna_cue(fresh_owner).unwrap().notch_depth,
            cue.notch_depth
        );
        assert_eq!(
            restored
                .source_pinna_cue(fresh_owner)
                .unwrap()
                .elevation_ild_db,
            cue.elevation_ild_db
        );
        for block in 0..50 {
            let mut a = vec![[0.0; 2]; [1, 7, 0, 11][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
            assert_eq!(
                original
                    .checkpoint(identify, |_| Some("pcm-v7".into()), 65_536)
                    .unwrap()
                    .to_json(65_536)
                    .unwrap(),
                restored
                    .checkpoint(
                        |node| (node == fresh_owner).then(|| ObjectId("source".into())),
                        |_| Some("pcm-v7".into()),
                        65_536,
                    )
                    .unwrap()
                    .to_json(65_536)
                    .unwrap()
            );
        }
        let can_prepare = |value: &serde_json::Value| -> bool {
            SceneAudioCheckpoint::from_json(&value.to_string(), 65_536)
                .and_then(|saved| {
                    let (target, fresh_owner) = build(source_position);
                    saved.prepare(
                        &target,
                        |id| (id.0 == "source").then_some(fresh_owner),
                        |_| Some(clip.clone()),
                        limits,
                    )
                })
                .is_ok()
        };
        assert!(can_prepare(&wire));
        let mut bad = wire.clone();
        bad["mixer"]["voices"][0]["pinna_elevation_itd"] =
            serde_json::json!((-cue.elevation_itd_seconds).to_bits());
        assert!(!can_prepare(&bad), "elevation ITD tamper");
        let mut bad = wire.clone();
        bad["mixer"]["voices"][0]["pinna_elevation_ild"] = serde_json::json!(0.0_f32.to_bits());
        assert!(!can_prepare(&bad), "elevation ILD tamper");
        let mut bad = wire.clone();
        bad["mixer"]["voices"][0]["pinna_notch_depth"] =
            serde_json::json!((cue.notch_depth * 0.5).to_bits());
        assert!(!can_prepare(&bad), "notch depth tamper");
        let mut bad = wire.clone();
        {
            let voice = bad["mixer"]["voices"][0].as_object_mut().unwrap();
            voice.remove("pinna_notch_state");
        }
        assert!(!can_prepare(&bad), "notch state tamper");
        // Legacy cutoff-only on elevated geometry: strip extended components and
        // restore the horizontal ITD only; accepted with zero notch/elevation.
        let mut legacy = wire.clone();
        {
            let voice = legacy["mixer"]["voices"][0].as_object_mut().unwrap();
            voice.remove("pinna_notch_depth");
            voice.remove("pinna_notch_state");
            voice.remove("pinna_elevation_itd");
            voice.remove("pinna_elevation_ild");
            voice["itd"] = serde_json::json!(horizontal_itd.to_bits());
        }
        assert!(can_prepare(&legacy));
        let legacy_saved = SceneAudioCheckpoint::from_json(&legacy.to_string(), 65_536).unwrap();
        let (legacy_target, legacy_owner) = build(source_position);
        let mut legacy_restored = legacy_saved
            .prepare(
                &legacy_target,
                |id| (id.0 == "source").then_some(legacy_owner),
                |_| Some(clip.clone()),
                limits,
            )
            .unwrap();
        assert_eq!(
            legacy_restored.source_pinna_cue(legacy_owner),
            Some(PinnaCue {
                cutoff_hz: cue.cutoff_hz,
                notch_depth: 0.0,
                elevation_itd_seconds: 0.0,
                elevation_ild_db: 0.0,
            })
        );
        assert_eq!(
            legacy_restored.source_itd(legacy_owner).unwrap().to_bits(),
            horizontal_itd.to_bits()
        );
        let mut out = [[0.0; 2]; 16];
        legacy_restored.render(&mut out);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers ranged checkpoint continuation, legacy absence and tampered range fields"
    )]
    fn audio_range_checkpoint_continues_legacy_absence_and_tamper() {
        let rate = 48_000_u32;
        let clip = Clip::new(
            rate,
            (0..480)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 330.0 / 48_000.0).sin() * 0.6;
                    [x, -x]
                })
                .collect(),
        )
        .unwrap();
        let bytes = clip.to_pcm_bytes().unwrap();
        let rate_seconds = 1.0 / rate as f32;
        let range = AudioRange {
            start_seconds: 48.0 * rate_seconds,
            end_seconds: 120.0 * rate_seconds,
        };
        let descriptor = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 1.0,
            looping: true,
            spatial: false,
            near: 1.0,
            far: 5.0,
            reverb_send: 1.0,
            ..Default::default()
        };
        let build_scene = |with_range: bool| -> (SceneGraph, NodeId) {
            let mut scene = SceneGraph::new(2);
            let owner = scene.spawn(None, Transform::default()).unwrap();
            scene.insert_component(owner, descriptor.clone()).unwrap();
            if with_range {
                scene.insert_component(owner, range).unwrap();
            }
            (scene, owner)
        };
        let limits = SceneAudioCheckpointLimits {
            sample_rate: rate,
            max_sources: 1,
            max_buses: 1,
            max_bytes: 65_536,
        };
        let bits = |frames: &[[f32; 2]]| -> Vec<u32> {
            frames
                .iter()
                .flatten()
                .map(|sample| sample.to_bits())
                .collect()
        };
        let (original_scene, owner) = build_scene(true);
        let mut original = SceneAudioRuntime::new(rate, 1, 1).unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&original_scene, 1).unwrap(),
                |_| Ok(7),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        original.render(&mut [[0.0; 2]; 53]);
        let identify = |node| (node == owner).then(|| ObjectId("source".into()));
        let saved = original
            .checkpoint(identify, |_| Some("pcm-v7".into()), 65_536)
            .unwrap();
        let json = saved.to_json(65_536).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            value["mixer"]["voices"][0]["range_start_frame"],
            serde_json::json!(48)
        );
        assert_eq!(
            value["mixer"]["voices"][0]["range_end_frame"],
            serde_json::json!(120)
        );
        let saved = SceneAudioCheckpoint::from_json(&json, 65_536).unwrap();
        let (target, fresh_owner) = build_scene(true);
        let resolve = |id: &ObjectId| (id.0 == "source").then_some(fresh_owner);
        let mut restored = saved
            .prepare(
                &target,
                resolve,
                |_| Clip::from_pcm_bytes(&bytes, 480).ok(),
                limits,
            )
            .unwrap();
        assert_eq!(
            restored.source_time(fresh_owner),
            original.source_time(owner)
        );
        assert_eq!(
            restored.source_playback_range(fresh_owner),
            original.source_playback_range(owner)
        );
        let identify_fresh = |node| (node == fresh_owner).then(|| ObjectId("source".into()));
        for block in 0..80 {
            original
                .synchronize_published(
                    &crate::extract_scene_audio(&original_scene, 1).unwrap(),
                    |_| Ok(7),
                    |_| panic!("unchanged ranged publication must not restart"),
                )
                .unwrap();
            restored
                .synchronize_published(
                    &crate::extract_scene_audio(&target, 1).unwrap(),
                    |_| Ok(7),
                    |_| panic!("unchanged ranged publication must not restart"),
                )
                .unwrap();
            let mut a = vec![[0.0; 2]; [1, 7, 0, 11][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(bits(&a), bits(&b), "ranged checkpoint block {block}");
            assert_eq!(
                original
                    .checkpoint(identify, |_| Some("pcm-v7".into()), 65_536)
                    .unwrap()
                    .to_json(65_536)
                    .unwrap(),
                restored
                    .checkpoint(identify_fresh, |_| Some("pcm-v7".into()), 65_536)
                    .unwrap()
                    .to_json(65_536)
                    .unwrap()
            );
        }
        // Legacy checkpoints without range fields stay byte-compatible (fields
        // omitted) and restore the exact full-clip continuation.
        let (legacy_scene, legacy_owner) = build_scene(false);
        let mut legacy = SceneAudioRuntime::new(rate, 1, 1).unwrap();
        legacy
            .synchronize_published(
                &crate::extract_scene_audio(&legacy_scene, 1).unwrap(),
                |_| Ok(7),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        legacy.render(&mut [[0.0; 2]; 53]);
        let legacy_identify = |node| (node == legacy_owner).then(|| ObjectId("source".into()));
        let legacy_saved = legacy
            .checkpoint(legacy_identify, |_| Some("pcm-v7".into()), 65_536)
            .unwrap();
        let legacy_json = legacy_saved.to_json(65_536).unwrap();
        assert!(!legacy_json.contains("range_start_frame"), "{legacy_json}");
        assert!(!legacy_json.contains("range_end_frame"), "{legacy_json}");
        let (legacy_target, legacy_fresh) = build_scene(false);
        let legacy_saved = SceneAudioCheckpoint::from_json(&legacy_json, 65_536).unwrap();
        let mut legacy_restored = legacy_saved
            .prepare(
                &legacy_target,
                |id| (id.0 == "source").then_some(legacy_fresh),
                |_| Clip::from_pcm_bytes(&bytes, 480).ok(),
                limits,
            )
            .unwrap();
        for block in 0..40 {
            legacy
                .synchronize_published(
                    &crate::extract_scene_audio(&legacy_scene, 1).unwrap(),
                    |_| Ok(7),
                    |_| panic!("unchanged legacy publication must not restart"),
                )
                .unwrap();
            legacy_restored
                .synchronize_published(
                    &crate::extract_scene_audio(&legacy_target, 1).unwrap(),
                    |_| Ok(7),
                    |_| panic!("unchanged legacy publication must not restart"),
                )
                .unwrap();
            let mut a = vec![[0.0; 2]; [1, 7, 0, 11][block % 4]];
            let mut b = a.clone();
            legacy.render(&mut a);
            legacy_restored.render(&mut b);
            assert_eq!(bits(&a), bits(&b), "legacy checkpoint block {block}");
        }
        // Tampered range fields are rejected during checkpoint restore.
        let can_prepare = |value: &serde_json::Value| -> bool {
            let Ok(saved) = SceneAudioCheckpoint::from_json(&value.to_string(), 65_536) else {
                return false;
            };
            let (target, fresh) = build_scene(true);
            saved
                .prepare(
                    &target,
                    |id| (id.0 == "source").then_some(fresh),
                    |_| Clip::from_pcm_bytes(&bytes, 480).ok(),
                    limits,
                )
                .is_ok()
        };
        assert!(can_prepare(&value));
        let mut bad = value.clone();
        bad["mixer"]["voices"][0]
            .as_object_mut()
            .unwrap()
            .remove("range_start_frame");
        assert!(!can_prepare(&bad), "half range");
        let mut bad = value.clone();
        bad["mixer"]["voices"][0]
            .as_object_mut()
            .unwrap()
            .remove("range_end_frame");
        assert!(!can_prepare(&bad), "half range");
        let mut bad = value.clone();
        bad["mixer"]["voices"][0]["range_end_frame"] = serde_json::json!(481);
        assert!(!can_prepare(&bad), "range past clip length");
        let mut bad = value.clone();
        bad["mixer"]["voices"][0]["range_start_frame"] = serde_json::json!(120);
        bad["mixer"]["voices"][0]["range_end_frame"] = serde_json::json!(48);
        assert!(!can_prepare(&bad), "reversed range");
        let mut bad = value.clone();
        bad["mixer"]["voices"][0]["cursor"] = serde_json::json!(47);
        assert!(!can_prepare(&bad), "cursor before range");
        let mut bad = value.clone();
        bad["mixer"]["voices"][0]["cursor"] = serde_json::json!(120);
        assert!(!can_prepare(&bad), "cursor at range end without drain");
        let mut bad = value.clone();
        bad["mixer"]["voices"][0]["cursor"] = serde_json::json!(121);
        assert!(!can_prepare(&bad), "cursor past range end");
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers filter checkpoint continuation, legacy stripping, parameter persistence and JSON tamper rejection"
    )]
    fn authored_filter_checkpoint_continues_legacy_restores_and_rejects_tamper() {
        use crate::audio_scene::{AudioChorusFilter, AudioEchoFilter, AudioLowPassFilter};
        let mut scene = SceneGraph::new(1);
        let source = scene.spawn(None, Transform::default()).unwrap();
        let descriptor = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 0.8,
            looping: true,
            spatial: false,
            near: 1.,
            far: 5.,
            reverb_send: 1.0,
            ..Default::default()
        };
        scene.insert_component(source, descriptor.clone()).unwrap();
        let low = AudioLowPassFilter {
            cutoff_hz: 900.0,
            resonance: 1.0,
            ..AudioLowPassFilter::default()
        };
        let echo = AudioEchoFilter {
            delay_ms: 10.0,
            decay_ratio: 0.45,
            wet_mix: 0.6,
            dry_mix: 0.9,
        };
        let chorus = AudioChorusFilter {
            delay_ms: 8.0,
            rate_hz: 1.5,
            depth: 0.35,
            wet_mix: 0.4,
            dry_mix: 0.8,
            spread_degrees: 60.0,
            ..Default::default()
        };
        scene.insert_component(source, low.clone()).unwrap();
        scene.insert_component(source, echo).unwrap();
        scene.insert_component(source, chorus).unwrap();
        let clip = Clip::new(
            48_000,
            (0..4_800)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 440.0 / 48_000.0).sin() * 0.4;
                    [x, -x * 0.5]
                })
                .collect(),
        )
        .unwrap();
        let mut original = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&scene, 1).unwrap(),
                |_| Ok(7),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        original.render(&mut [[0.0; 2]; 777]);
        let identify = |_| Some(ObjectId("src".into()));
        let saved = original
            .checkpoint(identify, |_| Some("pcm-v7".into()), 65536)
            .unwrap();
        let json = saved.to_json(65536).unwrap();
        assert!(json.contains("\"filters\""), "{json}");
        assert!(json.contains("\"low_pass\""), "{json}");
        assert!(json.contains("\"chorus\""), "{json}");
        let parsed = SceneAudioCheckpoint::from_json(&json, 65536).unwrap();
        let mut fresh = SceneGraph::new(1);
        let fresh_source = fresh.spawn(None, Transform::default()).unwrap();
        fresh.insert_component(fresh_source, descriptor).unwrap();
        fresh.insert_component(fresh_source, low.clone()).unwrap();
        fresh.insert_component(fresh_source, echo).unwrap();
        fresh.insert_component(fresh_source, chorus).unwrap();
        let resolve = |id: &ObjectId| (id.0 == "src").then_some(fresh_source);
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 1,
            max_buses: 1,
            max_bytes: 65536,
        };
        let mut restored = parsed
            .prepare(&fresh, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        assert_eq!(
            restored.source_filters(fresh_source).unwrap().low_pass,
            Some(low.settings())
        );
        assert_eq!(
            restored.source_filters(fresh_source).unwrap().echo,
            Some(echo.settings())
        );
        assert_eq!(
            restored.source_filters(fresh_source).unwrap().chorus,
            Some(chorus.settings())
        );
        let identify_fresh = |_| Some(ObjectId("src".into()));
        assert_eq!(
            restored
                .checkpoint(identify_fresh, |_| Some("pcm-v7".into()), 65536)
                .unwrap()
                .to_json(65536)
                .unwrap(),
            json
        );
        for frame in 0..120 {
            // Identical scene resyncs are filter no-ops and never restart.
            original
                .synchronize_published(
                    &crate::extract_scene_audio(&scene, 1).unwrap(),
                    |_| Ok(7),
                    |_| panic!("unchanged publication must not restart"),
                )
                .unwrap();
            restored
                .synchronize_published(
                    &crate::extract_scene_audio(&fresh, 1).unwrap(),
                    |_| Ok(7),
                    |_| panic!("unchanged publication must not restart"),
                )
                .unwrap();
            let mut a = vec![[0.; 2]; [1, 7, 0, 11][frame % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
            assert_eq!(
                original
                    .checkpoint(identify, |_| Some("pcm-v7".into()), 65536)
                    .unwrap()
                    .to_json(65536)
                    .unwrap(),
                restored
                    .checkpoint(identify_fresh, |_| Some("pcm-v7".into()), 65536)
                    .unwrap()
                    .to_json(65536)
                    .unwrap()
            );
        }
        // A legacy wire without the optional filter fields restores the bypass
        // and keeps rendering.
        let mut legacy: serde_json::Value = serde_json::from_str(&json).unwrap();
        let voice = legacy["mixer"]["voices"][0].as_object_mut().unwrap();
        assert!(voice.remove("filters").is_some());
        assert!(voice.get("filter_tail_frames").is_none());
        let legacy = SceneAudioCheckpoint::from_json(&legacy.to_string(), 65536).unwrap();
        let mut legacy_restored = legacy
            .prepare(&fresh, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        assert!(
            legacy_restored
                .source_filters(fresh_source)
                .unwrap()
                .is_bypass()
        );
        let mut legacy_out = vec![[0.0; 2]; 128];
        legacy_restored.render(&mut legacy_out);
        assert!(legacy_out.iter().flatten().all(|value| value.is_finite()));

        let tamper = |mutate: &dyn Fn(&mut serde_json::Value)| {
            let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
            mutate(&mut value["mixer"]["voices"][0]);
            let checkpoint = SceneAudioCheckpoint::from_json(&value.to_string(), 65536).unwrap();
            assert!(
                checkpoint
                    .prepare(&fresh, resolve, |_| Some(clip.clone()), limits)
                    .is_err(),
                "tampered filter wire was accepted"
            );
        };
        tamper(&|voice| voice["filters"]["low_pass"]["cutoff_hz"] = serde_json::json!(0u32));
        tamper(&|voice| {
            voice["filters"]["low_pass"]["resonance"] = serde_json::json!(f32::NAN.to_bits());
        });
        tamper(&|voice| {
            voice["filters"]["low_pass"]["state"][0][0] =
                serde_json::json!(f64::INFINITY.to_bits());
        });
        tamper(&|voice| voice["filters"]["echo"]["index"] = serde_json::json!(1_000_000u64));
        tamper(&|voice| voice["filters"]["echo"]["state"] = serde_json::json!("AAAA"));
        tamper(&|voice| {
            voice["filters"]["echo"]["delay_ms"] = serde_json::json!(f32::NAN.to_bits());
        });
        tamper(&|voice| voice["filters"]["chorus"]["phase"] = serde_json::json!(1.0_f64.to_bits()));
        tamper(&|voice| voice["filters"]["chorus"]["depth"] = serde_json::json!(2.0_f32.to_bits()));
        tamper(&|voice| {
            voice["filters"]["distortion"] =
                serde_json::json!({"distortion_level": 2.0_f32.to_bits()});
        });
        tamper(&|voice| voice["filter_tail_frames"] = serde_json::json!(1u32));
        let mut unknown: serde_json::Value = serde_json::from_str(&json).unwrap();
        unknown["mixer"]["voices"][0]["filters"]["bogus"] = serde_json::json!(true);
        assert!(SceneAudioCheckpoint::from_json(&unknown.to_string(), 65536).is_err());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers custom low-pass curve checkpoint roundtrip, continuation, legacy omission, re-derivation after restore and tamper rejection"
    )]
    fn custom_lowpass_curve_checkpoint_roundtrips_and_rejects_tamper() {
        use crate::audio_scene::{AudioListener, AudioLowPassFilter};
        let descriptor = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 0.8,
            looping: true,
            spatial: true,
            near: 1.0,
            far: 5.0,
            reverb_send: 1.0,
            ..Default::default()
        };
        let low = AudioLowPassFilter {
            cutoff_hz: 1_000.0,
            resonance: 1.5,
            custom_cutoff_curve: vec![1.0, 0.5, 0.25],
        };
        let build_scene = |filter: &AudioLowPassFilter| {
            let mut scene = SceneGraph::new(2);
            let listener = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(listener, AudioListener::default())
                .unwrap();
            let source = scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::X * 3.0,
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene.insert_component(source, descriptor.clone()).unwrap();
            scene.insert_component(source, filter.clone()).unwrap();
            (scene, source)
        };
        let (mut scene, source) = build_scene(&low);
        let (mut fresh, fresh_source) = build_scene(&low);
        let clip = Clip::new(
            48_000,
            (0..4_800)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 440.0 / 48_000.0).sin() * 0.4;
                    [x, -x * 0.5]
                })
                .collect(),
        )
        .unwrap();
        let mut original = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&scene, 1).unwrap(),
                |_| Ok(7),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        assert_eq!(original.source_lowpass(source), Some(500.0));
        original.render(&mut [[0.0; 2]; 321]);
        let identify = |_| Some(ObjectId("src".into()));
        let saved = original
            .checkpoint(identify, |_| Some("pcm-curve".into()), 65536)
            .unwrap();
        let json = saved.to_json(65536).unwrap();
        assert!(json.contains("custom_cutoff_curve"), "{json}");
        assert!(json.contains("applied_cutoff_hz"), "{json}");

        let parsed = SceneAudioCheckpoint::from_json(&json, 65536).unwrap();
        let resolve = |id: &ObjectId| (id.0 == "src").then_some(fresh_source);
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 1,
            max_buses: 1,
            max_bytes: 65536,
        };
        let mut restored = parsed
            .prepare(&fresh, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        assert_eq!(restored.source_lowpass(fresh_source), Some(500.0));
        assert_eq!(
            restored.source_filters(fresh_source),
            original.source_filters(source)
        );
        let restored_low = restored
            .source_filters(fresh_source)
            .unwrap()
            .low_pass
            .unwrap();
        assert_eq!(restored_low.cutoff_hz, 1_000.0);
        assert_eq!(restored_low.custom_cutoff_curve, vec![1.0, 0.5, 0.25]);
        assert_eq!(restored_low.applied_cutoff_hz, Some(500.0));

        // Uninterrupted continuation after restore stays bit-identical and the
        // re-saved checkpoint stays equal to the original wire.
        for block in 0..120 {
            let mut a = vec![[0.0; 2]; [1, 7, 0, 11][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "curve block {block}"
            );
        }
        let identify_fresh = |_| Some(ObjectId("src".into()));
        assert_eq!(
            original
                .checkpoint(identify, |_| Some("pcm-curve".into()), 65536)
                .unwrap()
                .to_json(65536)
                .unwrap(),
            restored
                .checkpoint(identify_fresh, |_| Some("pcm-curve".into()), 65536)
                .unwrap()
                .to_json(65536)
                .unwrap()
        );

        // The checkpoint stores the authored base cutoff alongside the resolved
        // cutoff: a local range change after restore re-derives the curve from
        // the base (far = 3 m means t = 1 -> 250 Hz, not 500 * 0.25 = 125).
        assert!(restored.set_source_range(fresh_source, 1.0, 3.0).unwrap());
        assert_eq!(restored.source_lowpass(fresh_source), Some(250.0));
        assert_eq!(
            restored
                .source_filters(fresh_source)
                .unwrap()
                .low_pass
                .unwrap()
                .applied_cutoff_hz,
            Some(250.0)
        );
        assert!(restored.set_source_range(fresh_source, 1.0, 5.0).unwrap());
        assert_eq!(restored.source_lowpass(fresh_source), Some(500.0));

        // Moving the source and resynchronizing updates the restored curve just
        // like the original runtime: 2 m is t = 0.25 -> 750 Hz.
        scene
            .set_local(
                source,
                Transform {
                    translation: Vec3::X * 2.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        fresh
            .set_local(
                fresh_source,
                Transform {
                    translation: Vec3::X * 2.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&scene, 1).unwrap(),
                |_| Ok(7),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        restored
            .synchronize_published(
                &crate::extract_scene_audio(&fresh, 1).unwrap(),
                |_| Ok(7),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        assert_eq!(original.source_lowpass(source), Some(750.0));
        assert_eq!(restored.source_lowpass(fresh_source), Some(750.0));

        // Toggling the curve off restores the legacy wire: the new optional
        // fields are omitted and the legacy checkpoint restores the constant
        // authored cutoff without any curve state.
        let legacy_low = AudioLowPassFilter {
            custom_cutoff_curve: Vec::new(),
            ..low.clone()
        };
        *scene
            .component_mut::<AudioLowPassFilter>(source)
            .unwrap()
            .unwrap() = legacy_low;
        original
            .synchronize_published(
                &crate::extract_scene_audio(&scene, 1).unwrap(),
                |_| Ok(7),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        assert!(
            original
                .source_filters(source)
                .unwrap()
                .low_pass
                .unwrap()
                .applied_cutoff_hz
                .is_none()
        );
        let legacy_json = original
            .checkpoint(identify, |_| Some("pcm-curve".into()), 65536)
            .unwrap()
            .to_json(65536)
            .unwrap();
        assert!(
            !legacy_json.contains("custom_cutoff_curve"),
            "{legacy_json}"
        );
        assert!(!legacy_json.contains("applied_cutoff_hz"), "{legacy_json}");
        let legacy_parsed = SceneAudioCheckpoint::from_json(&legacy_json, 65536).unwrap();
        let legacy_restored = legacy_parsed
            .prepare(&fresh, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        assert_eq!(
            legacy_restored.source_lowpass(fresh_source),
            original.source_lowpass(source)
        );
        assert!(
            legacy_restored
                .source_filters(fresh_source)
                .unwrap()
                .low_pass
                .unwrap()
                .applied_cutoff_hz
                .is_none()
        );

        let tamper = |mutate: &dyn Fn(&mut serde_json::Value)| {
            let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
            mutate(&mut value["mixer"]["voices"][0]["filters"]["low_pass"]);
            let checkpoint = SceneAudioCheckpoint::from_json(&value.to_string(), 65536).unwrap();
            assert!(
                checkpoint
                    .prepare(&fresh, resolve, |_| Some(clip.clone()), limits)
                    .is_err(),
                "tampered custom low-pass curve wire was accepted"
            );
        };
        tamper(&|low| {
            low["custom_cutoff_curve"] = serde_json::json!([f32::NAN.to_bits()]);
        });
        tamper(&|low| {
            low["custom_cutoff_curve"] = serde_json::json!([1.5_f32.to_bits()]);
        });
        tamper(&|low| {
            low["custom_cutoff_curve"] = serde_json::json!([(-0.1_f32).to_bits()]);
        });
        tamper(&|low| {
            low["custom_cutoff_curve"] = serde_json::json!(vec![0.5_f32.to_bits(); 33]);
        });
        tamper(&|low| {
            low["applied_cutoff_hz"] = serde_json::json!(f32::NAN.to_bits());
        });
        tamper(&|low| {
            low["applied_cutoff_hz"] = serde_json::json!(1.0_f32.to_bits());
        });
        tamper(&|low| {
            low.as_object_mut().unwrap().remove("applied_cutoff_hz");
        });
        tamper(&|low| {
            low["custom_cutoff_curve"] = serde_json::json!([]);
        });
        tamper(&|low| low["cutoff_hz"] = serde_json::json!(0u32));
        tamper(&|low| low["resonance"] = serde_json::json!(f32::NAN.to_bits()));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers reverb-filter checkpoint continuation, legacy stripping, parameter persistence and JSON tamper rejection"
    )]
    fn reverb_filter_checkpoint_continues_legacy_restores_and_rejects_tamper() {
        use crate::audio_scene::AudioReverbFilter;
        let mut scene = SceneGraph::new(1);
        let source = scene.spawn(None, Transform::default()).unwrap();
        let descriptor = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 0.8,
            looping: true,
            spatial: false,
            near: 1.,
            far: 5.,
            reverb_send: 1.0,
            ..Default::default()
        };
        scene.insert_component(source, descriptor.clone()).unwrap();
        let reverb = AudioReverbFilter {
            preset: None,
            dry_level: 0.85,
            room: 0.6,
            room_hf: 0.2,
            decay_time: 0.5,
            decay_hf_ratio: 0.8,
            reflections_level: 0.3,
            reflections_delay: 0.01,
            reverb_level: 0.4,
            reverb_delay: 0.02,
            diffusion: 0.7,
            density: 80.0,
            hf_reference: 4_000.0,
            lf_reference: 250.0,
        };
        scene.insert_component(source, reverb).unwrap();
        let clip = Clip::new(
            48_000,
            (0..4_800)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 440.0 / 48_000.0).sin() * 0.4;
                    [x, -x * 0.5]
                })
                .collect(),
        )
        .unwrap();
        let mut original = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&scene, 1).unwrap(),
                |_| Ok(7),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        original.render(&mut [[0.0; 2]; 777]);
        let identify = |_| Some(ObjectId("src".into()));
        let saved = original
            .checkpoint(identify, |_| Some("pcm-v7".into()), 131_072)
            .unwrap();
        let json = saved.to_json(131_072).unwrap();
        assert!(json.contains("\"reverb_filter\""), "{json}");
        assert!(json.contains("\"decay_time\""), "{json}");
        let parsed = SceneAudioCheckpoint::from_json(&json, 131_072).unwrap();
        let mut fresh = SceneGraph::new(1);
        let fresh_source = fresh.spawn(None, Transform::default()).unwrap();
        fresh.insert_component(fresh_source, descriptor).unwrap();
        fresh.insert_component(fresh_source, reverb).unwrap();
        let resolve = |id: &ObjectId| (id.0 == "src").then_some(fresh_source);
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 1,
            max_buses: 1,
            max_bytes: 131_072,
        };
        let mut restored = parsed
            .prepare(&fresh, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        assert_eq!(
            restored.source_reverb_filter(fresh_source),
            Some(reverb.settings())
        );
        let identify_fresh = |_| Some(ObjectId("src".into()));
        assert_eq!(
            restored
                .checkpoint(identify_fresh, |_| Some("pcm-v7".into()), 131_072)
                .unwrap()
                .to_json(131_072)
                .unwrap(),
            json
        );
        for frame in 0..120 {
            original
                .synchronize_published(
                    &crate::extract_scene_audio(&scene, 1).unwrap(),
                    |_| Ok(7),
                    |_| panic!("unchanged publication must not restart"),
                )
                .unwrap();
            restored
                .synchronize_published(
                    &crate::extract_scene_audio(&fresh, 1).unwrap(),
                    |_| Ok(7),
                    |_| panic!("unchanged publication must not restart"),
                )
                .unwrap();
            let mut a = vec![[0.; 2]; [1, 7, 0, 11][frame % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
            assert_eq!(
                original
                    .checkpoint(identify, |_| Some("pcm-v7".into()), 131_072)
                    .unwrap()
                    .to_json(131_072)
                    .unwrap(),
                restored
                    .checkpoint(identify_fresh, |_| Some("pcm-v7".into()), 131_072)
                    .unwrap()
                    .to_json(131_072)
                    .unwrap()
            );
        }

        // A legacy wire without the optional reverb_filter field restores the
        // dry bypass and keeps rendering.
        let mut legacy: serde_json::Value = serde_json::from_str(&json).unwrap();
        let filters = legacy["mixer"]["voices"][0]["filters"]
            .as_object_mut()
            .unwrap();
        assert!(filters.remove("reverb_filter").is_some());
        let legacy = SceneAudioCheckpoint::from_json(&legacy.to_string(), 131_072).unwrap();
        let mut legacy_restored = legacy
            .prepare(&fresh, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        assert!(
            legacy_restored
                .source_filters(fresh_source)
                .unwrap()
                .is_bypass()
        );
        assert!(legacy_restored.source_reverb_filter(fresh_source).is_none());
        let mut legacy_out = vec![[0.0; 2]; 128];
        legacy_restored.render(&mut legacy_out);
        assert!(legacy_out.iter().flatten().all(|value| value.is_finite()));

        let tamper = |mutate: &dyn Fn(&mut serde_json::Value)| {
            let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
            mutate(&mut value["mixer"]["voices"][0]);
            let checkpoint = SceneAudioCheckpoint::from_json(&value.to_string(), 131_072).unwrap();
            assert!(
                checkpoint
                    .prepare(&fresh, resolve, |_| Some(clip.clone()), limits)
                    .is_err(),
                "tampered reverb filter wire was accepted"
            );
        };
        tamper(&|voice| {
            voice["filters"]["reverb_filter"]["decay_time"] = serde_json::json!(f32::NAN.to_bits());
        });
        tamper(&|voice| {
            voice["filters"]["reverb_filter"]["decay_time"] = serde_json::json!(0.0_f32.to_bits());
        });
        tamper(&|voice| {
            voice["filters"]["reverb_filter"]["density"] = serde_json::json!(101.0_f32.to_bits());
        });
        tamper(&|voice| voice["filters"]["reverb_filter"]["state"] = serde_json::json!("AAAA"));
        tamper(&|voice| voice["filters"]["reverb_filter"]["state"] = serde_json::json!(""));
        tamper(&|voice| {
            voice["filters"]["reverb_filter"]["room"] = serde_json::json!(0.9_f32.to_bits());
        });
        let mut unknown: serde_json::Value = serde_json::from_str(&json).unwrap();
        unknown["mixer"]["voices"][0]["filters"]["reverb_filter"]["bogus"] =
            serde_json::json!(true);
        assert!(SceneAudioCheckpoint::from_json(&unknown.to_string(), 131_072).is_err());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers preset-effective reverb filter checkpoint wire, continuation and tamper rejection"
    )]
    fn reverb_filter_preset_checkpoint_roundtrips_effective_settings_and_rejects_tamper() {
        use crate::audio_scene::{AudioReverbFilter, AudioReverbPreset};
        let mut scene = SceneGraph::new(1);
        let source = scene.spawn(None, Transform::default()).unwrap();
        let descriptor = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 0.8,
            looping: true,
            spatial: false,
            near: 1.0,
            far: 5.0,
            reverb_send: 1.0,
            ..Default::default()
        };
        scene.insert_component(source, descriptor.clone()).unwrap();
        let cave = AudioReverbFilter::from_preset(AudioReverbPreset::Cave);
        let expected = cave.settings();
        // Misleading raw fields: the preset row wins in snapshot, runtime and
        // the checkpoint wire.
        let authored = AudioReverbFilter {
            dry_level: 0.01,
            decay_time: 0.2,
            reflections_level: 0.0,
            reverb_level: 0.0,
            ..cave
        };
        scene.insert_component(source, authored).unwrap();
        let clip = Clip::new(
            48_000,
            (0..4_800)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 440.0 / 48_000.0).sin() * 0.4;
                    [x, -x * 0.5]
                })
                .collect(),
        )
        .unwrap();
        let mut original = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        let snapshot = crate::extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(snapshot.sources[0].filters.reverb_filter, Some(expected));
        original
            .synchronize_published(&snapshot, |_| Ok(7), |_| Ok(clip.clone()))
            .unwrap();
        assert_eq!(original.source_reverb_filter(source), Some(expected));
        original.render(&mut [[0.0; 2]; 777]);
        let identify = |_| Some(ObjectId("src".into()));
        let saved = original
            .checkpoint(identify, |_| Some("pcm-v7".into()), 131_072)
            .unwrap();
        let json = saved.to_json(131_072).unwrap();
        assert!(json.contains("\"reverb_filter\""), "{json}");
        let wire: serde_json::Value = serde_json::from_str(&json).unwrap();
        for (field, bits) in [
            ("dry_level", expected.dry_level.to_bits()),
            ("room", expected.room.to_bits()),
            ("room_hf", expected.room_hf.to_bits()),
            ("decay_time", expected.decay_time.to_bits()),
            ("decay_hf_ratio", expected.decay_hf_ratio.to_bits()),
            ("reflections_level", expected.reflections_level.to_bits()),
            ("reflections_delay", expected.reflections_delay.to_bits()),
            ("reverb_level", expected.reverb_level.to_bits()),
            ("reverb_delay", expected.reverb_delay.to_bits()),
            ("diffusion", expected.diffusion.to_bits()),
            ("density", expected.density.to_bits()),
            ("hf_reference", expected.hf_reference.to_bits()),
            ("lf_reference", expected.lf_reference.to_bits()),
        ] {
            assert_eq!(
                wire["mixer"]["voices"][0]["filters"]["reverb_filter"][field],
                serde_json::json!(bits),
                "{field}"
            );
        }
        let mut fresh = SceneGraph::new(1);
        let fresh_source = fresh.spawn(None, Transform::default()).unwrap();
        fresh.insert_component(fresh_source, descriptor).unwrap();
        fresh.insert_component(fresh_source, authored).unwrap();
        assert_eq!(
            crate::extract_scene_audio(&fresh, 1).unwrap().sources[0]
                .filters
                .reverb_filter,
            Some(expected)
        );
        let resolve = |id: &ObjectId| (id.0 == "src").then_some(fresh_source);
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 1,
            max_buses: 1,
            max_bytes: 131_072,
        };
        let parsed = SceneAudioCheckpoint::from_json(&json, 131_072).unwrap();
        let mut restored = parsed
            .prepare(&fresh, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        assert_eq!(restored.source_reverb_filter(fresh_source), Some(expected));
        assert_eq!(
            restored.source_filters(fresh_source).unwrap().reverb_filter,
            Some(expected)
        );
        let identify_fresh = |_| Some(ObjectId("src".into()));
        assert_eq!(
            restored
                .checkpoint(identify_fresh, |_| Some("pcm-v7".into()), 131_072)
                .unwrap()
                .to_json(131_072)
                .unwrap(),
            json
        );
        for frame in 0..120 {
            original
                .synchronize_published(
                    &crate::extract_scene_audio(&scene, 1).unwrap(),
                    |_| Ok(7),
                    |_| panic!("unchanged publication must not restart"),
                )
                .unwrap();
            restored
                .synchronize_published(
                    &crate::extract_scene_audio(&fresh, 1).unwrap(),
                    |_| Ok(7),
                    |_| panic!("unchanged publication must not restart"),
                )
                .unwrap();
            let mut a = vec![[0.; 2]; [1, 7, 0, 11][frame % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
            assert_eq!(
                original
                    .checkpoint(identify, |_| Some("pcm-v7".into()), 131_072)
                    .unwrap()
                    .to_json(131_072)
                    .unwrap(),
                restored
                    .checkpoint(identify_fresh, |_| Some("pcm-v7".into()), 131_072)
                    .unwrap()
                    .to_json(131_072)
                    .unwrap()
            );
        }

        let tamper = |mutate: &dyn Fn(&mut serde_json::Value)| {
            let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
            mutate(&mut value["mixer"]["voices"][0]);
            let checkpoint = SceneAudioCheckpoint::from_json(&value.to_string(), 131_072).unwrap();
            assert!(
                checkpoint
                    .prepare(&fresh, resolve, |_| Some(clip.clone()), limits)
                    .is_err(),
                "tampered preset reverb filter wire was accepted"
            );
        };
        tamper(&|voice| {
            voice["filters"]["reverb_filter"]["decay_time"] = serde_json::json!(f32::NAN.to_bits());
        });
        tamper(&|voice| {
            voice["filters"]["reverb_filter"]["decay_time"] = serde_json::json!(0.0_f32.to_bits());
        });
        tamper(&|voice| {
            voice["filters"]["reverb_filter"]["decay_hf_ratio"] =
                serde_json::json!(f32::NAN.to_bits());
        });
        tamper(&|voice| {
            voice["filters"]["reverb_filter"]["density"] = serde_json::json!(101.0_f32.to_bits());
        });
        tamper(&|voice| {
            voice["filters"]["reverb_filter"]["state"] = serde_json::json!("AAAA");
        });
        tamper(&|voice| {
            voice["filters"]["reverb_filter"]["state"] = serde_json::json!("");
        });
        tamper(&|voice| {
            voice["filters"]["reverb_filter"]["room"] = serde_json::json!(0.9_f32.to_bits());
        });
        let mut unknown: serde_json::Value = serde_json::from_str(&json).unwrap();
        unknown["mixer"]["voices"][0]["filters"]["reverb_filter"]["bogus"] =
            serde_json::json!(true);
        assert!(SceneAudioCheckpoint::from_json(&unknown.to_string(), 131_072).is_err());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers draining authored-filter checkpoint wire, continuation and tail tamper rejection"
    )]
    fn authored_filter_checkpoint_preserves_drain_tail_and_rejects_tail_tamper() {
        use crate::audio_scene::{AudioEchoFilter, AudioLowPassFilter};
        let mut scene = SceneGraph::new(1);
        let source = scene.spawn(None, Transform::default()).unwrap();
        let descriptor = AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus: 0,
            gain: 1.0,
            looping: false,
            spatial: false,
            near: 1.,
            far: 5.,
            reverb_send: 1.0,
            ..Default::default()
        };
        scene.insert_component(source, descriptor.clone()).unwrap();
        let echo = AudioEchoFilter {
            delay_ms: 10.0,
            decay_ratio: 0.5,
            wet_mix: 1.0,
            dry_mix: 1.0,
        };
        scene
            .insert_component(
                source,
                AudioLowPassFilter {
                    cutoff_hz: 1_200.0,
                    resonance: 1.0,
                    ..AudioLowPassFilter::default()
                },
            )
            .unwrap();
        scene.insert_component(source, echo).unwrap();
        let mut frames = vec![[0.0; 2]; 480];
        frames[0] = [0.6, -0.4];
        let clip = Clip::new(48_000, frames).unwrap();
        let mut original = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&scene, 1).unwrap(),
                |_| Ok(3),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        let mut prefix = vec![[0.0; 2]; 500];
        original.render(&mut prefix);
        let identify = |_| Some(ObjectId("once".into()));
        let saved = original
            .checkpoint(identify, |_| Some("pcm-drain".into()), 65536)
            .unwrap();
        let json = saved.to_json(65536).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        let voice = &value["mixer"]["voices"][0];
        let tail = voice["tail_frames"].as_u64().unwrap() as u32;
        let filter_tail = voice["filter_tail_frames"].as_u64().unwrap() as u32;
        assert!(tail > 0 && tail == filter_tail, "{json}");
        assert_eq!(voice["cursor"].as_u64().unwrap(), 480);
        let mut fresh = SceneGraph::new(1);
        let fresh_source = fresh.spawn(None, Transform::default()).unwrap();
        fresh.insert_component(fresh_source, descriptor).unwrap();
        fresh.insert_component(fresh_source, echo).unwrap();
        let resolve = |id: &ObjectId| (id.0 == "once").then_some(fresh_source);
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 1,
            max_buses: 1,
            max_bytes: 65536,
        };
        let mut restored = saved
            .clone()
            .prepare(&fresh, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        for block in 0..80 {
            let mut a = vec![[0.0; 2]; [257, 31, 7, 1][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "block {block}"
            );
        }
        let mut after = [[0.0; 2]; 8];
        original.render(&mut after);
        assert_eq!(original.source_filters(fresh_source), None);
        let mut after = [[0.0; 2]; 8];
        restored.render(&mut after);
        assert_eq!(restored.source_filters(fresh_source), None);

        let tamper = |mutate: &dyn Fn(&mut serde_json::Value)| {
            let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
            mutate(&mut value["mixer"]["voices"][0]);
            let checkpoint = SceneAudioCheckpoint::from_json(&value.to_string(), 65536).unwrap();
            assert!(
                checkpoint
                    .prepare(&fresh, resolve, |_| Some(clip.clone()), limits)
                    .is_err(),
                "tampered drain wire was accepted"
            );
        };
        tamper(&|voice| {
            voice.as_object_mut().unwrap().remove("filters");
        });
        tamper(&|voice| voice["filter_tail_frames"] = serde_json::json!(tail + 1));
        tamper(&|voice| voice["tail_frames"] = serde_json::json!(1_000_000u32));
        tamper(&|voice| voice["tail_frames"] = serde_json::json!(0u32));
        tamper(&|voice| voice["cursor"] = serde_json::json!(0u64));
        tamper(&|voice| voice["looping"] = serde_json::json!(true));
        tamper(&|voice| voice["filters"]["echo"]["state"] = serde_json::json!("AAAA"));
        tamper(&|voice| voice["filter_tail_frames"] = serde_json::json!(0u32));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers listener volume/pause and extended chorus wire persistence, legacy defaults and tamper rejection"
    )]
    fn listener_volume_pause_and_extended_chorus_checkpoint_continue_and_validate() {
        use crate::audio_scene::{AudioChorusFilter, AudioListener, AudioRolloffMode};
        let build_scene = |volume: f32, pause: bool| -> (SceneGraph, NodeId, NodeId) {
            let mut scene = SceneGraph::new(2);
            let listener = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(
                    listener,
                    AudioListener {
                        volume,
                        pause,
                        ..AudioListener::default()
                    },
                )
                .unwrap();
            let source = scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::new(2.0, 0.0, 0.0),
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    source,
                    AudioSource {
                        asset: "tone".into(),
                        import_settings: None,
                        bus: 0,
                        gain: 0.9,
                        looping: true,
                        spatial: true,
                        near: 1.0,
                        far: 10.0,
                        reverb_send: 1.0,
                        pitch: 1.5,
                        rolloff_mode: AudioRolloffMode::Logarithmic,
                        priority: 4,
                        ..Default::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    source,
                    AudioChorusFilter {
                        delay_ms: 8.0,
                        rate_hz: 1.5,
                        depth: 0.35,
                        wet_mix: 0.4,
                        dry_mix: 0.8,
                        spread_degrees: 60.0,
                        feedback: 0.4,
                        wet_mix_2: 0.25,
                        wet_mix_3: 0.15,
                    },
                )
                .unwrap();
            (scene, listener, source)
        };
        let (scene, listener, source) = build_scene(1.0, false);
        let (fresh, fresh_listener, fresh_source) = build_scene(1.0, false);
        let clip = Clip::new(
            48_000,
            (0..4_800)
                .map(|i| {
                    let x = (i as f32 * std::f32::consts::TAU * 330.0 / 48_000.0).sin() * 0.4
                        + if i == 0 { 0.3 } else { 0.0 };
                    [x, -x * 0.5]
                })
                .collect(),
        )
        .unwrap();
        let mut original = SceneAudioRuntime::new(48_000, 1, 1).unwrap();
        original
            .synchronize_published(
                &crate::extract_scene_audio(&scene, 1).unwrap(),
                |_| Ok(7),
                |_| Ok(clip.clone()),
            )
            .unwrap();
        original.render(&mut vec![[0.0; 2]; 777]);
        assert!(original.set_listener_volume(0.4).unwrap());
        assert!(original.set_listener_paused(true).unwrap());
        let paused_time = original.source_time(source).unwrap();
        let identify = |node: NodeId| {
            Some(ObjectId(
                if node == listener { "listener" } else { "src" }.into(),
            ))
        };
        let saved = original
            .checkpoint(identify, |_| Some("pcm-v7".into()), 131_072)
            .unwrap();
        let json = saved.to_json(131_072).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(value["listener_motion"].get("volume").is_some(), "{json}");
        assert_eq!(value["listener_motion"]["pause"], serde_json::json!(true));
        let chorus_wire = &value["mixer"]["voices"][0]["filters"]["chorus"];
        assert!(chorus_wire.get("feedback").is_some(), "{json}");
        assert!(chorus_wire.get("wet_mix_2").is_some(), "{json}");
        assert!(chorus_wire.get("wet_mix_3").is_some(), "{json}");
        let parsed = SceneAudioCheckpoint::from_json(&json, 131_072).unwrap();
        let resolve = |id: &ObjectId| match id.0.as_str() {
            "listener" => Some(fresh_listener),
            "src" => Some(fresh_source),
            _ => None,
        };
        let limits = SceneAudioCheckpointLimits {
            sample_rate: 48_000,
            max_sources: 1,
            max_buses: 1,
            max_bytes: 131_072,
        };
        let mut restored = parsed
            .clone()
            .prepare(&fresh, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        assert_eq!(restored.listener_volume(), Some(0.4));
        assert_eq!(restored.listener_paused(), Some(true));
        assert_eq!(restored.source_time(fresh_source), Some(paused_time));
        assert_eq!(restored.source_base_pitch(fresh_source), Some(1.5));
        assert_eq!(restored.source_priority(fresh_source), Some(4));
        assert_eq!(
            restored.source_rolloff_mode(fresh_source),
            Some(crate::audio_scene::AudioRolloffMode::Logarithmic)
        );
        let mut paused_out = vec![[1.0; 2]; 128];
        original.render(&mut paused_out);
        assert!(paused_out.iter().all(|frame| *frame == [0.0; 2]));
        assert_eq!(original.source_time(source), Some(paused_time));
        let mut restored_paused = vec![[1.0; 2]; 128];
        restored.render(&mut restored_paused);
        assert!(restored_paused.iter().all(|frame| *frame == [0.0; 2]));
        assert_eq!(restored.source_time(fresh_source), Some(paused_time));

        original.set_listener_paused(false).unwrap();
        restored.set_listener_paused(false).unwrap();
        let identify_fresh = |node: NodeId| {
            Some(ObjectId(
                if node == fresh_listener {
                    "listener"
                } else {
                    "src"
                }
                .into(),
            ))
        };
        for block in 0..70 {
            let mut a = vec![[0.0; 2]; [257, 31, 7, 1][block % 4]];
            let mut b = a.clone();
            original.render(&mut a);
            restored.render(&mut b);
            assert_eq!(
                a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "listener/chorus checkpoint block {block}"
            );
        }
        assert_eq!(
            original
                .checkpoint(identify, |_| Some("pcm-v7".into()), 131_072)
                .unwrap()
                .to_json(131_072)
                .unwrap(),
            restored
                .checkpoint(identify_fresh, |_| Some("pcm-v7".into()), 131_072)
                .unwrap()
                .to_json(131_072)
                .unwrap()
        );

        // The same scene sync re-derives the authored listener fields and
        // keeps the live voices (unchanged publication identity).
        original
            .synchronize_published(
                &crate::extract_scene_audio(&scene, 1).unwrap(),
                |_| Ok(7),
                |_| panic!("unchanged publication must not restart"),
            )
            .unwrap();
        restored
            .synchronize_published(
                &crate::extract_scene_audio(&fresh, 1).unwrap(),
                |_| Ok(7),
                |_| panic!("unchanged publication must not restart"),
            )
            .unwrap();
        assert_eq!(original.listener_volume(), Some(1.0));
        assert_eq!(restored.listener_volume(), Some(1.0));
        assert_eq!(original.listener_paused(), Some(false));
        let mut a = vec![[0.0; 2]; 321];
        let mut b = a.clone();
        original.render(&mut a);
        restored.render(&mut b);
        assert_eq!(
            a.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            b.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
        );

        // Legacy wires without the optional listener fields restore volume 1.0
        // and unpaused playback; missing chorus extension fields restore the
        // exact legacy one-tap/no-feedback chain.
        let mut legacy: serde_json::Value = serde_json::from_str(&json).unwrap();
        let motion = legacy["listener_motion"].as_object_mut().unwrap();
        assert!(motion.remove("volume").is_some());
        assert!(motion.remove("pause").is_some());
        let chorus_wire = legacy["mixer"]["voices"][0]["filters"]["chorus"]
            .as_object_mut()
            .unwrap();
        assert!(chorus_wire.remove("feedback").is_some());
        assert!(chorus_wire.remove("wet_mix_2").is_some());
        assert!(chorus_wire.remove("wet_mix_3").is_some());
        let legacy = SceneAudioCheckpoint::from_json(&legacy.to_string(), 131_072).unwrap();
        let mut legacy_restored = legacy
            .prepare(&fresh, resolve, |_| Some(clip.clone()), limits)
            .unwrap();
        assert_eq!(legacy_restored.listener_volume(), Some(1.0));
        assert_eq!(legacy_restored.listener_paused(), Some(false));
        let restored_chorus = legacy_restored
            .source_filters(fresh_source)
            .unwrap()
            .chorus
            .unwrap();
        assert_eq!(restored_chorus.feedback, 0.0);
        assert_eq!(restored_chorus.wet_mix_2, 0.0);
        assert_eq!(restored_chorus.wet_mix_3, 0.0);
        let mut legacy_out = vec![[0.0; 2]; 64];
        legacy_restored.render(&mut legacy_out);
        assert!(legacy_out.iter().flatten().all(|value| value.is_finite()));

        let tamper_listener = |mutate: &dyn Fn(&mut serde_json::Value)| {
            let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
            mutate(&mut value["listener_motion"]);
            let checkpoint = SceneAudioCheckpoint::from_json(&value.to_string(), 131_072).unwrap();
            assert!(
                checkpoint
                    .prepare(&fresh, resolve, |_| Some(clip.clone()), limits)
                    .is_err(),
                "tampered listener wire was accepted"
            );
        };
        tamper_listener(&|motion| motion["volume"] = serde_json::json!(1.5_f32.to_bits()));
        tamper_listener(&|motion| {
            motion["volume"] = serde_json::json!((-0.1_f32).to_bits());
        });
        tamper_listener(&|motion| motion["volume"] = serde_json::json!(f32::NAN.to_bits()));
        let tamper_chorus = |mutate: &dyn Fn(&mut serde_json::Value)| {
            let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
            mutate(&mut value["mixer"]["voices"][0]["filters"]["chorus"]);
            let checkpoint = SceneAudioCheckpoint::from_json(&value.to_string(), 131_072).unwrap();
            assert!(
                checkpoint
                    .prepare(&fresh, resolve, |_| Some(clip.clone()), limits)
                    .is_err(),
                "tampered chorus wire was accepted"
            );
        };
        tamper_chorus(&|chorus| chorus["feedback"] = serde_json::json!(1.0_f32.to_bits()));
        tamper_chorus(&|chorus| {
            chorus["wet_mix_2"] = serde_json::json!(1.5_f32.to_bits());
        });
        tamper_chorus(&|chorus| {
            chorus["wet_mix_3"] = serde_json::json!(f32::NAN.to_bits());
        });
    }
}
