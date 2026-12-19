//! Optional measured-style HRTF profile descriptors, nearest-direction
//! selection and optional angular-proximity interpolation
//! (`game.audio-hrtf-profile.v1`).
//!
//! A profile is a same-owner component of an [`AudioListener`]: `1..=64`
//! authored `{ azimuth_deg, elevation_deg, left_taps, right_taps }` directions.
//! Azimuth is `-180..=180` degrees relative to the listener's forward axis
//! (`0` = straight ahead, `+90` = right, `±180` = behind); elevation is
//! `-90..=90` degrees above (`+`) or below the listener's up axis. Each ear
//! carries `1..=32` finite FIR taps with `|tap| <= 8.0`; taps are applied
//! verbatim (no normalisation, so single-tap profiles keep exact gain and a
//! left-only `[1.0]` tap emits only on the left ear).
//!
//! All descriptors are validated even when `enabled == false` or their owner is
//! inactive, and every profile must sit on an owner that also carries an
//! [`AudioListener`]. An `enabled` profile (default `true`) on the active
//! listener is selected for each source by **nearest direction**: the angular
//! distance between the listener-relative source direction and each authored
//! direction is the great-circle angle on the unit sphere (so azimuth wrap at
//! `±180°` and elevation are handled together); the lowest direction index
//! wins exact ties. With `interpolate == false` (the default, and the exact
//! round-46 behavior) no interpolation is performed. With `interpolate ==
//! true` the two nearest directions are blended by linear angular proximity:
//! for great-circle distances `dn <= ds` in degrees the weights are
//! `w_near = ds / (dn + ds)` and `w_far = 1 - w_near` (equal distances give
//! `0.5 / 0.5`; a target 25% along the arc from the nearer to the farther
//! direction gives `0.75 / 0.25`). An exact hit (`dn` at or below `1e-7`
//! degrees, absorbing `acos` round-off), a
//! single-direction profile or two zero-distance directions uses the
//! lowest-index nearest direction alone (weight `1`). Candidates are ordered
//! by `(distance, index)` so every tie is deterministic (lowest index first).
//! Per-ear taps are zero-padded to the longer direction's per-ear length and
//! blended componentwise; the blended raw taps then flow through the ordinary
//! [`blend_hrtf_taps`] spatial crossfade. A coincident source (distance `<=
//! 1e-6 m`), a degenerate direction basis, a disabled profile or a listener
//! without a profile yields no selected cue (legacy analytic spatialization
//! remains in effect).
//!
//! [`blend_hrtf_taps`] crossfades selected profile taps toward the identity
//! (unit-gain mono) response by the effective `spatial_blend` weight: weight
//! `0` is the exact legacy 2D route (the runtime never installs HRTF there),
//! weight `1` installs the authored taps unchanged, and partial weights use
//! `w * tap` with `1 - w` added to the first tap of each ear.
use serde::{Deserialize, Serialize};
use voxy_audio::HrtfTaps;
use voxy_scene::SceneGraph;

use super::{AudioListener, AudioListenerSnapshot};
use crate::GameplayError;

/// Maximum authored directions in one HRTF profile.
pub const AUDIO_HRTF_MAX_DIRECTIONS: usize = 64;
/// Maximum authored azimuth magnitude in degrees.
pub const AUDIO_HRTF_MAX_AZIMUTH_DEGREES: f32 = 180.0;
/// Maximum authored elevation magnitude in degrees.
pub const AUDIO_HRTF_MAX_ELEVATION_DEGREES: f32 = 90.0;
/// Minimum listener-to-source distance for direction selection (metres).
const HRTF_DIRECTION_EPSILON_M: f64 = 1.0e-6;
/// Angular distance (degrees) at or below which a target is treated as an exact
/// direction hit for interpolation. Absorbs `acos` round-off at an authored
/// direction so it uses that direction's taps alone instead of a spurious
/// secondary weight.
const HRTF_EXACT_HIT_EPSILON_DEGREES: f64 = 1.0e-7;

/// One measured-style HRTF direction: listener-relative angles plus per-ear FIR
/// taps. `azimuth_deg` is `-180..=180` (`0` ahead, `+90` right, `±180` behind)
/// and `elevation_deg` is `-90..=90` (`+` above the listener). `left_taps` and
/// `right_taps` each hold `1..=32` finite `|tap| <= 8.0` FIR coefficients.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HrtfDirection {
    pub azimuth_deg: f32,
    pub elevation_deg: f32,
    pub left_taps: Vec<f32>,
    pub right_taps: Vec<f32>,
}
impl HrtfDirection {
    /// Whether the angles are finite and inside `-180..=180` /
    /// `-90..=90` and the taps satisfy the shared `voxy_audio` HRTF bounds.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.azimuth_deg.is_finite()
            && (-AUDIO_HRTF_MAX_AZIMUTH_DEGREES..=AUDIO_HRTF_MAX_AZIMUTH_DEGREES)
                .contains(&self.azimuth_deg)
            && self.elevation_deg.is_finite()
            && (-AUDIO_HRTF_MAX_ELEVATION_DEGREES..=AUDIO_HRTF_MAX_ELEVATION_DEGREES)
                .contains(&self.elevation_deg)
            && HrtfTaps::validate(&self.left_taps, &self.right_taps).is_ok()
    }
}

fn default_hrtf_enabled() -> bool {
    true
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_false(value: &bool) -> bool {
    !*value
}

/// `game.audio-hrtf-profile.v1`: an optional measured-style HRTF profile on the
/// same owner as an [`AudioListener`].
///
/// `directions` holds `1..=64` validated [`HrtfDirection`] entries; `enabled`
/// defaults to `true` and omitted legacy scenes have no profile (the analytic
/// cue path stays bit-identical). `interpolate` defaults to `false` (omitted
/// from JSON when false), which keeps the exact round-46 nearest-direction
/// selection. When `true`, the two nearest directions are blended by linear
/// angular proximity ([`HrtfDirectionBlend`]). Validation covers every
/// descriptor, even disabled or inactive ones, and a profile without a
/// same-owner `game.audio-listener.v1` is rejected. A disabled profile is
/// ignored at extraction; its coordinates and taps are still validated.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioHrtfProfileElement {
    /// `1..=64` direction entries; the nearest match (or the nearest-two
    /// angular-proximity blend when `interpolate` is true) supplies per-ear FIR taps.
    pub directions: Vec<HrtfDirection>,
    /// Authored enable flag (default `true`); disabled profiles are validated
    /// but never selected.
    #[serde(default = "default_hrtf_enabled")]
    pub enabled: bool,
    /// Blend the two nearest directions by angular proximity (default `false`:
    /// exact round-46 nearest-direction selection). Omitted from JSON when false.
    #[serde(default, skip_serializing_if = "is_false")]
    pub interpolate: bool,
}
impl AudioHrtfProfileElement {
    /// Whether the profile has `1..=64` valid directions.
    #[must_use]
    pub fn valid(&self) -> bool {
        !self.directions.is_empty()
            && self.directions.len() <= AUDIO_HRTF_MAX_DIRECTIONS
            && self.directions.iter().all(HrtfDirection::valid)
    }
}

