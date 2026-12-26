/// Computes the peak human saccadic angular velocity in degrees/second using
/// Bahill's main-sequence saturating exponential.
#[must_use]
pub fn saccade_peak_angular_velocity_deg_s(amplitude_deg: f32) -> f32 {
    if !amplitude_deg.is_finite() || amplitude_deg <= 0.0 {
        return 0.0;
    }
    let amplitude = amplitude_deg.clamp(0.0, 90.0);
    750.0 * (1.0 - (-amplitude / 16.0).exp())
}

/// Evaluates a normalized minimum-jerk saccade trajectory in `[0, 1]`.
#[must_use]
pub fn minimum_jerk_saccade_progress(phase: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    let phase = phase.clamp(0.0, 1.0);
    phase * phase * phase * (10.0 + phase * (-15.0 + 6.0 * phase))
}

/// Estimates pupil diameter in millimeters from adapting luminance in `cd/m²`
/// with the Stanley–Davies / Watson–Yellott light-response approximation.
/// The result is clamped to the physiological range `1.8..=8.0 mm`.
#[must_use]
pub fn pupil_diameter_mm(luminance_cd_m2: f32) -> f32 {
    if !luminance_cd_m2.is_finite() || luminance_cd_m2 <= 0.0 {
        return 7.75;
    }
    let corneal_flux_density = (luminance_cd_m2 * 10.0).clamp(1e-4, 1e6);
    let response = (corneal_flux_density / 846.0).powf(0.41);
    (7.75 - 5.75 * response / (response + 2.0)).clamp(1.8, 8.0)
}
