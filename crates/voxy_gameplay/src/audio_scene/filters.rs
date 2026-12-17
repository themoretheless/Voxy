//! Authored Unity-style audio filter components for an [`AudioSource`] owner.
//!
//! Each schema is an optional component attached to the same node as
//! `game.audio-source.v1`; any subset may be present and the fixed processing
//! order is distortion → low-pass → high-pass → chorus → echo (see
//! [`voxy_audio::AudioFilterSettings`]). Descriptors are validated for every
//! owner during extraction, including inactive ones; a filter on a node without
//! an `AudioSource` is an orphan and rejected. Extraction converts each
//! descriptor to its bounded DSP settings and carries them in
//! [`super::AudioSourceSnapshot::filters`]. Legacy scenes without these
//! components extract the default bypass with no filter state allocated.
use super::AudioSource;
use serde::{Deserialize, Serialize};
use voxy_audio::{
    AUDIO_CHORUS_DELAY_MAX_MS, AUDIO_CHORUS_DELAY_MIN_MS, AUDIO_CHORUS_DEPTH_MAX,
    AUDIO_CHORUS_FEEDBACK_MAX, AUDIO_CHORUS_RATE_MAX_HZ, AUDIO_CHORUS_SPREAD_MAX_DEGREES,
    AUDIO_DISTORTION_LEVEL_MAX, AUDIO_ECHO_DECAY_RATIO_MAX, AUDIO_ECHO_DELAY_MAX_MS,
    AUDIO_ECHO_DELAY_MIN_MS, AUDIO_FILTER_CUTOFF_MAX_HZ, AUDIO_FILTER_CUTOFF_MIN_HZ,
    AUDIO_FILTER_RESONANCE_MAX, AUDIO_FILTER_RESONANCE_MIN, AudioFilterSettings,
    ChorusFilterSettings, DistortionFilterSettings, EchoFilterSettings, HighPassFilterSettings,
    LowPassFilterSettings,
};

/// Authored low-pass biquad settings (`game.audio-lowpass.v1`).
///
/// `cutoff_hz` is finite within `AUDIO_FILTER_CUTOFF_MIN_HZ..=AUDIO_FILTER_CUTOFF_MAX_HZ`
/// (10 Hz..20 kHz) and `resonance` is the biquad Q within
/// `AUDIO_FILTER_RESONANCE_MIN..=AUDIO_FILTER_RESONANCE_MAX` (1..5, Unity's
/// `lowpassResonanceQ`). At mix rates where the cutoff is close to Nyquist the
/// coefficient design clamps to 45 % of the mixer rate. Processed after
/// distortion and before the high-pass/chorus/echo and the spatial chain.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioLowPassFilter {
    pub cutoff_hz: f32,
    pub resonance: f32,
}
impl Default for AudioLowPassFilter {
    fn default() -> Self {
        Self {
            cutoff_hz: 5000.0,
            resonance: 1.0,
        }
    }
}
impl AudioLowPassFilter {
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
    pub fn settings(self) -> LowPassFilterSettings {
        LowPassFilterSettings {
            cutoff_hz: self.cutoff_hz,
            resonance: self.resonance,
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
            .map(|filter| filter.settings()),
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
            },
            AudioLowPassFilter {
                cutoff_hz: 9.9,
                resonance: 1.0,
            },
            AudioLowPassFilter {
                cutoff_hz: 20000.1,
                resonance: 1.0,
            },
            AudioLowPassFilter {
                cutoff_hz: 1000.0,
                resonance: 0.9,
            },
            AudioLowPassFilter {
                cutoff_hz: 1000.0,
                resonance: 5.1,
            },
            AudioLowPassFilter {
                cutoff_hz: f32::INFINITY,
                resonance: 1.0,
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
}
