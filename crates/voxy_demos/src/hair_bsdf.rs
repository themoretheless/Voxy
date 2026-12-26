//! CPU reference mirror of the shared photoreal hair BSDF in `hair_bsdf.wgsl`.
//!
//! The scalar components delegate to the existing physical reference
//! functions (`voxy_render` Marschner/d'Eon azimuthal N, melanin `sigma_a`,
//! Zinke dual scattering, and `female_hair` Marschner longitudinal lobes and
//! elliptical glint) so the shader and the Rust references cannot drift. The
//! assembled BSDF mirrors the WGSL operation order; GPU consistency tests
//! evaluate the shader and compare it against these functions.
use glam::Vec3;
use std::fmt::Write as _;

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

/// Task-192 lighting: back/rim light (default behind the character,
/// above-right) and the calibrated horizon->zenith sky gradient.
pub const HAIR_RIM_GAIN: f32 = 1.0;
pub const HAIR_RIM_DIR: [f32; 3] = [0.3495, 0.5493, -0.7590];
pub const HAIR_RIM_RADIANCE: [f32; 3] = [0.80, 0.88, 1.02];
pub const HAIR_RIM_GLOW: f32 = 0.55;
pub const HAIR_RIM_POWER: f32 = 2.0;
pub const HAIR_SKY_HORIZON: [f32; 3] = [0.12, 0.125, 0.15];
pub const HAIR_SKY_ZENITH: [f32; 3] = [0.40, 0.50, 0.68];
pub const HAIR_SKY_GRADIENT: f32 = 1.5;
pub const HAIR_SKY_GAIN: f32 = 0.80;

pub const HAIR_DUAL_FORWARD: f32 = 0.82;
pub const HAIR_DUAL_DENSITY: f32 = 0.75;
pub const HAIR_DUAL_DEPTH: f32 = 6.0;

pub const HAIR_GLINT_STRENGTH: f32 = 1.0;
pub const HAIR_AO_STRENGTH: f32 = 1.0;

pub const HAIR_SHOULDER_START: f32 = 0.42;
pub const HAIR_SHOULDER_RANGE: f32 = 0.38;

/// Tunable material constants injected into the delimited MATERIAL CONSTANTS
/// block of `hair_bsdf.wgsl`. `HairMaterial::default()` reproduces the round-28
/// fixed shader constants exactly, so default evidence/parity stay comparable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HairMaterial {
    pub cuticle_tilt: f32,
    pub long_roughness: f32,
    pub az_roughness: f32,
    pub aspect_ratio: f32,
    pub cuticle_path_mm: f32,
    pub glint_strength: f32,
    pub ao_strength: f32,
    pub r_gain: f32,
    pub tt_gain: f32,
    pub trt_gain: f32,
    pub diffuse_gain: f32,
    pub ambient_gain: f32,
    pub ms_gain: f32,
    pub key_radiance: [f32; 3],
    pub rim_gain: f32,
    pub rim_dir: [f32; 3],
    pub rim_radiance: [f32; 3],
    pub rim_glow: f32,
    pub rim_power: f32,
    pub sky_horizon: [f32; 3],
    pub sky_zenith: [f32; 3],
    pub sky_gradient: f32,
    pub sky_gain: f32,
    pub dual_forward: f32,
    pub dual_density: f32,
    pub dual_depth: f32,
    pub shoulder_start: f32,
    pub shoulder_range: f32,
}

