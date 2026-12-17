//! Unity `AudioRandomContainer`-style clip variation (`game.audio-random-container.v1`).
//!
//! A container is authored on the same owner as an [`super::AudioSource`]. It
//! supplies an ordered list of clip variants (`1..=32` unique, nonempty,
//! `<=1024`-byte asset keys) that replaces the source's single authored
//! `AudioSource::asset` at playback selection. The authored asset stays
//! required and validated so legacy authoring and localization flows remain
//! intact; a container merely chooses which variant starts (and continues)
//! playing.
//!
//! `playback_mode` is `random` by default (a deterministic per-source seeded
//! RNG picks each variant) or `sequential` (authored order starting at
//! `start_index` and cycling). `avoid_repeating` prevents the same variant
//! from being selected twice in a row in random mode; sequential mode already
//! cycles through every variant. Looping reuses [`super::AudioSource::looping`]:
//! every loop wrap is a new selection opportunity. Runtime selection state is
//! owned by `SceneAudioRuntime`; extraction only validates and snapshots the
//! descriptor.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Maximum number of playback variants in one random container.
pub const AUDIO_RANDOM_CONTAINER_MAX_ASSETS: usize = 32;
/// Maximum byte length of one container asset key.
pub const AUDIO_RANDOM_CONTAINER_MAX_ASSET_BYTES: usize = 1024;

/// How a random container picks the next playback variant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioRandomPlaybackMode {
    /// Pick a deterministic pseudo-random variant (seeded per source); the
    /// default when the field is omitted.
    #[default]
    Random,
    /// Advance through `assets` in authored order, starting at `start_index`.
    Sequential,
}

/// Authored random-container playlist for a same-owner [`super::AudioSource`].
///
/// Valid iff `assets` has `1..=32` entries which are unique, nonempty,
/// `<=1024` bytes and free of control characters, and `start_index` addresses
/// an authored entry. `playback_mode` defaults to `random`, `avoid_repeating`
/// defaults to `false` and `start_index` defaults to `0`. `seed` (default `0`)
/// selects the deterministic per-source RNG stream together with the source's
/// ordinal and asset list, so equal seeds reproduce equal sequences.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioRandomContainerElement {
    /// Ordered clip variant asset keys.
    pub assets: Vec<String>,
    /// `random` (default) or `sequential`.
    #[serde(default)]
    pub playback_mode: AudioRandomPlaybackMode,
    /// Never pick the same variant twice in a row in random mode (`false` by
    /// default); sequential mode naturally cycles and ignores this flag.
    #[serde(default)]
    pub avoid_repeating: bool,
    /// First sequential variant index (`0` by default); must address
    /// `assets`.
    #[serde(default)]
    pub start_index: u16,
    /// Authored RNG seed for random mode (`0` by default); the per-source RNG
    /// also mixes the source ordinal and asset list so two sources with the
    /// same playlist do not automatically draw the same order.
    #[serde(default)]
    pub seed: u64,
}

impl Default for AudioRandomContainerElement {
    /// Authoring baseline: an empty playlist (`valid()` is false until
    /// variants are added), random mode, no repetition guard and index `0`.
    fn default() -> Self {
        Self {
            assets: Vec::new(),
            playback_mode: AudioRandomPlaybackMode::Random,
            avoid_repeating: false,
            start_index: 0,
            seed: 0,
        }
    }
}

impl AudioRandomContainerElement {
    /// Whether the playlist bounds, asset keys and start index are valid.
    #[must_use]
    pub fn valid(&self) -> bool {
        if self.assets.is_empty() || self.assets.len() > AUDIO_RANDOM_CONTAINER_MAX_ASSETS {
            return false;
        }
        let mut unique = HashSet::with_capacity(self.assets.len());
        self.assets
            .iter()
            .all(|asset| valid_container_asset_key(asset) && unique.insert(asset.as_str()))
            && usize::from(self.start_index) < self.assets.len()
    }

