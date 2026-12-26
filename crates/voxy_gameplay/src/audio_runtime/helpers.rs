//! Audio spatial routing and snapshot validation helpers.

use super::*;
use voxy_audio::AudioFilterSettings;

/// Upper bound for the spatial low-pass cutoff as a fraction of the mixer rate.
/// Keeps the cutoff strictly below Nyquist even when a host uses a low rate; at
/// the 48 kHz default the acoustic helper's 20 kHz ceiling is already lower.
pub(super) const SPATIAL_LOWPASS_NYQUIST_RATIO: f32 = 0.45;

/// Acoustic speed of sound used by [`compute_doppler_pitch_shift`] (m/s).
pub(super) const DOPPLER_SPEED_OF_SOUND_M_S: f32 = 343.0;

/// Per-axis bound for derived velocities (m/s). Teleports and tiny elapsed
/// intervals saturate at this finite magnitude before the helper's radial
/// `+/- 0.9c` clamp, instead of overflowing to nonfinite values (which the
/// helper treats as "no shift").
pub(super) const DOPPLER_VELOCITY_LIMIT_M_S: f64 = 1_000_000.0;

pub(super) fn effective_pitch(base_pitch: f32, doppler_pitch: f32) -> f32 {
    (base_pitch * doppler_pitch).clamp(0.25, 4.0)
}

/// Applies the authored stereo balance to routed per-ear channel gains.
///
/// `0.0` is an exact identity. Positive `pan_stereo` attenuates the left ear
/// by `1 - pan` (so `+1.0` is full right); negative values attenuate the right
/// ear by `1 + pan` (`-1.0` is full left). Out-of-range values are clamped
/// defensively; extraction/sync preflight rejects them through
/// [`AudioSource::valid`]. Applied after spatial routing, so panning composes
/// with spatial gains, ITD, head shadow and elevation ILD.
pub(super) fn pan_channel_gains(gains: [f32; 2], pan_stereo: f32) -> [f32; 2] {
    if pan_stereo == 0.0 || !pan_stereo.is_finite() {
        return gains;
    }
    let pan = pan_stereo.clamp(-1.0, 1.0);
    let left = if pan > 0.0 { 1.0 - pan } else { 1.0 };
    let right = if pan < 0.0 { 1.0 + pan } else { 1.0 };
    [gains[0] * left, gains[1] * right]
}

/// Whether a Unity-style source spread angle in degrees is finite and within
/// the authored `0..=360` bounds.
pub(super) fn spread_valid(spread_degrees: f32) -> bool {
    spread_degrees.is_finite()
        && (AUDIO_SOURCE_SPREAD_MIN..=AUDIO_SOURCE_SPREAD_MAX).contains(&spread_degrees)
}

/// Widens equal-power stereo gains by a Unity-style source spread angle.
///
/// The authored `spread_degrees` (`0..=360`) is treated as a uniform arc of
/// virtual source azimuths around the actual source azimuth: offsets
/// `phi ∈ [-spread / 2, +spread / 2]`. For the equal-power pair
/// `L² = (1 - p) / 2 · A²` and `R² = (1 + p) / 2 · A²` (`p` the signed lateral
/// pan), averaging per-ear power over that arc gives
/// `p_eff = p · sinc(spread / 2)` with `sinc(x) = sin(x) / x` in radians. The
/// returned pair is the equal-power pair for `p_eff` at the same amplitude:
/// `L' = A·sqrt((1 - p_eff) / 2)`, `R' = A·sqrt((1 + p_eff) / 2)`.
///
/// Total power `L'² + R'² = A²` matches the input, and the left/right power
/// asymmetry shrinks monotonically from `p` at `0°` to `0` at `360°`, where
/// both ears receive the equal-level diffuse pair `A / sqrt(2)`. `0` returns
/// the input bit-exactly (the legacy point-source route); nonfinite or
/// nonpositive spreads are an identity, and a zero-power pair stays zero.
/// Out-of-range spreads are clamped defensively; extraction and synchronisation
/// reject them through [`AudioSource::valid`].
pub(super) fn spread_spatial_gains(gains: [f32; 2], spread_degrees: f32) -> [f32; 2] {
    if !spread_degrees.is_finite() || spread_degrees <= 0.0 {
        return gains;
    }
    let power = f64::from(gains[0]).powi(2) + f64::from(gains[1]).powi(2);
    if !power.is_finite() || power <= 0.0 {
        return gains;
    }
    let spread = spread_degrees.clamp(0.0, 360.0);
    let coherence = if spread >= 360.0 {
        0.0
    } else {
        let half_radians = f64::from(spread) * std::f64::consts::PI / 360.0;
        half_radians.sin() / half_radians
    };
    let lateral = (f64::from(gains[1]).powi(2) - f64::from(gains[0]).powi(2)) / power;
    let widened = lateral * coherence;
    let amplitude = power.sqrt();
    let left = ((1.0 - widened) * 0.5).max(0.0).sqrt() * amplitude;
    let right = ((1.0 + widened) * 0.5).max(0.0).sqrt() * amplitude;
    let finite = |value: f64| value.clamp(0.0, f64::from(f32::MAX)) as f32;
    [finite(left), finite(right)]
}

