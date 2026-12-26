//! Host-injected microphone PCM stream (`game.audio-microphone.v1`).
//!
//! A same-owner [`AudioMicrophoneElement`] turns an [`AudioSource`] into a
//! live loopback of PCM pushed by the host. No capture backend is wired:
//! `device` is an opaque host routing hint, and the host (native app, editor,
//! browser shell or integration) feeds mono normalized samples with
//! [`crate::SceneAudioRuntime::push_microphone_pcm`]. The runtime keeps a
//! bounded per-owner ring buffer and, on the next synchronization, turns its
//! current contents into a stereo [`voxy_audio::Clip`] (the mono sample is
//! duplicated to both channels) that is then played through the normal
//! `AudioSource` voice path, so gain/mute, pitch/Doppler, spatial routing,
//! pan, reverb, filters, priority, seek, `AudioRange` and `play_source` behave
//! as they do for any other clip.
//!
//! # Fields and validation
//!
//! `device` is an optional opaque host identifier (omitted from JSON when
//! absent; when present it must be non-empty, at most 1024 bytes and contain
//! no control characters). `sample_rate_hz` is `8000..=48000` (default
//! `48000`); `buffer_seconds` is finite and in `0.05..=2.0` (default `0.25`);
//! `loop` (Rust field `looping`) is the effective looping flag (default
//! `true`) and overrides `AudioSource.looping` for microphone playback. Every
//! descriptor is validated on every owner, including inactive owners; an
//! orphan microphone without a same-owner `AudioSource` fails extraction and
//! synchronization. A microphone cannot share an owner with
//! `game.audio-sample-provider.v1` or `game.audio-random-container.v1`.
//! `AudioSource.looping` is still validated and checkpointed, but it does not
//! decide microphone looping: the microphone `loop` flag is the effective
//! setting (the legacy `set_source_looping` setter still applies to the live
//! mixer voice until the next clip reload, exactly like other local overrides).
//!
//! A microphone overrides `AudioSource.asset`: the asset may be empty, and a
//! non-empty asset is still validated but ignored (no import recipe is
//! emitted). A source with neither an asset nor a microphone stays the legacy
//! `game.audio-source.v1` error.
//!
//! # Buffer and playback semantics
//!
//! The ring capacity is `floor(buffer_seconds * sample_rate_hz)` frames
//! (`400..=96000` under the authored bounds). [`crate::SceneAudioRuntime::push_microphone_pcm`]
//! validates every sample as finite and inside `[-1, 1]` before changing any
//! state, appends the samples and drops the oldest frames so the retained
//! window is the newest `capacity` frames (a push longer than the capacity
//! keeps only its newest `capacity` values). An empty push is an accepted
//! no-op; an invalid sample rejects the whole push; an unknown owner or an
//! owner without a microphone is a strict error.
//!
//! Every accepted non-empty push advances the owner's stream revision. The
//! next synchronization treats a changed revision like a new asset
//! publication: it rebuilds the clip from the current ring buffer in
//! chronological order (oldest kept sample first, at `sample_rate_hz`,
//! converted with the bounded filtered resampler when the mixer rate differs)
//! and restarts the voice at the start of that clip. This is a live loopback
//! model, not a gapless stream: a new push does not overlap or splice into the
//! previous buffer, and a live cursor is reset to the buffer start (unless a
//! pending seek was recorded while stopped). When no push happened since the
//! last sync the buffer is unchanged: the existing clip keeps playing, a
//! looping voice wraps, and a one-shot still completes.
//!
//! Before any samples arrive there is no clip: the source is silent and no
//! voice is created (regardless of `play_on_awake`); `play_source` on an empty
//! buffer fails because there is no clip yet. Once a clip exists, normal
//! playback rules apply: `loop = true` repeats the ring-buffer clip, `loop =
//! false` plays it through once and stops. A later non-empty push is a new
//! publication, so a source that was started before (including an explicitly
//! stopped or completed one-shot) restarts; a `play_on_awake: false` source
//! that has never been started still waits for `play_source`. `time`, seek
//! and `AudioRange` address the current buffered clip exactly like any other
//! clip.
//!
//! # Checkpointing
//!
//! The ring buffer and stream revision are transient live state and are not
//! checkpointed. A microphone source contributes an optional per-source
//! `microphone` descriptor to the checkpoint and its transient voice is
//! omitted from the mixer wire; restoring yields the same microphone source
//! with an empty buffer, no clip and no voice, silent until the host pushes
//! new PCM and synchronizes again. Legacy wires without a microphone omit the
//! field and stay byte-identical.

