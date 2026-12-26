//! Authored procedural waveform source (`game.audio-sample-provider.v1`).
//!
//! A same-owner [`AudioSampleProviderElement`] turns an [`AudioSource`] into a
//! deterministic tone generator: synchronization synthesizes a stereo
//! [`voxy_audio::Clip`] from the descriptor before the normal `AudioSource`
//! playback path runs (looping, gain, pitch/Doppler, seek, `AudioRange`,
//! spatial routing, filters, reverb, priority, `playOnAwake`, `play_source`
//! and checkpoints all behave exactly as for a decoded asset clip). The
//! provider overrides `AudioSource.asset`, which may be left empty when a
//! provider is present; a non-empty asset is still validated and ignored, and
//! a source with neither an asset nor a provider remains the legacy
//! `game.audio-source.v1` error. `game.audio-sample-provider.v1` cannot share
//! an owner with `game.audio-random-container.v1`.
//!
//! # Fields and validation
//!
//! `waveform` is `sine` (default), `square`, `triangle` or `saw`;
//! `frequency_hz` is finite and in `1..=20000` (default `440`);
//! `duration_seconds` is finite and in `0.01..=60` (default `1.0`);
//! `sample_rate_hz` is in `8000..=48000` (default `48000`); `amplitude` is
//! finite and in `0..=1` (default `1`). Every descriptor is validated on every
//! owner, including inactive owners; an orphan provider without a same-owner
//! `AudioSource` fails extraction and synchronization.
//!
//! The clip frame count is `round(sample_rate_hz * duration_seconds)` (f64
//! rounding, half away from zero) at `sample_rate_hz` and must not exceed
//! [`SceneAudioSnapshot::MAX_CLIP_FRAMES`] (480000); extraction and
//! synchronization reject a descriptor whose clip exceeds the shared audio
//! PCM budget. At a different mixer rate the clip is converted with
//! [`voxy_audio::Clip::resample_filtered`] (65-tap Hann-windowed sinc, the
//! same bounded resampler used for imported assets); the converted frame count
//! must also stay within the same budget or synchronization errors. At the
//! same rate the synthesized clip is used directly. Multiple providers each
//! spend up to the per-clip budget; derived provider PCM is not charged
//! against a host's imported-asset PCM budget.
//!
//! # Waveform formulas
//!
//! Sample `i` (`0..frame_count`) has phase
//! `p = frac(i * frequency_hz / sample_rate_hz)`; the phase starts at `0` and
//! the final phase `1` is never sampled. Its unit value is:
//!
//! - `sine`: `sin(2 pi p)`;
//! - `square`: `+1` for `p < 0.5`, else `-1` (naive, not band-limited);
//! - `triangle`: `4p` for `p < 0.25`, `2 - 4p` for `0.25 <= p < 0.75`, else
//!   `4p - 4` (starts at 0, is +1 at `p = 1/4`, -1 at `p = 3/4` and approaches
//!   0 at `p -> 1`);
//! - `saw`: `2p - 1` (starts at -1, approaches +1 and wraps at phase 0).
//!
//! The unit value is multiplied by `amplitude` (0 produces silence; 1 is the
//! full unit waveform), computed in `f64` and stored as `f32`; left and right
//! samples are identical. There is no band-limiting, anti-aliasing or
//! discontinuity smoothing: naive square/saw steps and frequencies above the
//! provider rate's Nyquist limit alias by construction. The result depends
//! only on the descriptor and the output rate (no clock, RNG or asset bytes).
//!
//! # Runtime identity and checkpointing
//!
//! Any provider field change changes [`AudioSampleProviderElement::content_revision`],
//! which the runtime treats like a changed asset publication revision: a
//! playing voice restarts at the range start with the new clip, while a
//! stopped or completed source keeps its consumed state until started again.
//! The checkpoint carries an optional per-source `sample_provider` descriptor
//! plus an owner-qualified synthetic clip key (the mixer voice wire keeps its
//! existing `clip` string), so restore re-synthesizes the same PCM without a
//! host clip lookup; legacy checkpoint JSON omits the optional field and stays
//! byte-identical.
use super::{AudioRandomContainerElement, AudioSource, SceneAudioSnapshot};
use crate::GameplayError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use voxy_audio::Clip;
use voxy_scene::{NodeId, SceneGraph};

