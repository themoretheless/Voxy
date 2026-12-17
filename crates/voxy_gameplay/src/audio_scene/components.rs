//! Listener atmosphere and mixer bus descriptors.

use serde::{Deserialize, Serialize};

use voxy_audio::{
    AIR_ABSORPTION_REFERENCE_PRESSURE_KPA, AIR_ABSORPTION_REFERENCE_RH_PCT,
    AIR_ABSORPTION_REFERENCE_TEMP_C, atmosphere_valid,
};

use super::{
    AUDIO_SOURCE_DOPPLER_LEVEL_MAX, AUDIO_SOURCE_DOPPLER_LEVEL_MIN, AUDIO_SOURCE_PAN_STEREO_MAX,
    AUDIO_SOURCE_PAN_STEREO_MIN, AUDIO_SOURCE_PITCH_MAX, AUDIO_SOURCE_PITCH_MIN,
    AUDIO_SOURCE_PRIORITY_DEFAULT, AUDIO_SOURCE_PRIORITY_MAX, AUDIO_SOURCE_SPATIAL_BLEND_MAX,
    AUDIO_SOURCE_SPATIAL_BLEND_MIN,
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
/// cutoff (a zero `near` is silent beyond a coincident listener). The source
/// `far` bound remains authored and validated for all modes.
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
}
impl AudioRolloffMode {
    /// Distance attenuation factor in `[0, 1]` for a valid source range and a
    /// finite nonnegative `distance_m`. Invalid arguments defensively return
    /// `0` rather than a nonfinite gain.
    #[must_use]
    pub fn attenuation(self, distance_m: f64, near: f32, far: f32) -> f64 {
        if !distance_m.is_finite()
            || distance_m < 0.0
            || !near.is_finite()
            || !far.is_finite()
            || near < 0.0
            || far <= near
        {
            return 0.0;
        }
        match self {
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
        }
    }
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
    pub near: f32,
    pub far: f32,
    /// Per-source post-mix reverb send in `[0, 1]`; `1.0` (default/legacy) is the
    /// full legacy send, `0.0` keeps the source dry-only.
    #[serde(default = "default_reverb_send")]
    pub reverb_send: f32,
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
    /// "Bypass Effects" semantics.
    #[serde(default)]
    pub bypass: bool,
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
    /// Doppler scale in `0.0..=1.0` (default `1.0`).
    ///
    /// `1.0` keeps the derived acoustic Doppler factor bit-exactly, `0.0`
    /// disables Doppler (multiplier `1.0`), and intermediate values linearly
    /// scale the shift: `1 + level * spatial_weight * (raw_doppler - 1)`.
    /// Doppler still requires `spatial == true`, an active listener and valid
    /// elapsed-time synchronisation, exactly as before.
    #[serde(default = "default_doppler_level")]
    pub doppler_level: f32,
}
fn default_reverb_send() -> f32 {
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
            near: 1.0,
            far: 20.0,
            reverb_send: 1.0,
            pitch: 1.0,
            mute: false,
            rolloff_mode: AudioRolloffMode::Legacy,
            priority: AUDIO_SOURCE_PRIORITY_DEFAULT,
            bypass: false,
            mixer_group: None,
            pan_stereo: 0.0,
            spatial_blend: None,
            doppler_level: 1.0,
        }
    }
}
impl AudioSource {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.import_settings.as_ref().is_none_or(|id| {
            !id.is_empty() && id.len() <= 1024 && !id.chars().any(char::is_control)
        }) && !self.asset.is_empty()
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
            && self.doppler_level.is_finite()
            && (AUDIO_SOURCE_DOPPLER_LEVEL_MIN..=AUDIO_SOURCE_DOPPLER_LEVEL_MAX)
                .contains(&self.doppler_level)
            && self
                .mixer_group
                .as_deref()
                .is_none_or(super::mixer::valid_mixer_name)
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
}
