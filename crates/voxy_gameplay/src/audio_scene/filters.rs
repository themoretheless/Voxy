//! Authored Unity-style audio filter components for an [`AudioSource`] owner.
//!
//! Each schema is an optional component attached to the same node as
//! `game.audio-source.v1`; any subset may be present and the fixed processing
//! order is distortion → low-pass → high-pass → chorus → echo → per-voice
//! reverb filter (see [`voxy_audio::AudioFilterSettings`]). Descriptors are
//! validated for every owner during extraction, including inactive ones; a
//! filter on a node without an `AudioSource` is an orphan and rejected.
//! Extraction converts each descriptor to its bounded DSP settings and carries
//! them in [`super::AudioSourceSnapshot::filters`]. Legacy scenes without
//! these components extract the default bypass with no filter state allocated.
//! `AudioReverbFilter` additionally accepts the shared
//! [`AudioReverbPreset`] through its optional `preset` field: when set, the
//! documented preset row overrides every raw reverb-filter field before
//! validation and extraction (see [`AudioReverbFilter::effective`]).
use super::{AudioReverbPreset, AudioSource};
use serde::{Deserialize, Serialize};
pub use voxy_audio::AUDIO_LOWPASS_CUTOFF_CURVE_MAX_ANCHORS;
use voxy_audio::{
    AUDIO_CHORUS_DELAY_MAX_MS, AUDIO_CHORUS_DELAY_MIN_MS, AUDIO_CHORUS_DEPTH_MAX,
    AUDIO_CHORUS_FEEDBACK_MAX, AUDIO_CHORUS_RATE_MAX_HZ, AUDIO_CHORUS_SPREAD_MAX_DEGREES,
    AUDIO_DISTORTION_LEVEL_MAX, AUDIO_ECHO_DECAY_RATIO_MAX, AUDIO_ECHO_DELAY_MAX_MS,
    AUDIO_ECHO_DELAY_MIN_MS, AUDIO_FILTER_CUTOFF_MAX_HZ, AUDIO_FILTER_CUTOFF_MIN_HZ,
    AUDIO_FILTER_RESONANCE_MAX, AUDIO_FILTER_RESONANCE_MIN, AUDIO_REVERB_FILTER_MAX_DECAY_HF_RATIO,
    AUDIO_REVERB_FILTER_MAX_DECAY_TIME, AUDIO_REVERB_FILTER_MAX_HF_REFERENCE_HZ,
    AUDIO_REVERB_FILTER_MAX_LF_REFERENCE_HZ, AUDIO_REVERB_FILTER_MAX_PRE_DELAY_SECONDS,
    AUDIO_REVERB_FILTER_MIN_DECAY_HF_RATIO, AUDIO_REVERB_FILTER_MIN_DECAY_TIME,
    AUDIO_REVERB_FILTER_MIN_HF_REFERENCE_HZ, AUDIO_REVERB_FILTER_MIN_LF_REFERENCE_HZ,
    AudioFilterSettings, AudioReverbFilterSettings, ChorusFilterSettings, DistortionFilterSettings,
    EchoFilterSettings, HighPassFilterSettings, LowPassFilterSettings,
    lowpass_custom_cutoff_curve_valid,
};

/// Authored low-pass biquad settings (`game.audio-lowpass.v1`).
///
/// `cutoff_hz` is finite within `AUDIO_FILTER_CUTOFF_MIN_HZ..=AUDIO_FILTER_CUTOFF_MAX_HZ`
/// (10 Hz..20 kHz) and `resonance` is the biquad Q within
/// `AUDIO_FILTER_RESONANCE_MIN..=AUDIO_FILTER_RESONANCE_MAX` (1..5, Unity's
/// `lowpassResonanceQ`). At mix rates where the cutoff is close to Nyquist the
/// coefficient design clamps to 45 % of the mixer rate. Processed after
/// distortion and before the high-pass/chorus/echo and the spatial chain.
///
/// `custom_cutoff_curve` is Unity's `AudioLowPassFilter.customCutoffCurve`
/// equivalent, expressed as uniformly spaced normalized-distance multipliers
/// instead of absolute Hz: unit `t = 0` is the source `near` bound (Unity
/// `minDistance`) and `t = 1` is `far` (Unity `maxDistance`). Each anchor is
/// finite in `0..=1`, at most
/// [`AUDIO_LOWPASS_CUTOFF_CURVE_MAX_ANCHORS`] anchors are accepted, and an
/// empty list is the default legacy constant-cutoff behavior (omitted from
/// JSON). A single anchor is a constant multiplier; between anchors the curve
/// is piecewise linear and the endpoints hold outside `0..=1`. A non-empty
/// curve resolves the effective cutoff
/// `clamp(cutoff_hz * curve(t), AUDIO_FILTER_CUTOFF_MIN_HZ..=AUDIO_FILTER_CUTOFF_MAX_HZ)`
/// and applies it to both the authored biquad and the combined spatial
/// low-pass (`min(curve, air absorption, occlusion muffle)`). Non-spatial
/// sources, sources without a listener, and a degenerate range use `t = 0`
/// (the first anchor).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioLowPassFilter {
    pub cutoff_hz: f32,
    pub resonance: f32,
    /// Optional custom distance cutoff curve: uniform `t = 0..=1` multiplier
    /// anchors (`0..=32` finite `0..=1` values). Empty/omitted = legacy.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_cutoff_curve: Vec<f32>,
}
impl Default for AudioLowPassFilter {
    fn default() -> Self {
        Self {
            cutoff_hz: 5000.0,
            resonance: 1.0,
            custom_cutoff_curve: Vec::new(),
        }
    }
}
impl AudioLowPassFilter {
    /// Whether the cutoff and resonance are finite and inside authored bounds.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.cutoff_hz.is_finite()
            && (AUDIO_FILTER_CUTOFF_MIN_HZ..=AUDIO_FILTER_CUTOFF_MAX_HZ).contains(&self.cutoff_hz)
            && self.resonance.is_finite()
            && (AUDIO_FILTER_RESONANCE_MIN..=AUDIO_FILTER_RESONANCE_MAX).contains(&self.resonance)
            && lowpass_custom_cutoff_curve_valid(&self.custom_cutoff_curve)
    }
    /// DSP settings derived from this descriptor.
    #[must_use]
    pub fn settings(&self) -> LowPassFilterSettings {
        LowPassFilterSettings {
            cutoff_hz: self.cutoff_hz,
            resonance: self.resonance,
            custom_cutoff_curve: self.custom_cutoff_curve.clone(),
            applied_cutoff_hz: None,
        }
    }
}

/// Authored high-pass biquad settings (`game.audio-highpass.v1`).
///
/// `cutoff_hz` is finite within 10 Hz..20 kHz and `resonance` is the biquad Q
/// within 1..5 (Unity's `highpassResonanceQ`). Processed after the low-pass
/// and before chorus/echo and the spatial chain.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioHighPassFilter {
    pub cutoff_hz: f32,
    pub resonance: f32,
}
impl Default for AudioHighPassFilter {
    fn default() -> Self {
        Self {
            cutoff_hz: 5000.0,
            resonance: 1.0,
        }
    }
}
impl AudioHighPassFilter {
    /// Whether the cutoff and resonance are finite and inside authored bounds.
    #[must_use]
    pub fn valid(self) -> bool {
        self.cutoff_hz.is_finite()
            && (AUDIO_FILTER_CUTOFF_MIN_HZ..=AUDIO_FILTER_CUTOFF_MAX_HZ).contains(&self.cutoff_hz)
            && self.resonance.is_finite()
            && (AUDIO_FILTER_RESONANCE_MIN..=AUDIO_FILTER_RESONANCE_MAX).contains(&self.resonance)
    }
    /// DSP settings derived from this descriptor.
    #[must_use]
    pub fn settings(self) -> HighPassFilterSettings {
        HighPassFilterSettings {
            cutoff_hz: self.cutoff_hz,
            resonance: self.resonance,
        }
    }
}

/// Authored distortion filter settings (`game.audio-distortion.v1`).
///
/// `distortion_level` is finite within `0..=1`; `0.0` is an exact bypass. The
/// DSP is a memoryless normalized `tanh` waveshaper mixed by the level (odd
/// harmonics, output bounded to `[-1, 1]`), processed first in the authored
/// chain.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioDistortionFilter {
    pub distortion_level: f32,
}
impl Default for AudioDistortionFilter {
    fn default() -> Self {
        Self {
            distortion_level: 0.5,
        }
    }
}
impl AudioDistortionFilter {
    /// Whether the distortion level is finite and inside `0..=1`.
    #[must_use]
    pub fn valid(self) -> bool {
        self.distortion_level.is_finite()
            && (0.0..=AUDIO_DISTORTION_LEVEL_MAX).contains(&self.distortion_level)
    }
    /// DSP settings derived from this descriptor.
    #[must_use]
    pub fn settings(self) -> DistortionFilterSettings {
        DistortionFilterSettings {
            distortion_level: self.distortion_level,
        }
    }
}