    /// First sequential variant index (always in range when [`Self::valid`]).
    #[must_use]
    pub fn first_index(&self) -> usize {
        usize::from(self.start_index).min(self.assets.len().saturating_sub(1))
    }
}

/// Whether `asset` is a valid container playback asset key: nonempty, at most
/// `1024` bytes and free of control characters (the same key rule as
/// [`super::AudioSource::asset`]).
#[must_use]
pub fn valid_container_asset_key(asset: &str) -> bool {
    !asset.is_empty()
        && asset.len() <= AUDIO_RANDOM_CONTAINER_MAX_ASSET_BYTES
        && !asset.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_serde_roundtrip_follow_the_authored_contract() {
        let parsed: AudioRandomContainerElement = serde_json::from_str(
            r#"{"assets":["a","b","c"],"playback_mode":"sequential","avoid_repeating":true,"start_index":2,"seed":7}"#,
        )
        .unwrap();
        assert_eq!(parsed.playback_mode, AudioRandomPlaybackMode::Sequential);
        assert!(parsed.avoid_repeating);
        assert_eq!(parsed.start_index, 2);
        assert_eq!(parsed.seed, 7);
        assert!(parsed.valid());
        let json = serde_json::to_string(&parsed).unwrap();
        assert_eq!(
            serde_json::from_str::<AudioRandomContainerElement>(&json).unwrap(),
            parsed
        );

        let defaults: AudioRandomContainerElement =
            serde_json::from_str(r#"{"assets":["only"]}"#).unwrap();
        assert_eq!(defaults.playback_mode, AudioRandomPlaybackMode::Random);
        assert!(!defaults.avoid_repeating);
        assert_eq!(defaults.start_index, 0);
        assert_eq!(defaults.seed, 0);
        assert!(defaults.valid());
        assert_eq!(defaults.first_index(), 0);
        assert!(
            serde_json::from_str::<AudioRandomContainerElement>(
                r#"{"assets":["only"],"unknown":1}"#
            )
            .is_err()
        );
        assert!(
            serde_json::from_str::<AudioRandomContainerElement>(
                r#"{"assets":["only"],"playback_mode":"shuffle"}"#
            )
            .is_err()
        );
    }

    #[test]
    fn validation_rejects_empty_duplicate_oversized_and_out_of_range_containers() {
        assert!(!AudioRandomContainerElement::default().valid());
        let valid = AudioRandomContainerElement {
            assets: vec!["a".into(), "b".into()],
            ..Default::default()
        };
        assert!(valid.valid());

        let duplicate = AudioRandomContainerElement {
            assets: vec!["a".into(), "a".into()],
            ..Default::default()
        };
        assert!(!duplicate.valid());
        for assets in [
            vec![String::new()],
            vec!["bad\nkey".into()],
            vec!["x".repeat(AUDIO_RANDOM_CONTAINER_MAX_ASSET_BYTES + 1)],
        ] {
            assert!(
                !AudioRandomContainerElement {
                    assets,
                    ..Default::default()
                }
                .valid()
            );
        }
        let too_many: Vec<String> = (0..=AUDIO_RANDOM_CONTAINER_MAX_ASSETS)
            .map(|index| format!("clip-{index}"))
            .collect();
        assert!(
            !AudioRandomContainerElement {
                assets: too_many,
                ..Default::default()
            }
            .valid()
        );
        assert!(
            AudioRandomContainerElement {
                assets: (0..AUDIO_RANDOM_CONTAINER_MAX_ASSETS)
                    .map(|index| format!("clip-{index}"))
                    .collect(),
                ..Default::default()
            }
            .valid()
        );
        assert!(
            !AudioRandomContainerElement {
                assets: vec!["a".into()],
                start_index: 1,
                ..Default::default()
            }
            .valid()
        );
        assert!(
            AudioRandomContainerElement {
                assets: vec!["a".into()],
                start_index: 0,
                ..Default::default()
            }
            .valid()
        );
    }
}