use super::{AudioRandomContainerElement, AudioSampleProviderElement, AudioSource};
use crate::GameplayError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use voxy_scene::{NodeId, SceneGraph};

/// Schema name of the host-injected microphone stream source.
pub const AUDIO_MICROPHONE_SCHEMA: &str = "game.audio-microphone.v1";
/// Lowest authored `sample_rate_hz` (inclusive).
pub const AUDIO_MICROPHONE_SAMPLE_RATE_MIN_HZ: u32 = 8_000;
/// Highest authored `sample_rate_hz` (inclusive).
pub const AUDIO_MICROPHONE_SAMPLE_RATE_MAX_HZ: u32 = 48_000;
/// Lowest authored `buffer_seconds` (inclusive).
pub const AUDIO_MICROPHONE_BUFFER_SECONDS_MIN: f32 = 0.05;
/// Highest authored `buffer_seconds` (inclusive).
pub const AUDIO_MICROPHONE_BUFFER_SECONDS_MAX: f32 = 2.0;
/// Largest possible ring capacity (`2.0 s` at `48000 Hz`).
pub const AUDIO_MICROPHONE_MAX_FRAMES: usize = 96_000;
/// Maximum accepted `device` string length in bytes.
pub const AUDIO_MICROPHONE_MAX_DEVICE_LEN: usize = 1024;

/// Host-injected microphone PCM stream on a same-owner [`AudioSource`].
///
/// Defaults: `device = None`, `sample_rate_hz = 48000`,
/// `buffer_seconds = 0.25`, `loop = true`. See the module documentation for
/// validation, buffer, playback and checkpoint semantics.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioMicrophoneElement {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    #[serde(default = "default_sample_rate_hz")]
    pub sample_rate_hz: u32,
    #[serde(default = "default_buffer_seconds")]
    pub buffer_seconds: f32,
    /// Effective microphone looping flag; JSON name is `loop`.
    #[serde(rename = "loop", default = "default_looping")]
    pub looping: bool,
}
fn default_sample_rate_hz() -> u32 {
    48_000
}
fn default_buffer_seconds() -> f32 {
    0.25
}
fn default_looping() -> bool {
    true
}
impl Default for AudioMicrophoneElement {
    fn default() -> Self {
        Self {
            device: None,
            sample_rate_hz: default_sample_rate_hz(),
            buffer_seconds: default_buffer_seconds(),
            looping: default_looping(),
        }
    }
}
impl AudioMicrophoneElement {
    /// Whether every field is finite, bounded and (for `device`) well formed.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.device.as_deref().is_none_or(|device| {
            !device.is_empty()
                && device.len() <= AUDIO_MICROPHONE_MAX_DEVICE_LEN
                && !device.chars().any(char::is_control)
        }) && (AUDIO_MICROPHONE_SAMPLE_RATE_MIN_HZ..=AUDIO_MICROPHONE_SAMPLE_RATE_MAX_HZ)
            .contains(&self.sample_rate_hz)
            && self.buffer_seconds.is_finite()
            && (AUDIO_MICROPHONE_BUFFER_SECONDS_MIN..=AUDIO_MICROPHONE_BUFFER_SECONDS_MAX)
                .contains(&self.buffer_seconds)
    }

    /// Ring-buffer capacity in mono frames: `floor(buffer_seconds *
    /// sample_rate_hz)`; `0` for an invalid descriptor.
    #[must_use]
    pub fn maximum_frames(&self) -> usize {
        if !self.valid() {
            return 0;
        }
        (f64::from(self.buffer_seconds) * f64::from(self.sample_rate_hz)).floor() as usize
    }

    /// Deterministic content revision over every microphone field (the runtime
    /// treats a changed revision like a new PCM/asset publication).
    #[must_use]
    pub fn content_revision(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        match &self.device {
            Some(device) => {
                hash = fnv(hash, &[1]);
                hash = fnv(hash, device.as_bytes());
            }
            None => hash = fnv(hash, &[0]),
        }
        hash = fnv(hash, &self.sample_rate_hz.to_le_bytes());
        hash = fnv(hash, &self.buffer_seconds.to_bits().to_le_bytes());
        fnv(hash, &[u8::from(self.looping)])
    }
}