/// Authored echo filter settings (`game.audio-echo.v1`).
///
/// `delay_ms` is finite within 10..=5000 ms (a bounded per-voice delay line),
/// `decay_ratio` is finite within `0..=AUDIO_ECHO_DECAY_RATIO_MAX` (0.99; the
/// upper bound keeps the feedback loop's steady state finite), and
/// `wet_mix`/`dry_mix` are finite within `0..=1`. Output is
/// `input * dry_mix + delayed * wet_mix`; feedback writes
/// `input + delayed * decay_ratio`. A non-looping voice drains its echo tail
/// with zero input for at most 4 s (`AUDIO_ECHO_MAX_TAIL_SECONDS`) or until
/// repeats fall below -60 dB, whichever is shorter; later repeats are truncated.
/// The full 5000 ms delay is accepted, but a delay longer than the 4 s tail cap
/// emits no untruncated repeat after a one-shot clip ends.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioEchoFilter {
    pub delay_ms: f32,
    pub decay_ratio: f32,
    pub wet_mix: f32,
    pub dry_mix: f32,
}
impl Default for AudioEchoFilter {
    fn default() -> Self {
        Self {
            delay_ms: 500.0,
            decay_ratio: 0.5,
            wet_mix: 1.0,
            dry_mix: 1.0,
        }
    }
}
impl AudioEchoFilter {
    /// Whether every field is finite and inside authored bounds.
    #[must_use]
    pub fn valid(self) -> bool {
        self.delay_ms.is_finite()
            && (AUDIO_ECHO_DELAY_MIN_MS..=AUDIO_ECHO_DELAY_MAX_MS).contains(&self.delay_ms)
            && self.decay_ratio.is_finite()
            && (0.0..=AUDIO_ECHO_DECAY_RATIO_MAX).contains(&self.decay_ratio)
            && self.wet_mix.is_finite()
            && (0.0..=1.0).contains(&self.wet_mix)
            && self.dry_mix.is_finite()
            && (0.0..=1.0).contains(&self.dry_mix)
    }
    /// DSP settings derived from this descriptor.
    #[must_use]
    pub fn settings(self) -> EchoFilterSettings {
        EchoFilterSettings {
            delay_ms: self.delay_ms,
            decay_ratio: self.decay_ratio,
            wet_mix: self.wet_mix,
            dry_mix: self.dry_mix,
        }
    }
}

/// Authored chorus filter settings (`game.audio-chorus.v1`).
///
/// `delay_ms` is finite within 5..=100 ms, `rate_hz` within 0..=20 Hz, `depth`
/// within `0..=1` (fraction of the base delay used as modulation), `wet_mix`
/// and `dry_mix` within `0..=1`, and `spread_degrees` within 0..=180 (right-ear
/// LFO phase offset; omitted JSON defaults to 0). The instantaneous delay is
/// `delay_ms * (1 + depth / 2 * sin(2*pi*(phase + ear_offset)))`, read by
/// linear interpolation from a bounded stereo delay line. `feedback` within
/// `0..=AUDIO_CHORUS_FEEDBACK_MAX` (omitted JSON defaults to legacy 0) feeds the
/// first delayed voice back into the delay-line write; optional `wet_mix_2`
/// and `wet_mix_3` in `0..=1` (omitted JSON defaults to 0) add a second and
/// third modulated tap at LFO phase offsets 1/3 and 2/3 turn. Processed after
/// the biquads and before echo and the spatial chain; all three omitted
/// defaults are the exact legacy one-tap, no-feedback path.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioChorusFilter {
    pub delay_ms: f32,
    pub rate_hz: f32,
    pub depth: f32,
    pub wet_mix: f32,
    pub dry_mix: f32,
    #[serde(default)]
    pub spread_degrees: f32,
    #[serde(default)]
    pub feedback: f32,
    #[serde(default)]
    pub wet_mix_2: f32,
    #[serde(default)]
    pub wet_mix_3: f32,
}
impl Default for AudioChorusFilter {
    fn default() -> Self {
        Self {
            delay_ms: 40.0,
            rate_hz: 0.8,
            depth: 0.03,
            wet_mix: 0.5,
            dry_mix: 0.5,
            spread_degrees: 0.0,
            feedback: 0.0,
            wet_mix_2: 0.0,
            wet_mix_3: 0.0,
        }
    }
}
impl AudioChorusFilter {
    /// Whether every field is finite and inside authored bounds.
    #[must_use]
    pub fn valid(self) -> bool {
        self.delay_ms.is_finite()
            && (AUDIO_CHORUS_DELAY_MIN_MS..=AUDIO_CHORUS_DELAY_MAX_MS).contains(&self.delay_ms)
            && self.rate_hz.is_finite()
            && (0.0..=AUDIO_CHORUS_RATE_MAX_HZ).contains(&self.rate_hz)
            && self.depth.is_finite()
            && (0.0..=AUDIO_CHORUS_DEPTH_MAX).contains(&self.depth)
            && self.wet_mix.is_finite()
            && (0.0..=1.0).contains(&self.wet_mix)
            && self.dry_mix.is_finite()
            && (0.0..=1.0).contains(&self.dry_mix)
            && self.spread_degrees.is_finite()
            && (0.0..=AUDIO_CHORUS_SPREAD_MAX_DEGREES).contains(&self.spread_degrees)
            && self.feedback.is_finite()
            && (0.0..=AUDIO_CHORUS_FEEDBACK_MAX).contains(&self.feedback)
            && self.wet_mix_2.is_finite()
            && (0.0..=1.0).contains(&self.wet_mix_2)
            && self.wet_mix_3.is_finite()
            && (0.0..=1.0).contains(&self.wet_mix_3)
    }
    /// DSP settings derived from this descriptor.
    #[must_use]
    pub fn settings(self) -> ChorusFilterSettings {
        ChorusFilterSettings {
            delay_ms: self.delay_ms,
            rate_hz: self.rate_hz,
            depth: self.depth,
            wet_mix: self.wet_mix,
            dry_mix: self.dry_mix,
            spread_degrees: self.spread_degrees,
            feedback: self.feedback,
            wet_mix_2: self.wet_mix_2,
            wet_mix_3: self.wet_mix_3,
        }
    }
}

