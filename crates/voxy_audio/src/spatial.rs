//! Pure listener/source geometry; no scene ownership or device coupling.
use crate::AudioError;

/// Equal-power stereo gains for a mono source duplicated into both PCM channels.
/// Units are caller-defined but consistent. Inside `near` distance attenuation is
/// one; beyond `far` it is zero; between them it falls linearly. Front/back and
/// elevation share the same stereo projection (no HRTF or occlusion).
/// # Errors
/// Rejects nonfinite geometry, zero listener right vector, or invalid ranges.
pub fn spatial_gains(
    listener: [f32; 3],
    right: [f32; 3],
    source: [f32; 3],
    near: f32,
    far: f32,
) -> Result<[f32; 2], AudioError> {
    if listener
        .iter()
        .chain(&right)
        .chain(&source)
        .any(|x| !x.is_finite())
        || !near.is_finite()
        || !far.is_finite()
        || near < 0.0
        || far <= near
    {
        return Err(AudioError::InvalidSpatial);
    }
    let delta = std::array::from_fn::<_, 3, _>(|i| f64::from(source[i]) - f64::from(listener[i]));
    let distance = delta.iter().map(|x| x * x).sum::<f64>().sqrt();
    let right_length = right
        .iter()
        .map(|x| f64::from(*x).powi(2))
        .sum::<f64>()
        .sqrt();
    if right_length == 0.0 {
        return Err(AudioError::InvalidSpatial);
    }
    let pan = if distance == 0.0 {
        0.0
    } else {
        (delta
            .iter()
            .zip(right)
            .map(|(d, r)| d * f64::from(r))
            .sum::<f64>()
            / (distance * right_length))
            .clamp(-1.0, 1.0)
    };
    let attenuation = ((f64::from(far) - distance) / f64::from(far - near)).clamp(0.0, 1.0);
    // Normalized gains within [0, 1].
    Ok([
        (((1.0 - pan) * 0.5).sqrt() * attenuation) as f32,
        (((1.0 + pan) * 0.5).sqrt() * attenuation) as f32,
    ])
}

/// Equal-power stereo gains for a mono source with a caller-supplied distance
/// attenuation factor in `0..=1`. Geometry, pan and error validation match
/// [`spatial_gains`]; this variant lets callers apply Unity's alternate
/// rolloff curves (linear windowed and logarithmic `near / distance`) without
/// changing the legacy helper's formula or bits.
/// # Errors
/// Rejects nonfinite geometry, zero listener right vector, or an attenuation
/// outside `0..=1`.
pub fn spatial_gains_with_attenuation(
    listener: [f32; 3],
    right: [f32; 3],
    source: [f32; 3],
    attenuation: f64,
) -> Result<[f32; 2], AudioError> {
    if listener
        .iter()
        .chain(&right)
        .chain(&source)
        .any(|x| !x.is_finite())
        || !attenuation.is_finite()
        || !(0.0..=1.0).contains(&attenuation)
    {
        return Err(AudioError::InvalidSpatial);
    }
    let delta = std::array::from_fn::<_, 3, _>(|i| f64::from(source[i]) - f64::from(listener[i]));
    let distance = delta.iter().map(|x| x * x).sum::<f64>().sqrt();
    let right_length = right
        .iter()
        .map(|x| f64::from(*x).powi(2))
        .sum::<f64>()
        .sqrt();
    if right_length == 0.0 {
        return Err(AudioError::InvalidSpatial);
    }
    let pan = if distance == 0.0 {
        0.0
    } else {
        (delta
            .iter()
            .zip(right)
            .map(|(d, r)| d * f64::from(r))
            .sum::<f64>()
            / (distance * right_length))
            .clamp(-1.0, 1.0)
    };
    Ok([
        (((1.0 - pan) * 0.5).sqrt() * attenuation) as f32,
        (((1.0 + pan) * 0.5).sqrt() * attenuation) as f32,
    ])
}

/// Angular tolerance (degrees) that keeps exact inner/outer boundary cases from
/// slipping into interpolation because of rotation or `acos` rounding.
const CONE_BOUNDARY_EPSILON_DEGREES: f64 = 1.0e-4;

/// Directional cone gain in `[0, 1]` for a spatial source.
///
/// `forward` is the source's world-space facing axis (the audio scenes use the
/// source node's local `-Z` axis; any finite nonzero vector is normalized here).
/// The angle is measured between `forward` and the direction from
/// `source_position` to `listener_position`:
///
/// - `angle <= inner_degrees` → `1.0`
/// - `angle >= outer_degrees` → `outer_gain`
/// - between them: smoothstep interpolation over `t = (angle - inner) / (outer - inner)`,
///   `smooth = t²(3 - 2t)`, `gain = 1 + (outer_gain - 1) · smooth`.
///
/// `outer_degrees >= 360` is always a full sphere (`1.0`). Coincident positions,
/// nonfinite or degenerate forwards, or invalid cone parameters fall back to
/// `1.0` so invalid snapshot geometry never silences a source unexpectedly.
#[must_use]
pub fn directional_cone_gain(
    source_position: [f32; 3],
    forward: [f32; 3],
    listener_position: [f32; 3],
    inner_degrees: f32,
    outer_degrees: f32,
    outer_gain: f32,
) -> f32 {
    if source_position
        .iter()
        .chain(&forward)
        .chain(&listener_position)
        .any(|value| !value.is_finite())
        || !inner_degrees.is_finite()
        || !outer_degrees.is_finite()
        || !outer_gain.is_finite()
        || !(0.0..=360.0).contains(&inner_degrees)
        || !(inner_degrees..=360.0).contains(&outer_degrees)
        || !(0.0..=1.0).contains(&outer_gain)
    {
        return 1.0;
    }
    if outer_degrees >= 360.0 {
        return 1.0;
    }
    let forward = forward.map(f64::from);
    let forward_length = forward
        .iter()
        .map(|value| value * value)
        .sum::<f64>()
        .sqrt();
    let direction = std::array::from_fn::<_, 3, _>(|axis| {
        f64::from(listener_position[axis]) - f64::from(source_position[axis])
    });
    let distance = direction
        .iter()
        .map(|value| value * value)
        .sum::<f64>()
        .sqrt();
    if !forward_length.is_finite()
        || forward_length <= 1.0e-12
        || !distance.is_finite()
        || distance <= 1.0e-9
    {
        return 1.0;
    }
    let cosine = direction
        .iter()
        .zip(forward)
        .map(|(direction, forward)| direction * forward)
        .sum::<f64>()
        / (distance * forward_length);
    let angle = cosine.clamp(-1.0, 1.0).acos().to_degrees();
    if !angle.is_finite() {
        return 1.0;
    }
    let inner = f64::from(inner_degrees);
    let outer = f64::from(outer_degrees);
    if angle <= inner + CONE_BOUNDARY_EPSILON_DEGREES {
        return 1.0;
    }
    if angle >= outer - CONE_BOUNDARY_EPSILON_DEGREES {
        return outer_gain;
    }
    let t = ((angle - inner) / (outer - inner)).clamp(0.0, 1.0);
    let smooth = t * t * (3.0 - 2.0 * t);
    (1.0 + (f64::from(outer_gain) - 1.0) * smooth) as f32
}

