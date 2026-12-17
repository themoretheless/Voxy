//! Listener atmosphere and mixer bus descriptors.

use serde::{Deserialize, Serialize};

use voxy_audio::{
    AIR_ABSORPTION_REFERENCE_PRESSURE_KPA, AIR_ABSORPTION_REFERENCE_RH_PCT,
    AIR_ABSORPTION_REFERENCE_TEMP_C, atmosphere_valid,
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