/// Nearest-two HRTF direction selection with angular-proximity weights.
///
/// `direction_index` is always the nearest authored direction (lowest index on
/// exact ties). `direction_weight` is `1.0` with `second_direction_index: None`
/// for nearest-only selection (`interpolate: false`), an exact direction hit, a
/// single-direction profile or two zero-distance directions. Otherwise the
/// second-nearest direction is blended in with `direction_weight` and
/// `second_direction_weight` summing to `1.0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HrtfDirectionBlend {
    /// Nearest authored direction index (lowest index on exact ties).
    pub direction_index: usize,
    /// Angular-proximity weight of `direction_index` (`1.0` for nearest-only).
    pub direction_weight: f32,
    /// Second-nearest direction index when interpolation is active, ordered by
    /// `(distance, index)`; `None` when the nearest direction alone is used.
    pub second_direction_index: Option<usize>,
    /// Angular-proximity weight of `second_direction_index` (`0.0` when none);
    /// `direction_weight + second_direction_weight == 1.0`.
    pub second_direction_weight: f32,
}
impl HrtfDirectionBlend {
    /// `[primary, secondary]` angular-proximity weights (sum to `1.0`).
    #[must_use]
    pub fn weights(&self) -> [f32; 2] {
        [self.direction_weight, self.second_direction_weight]
    }
}

/// Raw (unblended) HRTF selection for one active source snapshot: the index of
/// the nearest authored direction, its interpolation weights and the raw
/// per-ear taps (authored verbatim for nearest-only selection, blended when
/// `interpolate` is true).
#[derive(Clone, Debug, PartialEq)]
pub struct AudioHrtfCue {
    /// Index of the nearest direction in the active listener profile's `directions`.
    pub direction_index: usize,
    /// Angular-proximity weight of `direction_index` (`1.0` for nearest-only,
    /// exact-hit and single-direction selection).
    pub direction_weight: f32,
    /// Second-nearest direction index when interpolation blended two
    /// directions; `None` when the primary direction's taps are used alone.
    pub second_direction_index: Option<usize>,
    /// Weight of `second_direction_index` (`0.0` when none).
    pub second_direction_weight: f32,
    /// Raw left-ear (output channel 0) FIR taps; blended componentwise when
    /// `second_direction_index` is `Some`.
    pub left_taps: Vec<f32>,
    /// Raw right-ear (output channel 1) FIR taps; blended componentwise when
    /// `second_direction_index` is `Some`.
    pub right_taps: Vec<f32>,
}
impl AudioHrtfCue {
    /// Interpolation metadata for this cue (see [`HrtfDirectionBlend`]).
    #[must_use]
    pub fn blend(&self) -> HrtfDirectionBlend {
        HrtfDirectionBlend {
            direction_index: self.direction_index,
            direction_weight: self.direction_weight,
            second_direction_index: self.second_direction_index,
            second_direction_weight: self.second_direction_weight,
        }
    }

    /// `[primary, secondary]` angular-proximity weights (sum to `1.0`).
    #[must_use]
    pub fn direction_weights(&self) -> [f32; 2] {
        [self.direction_weight, self.second_direction_weight]
    }
}

/// Listener-relative azimuth/elevation of `source_position` in degrees.
///
/// Azimuth `0` is directly ahead (`+forward`), `+90` is the listener's right
/// (`+right`), `-90` the listener's left and `±180` directly behind; elevation
/// is `+90` straight up (`+up`) and `-90` straight down. Returns `None` for
/// nonfinite geometry, a degenerate listener basis or a coincident source
/// (`distance <= 1e-6 m`).
#[must_use]
pub fn source_hrtf_direction_degrees(
    listener_position: [f32; 3],
    listener_right: [f32; 3],
    listener_forward: [f32; 3],
    listener_up: [f32; 3],
    source_position: [f32; 3],
) -> Option<(f32, f32)> {
    if listener_position
        .iter()
        .chain(&listener_right)
        .chain(&listener_forward)
        .chain(&listener_up)
        .chain(&source_position)
        .any(|value| !value.is_finite())
    {
        return None;
    }
    let delta = std::array::from_fn::<f64, 3, _>(|axis| {
        f64::from(source_position[axis]) - f64::from(listener_position[axis])
    });
    let distance = delta.iter().map(|value| value * value).sum::<f64>().sqrt();
    if !distance.is_finite() || distance <= HRTF_DIRECTION_EPSILON_M {
        return None;
    }
    let normalize = |axis: [f32; 3]| -> Option<[f64; 3]> {
        let values = axis.map(f64::from);
        let length = values.iter().map(|value| value * value).sum::<f64>().sqrt();
        (length.is_finite() && length > 1.0e-12).then(|| values.map(|value| value / length))
    };
    let right = normalize(listener_right)?;
    let forward = normalize(listener_forward)?;
    let up = normalize(listener_up)?;
    let direction = delta.map(|value| value / distance);
    let dot = |basis: [f64; 3]| -> f64 {
        direction
            .iter()
            .zip(basis)
            .map(|(value, basis)| value * basis)
            .sum::<f64>()
    };
    let lateral = dot(right);
    let ahead = dot(forward);
    let vertical = dot(up).clamp(-1.0, 1.0);
    let elevation = vertical.asin().to_degrees() as f32;
    let azimuth = lateral.atan2(ahead).to_degrees() as f32;
    Some((
        if azimuth == 0.0 { 0.0 } else { azimuth },
        if elevation == 0.0 { 0.0 } else { elevation },
    ))
}

/// Great-circle angular distance in degrees between two listener-relative
/// directions (handles azimuth wrap at `±180°` and elevation together).
#[must_use]
pub fn hrtf_angular_distance_degrees(a: (f32, f32), b: (f32, f32)) -> f64 {
    let unit = |(azimuth_deg, elevation_deg): (f32, f32)| -> [f64; 3] {
        let azimuth = f64::from(azimuth_deg).to_radians();
        let elevation = f64::from(elevation_deg).to_radians();
        [
            elevation.cos() * azimuth.sin(),
            elevation.sin(),
            elevation.cos() * azimuth.cos(),
        ]
    };
    let a = unit(a);
    let b = unit(b);
    let dot = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0);
    dot.acos().to_degrees()
}