impl Default for HairMaterial {
    fn default() -> Self {
        Self {
            cuticle_tilt: HAIR_CUTICLE_TILT,
            long_roughness: HAIR_LONG_ROUGHNESS,
            az_roughness: HAIR_AZ_ROUGHNESS,
            aspect_ratio: HAIR_ASPECT_RATIO,
            cuticle_path_mm: HAIR_CUTICLE_PATH_MM,
            glint_strength: HAIR_GLINT_STRENGTH,
            ao_strength: HAIR_AO_STRENGTH,
            r_gain: HAIR_R_GAIN,
            tt_gain: HAIR_TT_GAIN,
            trt_gain: HAIR_TRT_GAIN,
            diffuse_gain: HAIR_DIFFUSE_GAIN,
            ambient_gain: HAIR_AMBIENT_GAIN,
            ms_gain: HAIR_MS_GAIN,
            key_radiance: HAIR_KEY_RADIANCE,
            rim_gain: HAIR_RIM_GAIN,
            rim_dir: HAIR_RIM_DIR,
            rim_radiance: HAIR_RIM_RADIANCE,
            rim_glow: HAIR_RIM_GLOW,
            rim_power: HAIR_RIM_POWER,
            sky_horizon: HAIR_SKY_HORIZON,
            sky_zenith: HAIR_SKY_ZENITH,
            sky_gradient: HAIR_SKY_GRADIENT,
            sky_gain: HAIR_SKY_GAIN,
            dual_forward: HAIR_DUAL_FORWARD,
            dual_density: HAIR_DUAL_DENSITY,
            dual_depth: HAIR_DUAL_DEPTH,
            shoulder_start: HAIR_SHOULDER_START,
            shoulder_range: HAIR_SHOULDER_RANGE,
        }
    }
}

impl HairMaterial {
    /// `HairParameters::roughness` default; the mapping is anchored here.
    pub const DEFAULT_ROUGHNESS: f32 = 0.35;
    /// `HairParameters::cuticle` default; the mapping is anchored here.
    pub const DEFAULT_CUTICLE: f32 = 0.5;