/// Estimates room reverberation decay time $RT_{60}$ (in seconds) using the Eyring–Norris
/// acoustic formula (falling back to Sabine in the low-absorption limit):
///
/// $$RT_{60} = \frac{0.161 \cdot V}{-S \ln(1 - \bar{\alpha})}$$
///
/// # Errors
///
/// Returns [`AudioError::InvalidSpatial`] if `volume_m3 <= 0`, `surface_area_m2 <= 0`, or
/// `mean_absorption` is outside `(0.0, 1.0)`.
pub fn sabine_eyring_rt60(
    volume_m3: f32,
    surface_area_m2: f32,
    mean_absorption: f32,
) -> Result<f32, AudioError> {
    if !volume_m3.is_finite()
        || !surface_area_m2.is_finite()
        || !mean_absorption.is_finite()
        || volume_m3 <= 0.0
        || surface_area_m2 <= 0.0
        || mean_absorption <= 0.0
        || mean_absorption >= 1.0
    {
        return Err(AudioError::InvalidSpatial);
    }
    let neg_ln = -(1.0 - f64::from(mean_absorption)).ln();
    let denom = f64::from(surface_area_m2) * neg_ln.max(1e-6);
    Ok((0.161 * f64::from(volume_m3) / denom).max(0.0) as f32)
}

/// Computes acoustic direct-path transmission gain (`[0, 1]`) between `listener` and `source`
/// by marching a 3D Amanatides–Woo voxel DDA segment and accumulating `db_loss_per_solid_voxel`
/// for each solid voxel along the line of sight.
///
/// # Errors
///
/// Returns [`AudioError::InvalidSpatial`] if coordinates or `db_loss_per_solid_voxel` (< 0) are invalid.
pub fn trace_voxel_occlusion_gain<F>(
    listener: [f32; 3],
    source: [f32; 3],
    db_loss_per_solid_voxel: f32,
    max_steps: u32,
    mut is_solid: F,
) -> Result<f32, AudioError>
where
    F: FnMut([i32; 3]) -> bool,
{
    if listener.iter().chain(&source).any(|x| !x.is_finite())
        || !db_loss_per_solid_voxel.is_finite()
        || db_loss_per_solid_voxel < 0.0
    {
        return Err(AudioError::InvalidSpatial);
    }
    let dx = f64::from(source[0]) - f64::from(listener[0]);
    let dy = f64::from(source[1]) - f64::from(listener[1]);
    let dz = f64::from(source[2]) - f64::from(listener[2]);
    let dist = (dx * dx + dy * dy + dz * dz).sqrt();
    if dist < 1e-6 {
        return Ok(1.0);
    }
    const MIN_I32_F64: f64 = -2_147_483_648.0;
    const MAX_I32_F64: f64 = 2_147_483_647.0;
    let floor_vec = |v: [f32; 3]| -> Option<[i32; 3]> {
        let fx = f64::from(v[0]).floor();
        let fy = f64::from(v[1]).floor();
        let fz = f64::from(v[2]).floor();
        if (MIN_I32_F64..=MAX_I32_F64).contains(&fx)
            && (MIN_I32_F64..=MAX_I32_F64).contains(&fy)
            && (MIN_I32_F64..=MAX_I32_F64).contains(&fz)
        {
            Some([fx as i32, fy as i32, fz as i32])
        } else {
            None
        }
    };
    let (Some(mut current), Some(target)) = (floor_vec(listener), floor_vec(source)) else {
        return Ok(0.0);
    };
    let step = [dx, dy, dz].map(|d| if d >= 0.0 { 1 } else { -1 });
    let t_delta = [dx / dist, dy / dist, dz / dist].map(|d| {
        if d.abs() > 1e-12 {
            (1.0 / d).abs()
        } else {
            f64::INFINITY
        }
    });
    let init_t_max = |pos: f32, c: i32, s: i32, td: f64| {
        if !td.is_finite() {
            f64::INFINITY
        } else if s > 0 {
            (f64::from(c) + 1.0 - f64::from(pos)) * td
        } else {
            (f64::from(pos) - f64::from(c)) * td
        }
    };
    let mut t_max = [
        init_t_max(listener[0], current[0], step[0], t_delta[0]),
        init_t_max(listener[1], current[1], step[1], t_delta[1]),
        init_t_max(listener[2], current[2], step[2], t_delta[2]),
    ];

    let mut occluded_voxels = 0_u32;
    for _ in 0..max_steps {
        if current == target {
            break;
        }
        if is_solid(current) {
            occluded_voxels += 1;
        }
        let axis = if t_max[0] <= t_max[1] && t_max[0] <= t_max[2] {
            0
        } else if t_max[1] <= t_max[2] {
            1
        } else {
            2
        };
        if t_max[axis] > dist {
            break;
        }
        let Some(next) = current[axis].checked_add(step[axis]) else {
            break;
        };
        current[axis] = next;
        t_max[axis] += t_delta[axis];
    }
    let total_db_loss = f64::from(occluded_voxels) * f64::from(db_loss_per_solid_voxel);
    Ok(libm::pow(10.0, -total_db_loss / 20.0).clamp(0.0, 1.0) as f32)
}

/// Reference atmospheric pressure for ISO 9613-1 air absorption (kPa).
pub const AIR_ABSORPTION_REFERENCE_PRESSURE_KPA: f32 = 101.325;
/// Minimum authored listener temperature in °C.
pub const ATMOSPHERE_MIN_TEMPERATURE_C: f32 = -50.0;
/// Maximum authored listener temperature in °C.
pub const ATMOSPHERE_MAX_TEMPERATURE_C: f32 = 60.0;
/// Minimum authored listener relative humidity in percent.
pub const ATMOSPHERE_MIN_HUMIDITY_PERCENT: f32 = 0.0;
/// Maximum authored listener relative humidity in percent.
pub const ATMOSPHERE_MAX_HUMIDITY_PERCENT: f32 = 100.0;
/// Minimum authored listener atmospheric pressure in kPa.
pub const ATMOSPHERE_MIN_PRESSURE_KPA: f32 = 50.0;
/// Maximum authored listener atmospheric pressure in kPa.
pub const ATMOSPHERE_MAX_PRESSURE_KPA: f32 = 110.0;

/// Whether listener atmosphere values are finite and within the authored bounds.
#[must_use]
pub fn atmosphere_valid(temperature_c: f32, humidity_percent: f32, pressure_kpa: f32) -> bool {
    temperature_c.is_finite()
        && (ATMOSPHERE_MIN_TEMPERATURE_C..=ATMOSPHERE_MAX_TEMPERATURE_C).contains(&temperature_c)
        && humidity_percent.is_finite()
        && (ATMOSPHERE_MIN_HUMIDITY_PERCENT..=ATMOSPHERE_MAX_HUMIDITY_PERCENT)
            .contains(&humidity_percent)
        && pressure_kpa.is_finite()
        && (ATMOSPHERE_MIN_PRESSURE_KPA..=ATMOSPHERE_MAX_PRESSURE_KPA).contains(&pressure_kpa)
}

/// Head-shadow strength at ±90° azimuth (far ear maximally shadowed).
pub const MAX_HEAD_SHADOW_STRENGTH: f32 = 1.0;
/// Far-ear one-pole cutoff at center/front/back (`strength == 0`, bypassed).
pub const HEAD_SHADOW_MAX_CUTOFF_HZ: f32 = 20_000.0;
/// Far-ear one-pole cutoff at ±90° (`strength == 1`).
pub const HEAD_SHADOW_MIN_CUTOFF_HZ: f32 = 1_500.0;
/// Far-ear side code for a positive ITD / source on the listener's right.
pub const HEAD_SHADOW_FAR_LEFT: u8 = 1;
/// Far-ear side code for a negative ITD / source on the listener's left.
pub const HEAD_SHADOW_FAR_RIGHT: u8 = 2;