/// Schema name of the authored procedural waveform source.
pub const AUDIO_SAMPLE_PROVIDER_SCHEMA: &str = "game.audio-sample-provider.v1";
/// Lowest authored `frequency_hz` (inclusive).
pub const AUDIO_SAMPLE_PROVIDER_FREQUENCY_MIN_HZ: f32 = 1.0;
/// Highest authored `frequency_hz` (inclusive).
pub const AUDIO_SAMPLE_PROVIDER_FREQUENCY_MAX_HZ: f32 = 20_000.0;
/// Lowest authored `duration_seconds` (inclusive).
pub const AUDIO_SAMPLE_PROVIDER_DURATION_MIN_SECONDS: f32 = 0.01;
/// Highest authored `duration_seconds` (inclusive).
pub const AUDIO_SAMPLE_PROVIDER_DURATION_MAX_SECONDS: f32 = 60.0;
/// Lowest authored `sample_rate_hz` (inclusive).
pub const AUDIO_SAMPLE_PROVIDER_SAMPLE_RATE_MIN_HZ: u32 = 8_000;
/// Highest authored `sample_rate_hz` (inclusive).
pub const AUDIO_SAMPLE_PROVIDER_SAMPLE_RATE_MAX_HZ: u32 = 48_000;
/// Lowest authored `amplitude` (inclusive).
pub const AUDIO_SAMPLE_PROVIDER_AMPLITUDE_MIN: f32 = 0.0;
/// Highest authored `amplitude` (inclusive).
pub const AUDIO_SAMPLE_PROVIDER_AMPLITUDE_MAX: f32 = 1.0;
/// Maximum synthesized clip frame count, matching the shared audio PCM budget.
pub const AUDIO_SAMPLE_PROVIDER_MAX_FRAMES: usize = SceneAudioSnapshot::MAX_CLIP_FRAMES;

/// Procedural waveform shape; JSON names are `sine`, `square`, `triangle`,
/// `saw` (`sawtooth` is accepted as a deserialization alias for `saw`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioSampleWaveform {
    /// `sin(2 pi p)`; phase 0 starts at silence and rises.
    #[default]
    Sine,
    /// Naive square: `+1` for `p < 0.5`, else `-1` (phase 0 starts high).
    Square,
    /// Triangle starting at 0, peaking at +1 (p = 0.25) and -1 (p = 0.75).
    Triangle,
    /// Naive sawtooth `2p - 1`: starts at -1 and ramps toward +1.
    #[serde(alias = "sawtooth")]
    Saw,
}