/// Sorted `(index, great-circle distance)` candidates for a target direction.
/// Ordering is `(distance, index)`, so equal distances keep the lowest index
/// first (the round-46 tie rule).
fn hrtf_direction_distances(
    profile: &AudioHrtfProfileElement,
    target: (f32, f32),
) -> Vec<(usize, f64)> {
    let mut distances: Vec<(usize, f64)> = profile
        .directions
        .iter()
        .enumerate()
        .map(|(index, direction)| {
            (
                index,
                hrtf_angular_distance_degrees(
                    target,
                    (direction.azimuth_deg, direction.elevation_deg),
                ),
            )
        })
        .filter(|(_, distance)| distance.is_finite())
        .collect();
    distances.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    distances
}

/// Index of the profile direction nearest to the listener→source direction.
///
/// Angular distance is the great-circle angle on the unit sphere. Exact ties
/// keep the lowest authored index (candidates are ordered by `(distance,
/// index)`). Returns `None` for an invalid/empty profile, nonfinite geometry
/// or a coincident source.
#[must_use]
pub fn select_hrtf_direction(
    profile: &AudioHrtfProfileElement,
    listener: &AudioListenerSnapshot,
    source_position: [f32; 3],
) -> Option<usize> {
    if !profile.valid() {
        return None;
    }
    let target = source_hrtf_direction_degrees(
        listener.position,
        listener.right,
        listener.forward,
        listener.up,
        source_position,
    )?;
    hrtf_direction_distances(profile, target)
        .first()
        .map(|&(index, _)| index)
}

/// Nearest-two direction selection plus linear angular-proximity weights.
///
/// With `interpolate == false` this is exactly the round-46 nearest-direction
/// selection: `direction_weight == 1.0` and no second direction. With
/// `interpolate == true` the two nearest directions are ordered by
/// `(distance, index)` and weighted `w_near = d_far / (d_near + d_far)`,
/// `w_far = 1 - w_near` (equal distances give `0.5 / 0.5`). An exact hit
/// (`d_near <= 1e-7` degrees), a single-direction profile or two
/// zero-distance directions uses the lowest-index nearest direction alone.
/// Returns `None` for an invalid/empty profile, nonfinite geometry or a
/// coincident source.
#[must_use]
pub fn select_hrtf_direction_blend(
    profile: &AudioHrtfProfileElement,
    listener: &AudioListenerSnapshot,
    source_position: [f32; 3],
) -> Option<HrtfDirectionBlend> {
    if !profile.valid() {
        return None;
    }
    let target = source_hrtf_direction_degrees(
        listener.position,
        listener.right,
        listener.forward,
        listener.up,
        source_position,
    )?;
    let distances = hrtf_direction_distances(profile, target);
    let &(direction_index, direction_distance) = distances.first()?;
    let mut blend = HrtfDirectionBlend {
        direction_index,
        direction_weight: 1.0,
        second_direction_index: None,
        second_direction_weight: 0.0,
    };
    if !profile.interpolate || direction_distance <= HRTF_EXACT_HIT_EPSILON_DEGREES {
        return Some(blend);
    }
    let Some(&(second_direction_index, second_distance)) = distances.get(1) else {
        return Some(blend);
    };
    if second_distance <= HRTF_EXACT_HIT_EPSILON_DEGREES {
        return Some(blend);
    }
    let total = direction_distance + second_distance;
    if !total.is_finite() || total <= 0.0 {
        return Some(blend);
    }
    let weight = (second_distance / total).clamp(0.0, 1.0) as f32;
    let second_weight = 1.0 - weight;
    if !(0.0..=1.0).contains(&weight) || second_weight <= 0.0 {
        return Some(blend);
    }
    blend.direction_weight = weight;
    blend.second_direction_index = Some(second_direction_index);
    blend.second_direction_weight = second_weight;
    Some(blend)
}

/// Blends one ear's tap vectors componentwise after zero-padding the shorter
/// vector to the longer length. Accumulation uses `f64`, rounded once to `f32`.
fn blend_hrtf_direction_taps(
    primary: &[f32],
    secondary: &[f32],
    primary_weight: f32,
    secondary_weight: f32,
) -> Vec<f32> {
    let length = primary.len().max(secondary.len());
    (0..length)
        .map(|index| {
            let primary_tap = primary.get(index).copied().unwrap_or(0.0);
            let secondary_tap = secondary.get(index).copied().unwrap_or(0.0);
            (f64::from(primary_tap) * f64::from(primary_weight)
                + f64::from(secondary_tap) * f64::from(secondary_weight)) as f32
        })
        .collect()
}

/// Selects the nearest profile direction (or, when `interpolate` is true, the
/// angular-proximity blend of the two nearest directions) and copies/blends
/// its raw per-ear taps into an [`AudioHrtfCue`]. Disabled profiles and
/// missing/disabled listener profiles yield `None`.
#[must_use]
pub fn source_hrtf_cue(
    listener: Option<AudioListenerSnapshot>,
    profile: Option<&AudioHrtfProfileElement>,
    source_position: [f32; 3],
) -> Option<AudioHrtfCue> {
    let listener = listener?;
    let profile = profile.filter(|profile| profile.enabled)?;
    let blend = select_hrtf_direction_blend(profile, &listener, source_position)?;
    let primary = &profile.directions[blend.direction_index];
    let (left_taps, right_taps) = match blend.second_direction_index {
        Some(second_direction_index) => {
            let secondary = &profile.directions[second_direction_index];
            (
                blend_hrtf_direction_taps(
                    &primary.left_taps,
                    &secondary.left_taps,
                    blend.direction_weight,
                    blend.second_direction_weight,
                ),
                blend_hrtf_direction_taps(
                    &primary.right_taps,
                    &secondary.right_taps,
                    blend.direction_weight,
                    blend.second_direction_weight,
                ),
            )
        }
        None => (primary.left_taps.clone(), primary.right_taps.clone()),
    };
    Some(AudioHrtfCue {
        direction_index: blend.direction_index,
        direction_weight: blend.direction_weight,
        second_direction_index: blend.second_direction_index,
        second_direction_weight: blend.second_direction_weight,
        left_taps,
        right_taps,
    })
}

/// Crossfades selected profile taps toward the identity (mono) response by the
/// effective spatial weight `0..=1`.
///
/// `weight == 1.0` returns the authored taps bit-exactly; `weight == 0.0`
/// returns `[1.0]` / `[1.0]`; partial weights scale every tap by `weight` and
/// add `1.0 - weight` to the first tap of each ear. Nonfinite weights are
/// treated as `1.0` (the full 3D cue).
/// # Errors
/// Rejects an unvalidated cue whose taps exceed the shared HRTF bounds.
pub fn blend_hrtf_taps(
    cue: &AudioHrtfCue,
    weight: f32,
) -> Result<HrtfTaps, voxy_audio::AudioError> {
    blend_hrtf_raw_taps(&cue.left_taps, &cue.right_taps, weight)
}