/// Head-shadow far-ear one-pole cutoff for `strength` in `[0, 1]`:
/// `cutoff = 20000 + (1500 - 20000) * strength` (20 kHz at center, 1.5 kHz at
/// ±90°). Nonfinite input returns the unshadowed 20 kHz endpoint; out-of-range
/// finite values are clamped.
#[must_use]
pub fn head_shadow_cutoff_hz(strength: f32) -> f32 {
    if !strength.is_finite() {
        return HEAD_SHADOW_MAX_CUTOFF_HZ;
    }
    let strength = strength.clamp(0.0, MAX_HEAD_SHADOW_STRENGTH);
    HEAD_SHADOW_MAX_CUTOFF_HZ + (HEAD_SHADOW_MIN_CUTOFF_HZ - HEAD_SHADOW_MAX_CUTOFF_HZ) * strength
}

/// Pinna front/back + elevation cue: level front-hemisphere bypass cutoff.
pub const PINNA_MAX_CUTOFF_HZ: f32 = 20_000.0;
/// Pinna cutoff for a source directly behind the listener (`rear == 1`).
pub const PINNA_REAR_CUTOFF_HZ: f32 = 5_000.0;
/// Pinna cutoff for a source directly above the listener (`elevation == 1`).
pub const PINNA_ELEVATION_ABOVE_CUTOFF_HZ: f32 = 11_000.0;
/// Pinna cutoff for a source directly below the listener (`elevation == -1`).
pub const PINNA_ELEVATION_BELOW_CUTOFF_HZ: f32 = 6_500.0;
/// Minimum `rear`/`|elevation|` magnitude treated as a bypass.
pub const PINNA_BYPASS_EPSILON: f32 = 1.0e-6;
/// Front/back spectral notch centre frequency (clamped below Nyquist per rate).
pub const PINNA_NOTCH_CENTER_HZ: f32 = 4_800.0;
/// Front/back spectral notch quality factor (`Q`).
pub const PINNA_NOTCH_Q: f32 = 1.4;
/// Maximum front/back notch mix depth reached directly behind the listener.
pub const PINNA_NOTCH_MAX_DEPTH: f32 = 0.9;
/// Maximum elevation-dependent ITD offset in seconds (`±` above/below).
pub const PINNA_ELEVATION_ITD_MAX_SECONDS: f32 = 0.000_12;
/// Maximum elevation-dependent ILD attenuation in dB applied to one ear.
pub const PINNA_ELEVATION_ILD_MAX_DB: f32 = 1.5;
/// Minimum listener-right lateral component that activates the elevation ILD.
pub const PINNA_LATERAL_EPSILON: f32 = 1.0e-6;

/// Maps listener-relative rear and signed elevation factors to a bounded pinna
/// low-pass cutoff, or `None` for the level front-hemisphere/center bypass.
///
/// `rear = clamp(-dot(direction, forward), 0, 1)` is zero in the front
/// hemisphere and lateral plane, one directly behind the listener; `elevation =
/// clamp(dot(direction, up), -1, 1)` is one overhead and minus one underfoot.
/// The model is a deterministic spherical-head/pinna approximation (not a
/// measured HRTF dataset): rear sources sweep linearly from 20 kHz to 5 kHz and
/// elevated/underfoot sources sweep to 11 kHz above / 6.5 kHz below; when both
/// cues are active the lower cutoff wins (stronger attenuation). Exact level
/// front-hemisphere geometry (`rear == 0`, `elevation == 0`, including the
/// centered/front/side axes) returns `None` so legacy and center output stay
/// bit-exact. Nonfinite inputs also return `None`.
#[must_use]
pub fn pinna_cutoff_hz(rear: f32, elevation: f32) -> Option<f32> {
    if !rear.is_finite() || !elevation.is_finite() {
        return None;
    }
    let rear = rear.clamp(0.0, 1.0);
    let elevation = elevation.clamp(-1.0, 1.0);
    if rear <= PINNA_BYPASS_EPSILON && elevation.abs() <= PINNA_BYPASS_EPSILON {
        return None;
    }
    let rear_cutoff = PINNA_MAX_CUTOFF_HZ + (PINNA_REAR_CUTOFF_HZ - PINNA_MAX_CUTOFF_HZ) * rear;
    let elevation_cutoff = if elevation >= 0.0 {
        PINNA_MAX_CUTOFF_HZ + (PINNA_ELEVATION_ABOVE_CUTOFF_HZ - PINNA_MAX_CUTOFF_HZ) * elevation
    } else {
        PINNA_MAX_CUTOFF_HZ + (PINNA_ELEVATION_BELOW_CUTOFF_HZ - PINNA_MAX_CUTOFF_HZ) * (-elevation)
    };
    let cutoff = rear_cutoff
        .min(elevation_cutoff)
        .clamp(PINNA_REAR_CUTOFF_HZ, PINNA_MAX_CUTOFF_HZ);
    Some(cutoff)
}

/// Deterministic front/back spectral-notch mix depth for `rear` in `[0, 1]`:
/// `rear * PINNA_NOTCH_MAX_DEPTH`; nonfinite input maps to `0` (bypass).
#[must_use]
pub fn pinna_notch_depth(rear: f32) -> f32 {
    if !rear.is_finite() {
        return 0.0;
    }
    rear.clamp(0.0, 1.0) * PINNA_NOTCH_MAX_DEPTH
}

/// Signed deterministic elevation ITD offset in seconds:
/// `elevation * PINNA_ELEVATION_ITD_MAX_SECONDS`; positive above the listener,
/// negative below; nonfinite input maps to `0`. Added to the horizontal
/// Woodworth ITD before the mixer's `MAX_INTERAURAL_DELAY_SECONDS` clamp.
#[must_use]
pub fn pinna_elevation_itd_seconds(elevation: f32) -> f32 {
    if !elevation.is_finite() {
        return 0.0;
    }
    elevation.clamp(-1.0, 1.0) * PINNA_ELEVATION_ITD_MAX_SECONDS
}

/// Signed elevation ILD magnitude in dB (`elevation * PINNA_ELEVATION_ILD_MAX_DB`)
/// used by the runtime to attenuate one ear: positive values (above) attenuate
/// the far ear, negative values (below) attenuate the near ear. Level lateral
/// geometry (`|lateral| <= PINNA_LATERAL_EPSILON`) and nonfinite inputs map to
/// `0` so center/front/back elevation stays interaurally balanced, and the
/// result is bounded to `±PINNA_ELEVATION_ILD_MAX_DB`.
#[must_use]
pub fn pinna_elevation_ild_db(elevation: f32, lateral: f32) -> f32 {
    if !elevation.is_finite() || !lateral.is_finite() || lateral.abs() <= PINNA_LATERAL_EPSILON {
        return 0.0;
    }
    elevation.clamp(-1.0, 1.0) * PINNA_ELEVATION_ILD_MAX_DB
}