/// Authored procedural waveform provider on a same-owner [`AudioSource`].
///
/// Defaults: `sine`, `frequency_hz = 440`, `duration_seconds = 1.0`,
/// `sample_rate_hz = 48000`, `amplitude = 1.0`. See the module documentation
/// for validation, clip-length, waveform and runtime semantics.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioSampleProviderElement {
    #[serde(default)]
    pub waveform: AudioSampleWaveform,
    #[serde(default = "default_frequency_hz")]
    pub frequency_hz: f32,
    #[serde(default = "default_duration_seconds")]
    pub duration_seconds: f32,
    #[serde(default = "default_sample_rate_hz")]
    pub sample_rate_hz: u32,
    #[serde(default = "default_amplitude")]
    pub amplitude: f32,
}
fn default_frequency_hz() -> f32 {
    440.0
}
fn default_duration_seconds() -> f32 {
    1.0
}
fn default_sample_rate_hz() -> u32 {
    48_000
}
fn default_amplitude() -> f32 {
    1.0
}
impl Default for AudioSampleProviderElement {
    fn default() -> Self {
        Self {
            waveform: AudioSampleWaveform::Sine,
            frequency_hz: default_frequency_hz(),
            duration_seconds: default_duration_seconds(),
            sample_rate_hz: default_sample_rate_hz(),
            amplitude: default_amplitude(),
        }
    }
}
impl AudioSampleProviderElement {
    /// Whether all scalar fields are finite and inside their authored bounds.
    /// This is independent of the clip frame budget; see
    /// [`Self::bounded_frame_count`] and [`Self::valid_for_clip`].
    #[must_use]
    pub fn valid(&self) -> bool {
        self.frequency_hz.is_finite()
            && (AUDIO_SAMPLE_PROVIDER_FREQUENCY_MIN_HZ..=AUDIO_SAMPLE_PROVIDER_FREQUENCY_MAX_HZ)
                .contains(&self.frequency_hz)
            && self.duration_seconds.is_finite()
            && (AUDIO_SAMPLE_PROVIDER_DURATION_MIN_SECONDS
                ..=AUDIO_SAMPLE_PROVIDER_DURATION_MAX_SECONDS)
                .contains(&self.duration_seconds)
            && (AUDIO_SAMPLE_PROVIDER_SAMPLE_RATE_MIN_HZ..=AUDIO_SAMPLE_PROVIDER_SAMPLE_RATE_MAX_HZ)
                .contains(&self.sample_rate_hz)
            && self.amplitude.is_finite()
            && (AUDIO_SAMPLE_PROVIDER_AMPLITUDE_MIN..=AUDIO_SAMPLE_PROVIDER_AMPLITUDE_MAX)
                .contains(&self.amplitude)
    }

    /// Clip frame count at `sample_rate_hz`:
    /// `round(sample_rate_hz * duration_seconds)`; `None` for invalid fields or
    /// when the count exceeds [`AUDIO_SAMPLE_PROVIDER_MAX_FRAMES`].
    #[must_use]
    pub fn bounded_frame_count(&self) -> Option<usize> {
        if !self.valid() {
            return None;
        }
        let frames = (f64::from(self.sample_rate_hz) * f64::from(self.duration_seconds)).round();
        let frames = usize::try_from(frames as u64).ok()?;
        (frames > 0 && frames <= AUDIO_SAMPLE_PROVIDER_MAX_FRAMES).then_some(frames)
    }

    /// Field bounds plus the shared clip frame budget.
    #[must_use]
    pub fn valid_for_clip(&self) -> bool {
        self.bounded_frame_count().is_some()
    }

    /// Deterministic content revision over every provider field (used by the
    /// runtime exactly like a changed asset publication revision).
    #[must_use]
    pub fn content_revision(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        hash = fnv(hash, &[waveform_index(self.waveform)]);
        hash = fnv(hash, &self.frequency_hz.to_bits().to_le_bytes());
        hash = fnv(hash, &self.duration_seconds.to_bits().to_le_bytes());
        hash = fnv(hash, &self.sample_rate_hz.to_le_bytes());
        fnv(hash, &self.amplitude.to_bits().to_le_bytes())
    }

    /// Synthesizes the clip at the provider's authored `sample_rate_hz`.
    pub fn synthesize(&self) -> Result<Clip, GameplayError> {
        self.synthesize_at_rate(self.sample_rate_hz)
    }

    /// Synthesizes the stereo clip, converting to `output_rate` with the
    /// bounded filtered resampler when it differs from `sample_rate_hz`.
    pub fn synthesize_at_rate(&self, output_rate: u32) -> Result<Clip, GameplayError> {
        if output_rate == 0 {
            return Err("audio sample provider output rate must be positive".into());
        }
        let Some(frames) = self.bounded_frame_count() else {
            return Err(if self.valid() {
                "audio sample provider clip exceeds the 480000-frame audio budget".into()
            } else {
                "invalid audio sample provider descriptor".into()
            });
        };
        let rate = self.sample_rate_hz;
        let mut samples = Vec::with_capacity(frames);
        for index in 0..frames {
            let phase =
                (index as f64 * f64::from(self.frequency_hz) / f64::from(rate)).rem_euclid(1.0);
            let value = waveform_value(self.waveform, phase) * f64::from(self.amplitude);
            let sample = value.clamp(-1.0, 1.0) as f32;
            samples.push([sample, sample]);
        }
        let clip = Clip::new(rate, samples)?;
        if output_rate == rate {
            return Ok(clip);
        }
        clip.resample_filtered(
            output_rate,
            AUDIO_SAMPLE_PROVIDER_MAX_FRAMES,
            AUDIO_SAMPLE_PROVIDER_MAX_FRAMES * 65,
        )
        .map_err(|_| "audio sample provider clip exceeds the 480000-frame audio budget".into())
    }
}

