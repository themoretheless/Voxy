//! CPU reference mirror of the shared photoreal hair BSDF in `hair_bsdf.wgsl`.
//!
//! The scalar components delegate to the existing physical reference
//! functions (`voxy_render` Marschner/d'Eon azimuthal N, melanin `sigma_a`,
//! Zinke dual scattering, and `female_hair` Marschner longitudinal lobes and
//! elliptical glint) so the shader and the Rust references cannot drift. The
//! assembled BSDF mirrors the WGSL operation order; GPU consistency tests
//! evaluate the shader and compare it against these functions.
use glam::Vec3;

#[allow(clippy::approx_constant)]
pub const HAIR_PI: f32 = 3.14159265;
#[allow(clippy::approx_constant)]
pub const HAIR_TWO_PI: f32 = 6.2831853;
pub const HAIR_SQRT_2PI: f32 = 2.5066283;

pub const HAIR_IOR: f32 = 1.55;
pub const HAIR_F0: f32 = 0.0456;
pub const HAIR_CUTICLE_TILT: f32 = -0.052;
pub const HAIR_LONG_ROUGHNESS: f32 = 0.105;
pub const HAIR_AZ_ROUGHNESS: f32 = 0.20;
pub const HAIR_ASPECT_RATIO: f32 = 0.84;

pub const HAIR_CUTICLE_PATH_MM: f32 = 0.012;
pub const HAIR_TRT_PATH_MM: f32 = 0.26;

/// Task-173 pigment contract: canonical linear fibre colour at the reference
/// eumelanin/pheomelanin fractions.
pub const HAIR_CANONICAL: [f32; 3] = [0.055, 0.022, 0.009];
pub const HAIR_SIGMA_E: [f32; 3] = [2.6, 3.4, 3.9];
pub const HAIR_SIGMA_P: [f32; 3] = [0.2, 2.0, 3.2];
pub const HAIR_REF_EUMELANIN: f32 = 0.8;
pub const HAIR_REF_PHEOMELANIN: f32 = 0.2;

pub const HAIR_EUMELANIN_CONC: f32 = 10.0;
pub const HAIR_PHEOMELANIN_CONC: f32 = 5.0;

pub const HAIR_R_GAIN: f32 = 2.2;
pub const HAIR_TT_GAIN: f32 = 1.35;
pub const HAIR_TRT_GAIN: f32 = 5.5;
pub const HAIR_DIFFUSE_GAIN: f32 = 0.28;
pub const HAIR_AMBIENT_GAIN: f32 = 0.70;
pub const HAIR_MS_GAIN: f32 = 0.50;
pub const HAIR_KEY_RADIANCE: [f32; 3] = [2.50, 2.38, 2.22];

pub const HAIR_DUAL_FORWARD: f32 = 0.82;
pub const HAIR_DUAL_DENSITY: f32 = 0.75;
pub const HAIR_DUAL_DEPTH: f32 = 6.0;

pub const HAIR_SHOULDER_START: f32 = 0.42;
pub const HAIR_SHOULDER_RANGE: f32 = 0.38;

pub fn unit(v: [f32; 3]) -> [f32; 3] {
    let v = Vec3::from_array(v);
    let s = v.dot(v).max(1e-12).sqrt().recip();
    (v * s).to_array()
}

pub fn hash31(p: [f32; 3]) -> f32 {
    let fract = |x: f32| x - x.floor();
    let mut q = Vec3::from_array(p) * 0.1031;
    q = q.map(fract);
    let yzx = Vec3::new(q.y, q.z, q.x) + Vec3::splat(33.33);
    q += Vec3::splat(q.dot(yzx));
    fract((q.x + q.y) * q.z)
}

/// Linear fibre colour produced by the task-173 pigment contract. Mirrors
/// `HairParameters::pigment_rgb` for validation of the inversion.
#[must_use]
pub fn pigment_contract_colour(eumelanin: f32, pheomelanin: f32, gray: f32) -> [f32; 3] {
    let e = Vec3::from_array(HAIR_SIGMA_E);
    let p = Vec3::from_array(HAIR_SIGMA_P);
    let raw0 = (-(HAIR_REF_EUMELANIN * e + HAIR_REF_PHEOMELANIN * p)).exp();
    let raw = (-(eumelanin * e + pheomelanin * p)).exp();
    let canonical = Vec3::from_array(HAIR_CANONICAL);
    let rgb = canonical * raw / raw0;
    let gray_mix = (0.85 * gray).clamp(0.0, 1.0);
    rgb.lerp(Vec3::new(0.20, 0.20, 0.21), gray_mix).to_array()
}