    /// Maps `HairParameters::{roughness, cuticle}` to shader constants.
    ///
    /// * roughness `r` (0..=1): lobe widths scale linearly from the default
    ///   (`az = 0.20 * r/0.35`, `long = 0.105 * r/0.35`, clamped to
    ///   `0.05..0.50` / `0.05..0.25`); dual-scattering density and depth scale
    ///   with `clamp(r/0.35, 0.6, 1.4)`; forward scatter moves from `0.82` by
    ///   `0.10 * (r/0.35 - 1)`, clamped to `0.70..0.90`. Because the lobes are
    ///   peak-normalised, their integral grows with width. R's azimuthal
    ///   `|c|` shape is roughness-independent while its longitudinal width
    ///   scales with `long`; TT/TRT scale with both `long` and `az`. Each
    ///   lobe's gain is therefore scaled by the inverse width ratio:
    ///   R × `clamp(0.105 / long, 0.20, 2.0)`, TT/TRT ×
    ///   `clamp((0.105 * 0.20) / (long * az), 0.08, 6.8)`. For `r > default`
    ///   both are multiplied by an extra softening attenuation
    ///   `(r/0.35)^-0.55`: a broad unit-peak sheen covers more pixels, so
    ///   without it r=0.80 renders ~40% brighter in pixel-mean luminance.
    ///   Integrated energy is ~1.0x default at r=0.12..0.35 and deliberately
    ///   falls to ~0.66x at r=0.80 / ~0.61x at r=1.0; rendered pixel-mean
    ///   luminance stays within ~12% of default (hair close-up offscreen A/B:
    ///   r=0.12 -11.4%, r=0.80 -7.2%, low-vs-high +4.8%). Roughness
    ///   sharpens/narrows highlights at low r and broadens/dims peaks at high
    ///   r without acting as an exposure boost.
    /// * cuticle `c` (0..=1): `k = 0.5 + c` scales cuticle tilt, cuticle
    ///   absorption path, glint strength and R gain (`0.65 + 0.70 c`), and TRT
    ///   gain (`0.70 + 0.60 c`). At `r = 0.35, c = 0.5` every value equals
    ///   [`HairMaterial::default()`].
    #[must_use]
    pub fn from_controls(roughness: f32, cuticle: f32) -> Self {
        let defaults = Self::default();
        let r = if roughness.is_finite() {
            roughness.clamp(0.0, 1.0)
        } else {
            Self::DEFAULT_ROUGHNESS
        };
        let c = if cuticle.is_finite() {
            cuticle.clamp(0.0, 1.0)
        } else {
            Self::DEFAULT_CUTICLE
        };
        let r_ratio = r / Self::DEFAULT_ROUGHNESS;
        let cuticle_scale = 0.5 + c;
        let dual_scale = r_ratio.clamp(0.6, 1.4);
        let long_roughness = (defaults.long_roughness * r_ratio).clamp(0.05, 0.25);
        let az_roughness = (defaults.az_roughness * r_ratio).clamp(0.05, 0.50);
        // Peak-normalised lobes integrate with their widths: R with `long`
        // only (azimuthal |c| is roughness-independent), TT/TRT with
        // `long * az`. Compensate each lobe's width, then apply an extra
        // softening attenuation for r > default so a broader sheen covering
        // more pixels keeps rendered pixel-mean luminance stable (a broad
        // unit-peak lobe is spread over more pixels; without this, r=0.80
        // rendered ~40% brighter in mean luma). The extra attenuation is
        // deliberately stronger than pure energy conservation at high r: the
        // wide unit-peak sheen covers more pixels, so integrated energy falls
        // to ~0.6x at r=0.80-1.0 while pixel-mean luminance stays near default.
        let r_energy = (defaults.long_roughness / long_roughness).clamp(0.08, 2.2);
        let tt_trt_energy = ((defaults.long_roughness * defaults.az_roughness)
            / (long_roughness * az_roughness))
            .clamp(0.08, 6.8);
        let high_atten = if r_ratio > 1.0 {
            r_ratio.powf(-0.55)
        } else {
            1.0
        };
        let r_energy = r_energy * high_atten;
        let tt_trt_energy = tt_trt_energy * high_atten;
        Self {
            cuticle_tilt: defaults.cuticle_tilt * cuticle_scale,
            long_roughness,
            az_roughness,
            aspect_ratio: defaults.aspect_ratio,
            cuticle_path_mm: defaults.cuticle_path_mm * cuticle_scale,
            glint_strength: cuticle_scale,
            ao_strength: defaults.ao_strength,
            r_gain: defaults.r_gain * (0.65 + 0.70 * c) * r_energy,
            tt_gain: defaults.tt_gain * tt_trt_energy,
            trt_gain: defaults.trt_gain * (0.70 + 0.60 * c) * tt_trt_energy,
            diffuse_gain: defaults.diffuse_gain,
            ambient_gain: defaults.ambient_gain,
            ms_gain: defaults.ms_gain,
            key_radiance: defaults.key_radiance,
            rim_gain: defaults.rim_gain,
            rim_dir: defaults.rim_dir,
            rim_radiance: defaults.rim_radiance,
            rim_glow: defaults.rim_glow,
            rim_power: defaults.rim_power,
            sky_horizon: defaults.sky_horizon,
            sky_zenith: defaults.sky_zenith,
            sky_gradient: defaults.sky_gradient,
            sky_gain: defaults.sky_gain,
            dual_forward: (defaults.dual_forward + 0.10 * (r_ratio - 1.0)).clamp(0.70, 0.90),
            dual_density: defaults.dual_density * dual_scale,
            dual_depth: defaults.dual_depth * dual_scale,
            shoulder_start: defaults.shoulder_start,
            shoulder_range: defaults.shoulder_range,
        }
    }

    /// Material constants for a `HairSurfaceMaterial` from the active
    /// `HairParameters`. `strand_radius_m` and `fibre_color_linear` live in the
    /// vertex stream / geometry and are not shader constants.
    #[must_use]
    pub fn from_surface_material(material: &crate::hair_parameters::HairSurfaceMaterial) -> Self {
        Self::from_controls(material.roughness, material.cuticle)
    }

