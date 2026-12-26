//! Listener atmosphere and mixer bus descriptors.

use serde::{Deserialize, Serialize};

use voxy_audio::{
    AIR_ABSORPTION_REFERENCE_PRESSURE_KPA, AIR_ABSORPTION_REFERENCE_RH_PCT,
    AIR_ABSORPTION_REFERENCE_TEMP_C, REVERB_MAX_DAMPING, REVERB_MAX_PRE_DELAY_SECONDS,
    REVERB_MAX_RT60_SECONDS, REVERB_MIN_RT60_SECONDS, ReverbSettings, atmosphere_valid,
    sabine_eyring_rt60,
};

use super::{
    AUDIO_CONE_DEFAULT_INNER_DEGREES, AUDIO_CONE_DEFAULT_OUTER_DEGREES,
    AUDIO_CONE_DEFAULT_OUTER_GAIN, AUDIO_REVERB_MAX_ABSORPTION, AUDIO_REVERB_MAX_FALLOFF_M,
    AUDIO_REVERB_MAX_ROOM_M, AUDIO_REVERB_MIN_ABSORPTION, AUDIO_REVERB_MIN_ROOM_M,
    AUDIO_ROLLOFF_CUSTOM_CURVE_MAX_ANCHORS, AUDIO_SOURCE_DOPPLER_LEVEL_MAX,
    AUDIO_SOURCE_DOPPLER_LEVEL_MIN, AUDIO_SOURCE_PAN_STEREO_MAX, AUDIO_SOURCE_PAN_STEREO_MIN,
    AUDIO_SOURCE_PITCH_MAX, AUDIO_SOURCE_PITCH_MIN, AUDIO_SOURCE_PRIORITY_DEFAULT,
    AUDIO_SOURCE_PRIORITY_MAX, AUDIO_SOURCE_ROLLOFF_FACTOR_MAX, AUDIO_SOURCE_ROLLOFF_FACTOR_MIN,
    AUDIO_SOURCE_SPATIAL_BLEND_MAX, AUDIO_SOURCE_SPATIAL_BLEND_MIN, AUDIO_SOURCE_SPREAD_MAX,
    AUDIO_SOURCE_SPREAD_MIN,
};

/// Authored atmospheric conditions at the active listener.
///
/// `temperature_c` is in `-50..=60 °C`, `humidity_percent` in `0..=100 %`, and
/// `pressure_kpa` in `50..=110 kPa`; defaults are `20 °C`, `50 %`, and
/// `101.325 kPa`, which match the historical fixed ISO 9613-1 reference
/// conditions bit-exactly. Legacy scene JSON missing these fields deserializes
/// the defaults. Atmosphere is scene-owned: it is re-derived from the active
/// listener on every sync and is not serialized in audio checkpoints.
///
/// It parameterizes the 4 kHz air-absorption anchor of
/// [`voxy_audio::air_absorption_lowpass_cutoff_hz_at`]. At that anchor (and
/// 101.325 kPa unless noted): 10 % relative humidity raises absorption versus
/// 50 % and 90 % lowers it; 110 kPa raises absorption and 80 kPa lowers it
/// versus the reference pressure. Temperature is non-monotonic over the full
/// `-50..=60 °C` range at 50 % RH — absorption peaks near 0 °C, drops to a
/// minimum near 30 °C, then rises again toward 60 °C — so 0 °C raises and 40 °C
/// slightly lowers the 4 kHz anchor versus 20 °C. The full frequency dependence
/// follows ISO 9613-1. It also drives [`atmospheric_speed_of_sound_m_s`] for
/// Doppler, which increases monotonically with temperature.
///
/// `volume` is the listener master gain in `0..=1` (legacy/default `1.0`,
/// applied to the final mixed output by the runtime; `1.0` is an exact bypass)
/// and `pause` freezes runtime playback without advancing cursors or filter
/// state (legacy/default `false`). Both travel in the audio snapshot; scene
/// JSON missing them deserializes the legacy defaults.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioListener {
    /// Ambient temperature in °C (`-50..=60`, legacy/default `20`).
    #[serde(default = "default_listener_temperature_c")]
    pub temperature_c: f32,
    /// Relative humidity in percent (`0..=100`, legacy/default `50`).
    #[serde(default = "default_listener_humidity_percent")]
    pub humidity_percent: f32,
    /// Atmospheric pressure in kPa (`50..=110`, legacy/default `101.325`).
    #[serde(default = "default_listener_pressure_kpa")]
    pub pressure_kpa: f32,
    /// Master listener volume in `0..=1` (legacy/default `1.0`).
    #[serde(default = "default_listener_volume")]
    pub volume: f32,
    /// Listener pause flag (legacy/default `false`).
    #[serde(default)]
    pub pause: bool,
    /// Unity `velocityUpdateMode` metadata: `auto` (default), `fixed_update`
    /// or `dynamic_update` (aliases `fixed`/`dynamic`). Voxy has no separate
    /// fixed/dynamic update phases, so this is metadata only like
    /// [`AudioSource::velocity_update_mode`]: Doppler velocity is derived from
    /// positions on every elapsed-time sync for every mode. Validated,
    /// checkpointed and exposed via
    /// [`crate::SceneAudioRuntime::listener_velocity_update_mode`].
    #[serde(default, skip_serializing_if = "is_auto_velocity_update_mode")]
    pub velocity_update_mode: AudioVelocityUpdateMode,
}
fn default_listener_temperature_c() -> f32 {
    AIR_ABSORPTION_REFERENCE_TEMP_C
}
fn default_listener_humidity_percent() -> f32 {
    AIR_ABSORPTION_REFERENCE_RH_PCT
}
fn default_listener_pressure_kpa() -> f32 {
    AIR_ABSORPTION_REFERENCE_PRESSURE_KPA
}
fn default_listener_volume() -> f32 {
    1.0
}
impl Default for AudioListener {
    fn default() -> Self {
        Self {
            temperature_c: default_listener_temperature_c(),
            humidity_percent: default_listener_humidity_percent(),
            pressure_kpa: default_listener_pressure_kpa(),
            volume: default_listener_volume(),
            pause: false,
            velocity_update_mode: AudioVelocityUpdateMode::Auto,
        }
    }
}
impl AudioListener {
    /// Whether the atmosphere and volume values are finite and within authored
    /// bounds.
    #[must_use]
    pub fn valid(&self) -> bool {
        atmosphere_valid(self.temperature_c, self.humidity_percent, self.pressure_kpa)
            && self.volume.is_finite()
            && (0.0..=1.0).contains(&self.volume)
    }
}
/// A scene-owned gain for one mixer bus. Only one active owner may set a bus.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioBus {
    pub bus: u16,
    pub gain: f32,
}
impl AudioBus {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.bus < 16 && self.gain.is_finite() && (0.0..=1.0).contains(&self.gain)
    }
}