/// Authored per-voice Unity-style reverb filter (`game.audio-reverb-filter.v1`).
///
/// The bounded approximation is an early-reflection tap bank plus a stereo
/// Schroeder comb/all-pass late network (see [`voxy_audio::AudioReverbFilterSettings`]
/// and the `voxy_audio::reverb_filter` module docs). Levels are linear
/// `0..=1` (not Unity's mB dB encodings): `dry_level`, `room`, `room_hf`,
/// `reflections_level` and `reverb_level` are unit gains, `decay_time` is
/// `0.1..=20` s and `decay_hf_ratio` is `0.1..=2.0`, `reflections_delay` and
/// `reverb_delay` are `0..=0.5` s, `diffusion` is `0..=1`, `density` is
/// `0..=100`, `hf_reference` is `1000..=20000` Hz and `lf_reference` is
/// `20..=1000` Hz (validated but neutral: the low-frequency branch is not
/// modelled). `room` scales the fixed delay tunings by `0.5 + room`; changing
/// it (or either pre-delay) rebuilds the reverb delay lines. The default
/// descriptor is a dry bypass (`dry_level == 1`, both wet levels `0`); it
/// extracts to `reverb_filter: None`, exactly like an absent component, and
/// adds no drain tail. Processed after echo and before the spatial chain.
///
/// Optional `preset` selects a Unity `AudioReverbPreset` name (the same
/// 24-entry enum used by [`super::AudioReverb`]). When it is `Some`, the
/// preset row is the only source of truth: every raw field above (including
/// its range validation) is ignored, so an invalid authored raw value cannot
/// fail validation while a preset is active. [`Self::effective`] resolves that
/// precedence deterministically and returns the resolved descriptor with
/// `preset: None`; validation, extraction and [`Self::settings`] all use the
/// effective descriptor. When `preset` is `None`, raw fields behave exactly as
/// before. `preset` is omitted from JSON when `None`, so legacy serialization
/// is unchanged; a preset-only document such as `{"preset":"cave"}` is valid
/// (omitted raw fields are filled from the preset row on deserialization),
/// while legacy documents missing a raw field still fail. Unknown fields and
/// unknown preset names are rejected.
///
/// # Preset approximation
///
/// The preset rows are a documented Voxy approximation, not a Unity bit-exact
/// port (Unity's reverb circuit is proprietary; the anchors are the same
/// public I3DL2/EAX environment-preset rows, `dsound.h`
/// `I3DL2_ENVIRONMENT_PRESET_*` with `lRoom`/`lRoomHF`/`flDecayTime`/.../
/// `flHFReference` columns, used by [`AudioReverbPreset`]). Each row is scaled
/// into this bounded filter model:
///
/// * `decay_time = flDecayTime` and `decay_hf_ratio = flDecayHFRatio` (direct
///   anchors, already inside Voxy's ranges);
/// * `room = clamp01(ln(flDecayTime / 0.1) / ln(200))` — a log-compressed
///   room-size proxy (0.1 s → 0, 20 s → 1) scaling the fixed 0.5..=1.5× delay
///   tunings (the I3DL2 `lRoom` anchor is a constant -1000 mB for all presets
///   and Voxy's `room` is a size, so it is not mapped directly);
/// * `room_hf = clamp01(-lRoomHF / 6000)` — the 0..=6000 mB HF absorption
///   anchor;
/// * `reflections_level = clamp01(10^(lReflections / 2000))` — mB to linear
///   amplitude;
/// * `reverb_level = clamp01(0.63 · 10^((lRoom + lReverb) / 2000))` — the same
///   calibrated I3DL2 mB to linear conversion as the zone preset wet column
///   (`generic` 0.251, `cave` 0.141, ..., `city` 0.016; `lRoom` is -1000 mB
///   for every row, and only `underwater` +1700 mB saturates at 1.0);
/// * `reflections_delay = flReflectionsDelay` and
///   `reverb_delay = flReverbDelay` in seconds;
/// * `diffusion = flDiffusion / 100` and `density = flDensity` (0..=100);
/// * `hf_reference = flHFReference` (5000 Hz in every row) and
///   `lf_reference = 250 Hz` (the I3DL2 preset rows carry no LF-reference
///   anchor and Voxy's LF branch is neutral); `roomLF` and
///   `roomRolloffFactor` are not modelled;
/// * `dry_level = 1.0` (I3DL2 has no dry-gain anchor; Unity's `dryLevel`
///   default is 0 mB = unity).
///
/// `dry_level = 1.0`, `hf_reference = 5000 Hz` and `lf_reference = 250 Hz`
/// for every row. `default` is Voxy's legacy dry-bypass descriptor
/// ([`AudioReverbFilter::default`]), not a Unity preset; every other row is
/// non-bypass. Values are rounded to three decimals.
///
/// | preset | room | room_hf | decay_time | decay_hf_ratio | reflections_level | reflections_delay | reverb_level | reverb_delay | diffusion | density |
/// |---|---|---|---|---|---|---|---|---|---|---|
/// | `default` | 0.500 | 0.000 | 1.00 | 0.50 | 0.000 | 0.000 | 0.000 | 0.000 | 1.00 | 100 |
/// | `generic` | 0.510 | 0.017 | 1.49 | 0.83 | 0.050 | 0.007 | 0.251 | 0.011 | 1.00 | 100 |
/// | `padded_cell` | 0.100 | 1.000 | 0.17 | 0.10 | 0.250 | 0.001 | 0.253 | 0.002 | 1.00 | 100 |
/// | `room` | 0.262 | 0.076 | 0.40 | 0.83 | 0.150 | 0.002 | 0.212 | 0.003 | 1.00 | 100 |
/// | `bathroom` | 0.510 | 0.200 | 1.49 | 0.54 | 0.653 | 0.007 | 0.652 | 0.011 | 1.00 | 60 |
/// | `livingroom` | 0.304 | 1.000 | 0.50 | 0.10 | 0.205 | 0.003 | 0.056 | 0.004 | 1.00 | 100 |
/// | `stoneroom` | 0.593 | 0.050 | 2.31 | 0.64 | 0.441 | 0.012 | 0.219 | 0.017 | 1.00 | 100 |
/// | `auditorium` | 0.711 | 0.079 | 4.32 | 0.59 | 0.403 | 0.020 | 0.143 | 0.030 | 1.00 | 100 |
/// | `concerthall` | 0.692 | 0.083 | 3.92 | 0.70 | 0.243 | 0.020 | 0.199 | 0.029 | 1.00 | 100 |
/// | `cave` | 0.636 | 0.000 | 2.91 | 1.30 | 0.500 | 0.015 | 0.141 | 0.022 | 1.00 | 100 |
/// | `arena` | 0.808 | 0.116 | 7.24 | 0.33 | 0.261 | 0.020 | 0.203 | 0.030 | 1.00 | 100 |
/// | `hangar` | 0.870 | 0.167 | 10.05 | 0.23 | 0.500 | 0.020 | 0.250 | 0.030 | 1.00 | 100 |
/// | `carpeted_hallway` | 0.207 | 0.667 | 0.30 | 0.10 | 0.121 | 0.002 | 0.031 | 0.030 | 1.00 | 100 |
/// | `hallway` | 0.510 | 0.050 | 1.49 | 0.59 | 0.246 | 0.007 | 0.331 | 0.011 | 1.00 | 100 |
/// | `stone_corridor` | 0.622 | 0.040 | 2.70 | 0.79 | 0.247 | 0.013 | 0.314 | 0.020 | 1.00 | 100 |
/// | `alley` | 0.510 | 0.045 | 1.49 | 0.86 | 0.250 | 0.007 | 0.198 | 0.011 | 1.00 | 100 |
/// | `forest` | 0.510 | 0.550 | 1.49 | 0.54 | 0.052 | 0.162 | 0.098 | 0.088 | 0.79 | 100 |
/// | `city` | 0.510 | 0.133 | 1.49 | 0.67 | 0.073 | 0.007 | 0.016 | 0.011 | 0.50 | 100 |
/// | `mountains` | 0.510 | 0.417 | 1.49 | 0.21 | 0.041 | 0.300 | 0.020 | 0.100 | 0.27 | 100 |
/// | `quarry` | 0.510 | 0.167 | 1.49 | 0.83 | 0.000 | 0.061 | 0.354 | 0.025 | 1.00 | 100 |
/// | `plain` | 0.510 | 0.333 | 1.49 | 0.50 | 0.058 | 0.179 | 0.011 | 0.100 | 0.21 | 100 |
/// | `parking_lot` | 0.529 | 0.000 | 1.65 | 1.50 | 0.208 | 0.008 | 0.053 | 0.012 | 1.00 | 100 |
/// | `sewer_pipe` | 0.630 | 0.167 | 2.81 | 0.14 | 1.000 | 0.014 | 0.420 | 0.021 | 0.80 | 60 |
/// | `underwater` | 0.510 | 0.667 | 1.49 | 0.10 | 0.596 | 0.007 | 1.000 | 0.011 | 1.00 | 100 |
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct AudioReverbFilter {
    /// Optional Unity `AudioReverbPreset` name; when set, every raw field
    /// below is ignored (including its validation) and the documented preset
    /// row is the only source of truth. Omitted from JSON when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<AudioReverbPreset>,
    /// Linear dry gain in `0..=1` (default/unity `1.0`).
    pub dry_level: f32,
    /// Room size in `0..=1`; scales reflection/comb/all-pass delays by
    /// `0.5 + room`.
    pub room: f32,
    /// Extra high-frequency room absorption in `0..=1` (`0.0` = none).
    pub room_hf: f32,
    /// Mid/low-band RT60 in seconds (`0.1..=20`).
    pub decay_time: f32,
    /// High-band decay relative to `decay_time` (`0.1..=2.0`).
    pub decay_hf_ratio: f32,
    /// Linear early-reflection level in `0..=1`.
    pub reflections_level: f32,
    /// Early-reflection pre-delay in seconds (`0..=0.5`).
    pub reflections_delay: f32,
    /// Linear late-reverb level in `0..=1`.
    pub reverb_level: f32,
    /// Late-reverb pre-delay in seconds (`0..=0.5`).
    pub reverb_delay: f32,
    /// All-pass diffusion in `0..=1` (coefficient `0.7 * diffusion`).
    pub diffusion: f32,
    /// Active comb/early-tap density in `0..=100`.
    pub density: f32,
    /// High-band damping crossover in Hz (`1000..=20000`).
    pub hf_reference: f32,
    /// Low-frequency reference in Hz (`20..=1000`); validated, currently
    /// neutral (no low-frequency branch).
    pub lf_reference: f32,
}
impl Default for AudioReverbFilter {
    /// Dry bypass: unity dry, no early reflections, no late reverb.
    fn default() -> Self {
        let settings = AudioReverbFilterSettings::default();
        Self {
            preset: None,
            dry_level: settings.dry_level,
            room: settings.room,
            room_hf: settings.room_hf,
            decay_time: settings.decay_time,
            decay_hf_ratio: settings.decay_hf_ratio,
            reflections_level: settings.reflections_level,
            reflections_delay: settings.reflections_delay,
            reverb_level: settings.reverb_level,
            reverb_delay: settings.reverb_delay,
            diffusion: settings.diffusion,
            density: settings.density,
            hf_reference: settings.hf_reference,
            lf_reference: settings.lf_reference,
        }
    }
}
impl AudioReverbFilter {
    /// Builds a descriptor from a Unity `AudioReverbPreset`. Raw fields are
    /// filled from the documented preset row and `preset` is set; see
    /// [`Self::effective`] for the precedence rule.
    #[must_use]
    pub fn from_preset(preset: AudioReverbPreset) -> Self {
        let settings = audio_reverb_filter_preset_fields(preset);
        Self {
            preset: Some(preset),
            dry_level: settings.dry_level,
            room: settings.room,
            room_hf: settings.room_hf,
            decay_time: settings.decay_time,
            decay_hf_ratio: settings.decay_hf_ratio,
            reflections_level: settings.reflections_level,
            reflections_delay: settings.reflections_delay,
            reverb_level: settings.reverb_level,
            reverb_delay: settings.reverb_delay,
            diffusion: settings.diffusion,
            density: settings.density,
            hf_reference: settings.hf_reference,
            lf_reference: settings.lf_reference,
        }
    }
    /// Effective descriptor: with `preset: Some(_)`, every raw field is
    /// ignored and the documented preset row is returned with `preset: None`;
    /// without a preset the raw fields are returned unchanged (`preset: None`).
    #[must_use]
    pub fn effective(&self) -> Self {
        match self.preset {
            Some(preset) => {
                let settings = audio_reverb_filter_preset_fields(preset);
                Self {
                    preset: None,
                    dry_level: settings.dry_level,
                    room: settings.room,
                    room_hf: settings.room_hf,
                    decay_time: settings.decay_time,
                    decay_hf_ratio: settings.decay_hf_ratio,
                    reflections_level: settings.reflections_level,
                    reflections_delay: settings.reflections_delay,
                    reverb_level: settings.reverb_level,
                    reverb_delay: settings.reverb_delay,
                    diffusion: settings.diffusion,
                    density: settings.density,
                    hf_reference: settings.hf_reference,
                    lf_reference: settings.lf_reference,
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
    /// Whether the effective fields are finite and inside their authored
    /// ranges. A set `preset` ignores the raw fields and uses the preset row.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.effective().valid_raw()
    }
    fn valid_raw(&self) -> bool {
        let in_unit = |value: f32| value.is_finite() && (0.0..=1.0).contains(&value);
        in_unit(self.dry_level)
            && in_unit(self.room)
            && in_unit(self.room_hf)
            && self.decay_time.is_finite()
            && (AUDIO_REVERB_FILTER_MIN_DECAY_TIME..=AUDIO_REVERB_FILTER_MAX_DECAY_TIME)
                .contains(&self.decay_time)
            && self.decay_hf_ratio.is_finite()
            && (AUDIO_REVERB_FILTER_MIN_DECAY_HF_RATIO..=AUDIO_REVERB_FILTER_MAX_DECAY_HF_RATIO)
                .contains(&self.decay_hf_ratio)
            && in_unit(self.reflections_level)
            && self.reflections_delay.is_finite()
            && (0.0..=AUDIO_REVERB_FILTER_MAX_PRE_DELAY_SECONDS).contains(&self.reflections_delay)
            && in_unit(self.reverb_level)
            && self.reverb_delay.is_finite()
            && (0.0..=AUDIO_REVERB_FILTER_MAX_PRE_DELAY_SECONDS).contains(&self.reverb_delay)
            && in_unit(self.diffusion)
            && self.density.is_finite()
            && (0.0..=100.0).contains(&self.density)
            && self.hf_reference.is_finite()
            && (AUDIO_REVERB_FILTER_MIN_HF_REFERENCE_HZ..=AUDIO_REVERB_FILTER_MAX_HF_REFERENCE_HZ)
                .contains(&self.hf_reference)
            && self.lf_reference.is_finite()
            && (AUDIO_REVERB_FILTER_MIN_LF_REFERENCE_HZ..=AUDIO_REVERB_FILTER_MAX_LF_REFERENCE_HZ)
                .contains(&self.lf_reference)
    }
    /// DSP settings derived from this descriptor; a set `preset` overrides
    /// the raw fields.
    #[must_use]
    pub fn settings(self) -> AudioReverbFilterSettings {
        let effective = self.effective();
        AudioReverbFilterSettings {
            dry_level: effective.dry_level,
            room: effective.room,
            room_hf: effective.room_hf,
            decay_time: effective.decay_time,
            decay_hf_ratio: effective.decay_hf_ratio,
            reflections_level: effective.reflections_level,
            reflections_delay: effective.reflections_delay,
            reverb_level: effective.reverb_level,
            reverb_delay: effective.reverb_delay,
            diffusion: effective.diffusion,
            density: effective.density,
            hf_reference: effective.hf_reference,
            lf_reference: effective.lf_reference,
        }
    }
}

/// Effective Voxy filter settings for a preset; matches the table on
/// [`AudioReverbFilter`].
#[expect(
    clippy::too_many_lines,
    reason = "documents the 24 I3DL2-derived preset rows as one auditable table"
)]
const fn audio_reverb_filter_preset_fields(preset: AudioReverbPreset) -> AudioReverbFilterSettings {
    match preset {
        AudioReverbPreset::Default => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.5,
            room_hf: 0.0,
            decay_time: 1.0,
            decay_hf_ratio: 0.5,
            reflections_level: 0.0,
            reflections_delay: 0.0,
            reverb_level: 0.0,
            reverb_delay: 0.0,
            diffusion: 1.0,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::Generic => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.510,
            room_hf: 0.017,
            decay_time: 1.49,
            decay_hf_ratio: 0.83,
            reflections_level: 0.050,
            reflections_delay: 0.007,
            reverb_level: 0.251,
            reverb_delay: 0.011,
            diffusion: 1.00,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::PaddedCell => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.100,
            room_hf: 1.000,
            decay_time: 0.17,
            decay_hf_ratio: 0.10,
            reflections_level: 0.250,
            reflections_delay: 0.001,
            reverb_level: 0.253,
            reverb_delay: 0.002,
            diffusion: 1.00,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::Room => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.262,
            room_hf: 0.076,
            decay_time: 0.40,
            decay_hf_ratio: 0.83,
            reflections_level: 0.150,
            reflections_delay: 0.002,
            reverb_level: 0.212,
            reverb_delay: 0.003,
            diffusion: 1.00,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::Bathroom => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.510,
            room_hf: 0.200,
            decay_time: 1.49,
            decay_hf_ratio: 0.54,
            reflections_level: 0.653,
            reflections_delay: 0.007,
            reverb_level: 0.652,
            reverb_delay: 0.011,
            diffusion: 1.00,
            density: 60.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::Livingroom => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.304,
            room_hf: 1.000,
            decay_time: 0.50,
            decay_hf_ratio: 0.10,
            reflections_level: 0.205,
            reflections_delay: 0.003,
            reverb_level: 0.056,
            reverb_delay: 0.004,
            diffusion: 1.00,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::Stoneroom => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.593,
            room_hf: 0.050,
            decay_time: 2.31,
            decay_hf_ratio: 0.64,
            reflections_level: 0.441,
            reflections_delay: 0.012,
            reverb_level: 0.219,
            reverb_delay: 0.017,
            diffusion: 1.00,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::Auditorium => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.711,
            room_hf: 0.079,
            decay_time: 4.32,
            decay_hf_ratio: 0.59,
            reflections_level: 0.403,
            reflections_delay: 0.020,
            reverb_level: 0.143,
            reverb_delay: 0.030,
            diffusion: 1.00,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::Concerthall => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.692,
            room_hf: 0.083,
            decay_time: 3.92,
            decay_hf_ratio: 0.70,
            reflections_level: 0.243,
            reflections_delay: 0.020,
            reverb_level: 0.199,
            reverb_delay: 0.029,
            diffusion: 1.00,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::Cave => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.636,
            room_hf: 0.000,
            decay_time: 2.91,
            decay_hf_ratio: 1.30,
            reflections_level: 0.500,
            reflections_delay: 0.015,
            reverb_level: 0.141,
            reverb_delay: 0.022,
            diffusion: 1.00,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::Arena => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.808,
            room_hf: 0.116,
            decay_time: 7.24,
            decay_hf_ratio: 0.33,
            reflections_level: 0.261,
            reflections_delay: 0.020,
            reverb_level: 0.203,
            reverb_delay: 0.030,
            diffusion: 1.00,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::Hangar => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.870,
            room_hf: 0.167,
            decay_time: 10.05,
            decay_hf_ratio: 0.23,
            reflections_level: 0.500,
            reflections_delay: 0.020,
            reverb_level: 0.250,
            reverb_delay: 0.030,
            diffusion: 1.00,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::CarpetedHallway => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.207,
            room_hf: 0.667,
            decay_time: 0.30,
            decay_hf_ratio: 0.10,
            reflections_level: 0.121,
            reflections_delay: 0.002,
            reverb_level: 0.031,
            reverb_delay: 0.030,
            diffusion: 1.00,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::Hallway => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.510,
            room_hf: 0.050,
            decay_time: 1.49,
            decay_hf_ratio: 0.59,
            reflections_level: 0.246,
            reflections_delay: 0.007,
            reverb_level: 0.331,
            reverb_delay: 0.011,
            diffusion: 1.00,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::StoneCorridor => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.622,
            room_hf: 0.040,
            decay_time: 2.70,
            decay_hf_ratio: 0.79,
            reflections_level: 0.247,
            reflections_delay: 0.013,
            reverb_level: 0.314,
            reverb_delay: 0.020,
            diffusion: 1.00,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::Alley => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.510,
            room_hf: 0.045,
            decay_time: 1.49,
            decay_hf_ratio: 0.86,
            reflections_level: 0.250,
            reflections_delay: 0.007,
            reverb_level: 0.198,
            reverb_delay: 0.011,
            diffusion: 1.00,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::Forest => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.510,
            room_hf: 0.550,
            decay_time: 1.49,
            decay_hf_ratio: 0.54,
            reflections_level: 0.052,
            reflections_delay: 0.162,
            reverb_level: 0.098,
            reverb_delay: 0.088,
            diffusion: 0.79,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::City => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.510,
            room_hf: 0.133,
            decay_time: 1.49,
            decay_hf_ratio: 0.67,
            reflections_level: 0.073,
            reflections_delay: 0.007,
            reverb_level: 0.016,
            reverb_delay: 0.011,
            diffusion: 0.50,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::Mountains => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.510,
            room_hf: 0.417,
            decay_time: 1.49,
            decay_hf_ratio: 0.21,
            reflections_level: 0.041,
            reflections_delay: 0.300,
            reverb_level: 0.020,
            reverb_delay: 0.100,
            diffusion: 0.27,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::Quarry => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.510,
            room_hf: 0.167,
            decay_time: 1.49,
            decay_hf_ratio: 0.83,
            reflections_level: 0.000,
            reflections_delay: 0.061,
            reverb_level: 0.354,
            reverb_delay: 0.025,
            diffusion: 1.00,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::Plain => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.510,
            room_hf: 0.333,
            decay_time: 1.49,
            decay_hf_ratio: 0.50,
            reflections_level: 0.058,
            reflections_delay: 0.179,
            reverb_level: 0.011,
            reverb_delay: 0.100,
            diffusion: 0.21,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::ParkingLot => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.529,
            room_hf: 0.000,
            decay_time: 1.65,
            decay_hf_ratio: 1.50,
            reflections_level: 0.208,
            reflections_delay: 0.008,
            reverb_level: 0.053,
            reverb_delay: 0.012,
            diffusion: 1.00,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::SewerPipe => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.630,
            room_hf: 0.167,
            decay_time: 2.81,
            decay_hf_ratio: 0.14,
            reflections_level: 1.000,
            reflections_delay: 0.014,
            reverb_level: 0.420,
            reverb_delay: 0.021,
            diffusion: 0.80,
            density: 60.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
        AudioReverbPreset::Underwater => AudioReverbFilterSettings {
            dry_level: 1.0,
            room: 0.510,
            room_hf: 0.667,
            decay_time: 1.49,
            decay_hf_ratio: 0.10,
            reflections_level: 0.596,
            reflections_delay: 0.007,
            reverb_level: 1.000,
            reverb_delay: 0.011,
            diffusion: 1.00,
            density: 100.0,
            hf_reference: 5_000.0,
            lf_reference: 250.0,
        },
    }
}

/// Deserialization view that keeps omitted raw fields distinct from authored
/// values: preset-only documents fill omitted raw fields from the preset row,
/// while preset-less legacy documents still require all 13 raw fields.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AudioReverbFilterWire {
    #[serde(default)]
    preset: Option<AudioReverbPreset>,
    #[serde(default)]
    dry_level: Option<f32>,
    #[serde(default)]
    room: Option<f32>,
    #[serde(default)]
    room_hf: Option<f32>,
    #[serde(default)]
    decay_time: Option<f32>,
    #[serde(default)]
    decay_hf_ratio: Option<f32>,
    #[serde(default)]
    reflections_level: Option<f32>,
    #[serde(default)]
    reflections_delay: Option<f32>,
    #[serde(default)]
    reverb_level: Option<f32>,
    #[serde(default)]
    reverb_delay: Option<f32>,
    #[serde(default)]
    diffusion: Option<f32>,
    #[serde(default)]
    density: Option<f32>,
    #[serde(default)]
    hf_reference: Option<f32>,
    #[serde(default)]
    lf_reference: Option<f32>,
}