/// Computes the ISO 9613-1 atmospheric sound absorption coefficient $\alpha$ in $\text{dB/m}$
/// from acoustic `frequency_hz`, ambient `temp_celsius`, `relative_humidity_pct`
/// $\in [0, 100]$, and local atmospheric `pressure_kpa` (50..=110 kPa), with the
/// standard reference pressure [`AIR_ABSORPTION_REFERENCE_PRESSURE_KPA`].
///
/// Pressure scaling follows ISO 9613-1 Annex B: the water-vapour molar
/// concentration is `h = h_r · (p_sat/p_ref) / (p/p_ref)`, oxygen/nitrogen
/// relaxation frequencies scale with `p/p_ref`, and the classical absorption
/// term scales with `p_ref/p`. At the reference pressure (101.325 kPa) the
/// operations reduce exactly to the legacy 1-atm formula, so default conditions
/// are bit-identical.
#[must_use]
pub fn iso9613_air_absorption_db_per_m_at(
    frequency_hz: f32,
    temp_celsius: f32,
    relative_humidity_pct: f32,
    pressure_kpa: f32,
) -> Option<f32> {
    if !frequency_hz.is_finite()
        || frequency_hz <= 0.0
        || !temp_celsius.is_finite()
        || !(-60.0..=80.0).contains(&temp_celsius)
        || !relative_humidity_pct.is_finite()
        || !(0.0..=100.0).contains(&relative_humidity_pct)
        || !pressure_kpa.is_finite()
        || !(ATMOSPHERE_MIN_PRESSURE_KPA..=ATMOSPHERE_MAX_PRESSURE_KPA).contains(&pressure_kpa)
    {
        return None;
    }
    let f = f64::from(frequency_hz.clamp(20.0, 100_000.0));
    let t_k = f64::from(temp_celsius) + 273.15;
    let t_ref = 293.15_f64;
    let t_triple = 273.16_f64;
    let rel_t = t_k / t_ref;
    let h_rel = f64::from(relative_humidity_pct.clamp(1.0, 100.0));
    let p_sat_ratio = libm::pow(10.0, -6.8346 * libm::pow(t_triple / t_k, 1.261) + 4.6151);
    let pressure_ratio = f64::from(pressure_kpa) / f64::from(AIR_ABSORPTION_REFERENCE_PRESSURE_KPA);
    let h = h_rel * p_sat_ratio / pressure_ratio;
    let fr_o = pressure_ratio * (24.0 + 4.04e4 * h * ((0.02 + h) / (0.391 + h)));
    let fr_n = pressure_ratio
        * libm::pow(rel_t, -0.5)
        * (9.0 + 280.0 * h * libm::exp(-4.170 * (libm::pow(rel_t, -1.0 / 3.0) - 1.0)));
    let term_classical = 1.84e-11 / pressure_ratio * rel_t.sqrt();
    let term_o = 0.01275 * libm::exp(-2239.1 / t_k) / (fr_o + (f * f) / fr_o);
    let term_n = 0.1068 * libm::exp(-3352.0 / t_k) / (fr_n + (f * f) / fr_n);
    let alpha_db_m = 8.686 * f * f * (term_classical + libm::pow(rel_t, -2.5) * (term_o + term_n));
    let out = alpha_db_m.max(0.0) as f32;
    out.is_finite().then_some(out)
}

/// Legacy 1-atm ISO 9613-1 absorption wrapper at
/// [`AIR_ABSORPTION_REFERENCE_PRESSURE_KPA`] (101.325 kPa); bit-identical to
/// [`iso9613_air_absorption_db_per_m_at`] with the reference pressure.
#[must_use]
pub fn iso9613_air_absorption_db_per_m(
    frequency_hz: f32,
    temp_celsius: f32,
    relative_humidity_pct: f32,
) -> Option<f32> {
    iso9613_air_absorption_db_per_m_at(
        frequency_hz,
        temp_celsius,
        relative_humidity_pct,
        AIR_ABSORPTION_REFERENCE_PRESSURE_KPA,
    )
}

/// Reference frequency used to anchor the air-absorption low-pass mapping.
pub const AIR_ABSORPTION_REFERENCE_HZ: f32 = 4_000.0;
/// Reference ambient temperature for the air-absorption low-pass mapping in °C.
pub const AIR_ABSORPTION_REFERENCE_TEMP_C: f32 = 20.0;
/// Reference relative humidity for the air-absorption low-pass mapping in percent.
pub const AIR_ABSORPTION_REFERENCE_RH_PCT: f32 = 50.0;
/// Lowest cutoff returned by [`air_absorption_lowpass_cutoff_hz`] (far-field floor).
pub const AIR_ABSORPTION_MIN_CUTOFF_HZ: f32 = 500.0;
/// Highest cutoff returned by [`air_absorption_lowpass_cutoff_hz`] (near-field ceiling).
pub const AIR_ABSORPTION_MAX_CUTOFF_HZ: f32 = 20_000.0;
/// Muffle cutoff for one blocking occlusion surface at 2400 Hz.
pub const OCCLUSION_MUFFLE_REFERENCE_CUTOFF_HZ: f32 = 2_400.0;
/// Lower bound of the occlusion muffle cutoff at 600 Hz.
pub const OCCLUSION_MUFFLE_FLOOR_CUTOFF_HZ: f32 = 600.0;

/// Computes a distance-dependent low-pass cutoff for air absorption from
/// ISO 9613-1 atmospheric attenuation at authored listener atmosphere
/// (`temp_celsius`, `relative_humidity_pct`, `pressure_kpa`) anchored to 4 kHz.
///
/// The 4 kHz attenuation over `distance` is $A(d) = \alpha_{4\,\text{kHz}} d$ dB, where
/// $\alpha_{4\,\text{kHz}}$ comes from [`iso9613_air_absorption_db_per_m_at`] at the
/// listener atmosphere. The cutoff is chosen so a 2nd-order Butterworth low-pass
/// ($|H(f)|^2 = 1 / (1 + (f/f_c)^4)$) has the same attenuation at 4 kHz:
///
/// $$f_c(d) = \frac{4000}{\left(10^{A(d)/10} - 1\right)^{1/4}}$$
///
/// The result is clamped to `[AIR_ABSORPTION_MIN_CUTOFF_HZ, AIR_ABSORPTION_MAX_CUTOFF_HZ]`
/// (500 Hz..=20 kHz): the floor models a fully muffled far field and the ceiling
/// bounds the near-field cutoff. Distances at or inside `near` bypass the filter
/// (`Ok(None)`), preserving exact near-field output. The digital biquad used by the
/// mixer approximates the continuous-time response through the usual bilinear
/// transform, so the 4 kHz anchor is matched within transform warping error. At
/// the reference atmosphere (20 °C, 50 %, 101.325 kPa) this is bit-identical to
/// the historical fixed-condition mapping.
///
/// # Errors
///
/// Returns [`AudioError::InvalidSpatial`] if either position is nonfinite, `near`
/// is nonfinite or negative, or the atmosphere is outside the authored bounds.
pub fn air_absorption_lowpass_cutoff_hz_at(
    listener: [f32; 3],
    source: [f32; 3],
    near: f32,
    temperature_c: f32,
    humidity_percent: f32,
    pressure_kpa: f32,
) -> Result<Option<f32>, AudioError> {
    if listener.iter().chain(&source).any(|x| !x.is_finite())
        || !near.is_finite()
        || near < 0.0
        || !atmosphere_valid(temperature_c, humidity_percent, pressure_kpa)
    {
        return Err(AudioError::InvalidSpatial);
    }
    let delta = std::array::from_fn::<_, 3, _>(|i| f64::from(source[i]) - f64::from(listener[i]));
    let distance = delta.iter().map(|x| x * x).sum::<f64>().sqrt();
    if distance <= f64::from(near) {
        return Ok(None);
    }
    let Some(alpha_ref) = iso9613_air_absorption_db_per_m_at(
        AIR_ABSORPTION_REFERENCE_HZ,
        temperature_c,
        humidity_percent,
        pressure_kpa,
    ) else {
        return Ok(None);
    };
    // exp_m1 keeps small attenuations accurate instead of cancelling in 10^(A/10) - 1.
    let ratio = libm::expm1(f64::from(alpha_ref) * distance * std::f64::consts::LN_10 / 10.0);
    let cutoff = if ratio > 0.0 {
        f64::from(AIR_ABSORPTION_REFERENCE_HZ) / libm::pow(ratio, 0.25)
    } else {
        f64::INFINITY
    };
    Ok(Some((cutoff as f32).clamp(
        AIR_ABSORPTION_MIN_CUTOFF_HZ,
        AIR_ABSORPTION_MAX_CUTOFF_HZ,
    )))
}
/// Legacy fixed-condition air-absorption cutoff wrapper (20 °C, 50 % relative
/// humidity, 101.325 kPa); bit-identical to
/// [`air_absorption_lowpass_cutoff_hz_at`] at the reference atmosphere.
///
/// # Errors
///
/// Returns [`AudioError::InvalidSpatial`] if either position is nonfinite or
/// `near` is nonfinite or negative.
pub fn air_absorption_lowpass_cutoff_hz(
    listener: [f32; 3],
    source: [f32; 3],
    near: f32,
) -> Result<Option<f32>, AudioError> {
    air_absorption_lowpass_cutoff_hz_at(
        listener,
        source,
        near,
        AIR_ABSORPTION_REFERENCE_TEMP_C,
        AIR_ABSORPTION_REFERENCE_RH_PCT,
        AIR_ABSORPTION_REFERENCE_PRESSURE_KPA,
    )
}