/// Authored distance-attenuation curve for a spatial [`AudioSource`].
///
/// `Legacy` (the serde default, also accepted as `"windowed"`) and `Linear`
/// both use Unity's linear windowed formula
/// `clamp01((far - distance) / (far - near))`: unity inside `near`, zero beyond
/// `far`. Keeping `Legacy` as the default preserves the exact historical
/// scene output. `Logarithmic` uses Unity's `near / distance` curve: unity at
/// or inside `near` and falling as `near / distance` beyond it without a `far`
/// cutoff (a zero `near` is silent beyond a coincident listener). `Custom`
/// samples the authored [`AudioSource::rolloff_custom_curve`] linearly over
/// normalized distance `t = clamp((distance - near) / (far - near), 0, 1)`;
/// anchors are uniform and the endpoints hold (`t = 0` reads the first anchor
/// and `t = 1` the last, including beyond `far`). The source `far` bound
/// remains authored and validated for all modes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioRolloffMode {
    /// Exact historical linear-windowed attenuation (`clamp01((far-d)/(far-near))`).
    #[default]
    #[serde(alias = "windowed")]
    Legacy,
    /// Unity Linear Rolloff: `clamp01((far - d) / (far - near))`.
    Linear,
    /// Unity Logarithmic Rolloff: `near / d` (`1` at or inside `near`).
    Logarithmic,
    /// Unity Custom Rolloff: linear sample of [`AudioSource::rolloff_custom_curve`]
    /// at `t = clamp((distance - near) / (far - near), 0, 1)`; endpoints hold.
    Custom,
}
impl AudioRolloffMode {
    /// Base distance attenuation factor in `[0, 1]` for a valid source range
    /// and a finite nonnegative `distance_m` with the legacy curve
    /// (`rolloff_factor == 1.0`). Invalid arguments defensively return `0`
    /// rather than a nonfinite gain. `Custom` has no curve through this helper
    /// and defensively returns `0`; use
    /// [`Self::attenuation_with_rolloff_factor_and_curve`] or
    /// [`AudioSource::distance_attenuation`] for custom curves.
    #[must_use]
    pub fn attenuation(self, distance_m: f64, near: f32, far: f32) -> f64 {
        self.attenuation_with_rolloff_factor(distance_m, near, far, 1.0)
    }

    /// Distance attenuation with the authored [`AudioSource::rolloff_factor`]
    /// power-law exponent: `base(distance)^rolloff_factor`.
    ///
    /// `Legacy` and `Linear` use the windowed linear base
    /// `clamp01((far - d) / (far - near))`; `Logarithmic` is `1` at or inside
    /// `near` and `near / d` beyond it. A factor above `1` steepens the fade
    /// and below `1` flattens it; `1.0` returns the base curve bit-exactly.
    /// Authored validation bounds the factor to `0.1..=10.0` via
    /// [`AudioSource::valid`]; nonfinite/nonpositive factors and invalid
    /// geometry defensively return `0.0`. `Custom` requires a curve and
    /// therefore defensively returns `0.0` through this curve-less helper.
    #[must_use]
    pub fn attenuation_with_rolloff_factor(
        self,
        distance_m: f64,
        near: f32,
        far: f32,
        rolloff_factor: f32,
    ) -> f64 {
        self.attenuation_with_rolloff_factor_and_curve(distance_m, near, far, rolloff_factor, &[])
    }

    /// Distance attenuation with the authored rolloff factor and a custom
    /// curve.
    ///
    /// `Legacy`, `Linear` and `Logarithmic` ignore `custom_curve` bit-for-bit
    /// and match [`Self::attenuation_with_rolloff_factor`]. For `Custom` the
    /// base is the `custom_curve` sample at normalized distance
    /// `t = clamp((distance_m - near) / (far - near), 0, 1)`: anchors are
    /// uniformly spaced, linearly interpolated and endpoints hold outside
    /// `0..=1`; one anchor is a constant curve. The sampled base is the
    /// distance attenuation and is raised to `rolloff_factor` like the other
    /// modes (`1.0` returns the base bit-exactly). A custom curve must contain
    /// `1..=32` finite anchors in `0..=1`; invalid geometry, factors or curves
    /// defensively return `0.0`. Clamping to `min_volume`/`max_volume` happens
    /// afterwards in [`AudioSource::distance_attenuation`].
    #[must_use]
    pub fn attenuation_with_rolloff_factor_and_curve(
        self,
        distance_m: f64,
        near: f32,
        far: f32,
        rolloff_factor: f32,
        custom_curve: &[f32],
    ) -> f64 {
        if !rolloff_factor.is_finite()
            || rolloff_factor <= 0.0
            || !distance_m.is_finite()
            || distance_m < 0.0
            || !near.is_finite()
            || !far.is_finite()
            || near < 0.0
            || far <= near
        {
            return 0.0;
        }
        let base = match self {
            Self::Legacy | Self::Linear => {
                ((f64::from(far) - distance_m) / f64::from(far - near)).clamp(0.0, 1.0)
            }
            Self::Logarithmic => {
                if distance_m <= f64::from(near) {
                    1.0
                } else {
                    (f64::from(near) / distance_m).clamp(0.0, 1.0)
                }
            }
            Self::Custom => {
                if custom_curve.is_empty() || !rolloff_custom_curve_valid(custom_curve) {
                    return 0.0;
                }
                let t = ((distance_m - f64::from(near)) / f64::from(far - near)).clamp(0.0, 1.0);
                let position = t * (custom_curve.len() - 1) as f64;
                let index = position.floor() as usize;
                if index >= custom_curve.len() - 1 {
                    f64::from(custom_curve[custom_curve.len() - 1])
                } else {
                    let fraction = position - index as f64;
                    let low = f64::from(custom_curve[index]);
                    let high = f64::from(custom_curve[index + 1]);
                    (low + (high - low) * fraction).clamp(0.0, 1.0)
                }
            }
        };
        if rolloff_factor == 1.0 {
            base
        } else {
            base.powf(f64::from(rolloff_factor))
        }
    }
}

/// Whether a custom rolloff curve is well-formed: at most
/// [`AUDIO_ROLLOFF_CUSTOM_CURVE_MAX_ANCHORS`] uniformly spaced anchors, each
/// finite and within `0..=1`. An empty curve is well-formed here but is only
/// valid for non-`Custom` modes (see [`AudioSource::valid`]).
#[must_use]
pub fn rolloff_custom_curve_valid(curve: &[f32]) -> bool {
    curve.len() <= AUDIO_ROLLOFF_CUSTOM_CURVE_MAX_ANCHORS
        && curve
            .iter()
            .all(|anchor| anchor.is_finite() && (0.0..=1.0).contains(anchor))
}