    /// `(constant name, WGSL right-hand side)` pairs for the material block.
    #[must_use]
    pub fn wgsl_constants(&self) -> Vec<(&'static str, String)> {
        vec![
            ("HAIR_CUTICLE_TILT", format!("{:.6}", self.cuticle_tilt)),
            ("HAIR_LONG_ROUGHNESS", format!("{:.6}", self.long_roughness)),
            ("HAIR_AZ_ROUGHNESS", format!("{:.6}", self.az_roughness)),
            ("HAIR_ASPECT_RATIO", format!("{:.6}", self.aspect_ratio)),
            (
                "HAIR_CUTICLE_PATH_MM",
                format!("{:.6}", self.cuticle_path_mm),
            ),
            ("HAIR_GLINT_STRENGTH", format!("{:.6}", self.glint_strength)),
            ("HAIR_AO_STRENGTH", format!("{:.6}", self.ao_strength)),
            ("HAIR_R_GAIN", format!("{:.6}", self.r_gain)),
            ("HAIR_TT_GAIN", format!("{:.6}", self.tt_gain)),
            ("HAIR_TRT_GAIN", format!("{:.6}", self.trt_gain)),
            ("HAIR_DIFFUSE_GAIN", format!("{:.6}", self.diffuse_gain)),
            ("HAIR_AMBIENT_GAIN", format!("{:.6}", self.ambient_gain)),
            ("HAIR_MS_GAIN", format!("{:.6}", self.ms_gain)),
            (
                "HAIR_KEY_RADIANCE",
                format!(
                    "vec3<f32>({:.6}, {:.6}, {:.6})",
                    self.key_radiance[0], self.key_radiance[1], self.key_radiance[2]
                ),
            ),
            ("HAIR_RIM_GAIN", format!("{:.6}", self.rim_gain)),
            (
                "HAIR_RIM_DIR",
                format!(
                    "vec3<f32>({:.6}, {:.6}, {:.6})",
                    self.rim_dir[0], self.rim_dir[1], self.rim_dir[2]
                ),
            ),
            (
                "HAIR_RIM_RADIANCE",
                format!(
                    "vec3<f32>({:.6}, {:.6}, {:.6})",
                    self.rim_radiance[0], self.rim_radiance[1], self.rim_radiance[2]
                ),
            ),
            ("HAIR_RIM_GLOW", format!("{:.6}", self.rim_glow)),
            ("HAIR_RIM_POWER", format!("{:.6}", self.rim_power)),
            (
                "HAIR_SKY_HORIZON",
                format!(
                    "vec3<f32>({:.6}, {:.6}, {:.6})",
                    self.sky_horizon[0], self.sky_horizon[1], self.sky_horizon[2]
                ),
            ),
            (
                "HAIR_SKY_ZENITH",
                format!(
                    "vec3<f32>({:.6}, {:.6}, {:.6})",
                    self.sky_zenith[0], self.sky_zenith[1], self.sky_zenith[2]
                ),
            ),
            ("HAIR_SKY_GRADIENT", format!("{:.6}", self.sky_gradient)),
            ("HAIR_SKY_GAIN", format!("{:.6}", self.sky_gain)),
            ("HAIR_DUAL_FORWARD", format!("{:.6}", self.dual_forward)),
            ("HAIR_DUAL_DENSITY", format!("{:.6}", self.dual_density)),
            ("HAIR_DUAL_DEPTH", format!("{:.6}", self.dual_depth)),
            ("HAIR_SHOULDER_START", format!("{:.6}", self.shoulder_start)),
            ("HAIR_SHOULDER_RANGE", format!("{:.6}", self.shoulder_range)),
        ]
    }
}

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
    tone_shoulder_with(rgb, HAIR_SHOULDER_START, HAIR_SHOULDER_RANGE)
}