/// Inverts the pigment contract to normalised `[eumelanin, pheomelanin]`
/// fractions in `[0, 1]`. See `hair_pigment_from_colour` in the WGSL.
#[must_use]
pub fn pigment_from_fibre_colour(colour: [f32; 3]) -> [f32; 2] {
    let c = Vec3::from_array(colour).clamp(Vec3::splat(0.0001), Vec3::splat(1.0));
    let e = Vec3::from_array(HAIR_SIGMA_E);
    let p = Vec3::from_array(HAIR_SIGMA_P);
    let raw0 = (-(HAIR_REF_EUMELANIN * e + HAIR_REF_PHEOMELANIN * p)).exp();
    let scale = Vec3::from_array(HAIR_CANONICAL) / raw0;
    let d = -(c / scale)
        .clamp(Vec3::splat(1e-4), Vec3::splat(1e4))
        .map(f32::ln);
    let p_est = (d.y - (3.4 / 2.6) * d.x) / (2.0 - 3.4 * 0.2 / 2.6);
    let e_est = (d.x - 0.2 * p_est) / 2.6;
    [e_est.clamp(0.0, 1.0), p_est.clamp(0.0, 1.0)]
}

/// d'Eon melanin absorption `sigma_a` (mm^-1) via the `voxy_render` reference.
#[must_use]
pub fn melanin_sigma_a(eumelanin: f32, pheomelanin: f32) -> [f32; 3] {
    voxy_render::hair_melanin_absorption_sigma_a(eumelanin, pheomelanin)
}

/// Marschner longitudinal lobes via the `female_hair` reference.
#[must_use]
pub fn longitudinal_lobes(theta_h: f32, cuticle_tilt: f32, beta: f32) -> [f32; 3] {
    crate::female_hair::marschner_longitudinal_lobes(theta_h, cuticle_tilt, beta)
}

/// Marschner/d'Eon azimuthal distributions via the `voxy_render` reference.
#[must_use]
pub fn azimuthal_n(cos_half_dphi: f32, roughness_azimuthal: f32) -> [f32; 3] {
    if !cos_half_dphi.is_finite() || !roughness_azimuthal.is_finite() {
        return [0.0; 3];
    }
    voxy_render::marschner_azimuthal_scattering_n(cos_half_dphi, roughness_azimuthal)
}

#[must_use]
pub fn fresnel(cos_theta: f32) -> f32 {
    let c = cos_theta.clamp(0.0, 1.0);
    let m = 1.0 - c;
    let m2 = m * m;
    HAIR_F0 + (1.0 - HAIR_F0) * (m2 * m2 * m)
}

/// Elliptical-fibre glint via the `female_hair` reference.
#[must_use]
pub fn eccentricity_glint(phi_rad: f32, aspect_ratio: f32) -> f32 {
    crate::female_hair::elliptical_fiber_eccentricity_glint(phi_rad, aspect_ratio)
}

/// Zinke dual-scattering attenuation via the `voxy_render` reference.
#[must_use]
pub fn dual_scattering(forward_scatter: f32, strand_density: f32, optical_depth: f32) -> f32 {
    voxy_render::dual_scattering_hair_attenuation(forward_scatter, strand_density, optical_depth)
}

#[must_use]
pub fn kajiya_diffuse(cos_theta_i: f32) -> f32 {
    0.25 + 0.75 * cos_theta_i.clamp(0.0, 1.0)
}

#[must_use]
pub fn tone_shoulder(rgb: [f32; 3]) -> [f32; 3] {
    let x = Vec3::from_array(rgb).max(Vec3::ZERO);
    let start = Vec3::splat(HAIR_SHOULDER_START);
    let range = Vec3::splat(HAIR_SHOULDER_RANGE);
    let over = (x - start).max(Vec3::ZERO);
    let rolled = x.min(start) + range * (Vec3::ONE - (-over / range).exp());
    rolled.clamp(Vec3::ZERO, Vec3::splat(0.98)).to_array()
}

fn gaussian(x: f32, center: f32, width: f32) -> f32 {
    let w = width.max(0.0001);
    let d = (x - center) / w;
    (-0.5 * d * d).exp() / (w * HAIR_SQRT_2PI)
}

fn longitudinal_peaks(theta_h: f32, tilt: f32, beta: f32) -> [f32; 3] {
    let b = beta.clamp(0.02, 0.5);
    [
        gaussian(theta_h, 2.0 * tilt, b),
        gaussian(theta_h, -tilt, 0.5 * b),
        gaussian(theta_h, -3.0 * tilt, 2.0 * b),
    ]
}