fn fnv(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}
fn waveform_index(waveform: AudioSampleWaveform) -> u8 {
    match waveform {
        AudioSampleWaveform::Sine => 0,
        AudioSampleWaveform::Square => 1,
        AudioSampleWaveform::Triangle => 2,
        AudioSampleWaveform::Saw => 3,
    }
}
fn waveform_value(waveform: AudioSampleWaveform, phase: f64) -> f64 {
    match waveform {
        AudioSampleWaveform::Sine => (std::f64::consts::TAU * phase).sin(),
        AudioSampleWaveform::Square => {
            if phase < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        AudioSampleWaveform::Triangle => {
            if phase < 0.25 {
                4.0 * phase
            } else if phase < 0.75 {
                2.0 - 4.0 * phase
            } else {
                4.0 * phase - 4.0
            }
        }
        AudioSampleWaveform::Saw => 2.0 * phase - 1.0,
    }
}

/// Owner-qualified synthetic mixer clip key for checkpoint capture/restore.
pub(crate) fn checkpoint_clip_key(owner: &str, provider: &AudioSampleProviderElement) -> String {
    format!(
        "voxy-sample-provider:{owner}:{:016x}",
        provider.content_revision()
    )
}

/// Snapshot playback asset keys for a source: generated-clip sources (sample
/// providers and microphones) expose none (the clip is synthesized); containers
/// expose variants; legacy sources expose the asset.
pub(crate) fn source_playback_assets(
    container: Option<&AudioRandomContainerElement>,
    has_generated_clip: bool,
    asset: &str,
) -> Vec<String> {
    if has_generated_clip {
        return Vec::new();
    }
    match container {
        Some(container) => container.assets.clone(),
        None => vec![asset.to_owned()],
    }
}

/// Validates every provider descriptor (active or inactive): field bounds,
/// clip frame budget, same-owner `AudioSource` and the random-container
/// conflict. Returns the validated providers keyed by owner.
pub(crate) fn validate_sample_providers(
    scene: &SceneGraph,
) -> Result<HashMap<NodeId, AudioSampleProviderElement>, GameplayError> {
    let mut providers = HashMap::new();
    for (owner, descriptor) in scene.components::<AudioSampleProviderElement>() {
        validate_sample_provider(scene, owner, descriptor)?;
        providers.insert(owner, *descriptor);
    }
    Ok(providers)
}

fn validate_sample_provider(
    scene: &SceneGraph,
    owner: NodeId,
    descriptor: &AudioSampleProviderElement,
) -> Result<(), GameplayError> {
    if !descriptor.valid() {
        return Err(
            format!("invalid {AUDIO_SAMPLE_PROVIDER_SCHEMA} descriptor on {owner:?}").into(),
        );
    }
    if scene.component::<AudioSource>(owner)?.is_none() {
        return Err(format!(
            "{AUDIO_SAMPLE_PROVIDER_SCHEMA} requires a same-owner game.audio-source.v1 ({owner:?})"
        )
        .into());
    }
    if !descriptor.valid_for_clip() {
        return Err(format!(
            "{AUDIO_SAMPLE_PROVIDER_SCHEMA} clip exceeds the 480000-frame audio budget on {owner:?}"
        )
        .into());
    }
    if scene
        .component::<AudioRandomContainerElement>(owner)?
        .is_some()
    {
        return Err(format!(
            "{AUDIO_SAMPLE_PROVIDER_SCHEMA} cannot share an owner with game.audio-random-container.v1 ({owner:?})"
        )
        .into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio_scene::{
        AudioRange, AudioRolloffMode, AudioSource, AudioSourceSnapshot, extract_scene_audio,
    };
    use crate::{AudioRandomContainerElement, AudioRandomPlaybackMode};
    use voxy_scene::{SceneGraph, Transform};

    fn provider(waveform: AudioSampleWaveform, frequency_hz: f32) -> AudioSampleProviderElement {
        AudioSampleProviderElement {
            waveform,
            frequency_hz,
            duration_seconds: 0.01,
            sample_rate_hz: 8_000,
            amplitude: 1.0,
        }
    }

    fn samples(clip: &Clip) -> Vec<[f32; 2]> {
        clip.frames().to_vec()
    }

    fn scene_with_provider(provider: AudioSampleProviderElement) -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(4);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: String::new(),
                    spatial: false,
                    ..Default::default()
                },
            )
            .unwrap();
        scene.insert_component(owner, provider).unwrap();
        (scene, owner)
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one test exercises every field, default, alias and bound"
    )]
    fn serde_defaults_unknown_fields_and_bounds() {
        let defaults: AudioSampleProviderElement = serde_json::from_str("{}").unwrap();
        assert_eq!(defaults, AudioSampleProviderElement::default());
        assert_eq!(defaults.waveform, AudioSampleWaveform::Sine);
        assert_eq!(defaults.frequency_hz, 440.0);
        assert_eq!(defaults.duration_seconds, 1.0);
        assert_eq!(defaults.sample_rate_hz, 48_000);
        assert_eq!(defaults.amplitude, 1.0);
        assert!(defaults.valid() && defaults.valid_for_clip());

        let parsed: AudioSampleProviderElement = serde_json::from_str(
            r#"{"waveform":"triangle","frequency_hz":220.5,"duration_seconds":0.25,"sample_rate_hz":44100,"amplitude":0.25}"#,
        )
        .unwrap();
        assert_eq!(parsed.waveform, AudioSampleWaveform::Triangle);
        assert_eq!(parsed.frequency_hz, 220.5);
        assert_eq!(parsed.duration_seconds, 0.25);
        assert_eq!(parsed.sample_rate_hz, 44_100);
        assert_eq!(parsed.amplitude, 0.25);
        assert!(parsed.valid());
        let roundtrip: AudioSampleProviderElement =
            serde_json::from_value(serde_json::to_value(parsed).unwrap()).unwrap();
        assert_eq!(roundtrip, parsed);

        for (name, expected) in [
            ("sine", AudioSampleWaveform::Sine),
            ("square", AudioSampleWaveform::Square),
            ("triangle", AudioSampleWaveform::Triangle),
            ("saw", AudioSampleWaveform::Saw),
            ("sawtooth", AudioSampleWaveform::Saw),
        ] {
            let mut value = serde_json::to_value(defaults).unwrap();
            value["waveform"] = serde_json::json!(name);
            let parsed: AudioSampleProviderElement = serde_json::from_value(value).unwrap();
            assert_eq!(parsed.waveform, expected);
        }
        assert!(serde_json::from_str::<AudioSampleProviderElement>(r#"{"extra":1}"#).is_err());
        assert!(
            serde_json::from_str::<AudioSampleProviderElement>(r#"{"waveform":"noise"}"#).is_err()
        );

        // Every field bound is independently valid at its endpoints.
        for frequency_hz in [
            AUDIO_SAMPLE_PROVIDER_FREQUENCY_MIN_HZ,
            AUDIO_SAMPLE_PROVIDER_FREQUENCY_MAX_HZ,
        ] {
            let value = AudioSampleProviderElement {
                frequency_hz,
                ..defaults
            };
            assert!(value.valid(), "{value:?}");
        }
        for duration_seconds in [
            AUDIO_SAMPLE_PROVIDER_DURATION_MIN_SECONDS,
            AUDIO_SAMPLE_PROVIDER_DURATION_MAX_SECONDS,
        ] {
            let value = AudioSampleProviderElement {
                duration_seconds,
                sample_rate_hz: 8_000,
                ..defaults
            };
            assert!(value.valid() && value.valid_for_clip(), "{value:?}");
        }
        for sample_rate_hz in [
            AUDIO_SAMPLE_PROVIDER_SAMPLE_RATE_MIN_HZ,
            AUDIO_SAMPLE_PROVIDER_SAMPLE_RATE_MAX_HZ,
        ] {
            let value = AudioSampleProviderElement {
                sample_rate_hz,
                duration_seconds: 0.01,
                ..defaults
            };
            assert!(value.valid() && value.valid_for_clip(), "{value:?}");
        }
        for amplitude in [
            AUDIO_SAMPLE_PROVIDER_AMPLITUDE_MIN,
            AUDIO_SAMPLE_PROVIDER_AMPLITUDE_MAX,
        ] {
            let value = AudioSampleProviderElement {
                amplitude,
                ..defaults
            };
            assert!(value.valid(), "{value:?}");
        }
        for bad in [
            AudioSampleProviderElement {
                frequency_hz: 0.999,
                ..defaults
            },
            AudioSampleProviderElement {
                frequency_hz: 20_000.1,
                ..defaults
            },
            AudioSampleProviderElement {
                frequency_hz: f32::NAN,
                ..defaults
            },
            AudioSampleProviderElement {
                duration_seconds: 0.009,
                ..defaults
            },
            AudioSampleProviderElement {
                duration_seconds: 60.1,
                ..defaults
            },
            AudioSampleProviderElement {
                duration_seconds: f32::INFINITY,
                ..defaults
            },
            AudioSampleProviderElement {
                sample_rate_hz: 7_999,
                ..defaults
            },
            AudioSampleProviderElement {
                sample_rate_hz: 48_001,
                ..defaults
            },
            AudioSampleProviderElement {
                amplitude: -0.01,
                ..defaults
            },
            AudioSampleProviderElement {
                amplitude: 1.01,
                ..defaults
            },
            AudioSampleProviderElement {
                amplitude: f32::NAN,
                ..defaults
            },
        ] {
            assert!(!bad.valid(), "{bad:?}");
            assert!(bad.synthesize().is_err());
        }
        // 60 s at 48 kHz is field-valid but over the shared 480000-frame budget.
        let too_long = AudioSampleProviderElement {
            duration_seconds: 60.0,
            ..defaults
        };
        assert!(too_long.valid());
        assert!(!too_long.valid_for_clip());
        assert!(too_long.synthesize().is_err());
    }

    #[test]
    fn waveform_values_phase_endpoints_amplitude_and_rate() {
        // 8 kHz / 2 kHz => phases 0, .25, .5, .75 in the first four samples.
        let expected = [
            (AudioSampleWaveform::Sine, [0.0, 1.0, 0.0, -1.0]),
            (AudioSampleWaveform::Square, [1.0, 1.0, -1.0, -1.0]),
            (AudioSampleWaveform::Triangle, [0.0, 1.0, 0.0, -1.0]),
            (AudioSampleWaveform::Saw, [-1.0, -0.5, 0.0, 0.5]),
        ];
        for (waveform, values) in expected {
            let clip = provider(waveform, 2_000.0).synthesize().unwrap();
            assert_eq!(clip.sample_rate(), 8_000);
            assert_eq!(clip.frame_count(), 80);
            let frames = samples(&clip);
            for (index, value) in values.into_iter().enumerate() {
                assert!(
                    (frames[index][0] - value).abs() < 1e-6,
                    "{waveform:?} {index}"
                );
                assert_eq!(frames[index][0], frames[index][1]);
            }
            // Phase 0 repeats every 4 samples (period 4 at 8 kHz / 2 kHz).
            assert_eq!(frames[0], frames[4]);
            assert_eq!(frames[1], frames[5]);
            // The final sample is phase (frames - 1) * 2 / 8000, not phase 1.
            assert_eq!(frames[79], frames[3]);
        }
        // Sine endpoints: starts at 0, ends at phase 0.75 after 79 samples
        // (phase step .25 at 2 kHz / 8 kHz => sample 79 is phase .75).
        let sine = samples(
            &provider(AudioSampleWaveform::Sine, 2_000.0)
                .synthesize()
                .unwrap(),
        );
        assert!(sine[0][0].abs() < 1e-9);
        assert!((sine[79][0] + 1.0).abs() < 1e-6);

        // Amplitude scales every sample; 0 is exact silence.
        let scaled = AudioSampleProviderElement {
            amplitude: 0.25,
            ..provider(AudioSampleWaveform::Sine, 2_000.0)
        };
        let frames = samples(&scaled.synthesize().unwrap());
        assert!((frames[1][0] - 0.25).abs() < 1e-6);
        assert!((frames[3][0] + 0.25).abs() < 1e-6);
        let silent = AudioSampleProviderElement {
            amplitude: 0.0,
            ..provider(AudioSampleWaveform::Square, 2_000.0)
        };
        assert!(
            samples(&silent.synthesize().unwrap())
                .iter()
                .all(|s| *s == [0.0; 2])
        );

        // Duration rounds the frame count: 0.0101 s at 8 kHz => round(80.8) = 81.
        let rounded = AudioSampleProviderElement {
            duration_seconds: 0.0101,
            ..provider(AudioSampleWaveform::Sine, 2_000.0)
        };
        assert_eq!(rounded.bounded_frame_count(), Some(81));
        assert_eq!(rounded.synthesize().unwrap().frame_count(), 81);
        // A different provider rate changes both rate and length.
        let fast = AudioSampleProviderElement {
            duration_seconds: 0.02,
            sample_rate_hz: 44_100,
            ..provider(AudioSampleWaveform::Sine, 440.0)
        };
        let clip = fast.synthesize().unwrap();
        assert_eq!(clip.sample_rate(), 44_100);
        assert_eq!(clip.frame_count(), 882);
        // Deterministic: two independent syntheses are bit-identical.
        assert_eq!(
            clip.to_pcm_bytes().unwrap(),
            fast.synthesize().unwrap().to_pcm_bytes().unwrap()
        );
    }

    #[test]
    fn synthesis_resamples_to_a_different_mixer_rate() {
        let value = AudioSampleProviderElement {
            waveform: AudioSampleWaveform::Sine,
            frequency_hz: 440.0,
            duration_seconds: 0.05,
            sample_rate_hz: 44_100,
            amplitude: 0.5,
        };
        let native = value.synthesize().unwrap();
        assert_eq!(native.sample_rate(), 44_100);
        assert_eq!(native.frame_count(), 2_205);
        let at_mixer = value.synthesize_at_rate(48_000).unwrap();
        assert_eq!(at_mixer.sample_rate(), 48_000);
        assert_eq!(at_mixer.frame_count(), 2_400);
        assert!(at_mixer.frames().iter().all(|frame| frame[0] == frame[1]));
        assert!(
            at_mixer
                .frames()
                .iter()
                .all(|frame| frame[0].is_finite() && frame[0].abs() <= 1.0)
        );
        let again = value.synthesize_at_rate(48_000).unwrap();
        assert_eq!(
            at_mixer.to_pcm_bytes().unwrap(),
            again.to_pcm_bytes().unwrap()
        );
        // Same-rate synthesis returns the native clip unchanged.
        let direct = value.synthesize_at_rate(44_100).unwrap();
        assert_eq!(
            direct.to_pcm_bytes().unwrap(),
            native.to_pcm_bytes().unwrap()
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one test covers owner, inactive, budget and conflict extraction errors"
    )]
    fn extraction_validates_owner_bounds_inactive_and_override_asset() {
        let (scene, owner) = scene_with_provider(provider(AudioSampleWaveform::Sine, 440.0));
        let snapshot = extract_scene_audio(&scene, 4).unwrap();
        let source = &snapshot.sources[0];
        assert_eq!(source.owner, owner);
        assert_eq!(source.descriptor.asset, "");
        assert!(source.playback_assets.is_empty());
        assert_eq!(
            source.sample_provider,
            Some(provider(AudioSampleWaveform::Sine, 440.0))
        );
        assert!(snapshot.import_recipes().unwrap().is_empty());

        // The provider overrides a non-empty authored asset (asset need not exist).
        let mut scene = SceneGraph::new(4);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "does-not-exist".into(),
                    spatial: false,
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(owner, provider(AudioSampleWaveform::Square, 220.0))
            .unwrap();
        let snapshot = extract_scene_audio(&scene, 4).unwrap();
        assert_eq!(snapshot.sources[0].descriptor.asset, "does-not-exist");
        assert!(snapshot.sources[0].playback_assets.is_empty());
        assert!(snapshot.import_recipes().unwrap().is_empty());

        // Invalid descriptors fail even on inactive owners.
        let mut scene = SceneGraph::new(4);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    spatial: false,
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioSampleProviderElement {
                    frequency_hz: 0.0,
                    ..Default::default()
                },
            )
            .unwrap();
        scene.set_active(owner, false).unwrap();
        let error = extract_scene_audio(&scene, 4).unwrap_err().to_string();
        assert!(error.contains("game.audio-sample-provider.v1"), "{error}");

        // A valid inactive provider still requires a same-owner AudioSource.
        let mut scene = SceneGraph::new(4);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, AudioSampleProviderElement::default())
            .unwrap();
        scene.set_active(owner, false).unwrap();
        let error = extract_scene_audio(&scene, 4).unwrap_err().to_string();
        assert!(
            error.contains("game.audio-sample-provider.v1")
                && error.contains("requires a same-owner game.audio-source.v1"),
            "{error}"
        );

        // Over-budget clips are rejected at extraction, including inactive owners.
        let mut scene = SceneGraph::new(4);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    spatial: false,
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioSampleProviderElement {
                    duration_seconds: 60.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let error = extract_scene_audio(&scene, 4).unwrap_err().to_string();
        assert!(error.contains("480000-frame"), "{error}");

        // Provider and random container conflict on one owner.
        let (mut scene, owner) = scene_with_provider(provider(AudioSampleWaveform::Sine, 440.0));
        scene
            .insert_component(
                owner,
                AudioRandomContainerElement {
                    assets: vec!["a".into()],
                    playback_mode: AudioRandomPlaybackMode::Sequential,
                    avoid_repeating: false,
                    start_index: 0,
                    seed: 0,
                },
            )
            .unwrap();
        let error = extract_scene_audio(&scene, 4).unwrap_err().to_string();
        assert!(
            error.contains("game.audio-sample-provider.v1")
                && error.contains("game.audio-random-container.v1"),
            "{error}"
        );
    }

    #[test]
    fn empty_asset_without_provider_stays_the_legacy_error() {
        let mut scene = SceneGraph::new(4);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let legacy = AudioSource {
            asset: String::new(),
            spatial: false,
            ..Default::default()
        };
        assert!(!legacy.valid());
        assert!(legacy.valid_with_sample_provider(true));
        scene.insert_component(owner, legacy).unwrap();
        let error = extract_scene_audio(&scene, 4).unwrap_err().to_string();
        assert!(error.contains("game.audio-source.v1"), "{error}");

        // Valid legacy sources are unaffected by the provider-aware overload.
        let valid = AudioSource {
            asset: "tone".into(),
            spatial: false,
            ..Default::default()
        };
        assert!(valid.valid());
        assert!(valid.valid_with_sample_provider(false));
        assert!(valid.valid_with_sample_provider(true));
        let bad = AudioSource {
            asset: "bad\u{0}name".into(),
            spatial: false,
            ..Default::default()
        };
        assert!(!bad.valid_with_sample_provider(true));
    }

    #[test]
    fn provider_snapshot_carries_range_and_other_source_fields() {
        let (mut scene, owner) = scene_with_provider(provider(AudioSampleWaveform::Saw, 100.0));
        scene
            .insert_component(
                owner,
                AudioRange {
                    start_seconds: 0.002,
                    end_seconds: 0.006,
                },
            )
            .unwrap();
        let snapshot = extract_scene_audio(&scene, 4).unwrap();
        let source: &AudioSourceSnapshot = &snapshot.sources[0];
        assert_eq!(source.range.unwrap().start_seconds, 0.002);
        assert_eq!(source.descriptor.rolloff_mode, AudioRolloffMode::Legacy);
        assert!(source.sample_provider.is_some());
    }
}