/// Display shoulder with explicit start/range (injected material constants).
#[must_use]
pub fn tone_shoulder_with(rgb: [f32; 3], shoulder_start: f32, shoulder_range: f32) -> [f32; 3] {
    let x = Vec3::from_array(rgb).max(Vec3::ZERO);
    let start = Vec3::splat(shoulder_start);
    let range = Vec3::splat(shoulder_range);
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

/// Mirrors `hair_rim_radiance` in `hair_bsdf.wgsl`: transmission-weighted
/// R/TT/TRT lobes for a back light plus a broad forward-scattered translucency
/// glow (strongest when the light is behind the fibre relative to the view).
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "mirrors the explicit WGSL rim-light parameters"
)]
fn rim_radiance(
    t: Vec3,
    _n: Vec3,
    l: Vec3,
    v: Vec3,
    tint: Vec3,
    cuticle_tilt: f32,
    long_roughness: f32,
    az_roughness: f32,
    material: &HairMaterial,
) -> Vec3 {
    let sin_theta_i = t.dot(l).clamp(-1.0, 0.9995);
    let sin_theta_o = t.dot(v).clamp(-1.0, 0.9995);
    let cos_theta_i = (1.0 - sin_theta_i * sin_theta_i).max(0.0).sqrt();
    let cos_theta_o = (1.0 - sin_theta_o * sin_theta_o).max(0.0).sqrt();
    let theta_h = 0.5 * (sin_theta_i.asin() + sin_theta_o.asin());
    let beta_l = long_roughness.clamp(0.02, 0.5);
    let beta_n = az_roughness.clamp(0.05, 1.0);
    let lobes = Vec3::from_array(longitudinal_peaks(theta_h, cuticle_tilt, beta_l));
    let lobe_peaks = Vec3::new(beta_l, 0.5 * beta_l, 2.0 * beta_l) * HAIR_SQRT_2PI;
    let ml = lobes * lobe_peaks;
    let l_perp = l - t * sin_theta_i;
    let v_perp = v - t * sin_theta_o;
    let cos_dphi = l_perp.dot(v_perp) / (l_perp.length() * v_perp.length()).max(1e-6);
    let cos_half = (0.5 * (1.0 + cos_dphi)).clamp(0.0, 1.0).sqrt();
    let az = Vec3::from_array(azimuthal_n(cos_half, beta_n));
    let az_peak = 1.0 / (beta_n * HAIR_SQRT_2PI);
    let an = Vec3::new(az.x / 0.25, az.y / az_peak, az.z / az_peak);
    let fresnel = fresnel(cos_theta_i);
    let one_minus_f = 1.0 - fresnel;
    let pigment = pigment_from_fibre_colour(tint.to_array());
    let sigma_a = Vec3::from_array(melanin_sigma_a(
        pigment[0] * HAIR_EUMELANIN_CONC,
        pigment[1] * HAIR_PHEOMELANIN_CONC,
    ));
    let cuticle_filter = (-sigma_a * material.cuticle_path_mm).exp();
    let trt_filter = (-sigma_a * HAIR_TRT_PATH_MM).exp();
    let r_lobe = ml.x * an.x * fresnel * cuticle_filter;
    let tt_lobe = ml.y * an.y * one_minus_f * one_minus_f * tint * cuticle_filter;
    let trt_lobe = ml.z * an.z * fresnel * one_minus_f * one_minus_f * trt_filter;
    let rim_radiance = Vec3::from_array(material.rim_radiance);
    let direct = rim_radiance
        * cos_theta_i
        * (r_lobe * material.r_gain * 0.30
            + tt_lobe * material.tt_gain
            + trt_lobe * material.trt_gain);
    let back = (0.5 - 0.5 * l.dot(v))
        .clamp(0.0, 1.0)
        .powf(material.rim_power);
    let veil = 0.35 + 0.65 * (0.5 + 0.5 * t.dot(l)).clamp(0.0, 1.0).powf(1.5);
    let glow = (tint * 0.85 + Vec3::splat(0.02))
        * rim_radiance
        * material.rim_glow
        * back
        * veil
        * (0.35 + 0.65 * cos_theta_i * cos_theta_o);
    direct + glow
}