impl AudioReverbFilterWire {
    fn into_filter(self) -> Result<AudioReverbFilter, String> {
        if let Some(preset) = self.preset {
            let mut filter = AudioReverbFilter::from_preset(preset);
            if let Some(dry_level) = self.dry_level {
                filter.dry_level = dry_level;
            }
            if let Some(room) = self.room {
                filter.room = room;
            }
            if let Some(room_hf) = self.room_hf {
                filter.room_hf = room_hf;
            }
            if let Some(decay_time) = self.decay_time {
                filter.decay_time = decay_time;
            }
            if let Some(decay_hf_ratio) = self.decay_hf_ratio {
                filter.decay_hf_ratio = decay_hf_ratio;
            }
            if let Some(reflections_level) = self.reflections_level {
                filter.reflections_level = reflections_level;
            }
            if let Some(reflections_delay) = self.reflections_delay {
                filter.reflections_delay = reflections_delay;
            }
            if let Some(reverb_level) = self.reverb_level {
                filter.reverb_level = reverb_level;
            }
            if let Some(reverb_delay) = self.reverb_delay {
                filter.reverb_delay = reverb_delay;
            }
            if let Some(diffusion) = self.diffusion {
                filter.diffusion = diffusion;
            }
            if let Some(density) = self.density {
                filter.density = density;
            }
            if let Some(hf_reference) = self.hf_reference {
                filter.hf_reference = hf_reference;
            }
            if let Some(lf_reference) = self.lf_reference {
                filter.lf_reference = lf_reference;
            }
            return Ok(filter);
        }
        Ok(AudioReverbFilter {
            preset: None,
            dry_level: self.dry_level.ok_or("missing field `dry_level`")?,
            room: self.room.ok_or("missing field `room`")?,
            room_hf: self.room_hf.ok_or("missing field `room_hf`")?,
            decay_time: self.decay_time.ok_or("missing field `decay_time`")?,
            decay_hf_ratio: self
                .decay_hf_ratio
                .ok_or("missing field `decay_hf_ratio`")?,
            reflections_level: self
                .reflections_level
                .ok_or("missing field `reflections_level`")?,
            reflections_delay: self
                .reflections_delay
                .ok_or("missing field `reflections_delay`")?,
            reverb_level: self.reverb_level.ok_or("missing field `reverb_level`")?,
            reverb_delay: self.reverb_delay.ok_or("missing field `reverb_delay`")?,
            diffusion: self.diffusion.ok_or("missing field `diffusion`")?,
            density: self.density.ok_or("missing field `density`")?,
            hf_reference: self.hf_reference.ok_or("missing field `hf_reference`")?,
            lf_reference: self.lf_reference.ok_or("missing field `lf_reference`")?,
        })
    }
}

