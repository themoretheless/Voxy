//! Authored playable sub-range component (`game.audio-range.v1`) for an
//! [`AudioSource`] owner.
use serde::{Deserialize, Serialize};
use voxy_audio::VoiceRange;

/// Maximum authored sub-range endpoint in seconds (24 hours). Bounds the
/// descriptor before runtime clip-duration validation.
pub const AUDIO_RANGE_MAX_SECONDS: f32 = voxy_audio::VOICE_RANGE_MAX_SECONDS;

/// Playable sub-range of an [`AudioSource`] clip in absolute clip seconds.
///
/// Valid iff both endpoints are finite, `0 <= start_seconds < end_seconds <=
/// AUDIO_RANGE_MAX_SECONDS`. Extraction validates every descriptor and rejects
/// ranges on owners without an [`AudioSource`]; the range must also fit inside
/// the resolved clip duration at runtime (`synchronize` and mixer validation).
/// Looping follows the owner's `AudioSource::looping`: a looping source wraps
/// to `start_seconds` at `end_seconds`; a non-looping source stops at
/// `end_seconds` (with the same bounded ITD drain tail as a full-clip
/// one-shot). Legacy scenes without this component keep full-clip playback.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioRange {
    pub start_seconds: f32,
    pub end_seconds: f32,
}
impl Default for AudioRange {
    /// Authoring baseline: the first second of the clip (`0..=1 s`).
    fn default() -> Self {
        Self {
            start_seconds: 0.0,
            end_seconds: 1.0,
        }
    }
}
impl AudioRange {
    /// Maximum valid endpoint in seconds (24 hours), matching the mixer bound.
    pub const MAX_SECONDS: f32 = AUDIO_RANGE_MAX_SECONDS;
    /// Whether both endpoints are finite/bounded and ordered.
    #[must_use]
    pub fn valid(self) -> bool {
        self.end_seconds <= Self::MAX_SECONDS && self.to_voice_range().valid()
    }
    /// Mixer-level range representation for this authored descriptor.
    #[must_use]
    pub fn to_voice_range(self) -> VoiceRange {
        VoiceRange {
            start_seconds: self.start_seconds,
            end_seconds: self.end_seconds,
        }
    }
    /// Whether this range is valid and fits inside a clip of the given sample
    /// rate and frame count (same rounding rules as the mixer).
    #[must_use]
    pub fn valid_for_clip(self, sample_rate: u32, frame_count: usize) -> bool {
        self.valid()
            && self
                .to_voice_range()
                .frame_bounds(sample_rate, frame_count)
                .is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_range_serde_bounds_and_clip_fit() {
        let default = AudioRange::default();
        assert_eq!(
            default,
            AudioRange {
                start_seconds: 0.0,
                end_seconds: 1.0,
            }
        );
        assert!(default.valid());
        let parsed: AudioRange =
            serde_json::from_str(r#"{"start_seconds":0.5,"end_seconds":1.5}"#).unwrap();
        assert_eq!(
            parsed,
            AudioRange {
                start_seconds: 0.5,
                end_seconds: 1.5,
            }
        );
        assert!(serde_json::from_str::<AudioRange>(r#"{"start_seconds":0.5}"#).is_err());
        assert!(
            serde_json::from_str::<AudioRange>(
                r#"{"start_seconds":0.5,"end_seconds":1.5,"looping":true}"#
            )
            .is_err()
        );
        for bad in [
            AudioRange {
                start_seconds: -0.1,
                end_seconds: 1.0,
            },
            AudioRange {
                start_seconds: 1.0,
                end_seconds: 1.0,
            },
            AudioRange {
                start_seconds: 2.0,
                end_seconds: 1.0,
            },
            AudioRange {
                start_seconds: f32::NAN,
                end_seconds: 1.0,
            },
            AudioRange {
                start_seconds: 0.0,
                end_seconds: f32::INFINITY,
            },
            AudioRange {
                start_seconds: 0.0,
                end_seconds: AudioRange::MAX_SECONDS + 1.0,
            },
        ] {
            assert!(!bad.valid(), "{bad:?}");
            assert!(!bad.valid_for_clip(48_000, 48_000));
        }
        assert!(parsed.valid_for_clip(48_000, 96_000));
        assert!(!parsed.valid_for_clip(48_000, 48_000));
        // Frame-aligned f32 seconds from the mixer rate stay aligned.
        let aligned = AudioRange {
            start_seconds: 48.0 / 48_000.0,
            end_seconds: 120.0 / 48_000.0,
        };
        assert_eq!(
            aligned.to_voice_range().frame_bounds(48_000, 480),
            Ok((48, 120))
        );
        assert!(
            !AudioRange {
                start_seconds: 0.0,
                end_seconds: 1.0,
            }
            .valid_for_clip(0, 48_000)
        );
    }
}
