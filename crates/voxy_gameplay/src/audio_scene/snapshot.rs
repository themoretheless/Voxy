//! Validated audio snapshot descriptors used by extraction and the runtime.
//!
//! Split from `audio_scene.rs` to keep that file within the production-line
//! budget; the contents are unchanged.

use super::{
    AudioCone, AudioHrtfCue, AudioMicrophoneElement, AudioRandomContainerElement, AudioRange,
    AudioSampleProviderElement, AudioSource, AudioVelocityUpdateMode,
};
use voxy_audio::{AudioFilterSettings, atmosphere_valid};
use voxy_scene::NodeId;

#[derive(Clone, Debug, PartialEq)]
pub struct AudioSourceSnapshot {
    pub owner: NodeId,
    pub descriptor: AudioSource,
    pub active: bool,
    pub position: [f32; 3],
    /// Normalized world-space forward axis (source local `-Z`) after the source
    /// node's world transform, or `None` when the forward vector is degenerate
    /// (for example zero scale) or nonfinite. Runtime cone gain stays `1.0` when
    /// this is `None`.
    pub forward: Option<[f32; 3]>,
    /// Directional cone on the same owner, or `None` for a full sphere.
    pub cone: Option<AudioCone>,
    /// Combined occlusion gain in `[0, 1]` from scene-static raycasts and the
    /// optional voxel-world DDA, taking the minimum of the two models. `1.0` for
    /// clear line of sight, non-spatial or inactive sources, a missing listener,
    /// degenerate zero-distance, or a fallback. Active spatial sources with a
    /// listener multiply the static gain by `0.5` per blocking collider surface
    /// (four-surface `0.0625` floor) and combine it by minimum with the voxel
    /// gain (`10^(-18 * solid_voxels / 20)` for up to 32 DDA steps) when a voxel
    /// world is available. The runtime also derives its occlusion muffle
    /// low-pass cutoff from this combined gain.
    pub occlusion_gain: f32,
    /// Derived front/back + elevation pinna cutoff in Hz, or `None` for the
    /// exact level front-hemisphere/center/non-spatial/listenerless bypass.
    pub pinna_cutoff_hz: Option<f32>,
    /// Front/back spectral-notch mix depth in `[0, 0.9]` (`0.0` = bypass).
    pub pinna_notch_depth: f32,
    /// Signed elevation ITD offset in seconds (`±0.00012`), added to the
    /// horizontal Woodworth ITD; `0.0` for level/bypass geometry.
    pub pinna_elevation_itd_seconds: f32,
    /// Signed elevation ILD magnitude in dB (`±1.5`); positive attenuates the
    /// far ear, negative the near ear; `0.0` for level/bypass geometry.
    pub pinna_elevation_ild_db: f32,
    /// Per-source post-mix reverb send echoed from the descriptor.
    pub reverb_send: f32,
    /// Effective per-source post-mix reverb send applied by the runtime
    /// (`descriptor.effective_reverb_send()`): `reverb_send * reverb_zone_mix`,
    /// or `0.0` when `bypass_reverb_zones` / `bypass_listener_effects` is set.
    pub effective_reverb_send: f32,
    /// Product of the effective mixer group gains along this source's chain
    /// (including the selected snapshot's overrides), or `1.0` for legacy
    /// sources without [`AudioSource::mixer_group`]. The effective linear
    /// source gain is `descriptor.gain * mixer_gain`; muting still drives the
    /// runtime voice gain to zero without changing this product.
    pub mixer_gain: f32,
    /// Effective output bus for runtime routing: the root mixer group's `bus`
    /// when `descriptor.mixer_group` is set, otherwise the descriptor's legacy
    /// `bus`. Both the authored `descriptor.bus` and this routed bus are
    /// validated against the runtime bus count.
    pub output_bus: u16,
    /// Optional playable sub-range (`game.audio-range.v1`) attached to this
    /// source owner, in absolute clip seconds; `None` for legacy full-clip
    /// playback. Descriptor validity (finite, ordered, bounded) is enforced at
    /// extraction; the runtime additionally checks it against the resolved clip
    /// duration and clamps with the same frame-rounding rules as the mixer.
    pub range: Option<AudioRange>,
    /// Authored Unity-style source filter chain on the same owner, processed
    /// before the spatial propagation chain in the fixed order distortion →
    /// low-pass → high-pass → chorus → echo → per-voice reverb filter. Default
    /// (all `None`) is the exact legacy bypass for sources without filter
    /// components. A non-empty low-pass `custom_cutoff_curve` travels here as
    /// authored anchors with `applied_cutoff_hz: None`; the runtime resolves
    /// the distance-dependent cutoff on every synchronize.
    pub filters: AudioFilterSettings,
    /// Ordered playback asset keys. Legacy sources without a container carry
    /// exactly `[descriptor.asset]`; a same-owner
    /// `game.audio-random-container.v1` carries its authored variant list
    /// (all of which hosts must decode). Selection replaces the descriptor
    /// asset at playback time, so `descriptor.asset` is not necessarily part
    /// of this list for a container source; a provider or microphone source
    /// carries none.
    pub playback_assets: Vec<String>,
    /// Validated snapshot of the same-owner `game.audio-random-container.v1`
    /// descriptor, or `None` for legacy single-asset playback.
    pub random_container: Option<AudioRandomContainerElement>,
    /// Validated same-owner `game.audio-sample-provider.v1`, which overrides the asset.
    pub sample_provider: Option<AudioSampleProviderElement>,
    /// Validated same-owner `game.audio-microphone.v1`, which overrides the asset.
    pub microphone: Option<AudioMicrophoneElement>,
    /// HRTF direction selection from the active listener's enabled profile
    /// (`game.audio-hrtf-profile.v1`), with the raw per-ear taps: authored
    /// verbatim for nearest-only selection or blended by angular proximity
    /// when the profile sets `interpolate: true`; `None` when no listener
    /// profile matches. The cue also reports the primary direction index, the
    /// optional second direction and their weights. The runtime installs
    /// `blend_hrtf_taps(cue, spatial_weight)` only for effective spatial
    /// weight `> 0`; weight `1` uses the taps unchanged.
    pub hrtf: Option<AudioHrtfCue>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioListenerSnapshot {
    pub position: [f32; 3],
    /// Normalized listener right axis (local `+X`).
    pub right: [f32; 3],
    /// Normalized listener forward axis (local `-Z`, matching camera/glTF).
    pub forward: [f32; 3],
    /// Normalized listener up axis (local `+Y`).
    pub up: [f32; 3],
    pub temperature_c: f32,
    pub humidity_percent: f32,
    pub pressure_kpa: f32,
    /// Authored master listener volume in `[0, 1]` (default/legacy `1.0`).
    pub volume: f32,
    /// Authored listener pause (default/legacy `false`): the runtime freezes
    /// playback without losing cursors or filter/timeline state.
    pub pause: bool,
    /// Authored metadata-only listener `velocity_update_mode` (default `Auto`).
    pub velocity_update_mode: AudioVelocityUpdateMode,
}
impl AudioListenerSnapshot {
    /// Whether the carried atmosphere and listener volume are finite and
    /// within authored bounds.
    #[must_use]
    pub fn valid(&self) -> bool {
        atmosphere_valid(self.temperature_c, self.humidity_percent, self.pressure_kpa)
            && self.volume.is_finite()
            && (0.0..=1.0).contains(&self.volume)
    }
}