/// Scales the raw acoustic Doppler multiplier by the authored `doppler_level`
/// and the effective spatial weight: `1 + level * weight * (raw - 1)`.
///
/// `level * weight == 1` returns the raw factor bit-exactly (legacy default);
/// zero disables Doppler (`1.0`). Nonfinite/out-of-range factors are not
/// expected: preflight validates the descriptor, and the raw factor is bounded
/// to `0.25..=4.0` by [`compute_doppler_pitch_shift`].
pub(super) fn scale_doppler_pitch(raw: f32, doppler_level: f32, spatial_weight: f32) -> f32 {
    let scale = doppler_level * spatial_weight;
    if scale == 1.0 {
        raw
    } else {
        1.0 + scale * (raw - 1.0)
    }
}

/// Blends the optional 3D low-pass cutoff with the 2D bypass for a spatial
/// weight in `(0, 1)`.
///
/// Weight `1.0` returns `cutoff` unchanged (legacy full 3D); weight `0.0`
/// (never reached through the route, which bypasses first) maps to the
/// spatial ceiling. Intermediate weights interpolate logarithmically between
/// the Nyquist-safe ceiling (`no filtering`) and the 3D cutoff, so the blend
/// moves monotonically between the 2D bypass and the full 3D filtering.
pub(super) fn blend_lowpass_cutoff(cutoff: Option<f32>, weight: f32, ceiling: f32) -> Option<f32> {
    if weight >= 1.0 {
        return cutoff;
    }
    cutoff.map(|cutoff| {
        if weight <= 0.0 || cutoff >= ceiling {
            ceiling
        } else {
            (ceiling.ln() + (cutoff.ln() - ceiling.ln()) * weight).exp()
        }
    })
}

/// Normalized position of a source inside its authored `near..=far` window:
/// `0.0` at `near` (Unity `minDistance`) and `1.0` at `far` (Unity
/// `maxDistance`), clamped outside. Returns `0.0` for a non-spatial source
/// (`spatial_weight() == 0`), a missing listener or source position, non-finite
/// geometry, or a degenerate range (`far <= near`), so a custom cutoff curve
/// reads its first anchor in every non-distance case.
pub(super) fn custom_lowpass_curve_fraction(
    listener: Option<AudioListenerSnapshot>,
    position: Option<[f32; 3]>,
    descriptor: &AudioSource,
) -> f32 {
    if descriptor.spatial_weight() <= 0.0 {
        return 0.0;
    }
    let (Some(listener), Some(position)) = (listener, position) else {
        return 0.0;
    };
    let (near, far) = (descriptor.near, descriptor.far);
    if !near.is_finite() || !far.is_finite() || far <= near {
        return 0.0;
    }
    if !listener
        .position
        .iter()
        .chain(position.iter())
        .all(|value| value.is_finite())
    {
        return 0.0;
    }
    let delta = std::array::from_fn::<_, 3, _>(|axis| {
        f64::from(position[axis]) - f64::from(listener.position[axis])
    });
    let distance = delta.iter().map(|value| value * value).sum::<f64>().sqrt();
    if !distance.is_finite() {
        return 0.0;
    }
    let fraction =
        ((distance - f64::from(near)) / (f64::from(far) - f64::from(near))).clamp(0.0, 1.0);
    fraction as f32
}