#[expect(
    clippy::too_many_arguments,
    reason = "explicit material/geometry parameters mirror the WGSL entry contract"
)]
pub fn bsdf_eval_with_material(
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
    material: &HairMaterial,
) -> [f32; 3] {
    let t = Vec3::from_array(unit(tangent));
    let n = Vec3::from_array(unit(normal));
    let l = Vec3::from_array(unit(light));
    let v = Vec3::from_array(unit(view));
    let tint = Vec3::from_array(fibre_colour).clamp(Vec3::splat(0.0001), Vec3::splat(1.0));
    let ao_raw = exposure.clamp(0.0, 1.0);
    let ao = 1.0 - material.ao_strength * (1.0 - ao_raw);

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
    let glint_raw = eccentricity_glint(phi_h, aspect_ratio);
    let glint = 1.0 + (glint_raw - 1.0) * material.glint_strength;
    let glint_r = 1.0 + 0.35 * (glint - 1.0);

    let pigment = pigment_from_fibre_colour(tint.to_array());
    let sigma_a = Vec3::from_array(melanin_sigma_a(
        pigment[0] * HAIR_EUMELANIN_CONC,
        pigment[1] * HAIR_PHEOMELANIN_CONC,
    ));
    let cuticle_filter = (-sigma_a * material.cuticle_path_mm).exp();
    let trt_filter = (-sigma_a * HAIR_TRT_PATH_MM).exp();

    let dual_depth = material.dual_depth * (1.2 - 0.5 * ao);
    let t_f = dual_scattering(material.dual_forward, material.dual_density, dual_depth);
    let bundle = 1.0 + 0.55 * (t_f - 1.0);

    let r_col = cuticle_filter * glint_r;
    let tt_col = tint * cuticle_filter;
    let trt_col = trt_filter;

    let r_lobe = ml.x * an.x * fresnel * r_col;
    let tt_lobe = ml.y * an.y * one_minus_f * one_minus_f * tt_col * bundle;
    let trt_lobe = ml.z * an.z * fresnel * one_minus_f * one_minus_f * trt_col * glint;

    let key = Vec3::from_array(material.key_radiance);
    let direct = key
        * cos_theta_i
        * (r_lobe * material.r_gain + tt_lobe * material.tt_gain + trt_lobe * material.trt_gain);

    let kajiya = kajiya_diffuse(cos_theta_i);
    let direct_diffuse = tint * key * material.diffuse_gain * kajiya;

    let sky_t0 = (0.5 + 0.5 * n.y).clamp(0.0, 1.0);
    let sky_t = if (material.sky_gradient - 1.0).abs() < 1e-6 {
        sky_t0
    } else {
        sky_t0.powf(material.sky_gradient)
    };
    let sky = Vec3::from_array(material.sky_horizon)
        .lerp(Vec3::from_array(material.sky_zenith), sky_t)
        * material.sky_gain;
    let ambient = tint * sky * material.ambient_gain;
    let multiple = (tint * 0.75 + Vec3::splat(0.02)) * sky * (1.0 - t_f) * material.ms_gain;

    // Back/rim light: transmission-weighted lobes + broad forward-scattered
    // translucency (task-192). Consumes the same exposure/AO as the key path.
    let rim = rim_radiance(
        t,
        n,
        Vec3::from_array(unit(material.rim_dir)),
        v,
        tint,
        cuticle_tilt,
        beta_l,
        beta_n,
        material,
    ) * material.rim_gain;

    // With the key behind the bundle, only exposed fibres receive a
    // coherent beam. Redistribute the occluded fraction into a broad
    // pigment-filtered fill instead of lighting each crossing in isolation.
    let back = (-l.dot(v) * 1.65).clamp(0.0, 1.0);
    let scatter = back * back * (3.0 - 2.0 * back) * (1.0 - t_f) * (1.0 - ao * ao);
    let fill = tint * key * material.ms_gain * 0.68;
    let total = ((direct + direct_diffuse).lerp(fill, scatter) + ambient + multiple + rim) * ao;
    total.max(Vec3::ZERO).to_array()
}