/// How often Unity samples source/listener velocity for Doppler.
///
/// Voxy has no fixed/dynamic update split: the audio runtime derives Doppler
/// velocities from positions and elapsed time on every `synchronize_at` call
/// for all three settings. The value is authored metadata only (default
/// `Auto`); it is validated, serialized in snapshot descriptors and checkpoints,
/// and exposed for introspection without changing any calculation. JSON names
/// are `auto`, `fixed_update` and `dynamic_update`; Unity's `fixed`/`dynamic`
/// spellings are accepted as deserialization aliases.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioVelocityUpdateMode {
    /// Unity auto mode (default; treated like the other two in Voxy).
    #[default]
    Auto,
    /// Unity `FixedUpdate` velocity sampling metadata.
    #[serde(alias = "fixed")]
    FixedUpdate,
    /// Unity dynamic `Update` velocity sampling metadata.
    #[serde(alias = "dynamic")]
    DynamicUpdate,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioSource {
    pub asset: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_settings: Option<String>,
    pub bus: u16,
    pub gain: f32,
    pub looping: bool,
    pub spatial: bool,
    /// Unity `AudioSource.spatialize` metadata (default `false`; omitted from
    /// JSON).
    ///
    /// Voxy applies its deterministic analytic spatializer to sources with a
    /// nonzero effective spatial weight unless an enabled same-owner
    /// `game.audio-hrtf-profile.v1` on the active listener selects a
    /// measured-style FIR HRTF cue; no plug-in HRTF is loaded. This flag is
    /// validated, extracted and checkpointed metadata only; it changes no
    /// calculation.
    #[serde(default, skip_serializing_if = "is_false")]
    pub spatialize: bool,
    /// Unity `AudioSource.spatializePostEffects` metadata (default `false`;
    /// omitted from JSON). Voxy has no plug-in spatializer or post-effect
    /// spatial stage, so this is metadata only and changes no calculation.
    #[serde(default, skip_serializing_if = "is_false")]
    pub spatialize_post_effects: bool,
    pub near: f32,
    pub far: f32,
    /// Per-source post-mix reverb send in `[0, 1]`; `1.0` (default/legacy) is the
    /// full legacy send, `0.0` keeps the source dry-only.
    #[serde(default = "default_reverb_send")]
    pub reverb_send: f32,
    /// Unity-style `reverbZoneMix` scale in `0.0..=1.0` (default/legacy `1.0`).
    ///
    /// Voxy's [`Self::reverb_send`] is a Voxy extension: the share of the
    /// source's post-mix contribution sent into the selected shared
    /// `AudioReverb` zone wet field. `reverb_zone_mix` scales that extension,
    /// so the effective send installed in the mixer is
    /// `clamp(reverb_send * reverb_zone_mix, 0.0, 1.0)` (`0.0` keeps the source
    /// dry-only, `1.0` is the exact legacy send). [`Self::bypass_reverb_zones`]
    /// and [`Self::bypass_listener_effects`] force the effective send to
    /// `0.0`. `1.0` is omitted from JSON, so legacy descriptors stay
    /// byte-identical.
    #[serde(
        default = "default_reverb_zone_mix",
        skip_serializing_if = "is_default_reverb_zone_mix"
    )]
    pub reverb_zone_mix: f32,
    /// Authored playback speed in `AUDIO_SOURCE_PITCH_MIN..=AUDIO_SOURCE_PITCH_MAX`
    /// (default `1.0`). Composes with Doppler and is the initial runtime base
    /// pitch; the mixer's existing effective-speed clamp still applies.
    #[serde(default = "default_source_pitch")]
    pub pitch: f32,
    /// Mute the source by driving its voice gain to zero while the voice keeps
    /// advancing (default `false`; `gain` remains authored and restored).
    #[serde(default)]
    pub mute: bool,
    /// Distance attenuation curve (default `Legacy`, the historical linear
    /// windowed behaviour).
    #[serde(default)]
    pub rolloff_mode: AudioRolloffMode,
    /// Distance-rolloff steepness exponent in `0.1..=10.0` (default `1.0`).
    ///
    /// Multiplies the fade slope as a power-law parameter: the `rolloff_mode`
    /// base attenuation is raised to this exponent (`base^rolloff_factor`).
    /// `1.0` is the exact legacy curve (bit-for-bit), larger values fade faster
    /// and smaller values slower; all modes (`Legacy`, `Linear`, `Logarithmic`,
    /// `Custom`) use it. `0.1..=10.0` is the validated authored range. The
    /// default is omitted from JSON so legacy descriptors stay byte-identical.
    #[serde(
        default = "default_rolloff_factor",
        skip_serializing_if = "is_default_rolloff_factor"
    )]
    pub rolloff_factor: f32,
    /// Uniform anchors for [`AudioRolloffMode::Custom`] (default empty; omitted
    /// from JSON).
    ///
    /// Up to [`AUDIO_ROLLOFF_CUSTOM_CURVE_MAX_ANCHORS`] (32) finite anchors in
    /// `0..=1` are sampled linearly over normalized distance
    /// `t = clamp((distance - near) / (far - near), 0, 1)`; anchors are
    /// uniformly spaced and the endpoints hold outside `0..=1` (`t = 0` reads
    /// the first anchor, `t = 1` the last; one anchor is a constant curve).
    /// The sampled value is the base distance attenuation, raised to
    /// [`Self::rolloff_factor`] and clamped to `[min_volume, max_volume]` like
    /// the built-in modes. A non-empty curve is required for `Custom`;
    /// non-custom modes ignore the curve for attenuation (anchor shape is
    /// still validated). Empty is valid in non-custom modes and the field is
    /// omitted from JSON.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rolloff_custom_curve: Vec<f32>,
    /// Minimum distance attenuation in `0.0..=1.0` (default `0.0`).
    ///
    /// The distance-attenuation factor (after `rolloff_mode` and
    /// `rolloff_factor`) is clamped to `[min_volume, max_volume]` before
    /// `spread`, cone, occlusion, elevation ILD, `spatial_blend` and
    /// `pan_stereo`; cone/occlusion can therefore multiply below this floor and
    /// `max_volume` caps only the distance stage. `min_volume <= max_volume`
    /// is required. `0.0` is omitted from JSON (legacy byte-identical).
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub min_volume: f32,
    /// Maximum distance attenuation in `0.0..=1.0` (default `1.0`).
    ///
    /// Clamps the distance-attenuation stage together with `min_volume`
    /// (before `spread`/cone/occlusion/`spatial_blend`/pan; `gain`, mixer gain,
    /// mute and pan are never capped by it). `1.0` is omitted from JSON
    /// (legacy byte-identical).
    #[serde(
        default = "default_max_volume",
        skip_serializing_if = "is_default_max_volume"
    )]
    pub max_volume: f32,
    /// Unity `velocityUpdateMode` metadata: `auto` (default), `fixed_update`
    /// or `dynamic_update` (aliases `fixed`/`dynamic`). Voxy has no separate
    /// fixed/dynamic update phases, so this is metadata only: every
    /// `synchronize` derives Doppler velocity from positions and elapsed time
    /// identically regardless of the setting. Validated, checkpointed and
    /// exposed via [`crate::SceneAudioRuntime::source_velocity_update_mode`].
    #[serde(default, skip_serializing_if = "is_auto_velocity_update_mode")]
    pub velocity_update_mode: AudioVelocityUpdateMode,
    /// Unity-style source priority, `0..=256` (default `128`, lower is more
    /// important). `SceneAudioRuntime` uses it for deterministic voice
    /// admission/stealing when more sources need voices than the mixer
    /// capacity: larger numbers lose first, equal priorities evict the oldest
    /// active source (a new source is newest), higher priorities are never
    /// evicted, and paused voices count as free capacity.
    #[serde(default = "default_source_priority")]
    pub priority: u16,
    /// Bypass this source's authored filter chain (default `false`). Spatial
    /// propagation and routing are unaffected; this matches Unity's
    /// "Bypass Effects" semantics. The field is named `bypass` in Voxy JSON;
    /// `bypass_effects` is accepted as a deserialization alias.
    #[serde(default, alias = "bypass_effects")]
    pub bypass: bool,
    /// Unity-style `bypassReverbZones` (default/legacy `false`).
    ///
    /// When `true`, this source ignores the shared reverb wet field: its
    /// effective send is `0.0` regardless of [`Self::reverb_send`] and
    /// [`Self::reverb_zone_mix`]. The dry path, distance/cone/occlusion/spatial
    /// cues, authored filter chain ([`Self::bypass`]) and listener pause/volume
    /// are unaffected. `false` is omitted from JSON.
    #[serde(default, skip_serializing_if = "is_false")]
    pub bypass_reverb_zones: bool,
    /// Unity-style `bypassListenerEffects` umbrella (default/legacy `false`).
    ///
    /// Voxy has no listener filter components, so its listener-level effects
    /// are the active listener's pause gate, master-volume attenuation and the
    /// shared post-mix reverb wet field. `true` behaves as if
    /// [`Self::ignore_listener_pause`], [`Self::ignore_listener_volume`] and
    /// [`Self::bypass_reverb_zones`] were all set: the live voice advances and
    /// renders while the listener is paused, ignores `AudioListener.volume`,
    /// and has effective reverb send `0.0`. It does not bypass source filters
    /// ([`Self::bypass`]), spatial propagation, bus/mixer gains or mute.
    /// `false` is omitted from JSON.
    #[serde(default, skip_serializing_if = "is_false")]
    pub bypass_listener_effects: bool,
    /// Optional `game.audio-mixer-group.v1` name routing this source through a
    /// Unity-style mixer group chain. When set, the effective voice gain is
    /// `gain × product(group gains along the chain)` and the output bus is the
    /// root group's bus. `None` (legacy/default) keeps the authored `gain` and
    /// `bus` routing bit-identically. The group must exist and be active at
    /// extraction time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mixer_group: Option<String>,
    /// Final stereo balance in `-1.0..=1.0` (default `0.0` = centre).
    ///
    /// Applied to the routed per-ear channel gains after spatial blending:
    /// positive values attenuate the left ear by `1 - pan`, negative values
    /// attenuate the right ear by `1 + pan`; `-1.0` is full left and `+1.0`
    /// full right. `0.0` is an exact identity. It never changes the voice
    /// gain, bus, reverb send, filter chain or stereo image of the clip
    /// samples; it composes with the spatial gains (including ITD, head
    /// shadow and elevation ILD).
    #[serde(default)]
    pub pan_stereo: f32,
    /// Optional continuous 2D↔3D spatial blend in `0.0..=1.0`.
    ///
    /// `None` (default/legacy) keeps the boolean [`Self::spatial`] exactly:
    /// `true` is full 3D and `false` is full 2D. `Some(weight)` is only read
    /// when `spatial` is `true` (a non-spatial source stays legacy 2D) and
    /// interpolates the whole 3D spatial route from 2D (`0.0`) to the legacy
    /// full 3D route (`1.0`): per-ear gains blend from `[1.0, 1.0]` toward the
    /// 3D gains (including cone, occlusion and elevation ILD), the
    /// air-absorption/occlusion low-pass cutoff interpolates logarithmically
    /// from the spatial Nyquist-safe ceiling toward the 3D cutoff (and is
    /// absent at `0.0`), ITD, head-shadow strength and pinna notch/elevation
    /// cues scale by weight, the pinna cutoff moves logarithmically toward
    /// 20 kHz, and the Doppler amount scales by weight. `Some(1.0)` matches
    /// the legacy 3D path and `Some(0.0)` matches the legacy 2D path
    /// bit-exactly (including spatial-without-listener pausing and occlusion
    /// extraction gating, which use the effective weight).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spatial_blend: Option<f32>,
    /// Unity-style stereo spread angle in degrees, `0.0..=360.0` (default `0.0`).
    ///
    /// `0.0` is the exact legacy point-source pan/gain route and stays
    /// bit-identical. Above zero the source's stereo power is distributed over
    /// the azimuth arc `[azimuth - spread / 2, azimuth + spread / 2]`: for
    /// equal-power gains `L² = (1 - p) / 2 · A²` and
    /// `R² = (1 + p) / 2 · A²`, power-averaging over uniformly spaced virtual
    /// directions yields the effective lateral pan
    /// `p_eff = p · sinc(spread / 2)` (radians, `sinc(x) = sin(x) / x`). The
    /// result is another equal-power pair with the same total power `A²`, so
    /// the image widens monotonically and `360°` gives `p_eff = 0` (equal
    /// levels, `L = R = A / √2`). It is a stereo-power approximation, not
    /// Unity's multichannel speaker spread: it changes only per-ear gains and
    /// never decorrelates the clip.
    ///
    /// Spread is read only when the effective spatial weight is above zero
    /// (a non-spatial source or `spatial_blend: Some(0.0)` ignores it); it is
    /// applied to the full-3D gains before the `spatial_blend` interpolation
    /// and before `pan_stereo`. Rolloff sets the pair's amplitude, cone and
    /// occlusion scale the widened pair uniformly, elevation ILD is applied
    /// afterwards from the actual source azimuth, and ITD, head shadow and
    /// pinna cues also stay those of the actual source azimuth (the centre of
    /// the spread). Out-of-range, nonfinite and negative values are rejected
    /// by [`Self::valid`].
    #[serde(default)]
    pub spread: f32,
    /// Doppler scale in `0.0..=1.0` (default `1.0`).
    ///
    /// `1.0` keeps the derived acoustic Doppler factor bit-exactly, `0.0`
    /// disables Doppler (multiplier `1.0`), and intermediate values linearly
    /// scale the shift: `1 + level * spatial_weight * (raw_doppler - 1)`.
    /// Doppler still requires `spatial == true`, an active listener and valid
    /// elapsed-time synchronisation, exactly as before.
    #[serde(default = "default_doppler_level")]
    pub doppler_level: f32,
    /// Unity-style `playOnAwake` (legacy/default `true`).
    ///
    /// An active source with this flag starts automatically on its first
    /// synchronization. `false` keeps the source silent (no voice seat, no
    /// deferral) until [`crate::SceneAudioRuntime::play_source`] is called or
    /// the flag becomes `true` on a later sync. Like other authored fields it
    /// is validated and resolved even while the source is not playing. `true`
    /// is omitted from JSON, so legacy descriptors stay byte-identical.
    #[serde(default = "default_play_on_awake", skip_serializing_if = "is_true")]
    pub play_on_awake: bool,
    /// Unity-style `ignoreListenerPause` (legacy/default `false`).
    ///
    /// When an active listener is paused, a live voice of this source keeps
    /// advancing and rendering normally while every other source keeps the
    /// legacy pause behaviour: its cursor, gain ramps, filters and spatial
    /// history freeze and it contributes silence. The mixer pauses the other
    /// voices only for the duration of a paused render and restores their
    /// previous paused flags afterwards, so voice ids, `is_source_playing`,
    /// `source_paused` and checkpoints stay on the legacy pause state. An
    /// explicit `set_source_paused(true)`, scene inactivity and the
    /// spatial-without-listener gate still pause this source. The shared
    /// post-mix reverb and mixer bus gain ramps continue to advance while any
    /// ignoring voice renders during listener pause. `false` is omitted from
    /// JSON; legacy descriptors deserialize `false`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub ignore_listener_pause: bool,
    /// Unity-style `ignoreListenerVolume` (legacy/default `false`).
    ///
    /// While an active listener sets `volume != 1.0`, a live voice of this
    /// source is exempt from the master attenuation. Scenes without any
    /// unpaused live source setting this flag keep the exact legacy
    /// final-output multiply. With one present, the mixer scales each other
    /// rendered voice's dry and reverb-send contribution by `volume` before the
    /// shared post-mix reverb/sum/clamp (the shared wet tail is therefore not
    /// rescaled retroactively). `false` is omitted from JSON; legacy
    /// descriptors deserialize `false`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub ignore_listener_volume: bool,
}
fn default_reverb_send() -> f32 {
    1.0
}
fn default_reverb_zone_mix() -> f32 {
    1.0
}
fn default_source_pitch() -> f32 {
    1.0
}
fn default_source_priority() -> u16 {
    AUDIO_SOURCE_PRIORITY_DEFAULT
}
fn default_doppler_level() -> f32 {
    1.0
}
fn default_rolloff_factor() -> f32 {
    1.0
}
fn default_max_volume() -> f32 {
    1.0
}
#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_true(value: &bool) -> bool {
    *value
}
#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_false(value: &bool) -> bool {
    !*value
}
#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_default_reverb_zone_mix(value: &f32) -> bool {
    *value == 1.0
}
#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_default_rolloff_factor(value: &f32) -> bool {
    *value == 1.0
}
#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_zero_f32(value: &f32) -> bool {
    *value == 0.0
}
#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_default_max_volume(value: &f32) -> bool {
    *value == 1.0
}
#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_auto_velocity_update_mode(value: &AudioVelocityUpdateMode) -> bool {
    *value == AudioVelocityUpdateMode::Auto
}
fn default_play_on_awake() -> bool {
    true
}
impl Default for AudioSource {
    /// Authoring baseline: linear gain 1, spatial with a 1..=20 m range, and the
    /// legacy full reverb send. `asset` is empty until an asset is chosen, so
    /// this default descriptor is not valid for extraction on its own.
    fn default() -> Self {
        Self {
            asset: String::new(),
            import_settings: None,
            bus: 0,
            gain: 1.0,
            looping: false,
            spatial: true,
            spatialize: false,
            spatialize_post_effects: false,
            near: 1.0,
            far: 20.0,
            reverb_send: 1.0,
            reverb_zone_mix: 1.0,
            pitch: 1.0,
            mute: false,
            rolloff_mode: AudioRolloffMode::Legacy,
            rolloff_factor: 1.0,
            rolloff_custom_curve: Vec::new(),
            min_volume: 0.0,
            max_volume: 1.0,
            velocity_update_mode: AudioVelocityUpdateMode::Auto,
            priority: AUDIO_SOURCE_PRIORITY_DEFAULT,
            bypass: false,
            bypass_reverb_zones: false,
            bypass_listener_effects: false,
            mixer_group: None,
            pan_stereo: 0.0,
            spatial_blend: None,
            spread: 0.0,
            doppler_level: 1.0,
            play_on_awake: true,
            ignore_listener_pause: false,
            ignore_listener_volume: false,
        }
    }
}
impl AudioSource {
    /// Legacy descriptor validity: every field in bounds and a non-empty asset.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.valid_with_clip_source(false)
    }

    /// Descriptor validity when a same-owner generated-clip component
    /// (`game.audio-sample-provider.v1` or `game.audio-microphone.v1`) supplies
    /// the clip. `asset` may then be empty (the generated clip overrides it);
    /// a non-empty asset is still length/control-validated. Every other field
    /// rule is exactly [`Self::valid`].
    #[must_use]
    pub fn valid_with_clip_source(&self, has_clip_source: bool) -> bool {
        self.import_settings.as_ref().is_none_or(|id| {
            !id.is_empty() && id.len() <= 1024 && !id.chars().any(char::is_control)
        }) && (has_clip_source || !self.asset.is_empty())
            && self.asset.len() <= 1024
            && !self.asset.chars().any(char::is_control)
            && self.gain.is_finite()
            && (0.0..=1.0).contains(&self.gain)
            && self.near.is_finite()
            && self.far.is_finite()
            && self.near >= 0.0
            && self.far > self.near
            && self.reverb_send.is_finite()
            && (0.0..=1.0).contains(&self.reverb_send)
            && self.reverb_zone_mix.is_finite()
            && (0.0..=1.0).contains(&self.reverb_zone_mix)
            && self.pitch.is_finite()
            && (AUDIO_SOURCE_PITCH_MIN..=AUDIO_SOURCE_PITCH_MAX).contains(&self.pitch)
            && self.priority <= AUDIO_SOURCE_PRIORITY_MAX
            && self.pan_stereo.is_finite()
            && (AUDIO_SOURCE_PAN_STEREO_MIN..=AUDIO_SOURCE_PAN_STEREO_MAX)
                .contains(&self.pan_stereo)
            && self.spatial_blend.is_none_or(|blend| {
                blend.is_finite()
                    && (AUDIO_SOURCE_SPATIAL_BLEND_MIN..=AUDIO_SOURCE_SPATIAL_BLEND_MAX)
                        .contains(&blend)
            })
            && self.spread.is_finite()
            && (AUDIO_SOURCE_SPREAD_MIN..=AUDIO_SOURCE_SPREAD_MAX).contains(&self.spread)
            && self.doppler_level.is_finite()
            && (AUDIO_SOURCE_DOPPLER_LEVEL_MIN..=AUDIO_SOURCE_DOPPLER_LEVEL_MAX)
                .contains(&self.doppler_level)
            && self.rolloff_factor.is_finite()
            && (AUDIO_SOURCE_ROLLOFF_FACTOR_MIN..=AUDIO_SOURCE_ROLLOFF_FACTOR_MAX)
                .contains(&self.rolloff_factor)
            && rolloff_custom_curve_valid(&self.rolloff_custom_curve)
            && (self.rolloff_mode != AudioRolloffMode::Custom
                || !self.rolloff_custom_curve.is_empty())
            && self.min_volume.is_finite()
            && (0.0..=1.0).contains(&self.min_volume)
            && self.max_volume.is_finite()
            && (0.0..=1.0).contains(&self.max_volume)
            && self.min_volume <= self.max_volume
            && self
                .mixer_group
                .as_deref()
                .is_none_or(super::mixer::valid_mixer_name)
    }
    /// Compatibility name for [`Self::valid_with_clip_source`] used by the
    /// `game.audio-sample-provider.v1` paths.
    #[must_use]
    pub fn valid_with_sample_provider(&self, has_provider: bool) -> bool {
        self.valid_with_clip_source(has_provider)
    }

    /// Effective per-source post-mix reverb send installed in the mixer:
    /// `0.0` for [`Self::bypass_reverb_zones`] or
    /// [`Self::bypass_listener_effects`], otherwise
    /// `reverb_send * reverb_zone_mix` clamped to `0.0..=1.0`. The defaults
    /// return `reverb_send` bit-exactly; invalid nonfinite values defensively
    /// return `0.0`.
    #[must_use]
    pub fn effective_reverb_send(&self) -> f32 {
        if self.bypass_reverb_zones || self.bypass_listener_effects {
            return 0.0;
        }
        let send = self.reverb_send * self.reverb_zone_mix;
        if send.is_finite() {
            send.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Whether this source ignores the active listener pause gate:
    /// [`Self::ignore_listener_pause`] or the [`Self::bypass_listener_effects`]
    /// umbrella.
    #[must_use]
    pub fn ignores_listener_pause(&self) -> bool {
        self.ignore_listener_pause || self.bypass_listener_effects
    }

    /// Whether this source ignores the active listener master volume:
    /// [`Self::ignore_listener_volume`] or the
    /// [`Self::bypass_listener_effects`] umbrella.
    #[must_use]
    pub fn ignores_listener_volume(&self) -> bool {
        self.ignore_listener_volume || self.bypass_listener_effects
    }

    /// Effective 3D spatialisation weight in `0.0..=1.0`.
    ///
    /// `spatial == false` is always `0.0` (the legacy 2D gate). With
    /// `spatial == true`, `None` is the legacy full-3D weight `1.0` and
    /// `Some(weight)` is the authored continuous blend (`0.0` = 2D,
    /// `1.0` = full 3D). Non-finite/out-of-range blend values are handled
    /// defensively (clamped finite values; invalid fall back to `1.0`), while
    /// [`Self::valid`] rejects them before extraction or synchronisation.
    #[must_use]
    pub fn spatial_weight(&self) -> f32 {
        if !self.spatial {
            return 0.0;
        }
        match self.spatial_blend {
            Some(weight) if weight.is_finite() => weight.clamp(
                AUDIO_SOURCE_SPATIAL_BLEND_MIN,
                AUDIO_SOURCE_SPATIAL_BLEND_MAX,
            ),
            _ => 1.0,
        }
    }

    /// Effective distance attenuation factor at `distance_m`: the
    /// `rolloff_mode` base curve (raised to `rolloff_factor`) clamped to
    /// `[min_volume, max_volume]`.
    ///
    /// For [`AudioRolloffMode::Custom`], `t = clamp((distance_m - near) /
    /// (far - near), 0, 1)` indexes the uniform linear anchors of
    /// [`Self::rolloff_custom_curve`]; endpoints hold outside `0..=1`, one
    /// anchor is constant, and the sampled base is raised to `rolloff_factor`
    /// exactly like the other modes. Legacy, Linear and Logarithmic remain
    /// bit-identical and ignore the custom curve.
    ///
    /// The clamp happens in the distance stage, before `spread`, cone,
    /// occlusion, elevation ILD, `spatial_blend` and `pan_stereo`: cone and
    /// occlusion can still lower the final per-ear gain below `min_volume`,
    /// while `max_volume` never caps authored `gain`, mixer gain, mute or pan.
    /// Defaults (`1.0`, `0.0`, `1.0`) return the legacy factor bit-exactly.
    #[must_use]
    pub fn distance_attenuation(&self, distance_m: f64) -> f64 {
        let attenuation = self.rolloff_mode.attenuation_with_rolloff_factor_and_curve(
            distance_m,
            self.near,
            self.far,
            self.rolloff_factor,
            &self.rolloff_custom_curve,
        );
        if !attenuation.is_finite() || !self.min_volume.is_finite() || !self.max_volume.is_finite()
        {
            return 0.0;
        }
        let min = f64::from(self.min_volume).clamp(0.0, 1.0);
        let max = f64::from(self.max_volume).clamp(0.0, 1.0);
        if min <= max {
            attenuation.clamp(min, max)
        } else {
            attenuation
        }
    }
}
/// Unity `AudioReverbZone`/`AudioReverbFilter` preset names with a documented
/// Voxy approximation.
///
/// Unity's reverb is a proprietary licensed circuit, so this enum is an
/// original, deterministic Voxy approximation rather than a bit-exact port.
/// The anchor numbers are the public I3DL2/EAX environment-preset table
/// (`dsound.h` `I3DL2_ENVIRONMENT_PRESET_*`, which the Unity preset names and
/// documented ranges track: room/roomHF levels in mB, `decayTime`
/// 0.17..=10.05 s, `decayHFRatio` 0.10..=1.50, reflection/reverb delays
/// 1..=300 ms, room level -1000 mB and late-reverb level -2514..=+1700 mB
/// relative to room). Each row is scaled into Voxy's bounded model:
///
/// * `damping = clamp01(1 - decayHFRatio)` (ratios above one become `0.0`);
/// * `absorption = clamp(0.1 + 0.4 * (1 - clamp01(decayHFRatio)), 0.1, 0.5)`
///   so HF-damped presets get an absorptive room;
/// * `room_size` is the cube whose Sabine/Eyring RT60 at that absorption
///   equals `decayTime` (side `6 * -ln(1 - absorption) * decayTime / 0.161`,
///   rounded to 0.1 m and capped at 20 m). When the cap binds, absorption is
///   re-solved for the capped cube down to Voxy's 0.1 floor: `Arena` and
///   `Hangar` therefore saturate at RT60 5.09 s instead of 7.24/10.05 s;
/// * `wet = clamp01(0.63 * 10^((room + reverb) / 2000))`, i.e. the I3DL2
///   mid-room and late-reverb levels converted from mB to linear amplitude
///   and calibrated so `Generic` lands on the legacy Voxy wet `0.25`;
/// * `pre_delay = min(0.25, reflectionsDelay + reverbDelay)`;
/// * `falloff = 5.0 m`, Unity's default reverb-zone band (`maxDistance 15` -
///   `minDistance 10`).
///
/// `Default` is Voxy's legacy descriptor ([`AudioReverb::default`]: 8x3x10 m,
/// absorption 0.3, wet 0.25, damping 0.25, pre-delay 0.02 s, falloff 2 m), not
/// a Unity preset. Unity's `Off`/`User` and the legacy `Drugged`/`Dizzy`/
/// `Psychotic` entries are not modelled (`wet: 0` keeps a dry zone). Names
/// serialize in snake_case; unknown names are rejected.
///
/// The per-voice [`super::AudioReverbFilter`] reuses this enum and the same
/// I3DL2 anchor rows with its own bounded mapping, documented on that type.
///
/// | preset | room side (m) | absorption | wet | damping | pre-delay (s) | falloff (m) | Unity decay (s) |
/// |---|---|---|---|---|---|---|---|
/// | `default` | 8x3x10 | 0.3 | 0.25 | 0.25 | 0.02 | 2.0 | legacy |
/// | `generic` | 10.2 | 0.168 | 0.251 | 0.17 | 0.018 | 5.0 | 1.49 |
/// | `padded_cell` | 3.9 | 0.46 | 0.253 | 0.9 | 0.003 | 5.0 | 0.17 |
/// | `room` | 2.7 | 0.166 | 0.212 | 0.17 | 0.005 | 5.0 | 0.40 |
/// | `bathroom` | 18.6 | 0.285 | 0.652 | 0.46 | 0.018 | 5.0 | 1.49 |
/// | `livingroom` | 11.5 | 0.461 | 0.056 | 0.9 | 0.007 | 5.0 | 0.50 |
/// | `stoneroom` | 20.0 | 0.207 | 0.219 | 0.36 | 0.029 | 5.0 | 2.31 |
/// | `auditorium` | 20.0 | 0.117 | 0.143 | 0.41 | 0.05 | 5.0 | 4.32 |
/// | `concerthall` | 20.0 | 0.128 | 0.199 | 0.3 | 0.049 | 5.0 | 3.92 |
/// | `cave` | 11.4 | 0.1 | 0.141 | 0.0 | 0.037 | 5.0 | 2.91 |
/// | `arena` | 20.0 | 0.1 | 0.203 | 0.67 | 0.05 | 5.0 | 7.24 |
/// | `hangar` | 20.0 | 0.1 | 0.25 | 0.77 | 0.05 | 5.0 | 10.05 |
/// | `carpeted_hallway` | 6.9 | 0.461 | 0.031 | 0.9 | 0.032 | 5.0 | 0.30 |
/// | `hallway` | 17.0 | 0.264 | 0.331 | 0.41 | 0.018 | 5.0 | 1.49 |
/// | `stone_corridor` | 20.0 | 0.18 | 0.314 | 0.21 | 0.033 | 5.0 | 2.70 |
/// | `alley` | 9.4 | 0.156 | 0.198 | 0.14 | 0.018 | 5.0 | 1.49 |
/// | `forest` | 18.6 | 0.285 | 0.098 | 0.46 | 0.25 | 5.0 | 1.49 |
/// | `city` | 14.7 | 0.233 | 0.016 | 0.33 | 0.018 | 5.0 | 1.49 |
/// | `mountains` | 20.0 | 0.302 | 0.02 | 0.79 | 0.25 | 5.0 | 1.49 |
/// | `quarry` | 10.2 | 0.168 | 0.354 | 0.17 | 0.086 | 5.0 | 1.49 |
/// | `plain` | 19.8 | 0.3 | 0.011 | 0.5 | 0.25 | 5.0 | 1.49 |
/// | `parking_lot` | 6.5 | 0.1 | 0.053 | 0.0 | 0.02 | 5.0 | 1.65 |
/// | `sewer_pipe` | 20.0 | 0.174 | 0.42 | 0.86 | 0.035 | 5.0 | 2.81 |
/// | `underwater` | 20.0 | 0.302 | 1.0 | 0.9 | 0.018 | 5.0 | 1.49 |
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioReverbPreset {
    /// Voxy's legacy [`AudioReverb::default`] descriptor (not a Unity preset).
    #[default]
    Default,
    Generic,
    PaddedCell,
    Room,
    Bathroom,
    Livingroom,
    Stoneroom,
    Auditorium,
    Concerthall,
    Cave,
    Arena,
    Hangar,
    CarpetedHallway,
    Hallway,
    StoneCorridor,
    Alley,
    Forest,
    City,
    Mountains,
    Quarry,
    Plain,
    ParkingLot,
    SewerPipe,
    Underwater,
}

impl AudioReverbPreset {
    /// Every preset in Unity `AudioReverbPreset` order (`Default` first).
    pub const ALL: [Self; 24] = [
        Self::Default,
        Self::Generic,
        Self::PaddedCell,
        Self::Room,
        Self::Bathroom,
        Self::Livingroom,
        Self::Stoneroom,
        Self::Auditorium,
        Self::Concerthall,
        Self::Cave,
        Self::Arena,
        Self::Hangar,
        Self::CarpetedHallway,
        Self::Hallway,
        Self::StoneCorridor,
        Self::Alley,
        Self::Forest,
        Self::City,
        Self::Mountains,
        Self::Quarry,
        Self::Plain,
        Self::ParkingLot,
        Self::SewerPipe,
        Self::Underwater,
    ];
}

/// Effective `(room_size, absorption, wet, damping, pre_delay, falloff)` for a
/// preset, matching the documented table on [`AudioReverbPreset`].
const fn audio_reverb_preset_fields(
    preset: AudioReverbPreset,
) -> ([f32; 3], f32, f32, f32, f32, f32) {
    match preset {
        AudioReverbPreset::Default => ([8.0, 3.0, 10.0], 0.3, 0.25, 0.25, 0.02, 2.0),
        AudioReverbPreset::Generic => ([10.2; 3], 0.168, 0.251, 0.17, 0.018, 5.0),
        AudioReverbPreset::PaddedCell => ([3.9; 3], 0.46, 0.253, 0.9, 0.003, 5.0),
        AudioReverbPreset::Room => ([2.7; 3], 0.166, 0.212, 0.17, 0.005, 5.0),
        AudioReverbPreset::Bathroom => ([18.6; 3], 0.285, 0.652, 0.46, 0.018, 5.0),
        AudioReverbPreset::Livingroom => ([11.5; 3], 0.461, 0.056, 0.9, 0.007, 5.0),
        AudioReverbPreset::Stoneroom => ([20.0; 3], 0.207, 0.219, 0.36, 0.029, 5.0),
        AudioReverbPreset::Auditorium => ([20.0; 3], 0.117, 0.143, 0.41, 0.05, 5.0),
        AudioReverbPreset::Concerthall => ([20.0; 3], 0.128, 0.199, 0.3, 0.049, 5.0),
        AudioReverbPreset::Cave => ([11.4; 3], 0.1, 0.141, 0.0, 0.037, 5.0),
        AudioReverbPreset::Arena => ([20.0; 3], 0.1, 0.203, 0.67, 0.05, 5.0),
        AudioReverbPreset::Hangar => ([20.0; 3], 0.1, 0.25, 0.77, 0.05, 5.0),
        AudioReverbPreset::CarpetedHallway => ([6.9; 3], 0.461, 0.031, 0.9, 0.032, 5.0),
        AudioReverbPreset::Hallway => ([17.0; 3], 0.264, 0.331, 0.41, 0.018, 5.0),
        AudioReverbPreset::StoneCorridor => ([20.0; 3], 0.18, 0.314, 0.21, 0.033, 5.0),
        AudioReverbPreset::Alley => ([9.4; 3], 0.156, 0.198, 0.14, 0.018, 5.0),
        AudioReverbPreset::Forest => ([18.6; 3], 0.285, 0.098, 0.46, 0.25, 5.0),
        AudioReverbPreset::City => ([14.7; 3], 0.233, 0.016, 0.33, 0.018, 5.0),
        AudioReverbPreset::Mountains => ([20.0; 3], 0.302, 0.02, 0.79, 0.25, 5.0),
        AudioReverbPreset::Quarry => ([10.2; 3], 0.168, 0.354, 0.17, 0.086, 5.0),
        AudioReverbPreset::Plain => ([19.8; 3], 0.3, 0.011, 0.5, 0.25, 5.0),
        AudioReverbPreset::ParkingLot => ([6.5; 3], 0.1, 0.053, 0.0, 0.02, 5.0),
        AudioReverbPreset::SewerPipe => ([20.0; 3], 0.174, 0.42, 0.86, 0.035, 5.0),
        AudioReverbPreset::Underwater => ([20.0; 3], 0.302, 1.0, 0.9, 0.018, 5.0),
    }
}

/// Scene-owned reverb zone.
///
/// RT60 is derived from the room volume and surface area through
/// [`sabine_eyring_rt60`]. Bounds keep the derived decay within the mixer's
/// supported range: each room axis is `1..=20 m`, `absorption` is `0.1..=0.9`,
/// `wet` is `0..=1` (0 is an exact dry bypass), `damping` is `0..=1`,
/// `pre_delay` is `0..=0.25 s`, and `falloff` is `0..=100 m`.
/// `damping` applies a one-pole low-pass in each comb feedback path so high
/// frequencies decay faster than low frequencies while low-frequency RT60 stays
/// governed by `rt60`; `damping == 0` is the undamped legacy network. Newly
/// authored components default to `damping: 0.25`; legacy scene JSON without
/// the field deserializes it as `0.0` (undamped).
/// `pre_delay` delays only the wet path before the comb network (`0.0` is the
/// exact legacy wet onset; default `0.02 s`, legacy JSON `0.0`). `falloff`
/// extends outside-zone wet blending beyond the room AABB (`0.0` disables it;
/// default `2.0 m`, legacy JSON `0.0`).
///
/// Optional `preset` selects a Unity `AudioReverbZone` preset name
/// ([`AudioReverbPreset`]). When it is `Some`, the preset row is the only
/// source of truth: every raw field above (including its range validation and
/// derived RT60) is ignored, so an invalid authored raw value cannot fail
/// validation while a preset is active. [`Self::effective`] resolves that
/// precedence deterministically and returns the resolved descriptor with
/// `preset: None`; extraction, zone selection, RT60, settings and snapshots
/// all use the effective descriptor. When `preset` is `None`, raw fields
/// behave exactly as before. `preset` is omitted from JSON when `None`, so
/// legacy serialization is unchanged; a preset-only document such as
/// `{"preset":"cave"}` is valid (omitted raw fields are filled from the
/// preset row on deserialization), while legacy documents missing
/// `room_size`/`absorption`/`wet` still fail. Unknown fields and unknown
/// preset names are rejected.
///
/// Any number of active owners may define zones. Each active zone is centered
/// at its owner's world translation with axis-aligned bounds
/// `center +/- room_size / 2`; `room_size` is authored in world-space meters and
/// the owner's rotation and scale do not rotate or scale the bounds. The active
/// listener selects the zone containing it with the smallest volume
/// (`room_size.x * room_size.y * room_size.z`), with ties broken by the lower
/// owner [`NodeId`]. Without a containing zone or active listener, a zone with
/// `falloff > 0` may still provide attenuated wet reverb, otherwise no reverb
/// is selected.
///
/// When no active zone contains the listener, active zones with `falloff > 0`
/// whose expanded axis-aligned bounds (`room_size / 2 + falloff` per axis) admit
/// the listener become outside candidates. For each candidate the outside
/// distance to the room box is
/// `d = sqrt(sum(max(|listener_axis - center_axis| - room_size_axis / 2, 0)^2))`
/// and `t = d / falloff`; candidates are ordered by ascending `t` (ties: smaller
/// room volume, then lower owner [`NodeId`]). If the selected `t >= 1` (including
/// expanded-box corner regions where Euclidean `d >= falloff`), the result is dry
/// (`None`). Otherwise the effective wet is
/// `wet * (1 - smoothstep(t))` with `smoothstep(t) = 3t^2 - 2t^3`; RT60,
/// pre-delay and damping are unchanged. Room-boundary points are inside their
/// zone (inclusive) and therefore keep full wet; `falloff == 0` preserves the
/// historical inside-only selection.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct AudioReverb {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<AudioReverbPreset>,
    pub room_size: [f32; 3],
    pub absorption: f32,
    pub wet: f32,
    pub damping: f32,
    pub pre_delay: f32,
    pub falloff: f32,
}
impl Default for AudioReverb {
    fn default() -> Self {
        Self {
            preset: None,
            room_size: [8.0, 3.0, 10.0],
            absorption: 0.3,
            wet: 0.25,
            damping: 0.25,
            pre_delay: 0.02,
            falloff: 2.0,
        }
    }
}
impl AudioReverb {
    /// Builds a descriptor from a Unity `AudioReverbZone` preset. Raw fields
    /// are filled from the documented preset row and `preset` is set; see
    /// [`Self::effective`] for the precedence rule.
    #[must_use]
    pub fn from_preset(preset: AudioReverbPreset) -> Self {
        let (room_size, absorption, wet, damping, pre_delay, falloff) =
            audio_reverb_preset_fields(preset);
        Self {
            preset: Some(preset),
            room_size,
            absorption,
            wet,
            damping,
            pre_delay,
            falloff,
        }
    }
    /// Effective descriptor: with `preset: Some(_)`, every raw field is
    /// ignored and the documented preset row is returned with `preset: None`;
    /// without a preset the raw fields are returned unchanged (`preset: None`).
    #[must_use]
    pub fn effective(&self) -> Self {
        match self.preset {
            Some(preset) => {
                let (room_size, absorption, wet, damping, pre_delay, falloff) =
                    audio_reverb_preset_fields(preset);
                Self {
                    preset: None,
                    room_size,
                    absorption,
                    wet,
                    damping,
                    pre_delay,
                    falloff,
                }
            }
            None => Self {
                preset: None,
                ..*self
            },
        }
    }
    /// Alias for [`Self::effective`].
    #[must_use]
    pub fn resolved(&self) -> Self {
        self.effective()
    }
    fn geometry_valid(&self) -> bool {
        self.room_size.iter().all(|size| {
            size.is_finite() && (AUDIO_REVERB_MIN_ROOM_M..=AUDIO_REVERB_MAX_ROOM_M).contains(size)
        }) && self.absorption.is_finite()
            && (AUDIO_REVERB_MIN_ABSORPTION..=AUDIO_REVERB_MAX_ABSORPTION)
                .contains(&self.absorption)
    }
    /// Sabine/Eyring RT60 for this room, checked against the mixer bounds.
    /// A set `preset` ignores the raw fields and uses the effective row.
    /// # Errors
    /// Rejects invalid room/absorption values or a derived RT60 outside
    /// `REVERB_MIN_RT60_SECONDS..=REVERB_MAX_RT60_SECONDS`.
    pub fn rt60_seconds(&self) -> Result<f32, voxy_audio::AudioError> {
        self.effective().rt60_seconds_raw()
    }
    fn rt60_seconds_raw(&self) -> Result<f32, voxy_audio::AudioError> {
        if !self.geometry_valid() {
            return Err(voxy_audio::AudioError::InvalidSpatial);
        }
        let [x, y, z] = self.room_size.map(f64::from);
        let volume = x * y * z;
        let surface_area = 2.0 * (x * y + x * z + y * z);
        let rt60 = sabine_eyring_rt60(volume as f32, surface_area as f32, self.absorption)?;
        if !rt60.is_finite() || !(REVERB_MIN_RT60_SECONDS..=REVERB_MAX_RT60_SECONDS).contains(&rt60)
        {
            return Err(voxy_audio::AudioError::InvalidSpatial);
        }
        Ok(rt60)
    }
    /// Whether effective room/absorption/wet/damping/pre-delay/falloff ranges
    /// and the derived RT60 are valid. A set `preset` ignores the raw fields.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.effective().valid_raw()
    }
    fn valid_raw(&self) -> bool {
        self.geometry_valid()
            && self.wet.is_finite()
            && (0.0..=1.0).contains(&self.wet)
            && self.damping.is_finite()
            && (0.0..=REVERB_MAX_DAMPING).contains(&self.damping)
            && self.pre_delay.is_finite()
            && (0.0..=REVERB_MAX_PRE_DELAY_SECONDS).contains(&self.pre_delay)
            && self.falloff.is_finite()
            && (0.0..=AUDIO_REVERB_MAX_FALLOFF_M).contains(&self.falloff)
            && self.rt60_seconds_raw().is_ok()
    }
    pub(super) fn settings_with_wet(
        &self,
        wet: f32,
    ) -> Result<ReverbSettings, voxy_audio::AudioError> {
        let effective = self.effective();
        if !effective.valid_raw() || !wet.is_finite() || !(0.0..=1.0).contains(&wet) {
            return Err(voxy_audio::AudioError::InvalidSpatial);
        }
        Ok(ReverbSettings {
            rt60_seconds: effective.rt60_seconds_raw()?,
            wet,
            damping: effective.damping,
            pre_delay: effective.pre_delay,
        })
    }
    /// Snapshot reverb settings derived from this descriptor; a set `preset`
    /// overrides the raw fields.
    /// # Errors
    /// Rejects invalid room/absorption/wet/damping/pre-delay/falloff values or an
    /// out-of-range RT60.
    pub fn settings(&self) -> Result<ReverbSettings, voxy_audio::AudioError> {
        let effective = self.effective();
        effective.settings_with_wet(effective.wet)
    }
}