/// Mirrors `hair_bsdf_eval` in `hair_bsdf.wgsl` for finite inputs.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "mirrors the explicit WGSL BSDF parameters and operation order"
)]
pub fn bsdf_eval(
    tangent: [f32; 3],
    normal: [f32; 3],
    light: [f32; 3],
    view: [f32; 3],
    fibre_colour: [f32; 3],
    exposure: f32,
    cuticle_tilt: f32,
    long_roughness: f32,
    az_roughness: f32,
    aspect_ratio: f32,
) -> [f32; 3] {
    let t = Vec3::from_array(unit(tangent));
    let n = Vec3::from_array(unit(normal));
    let l = Vec3::from_array(unit(light));
    let v = Vec3::from_array(unit(view));
    let tint = Vec3::from_array(fibre_colour).clamp(Vec3::splat(0.0001), Vec3::splat(1.0));
    let ao = exposure.clamp(0.0, 1.0);

    let sin_theta_i = t.dot(l).clamp(-1.0, 0.9995);
    let sin_theta_o = t.dot(v).clamp(-1.0, 0.9995);
    let cos_theta_i = (1.0 - sin_theta_i * sin_theta_i).max(0.0).sqrt();
    let theta_i = sin_theta_i.asin();
    let theta_o = sin_theta_o.asin();
    let theta_h = 0.5 * (theta_i + theta_o);

    let beta_l = long_roughness.clamp(0.02, 0.5);
    let beta_n = az_roughness.clamp(0.05, 1.0);

    let lobes = Vec3::from_array(longitudinal_peaks(theta_h, cuticle_tilt, beta_l));
    let lobe_peaks = Vec3::new(beta_l, 0.5 * beta_l, 2.0 * beta_l) * HAIR_SQRT_2PI;
    let ml = lobes * lobe_peaks;

    let l_perp = l - t * sin_theta_i;
    let v_perp = v - t * sin_theta_o;
    let l_len = l_perp.length();
    let v_len = v_perp.length();
    let cos_dphi = l_perp.dot(v_perp) / (l_len * v_len).max(1e-6);
    let cos_half = (0.5 * (1.0 + cos_dphi)).clamp(0.0, 1.0).sqrt();
    let az = Vec3::from_array(azimuthal_n(cos_half, beta_n));
    let az_peak = 1.0 / (beta_n * HAIR_SQRT_2PI);
    let an = Vec3::new(az.x / 0.25, az.y / az_peak, az.z / az_peak);

    let fresnel = fresnel(cos_theta_i);
    let one_minus_f = 1.0 - fresnel;

    let h_perp_raw = l_perp / l_len.max(1e-6) + v_perp / v_len.max(1e-6);
    let h_perp_len = h_perp_raw.length();
    let t_cross_n = t.cross(n);
    let fallback = Vec3::from_array(unit(t.cross(Vec3::new(0.31, 0.57, 0.76)).to_array()));
    let b = Vec3::from_array(unit(if t_cross_n.dot(t_cross_n) > 1e-8 {
        t_cross_n.to_array()
    } else {
        fallback.to_array()
    }));
    let mut phi_h = 0.0;
    if h_perp_len > 1e-5 {
        let h_perp = h_perp_raw / h_perp_len;
        phi_h = b.dot(h_perp).atan2(n.dot(h_perp));
    }
    let glint = eccentricity_glint(phi_h, aspect_ratio);
    let glint_r = 1.0 + 0.35 * (glint - 1.0);

    let pigment = pigment_from_fibre_colour(tint.to_array());
    let sigma_a = Vec3::from_array(melanin_sigma_a(
        pigment[0] * HAIR_EUMELANIN_CONC,
        pigment[1] * HAIR_PHEOMELANIN_CONC,
    ));
    let cuticle_filter = (-sigma_a * HAIR_CUTICLE_PATH_MM).exp();
    let trt_filter = (-sigma_a * HAIR_TRT_PATH_MM).exp();

    let dual_depth = HAIR_DUAL_DEPTH * (1.2 - 0.5 * ao);
    let t_f = dual_scattering(HAIR_DUAL_FORWARD, HAIR_DUAL_DENSITY, dual_depth);
    let bundle = 1.0 + 0.55 * (t_f - 1.0);

    let r_col = cuticle_filter * glint_r;
    let tt_col = tint * cuticle_filter;
    let trt_col = trt_filter;

    let r_lobe = ml.x * an.x * fresnel * r_col;
    let tt_lobe = ml.y * an.y * one_minus_f * one_minus_f * tt_col * bundle;
    let trt_lobe = ml.z * an.z * fresnel * one_minus_f * one_minus_f * trt_col * glint;

    let key = Vec3::from_array(HAIR_KEY_RADIANCE);
    let direct = key
        * cos_theta_i
        * (r_lobe * HAIR_R_GAIN + tt_lobe * HAIR_TT_GAIN + trt_lobe * HAIR_TRT_GAIN);

    let kajiya = kajiya_diffuse(cos_theta_i);
    let direct_diffuse = tint * key * HAIR_DIFFUSE_GAIN * kajiya;

    let sky = Vec3::new(0.10, 0.11, 0.13).lerp(
        Vec3::new(0.46, 0.52, 0.62),
        (0.5 + 0.5 * n.y).clamp(0.0, 1.0),
    );
    let ambient = tint * sky * HAIR_AMBIENT_GAIN;
    let multiple = (tint * 0.75 + Vec3::splat(0.02)) * sky * (1.0 - t_f) * HAIR_MS_GAIN;

    let total = (direct + direct_diffuse + ambient + multiple) * ao;
    total.max(Vec3::ZERO).to_array()
}