/// Distance-resolved custom low-pass cutoff for one source, or `None` when the
/// chain has no low-pass, its `custom_cutoff_curve` is empty (exact legacy
/// path), the source bypasses authored filters, or the curve is degenerate.
/// The returned value is `clamp(cutoff_hz * curve(t), min..=max)` from
/// [`voxy_audio::LowPassFilterSettings::cutoff_hz_at`].
pub(super) fn custom_lowpass_cutoff_hz(
    filters: &AudioFilterSettings,
    listener: Option<AudioListenerSnapshot>,
    position: Option<[f32; 3]>,
    descriptor: &AudioSource,
) -> Option<f32> {
    if descriptor.bypass {
        return None;
    }
    let low_pass = filters.low_pass.as_ref()?;
    if low_pass.custom_cutoff_curve.is_empty() {
        return None;
    }
    let fraction = custom_lowpass_curve_fraction(listener, position, descriptor);
    Some(low_pass.cutoff_hz_at(fraction))
}

/// Blends one pinna cue with its 2D bypass for a spatial weight in `(0, 1)`:
/// the cutoff moves logarithmically from the cue cutoff toward
/// [`voxy_audio::PINNA_MAX_CUTOFF_HZ`], and the notch/elevation cues scale
/// linearly. Weight `1.0` returns the cue bit-exactly; weight `0.0` maps to
/// the bypass-derived maximum cutoff and zero notch/elevation terms (the route
/// bypasses pinna completely before that).
pub(super) fn blend_pinna_cue(cue: PinnaCue, weight: f32) -> PinnaCue {
    if weight >= 1.0 {
        return cue;
    }
    let ceiling = voxy_audio::PINNA_MAX_CUTOFF_HZ;
    let cutoff_hz = if weight <= 0.0 || cue.cutoff_hz >= ceiling {
        ceiling
    } else {
        (ceiling.ln() + (cue.cutoff_hz.ln() - ceiling.ln()) * weight).exp()
    };
    PinnaCue {
        cutoff_hz,
        notch_depth: cue.notch_depth * weight,
        elevation_itd_seconds: cue.elevation_itd_seconds * weight,
        elevation_ild_db: cue.elevation_ild_db * weight,
    }
}

/// Authored source gain actually sent to the mixer: the authored `gain`
/// multiplied by the mixer-group chain product (including the active snapshot
/// override), with muting driving the voice gain to zero while the authored
/// `gain` value is kept intact.
pub(super) fn source_voice_gain(descriptor: &AudioSource, mixer_gain: f32) -> f32 {
    if descriptor.mute {
        0.0
    } else {
        descriptor.gain * mixer_gain
    }
}

/// Derives velocity from two world positions over valid elapsed time. Missing or
/// nonfinite positions, and invalid elapsed time, yield zero; components are
/// clamped to [`DOPPLER_VELOCITY_LIMIT_M_S`] so teleports stay finite and
/// saturate at the Doppler bounds.
pub(super) fn derive_velocity(old: [f32; 3], new: [f32; 3], elapsed_seconds: f64) -> [f32; 3] {
    if !elapsed_seconds.is_finite()
        || elapsed_seconds <= 0.0
        || !old.iter().chain(new.iter()).all(|value| value.is_finite())
    {
        return [0.0; 3];
    }
    std::array::from_fn(|axis| {
        ((f64::from(new[axis]) - f64::from(old[axis])) / elapsed_seconds)
            .clamp(-DOPPLER_VELOCITY_LIMIT_M_S, DOPPLER_VELOCITY_LIMIT_M_S) as f32
    })
}