/// Raw-tap form of [`blend_hrtf_taps`]: crossfades per-ear taps toward the
/// identity response by `weight` (`0..=1`; nonfinite means `1.0`).
/// # Errors
/// Rejects taps outside the shared `voxy_audio::HrtfTaps` bounds.
pub fn blend_hrtf_raw_taps(
    left_taps: &[f32],
    right_taps: &[f32],
    weight: f32,
) -> Result<HrtfTaps, voxy_audio::AudioError> {
    let weight = if weight.is_finite() {
        weight.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let blend = |taps: &[f32]| -> Vec<f32> {
        let mut blended: Vec<f32> = taps.iter().map(|tap| tap * weight).collect();
        if let Some(first) = blended.first_mut() {
            *first += 1.0 - weight;
        }
        blended
    };
    HrtfTaps::new(blend(left_taps), blend(right_taps))
}

/// Validates every `game.audio-hrtf-profile.v1` descriptor in the scene and
/// requires a same-owner [`AudioListener`] (even for disabled/inactive ones).
/// # Errors
/// Reports invalid bounds/taps and orphan profiles.
pub(crate) fn validate_hrtf_descriptors(scene: &SceneGraph) -> Result<(), GameplayError> {
    for (owner, descriptor) in scene.components::<AudioHrtfProfileElement>() {
        if !descriptor.valid() {
            return Err(
                format!("invalid game.audio-hrtf-profile.v1 descriptor on {owner:?}").into(),
            );
        }
        if scene.component::<AudioListener>(owner)?.is_none() {
            return Err(format!(
                "game.audio-hrtf-profile.v1 requires a same-owner game.audio-listener.v1 ({owner:?})"
            )
            .into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AudioSource, AudioVelocityUpdateMode, extract_scene_audio};
    use glam::Vec3;
    use voxy_scene::{SceneGraph, Transform};

    fn direction(
        azimuth_deg: f32,
        elevation_deg: f32,
        left_taps: &[f32],
        right_taps: &[f32],
    ) -> HrtfDirection {
        HrtfDirection {
            azimuth_deg,
            elevation_deg,
            left_taps: left_taps.to_vec(),
            right_taps: right_taps.to_vec(),
        }
    }
    fn profile(directions: Vec<HrtfDirection>) -> AudioHrtfProfileElement {
        AudioHrtfProfileElement {
            directions,
            enabled: true,
            interpolate: false,
        }
    }
    fn interpolated_profile(directions: Vec<HrtfDirection>) -> AudioHrtfProfileElement {
        AudioHrtfProfileElement {
            directions,
            enabled: true,
            interpolate: true,
        }
    }
    fn listener_at(
        position: [f32; 3],
        right: [f32; 3],
        forward: [f32; 3],
        up: [f32; 3],
    ) -> AudioListenerSnapshot {
        AudioListenerSnapshot {
            position,
            right,
            forward,
            up,
            temperature_c: 20.0,
            humidity_percent: 50.0,
            pressure_kpa: 101.325,
            volume: 1.0,
            pause: false,
            velocity_update_mode: AudioVelocityUpdateMode::Auto,
        }
    }
    fn identity_listener() -> AudioListenerSnapshot {
        listener_at([0.0; 3], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0])
    }
    fn spatial_source() -> AudioSource {
        AudioSource {
            asset: "sound".into(),
            spatial: true,
            near: 1.0,
            far: 10.0,
            ..Default::default()
        }
    }

    #[test]
    fn hrtf_profile_serde_defaults_bounds_and_unknown_fields() {
        let minimal = r#"{"directions":[{"azimuth_deg":0.0,"elevation_deg":0.0,"left_taps":[1.0],"right_taps":[1.0]}]}"#;
        let parsed: AudioHrtfProfileElement = serde_json::from_str(minimal).unwrap();
        assert!(parsed.enabled);
        assert!(!parsed.interpolate);
        assert!(parsed.valid());
        let explicit: AudioHrtfProfileElement = serde_json::from_str(
            r#"{"directions":[{"azimuth_deg":0.0,"elevation_deg":0.0,"left_taps":[1.0],"right_taps":[1.0]}],"enabled":false}"#,
        )
        .unwrap();
        assert!(!explicit.enabled);
        assert!(!explicit.interpolate);
        assert!(explicit.valid());

        // Serialization round trip keeps the enabled default and taps; the
        // default `interpolate: false` is omitted from the JSON.
        let json = serde_json::to_string(&parsed).unwrap();
        assert_eq!(
            serde_json::from_str::<AudioHrtfProfileElement>(&json).unwrap(),
            parsed
        );
        assert!(json.contains("\"enabled\":true"));
        assert!(!json.contains("\"interpolate\""));

        // `interpolate: true` round-trips and is serialized explicitly; it
        // does not relax direction bounds or unknown-field rejection.
        let interpolated: AudioHrtfProfileElement = serde_json::from_str(
            r#"{"directions":[{"azimuth_deg":0.0,"elevation_deg":0.0,"left_taps":[1.0],"right_taps":[1.0]}],"interpolate":true}"#,
        )
        .unwrap();
        assert!(interpolated.enabled);
        assert!(interpolated.interpolate);
        assert!(interpolated.valid());
        let mut invalid_interpolated = interpolated.clone();
        invalid_interpolated.directions[0].left_taps = vec![9.0];
        assert!(!invalid_interpolated.valid());
        let interpolated_json = serde_json::to_string(&interpolated).unwrap();
        assert!(interpolated_json.contains("\"interpolate\":true"));
        assert_eq!(
            serde_json::from_str::<AudioHrtfProfileElement>(&interpolated_json).unwrap(),
            interpolated
        );
        assert!(
            serde_json::from_str::<AudioHrtfProfileElement>(
                r#"{"directions":[],"interpolate":true}"#
            )
            .is_ok()
        );
        assert!(
            serde_json::from_str::<AudioHrtfProfileElement>(
                r#"{"directions":[],"interpolate":true,"bogus":1}"#
            )
            .is_err()
        );
        assert!(
            serde_json::from_str::<AudioHrtfProfileElement>(r#"{"directions":[],"interpolate":1}"#)
                .is_err()
        );

        // Structurally valid JSON whose descriptor is outside the authored
        // bounds still deserializes; `valid()` / extraction reject it.
        let oversized = profile(vec![direction(0.0, 0.0, &[1.0], &[1.0]); 65]);
        assert!(!oversized.valid());
        assert!(!profile(Vec::new()).valid());
        assert!(!profile(vec![direction(180.01, 0.0, &[1.0], &[1.0])]).valid());
        assert!(!profile(vec![direction(-180.01, 0.0, &[1.0], &[1.0])]).valid());
        assert!(!profile(vec![direction(0.0, 90.01, &[1.0], &[1.0])]).valid());
        assert!(!profile(vec![direction(0.0, -90.01, &[1.0], &[1.0])]).valid());
        assert!(!profile(vec![direction(0.0, 0.0, &[], &[1.0])]).valid());
        assert!(!profile(vec![direction(0.0, 0.0, &[1.0], &[])]).valid());
        assert!(!profile(vec![direction(0.0, 0.0, &[0.0; 33], &[1.0])]).valid());
        assert!(!profile(vec![direction(0.0, 0.0, &[8.0001], &[1.0])]).valid());
        assert!(!profile(vec![direction(0.0, 0.0, &[f32::NAN], &[1.0])]).valid());
        assert!(!profile(vec![direction(0.0, 0.0, &[f32::INFINITY], &[1.0])]).valid());
        assert!(profile(vec![direction(180.0, 90.0, &[8.0; 32], &[-8.0; 32])]).valid());
        assert!(profile(vec![direction(-180.0, -90.0, &[0.0; 32], &[0.0; 32])]).valid());

        assert!(
            serde_json::from_str::<AudioHrtfProfileElement>(r#"{"directions":[],"bogus":1}"#)
                .is_err()
        );
        assert!(serde_json::from_str::<AudioHrtfProfileElement>(r#"{"directions":[]}"#).is_ok());
        assert!(serde_json::from_str::<AudioHrtfProfileElement>(r#"{"enabled":true}"#).is_err());
        assert!(serde_json::from_str::<HrtfDirection>(
            r#"{"azimuth_deg":0,"elevation_deg":0,"left_taps":[1.0],"right_taps":[1.0],"bogus":1}"#
        )
        .is_err());
        assert!(
            serde_json::from_str::<HrtfDirection>(
                r#"{"azimuth_deg":0,"elevation_deg":0,"left_taps":[1.0]}"#
            )
            .is_err()
        );
    }

    #[test]
    fn hrtf_profile_requires_same_owner_listener_and_validates_inactive_descriptors() {
        // A profile owned by a node with no AudioListener is rejected.
        let mut orphan_scene = SceneGraph::new(2);
        let orphan = orphan_scene.spawn(None, Transform::default()).unwrap();
        orphan_scene
            .insert_component(orphan, profile(vec![direction(0.0, 0.0, &[1.0], &[1.0])]))
            .unwrap();
        let error = extract_scene_audio(&orphan_scene, 1)
            .unwrap_err()
            .to_string();
        assert!(error.contains("game.audio-hrtf-profile.v1"), "{error}");
        assert!(error.contains("same-owner"), "{error}");

        // Invalid bounds are rejected even when the profile is disabled and its
        // owner is inactive; a same-owner listener is present.
        let mut invalid_scene = SceneGraph::new(2);
        let owner = invalid_scene.spawn(None, Transform::default()).unwrap();
        invalid_scene
            .insert_component(owner, AudioListener::default())
            .unwrap();
        let mut invalid = profile(vec![direction(0.0, 0.0, &[9.0], &[1.0])]);
        invalid.enabled = false;
        invalid_scene.insert_component(owner, invalid).unwrap();
        invalid_scene.set_active(owner, false).unwrap();
        let error = extract_scene_audio(&invalid_scene, 1)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("invalid game.audio-hrtf-profile.v1"),
            "{error}"
        );

        // A valid disabled profile is accepted and ignored: no snapshot
        // profile and no per-source cue.
        let mut disabled_scene = SceneGraph::new(2);
        let listener = disabled_scene.spawn(None, Transform::default()).unwrap();
        disabled_scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        let mut disabled = profile(vec![direction(0.0, 0.0, &[1.0], &[1.0])]);
        disabled.enabled = false;
        disabled_scene.insert_component(listener, disabled).unwrap();
        let source = disabled_scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 3.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        disabled_scene
            .insert_component(source, spatial_source())
            .unwrap();
        let snapshot = extract_scene_audio(&disabled_scene, 1).unwrap();
        assert_eq!(snapshot.hrtf_profile, None);
        assert_eq!(snapshot.sources[0].hrtf, None);
    }

    #[test]
    fn hrtf_extraction_selects_nearest_direction_and_carries_profile() {
        let profile_descriptor = profile(vec![
            direction(0.0, 0.0, &[1.0], &[1.0]),
            direction(90.0, 0.0, &[0.25, 0.0], &[1.0]),
            direction(180.0, 0.0, &[0.125], &[0.5]),
            direction(-90.0, 0.0, &[0.5], &[0.125]),
        ]);
        let mut scene = SceneGraph::new(6);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        scene
            .insert_component(listener, profile_descriptor.clone())
            .unwrap();
        let directions = [
            (Vec3::X * 5.0, 1_usize),
            (Vec3::NEG_Z * 5.0, 0),
            (Vec3::Z * 5.0, 2),
            (Vec3::NEG_X * 5.0, 3),
        ];
        let mut owners = Vec::new();
        for (position, _) in directions {
            let source = scene
                .spawn(
                    None,
                    Transform {
                        translation: position,
                        ..Transform::default()
                    },
                )
                .unwrap();
            scene.insert_component(source, spatial_source()).unwrap();
            owners.push(source);
        }
        let snapshot = extract_scene_audio(&scene, 4).unwrap();
        assert_eq!(snapshot.hrtf_profile, Some(profile_descriptor.clone()));
        for ((_, expected), owner) in directions.iter().zip(&owners) {
            let source = snapshot
                .sources
                .iter()
                .find(|source| source.owner == *owner)
                .unwrap();
            let cue = source.hrtf.as_ref().unwrap();
            assert_eq!(cue.direction_index, *expected);
            let expected_direction = &profile_descriptor.directions[*expected];
            assert_eq!(cue.left_taps, expected_direction.left_taps);
            assert_eq!(cue.right_taps, expected_direction.right_taps);
        }

        // A non-spatial source carries no applied HRTF cue (weight zero); the
        // listener profile is still reported in the snapshot.
        let mut flat_scene = SceneGraph::new(2);
        let listener = flat_scene.spawn(None, Transform::default()).unwrap();
        flat_scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        flat_scene
            .insert_component(listener, profile(vec![direction(0.0, 0.0, &[1.0], &[1.0])]))
            .unwrap();
        let source = flat_scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::X * 3.0,
                    ..Transform::default()
                },
            )
            .unwrap();
        let mut flat = spatial_source();
        flat.spatial = false;
        flat_scene.insert_component(source, flat).unwrap();
        let snapshot = extract_scene_audio(&flat_scene, 1).unwrap();
        assert!(snapshot.hrtf_profile.is_some());
        assert_eq!(snapshot.sources[0].hrtf, None);
    }

    #[test]
    fn hrtf_direction_degrees_handle_azimuth_wrap_elevation_and_degenerate_geometry() {
        let listener = identity_listener();
        let angle = |position: [f32; 3]| {
            source_hrtf_direction_degrees(
                listener.position,
                listener.right,
                listener.forward,
                listener.up,
                position,
            )
        };
        let (azimuth, elevation) = angle([0.0, 0.0, -5.0]).unwrap();
        assert!(azimuth.abs() < 1.0e-4 && elevation.abs() < 1.0e-4);
        let (azimuth, elevation) = angle([5.0, 0.0, 0.0]).unwrap();
        assert!((azimuth - 90.0).abs() < 1.0e-4 && elevation.abs() < 1.0e-4);
        let (azimuth, _) = angle([-5.0, 0.0, 0.0]).unwrap();
        assert!((azimuth + 90.0).abs() < 1.0e-4);
        let (azimuth, _) = angle([0.0, 0.0, 5.0]).unwrap();
        assert!(azimuth.abs() > 179.99);
        let (_, elevation) = angle([0.0, 5.0, 0.0]).unwrap();
        assert!((elevation - 90.0).abs() < 1.0e-4);
        let (_, elevation) = angle([0.0, -5.0, 0.0]).unwrap();
        assert!((elevation + 90.0).abs() < 1.0e-4);
        let (azimuth, elevation) = angle([-1.0, 0.0, 5.0]).unwrap();
        assert!((azimuth + 168.690_1).abs() < 1.0e-3, "{azimuth}");
        assert!(elevation.abs() < 1.0e-4);

        // Rotated listener: forward = +X, right = +Z, up = +Y.
        let rotated = listener_at(
            [2.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
        );
        let (azimuth, _) = source_hrtf_direction_degrees(
            rotated.position,
            rotated.right,
            rotated.forward,
            rotated.up,
            [7.0, 0.0, 0.0],
        )
        .unwrap();
        assert!(azimuth.abs() < 1.0e-4);
        let (azimuth, _) = source_hrtf_direction_degrees(
            rotated.position,
            rotated.right,
            rotated.forward,
            rotated.up,
            [2.0, 0.0, 5.0],
        )
        .unwrap();
        assert!((azimuth - 90.0).abs() < 1.0e-4);

        assert_eq!(angle([0.0, 0.0, 0.0]), None);
        assert_eq!(angle([f32::NAN, 0.0, 0.0]), None);
        assert_eq!(
            source_hrtf_direction_degrees(
                [0.0; 3],
                [0.0; 3],
                [0.0, 0.0, -1.0],
                [0.0, 1.0, 0.0],
                [1.0, 0.0, 0.0]
            ),
            None
        );
        assert_eq!(
            source_hrtf_direction_degrees(
                [0.0; 3],
                [1.0, 0.0, 0.0],
                [0.0; 3],
                [0.0, 1.0, 0.0],
                [1.0, 0.0, 0.0]
            ),
            None
        );
    }

    #[test]
    fn hrtf_nearest_direction_uses_great_circle_distance_and_lowest_index_ties() {
        // Azimuth wrap: +/-180 are the same direction, 2 degrees apart across
        // the seam; a target near the seam is equidistant from both.
        assert!((hrtf_angular_distance_degrees((179.0, 0.0), (-179.0, 0.0)) - 2.0).abs() < 1.0e-9);
        assert!(hrtf_angular_distance_degrees((0.0, 89.9), (180.0, 89.9)) < 0.3);
        assert!((hrtf_angular_distance_degrees((0.0, 0.0), (90.0, 0.0)) - 90.0).abs() < 1.0e-9);
        assert!((hrtf_angular_distance_degrees((0.0, 0.0), (0.0, 90.0)) - 90.0).abs() < 1.0e-9);
        assert!((hrtf_angular_distance_degrees((90.0, 0.0), (0.0, 90.0)) - 90.0).abs() < 1.0e-9);

        let listener = identity_listener();
        // Wrap tie: index 0 (-180) and index 1 (+180) are equally near a target
        // slightly behind the listener; the lower index wins.
        let wrap = profile(vec![
            direction(-180.0, 0.0, &[1.0], &[1.0]),
            direction(180.0, 0.0, &[2.0], &[2.0]),
        ]);
        let target = [0.03, 0.0, 5.0];
        let selected = select_hrtf_direction(&wrap, &listener, target).unwrap();
        assert_eq!(selected, 0);

        // Elevation: a 45-degree-up source prefers a (0, 60) direction over
        // (0, 0), even though both share azimuth 0.
        let elevated = profile(vec![
            direction(0.0, 0.0, &[1.0], &[1.0]),
            direction(0.0, 60.0, &[2.0], &[2.0]),
        ]);
        let up_target = [0.0, 5.0, -5.0];
        assert_eq!(
            select_hrtf_direction(&elevated, &listener, up_target),
            Some(1)
        );

        // Equal angular distance (20 degrees to both (0,20) and (0,-20), the
        // exact front target) picks the lowest authored index.
        let tie = profile(vec![
            direction(0.0, 20.0, &[1.0], &[1.0]),
            direction(0.0, -20.0, &[2.0], &[2.0]),
        ]);
        assert_eq!(
            select_hrtf_direction(&tie, &listener, [0.0, 0.0, -5.0]),
            Some(0)
        );

        // Nearest across azimuth and elevation is a spherical angle, not a
        // per-axis difference: (0, 60) is ~30 degrees away from a (45, 45)
        // target while (90, 0) is ~69 degrees away.
        let spherical = profile(vec![
            direction(90.0, 0.0, &[1.0], &[1.0]),
            direction(0.0, 60.0, &[2.0], &[2.0]),
        ]);
        let target = [0.0, 5.0 * 0.5_f32.sqrt(), -5.0 * 0.5_f32.sqrt()];
        assert_eq!(
            select_hrtf_direction(&spherical, &listener, target),
            Some(1)
        );

        // Coincident target, invalid profile and disabled profiles select none.
        assert_eq!(select_hrtf_direction(&wrap, &listener, [0.0; 3]), None);
        let mut disabled = profile(vec![direction(0.0, 0.0, &[1.0], &[1.0])]);
        disabled.enabled = false;
        assert!(source_hrtf_cue(Some(listener), Some(&disabled), [0.0, 0.0, -5.0]).is_none());
        assert!(source_hrtf_cue(None, Some(&wrap), [0.0, 0.0, -5.0]).is_none());
        let cue = source_hrtf_cue(Some(listener), Some(&wrap), [0.0, 0.0, -5.0]).unwrap();
        assert_eq!(cue.direction_index, 0);
        assert_eq!(cue.left_taps, vec![1.0]);
        assert_eq!(cue.right_taps, vec![1.0]);
    }

    #[test]
    fn hrtf_blend_crossfades_towards_identity_and_ends_exact() {
        let cue = AudioHrtfCue {
            direction_index: 3,
            direction_weight: 1.0,
            second_direction_index: None,
            second_direction_weight: 0.0,
            left_taps: vec![0.5, 0.25],
            right_taps: vec![0.25],
        };
        let full = blend_hrtf_taps(&cue, 1.0).unwrap();
        assert_eq!(full.left(), &[0.5, 0.25]);
        assert_eq!(full.right(), &[0.25]);
        assert_eq!(blend_hrtf_taps(&cue, 2.0).unwrap(), full);
        assert_eq!(blend_hrtf_taps(&cue, f32::NAN).unwrap(), full);
        let none = blend_hrtf_taps(&cue, 0.0).unwrap();
        assert_eq!(none.left(), &[1.0, 0.0]);
        assert_eq!(none.right(), &[1.0]);
        let half = blend_hrtf_taps(&cue, 0.5).unwrap();
        assert_eq!(half.left(), &[0.75, 0.125]);
        assert_eq!(half.right(), &[0.625]);
        let raw = blend_hrtf_raw_taps(&cue.left_taps, &cue.right_taps, 0.25).unwrap();
        assert_eq!(raw.left(), &[0.875, 0.0625]);
        assert_eq!(raw.right(), &[0.8125]);
        let invalid = AudioHrtfCue {
            direction_index: 0,
            direction_weight: 1.0,
            second_direction_index: None,
            second_direction_weight: 0.0,
            left_taps: vec![9.0],
            right_taps: vec![1.0],
        };
        assert!(blend_hrtf_taps(&invalid, 1.0).is_err());
    }

    fn at_azimuth(azimuth_deg: f32) -> [f32; 3] {
        let azimuth = azimuth_deg.to_radians();
        [5.0 * azimuth.sin(), 0.0, -5.0 * azimuth.cos()]
    }

    fn assert_taps_close(actual: &[f32], expected: &[f32], tolerance: f32) {
        assert_eq!(actual.len(), expected.len(), "{actual:?} vs {expected:?}");
        for (actual, expected) in actual.iter().zip(expected) {
            assert!(
                (actual - expected).abs() <= tolerance,
                "{actual} vs {expected} ({actual:?} vs {expected:?})"
            );
        }
    }

    #[test]
    fn hrtf_interpolation_weights_follow_angular_proximity_at_0_25_50_75_percent() {
        let listener = identity_listener();
        let profile = interpolated_profile(vec![
            direction(0.0, 0.0, &[1.0], &[0.5]),
            direction(90.0, 0.0, &[3.0, 1.0], &[1.0]),
        ]);

        // 0%: an exact hit uses the authored direction alone.
        let hit = select_hrtf_direction_blend(&profile, &listener, [0.0, 0.0, -5.0]).unwrap();
        assert_eq!(hit.direction_index, 0);
        assert_eq!(hit.direction_weight, 1.0);
        assert_eq!(hit.second_direction_index, None);
        assert_eq!(hit.second_direction_weight, 0.0);
        let hit_cue = source_hrtf_cue(Some(listener), Some(&profile), [0.0, 0.0, -5.0]).unwrap();
        assert_eq!(hit_cue.left_taps, vec![1.0]);
        assert_eq!(hit_cue.right_taps, vec![0.5]);
        assert_eq!(hit_cue.direction_weights(), [1.0, 0.0]);

        // 25% along the arc from 0 to +90: linear angular proximity gives
        // the nearer direction 75% and the farther 25%.
        let quarter = select_hrtf_direction_blend(&profile, &listener, at_azimuth(22.5)).unwrap();
        assert_eq!(quarter.direction_index, 0);
        assert_eq!(quarter.second_direction_index, Some(1));
        assert!(
            (quarter.direction_weight - 0.75).abs() < 1.0e-4,
            "{quarter:?}"
        );
        assert!((quarter.second_direction_weight - 0.25).abs() < 1.0e-4);
        let quarter_cue =
            source_hrtf_cue(Some(listener), Some(&profile), at_azimuth(22.5)).unwrap();
        assert_eq!(quarter_cue.direction_index, 0);
        assert_eq!(quarter_cue.second_direction_index, Some(1));
        assert_taps_close(&quarter_cue.left_taps, &[1.5, 0.25], 1.0e-3);
        assert_taps_close(&quarter_cue.right_taps, &[0.625], 1.0e-3);

        // 50%: equal distances weight 0.5/0.5 and ties break by lowest index.
        let middle = select_hrtf_direction_blend(&profile, &listener, at_azimuth(45.0)).unwrap();
        assert_eq!(middle.direction_index, 0);
        assert_eq!(middle.second_direction_index, Some(1));
        assert_eq!(middle.direction_weight, 0.5);
        assert_eq!(middle.second_direction_weight, 0.5);
        let middle_cue = source_hrtf_cue(Some(listener), Some(&profile), at_azimuth(45.0)).unwrap();
        assert_eq!(middle_cue.left_taps, vec![2.0, 0.5]);
        assert_eq!(middle_cue.right_taps, vec![0.75]);

        // 75% along the arc: the primary becomes +90 with weight 0.75 and the
        // old primary is the second direction with weight 0.25.
        let three_quarters =
            select_hrtf_direction_blend(&profile, &listener, at_azimuth(67.5)).unwrap();
        assert_eq!(three_quarters.direction_index, 1);
        assert_eq!(three_quarters.second_direction_index, Some(0));
        assert!((three_quarters.direction_weight - 0.75).abs() < 1.0e-4);
        assert!((three_quarters.second_direction_weight - 0.25).abs() < 1.0e-4);
        let three_quarters_cue =
            source_hrtf_cue(Some(listener), Some(&profile), at_azimuth(67.5)).unwrap();
        assert_taps_close(&three_quarters_cue.left_taps, &[2.5, 0.75], 1.0e-3);
        assert_taps_close(&three_quarters_cue.right_taps, &[0.875], 1.0e-3);

        // 100%: an exact hit on the second direction uses it alone.
        let other_hit = select_hrtf_direction_blend(&profile, &listener, [5.0, 0.0, 0.0]).unwrap();
        assert_eq!(other_hit.direction_index, 1);
        assert_eq!(other_hit.direction_weight, 1.0);
        assert_eq!(other_hit.second_direction_index, None);
        let other_hit_cue =
            source_hrtf_cue(Some(listener), Some(&profile), [5.0, 0.0, 0.0]).unwrap();
        assert_eq!(other_hit_cue.left_taps, vec![3.0, 1.0]);
        assert_eq!(other_hit_cue.right_taps, vec![1.0]);
    }

    #[test]
    fn hrtf_interpolation_exact_hits_single_direction_ties_wrap_and_duplicate_directions() {
        let listener = identity_listener();

        // Single direction: always full weight, even when far from the target.
        let single = interpolated_profile(vec![direction(45.0, 0.0, &[0.5], &[0.25])]);
        let cue = source_hrtf_cue(Some(listener), Some(&single), at_azimuth(-90.0)).unwrap();
        assert_eq!(cue.direction_index, 0);
        assert_eq!(cue.direction_weight, 1.0);
        assert_eq!(cue.second_direction_index, None);
        assert_eq!(cue.left_taps, vec![0.5]);
        assert_eq!(cue.right_taps, vec![0.25]);

        // Equal angular distance: 0.5/0.5 and the lowest index is primary.
        let tie = interpolated_profile(vec![
            direction(0.0, 20.0, &[1.0], &[1.0]),
            direction(0.0, -20.0, &[3.0], &[5.0]),
        ]);
        let tied = select_hrtf_direction_blend(&tie, &listener, [0.0, 0.0, -5.0]).unwrap();
        assert_eq!(tied.direction_index, 0);
        assert_eq!(tied.second_direction_index, Some(1));
        assert_eq!(tied.direction_weight, 0.5);
        assert_eq!(tied.second_direction_weight, 0.5);
        let tie_cue = source_hrtf_cue(Some(listener), Some(&tie), [0.0, 0.0, -5.0]).unwrap();
        assert_eq!(tie_cue.left_taps, vec![2.0]);
        assert_eq!(tie_cue.right_taps, vec![3.0]);

        // More than two equal-distance candidates: the two lowest indices are
        // selected in index order.
        let three_way = interpolated_profile(vec![
            direction(-30.0, 0.0, &[1.0], &[1.0]),
            direction(30.0, 0.0, &[3.0], &[3.0]),
            direction(-30.0, 0.0, &[5.0], &[5.0]),
        ]);
        let three = select_hrtf_direction_blend(&three_way, &listener, at_azimuth(0.0)).unwrap();
        assert_eq!(three.direction_index, 0);
        assert_eq!(three.second_direction_index, Some(1));
        assert_eq!(three.direction_weight, 0.5);
        assert_eq!(three.second_direction_weight, 0.5);

        // Two zero-distance directions (duplicates at the exact hit): the
        // lowest index wins alone, not an average of identical angles.
        let duplicates = interpolated_profile(vec![
            direction(0.0, 0.0, &[1.0], &[1.0]),
            direction(0.0, 0.0, &[4.0], &[4.0]),
        ]);
        let duplicate_cue =
            source_hrtf_cue(Some(listener), Some(&duplicates), [0.0, 0.0, -5.0]).unwrap();
        assert_eq!(duplicate_cue.direction_index, 0);
        assert_eq!(duplicate_cue.direction_weight, 1.0);
        assert_eq!(duplicate_cue.second_direction_index, None);
        assert_eq!(duplicate_cue.left_taps, vec![1.0]);

        // Azimuth wrap: +170 and -170 straddle the seam. A target at +175 is
        // 5 degrees from +170 and 15 from -170, so weights are 0.75/0.25.
        let wrap = interpolated_profile(vec![
            direction(170.0, 0.0, &[1.0], &[1.0]),
            direction(-170.0, 0.0, &[3.0, 1.0], &[1.0]),
        ]);
        let wrapped = select_hrtf_direction_blend(&wrap, &listener, at_azimuth(175.0)).unwrap();
        assert_eq!(wrapped.direction_index, 0);
        assert_eq!(wrapped.second_direction_index, Some(1));
        assert!(
            (wrapped.direction_weight - 0.75).abs() < 1.0e-4,
            "{wrapped:?}"
        );
        assert!((wrapped.second_direction_weight - 0.25).abs() < 1.0e-4);
        assert_eq!(
            select_hrtf_direction(&wrap, &listener, at_azimuth(175.0)),
            Some(0)
        );
        let wrapped_cue = source_hrtf_cue(Some(listener), Some(&wrap), at_azimuth(175.0)).unwrap();
        assert_taps_close(&wrapped_cue.left_taps, &[1.5, 0.25], 1.0e-3);

        // Directly behind (180) is exactly 10 degrees from both seam sides:
        // equal weights and the lower index primary.
        let seam_tie = select_hrtf_direction_blend(&wrap, &listener, [0.0, 0.0, 5.0]).unwrap();
        assert_eq!(seam_tie.direction_index, 0);
        assert_eq!(seam_tie.second_direction_index, Some(1));
        assert!(
            (seam_tie.direction_weight - 0.5).abs() < 1.0e-5,
            "{seam_tie:?}"
        );
        assert!((seam_tie.second_direction_weight - 0.5).abs() < 1.0e-5);
    }

    #[test]
    fn hrtf_interpolation_extraction_carries_blend_but_false_is_exact_nearest() {
        let interpolated = interpolated_profile(vec![
            direction(-30.0, 0.0, &[1.0], &[0.5]),
            direction(30.0, 0.0, &[3.0, 1.0], &[1.0]),
        ]);
        let mut scene = SceneGraph::new(4);
        let listener = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(listener, AudioListener::default())
            .unwrap();
        scene
            .insert_component(listener, interpolated.clone())
            .unwrap();
        let position = at_azimuth(-15.0);
        let source_node = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(position[0], position[1], position[2]),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(source_node, spatial_source())
            .unwrap();
        let snapshot = extract_scene_audio(&scene, 2).unwrap();
        assert_eq!(snapshot.hrtf_profile, Some(interpolated.clone()));
        let source = snapshot
            .sources
            .iter()
            .find(|source| source.owner == source_node)
            .unwrap();
        let cue = source.hrtf.as_ref().unwrap();
        assert_eq!(cue.direction_index, 0);
        assert_eq!(cue.second_direction_index, Some(1));
        assert!((cue.direction_weight - 0.75).abs() < 1.0e-4);
        assert!((cue.second_direction_weight - 0.25).abs() < 1.0e-4);
        assert_taps_close(&cue.left_taps, &[1.5, 0.25], 1.0e-3);
        assert_taps_close(&cue.right_taps, &[0.625], 1.0e-3);

        // With interpolate false (the serde default), the same geometry yields
        // the authored nearest-direction taps bit-exactly.
        let mut legacy = interpolated;
        legacy.interpolate = false;
        let legacy_cue =
            source_hrtf_cue(Some(identity_listener()), Some(&legacy), position).unwrap();
        assert_eq!(legacy_cue.direction_index, 0);
        assert_eq!(legacy_cue.direction_weight, 1.0);
        assert_eq!(legacy_cue.second_direction_index, None);
        assert_eq!(legacy_cue.second_direction_weight, 0.0);
        assert_eq!(legacy_cue.left_taps, vec![1.0]);
        assert_eq!(legacy_cue.right_taps, vec![0.5]);
    }
}