/// Computes the occlusion muffle low-pass cutoff in Hz for a scene-static
/// `occlusion_gain` in `[0, 1]`.
///
/// Scene occlusion attenuates each blocking surface by `0.5`, so `gain = 0.5^s`
/// for `s` blocking surfaces. The muffle cutoff is 2400 Hz for one surface and
/// halves for each additional surface, clamped to `[600 Hz, 2400 Hz]`:
///
/// $$f_c(g) = \operatorname{clamp}(4800 \cdot g,\ 600,\ 2400)$$
///
/// which yields 2400 Hz at `0.5`, 1200 Hz at `0.25`, and the 600 Hz floor from
/// `0.125` (three surfaces) onward. A gain of exactly `1.0` (clear line of sight)
/// returns `Ok(None)` so unoccluded near-field sources stay a bit-exact bypass;
/// unlike air absorption, an occluded source keeps its muffle cutoff inside
/// `near`.
///
/// # Errors
///
/// Returns [`AudioError::InvalidSpatial`] if `occlusion_gain` is nonfinite or
/// outside `[0, 1]`.
pub fn occlusion_muffle_cutoff_hz(occlusion_gain: f32) -> Result<Option<f32>, AudioError> {
    if !occlusion_gain.is_finite() || !(0.0..=1.0).contains(&occlusion_gain) {
        return Err(AudioError::InvalidSpatial);
    }
    if occlusion_gain == 1.0 {
        return Ok(None);
    }
    let cutoff = (OCCLUSION_MUFFLE_REFERENCE_CUTOFF_HZ * 2.0 * occlusion_gain).clamp(
        OCCLUSION_MUFFLE_FLOOR_CUTOFF_HZ,
        OCCLUSION_MUFFLE_REFERENCE_CUTOFF_HZ,
    );
    Ok(Some(cutoff))
}

