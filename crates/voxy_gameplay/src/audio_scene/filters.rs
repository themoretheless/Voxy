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
use super::AudioSource;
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
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioReverbFilter {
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
    /// Whether every field is finite and inside its authored range.
    #[must_use]
    pub fn valid(self) -> bool {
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
    /// DSP settings derived from this descriptor.
    #[must_use]
    pub fn settings(self) -> AudioReverbFilterSettings {
        AudioReverbFilterSettings {
            dry_level: self.dry_level,
            room: self.room,
            room_hf: self.room_hf,
            decay_time: self.decay_time,
            decay_hf_ratio: self.decay_hf_ratio,
            reflections_level: self.reflections_level,
            reflections_delay: self.reflections_delay,
            reverb_level: self.reverb_level,
            reverb_delay: self.reverb_delay,
            diffusion: self.diffusion,
            density: self.density,
            hf_reference: self.hf_reference,
            lf_reference: self.lf_reference,
        }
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
}