/// Computes stereo gains, the optional combined low-pass cutoff, the
/// directional cone gain, the signed Woodworth ITD seconds, and the
/// head-shadow strength for one source.
/// Spatial gains include the snapshot's
/// combined scene-static/voxel occlusion gain and are multiplied by the cone gain first; the
/// cutoff is the lower of the air-absorption cutoff (which bypasses inside
/// `near`), the occlusion muffle cutoff (which applies even inside `near` when
/// occluded and depends on occlusion alone, not on the cone) and, when
/// supplied, the distance-resolved `custom_lowpass_cutoff_hz` of a non-empty
/// authored low-pass cutoff curve (empty curve = `None`, the legacy path);
/// the Nyquist ceiling applies last and partial `spatial_blend` then blends
/// logarithmically toward that ceiling. Non-spatial
/// sources and spatial sources without a listener bypass the low-pass, keep
/// unity occlusion and cone gain, and derive zero ITD; missing positions keep
/// the historical zero-gain spatial fallback. Spatial sources with a listener
/// derive ITD from the listener right axis, source delta and listener
/// temperature (Woodworth, 0.0875 m head radius); center/front/back geometry is
/// exact zero. Head-shadow strength is `|azimuth|/(pi/2)` (0 at center/front/
/// back, 1 at ±90°); non-spatial/listenerless sources derive zero.
///
/// `spatial` stays the legacy master gate; `spatial_blend` supplies the
/// continuous weight (`None` = 1.0 for a spatial source, always 0.0 for a
/// non-spatial one). Weight 0.0 returns the exact legacy 2D route (plus pan);
/// weight 1.0 keeps every legacy 3D value bit-identical. Partial weights blend
/// the per-ear gains from `[1.0, 1.0]`, interpolate the low-pass cutoff
/// logarithmically between `rate * SPATIAL_LOWPASS_NYQUIST_RATIO` and the 3D
/// cutoff, scale ITD, head-shadow strength and pinna notch/elevation cues by
/// weight, and move the pinna cutoff logarithmically toward
/// [`voxy_audio::PINNA_MAX_CUTOFF_HZ`]. `pan_stereo` is then applied to the
/// routed gains, so it composes with all spatial cues. `spread` (degrees,
/// `0..=360`) power-averages the equal-power azimuthal gain pair over virtual
/// directions spanning the source azimuth `± spread / 2` before the cone,
/// occlusion, elevation ILD and `spatial_blend` stages; `0` is the exact
/// legacy route, while `360` yields an equal-level diffuse pair. ITD,
/// head-shadow strength and pinna cues stay those of the actual source
/// azimuth. `rolloff_factor` raises the mode's base distance attenuation to a
/// power-law exponent, with `rolloff_mode: Custom` sampling the authored
/// uniform linear `rolloff_custom_curve` anchors over normalized distance
/// (held endpoints, single-anchor constant) before the exponent;
/// `min_volume`/`max_volume` clamp that distance stage
/// before spread, cone, occlusion, elevation ILD and `spatial_blend` (cone and
/// occlusion may lower the final gain below `min_volume`; gain, mute, pan and
/// mixer routing are outside the clamp).
#[derive(Clone, Copy)]
pub(super) struct SpatialRouteInput<'a> {
    pub(super) listener: Option<AudioListenerSnapshot>,
    pub(super) position: Option<[f32; 3]>,
    pub(super) forward: Option<[f32; 3]>,
    pub(super) cone: Option<AudioCone>,
    /// Source descriptor supplying `spatial`, `spatial_blend`, `pan_stereo`,
    /// `spread`, `near`, `far`, `rolloff_mode`, `rolloff_custom_curve`,
    /// `rolloff_factor`, `min_volume` and `max_volume`.
    pub(super) descriptor: &'a AudioSource,
    pub(super) occlusion_gain: f32,
    pub(super) rate: u32,
    /// Distance-resolved authored low-pass cutoff from a non-empty
    /// `custom_cutoff_curve` (`None` = legacy empty curve or bypassed filters).
    /// Combined into the spatial cutoff by `min` before the Nyquist guard.
    pub(super) custom_lowpass_cutoff_hz: Option<f32>,
    /// A nearest-direction HRTF cue is available for this source. With an
    /// effective spatial weight above zero the FIR replaces the analytic
    /// azimuth gain pair, elevation ILD, ITD, head shadow and pinna cues;
    /// weight `0` still returns the exact legacy 2D route.
    pub(super) hrtf: bool,
}
pub(super) fn rolloff_spatial_gains(
    listener: &AudioListenerSnapshot,
    position: [f32; 3],
    descriptor: &AudioSource,
) -> Result<[f32; 2], GameplayError> {
    let delta = std::array::from_fn::<_, 3, _>(|axis| {
        f64::from(position[axis]) - f64::from(listener.position[axis])
    });
    let distance = delta.iter().map(|value| value * value).sum::<f64>().sqrt();
    let attenuation = descriptor.distance_attenuation(distance);
    Ok(voxy_audio::spatial_gains_with_attenuation(
        listener.position,
        listener.right,
        position,
        attenuation,
    )?)
}
#[expect(
    clippy::too_many_lines,
    reason = "one ordered spatial route: gains, cone/occlusion, low-pass, ITD, head shadow, pinna and 2D/3D blend"
)]
pub(super) fn spatial_route(
    input: SpatialRouteInput<'_>,
) -> Result<([f32; 2], Option<f32>, f32, f32, f32, Option<PinnaCue>), GameplayError> {
    let SpatialRouteInput {
        listener,
        position,
        forward,
        cone,
        descriptor,
        occlusion_gain,
        rate,
        custom_lowpass_cutoff_hz,
        hrtf,
    } = input;
    // Effective 3D weight: non-spatial is always the legacy 2D route; a
    // spatial source defaults to full 3D (legacy `None`) or the authored blend.
    let weight = if descriptor.spatial {
        descriptor.spatial_blend.map_or(1.0, |blend| {
            if blend.is_finite() {
                blend.clamp(0.0, 1.0)
            } else {
                1.0
            }
        })
    } else {
        0.0
    };
    if weight == 0.0 {
        return Ok((
            pan_channel_gains([1.0; 2], descriptor.pan_stereo),
            None,
            1.0,
            0.0,
            0.0,
            None,
        ));
    }
    let Some((listener, position)) = listener.zip(position) else {
        return Ok(([0.0; 2], None, 1.0, 0.0, 0.0, None));
    };
    let cone_gain = match (forward, cone) {
        (Some(forward), Some(cone)) => directional_cone_gain(
            position,
            forward,
            listener.position,
            cone.inner_cone_degrees,
            cone.outer_cone_degrees,
            cone.outer_gain,
        ),
        _ => 1.0,
    };
    let hrtf = hrtf && weight > 0.0;
    let mut gains = if hrtf {
        // HRTF replaces the analytic azimuthal equal-power pair (and its
        // elevation ILD/spread widening): only the uniform distance × cone ×
        // occlusion attenuation remains so the FIR owns interaural level and
        // spectral differences without a second pan stage. `spatial_blend`
        // still blends the uniform gain toward the 2D `[1, 1]` pair below.
        let delta = std::array::from_fn::<f64, 3, _>(|axis| {
            f64::from(position[axis]) - f64::from(listener.position[axis])
        });
        let distance = delta.iter().map(|value| value * value).sum::<f64>().sqrt();
        let uniform = descriptor.distance_attenuation(distance) as f32 * cone_gain * occlusion_gain;
        [uniform, uniform]
    } else {
        let gains = rolloff_spatial_gains(&listener, position, descriptor)?;
        // Spread is a power-domain stereo widening applied to the equal-power
        // azimuthal pair before any uniform (distance, cone, occlusion), spectral
        // or interaural cue; `spread == 0` returns `gains` bit-exactly.
        let gains = spread_spatial_gains(gains, descriptor.spread);
        [
            gains[0] * cone_gain * occlusion_gain,
            gains[1] * cone_gain * occlusion_gain,
        ]
    };
    let air_cutoff = air_absorption_lowpass_cutoff_hz_at(
        listener.position,
        position,
        descriptor.near,
        listener.temperature_c,
        listener.humidity_percent,
        listener.pressure_kpa,
    )?;
    let muffle_cutoff = occlusion_muffle_cutoff_hz(occlusion_gain)?;
    let cutoff = match (air_cutoff, muffle_cutoff) {
        (Some(air), Some(muffle)) => Some(air.min(muffle)),
        (Some(cutoff), None) | (None, Some(cutoff)) => Some(cutoff),
        (None, None) => None,
    };
    // Order: the authored curve cutoff (already clamped to the authored
    // cutoff bounds) is one more distance-dependent cutoff and combines with
    // the air-absorption and occlusion-muffle cutoffs by `min`; the Nyquist
    // guard applies last.
    let cutoff = match (cutoff, custom_lowpass_cutoff_hz) {
        (Some(cutoff), Some(curve)) => Some(cutoff.min(curve)),
        (Some(cutoff), None) | (None, Some(cutoff)) => Some(cutoff),
        (None, None) => None,
    }
    .map(|hz| hz.min(rate as f32 * SPATIAL_LOWPASS_NYQUIST_RATIO));
    let (itd, head_shadow, pinna) = if hrtf {
        // The FIR replaces the complete analytic cue chain; the runtime also
        // installs these bypass values on the voice so getters/checkpoints stay
        // clean and the analytic filters are not left holding stale state.
        (0.0, 0.0, None)
    } else {
        let itd = crate::source_itd_seconds(
            listener.position,
            listener.right,
            position,
            listener.temperature_c,
        );
        let head_shadow =
            crate::source_head_shadow_strength(listener.position, listener.right, position);
        let pinna = crate::source_pinna_cue(
            listener.position,
            listener.right,
            listener.forward,
            listener.up,
            position,
        );
        // Elevation ILD attenuates one ear (positive above → far ear, negative
        // below → near ear); center/front/back lateral zero leaves both unchanged.
        if let Some(cue) = pinna
            && cue.elevation_ild_db != 0.0
        {
            let azimuth =
                crate::source_azimuth_radians(listener.position, listener.right, position);
            if azimuth > 0.0 {
                if cue.elevation_ild_db > 0.0 {
                    gains[0] *= libm::powf(10.0, -cue.elevation_ild_db / 20.0);
                } else {
                    gains[1] *= libm::powf(10.0, cue.elevation_ild_db / 20.0);
                }
            } else if azimuth < 0.0 {
                if cue.elevation_ild_db > 0.0 {
                    gains[1] *= libm::powf(10.0, -cue.elevation_ild_db / 20.0);
                } else {
                    gains[0] *= libm::powf(10.0, cue.elevation_ild_db / 20.0);
                }
            }
        }
        // Elevation ITD is a bounded deterministic offset added to the horizontal
        // Woodworth delay; the mixer ring bound still applies.
        let elevation_itd = pinna.map_or(0.0, |cue| cue.elevation_itd_seconds);
        let itd = (itd + elevation_itd)
            .clamp(-MAX_INTERAURAL_DELAY_SECONDS, MAX_INTERAURAL_DELAY_SECONDS);
        (itd, head_shadow, pinna)
    };
    // `weight == 1.0` (legacy `spatial` and `spatial_blend: Some(1.0)`) keeps
    // every value bit-identical to the historical full-3D route. Partial
    // weights blend gains, low-pass, ITD, head shadow and pinna cues toward
    // their 2D bypass; `weight == 0.0` already returned the legacy 2D route.
    let (gains, cutoff, itd, head_shadow, pinna) = if weight == 1.0 {
        (gains, cutoff, itd, head_shadow, pinna)
    } else {
        let gains = [
            1.0 - weight + weight * gains[0],
            1.0 - weight + weight * gains[1],
        ];
        let ceiling = rate as f32 * SPATIAL_LOWPASS_NYQUIST_RATIO;
        (
            gains,
            blend_lowpass_cutoff(cutoff, weight, ceiling),
            itd * weight,
            head_shadow * weight,
            pinna.map(|cue| blend_pinna_cue(cue, weight)),
        )
    };
    Ok((
        pan_channel_gains(gains, descriptor.pan_stereo),
        cutoff,
        cone_gain,
        itd,
        head_shadow,
        pinna,
    ))
}
pub(super) fn validate_snapshot_reverb(
    reverb: Option<ReverbSettings>,
    rate: u32,
) -> Result<(), GameplayError> {
    if reverb.is_some_and(|settings| !settings.valid_for_rate(rate)) {
        return Err("invalid audio reverb settings".into());
    }
    Ok(())
}