/// Default-material convenience wrapper around [`bsdf_eval_with_material`].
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
    bsdf_eval_with_material(
        tangent,
        normal,
        light,
        view,
        fibre_colour,
        exposure,
        cuticle_tilt,
        long_roughness,
        az_roughness,
        aspect_ratio,
        &HairMaterial::default(),
    )
}

/// Mirrors `hair_shade` in `hair_bsdf.wgsl` (per-fibre variation + shoulder).
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "mirrors the WGSL hair_shade inputs plus the injected material constants"
)]
pub fn shade_with_material(
    tangent: [f32; 3],
    normal: [f32; 3],
    light: [f32; 3],
    view: [f32; 3],
    fibre_colour: [f32; 3],
    exposure: f32,
    arc: f32,
    material: &HairMaterial,
) -> [f32; 3] {
    let c = Vec3::from_array(fibre_colour).clamp(Vec3::splat(0.0001), Vec3::splat(1.0));
    // Continuous material-space variation. Hashing interpolated arc
    // coordinates causes subpixel sparkling even on a straight fibre.
    let phase = c.dot(Vec3::new(91.0, 157.0, 217.0));
    let h1 = 0.5 + 0.5 * (phase * 1.0 + arc * 2.1).sin();
    let h2 = 0.5 + 0.5 * (phase * 1.7 + arc * 1.3).sin();
    let h3 = 0.5 + 0.5 * (phase * 2.3 + arc * 2.7).sin();
    let h4 = 0.5 + 0.5 * (phase * 3.1 + arc * 1.9).sin();
    let tilt = material.cuticle_tilt
        * (0.72 + 0.56 * h1)
        * (1.0 + 0.22 * (arc * 9.0 + h2 * HAIR_TWO_PI).sin());
    let long_roughness = material.long_roughness * (0.82 + 0.36 * h3);
    let az_roughness = material.az_roughness * (0.85 + 0.30 * h4);
    let aspect = (material.aspect_ratio + 0.07 * (h2 - 0.5)).clamp(0.72, 0.95);
    let radiance = bsdf_eval_with_material(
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
        material,
    );
    tone_shoulder_with(radiance, material.shoulder_start, material.shoulder_range)
}

/// Default-material convenience wrapper around [`shade_with_material`].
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
    shade_with_material(
        tangent,
        normal,
        light,
        view,
        fibre_colour,
        exposure,
        arc,
        &HairMaterial::default(),
    )
}

// --- WGSL composition ------------------------------------------------------

/// Name of the `const` declaration on a WGSL line, if any.
fn wgsl_const_name(line: &str) -> Option<&str> {
    let rest = line.trim_start().strip_prefix("const ")?;
    rest.split_once(':').map(|(name, _)| name.trim())
}

