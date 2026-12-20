//! Deterministic wave/curl texture for authored hair curves.
use super::*;

/// Applies deterministic wave and curl offsets along a transported frame.
pub(super) fn apply_texture(
    base: &[Vec3],
    parameters: &HairParameters,
    recipe: &Recipe,
    seed: u32,
    start_s: f32,
) -> Vec<Vec3> {
    let wave_amp = recipe.wave_amp + parameters.wave_amplitude_m;
    let wave_freq = recipe.wave_freq + parameters.wave_frequency;
    let curl = (recipe.curl + parameters.curl_tightness).clamp(0.0, 1.0);
    if wave_amp <= 1e-6 && curl <= 1e-6 {
        return base.to_vec();
    }
    let radius = parameters.curl_radius_m;
    let turns = 3.0 + 22.0 * curl;
    let phase0 = hash_stream(seed, 0xA5A5, 0) * TAU;
    let phase1 = hash_stream(seed, 0x5A5A, 1) * TAU;
    let mut s = 0.0f32;
    let mut out = base.to_vec();
    for i in 0..base.len() {
        if i > 0 {
            s += base[i].distance(base[i - 1]);
        }
        let ramp = smoothstep((s - start_s) / 0.035);
        if ramp <= 0.0 {
            continue;
        }
        let tangent = if i == 0 {
            base[1] - base[0]
        } else if i == base.len() - 1 {
            base[i] - base[i - 1]
        } else {
            base[i + 1] - base[i - 1]
        };
        let t = tangent.normalize_or_zero();
        let mut e1 = t.cross(Vec3::Y);
        if e1.length_squared() < 1e-4 {
            e1 = Vec3::X;
        }
        e1 = e1.normalize();
        let mut e2 = t.cross(e1).normalize_or_zero();
        let mut offset = Vec3::ZERO;
        if wave_amp > 1e-6 && wave_freq > 1e-6 {
            // Neighbouring soft locks share a wave at a given height.
            // A fixed lateral axis avoids a phase flip at vertical tangents.
            let angle = if parameters.style == Hairstyle::SoftWaves {
                e1 = (Vec3::X - t * t.x).normalize_or_zero();
                e2 = t.cross(e1);
                let lock = base[0].x * 38.0 + base[0].z * 26.0;
                let depth = HEAD_CENTER.y - base[i].y;
                let drift = (depth * 16.0 + lock).sin();
                let roll = 0.38 * (lock + 9.0 * depth).sin();
                e1 = e1 * roll.cos() + e2 * roll.sin();
                e2 = t.cross(e1);
                TAU * wave_freq * depth * (1.0 + 0.052 * lock.sin())
                    + 0.62 * lock
                    + 0.43 * drift
                    + 0.12 * phase0
            } else {
                TAU * wave_freq * s + phase0
            };
            offset += e1 * (wave_amp * angle.sin())
                + e2 * (wave_amp * 0.20 * (0.5 * angle + phase1).sin());
        }
        if curl > 1e-6 {
            let angle = TAU * turns * s + phase0;
            offset += (e1 * angle.cos() + e2 * angle.sin()) * radius;
        }
        out[i] = base[i] + offset * ramp;
    }
    out
}
