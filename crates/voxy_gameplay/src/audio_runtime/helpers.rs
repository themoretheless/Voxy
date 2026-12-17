//! Audio spatial routing and snapshot validation helpers.

use super::*;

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
/// `near`) and the occlusion muffle cutoff (which applies even inside `near`
/// when occluded and depends on occlusion alone, not on the cone). Non-spatial
/// sources and spatial sources without a listener bypass the low-pass, keep
/// unity occlusion and cone gain, and derive zero ITD; missing positions keep
/// the historical zero-gain spatial fallback. Spatial sources with a listener
/// derive ITD from the listener right axis, source delta and listener
/// temperature (Woodworth, 0.0875 m head radius); center/front/back geometry is
/// exact zero. Head-shadow strength is `|azimuth|/(pi/2)` (0 at center/front/
/// back, 1 at ±90°); non-spatial/listenerless sources derive zero.
#[derive(Clone, Copy)]
pub(super) struct SpatialRouteInput {
    pub(super) listener: Option<AudioListenerSnapshot>,
    pub(super) position: Option<[f32; 3]>,
    pub(super) forward: Option<[f32; 3]>,
    pub(super) cone: Option<AudioCone>,
    pub(super) spatial: bool,
    pub(super) near: f32,
    pub(super) far: f32,
    pub(super) rolloff_mode: AudioRolloffMode,
    pub(super) occlusion_gain: f32,
    pub(super) rate: u32,
}
pub(super) fn rolloff_spatial_gains(
    listener: &AudioListenerSnapshot,
    position: [f32; 3],
    near: f32,
    far: f32,
    rolloff_mode: AudioRolloffMode,
) -> Result<[f32; 2], GameplayError> {
    match rolloff_mode {
        AudioRolloffMode::Legacy => Ok(spatial_gains(
            listener.position,
            listener.right,
            position,
            near,
            far,
        )?),
        AudioRolloffMode::Linear | AudioRolloffMode::Logarithmic => {
            let delta = std::array::from_fn::<_, 3, _>(|axis| {
                f64::from(position[axis]) - f64::from(listener.position[axis])
            });
            let distance = delta.iter().map(|value| value * value).sum::<f64>().sqrt();
            let attenuation = rolloff_mode.attenuation(distance, near, far);
            Ok(voxy_audio::spatial_gains_with_attenuation(
                listener.position,
                listener.right,
                position,
                attenuation,
            )?)
        }
    }
}
pub(super) fn spatial_route(
    input: SpatialRouteInput,
) -> Result<([f32; 2], Option<f32>, f32, f32, f32, Option<PinnaCue>), GameplayError> {
    let SpatialRouteInput {
        listener,
        position,
        forward,
        cone,
        spatial,
        near,
        far,
        rolloff_mode,
        occlusion_gain,
        rate,
    } = input;
    if !spatial {
        return Ok(([1.0; 2], None, 1.0, 0.0, 0.0, None));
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
    let gains = rolloff_spatial_gains(&listener, position, near, far, rolloff_mode)?;
    let gains = [
        gains[0] * cone_gain * occlusion_gain,
        gains[1] * cone_gain * occlusion_gain,
    ];
    let air_cutoff = air_absorption_lowpass_cutoff_hz_at(
        listener.position,
        position,
        near,
        listener.temperature_c,
        listener.humidity_percent,
        listener.pressure_kpa,
    )?;
    let muffle_cutoff = occlusion_muffle_cutoff_hz(occlusion_gain)?;
    let cutoff = match (air_cutoff, muffle_cutoff) {
        (Some(air), Some(muffle)) => Some(air.min(muffle)),
        (Some(cutoff), None) | (None, Some(cutoff)) => Some(cutoff),
        (None, None) => None,
    }
    .map(|hz| hz.min(rate as f32 * SPATIAL_LOWPASS_NYQUIST_RATIO));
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
    // Elevation ITD is a bounded deterministic offset added to the horizontal
    // Woodworth delay; the mixer ring bound still applies.
    let elevation_itd = pinna.map_or(0.0, |cue| cue.elevation_itd_seconds);
    let itd =
        (itd + elevation_itd).clamp(-MAX_INTERAURAL_DELAY_SECONDS, MAX_INTERAURAL_DELAY_SECONDS);
    // Elevation ILD attenuates one ear (positive above → far ear, negative
    // below → near ear); center/front/back lateral zero leaves both unchanged.
    let mut gains = gains;
    if let Some(cue) = pinna
        && cue.elevation_ild_db != 0.0
    {
        let azimuth = crate::source_azimuth_radians(listener.position, listener.right, position);
        if azimuth > 0.0 {
            if cue.elevation_ild_db > 0.0 {
                gains[0] *= 10.0_f32.powf(-cue.elevation_ild_db / 20.0);
            } else {
                gains[1] *= 10.0_f32.powf(cue.elevation_ild_db / 20.0);
            }
        } else if azimuth < 0.0 {
            if cue.elevation_ild_db > 0.0 {
                gains[1] *= 10.0_f32.powf(-cue.elevation_ild_db / 20.0);
            } else {
                gains[0] *= 10.0_f32.powf(cue.elevation_ild_db / 20.0);
            }
        }
    }
    Ok((gains, cutoff, cone_gain, itd, head_shadow, pinna))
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