fn fnv(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Validates every microphone descriptor (active or inactive): field bounds,
/// same-owner `AudioSource` and the provider/container conflicts. Returns the
/// validated microphones keyed by owner.
pub(crate) fn validate_microphones(
    scene: &SceneGraph,
) -> Result<HashMap<NodeId, AudioMicrophoneElement>, GameplayError> {
    let mut microphones = HashMap::new();
    for (owner, descriptor) in scene.components::<AudioMicrophoneElement>() {
        validate_microphone(scene, owner, descriptor)?;
        microphones.insert(owner, descriptor.clone());
    }
    Ok(microphones)
}

fn validate_microphone(
    scene: &SceneGraph,
    owner: NodeId,
    descriptor: &AudioMicrophoneElement,
) -> Result<(), GameplayError> {
    if !descriptor.valid() {
        return Err(format!("invalid {AUDIO_MICROPHONE_SCHEMA} descriptor on {owner:?}").into());
    }
    if scene.component::<AudioSource>(owner)?.is_none() {
        return Err(format!(
            "{AUDIO_MICROPHONE_SCHEMA} requires a same-owner game.audio-source.v1 ({owner:?})"
        )
        .into());
    }
    if scene
        .component::<AudioSampleProviderElement>(owner)?
        .is_some()
    {
        return Err(format!(
            "{AUDIO_MICROPHONE_SCHEMA} cannot share an owner with game.audio-sample-provider.v1 ({owner:?})"
        )
        .into());
    }
    if scene
        .component::<AudioRandomContainerElement>(owner)?
        .is_some()
    {
        return Err(format!(
            "{AUDIO_MICROPHONE_SCHEMA} cannot share an owner with game.audio-random-container.v1 ({owner:?})"
        )
        .into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio_scene::{
        AudioRandomPlaybackMode, AudioSource, AudioSourceSnapshot, extract_scene_audio,
    };
    use voxy_scene::{SceneGraph, Transform};

    fn microphone() -> AudioMicrophoneElement {
        AudioMicrophoneElement::default()
    }

    fn scene_with_microphone(microphone: AudioMicrophoneElement) -> (SceneGraph, NodeId) {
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
        scene.insert_component(owner, microphone).unwrap();
        (scene, owner)
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one test exercises every field, default, alias and bound"
    )]
    fn serde_defaults_unknown_fields_bounds_and_revision() {
        let defaults: AudioMicrophoneElement = serde_json::from_str("{}").unwrap();
        assert_eq!(defaults, AudioMicrophoneElement::default());
        assert_eq!(defaults.device, None);
        assert_eq!(defaults.sample_rate_hz, 48_000);
        assert_eq!(defaults.buffer_seconds, 0.25);
        assert!(defaults.looping);
        assert!(defaults.valid());
        assert_eq!(defaults.maximum_frames(), 12_000);

        let parsed: AudioMicrophoneElement = serde_json::from_str(
            r#"{"device":"Built-in Microphone","sample_rate_hz":44100,"buffer_seconds":0.5,"loop":false}"#,
        )
        .unwrap();
        assert_eq!(parsed.device.as_deref(), Some("Built-in Microphone"));
        assert_eq!(parsed.sample_rate_hz, 44_100);
        assert_eq!(parsed.buffer_seconds, 0.5);
        assert!(!parsed.looping);
        assert!(parsed.valid());
        let roundtrip: AudioMicrophoneElement =
            serde_json::from_value(serde_json::to_value(&parsed).unwrap()).unwrap();
        assert_eq!(roundtrip, parsed);
        // `device` is omitted when absent; the JSON name of `looping` is `loop`.
        let default_json = serde_json::to_value(&defaults).unwrap();
        assert!(default_json.get("device").is_none(), "{default_json}");
        assert_eq!(default_json["loop"], serde_json::json!(true));
        assert_eq!(default_json["sample_rate_hz"], serde_json::json!(48_000));
        assert_eq!(default_json["buffer_seconds"], serde_json::json!(0.25));

        assert!(serde_json::from_str::<AudioMicrophoneElement>(r#"{"extra":1}"#).is_err());
        assert!(serde_json::from_str::<AudioMicrophoneElement>(r#"{"loop":"yes"}"#).is_err());
        assert!(
            serde_json::from_str::<AudioMicrophoneElement>(r#"{"sample_rate_hz":44100.5}"#)
                .is_err()
        );

        // Bounds hold at both endpoints and reject just outside them.
        for sample_rate_hz in [
            AUDIO_MICROPHONE_SAMPLE_RATE_MIN_HZ,
            AUDIO_MICROPHONE_SAMPLE_RATE_MAX_HZ,
        ] {
            let value = AudioMicrophoneElement {
                sample_rate_hz,
                ..defaults.clone()
            };
            assert!(value.valid(), "{value:?}");
        }
        for buffer_seconds in [
            AUDIO_MICROPHONE_BUFFER_SECONDS_MIN,
            AUDIO_MICROPHONE_BUFFER_SECONDS_MAX,
        ] {
            let value = AudioMicrophoneElement {
                buffer_seconds,
                sample_rate_hz: 8_000,
                ..defaults.clone()
            };
            assert!(value.valid(), "{value:?}");
        }
        for bad in [
            AudioMicrophoneElement {
                sample_rate_hz: 7_999,
                ..defaults.clone()
            },
            AudioMicrophoneElement {
                sample_rate_hz: 48_001,
                ..defaults.clone()
            },
            AudioMicrophoneElement {
                buffer_seconds: 0.049,
                ..defaults.clone()
            },
            AudioMicrophoneElement {
                buffer_seconds: 2.001,
                ..defaults.clone()
            },
            AudioMicrophoneElement {
                buffer_seconds: f32::NAN,
                ..defaults.clone()
            },
            AudioMicrophoneElement {
                buffer_seconds: f32::INFINITY,
                ..defaults.clone()
            },
            AudioMicrophoneElement {
                device: Some(String::new()),
                ..defaults.clone()
            },
            AudioMicrophoneElement {
                device: Some("bad\u{0}device".into()),
                ..defaults.clone()
            },
            AudioMicrophoneElement {
                device: Some("d".repeat(AUDIO_MICROPHONE_MAX_DEVICE_LEN + 1)),
                ..defaults.clone()
            },
        ] {
            assert!(!bad.valid(), "{bad:?}");
            assert_eq!(bad.maximum_frames(), 0);
        }
        for device in [None, Some("host-mic-0".into())] {
            let value = AudioMicrophoneElement {
                device,
                ..defaults.clone()
            };
            assert!(value.valid());
        }
        let long_device = AudioMicrophoneElement {
            device: Some("d".repeat(AUDIO_MICROPHONE_MAX_DEVICE_LEN)),
            ..defaults.clone()
        };
        assert!(long_device.valid());

        // Capacity floors the fractional frame count.
        let floored = AudioMicrophoneElement {
            sample_rate_hz: 44_100,
            buffer_seconds: 0.1,
            ..defaults.clone()
        };
        assert_eq!(floored.maximum_frames(), 4_410);
        assert_eq!(
            AudioMicrophoneElement {
                sample_rate_hz: 8_000,
                buffer_seconds: 0.05,
                ..defaults.clone()
            }
            .maximum_frames(),
            400
        );
        assert_eq!(
            AudioMicrophoneElement {
                sample_rate_hz: 48_000,
                buffer_seconds: 2.0,
                ..defaults.clone()
            }
            .maximum_frames(),
            AUDIO_MICROPHONE_MAX_FRAMES
        );

        // The content revision changes with every field.
        let base = defaults.content_revision();
        assert_ne!(
            base,
            AudioMicrophoneElement {
                device: Some("host-mic-0".into()),
                ..defaults.clone()
            }
            .content_revision()
        );
        assert_ne!(
            base,
            AudioMicrophoneElement {
                sample_rate_hz: 44_100,
                ..defaults.clone()
            }
            .content_revision()
        );
        assert_ne!(
            base,
            AudioMicrophoneElement {
                buffer_seconds: 0.5,
                ..defaults.clone()
            }
            .content_revision()
        );
        assert_ne!(
            base,
            AudioMicrophoneElement {
                looping: false,
                ..defaults
            }
            .content_revision()
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one test covers owner, inactive, conflict and override-asset extraction errors"
    )]
    fn extraction_validates_owner_bounds_inactive_and_override_asset() {
        let (scene, owner) = scene_with_microphone(microphone());
        let snapshot = extract_scene_audio(&scene, 4).unwrap();
        let source = &snapshot.sources[0];
        assert_eq!(source.owner, owner);
        assert_eq!(source.descriptor.asset, "");
        assert!(source.playback_assets.is_empty());
        assert_eq!(source.microphone, Some(microphone()));
        assert_eq!(source.sample_provider, None);
        assert!(snapshot.import_recipes().unwrap().is_empty());

        // The microphone overrides a non-empty authored asset (which need not exist).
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
        scene.insert_component(owner, microphone()).unwrap();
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
                AudioMicrophoneElement {
                    sample_rate_hz: 7_999,
                    ..Default::default()
                },
            )
            .unwrap();
        scene.set_active(owner, false).unwrap();
        let error = extract_scene_audio(&scene, 4).unwrap_err().to_string();
        assert!(error.contains("game.audio-microphone.v1"), "{error}");

        // A valid inactive microphone still requires a same-owner AudioSource.
        let mut scene = SceneGraph::new(4);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, AudioMicrophoneElement::default())
            .unwrap();
        scene.set_active(owner, false).unwrap();
        let error = extract_scene_audio(&scene, 4).unwrap_err().to_string();
        assert!(
            error.contains("game.audio-microphone.v1")
                && error.contains("requires a same-owner game.audio-source.v1"),
            "{error}"
        );

        // Microphone and sample-provider / random-container conflict on one owner.
        let (mut scene, owner) = scene_with_microphone(microphone());
        scene
            .insert_component(
                owner,
                AudioSampleProviderElement {
                    duration_seconds: 0.01,
                    sample_rate_hz: 8_000,
                    ..Default::default()
                },
            )
            .unwrap();
        let error = extract_scene_audio(&scene, 4).unwrap_err().to_string();
        assert!(
            error.contains("game.audio-microphone.v1")
                && error.contains("game.audio-sample-provider.v1"),
            "{error}"
        );

        let (mut scene, owner) = scene_with_microphone(microphone());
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
            error.contains("game.audio-microphone.v1")
                && error.contains("game.audio-random-container.v1"),
            "{error}"
        );

        // No microphone / provider / container keeps the legacy asset requirement.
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
        let error = extract_scene_audio(&scene, 4).unwrap_err().to_string();
        assert!(error.contains("game.audio-source.v1"), "{error}");
    }

    #[test]
    fn microphone_snapshot_carries_other_source_fields_and_asset_validity() {
        let (mut scene, owner) = scene_with_microphone(AudioMicrophoneElement {
            device: Some("usb-0".into()),
            sample_rate_hz: 16_000,
            buffer_seconds: 1.0,
            looping: false,
        });
        scene
            .insert_component(
                owner,
                crate::audio_scene::AudioRange {
                    start_seconds: 0.001,
                    end_seconds: 0.002,
                },
            )
            .unwrap();
        let snapshot = extract_scene_audio(&scene, 4).unwrap();
        let source: &AudioSourceSnapshot = &snapshot.sources[0];
        assert_eq!(
            source.microphone,
            Some(AudioMicrophoneElement {
                device: Some("usb-0".into()),
                sample_rate_hz: 16_000,
                buffer_seconds: 1.0,
                looping: false,
            })
        );
        assert_eq!(source.range.unwrap().start_seconds, 0.001);
        assert_eq!(
            source.descriptor.rolloff_mode,
            crate::audio_scene::AudioRolloffMode::Legacy
        );

        // `AudioSource::valid` stays the legacy non-empty-asset rule; the
        // microphone-aware overload only relaxes the asset when a generated
        // clip source is present, and still validates a non-empty asset.
        let empty = AudioSource {
            asset: String::new(),
            spatial: false,
            ..Default::default()
        };
        assert!(!empty.valid());
        assert!(!empty.valid_with_clip_source(false));
        assert!(empty.valid_with_clip_source(true));
        assert!(empty.valid_with_sample_provider(true));
        assert!(!empty.valid_with_sample_provider(false));
        let bad_asset = AudioSource {
            asset: "bad\u{0}name".into(),
            spatial: false,
            ..Default::default()
        };
        assert!(!bad_asset.valid_with_clip_source(true));
        let valid = AudioSource {
            asset: "tone".into(),
            spatial: false,
            ..Default::default()
        };
        assert!(valid.valid());
        assert!(valid.valid_with_clip_source(true));
    }
}
