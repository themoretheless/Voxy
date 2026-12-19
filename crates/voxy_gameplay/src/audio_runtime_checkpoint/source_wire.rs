//! Per-source checkpoint wire record.
//!
//! Moved out of `audio_runtime_checkpoint.rs` to keep that file within the
//! production-line budget; the fields and serde defaults are unchanged.

use super::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Source {
    pub(super) owner: ObjectId,
    pub(super) descriptor: AudioSource,
    pub(super) voice: Option<u64>,
    pub(super) revision: u64,
    /// Previous world-space position at the last successful sync (Doppler
    /// velocity baseline); absent on legacy wires.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) previous_position: Option<[f32; 3]>,
    /// Derived source velocity at the checkpoint; present iff the wire carries a
    /// new-format motion baseline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) velocity: Option<[f32; 3]>,
    /// Doppler multiplier bits at the checkpoint; legacy default is `1.0`.
    #[serde(default = "default_doppler_pitch_bits")]
    pub(super) doppler_pitch: u32,
    /// Mixer-group chain product applied to this voice (f32 bits), present iff
    /// `descriptor.mixer_group` is set; legacy ungrouped wires omit it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) mixer_gain: Option<u32>,
    /// Effective routed bus applied to this voice when grouped; present iff
    /// `descriptor.mixer_group` is set; legacy ungrouped wires omit it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) mixer_bus: Option<usize>,
    /// Monotonic source admission order used for equal-priority eviction
    /// ties. Only serialized while stealing/deferral state is active
    /// (`voice_evictions` nonzero or a deferred source exists); legacy
    /// no-steal wires omit it and derive a deterministic order on restore.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) admission_order: Option<u64>,
    /// Source is waiting for a voice after being rejected or evicted by
    /// priority admission. Only serialized when true (stealing scenarios).
    #[serde(default, skip_serializing_if = "is_false")]
    pub(super) deferred: bool,
    /// Optional playback intent for states that cannot be derived from the
    /// legacy wire (live/tombstone voice, deferred flag, `play_on_awake`).
    /// Omitted on every legacy/default wire so its JSON stays byte-identical.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) playback: Option<PlaybackWire>,
    /// Optional AudioRandomContainer state: authored container definition,
    /// selected variant index and deterministic RNG state. Absent for legacy
    /// single-asset sources so their checkpoint JSON stays byte-identical.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) container: Option<ContainerWire>,
    /// Optional procedural provider descriptor for `game.audio-sample-provider.v1`
    /// sources; omitted for legacy and asset-only sources.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) sample_provider: Option<AudioSampleProviderElement>,
    /// Optional microphone descriptor for `game.audio-microphone.v1` sources;
    /// omitted for legacy and other generated-clip sources. The live PCM ring
    /// buffer and stream revision are transient and never serialized.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) microphone: Option<AudioMicrophoneElement>,
    /// Absolute clip sample-frame pending seek remembered while the source has
    /// no live voice (capacity-deferred, stopped or completed one-shot). Only
    /// serialized when a pending seek exists, so legacy JSON stays byte-
    /// identical; the next started voice consumes it. Restore validates the
    /// frame against the resolved clip and rejects it alongside a live voice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) pending_seek_frame: Option<u64>,
}