/// Deserialization view that keeps omitted raw fields distinct from authored
/// values: preset-only documents fill omitted raw fields from the preset row,
/// while preset-less legacy documents still require room/absorption/wet and
/// default damping/pre-delay/falloff to `0.0`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AudioReverbWire {
    #[serde(default)]
    preset: Option<AudioReverbPreset>,
    #[serde(default)]
    room_size: Option<[f32; 3]>,
    #[serde(default)]
    absorption: Option<f32>,
    #[serde(default)]
    wet: Option<f32>,
    #[serde(default)]
    damping: Option<f32>,
    #[serde(default)]
    pre_delay: Option<f32>,
    #[serde(default)]
    falloff: Option<f32>,
}

impl AudioReverbWire {
    fn into_reverb(self) -> Result<AudioReverb, String> {
        if let Some(preset) = self.preset {
            let mut reverb = AudioReverb::from_preset(preset);
            if let Some(room_size) = self.room_size {
                reverb.room_size = room_size;
            }
            if let Some(absorption) = self.absorption {
                reverb.absorption = absorption;
            }
            if let Some(wet) = self.wet {
                reverb.wet = wet;
            }
            if let Some(damping) = self.damping {
                reverb.damping = damping;
            }
            if let Some(pre_delay) = self.pre_delay {
                reverb.pre_delay = pre_delay;
            }
            if let Some(falloff) = self.falloff {
                reverb.falloff = falloff;
            }
            return Ok(reverb);
        }
        Ok(AudioReverb {
            preset: None,
            room_size: self.room_size.ok_or("missing field `room_size`")?,
            absorption: self.absorption.ok_or("missing field `absorption`")?,
            wet: self.wet.ok_or("missing field `wet`")?,
            damping: self.damping.unwrap_or(0.0),
            pre_delay: self.pre_delay.unwrap_or(0.0),
            falloff: self.falloff.unwrap_or(0.0),
        })
    }
}