impl<'de> Deserialize<'de> for AudioReverbFilter {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let wire = AudioReverbFilterWire::deserialize(deserializer)?;
        wire.into_filter().map_err(serde::de::Error::custom)
    }
}

/// Validates every authored filter component and rejects orphan descriptors
/// (a filter on a node without a same-owner [`AudioSource`]). Runs for every
/// owner, active or not, before extraction builds its source snapshot.
pub(crate) fn validate_filter_descriptors(
    scene: &voxy_scene::SceneGraph,
) -> Result<(), crate::GameplayError> {
    macro_rules! validate {
        ($component:ty, $schema:literal) => {
            for (owner, descriptor) in scene.components::<$component>() {
                if !descriptor.valid() {
                    return Err(format!("invalid {} descriptor on {owner:?}", $schema).into());
                }
                if scene.component::<AudioSource>(owner)?.is_none() {
                    return Err(format!(
                        "{} requires a game.audio-source.v1 owner ({owner:?})",
                        $schema
                    )
                    .into());
                }
            }
        };
    }
    validate!(AudioLowPassFilter, "game.audio-lowpass.v1");
    validate!(AudioHighPassFilter, "game.audio-highpass.v1");
    validate!(AudioDistortionFilter, "game.audio-distortion.v1");
    validate!(AudioEchoFilter, "game.audio-echo.v1");
    validate!(AudioChorusFilter, "game.audio-chorus.v1");
    validate!(AudioReverbFilter, "game.audio-reverb-filter.v1");
    Ok(())
}