/// Computes normalized 2nd-order Butterworth low-pass biquad filter coefficients
/// `[b0, b1, b2, a1, a2]` (with $a_0 = 1$) for head-shadow and obstacle diffraction filtering.
#[must_use]
pub fn biquad_lowpass_butterworth_coeffs(cutoff_hz: f32, sample_rate_hz: f32) -> Option<[f32; 5]> {
    if !cutoff_hz.is_finite()
        || !sample_rate_hz.is_finite()
        || cutoff_hz <= 0.0
        || sample_rate_hz <= 2.0 * cutoff_hz
    {
        return None;
    }
    let omega = 2.0 * std::f64::consts::PI * f64::from(cutoff_hz) / f64::from(sample_rate_hz);
    let (sin_w, cos_w) = libm::sincos(omega);
    let alpha = sin_w / std::f64::consts::SQRT_2;
    let a0 = 1.0 + alpha;
    if a0.abs() <= 1e-12 {
        return None;
    }
    let b1 = 1.0 - cos_w;
    let b0 = 0.5 * b1;
    let b2 = b0;
    let a1 = -2.0 * cos_w;
    let a2 = 1.0 - alpha;
    Some([
        (b0 / a0) as f32,
        (b1 / a0) as f32,
        (b2 / a0) as f32,
        (a1 / a0) as f32,
        (a2 / a0) as f32,
    ])
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn orientation_distance_and_invalid_geometry() {
        let origin = [0.0; 3];
        let right = [1.0, 0.0, 0.0];
        let center = spatial_gains(origin, right, origin, 1.0, 5.0).unwrap();
        assert!((center[0].powi(2) + center[1].powi(2) - 1.0).abs() < 1e-6);
        let left = spatial_gains(origin, right, [-1.0, 0.0, 0.0], 1.0, 5.0).unwrap();
        assert!((left[0] - 1.0).abs() < 1e-6 && left[1].abs() < 1e-6);
        let rotated = spatial_gains(origin, [0.0, 0.0, 2.0], [0.0, 0.0, 3.0], 1.0, 5.0).unwrap();
        assert!(rotated[0].abs() < 1e-6 && (rotated[1] - 0.5).abs() < 1e-6);
        assert!(
            spatial_gains(origin, right, [0.0, 8.0, 0.0], 1.0, 5.0)
                .unwrap()
                .iter()
                .all(|x| *x == 0.0)
        );
        assert_eq!(
            spatial_gains(origin, origin, origin, 0.0, 1.0),
            Err(AudioError::InvalidSpatial)
        );
        assert_eq!(
            spatial_gains(origin, right, origin, 1.0, 1.0),
            Err(AudioError::InvalidSpatial)
        );
        assert!(spatial_gains(origin, right, [f32::NAN; 3], 0.0, 1.0).is_err());
    }

    #[test]
    fn rt60_and_voxel_occlusion_attenuate_predictably() {
        let rt = sabine_eyring_rt60(100.0, 140.0, 0.25).unwrap();
        assert!(rt > 0.35 && rt < 0.45);
        assert!(sabine_eyring_rt60(0.0, 100.0, 0.25).is_err());

        let clear =
            trace_voxel_occlusion_gain([0.5, 0.5, 0.5], [4.5, 0.5, 0.5], 6.0, 32, |_| false)
                .unwrap();
        assert!((clear - 1.0).abs() < 1e-6);

        let wall = trace_voxel_occlusion_gain([0.5, 0.5, 0.5], [4.5, 0.5, 0.5], 6.0, 32, |pos| {
            pos[0] == 2
        })
        .unwrap();
        // 1 solid voxel * 6 dB loss => ~0.501187 linear gain
        assert!((wall - 0.501_187).abs() < 1e-3);
        let low_f = iso9613_air_absorption_db_per_m(500.0, 20.0, 50.0).unwrap();
        let high_f = iso9613_air_absorption_db_per_m(8000.0, 20.0, 50.0).unwrap();
        assert!(high_f > low_f && low_f > 0.0);
        let coeffs = biquad_lowpass_butterworth_coeffs(1000.0, 48_000.0).unwrap();
        let dc_gain = (coeffs[0] + coeffs[1] + coeffs[2]) / (1.0 + coeffs[3] + coeffs[4]);
        assert!((dc_gain - 1.0).abs() < 1e-5);
        assert!(biquad_lowpass_butterworth_coeffs(25_000.0, 48_000.0).is_none());
    }

    fn magnitude_at([b0, b1, b2, a1, a2]: [f32; 5], frequency_hz: f32, rate_hz: f32) -> f32 {
        let w = 2.0 * std::f64::consts::PI * f64::from(frequency_hz) / f64::from(rate_hz);
        let (sin_w, cos_w) = w.sin_cos();
        let (sin_2w, cos_2w) = (2.0 * w).sin_cos();
        let num_re = f64::from(b0) + f64::from(b1) * cos_w + f64::from(b2) * cos_2w;
        let num_im = -f64::from(b1) * sin_w - f64::from(b2) * sin_2w;
        let den_re = 1.0 + f64::from(a1) * cos_w + f64::from(a2) * cos_2w;
        let den_im = -f64::from(a1) * sin_w - f64::from(a2) * sin_2w;
        ((num_re * num_re + num_im * num_im) / (den_re * den_re + den_im * den_im)).sqrt() as f32
    }

    #[test]
    fn air_absorption_cutoff_bypasses_near_and_decreases_with_distance() {
        let listener = [0.0; 3];
        let near = 1.0;
        assert_eq!(
            air_absorption_lowpass_cutoff_hz(listener, listener, near),
            Ok(None)
        );
        assert_eq!(
            air_absorption_lowpass_cutoff_hz(listener, [0.5, 0.0, 0.0], near),
            Ok(None)
        );
        assert_eq!(
            air_absorption_lowpass_cutoff_hz(listener, [near, 0.0, 0.0], near),
            Ok(None)
        );
        let distances = [
            1.01, 2.0, 5.0, 10.0, 25.0, 50.0, 100.0, 250.0, 500.0, 1000.0, 5000.0, 100_000.0,
        ];
        let mut previous = f32::INFINITY;
        let mut saw_floor = false;
        for distance in distances {
            let cutoff = air_absorption_lowpass_cutoff_hz(listener, [distance, 0.0, 0.0], near)
                .unwrap()
                .unwrap();
            assert!(
                (AIR_ABSORPTION_MIN_CUTOFF_HZ..=AIR_ABSORPTION_MAX_CUTOFF_HZ).contains(&cutoff),
                "distance {distance}: cutoff {cutoff}"
            );
            assert!(
                cutoff <= previous,
                "distance {distance}: {cutoff} > {previous}"
            );
            if cutoff == AIR_ABSORPTION_MIN_CUTOFF_HZ {
                saw_floor = true;
            } else {
                assert!(
                    !saw_floor,
                    "cutoff rose after reaching the floor at {distance}"
                );
                assert!(
                    cutoff < previous,
                    "distance {distance}: {cutoff} not below {previous}"
                );
            }
            previous = cutoff;
        }
        assert!(saw_floor);
    }

    #[test]
    fn air_absorption_cutoff_matches_iso_reference_and_clamps() {
        let alpha_4k = iso9613_air_absorption_db_per_m(
            AIR_ABSORPTION_REFERENCE_HZ,
            AIR_ABSORPTION_REFERENCE_TEMP_C,
            AIR_ABSORPTION_REFERENCE_RH_PCT,
        )
        .unwrap();
        let distance = 100.0_f32;
        let listener = [0.0; 3];
        let cutoff = air_absorption_lowpass_cutoff_hz(listener, [distance, 0.0, 0.0], 1.0)
            .unwrap()
            .unwrap();
        // At 100 m the 4 kHz air loss is ~2.97 dB, so the Butterworth cutoff sits near 4 kHz.
        assert!((3_900.0..4_100.0).contains(&cutoff), "cutoff {cutoff}");
        let coeffs = biquad_lowpass_butterworth_coeffs(cutoff, 48_000.0).unwrap();
        let gain_db = 20.0 * magnitude_at(coeffs, AIR_ABSORPTION_REFERENCE_HZ, 48_000.0).log10();
        let expected_db = -alpha_4k * distance;
        assert!(
            (gain_db - expected_db).abs() < 0.05,
            "biquad at 4 kHz {gain_db} dB vs ISO {expected_db} dB"
        );

        let floor = air_absorption_lowpass_cutoff_hz(listener, [5_000.0, 0.0, 0.0], 1.0)
            .unwrap()
            .unwrap();
        assert_eq!(floor, AIR_ABSORPTION_MIN_CUTOFF_HZ);
        let huge = air_absorption_lowpass_cutoff_hz(listener, [1.0e12, 0.0, 0.0], 1.0)
            .unwrap()
            .unwrap();
        assert_eq!(huge, AIR_ABSORPTION_MIN_CUTOFF_HZ);
        // With near = 0 any positive distance is outside the near field; a very close
        // source clamps to the ceiling instead of returning an unbounded cutoff.
        let ceiling = air_absorption_lowpass_cutoff_hz(listener, [0.01, 0.0, 0.0], 0.0)
            .unwrap()
            .unwrap();
        assert_eq!(ceiling, AIR_ABSORPTION_MAX_CUTOFF_HZ);
        assert_eq!(
            air_absorption_lowpass_cutoff_hz(listener, listener, 0.0),
            Ok(None)
        );
    }

    #[test]
    fn air_absorption_cutoff_rejects_nonfinite_inputs() {
        let origin = [0.0; 3];
        for (listener, source, near) in [
            ([f32::NAN, 0.0, 0.0], [1.0, 0.0, 0.0], 1.0),
            (origin, [1.0, f32::INFINITY, 0.0], 1.0),
            (origin, [2.0, 0.0, 0.0], f32::NAN),
            (origin, [2.0, 0.0, 0.0], f32::INFINITY),
            (origin, [2.0, 0.0, 0.0], -0.1),
        ] {
            assert_eq!(
                air_absorption_lowpass_cutoff_hz(listener, source, near),
                Err(AudioError::InvalidSpatial)
            );
        }
    }

    #[test]
    fn air_absorption_atmosphere_is_default_bit_exact_and_physical() {
        for (frequency, temperature, humidity) in [
            (125.0_f32, 20.0_f32, 50.0_f32),
            (1_000.0, 20.0, 50.0),
            (4_000.0, 20.0, 50.0),
            (8_000.0, 20.0, 50.0),
            (4_000.0, -10.0, 20.0),
            (4_000.0, 35.0, 80.0),
        ] {
            let legacy = iso9613_air_absorption_db_per_m(frequency, temperature, humidity).unwrap();
            let explicit = iso9613_air_absorption_db_per_m_at(
                frequency,
                temperature,
                humidity,
                AIR_ABSORPTION_REFERENCE_PRESSURE_KPA,
            )
            .unwrap();
            assert_eq!(legacy.to_bits(), explicit.to_bits());
            let legacy_cutoff =
                air_absorption_lowpass_cutoff_hz([0.0; 3], [100.0, 0.0, 0.0], 1.0).unwrap();
            let explicit_cutoff = air_absorption_lowpass_cutoff_hz_at(
                [0.0; 3],
                [100.0, 0.0, 0.0],
                1.0,
                AIR_ABSORPTION_REFERENCE_TEMP_C,
                AIR_ABSORPTION_REFERENCE_RH_PCT,
                AIR_ABSORPTION_REFERENCE_PRESSURE_KPA,
            )
            .unwrap();
            assert_eq!(
                legacy_cutoff.map(f32::to_bits),
                explicit_cutoff.map(f32::to_bits)
            );
        }
        let alpha = |temperature, humidity, pressure| -> f32 {
            iso9613_air_absorption_db_per_m_at(4_000.0, temperature, humidity, pressure).unwrap()
        };
        // At the 4 kHz anchor: 10 % RH dry air, 110 kPa, 0 °C and 40 °C all
        // raise absorption versus their comparison points (temperature is
        // non-monotonic over the full range); 90 % humidity and 80 kPa lower it.
        assert!(alpha(20.0, 10.0, 101.325) > alpha(20.0, 50.0, 101.325));
        assert!(alpha(20.0, 90.0, 101.325) < alpha(20.0, 50.0, 101.325));
        assert!(alpha(0.0, 50.0, 101.325) > alpha(20.0, 50.0, 101.325));
        assert!(alpha(40.0, 50.0, 101.325) < alpha(20.0, 50.0, 101.325));
        // Over the full authored range these are not monotonic: absorption at
        // 4 kHz falls toward the very cold and very humid ends, and 0 % RH is
        // clamped to 1 % by ISO 9613-1.
        assert!(alpha(-50.0, 50.0, 101.325) < alpha(0.0, 50.0, 101.325));
        assert!(alpha(60.0, 50.0, 101.325) > alpha(40.0, 50.0, 101.325));
        assert!(alpha(20.0, 0.0, 101.325) < alpha(20.0, 10.0, 101.325));
        assert!(alpha(20.0, 50.0, 110.0) > alpha(20.0, 50.0, 101.325));
        assert!(alpha(20.0, 50.0, 80.0) < alpha(20.0, 50.0, 101.325));
        assert!(alpha(20.0, 50.0, 50.0) < alpha(20.0, 50.0, 101.325));
        let cutoff = |temperature, humidity, pressure| -> f32 {
            air_absorption_lowpass_cutoff_hz_at(
                [0.0; 3],
                [100.0, 0.0, 0.0],
                1.0,
                temperature,
                humidity,
                pressure,
            )
            .unwrap()
            .unwrap()
        };
        assert!(cutoff(20.0, 10.0, 101.325) < cutoff(20.0, 50.0, 101.325));
        assert!(cutoff(20.0, 90.0, 101.325) > cutoff(20.0, 50.0, 101.325));
        assert!(cutoff(0.0, 50.0, 101.325) < cutoff(20.0, 50.0, 101.325));
        assert!(cutoff(40.0, 50.0, 101.325) > cutoff(20.0, 50.0, 101.325));
        assert!(cutoff(20.0, 50.0, 110.0) < cutoff(20.0, 50.0, 101.325));
        assert!(cutoff(20.0, 50.0, 80.0) > cutoff(20.0, 50.0, 101.325));
        assert!(atmosphere_valid(20.0, 50.0, 101.325));
        assert!(atmosphere_valid(-50.0, 0.0, 50.0));
        assert!(atmosphere_valid(60.0, 100.0, 110.0));
        for (temperature, humidity, pressure) in [
            (f32::NAN, 50.0, 101.325),
            (61.0, 50.0, 101.325),
            (-51.0, 50.0, 101.325),
            (20.0, -1.0, 101.325),
            (20.0, 101.0, 101.325),
            (20.0, 50.0, 49.9),
            (20.0, 50.0, 110.1),
            (20.0, 50.0, f32::INFINITY),
        ] {
            assert!(!atmosphere_valid(temperature, humidity, pressure));
            assert_eq!(
                air_absorption_lowpass_cutoff_hz_at(
                    [0.0; 3],
                    [5.0, 0.0, 0.0],
                    1.0,
                    temperature,
                    humidity,
                    pressure,
                ),
                Err(AudioError::InvalidSpatial)
            );
        }
        assert_eq!(
            iso9613_air_absorption_db_per_m_at(4_000.0, 20.0, 50.0, 49.0),
            None
        );
        assert_eq!(
            iso9613_air_absorption_db_per_m_at(4_000.0, 20.0, 50.0, f32::NAN),
            None
        );
    }

    #[test]
    fn occlusion_muffle_cutoff_maps_surfaces_to_bounded_cutoffs() {
        assert_eq!(occlusion_muffle_cutoff_hz(1.0), Ok(None));
        let one = occlusion_muffle_cutoff_hz(0.5).unwrap().unwrap();
        let two = occlusion_muffle_cutoff_hz(0.25).unwrap().unwrap();
        let three = occlusion_muffle_cutoff_hz(0.125).unwrap().unwrap();
        let four = occlusion_muffle_cutoff_hz(0.0625).unwrap().unwrap();
        assert_eq!(one, OCCLUSION_MUFFLE_REFERENCE_CUTOFF_HZ);
        assert_eq!(two, 1_200.0);
        assert_eq!(three, OCCLUSION_MUFFLE_FLOOR_CUTOFF_HZ);
        assert_eq!(four, OCCLUSION_MUFFLE_FLOOR_CUTOFF_HZ);
        assert!(two < one);
        assert!(three <= two && four <= three);
        assert_eq!(
            occlusion_muffle_cutoff_hz(0.0),
            Ok(Some(OCCLUSION_MUFFLE_FLOOR_CUTOFF_HZ))
        );
        for gain in [0.75, 0.4, 0.3, 0.2, 0.1] {
            let cutoff = occlusion_muffle_cutoff_hz(gain).unwrap().unwrap();
            assert!(
                (OCCLUSION_MUFFLE_FLOOR_CUTOFF_HZ..=OCCLUSION_MUFFLE_REFERENCE_CUTOFF_HZ)
                    .contains(&cutoff)
            );
        }
        for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.01, 1.01] {
            assert_eq!(
                occlusion_muffle_cutoff_hz(invalid),
                Err(AudioError::InvalidSpatial)
            );
        }
    }

    #[test]
    fn directional_cone_gain_interpolates_and_handles_boundaries() {
        let source = [0.0, 0.0, 0.0];
        let forward = [0.0, 0.0, -1.0];
        let listener_at = |degrees: f32| {
            let radians = degrees.to_radians();
            [radians.sin() * 2.0, 0.0, -radians.cos() * 2.0]
        };
        assert_eq!(
            directional_cone_gain(source, forward, listener_at(0.0), 30.0, 90.0, 0.25),
            1.0
        );
        assert_eq!(
            directional_cone_gain(source, forward, listener_at(30.0), 30.0, 90.0, 0.25),
            1.0
        );
        assert_eq!(
            directional_cone_gain(source, forward, listener_at(90.0), 30.0, 90.0, 0.25),
            0.25
        );
        assert_eq!(
            directional_cone_gain(source, forward, listener_at(120.0), 30.0, 90.0, 0.25),
            0.25
        );
        // Midpoint: t = 0.5, smoothstep = 0.5, gain = 1 + (0.25 - 1) * 0.5.
        let midpoint = directional_cone_gain(source, forward, listener_at(60.0), 30.0, 90.0, 0.25);
        assert!((midpoint - 0.625).abs() < 1e-5, "{midpoint}");
        // Quarter: t = 0.25, smoothstep = 0.15625.
        let quarter = directional_cone_gain(source, forward, listener_at(45.0), 30.0, 90.0, 0.25);
        assert!((quarter - (1.0 - 0.75 * 0.15625)).abs() < 1e-5, "{quarter}");
        // Outer 360° is a full sphere even directly behind the source.
        assert_eq!(
            directional_cone_gain(source, forward, listener_at(180.0), 30.0, 360.0, 0.1),
            1.0
        );
        // Equal inner/outer is a step at the boundary.
        assert_eq!(
            directional_cone_gain(source, forward, listener_at(60.0), 60.0, 60.0, 0.25),
            1.0
        );
        assert_eq!(
            directional_cone_gain(source, forward, listener_at(61.0), 60.0, 60.0, 0.25),
            0.25
        );
        let scaled = directional_cone_gain(
            [0.0; 3],
            [0.0, 0.0, -8.0],
            listener_at(60.0),
            30.0,
            90.0,
            0.25,
        );
        assert!((scaled - 0.625).abs() < 1e-5, "{scaled}");
    }

    #[test]
    fn directional_cone_gain_fallbacks_are_full_sphere() {
        let source = [0.0, 0.0, 0.0];
        let forward = [0.0, 0.0, -1.0];
        let listener = [2.0, 0.0, 0.0];
        for (source, forward, listener, inner, outer, gain) in [
            (source, [0.0; 3], listener, 0.0, 90.0, 0.0),
            (source, [f32::NAN, 0.0, -1.0], listener, 0.0, 90.0, 0.0),
            (source, forward, source, 0.0, 90.0, 0.0),
            ([f32::NAN, 0.0, 0.0], forward, listener, 0.0, 90.0, 0.0),
            (source, forward, listener, f32::NAN, 90.0, 0.0),
            (source, forward, listener, 120.0, 60.0, 0.0),
            (source, forward, listener, 0.0, 90.0, 1.5),
            (source, forward, listener, 0.0, 361.0, 0.0),
        ] {
            assert_eq!(
                directional_cone_gain(source, forward, listener, inner, outer, gain),
                1.0
            );
        }
    }

    #[test]
    fn head_shadow_cutoff_maps_strength_linearly_and_clamps() {
        assert_eq!(head_shadow_cutoff_hz(0.0), HEAD_SHADOW_MAX_CUTOFF_HZ);
        assert_eq!(head_shadow_cutoff_hz(1.0), HEAD_SHADOW_MIN_CUTOFF_HZ);
        assert!((head_shadow_cutoff_hz(0.5) - 10_750.0).abs() < 1e-3);
        let mut previous = f32::INFINITY;
        for step in 0..=10 {
            let strength = step as f32 / 10.0;
            let cutoff = head_shadow_cutoff_hz(strength);
            assert!(
                cutoff < previous,
                "strength {strength}: {cutoff} !< {previous}"
            );
            previous = cutoff;
        }
        assert_eq!(head_shadow_cutoff_hz(-1.0), HEAD_SHADOW_MAX_CUTOFF_HZ);
        assert_eq!(head_shadow_cutoff_hz(2.0), HEAD_SHADOW_MIN_CUTOFF_HZ);
        assert_eq!(head_shadow_cutoff_hz(f32::NAN), HEAD_SHADOW_MAX_CUTOFF_HZ);
        assert_eq!(
            head_shadow_cutoff_hz(f32::INFINITY),
            HEAD_SHADOW_MAX_CUTOFF_HZ
        );
        assert_eq!(MAX_HEAD_SHADOW_STRENGTH, 1.0);
        assert_eq!((HEAD_SHADOW_FAR_LEFT, HEAD_SHADOW_FAR_RIGHT), (1, 2));
    }

    #[test]
    fn pinna_cutoff_maps_rear_elevation_and_bypass() {
        assert_eq!(pinna_cutoff_hz(0.0, 0.0), None);
        assert_eq!(pinna_cutoff_hz(PINNA_BYPASS_EPSILON / 2.0, 0.0), None);
        assert_eq!(pinna_cutoff_hz(0.0, -PINNA_BYPASS_EPSILON / 2.0), None);
        assert_eq!(pinna_cutoff_hz(1.0, 0.0), Some(PINNA_REAR_CUTOFF_HZ));
        assert_eq!(
            pinna_cutoff_hz(0.0, 1.0),
            Some(PINNA_ELEVATION_ABOVE_CUTOFF_HZ)
        );
        assert_eq!(
            pinna_cutoff_hz(0.0, -1.0),
            Some(PINNA_ELEVATION_BELOW_CUTOFF_HZ)
        );
        // Both cues active: the lower/stronger cutoff wins.
        assert_eq!(pinna_cutoff_hz(1.0, 1.0), Some(PINNA_REAR_CUTOFF_HZ));
        assert_eq!(
            pinna_cutoff_hz(0.5, -1.0),
            Some(PINNA_ELEVATION_BELOW_CUTOFF_HZ)
        );
        // Monotonic sweep from bypass to the rear endpoint.
        let mut previous = PINNA_MAX_CUTOFF_HZ;
        for step in 1..=10 {
            let cutoff = pinna_cutoff_hz(step as f32 / 10.0, 0.0).unwrap();
            assert!(cutoff < previous, "{cutoff} !< {previous}");
            previous = cutoff;
        }
        // Out-of-range/nonfinite inputs clamp or bypass deterministically.
        assert_eq!(pinna_cutoff_hz(2.0, 0.0), Some(PINNA_REAR_CUTOFF_HZ));
        assert_eq!(pinna_cutoff_hz(-1.0, 0.0), None);
        assert_eq!(
            pinna_cutoff_hz(0.0, 5.0),
            Some(PINNA_ELEVATION_ABOVE_CUTOFF_HZ)
        );
        assert_eq!(
            pinna_cutoff_hz(0.0, -5.0),
            Some(PINNA_ELEVATION_BELOW_CUTOFF_HZ)
        );
        assert_eq!(pinna_cutoff_hz(f32::NAN, 0.0), None);
        assert_eq!(pinna_cutoff_hz(1.0, f32::INFINITY), None);
    }

    #[test]
    fn pinna_notch_and_elevation_components_map_and_guard() {
        assert_eq!(pinna_notch_depth(0.0), 0.0);
        assert_eq!(pinna_notch_depth(0.5), PINNA_NOTCH_MAX_DEPTH * 0.5);
        assert_eq!(pinna_notch_depth(1.0), PINNA_NOTCH_MAX_DEPTH);
        assert_eq!(pinna_notch_depth(2.0), PINNA_NOTCH_MAX_DEPTH);
        assert_eq!(pinna_notch_depth(-1.0), 0.0);
        assert_eq!(pinna_notch_depth(f32::NAN), 0.0);
        assert_eq!(pinna_elevation_itd_seconds(0.0), 0.0);
        assert_eq!(
            pinna_elevation_itd_seconds(1.0),
            PINNA_ELEVATION_ITD_MAX_SECONDS
        );
        assert_eq!(
            pinna_elevation_itd_seconds(-1.0),
            -PINNA_ELEVATION_ITD_MAX_SECONDS
        );
        assert_eq!(
            pinna_elevation_itd_seconds(2.0),
            PINNA_ELEVATION_ITD_MAX_SECONDS
        );
        assert_eq!(pinna_elevation_itd_seconds(f32::INFINITY), 0.0);
        assert_eq!(pinna_elevation_ild_db(1.0, 1.0), PINNA_ELEVATION_ILD_MAX_DB);
        assert_eq!(
            pinna_elevation_ild_db(-1.0, 1.0),
            -PINNA_ELEVATION_ILD_MAX_DB
        );
        assert_eq!(
            pinna_elevation_ild_db(2.0, -1.0),
            PINNA_ELEVATION_ILD_MAX_DB
        );
        // Center/front/back elevation (lateral ~0) stays interaurally balanced.
        assert_eq!(pinna_elevation_ild_db(1.0, 0.0), 0.0);
        assert_eq!(
            pinna_elevation_ild_db(1.0, PINNA_LATERAL_EPSILON / 2.0),
            0.0
        );
        assert_eq!(pinna_elevation_ild_db(f32::NAN, 1.0), 0.0);
        assert_eq!(pinna_elevation_ild_db(1.0, f32::NAN), 0.0);
        assert_eq!((PINNA_NOTCH_CENTER_HZ, PINNA_NOTCH_Q), (4_800.0, 1.4));
    }
}