/// Replaces the delimited MATERIAL CONSTANTS block in a BSDF template with
/// `material`'s values; all other text is preserved.
fn patch_material_constants(template: &str, material: &HairMaterial) -> String {
    let values = material.wgsl_constants();
    let mut out = String::with_capacity(template.len() + 256);
    let mut in_block = false;
    for line in template.lines() {
        if line.contains(">>> MATERIAL CONSTANTS") {
            in_block = true;
        } else if line.contains("<<< MATERIAL CONSTANTS") {
            in_block = false;
        } else if in_block
            && let Some(name) = wgsl_const_name(line)
            && let Some((_, value)) = values.iter().find(|(key, _)| *key == name)
        {
            let ty = line
                .split_once(':')
                .and_then(|(_, rest)| rest.split_once('='))
                .map_or("f32", |(ty, _)| ty.trim());
            let _ = writeln!(out, "const {name}: {ty} = {value};");
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn bsdf_template() -> &'static str {
    include_str!("hair_bsdf.wgsl")
}

/// `hair_bsdf.wgsl` with the material constants injected. The default
/// [`HairMaterial`] returns the template verbatim, so the composed default
/// shader is byte-identical to `FEMALE_HAIR_MATERIAL_SHADER`.
#[must_use]
pub fn hair_bsdf_shader_with_params(material: &HairMaterial) -> String {
    if *material == HairMaterial::default() {
        bsdf_template().to_owned()
    } else {
        patch_material_constants(bsdf_template(), material)
    }
}

/// BSDF module for a `HairSurfaceMaterial` from the active parameters.
#[must_use]
pub fn hair_bsdf_shader_with_material(
    material: &crate::hair_parameters::HairSurfaceMaterial,
) -> String {
    hair_bsdf_shader_with_params(&HairMaterial::from_surface_material(material))
}

/// Composed geometric-tangent hair material for explicit constants.
#[must_use]
pub fn hair_material_shader_with_params(material: &HairMaterial) -> String {
    format!(
        "{}\n{}",
        hair_bsdf_shader_with_params(material),
        include_str!("female_hair_material.wgsl")
    )
}

/// Composed explicit-director hair material for explicit constants.
#[must_use]
pub fn hair_material_tangent_shader_with_params(material: &HairMaterial) -> String {
    format!(
        "{}\n{}",
        hair_bsdf_shader_with_params(material),
        include_str!("female_hair_material_tangent.wgsl")
    )
}

/// Composed geometric-tangent hair material for a `HairSurfaceMaterial`.
/// `Transform` ABI and vertex layout are unchanged; only the material
/// constants in `hair_bsdf.wgsl` differ from the default shader.
#[must_use]
pub fn hair_material_shader(material: &crate::hair_parameters::HairSurfaceMaterial) -> String {
    hair_material_shader_with_params(&HairMaterial::from_surface_material(material))
}

/// Composed explicit-director hair material for a `HairSurfaceMaterial`.
#[must_use]
pub fn hair_material_tangent_shader(
    material: &crate::hair_parameters::HairSurfaceMaterial,
) -> String {
    hair_material_tangent_shader_with_params(&HairMaterial::from_surface_material(material))
}

// --- Prelit host material (task-188) ---------------------------------------

fn prelit_template() -> &'static str {
    include_str!("female_material.wgsl")
}

/// `female_material.wgsl` (prelit body+hair material) with the hair material
/// constants injected into its marked `MATERIAL CONSTANTS` block. The default
/// [`HairMaterial`] returns the template verbatim, so default prelit output is
/// byte-identical to the pre-task-188 shader. Non-default roughness/cuticle
/// drive the cheap analytic prelit sheen/cuticle response in the
/// `uv.x == -7` branch; `ao_strength` scales the opaque AO darkening.
#[must_use]
pub fn female_prelit_shader_with_params(material: &HairMaterial) -> String {
    if *material == HairMaterial::default() {
        prelit_template().to_owned()
    } else {
        patch_material_constants(prelit_template(), material)
    }
}

/// Prelit material for a `HairSurfaceMaterial` (used by prelit hosts:
/// `hair_constructor`/`FemaleScene::animation`, default `female_render` and
/// `female_render --film`).
#[must_use]
pub fn female_prelit_shader(material: &crate::hair_parameters::HairSurfaceMaterial) -> String {
    female_prelit_shader_with_params(&HairMaterial::from_surface_material(material))
}

#[cfg(test)]
#[path = "hair_bsdf_tests.rs"]
mod tests;