/// The full authored filter chain for one source owner; missing components
/// become `None` (the legacy bypass).
pub(crate) fn source_filter_settings(
    scene: &voxy_scene::SceneGraph,
    owner: voxy_scene::NodeId,
) -> Result<AudioFilterSettings, crate::GameplayError> {
    Ok(AudioFilterSettings {
        low_pass: scene
            .component::<AudioLowPassFilter>(owner)?
            .map(AudioLowPassFilter::settings),
        high_pass: scene
            .component::<AudioHighPassFilter>(owner)?
            .map(|filter| filter.settings()),
        distortion: scene
            .component::<AudioDistortionFilter>(owner)?
            .map(|filter| filter.settings()),
        echo: scene
            .component::<AudioEchoFilter>(owner)?
            .map(|filter| filter.settings()),
        chorus: scene
            .component::<AudioChorusFilter>(owner)?
            .map(|filter| filter.settings()),
        reverb_filter: scene
            .component::<AudioReverbFilter>(owner)?
            .map(|filter| filter.settings())
            // A default (dry) descriptor extracts to no reverb filter, i.e. the
            // exact absent-component bypass with no state allocated.
            .filter(|settings| !settings.is_bypass()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers serialization shape and bound validation of all five filter components"
    )]
    fn filter_descriptors_roundtrip_and_validate_bounds() {
        let low_pass = AudioLowPassFilter {
            cutoff_hz: 1200.0,
            resonance: 2.5,
            ..AudioLowPassFilter::default()
        };
        assert!(low_pass.valid());
        let json = serde_json::to_string(&low_pass).unwrap();
        assert_eq!(
            serde_json::from_str::<AudioLowPassFilter>(&json).unwrap(),
            low_pass
        );
        assert!(serde_json::from_str::<AudioLowPassFilter>(r#"{"cutoff_hz":1200}"#).is_err());
        for bad in [
            AudioLowPassFilter {
                cutoff_hz: f32::NAN,
                resonance: 1.0,
                ..AudioLowPassFilter::default()
            },
            AudioLowPassFilter {
                cutoff_hz: 9.9,
                resonance: 1.0,
                ..AudioLowPassFilter::default()
            },
            AudioLowPassFilter {
                cutoff_hz: 20000.1,
                resonance: 1.0,
                ..AudioLowPassFilter::default()
            },
            AudioLowPassFilter {
                cutoff_hz: 1000.0,
                resonance: 0.9,
                ..AudioLowPassFilter::default()
            },
            AudioLowPassFilter {
                cutoff_hz: 1000.0,
                resonance: 5.1,
                ..AudioLowPassFilter::default()
            },
            AudioLowPassFilter {
                cutoff_hz: f32::INFINITY,
                resonance: 1.0,
                ..AudioLowPassFilter::default()
            },
        ] {
            assert!(!bad.valid(), "{bad:?}");
        }
        let high_pass = AudioHighPassFilter::default();
        assert!(high_pass.valid());
        assert!(
            serde_json::from_str::<AudioHighPassFilter>(r#"{"cutoff_hz":50,"resonance":1}"#)
                .is_ok()
        );
        assert!(
            !AudioHighPassFilter {
                cutoff_hz: 20001.0,
                resonance: 1.0
            }
            .valid()
        );
        let distortion = AudioDistortionFilter::default();
        assert!(distortion.valid());
        assert!(
            !AudioDistortionFilter {
                distortion_level: -0.01
            }
            .valid()
        );
        assert!(
            !AudioDistortionFilter {
                distortion_level: 1.01
            }
            .valid()
        );
        let echo = AudioEchoFilter::default();
        assert!(echo.valid());
        assert!(
            !AudioEchoFilter {
                delay_ms: 9.0,
                ..echo
            }
            .valid()
        );
        assert!(
            !AudioEchoFilter {
                delay_ms: 5001.0,
                ..echo
            }
            .valid()
        );
        assert!(
            !AudioEchoFilter {
                decay_ratio: 1.0,
                ..echo
            }
            .valid()
        );
        assert!(
            !AudioEchoFilter {
                wet_mix: f32::NAN,
                ..echo
            }
            .valid()
        );
        let chorus = AudioChorusFilter::default();
        assert!(chorus.valid());
        let parsed: AudioChorusFilter = serde_json::from_str(
            r#"{"delay_ms":40,"rate_hz":0.8,"depth":0.03,"wet_mix":0.5,"dry_mix":0.5}"#,
        )
        .unwrap();
        assert_eq!(parsed.spread_degrees, 0.0);
        assert!(
            !AudioChorusFilter {
                depth: 1.1,
                ..chorus
            }
            .valid()
        );
        assert!(
            !AudioChorusFilter {
                rate_hz: 20.1,
                ..chorus
            }
            .valid()
        );
        assert!(
            !AudioChorusFilter {
                spread_degrees: 181.0,
                ..chorus
            }
            .valid()
        );
        assert!(
            !AudioChorusFilter {
                delay_ms: 101.0,
                ..chorus
            }
            .valid()
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers serde shape, boundaries and the settings mapping of the reverb filter descriptor"
    )]
    fn reverb_filter_descriptor_roundtrips_validates_and_maps_to_settings() {
        let default = AudioReverbFilter::default();
        assert!(default.valid());
        assert!(default.settings().is_bypass());
        assert_eq!(AudioReverbFilterSettings::default(), default.settings());
        let reverb = AudioReverbFilter {
            preset: None,
            dry_level: 0.9,
            room: 0.6,
            room_hf: 0.2,
            decay_time: 1.2,
            decay_hf_ratio: 0.7,
            reflections_level: 0.35,
            reflections_delay: 0.02,
            reverb_level: 0.45,
            reverb_delay: 0.03,
            diffusion: 0.8,
            density: 75.0,
            hf_reference: 4_000.0,
            lf_reference: 200.0,
        };
        assert!(reverb.valid());
        let settings = reverb.settings();
        assert!(!settings.is_bypass());
        assert_eq!(settings.dry_level, 0.9);
        assert_eq!(settings.decay_time, 1.2);
        assert_eq!(settings.hf_reference, 4_000.0);
        let json = serde_json::to_string(&reverb).unwrap();
        assert_eq!(
            serde_json::from_str::<AudioReverbFilter>(&json).unwrap(),
            reverb
        );
        let value = serde_json::to_value(reverb).unwrap();
        assert_eq!(value["decay_time"].as_f64().unwrap() as f32, 1.2);
        assert_eq!(value["reverb_delay"].as_f64().unwrap() as f32, 0.03);
        let mut missing = value.clone();
        missing.as_object_mut().unwrap().remove("density");
        assert!(serde_json::from_value::<AudioReverbFilter>(missing).is_err());
        let mut unknown = value;
        unknown["room_lf"] = serde_json::json!(0.0);
        assert!(serde_json::from_value::<AudioReverbFilter>(unknown).is_err());
        let edges = AudioReverbFilter {
            preset: None,
            dry_level: 0.0,
            room: 1.0,
            room_hf: 1.0,
            decay_time: 20.0,
            decay_hf_ratio: 2.0,
            reflections_level: 1.0,
            reflections_delay: 0.5,
            reverb_level: 1.0,
            reverb_delay: 0.5,
            diffusion: 0.0,
            density: 0.0,
            hf_reference: 20_000.0,
            lf_reference: 20.0,
        };
        assert!(edges.valid());
        for bad in [
            AudioReverbFilter {
                dry_level: 1.1,
                ..reverb
            },
            AudioReverbFilter {
                room: -0.01,
                ..reverb
            },
            AudioReverbFilter {
                room_hf: 1.01,
                ..reverb
            },
            AudioReverbFilter {
                decay_time: 0.09,
                ..reverb
            },
            AudioReverbFilter {
                decay_time: 20.01,
                ..reverb
            },
            AudioReverbFilter {
                decay_hf_ratio: 0.099,
                ..reverb
            },
            AudioReverbFilter {
                decay_hf_ratio: 2.01,
                ..reverb
            },
            AudioReverbFilter {
                reflections_level: 1.01,
                ..reverb
            },
            AudioReverbFilter {
                reflections_delay: 0.501,
                ..reverb
            },
            AudioReverbFilter {
                reverb_level: -0.01,
                ..reverb
            },
            AudioReverbFilter {
                reverb_delay: 0.501,
                ..reverb
            },
            AudioReverbFilter {
                diffusion: 1.01,
                ..reverb
            },
            AudioReverbFilter {
                density: 100.1,
                ..reverb
            },
            AudioReverbFilter {
                hf_reference: 999.0,
                ..reverb
            },
            AudioReverbFilter {
                hf_reference: 20_001.0,
                ..reverb
            },
            AudioReverbFilter {
                lf_reference: 19.0,
                ..reverb
            },
            AudioReverbFilter {
                lf_reference: 1_001.0,
                ..reverb
            },
            AudioReverbFilter {
                decay_time: f32::NAN,
                ..reverb
            },
        ] {
            assert!(!bad.valid(), "{bad:?}");
        }
    }

    #[test]
    fn lowpass_custom_cutoff_curve_serde_defaults_and_bounds() {
        let default = AudioLowPassFilter::default();
        assert!(default.valid());
        assert!(default.custom_cutoff_curve.is_empty());
        let default_json = serde_json::to_value(&default).unwrap();
        assert_eq!(
            default_json,
            serde_json::json!({"cutoff_hz": 5000.0, "resonance": 1.0}),
            "the empty legacy curve must stay omitted from JSON"
        );
        let default_string = serde_json::to_string(&default).unwrap();
        assert!(!default_string.contains("custom_cutoff_curve"));

        // A non-empty curve roundtrips; the legacy two-field wire still parses
        // with an empty default curve.
        let curved = AudioLowPassFilter {
            cutoff_hz: 1_000.0,
            resonance: 1.5,
            custom_cutoff_curve: vec![1.0, 0.5, 0.0],
        };
        assert!(curved.valid());
        let json = serde_json::to_string(&curved).unwrap();
        assert!(
            json.contains(r#""custom_cutoff_curve":[1.0,0.5,0.0]"#),
            "{json}"
        );
        assert_eq!(
            serde_json::from_str::<AudioLowPassFilter>(&json).unwrap(),
            curved
        );
        let omitted: AudioLowPassFilter =
            serde_json::from_str(r#"{"cutoff_hz":1000,"resonance":1.5}"#).unwrap();
        assert!(omitted.custom_cutoff_curve.is_empty());
        assert_eq!(omitted.settings().custom_cutoff_curve, Vec::<f32>::new());
        let settings = curved.settings();
        assert_eq!(settings.custom_cutoff_curve, vec![1.0, 0.5, 0.0]);
        assert_eq!(settings.applied_cutoff_hz, None);
        assert_eq!(settings.cutoff_hz, 1_000.0);

        // 32 anchors are accepted, 33 rejected; each anchor must be finite in
        // 0..=1 and a single anchor is a valid constant multiplier.
        let mut edge = AudioLowPassFilter {
            cutoff_hz: 2_000.0,
            resonance: 1.0,
            custom_cutoff_curve: vec![0.5; AUDIO_LOWPASS_CUTOFF_CURVE_MAX_ANCHORS],
        };
        assert!(edge.valid());
        edge.custom_cutoff_curve.push(0.5);
        assert!(!edge.valid());
        for bad in [-0.01_f32, 1.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            edge.custom_cutoff_curve = vec![bad];
            assert!(!edge.valid(), "{bad:?}");
        }
        edge.custom_cutoff_curve = vec![0.0];
        assert!(edge.valid());
        edge.custom_cutoff_curve = vec![0.25];
        assert!(edge.valid());
        assert!((edge.settings().custom_cutoff_curve[0] - 0.25).abs() < 1e-6);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "checks all 24 preset rows, their effective/settings agreement and wire shape"
    )]
    fn reverb_filter_presets_map_deterministically_finite_and_in_range() {
        let mut rows = Vec::new();
        for preset in AudioReverbPreset::ALL {
            let descriptor = AudioReverbFilter::from_preset(preset);
            assert_eq!(descriptor, AudioReverbFilter::from_preset(preset));
            assert_eq!(descriptor.preset, Some(preset));
            assert!(descriptor.valid(), "{preset:?}");
            let effective = descriptor.effective();
            assert_eq!(effective.preset, None);
            assert_eq!(descriptor.resolved(), effective);
            let settings = descriptor.settings();
            assert_eq!(settings, effective.settings(), "{preset:?}");
            for value in [
                settings.dry_level,
                settings.room,
                settings.room_hf,
                settings.decay_time,
                settings.decay_hf_ratio,
                settings.reflections_level,
                settings.reflections_delay,
                settings.reverb_level,
                settings.reverb_delay,
                settings.diffusion,
                settings.density,
                settings.hf_reference,
                settings.lf_reference,
            ] {
                assert!(value.is_finite(), "{preset:?}: {value}");
            }
            assert!(settings.valid(), "{preset:?}");
            for rate in [44_100, 48_000, 96_000, 192_000] {
                assert!(settings.valid_for_rate(rate), "{preset:?} @ {rate}");
            }
            // A preset-only wire resolves to the same full descriptor.
            let preset_json = serde_json::to_value(preset).unwrap();
            let preset_only: AudioReverbFilter =
                serde_json::from_value(serde_json::json!({ "preset": preset_json })).unwrap();
            assert_eq!(preset_only, descriptor);
            assert_eq!(preset_only.settings(), settings);
            let roundtrip: AudioReverbFilter =
                serde_json::from_value(serde_json::to_value(descriptor).unwrap()).unwrap();
            assert_eq!(roundtrip, descriptor);
            rows.push(settings);
        }
        for (index, row) in rows.iter().enumerate() {
            for (other_index, other) in rows.iter().enumerate().skip(index + 1) {
                assert_ne!(row, other, "{index} and {other_index} collide");
            }
        }
        // `default` is the legacy dry bypass; every other preset is active.
        let default = AudioReverbFilter::from_preset(AudioReverbPreset::Default);
        assert_eq!(default.effective(), AudioReverbFilter::default());
        assert_eq!(default.settings(), AudioReverbFilterSettings::default());
        assert!(default.settings().is_bypass());
        assert!(rows[1..].iter().all(|row| !row.is_bypass()));

        // Anchor spot checks against the documented I3DL2-derived table.
        let generic = AudioReverbFilter::from_preset(AudioReverbPreset::Generic).settings();
        assert_eq!(generic.dry_level, 1.0);
        assert_eq!(generic.room, 0.510);
        assert_eq!(generic.room_hf, 0.017);
        assert_eq!(generic.decay_time, 1.49);
        assert_eq!(generic.decay_hf_ratio, 0.83);
        assert_eq!(generic.reflections_level, 0.050);
        assert_eq!(generic.reflections_delay, 0.007);
        assert_eq!(generic.reverb_level, 0.251);
        assert_eq!(generic.reverb_delay, 0.011);
        assert_eq!(generic.diffusion, 1.0);
        assert_eq!(generic.density, 100.0);
        assert_eq!(generic.hf_reference, 5_000.0);
        assert_eq!(generic.lf_reference, 250.0);
        let cave = AudioReverbFilter::from_preset(AudioReverbPreset::Cave).settings();
        assert_eq!(cave.room, 0.636);
        assert_eq!(cave.decay_time, 2.91);
        assert_eq!(cave.decay_hf_ratio, 1.30);
        assert_eq!(cave.reflections_level, 0.500);
        assert_eq!(cave.reverb_level, 0.141);
        assert_eq!(cave.reverb_delay, 0.022);
        let forest = AudioReverbFilter::from_preset(AudioReverbPreset::Forest).settings();
        assert_eq!(forest.diffusion, 0.79);
        assert_eq!(forest.reflections_delay, 0.162);
        assert_eq!(forest.reverb_delay, 0.088);
        let bathroom = AudioReverbFilter::from_preset(AudioReverbPreset::Bathroom).settings();
        assert_eq!(bathroom.density, 60.0);
        assert_eq!(bathroom.reflections_level, 0.653);
        assert_eq!(bathroom.reverb_level, 0.652);
        let city = AudioReverbFilter::from_preset(AudioReverbPreset::City).settings();
        assert_eq!(city.diffusion, 0.50);
        assert_eq!(city.reverb_level, 0.016);
        assert_eq!(city.reflections_level, 0.073);
        let underwater = AudioReverbFilter::from_preset(AudioReverbPreset::Underwater).settings();
        assert_eq!(underwater.reverb_level, 1.0);
        assert_eq!(underwater.decay_hf_ratio, 0.10);
        assert_eq!(underwater.room_hf, 0.667);
        let mountains = AudioReverbFilter::from_preset(AudioReverbPreset::Mountains).settings();
        assert_eq!(mountains.diffusion, 0.27);
        assert_eq!(mountains.reflections_delay, 0.300);
        assert_eq!(mountains.reverb_delay, 0.100);
        let sewer = AudioReverbFilter::from_preset(AudioReverbPreset::SewerPipe).settings();
        assert_eq!(sewer.reflections_level, 1.0);
        assert_eq!(sewer.diffusion, 0.80);
        assert_eq!(sewer.density, 60.0);
        assert_eq!(sewer.decay_time, 2.81);
        assert_eq!(sewer.decay_hf_ratio, 0.14);
        assert_eq!(sewer.reverb_delay, 0.021);
        let padded = AudioReverbFilter::from_preset(AudioReverbPreset::PaddedCell).settings();
        assert_eq!(padded.room, 0.100);
        assert_eq!(padded.room_hf, 1.0);
        assert_eq!(padded.decay_time, 0.17);
        let arena = AudioReverbFilter::from_preset(AudioReverbPreset::Arena).settings();
        assert_eq!(arena.decay_time, 7.24);
        assert_eq!(arena.room, 0.808);
        let hangar = AudioReverbFilter::from_preset(AudioReverbPreset::Hangar).settings();
        assert_eq!(hangar.decay_time, 10.05);
        assert_eq!(hangar.room, 0.870);
        let quarry = AudioReverbFilter::from_preset(AudioReverbPreset::Quarry).settings();
        assert_eq!(quarry.reflections_level, 0.0);
        assert_eq!(quarry.reverb_level, 0.354);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers preset precedence, preset-only/legacy serde and invalid wire rejection"
    )]
    fn reverb_filter_preset_precedence_and_serde_legacy_roundtrip() {
        let cave = AudioReverbFilter::from_preset(AudioReverbPreset::Cave);
        let expected = cave.effective();
        let expected_settings = cave.settings();
        let overridden = AudioReverbFilter {
            preset: Some(AudioReverbPreset::Cave),
            dry_level: 0.05,
            room: 0.1,
            room_hf: 0.1,
            decay_time: 0.2,
            decay_hf_ratio: 0.2,
            reflections_level: 0.0,
            reflections_delay: 0.0,
            reverb_level: 0.0,
            reverb_delay: 0.0,
            diffusion: 0.0,
            density: 0.0,
            hf_reference: 1_000.0,
            lf_reference: 20.0,
        };
        assert!(overridden.valid());
        assert_eq!(overridden.effective(), expected);
        assert_eq!(overridden.resolved(), expected);
        assert_eq!(overridden.settings(), expected_settings);
        let overridden_json = serde_json::to_value(overridden).unwrap();
        assert_eq!(overridden_json["preset"], "cave");
        assert_eq!(
            overridden_json["dry_level"],
            serde_json::to_value(0.05_f32).unwrap()
        );
        let parsed: AudioReverbFilter = serde_json::from_value(overridden_json).unwrap();
        assert_eq!(parsed, overridden);
        assert_eq!(parsed.settings(), expected_settings);

        // Out-of-range raw fields are ignored while a preset is active, both
        // for validation and for the effective settings.
        let ignored: AudioReverbFilter = serde_json::from_str(
            r#"{"preset":"cave","dry_level":9.0,"room":-4.0,"room_hf":9.0,"decay_time":0.0,"decay_hf_ratio":9.0,"reflections_level":9.0,"reflections_delay":9.0,"reverb_level":9.0,"reverb_delay":9.0,"diffusion":9.0,"density":999.0,"hf_reference":1.0,"lf_reference":9999.0}"#,
        )
        .unwrap();
        assert!(ignored.valid());
        assert_eq!(ignored.effective(), expected);
        assert_eq!(ignored.settings(), expected_settings);

        // Explicit raw fields beside a preset are stored but ignored: the
        // preset row still wins for settings.
        let mixed: AudioReverbFilter =
            serde_json::from_str(r#"{"preset":"cave","dry_level":0.5}"#).unwrap();
        assert_eq!(mixed.dry_level, 0.5);
        assert_eq!(mixed.effective().dry_level, 1.0);
        assert_eq!(mixed.settings(), expected_settings);

        // Preset-only documents are exactly `from_preset`.
        let preset_only: AudioReverbFilter = serde_json::from_str(r#"{"preset":"cave"}"#).unwrap();
        assert_eq!(preset_only, cave);
        assert_eq!(preset_only.settings(), expected_settings);
        assert!(
            serde_json::from_str::<AudioReverbFilter>(r#"{"preset":null,"room":0.5}"#).is_err()
        );

        // Legacy raw-field authoring is unchanged: all 13 fields are required,
        // `preset` is absent from serialization and raw validation still runs.
        let legacy = AudioReverbFilter {
            preset: None,
            dry_level: 0.9,
            ..AudioReverbFilter::default()
        };
        assert!(legacy.valid());
        let legacy_json = serde_json::to_value(legacy).unwrap();
        assert!(legacy_json.get("preset").is_none());
        assert_eq!(legacy_json.as_object().unwrap().len(), 13);
        assert_eq!(
            serde_json::from_value::<AudioReverbFilter>(legacy_json.clone()).unwrap(),
            legacy
        );
        assert_eq!(legacy.effective(), legacy);
        assert_eq!(legacy.resolved(), legacy);
        assert_eq!(
            serde_json::from_value::<AudioReverbFilter>(serde_json::json!({
                "preset": null,
                "dry_level": 0.9,
                "room": 0.5,
                "room_hf": 0.0,
                "decay_time": 1.0,
                "decay_hf_ratio": 0.5,
                "reflections_level": 0.0,
                "reflections_delay": 0.0,
                "reverb_level": 0.0,
                "reverb_delay": 0.0,
                "diffusion": 1.0,
                "density": 100.0,
                "hf_reference": 5000.0,
                "lf_reference": 250.0
            }))
            .unwrap(),
            legacy
        );
        for field in [
            "dry_level",
            "room",
            "room_hf",
            "decay_time",
            "decay_hf_ratio",
            "reflections_level",
            "reflections_delay",
            "reverb_level",
            "reverb_delay",
            "diffusion",
            "density",
            "hf_reference",
            "lf_reference",
        ] {
            let mut missing = legacy_json.clone();
            missing.as_object_mut().unwrap().remove(field);
            let error = serde_json::from_value::<AudioReverbFilter>(missing).unwrap_err();
            assert!(
                error
                    .to_string()
                    .contains(&format!("missing field `{field}`")),
                "{field}: {error}"
            );
        }
        let mut unknown = legacy_json.clone();
        unknown["room_lf"] = serde_json::json!(0.0);
        assert!(serde_json::from_value::<AudioReverbFilter>(unknown).is_err());
        let mut unknown = serde_json::from_value::<serde_json::Value>(legacy_json).unwrap();
        unknown["unexpected"] = serde_json::json!(1);
        assert!(serde_json::from_value::<AudioReverbFilter>(unknown).is_err());
        for bad in [
            r#"{"preset":"cathedral"}"#,
            r#"{"preset":"Cave"}"#,
            r#"{"preset":7}"#,
            r#"{"preset":"cave","unexpected":1}"#,
            r#"{"preset":"cave","room_lf":0.0}"#,
            r"{}",
        ] {
            assert!(
                serde_json::from_str::<AudioReverbFilter>(bad).is_err(),
                "{bad}"
            );
        }
        let invalid_raw = AudioReverbFilter {
            preset: None,
            room: 1.5,
            ..AudioReverbFilter::default()
        };
        assert!(!invalid_raw.valid());
        assert_eq!(invalid_raw.settings().room, 1.5);
    }
}