/// Mirrors `hair_shade` in `hair_bsdf.wgsl` (per-fibre variation + shoulder).
#[must_use]
pub fn shade(
    tangent: [f32; 3],
    normal: [f32; 3],
    light: [f32; 3],
    view: [f32; 3],
    fibre_colour: [f32; 3],
    exposure: f32,
    arc: f32,
) -> [f32; 3] {
    let c = Vec3::from_array(fibre_colour).clamp(Vec3::splat(0.0001), Vec3::splat(1.0));
    let seed = Vec3::new(c.x * 17.31, c.y * 29.73, c.z * 43.19)
        + Vec3::new(arc * 3.7, arc * 5.3, arc * 7.1);
    let h1 = hash31((seed + Vec3::new(1.3, 2.7, 4.1)).to_array());
    let h2 = hash31((seed + Vec3::new(5.9, 8.3, 2.1)).to_array());
    let h3 = hash31((seed + Vec3::new(9.7, 3.1, 6.5)).to_array());
    let h4 = hash31((seed + Vec3::new(7.1, 11.3, 0.9)).to_array());
    let tilt = HAIR_CUTICLE_TILT
        * (0.72 + 0.56 * h1)
        * (1.0 + 0.22 * (arc * 9.0 + h2 * HAIR_TWO_PI).sin());
    let long_roughness = HAIR_LONG_ROUGHNESS * (0.82 + 0.36 * h3);
    let az_roughness = HAIR_AZ_ROUGHNESS * (0.85 + 0.30 * h4);
    let aspect = (HAIR_ASPECT_RATIO + 0.07 * (h2 - 0.5)).clamp(0.72, 0.95);
    let radiance = bsdf_eval(
        tangent,
        normal,
        light,
        view,
        c.to_array(),
        exposure,
        tilt,
        long_roughness,
        az_roughness,
        aspect,
    );
    tone_shoulder(radiance)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec3(v: [f32; 3]) -> Vec3 {
        Vec3::from_array(v)
    }

    #[test]
    fn pigment_inversion_recovers_published_presets() {
        // (name, eumelanin, pheomelanin, gray, expected inverted E, P, tolerance)
        let presets = [
            ("default-brown", 0.80, 0.20, 0.0, 0.80, 0.20, 2e-3),
            ("jet-black", 0.97, 0.05, 0.0, 0.97, 0.05, 2e-2),
            ("chestnut", 0.62, 0.42, 0.0, 0.62, 0.42, 2e-2),
            ("copper-red", 0.28, 0.85, 0.0, 0.28, 0.85, 2e-2),
            ("honey-blonde", 0.25, 0.42, 0.0, 0.25, 0.42, 2e-2),
            ("ash-blonde", 0.16, 0.10, 0.0, 0.16, 0.10, 2e-2),
        ];
        for (name, e, p, gray, expect_e, expect_p, tol) in presets {
            let colour = pigment_contract_colour(e, p, gray);
            let [got_e, got_p] = pigment_from_fibre_colour(colour);
            assert!(
                (got_e - expect_e).abs() < tol && (got_p - expect_p).abs() < tol,
                "{name}: colour {colour:?} -> E {got_e} P {got_p}, expected {expect_e} {expect_p}"
            );
        }
        // Shade multipliers from the canonical groom stay within pigment bounds.
        for shade in [0.8, 0.84, 0.88, 0.92, 0.96, 1.0, 1.04] {
            let c = vec3(HAIR_CANONICAL) * shade;
            let [e, p] = pigment_from_fibre_colour(c.to_array());
            assert!((0.6..=1.0).contains(&e), "shade {shade}: E {e}");
            assert!((0.0..=0.4).contains(&p), "shade {shade}: P {p}");
        }
        // Any neutral/grey fibre colour clamps to a valid pigment pair.
        for colour in [[0.2, 0.2, 0.21], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]] {
            let [e, p] = pigment_from_fibre_colour(colour);
            assert!(e.is_finite() && p.is_finite());
            assert!((0.0..=1.0).contains(&e) && (0.0..=1.0).contains(&p));
        }
    }

    #[test]
    fn melanin_absorption_matches_reference_and_spectral_order() {
        for (eu, ph) in [(0.0, 0.0), (1.0, 0.5), (8.0, 1.0), (2.8, 4.25), (10.0, 0.0)] {
            let expected = voxy_render::hair_melanin_absorption_sigma_a(eu, ph);
            let actual = melanin_sigma_a(eu, ph);
            for c in 0..3 {
                assert!((expected[c] - actual[c]).abs() < 1e-6);
            }
            if eu > 0.0 {
                assert!(actual[0] <= actual[1] && actual[1] <= actual[2]);
            }
        }
        // More eumelanin darkens all channels; pheomelanin keeps red brighter
        // relative to blue than eumelanin does.
        let light = melanin_sigma_a(1.0, 0.0);
        let dark = melanin_sigma_a(10.0, 0.0);
        assert!(dark[0] > light[0] && dark[2] > light[2]);
        let eu_col = melanin_sigma_a(5.0, 0.0);
        let ph_col = melanin_sigma_a(0.0, 5.0);
        assert!(ph_col[2] / ph_col[0] > eu_col[2] / eu_col[0]);
    }

    #[test]
    fn longitudinal_and_azimuthal_lobes_match_cpu_references() {
        for tilt in [-0.052, -0.03, 0.0, 0.04] {
            for beta in [0.05, 0.155, 0.3, 0.5] {
                for step in -20..=20 {
                    let theta_h = step as f32 * 0.05;
                    let expected =
                        crate::female_hair::marschner_longitudinal_lobes(theta_h, tilt, beta);
                    let actual = longitudinal_lobes(theta_h, tilt, beta);
                    for lobe in 0..3 {
                        assert!(
                            (expected[lobe] - actual[lobe]).abs() < 1e-6,
                            "tilt {tilt} beta {beta} theta {theta_h}: {expected:?} vs {actual:?}"
                        );
                    }
                }
            }
        }
        // Peak ordering: each lobe peaks at its own centre (R at 2*alpha,
        // TT at -alpha, TRT at -3*alpha); R at its centre dominates the R lobe.
        let alpha = HAIR_CUTICLE_TILT;
        let r = longitudinal_lobes(2.0 * alpha, alpha, 0.155);
        let tt = longitudinal_lobes(-alpha, alpha, 0.155);
        let trt = longitudinal_lobes(-3.0 * alpha, alpha, 0.155);
        let off = 0.2;
        assert!(r[0] > longitudinal_lobes(2.0 * alpha + off, alpha, 0.155)[0]);
        assert!(tt[1] > longitudinal_lobes(-alpha + off, alpha, 0.155)[1]);
        assert!(trt[2] > longitudinal_lobes(-3.0 * alpha + off, alpha, 0.155)[2]);
        // R and TT peaks are separated; TRT peaks on the far side of TT.
        assert!(r[0] > longitudinal_lobes(-alpha, alpha, 0.155)[0]);
        assert!(trt[2] > longitudinal_lobes(-alpha, alpha, 0.155)[2]);
        // TT is the narrowest lobe and TRT the broadest.
        let off = 0.05;
        let r_off = longitudinal_lobes(2.0 * alpha + off, alpha, 0.155)[0];
        let tt_off = longitudinal_lobes(-alpha + off, alpha, 0.155)[1];
        let trt_off = longitudinal_lobes(-3.0 * alpha + off, alpha, 0.155)[2];
        assert!(tt_off / tt[1] < r_off / r[0] && r_off / r[0] < trt_off / trt[2]);

        for beta in [0.05, 0.235, 0.6, 1.0] {
            for step in 0..=64 {
                let c = -1.0 + step as f32 / 32.0;
                let expected = voxy_render::marschner_azimuthal_scattering_n(c, beta);
                let actual = azimuthal_n(c, beta);
                for lobe in 0..3 {
                    assert!((expected[lobe] - actual[lobe]).abs() < 1e-5);
                }
            }
            // R peaks at c = 1 (Delta phi = 0), TT at c = 0 (backscatter),
            // TRT at |c| = 0.5 (Delta phi ~ 120 deg).
            assert!(azimuthal_n(1.0, beta)[0] >= azimuthal_n(0.0, beta)[0]);
            assert!(azimuthal_n(0.0, beta)[1] >= azimuthal_n(1.0, beta)[1]);
            assert!(azimuthal_n(0.5, beta)[2] >= azimuthal_n(0.0, beta)[2]);
        }
    }

    #[test]
    fn glint_dual_scattering_and_fresnel_match_references() {
        for ratio in [0.55, 0.7, 0.84, 0.95, 1.0] {
            for step in -16..=16 {
                let phi = step as f32 * 0.125;
                let expected = crate::female_hair::elliptical_fiber_eccentricity_glint(phi, ratio);
                let actual = eccentricity_glint(phi, ratio);
                assert!((expected - actual).abs() < 1e-6);
            }
        }
        // Elliptical fibre glints at phi = 0 and is neutral for a round fibre.
        assert!(eccentricity_glint(0.0, 0.84) > eccentricity_glint(0.0, 1.0));
        assert!((eccentricity_glint(0.0, 1.0) - 1.0).abs() < 1e-6);
        assert!((eccentricity_glint(std::f32::consts::FRAC_PI_4, 0.84) - 1.0).abs() < 1e-5);

        for (a_f, density, depth) in [
            (0.82, 0.75, 0.0),
            (0.82, 0.75, 1.0),
            (0.82, 0.75, 3.15),
            (0.82, 0.75, 10.0),
            (0.5, 1.2, 4.0),
            (0.0, 1.0, 4.0),
        ] {
            let expected = voxy_render::dual_scattering_hair_attenuation(a_f, density, depth);
            let actual = dual_scattering(a_f, density, depth);
            assert!((expected - actual).abs() < 1e-6);
        }
        assert_eq!(dual_scattering(0.82, 0.75, 0.0), 1.0);
        let shallow = dual_scattering(0.82, 0.75, 1.0);
        let deep = dual_scattering(0.82, 0.75, 10.0);
        assert!(shallow > deep && deep >= 0.0);

        // Fresnel: F0 at normal incidence, monotone to 1 as incidence grazes.
        assert!((fresnel(1.0) - HAIR_F0).abs() < 1e-6);
        assert!(fresnel(0.0) > 0.99);
        let mut prior = 0.0;
        for step in 0..=20 {
            // Iterate from normal incidence (c = 1) toward grazing (c = 0).
            let c = 1.0 - step as f32 / 20.0;
            let f = fresnel(c);
            assert!((0.0..=1.0).contains(&f) && f >= prior - 1e-6);
            prior = f;
        }
    }

    #[test]
    fn assembled_shading_orders_pigment_geometry_and_exposure() {
        let light = [-0.4, 0.7, 0.6];
        let view = [0.0, 0.0, 1.0];
        let normal = [0.0, 0.0, 1.0];
        // A strand perpendicular to the half vector receives the R-lobe sheen.
        let tangent = [1.0, 0.2, 0.0];
        let presets = [
            ("jet-black", 0.97, 0.05, 0.0),
            ("default-brown", 0.80, 0.20, 0.0),
            ("honey-blonde", 0.25, 0.42, 0.0),
            ("ash-blonde", 0.16, 0.10, 0.0),
        ];
        let mut luma = Vec::new();
        for (name, e, p, gray) in presets {
            let colour = pigment_contract_colour(e, p, gray);
            let out = shade(tangent, normal, light, view, colour, 1.0, 0.5);
            assert!(
                out.iter()
                    .all(|c| c.is_finite() && (0.0..=0.98).contains(c)),
                "{name}: {out:?}"
            );
            luma.push((name, 0.2126 * out[0] + 0.7152 * out[1] + 0.0722 * out[2]));
        }
        // Brighter pigments stay brighter in the assembled response.
        assert!(
            luma[3].1 > luma[2].1 && luma[2].1 > luma[1].1 && luma[1].1 > luma[0].1,
            "{luma:?}"
        );

        // Red hair keeps a larger red/green ratio than brown under diffuse +
        // ambient dominated geometry (vertical strand, light from above-front).
        let red = pigment_contract_colour(0.28, 0.85, 0.0);
        let brown = pigment_contract_colour(0.80, 0.20, 0.0);
        let vertical = [0.0, -1.0, 0.0];
        let red_out = shade(vertical, normal, light, view, red, 1.0, 0.5);
        let brown_out = shade(vertical, normal, light, view, brown, 1.0, 0.5);
        assert!(red_out[0] / red_out[1] > 1.15 * brown_out[0] / brown_out[1]);

        // Exposure/AO scales the response monotonically and zero exposure is black.
        let colour = pigment_contract_colour(0.8, 0.2, 0.0);
        let dark = shade(tangent, normal, light, view, colour, 0.25, 0.5);
        let mid = shade(tangent, normal, light, view, colour, 0.6, 0.5);
        let full = shade(tangent, normal, light, view, colour, 1.0, 0.5);
        assert!(dark.iter().sum::<f32>() < mid.iter().sum::<f32>());
        assert!(mid.iter().sum::<f32>() < full.iter().sum::<f32>());
        assert_eq!(
            shade(tangent, normal, light, view, colour, 0.0, 0.5),
            [0.0; 3]
        );

        // Deterministic and within bounds across a sweep of geometries and
        // highlight-heavy orientations (no plastic white clipping).
        let mut peak: f32 = 0.0;
        for t in -4..=4 {
            for n in -2..=2 {
                for arc in [0.0, 0.33, 0.75, 1.0] {
                    let out = shade(
                        [t as f32 * 0.25, 1.0 - 0.1 * n as f32, 0.2],
                        [n as f32 * 0.3, 0.2, 1.0],
                        light,
                        view,
                        colour,
                        if (t + n) % 2 == 0 { 1.0 } else { 0.7 },
                        arc,
                    );
                    assert!(
                        out.iter()
                            .all(|c| c.is_finite() && (0.0..=0.98).contains(c))
                    );
                    peak = peak.max(out.iter().copied().fold(0.0, f32::max));
                    let again = shade(
                        [t as f32 * 0.25, 1.0 - 0.1 * n as f32, 0.2],
                        [n as f32 * 0.3, 0.2, 1.0],
                        light,
                        view,
                        colour,
                        if (t + n) % 2 == 0 { 1.0 } else { 0.7 },
                        arc,
                    );
                    assert_eq!(out, again);
                }
            }
        }
        assert!(peak > 0.08, "BSDF must produce a visible response: {peak}");
        assert!(
            peak < 0.98,
            "soft shoulder must keep highlights off white: {peak}"
        );
    }

    #[test]
    fn component_profiles_and_shoulder_are_bounded() {
        // Kajiya-Kay response: 1.0 perpendicular to the light, 0.25 along it.
        assert!((kajiya_diffuse(1.0) - 1.0).abs() < 1e-6);
        assert!((kajiya_diffuse(0.0) - 0.25).abs() < 1e-6);
        // Soft shoulder is identity below the start, monotone, and asymptotic.
        for v in [0.0, 0.1, 0.42, 0.6, 1.0, 2.0, 10.0, 1e4] {
            let out = tone_shoulder([v, v, v]);
            assert!(
                out.iter()
                    .all(|c| c.is_finite() && (0.0..=0.98).contains(c))
            );
        }
        assert_eq!(tone_shoulder([0.2, 0.3, 0.42]), [0.2, 0.3, 0.42]);
        assert!(tone_shoulder([0.6, 0.6, 0.6])[0] < 0.6);
        assert!(tone_shoulder([1.0, 1.0, 1.0])[0] < 1.0);
        assert!(tone_shoulder([10.0, 10.0, 10.0])[0] <= 0.98);
        // Hash stays in [0, 1) and changes with the fibre seed.
        for i in 0..64 {
            let h = hash31([i as f32 * 0.37, i as f32 * 0.81 + 0.3, 0.5]);
            assert!((0.0..=1.0).contains(&h));
        }
        assert_ne!(hash31([0.1, 0.2, 0.3]), hash31([0.3, 0.2, 0.1]));
        // Unit normalisation is safe for degenerate inputs.
        let degenerate = bsdf_eval(
            [0.0; 3],
            [0.0; 3],
            [0.0; 3],
            [0.0; 3],
            [0.055, 0.022, 0.009],
            1.0,
            -0.052,
            0.155,
            0.235,
            0.84,
        );
        assert!(degenerate.iter().all(|c| c.is_finite()));
    }

    /// Evaluates the real WGSL module on the GPU and compares it against this
    /// Rust mirror. Skips when no GPU adapter is available.
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "single table-driven GPU probe for every BSDF component"
    )]
    fn wgsl_bsdf_matches_cpu_reference_on_gpu() {
        use std::fmt::Write as _;
        use wgpu::util::DeviceExt;
        struct Probe {
            source: String,
            expected: Vec<f32>,
            sources: Vec<String>,
        }
        impl Probe {
            fn new() -> Self {
                Self {
                    source: String::new(),
                    expected: Vec::new(),
                    sources: Vec::new(),
                }
            }
            fn scalar(&mut self, wgsl: &str, cpu: f32, tol: f32) {
                let index = self.expected.len() / 2;
                let _ = writeln!(self.source, "out[{index}]=f32({wgsl});");
                self.sources.push(wgsl.to_owned());
                self.expected.push(cpu);
                self.expected.push(tol);
            }
            fn vector(&mut self, wgsl: &str, cpu: [f32; 3], tol: f32) {
                for c in 0..3 {
                    let index = self.expected.len() / 2;
                    let _ = writeln!(self.source, "out[{index}]=({wgsl})[{c}];");
                    self.sources.push(wgsl.to_owned());
                    self.expected.push(cpu[c]);
                    self.expected.push(tol);
                }
            }
        }
        let mut probe = Probe::new();

        for (e, p) in [
            (0.8, 0.2),
            (0.97, 0.05),
            (0.28, 0.85),
            (0.16, 0.10),
            (0.25, 0.42),
            (0.5, 0.15),
        ] {
            let colour = pigment_contract_colour(e, p, 0.0);
            let v = format!(
                "hair_pigment_from_colour(vec3<f32>({:.6},{:.6},{:.6}))",
                colour[0], colour[1], colour[2]
            );
            let cpu = pigment_from_fibre_colour(colour);
            probe.scalar(&format!("{v}.x"), cpu[0], 5e-4);
            probe.scalar(&format!("{v}.y"), cpu[1], 5e-4);
        }
        for (eu, ph) in [(4.8, 1.0), (9.7, 0.25), (2.8, 4.25), (0.0, 0.0)] {
            let v = format!("hair_melanin_sigma_a({eu},{ph})");
            probe.vector(&v, melanin_sigma_a(eu, ph), 5e-5);
        }
        for (theta_h, tilt, beta) in [
            (-0.104, -0.052, 0.155),
            (0.052, -0.052, 0.155),
            (0.156, -0.052, 0.155),
            (0.37, -0.04, 0.08),
            (-0.5, 0.03, 0.4),
        ] {
            let v = format!("hair_longitudinal_lobes({theta_h},{tilt},{beta})");
            probe.vector(&v, longitudinal_lobes(theta_h, tilt, beta), 2e-5);
        }
        for (c, beta) in [
            (0.0, 0.235),
            (0.25, 0.235),
            (0.5, 0.235),
            (1.0, 0.235),
            (0.7, 0.08),
            (0.3, 0.7),
        ] {
            let v = format!("hair_azimuthal_n({c},{beta})");
            probe.vector(&v, azimuthal_n(c, beta), 2e-5);
        }
        for c in [0.0, 0.25, 0.5, 0.75, 0.95, 1.0] {
            let v = format!("hair_fresnel({c})");
            probe.scalar(&v, fresnel(c), 2e-6);
        }
        for (phi, ratio) in [
            (0.0, 0.84),
            (0.4, 0.84),
            (0.785, 0.84),
            (1.2, 0.7),
            (0.0, 1.0),
        ] {
            let v = format!("hair_eccentricity_glint({phi},{ratio})");
            probe.scalar(&v, eccentricity_glint(phi, ratio), 2e-5);
        }
        for (a_f, density, depth) in [
            (0.82, 0.75, 3.15),
            (0.82, 0.75, 1.0),
            (0.82, 0.75, 9.0),
            (0.5, 1.2, 4.0),
        ] {
            let v = format!("hair_dual_scattering({a_f},{density},{depth})");
            probe.scalar(&v, dual_scattering(a_f, density, depth), 5e-5);
        }
        for v in [0.0, 0.25, 0.5, 1.0, 2.0, 5.0] {
            let expr = format!("hair_tone_shoulder(vec3<f32>({v}))");
            probe.vector(&expr, tone_shoulder([v, v, v]), 2e-5);
        }

        // Assembled BSDF at explicit fibre parameters and per-fibre variation.
        let geo = [
            (
                [1.0, 0.2, 0.0],
                [0.0, 0.0, 1.0],
                1.0,
                -0.052,
                0.155,
                0.235,
                0.84,
            ),
            (
                [0.0, -1.0, 0.0],
                [0.0, 0.3, 0.95],
                1.0,
                -0.04,
                0.12,
                0.2,
                0.8,
            ),
            ([0.2, 0.9, 0.3], [0.3, 0.2, 0.9], 0.7, -0.06, 0.18, 0.3, 0.9),
            (
                [-0.3, 0.5, -0.8],
                [0.1, 0.6, 0.7],
                1.0,
                -0.03,
                0.1,
                0.15,
                0.75,
            ),
        ];
        let light = [-0.4f32, 0.7, 0.6];
        let view = [0.0f32, 0.0, 1.0];
        for (gi, (t, n, ao, tilt, bl, bn, aspect)) in geo.iter().enumerate() {
            for (pi, colour) in [
                pigment_contract_colour(0.8, 0.2, 0.0),
                pigment_contract_colour(0.28, 0.85, 0.0),
                pigment_contract_colour(0.16, 0.10, 0.0),
            ]
            .into_iter()
            .enumerate()
            {
                let eval_expr = format!(
                    "hair_bsdf_eval(vec3<f32>({},{},{}),vec3<f32>({},{},{}),vec3<f32>({},{},{}),vec3<f32>({},{},{}),vec3<f32>({:.6},{:.6},{:.6}),{}, {}, {}, {}, {})",
                    t[0],
                    t[1],
                    t[2],
                    n[0],
                    n[1],
                    n[2],
                    light[0],
                    light[1],
                    light[2],
                    view[0],
                    view[1],
                    view[2],
                    colour[0],
                    colour[1],
                    colour[2],
                    ao,
                    tilt,
                    bl,
                    bn,
                    aspect
                );
                let cpu = bsdf_eval(*t, *n, light, view, colour, *ao, *tilt, *bl, *bn, *aspect);
                probe.vector(&eval_expr, cpu, 5e-3);
                let arc = 0.31 + 0.17 * gi as f32 + 0.11 * pi as f32;
                let shade_expr = format!(
                    "hair_shade(vec3<f32>({},{},{}),vec3<f32>({},{},{}),vec3<f32>({},{},{}),vec3<f32>({},{},{}),vec3<f32>({:.6},{:.6},{:.6}),{}, {})",
                    t[0],
                    t[1],
                    t[2],
                    n[0],
                    n[1],
                    n[2],
                    light[0],
                    light[1],
                    light[2],
                    view[0],
                    view[1],
                    view[2],
                    colour[0],
                    colour[1],
                    colour[2],
                    ao,
                    arc
                );
                let cpu_shade = shade(*t, *n, light, view, colour, *ao, arc);
                probe.vector(&shade_expr, cpu_shade, 5e-3);
            }
        }

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            eprintln!("no GPU adapter; skipped WGSL hair BSDF consistency");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
            .expect("GPU device for hair BSDF consistency");
        let outputs = probe.expected.len() / 2;
        let source = format!(
            "{}\n@group(0) @binding(0) var<storage, read_write> out: array<f32>;\n@compute @workgroup_size(1) fn main() {{\n{}\n}}\n",
            include_str!("hair_bsdf.wgsl"),
            probe.source
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hair BSDF consistency"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("hair BSDF consistency"),
            layout: None,
            module: &module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        let size = (outputs * 4) as u64;
        let storage = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("hair BSDF outputs"),
            contents: &vec![0u8; outputs * 4],
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        });
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hair BSDF readback"),
            size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hair BSDF bind"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: storage.as_entire_binding(),
            }],
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&storage, 0, &readback, 0, size);
        queue.submit([encoder.finish()]);
        readback.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("GPU poll for hair BSDF consistency");
        let data = readback
            .slice(..)
            .get_mapped_range()
            .expect("map hair BSDF");
        let actual: Vec<f32> = bytemuck_cast(&data);
        drop(data);
        readback.unmap();

        let mut worst = 0.0f32;
        let mut worst_source = String::new();
        for (i, chunk) in probe.expected.chunks_exact(2).enumerate() {
            let expected = chunk[0];
            let tol = chunk[1];
            let got = actual[i];
            let error = (got - expected).abs();
            let scaled = error / expected.abs().max(1.0);
            if scaled > worst {
                worst = scaled;
                worst_source = format!("{} expected {expected} got {got}", probe.sources[i]);
            }
            assert!(
                got.is_finite() && scaled <= tol,
                "WGSL vs CPU mismatch at {i} ({}): expected {expected}, got {got}, error {error} > tol {tol}",
                probe.sources[i]
            );
        }
        eprintln!(
            "hair BSDF WGSL/CPU consistency: {outputs} outputs, worst relative error {worst:.2e} ({worst_source})"
        );
    }

    fn bytemuck_cast(bytes: &[u8]) -> Vec<f32> {
        bytes
            .chunks_exact(4)
            .map(|c| f32::from_ne_bytes(c.try_into().expect("four bytes")))
            .collect()
    }
}