/// One snapshot source after preflight/resolution, waiting for admission and
/// apply. Carries the resolved playback decision so the apply loop can insert
/// stopped `play_on_awake: false` sources without treating them as deferred.
/// Moved out of `audio_runtime.rs` to keep the runtime production-line budget.
pub(super) struct PreparedSource<'a> {
    pub(super) source: &'a AudioSourceSnapshot,
    pub(super) gains: [f32; 2],
    pub(super) lowpass: Option<f32>,
    /// Distance-resolved custom low-pass cutoff from a non-empty
    /// `custom_cutoff_curve` (`None` = legacy empty curve / bypassed filters).
    pub(super) custom_lowpass_cutoff_hz: Option<f32>,
    pub(super) cone_gain: f32,
    pub(super) itd: f32,
    pub(super) head_shadow: f32,
    pub(super) pinna: Option<PinnaCue>,
    pub(super) hrtf: Option<PreparedHrtf>,
    pub(super) clip: Option<Clip>,
    pub(super) published_revision: u64,
    pub(super) source_velocity: [f32; 3],
    pub(super) doppler_pitch: f32,
    pub(super) variant_state: Option<VariantState>,
    /// Current microphone stream revision for this source (`0` for
    /// non-microphone sources); compared with `SourceVoice::microphone_revision`
    /// to treat new PCM as a new publication.
    pub(super) microphone_revision: u64,
    /// Mixer-group chain product for this sync: authored group gains with the
    /// selected snapshot and runtime group trims applied.
    pub(super) mixer_gain: f32,
    /// This source needs a new voice (new source, replacement, wake from
    /// stopped/completed, or a deferred retry) and enters priority admission.
    pub(super) needs_new: bool,
    /// Playback intent after this synchronization.
    pub(super) next_state: PlaybackState,
    /// Whether playback has ever started after this synchronization.
    pub(super) next_started: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spread_zero_is_bit_exact_and_validation_bounds_are_closed() {
        for gains in [
            [0.0_f32, 1.0],
            [1.0, 0.0],
            [0.382_683_43, 0.923_879_5],
            [0.0, 0.0],
            [0.5, 0.5],
        ] {
            assert_eq!(
                spread_spatial_gains(gains, 0.0).map(f32::to_bits),
                gains.map(f32::to_bits)
            );
            for inert in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -5.0] {
                assert_eq!(
                    spread_spatial_gains(gains, inert).map(f32::to_bits),
                    gains.map(f32::to_bits)
                );
            }
        }
        assert_eq!(spread_spatial_gains([0.0, 0.0], 180.0), [0.0, 0.0]);
        for spread in [0.0, 90.0, 180.0, 360.0] {
            assert!(spread_valid(spread), "spread {spread}");
        }
        for spread in [-0.001, 360.001, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(!spread_valid(spread), "spread {spread}");
        }
    }

    #[test]
    fn spread_widens_equal_power_to_the_diffuse_pair() {
        let base = [0.0_f32, 1.0];
        let mut previous_width = 1.0_f32;
        let mut previous_asymmetry = 1.0_f32;
        for spread in [0.0, 45.0, 90.0, 180.0, 270.0, 360.0] {
            let [left, right] = spread_spatial_gains(base, spread);
            assert!(left.is_finite() && right.is_finite());
            assert!(left >= 0.0 && right >= 0.0);
            let power = left * left + right * right;
            assert!((power - 1.0).abs() < 1e-6, "spread {spread}: power {power}");
            let width = (right - left) / (right + left);
            assert!(
                width <= previous_width + 1e-6,
                "spread {spread}: width {width}"
            );
            let asymmetry = (right * right - left * left) / power;
            assert!(
                asymmetry <= previous_asymmetry + 1e-6,
                "spread {spread}: asymmetry {asymmetry}"
            );
            previous_width = width;
            previous_asymmetry = asymmetry;
        }
        let [left, right] = spread_spatial_gains(base, 360.0);
        assert!((left - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6);
        assert!((right - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6);
        assert!((left - right).abs() < 1e-6);
        // A centred equal-power pair has no pan asymmetry to widen.
        let centred = [0.5_f32, 0.5];
        for spread in [0.0, 90.0, 180.0, 360.0] {
            let widened = spread_spatial_gains(centred, spread);
            assert!(
                (widened[0] - 0.5).abs() < 1e-6,
                "spread {spread}: {widened:?}"
            );
            assert!(
                (widened[1] - 0.5).abs() < 1e-6,
                "spread {spread}: {widened:?}"
            );
        }
        // Nonfinite/extreme inputs never yield nonfinite output.
        let huge = spread_spatial_gains([f32::MAX, f32::MAX], 180.0);
        assert!(huge.iter().all(|value| value.is_finite()));
    }

    fn curve_listener(position: [f32; 3]) -> AudioListenerSnapshot {
        AudioListenerSnapshot {
            position,
            right: [1.0, 0.0, 0.0],
            forward: [0.0, 0.0, -1.0],
            up: [0.0, 1.0, 0.0],
            temperature_c: 20.0,
            humidity_percent: 50.0,
            pressure_kpa: 101.325,
            volume: 1.0,
            pause: false,
            velocity_update_mode: AudioVelocityUpdateMode::Auto,
        }
    }

    #[test]
    fn custom_lowpass_curve_fraction_clamps_and_handles_degenerate_geometry() {
        let listener = curve_listener([0.0; 3]);
        let mut source = AudioSource {
            spatial: true,
            near: 2.0,
            far: 10.0,
            ..AudioSource::default()
        };
        let fraction = |source: &AudioSource, position: [f32; 3]| {
            custom_lowpass_curve_fraction(Some(listener), Some(position), source)
        };
        // Endpoints map to t = 0 / t = 1; outside the window clamps.
        assert_eq!(fraction(&source, [2.0, 0.0, 0.0]), 0.0);
        assert!((fraction(&source, [6.0, 0.0, 0.0]) - 0.5).abs() < 1e-6);
        assert_eq!(fraction(&source, [10.0, 0.0, 0.0]), 1.0);
        assert_eq!(fraction(&source, [1.0, 0.0, 0.0]), 0.0);
        assert_eq!(fraction(&source, [30.0, 0.0, 0.0]), 1.0);
        // The distance is relative to the listener position, not the origin:
        // 4 m in 2..10 is t = 0.25.
        assert!(
            (custom_lowpass_curve_fraction(
                Some(curve_listener([3.0, 0.0, 0.0])),
                Some([7.0, 0.0, 0.0]),
                &source
            ) - 0.25)
                .abs()
                < 1e-6
        );

        // Non-spatial and spatial_blend 0 sources read the first anchor.
        source.spatial = false;
        assert_eq!(fraction(&source, [6.0, 0.0, 0.0]), 0.0);
        source.spatial = true;
        source.spatial_blend = Some(0.0);
        assert_eq!(fraction(&source, [6.0, 0.0, 0.0]), 0.0);
        source.spatial_blend = None;

        // Missing listener/position, degenerate ranges and nonfinite geometry
        // all fall back to t = 0.
        assert_eq!(
            custom_lowpass_curve_fraction(None, Some([6.0, 0.0, 0.0]), &source),
            0.0
        );
        assert_eq!(
            custom_lowpass_curve_fraction(Some(listener), None, &source),
            0.0
        );
        source.near = 5.0;
        source.far = 5.0;
        assert_eq!(fraction(&source, [5.0, 0.0, 0.0]), 0.0);
        source.near = 8.0;
        source.far = 4.0;
        assert_eq!(fraction(&source, [6.0, 0.0, 0.0]), 0.0);
        source.near = 1.0;
        source.far = 10.0;
        assert_eq!(fraction(&source, [f32::NAN, 0.0, 0.0]), 0.0);
        assert_eq!(
            custom_lowpass_curve_fraction(
                Some(curve_listener([f32::INFINITY, 0.0, 0.0])),
                Some([6.0, 0.0, 0.0]),
                &source
            ),
            0.0
        );
    }

    #[test]
    fn custom_lowpass_cutoff_hz_only_resolves_non_empty_active_curves() {
        let listener = curve_listener([0.0; 3]);
        let source = AudioSource {
            spatial: true,
            near: 2.0,
            far: 10.0,
            ..AudioSource::default()
        };
        let mut filters = AudioFilterSettings {
            low_pass: Some(voxy_audio::LowPassFilterSettings {
                cutoff_hz: 1_000.0,
                resonance: 1.0,
                custom_cutoff_curve: vec![1.0, 0.5, 0.25],
                applied_cutoff_hz: None,
            }),
            ..AudioFilterSettings::default()
        };
        // 6 m in 2..10 = t 0.5 -> 500 Hz.
        assert_eq!(
            custom_lowpass_cutoff_hz(&filters, Some(listener), Some([6.0, 0.0, 0.0]), &source),
            Some(500.0)
        );
        // Non-spatial reads t = 0 -> 1000 Hz.
        let mut flat = source.clone();
        flat.spatial = false;
        assert_eq!(
            custom_lowpass_cutoff_hz(&filters, Some(listener), Some([6.0, 0.0, 0.0]), &flat),
            Some(1_000.0)
        );
        // Empty curve = legacy None, bypass = None, no low-pass = None.
        filters
            .low_pass
            .as_mut()
            .unwrap()
            .custom_cutoff_curve
            .clear();
        assert_eq!(
            custom_lowpass_cutoff_hz(&filters, Some(listener), Some([6.0, 0.0, 0.0]), &source),
            None
        );
        filters.low_pass.as_mut().unwrap().custom_cutoff_curve = vec![1.0, 0.5, 0.25];
        let mut bypass = source.clone();
        bypass.bypass = true;
        assert_eq!(
            custom_lowpass_cutoff_hz(&filters, Some(listener), Some([6.0, 0.0, 0.0]), &bypass),
            None
        );
        let no_low_pass = AudioFilterSettings::default();
        assert_eq!(
            custom_lowpass_cutoff_hz(&no_low_pass, Some(listener), Some([6.0, 0.0, 0.0]), &source),
            None
        );
    }
}