impl<'de> Deserialize<'de> for AudioReverb {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let wire = AudioReverbWire::deserialize(deserializer)?;
        wire.into_reverb().map_err(serde::de::Error::custom)
    }
}

/// Directional cone attached to an [`AudioSource`] owner.
///
/// Forward follows the source node's world-space local `-Z` axis (the same
/// right-handed `+Y` up / `-Z` forward convention as the engine camera and glTF;
/// the listener's `right` is local `+X`). Cone gain is `1.0` inside
/// `inner_cone_degrees`, falls smoothly to `outer_gain` at
/// `outer_cone_degrees`, and stays at `outer_gain` beyond it. Between the two
/// bounds, with `t = (angle - inner) / (outer - inner)`, the gain is
/// `1 + (outer_gain - 1) · t²(3 - 2t)` (smoothstep interpolation) where `angle`
/// is measured between the forward axis and the direction from source to
/// listener. An outer angle of `360` is a full sphere (`1.0`). A cone on a node
/// without an [`AudioSource`] is ignored by extraction after descriptor
/// validation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioCone {
    pub inner_cone_degrees: f32,
    pub outer_cone_degrees: f32,
    pub outer_gain: f32,
}
impl Default for AudioCone {
    fn default() -> Self {
        Self {
            inner_cone_degrees: AUDIO_CONE_DEFAULT_INNER_DEGREES,
            outer_cone_degrees: AUDIO_CONE_DEFAULT_OUTER_DEGREES,
            outer_gain: AUDIO_CONE_DEFAULT_OUTER_GAIN,
        }
    }
}
impl AudioCone {
    /// Whether the angles are finite, ordered, and within their authored ranges.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.inner_cone_degrees.is_finite()
            && self.outer_cone_degrees.is_finite()
            && self.outer_gain.is_finite()
            && (0.0..=360.0).contains(&self.inner_cone_degrees)
            && (self.inner_cone_degrees..=360.0).contains(&self.outer_cone_degrees)
            && (0.0..=1.0).contains(&self.outer_gain)
    }
}
