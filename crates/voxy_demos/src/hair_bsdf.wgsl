// Physically based hair-fibre BSDF shared by the character hair materials.
//
// No bindings, entry points or globals: this module is prepended to
// `female_hair_material.wgsl` (geometric tangent) and
// `female_hair_material_tangent.wgsl` (explicit solved director).
//
// Model (Marschner 2003 / d'Eon et al. 2011 / Zinke et al. 2008, stylised for
// a fixed-key LDR close-up):
//   * longitudinal R / TT / TRT Gaussian lobes with cuticle tilt alpha and
//     longitudinal roughness beta (peaks at theta_h = 2a, -a, -3a; widths
//     beta, beta/2, 2*beta). Same densities as `marschner_longitudinal_lobes`.
//   * azimuthal d'Eon/Marschner N distributions for R, TT and TRT as a
//     function of cos(Delta phi / 2) and azimuthal roughness beta_n. Same
//     formulas as `marschner_azimuthal_scattering_n`.
//   * Fresnel reflection at the cuticle (Schlick, F0 = 0.0456, equivalent to
//     n = (1+sqrt(F0))/(1-sqrt(F0)) ~ 1.543).
//   * material controls from `HairSurfaceMaterial` are injected into the
//     delimited MATERIAL CONSTANTS block below by the Rust composer
//     (`hair_material_shader` / `hair_material_tangent_shader`): roughness
//     drives longitudinal/azimuthal lobe widths and dual-scattering density /
//     depth / forward scatter; cuticle drives tilt, R/TRT strength, glint
//     strength and cuticle absorption path. Default controls
//     (roughness=0.35, cuticle=0.5) reproduce the round-28 constants exactly.
//   * cuticle tilt / longitudinal / azimuthal roughness / cross-section
//     aspect vary deterministically per fibre from the vertex colour and arc
//     around the material base values.
//   * melanin absorption: the vertex colour is the task-173 pigment contract
//     output (linear fibre colour from eumelanin/pheomelanin). We invert that
//     contract (exact on the R/G channels) to recover normalised pigment
//     fractions, scale them to d'Eon concentrations (mm^-1) and evaluate
//     `hair_melanin_absorption_sigma_a`. TT is anchored to the declared fibre
//     colour with a short cuticle filter; TRT uses the longer internal path
//     transmittance exp(-sigma_a * 0.26 mm), so longer paths warm and darken
//     with pigment.
//   * elliptical-fibre eccentricity glint (caustic modulation of R and TRT)
//     matching `elliptical_fiber_eccentricity_glint`.
//   * dual-scattering multiple-scattering approximation: Zinke forward
//     attenuation T_f from strand density and optical depth attenuates the
//     coherent TT lobe and feeds a broad multiple-scattering glow.
//   * thin-fibre Kajiya-Kay diffuse plus hemispheric ambient/sky fill.
//   * task-192 lighting depth: an injectable back/rim light (`HAIR_RIM_*`)
//     adding transmission-weighted R/TT/TRT lobes and a broad forward-scattered
//     translucent glow behind the fibre, and a calibrated horizon->zenith sky
//     gradient (`HAIR_SKY_*`). Defaults are calibrated so the round-30 look is
//     preserved (documented rim-on/off and sky-old/new A/B in rendering.md).
//   * per-fibre exposure/AO from vertex `color.a` (contract: rgb = linear
//     fibre colour, a = exposure/AO, uv.x = -7, uv.y = arc t; the CPU append
//     stream emits AO in [0.15, 1.0] by default, `ao_strength = 0` or the
//     resident GPU scatter stream emits 1.0).
//     `ao = 1 - HAIR_AO_STRENGTH * (1 - clamp(a,0,1))` scales the response and
//     deepens the dual-scattering path; `HAIR_AO_STRENGTH = 0` disables it.
//   * display-referred soft shoulder keeps highlights below white clipping.
//
// The CPU mirror `hair_bsdf.rs` keeps the same constants and formulas; the GPU
// consistency tests evaluate this module directly and compare with it.
// Constants are calibrated for the shared fixed key light and LDR evidence
// scene, not for a measured hair BCSDF.

const HAIR_PI: f32 = 3.14159265;
const HAIR_SQRT_2PI: f32 = 2.5066283;

// Cuticle optics.
const HAIR_IOR: f32 = 1.55;
const HAIR_F0: f32 = 0.0456;

// >>> MATERIAL CONSTANTS (injected by the Rust composer; keep names stable)
const HAIR_CUTICLE_TILT: f32 = -0.052; // rad, ~ -3 deg; scales toward the tip
const HAIR_LONG_ROUGHNESS: f32 = 0.105; // rad
const HAIR_AZ_ROUGHNESS: f32 = 0.20;
const HAIR_ASPECT_RATIO: f32 = 0.84; // elliptical minor/major axis ratio
const HAIR_CUTICLE_PATH_MM: f32 = 0.012; // cuticle absorption path (mm)
const HAIR_GLINT_STRENGTH: f32 = 1.0; // scales elliptical caustic modulation
const HAIR_AO_STRENGTH: f32 = 1.0; // 0 ignores vertex color.a exposure/AO
const HAIR_R_GAIN: f32 = 2.2;
const HAIR_TT_GAIN: f32 = 1.35;
const HAIR_TRT_GAIN: f32 = 5.5;
const HAIR_DIFFUSE_GAIN: f32 = 0.28;
const HAIR_AMBIENT_GAIN: f32 = 0.70;
const HAIR_MS_GAIN: f32 = 0.50;
const HAIR_KEY_RADIANCE: vec3<f32> = vec3<f32>(2.50, 2.38, 2.22);
// Task-192 lighting: back/rim light (direction points from the surface toward
// the light; default is behind the character, above-right) and the calibrated
// horizon->zenith sky gradient (legacy fill was horizon (0.10,0.11,0.13) ->
// zenith (0.46,0.52,0.62) linear with gain 1.0).
const HAIR_RIM_GAIN: f32 = 1.0; // 0 disables the rim/back light
const HAIR_RIM_DIR: vec3<f32> = vec3<f32>(0.3495, 0.5493, -0.7590);
const HAIR_RIM_RADIANCE: vec3<f32> = vec3<f32>(0.80, 0.88, 1.02);
const HAIR_RIM_GLOW: f32 = 0.55; // broad forward-scattered translucency
const HAIR_RIM_POWER: f32 = 2.0; // back-light angular exponent (dot(l,v))
const HAIR_SKY_HORIZON: vec3<f32> = vec3<f32>(0.12, 0.125, 0.15);
const HAIR_SKY_ZENITH: vec3<f32> = vec3<f32>(0.40, 0.50, 0.68);
const HAIR_SKY_GRADIENT: f32 = 1.5; // >1 emphasises the zenith, 1 = legacy linear
const HAIR_SKY_GAIN: f32 = 0.80;
const HAIR_DUAL_FORWARD: f32 = 0.82;
const HAIR_DUAL_DENSITY: f32 = 0.75;
const HAIR_DUAL_DEPTH: f32 = 6.0;
const HAIR_SHOULDER_START: f32 = 0.42;
const HAIR_SHOULDER_RANGE: f32 = 0.38;
// <<< MATERIAL CONSTANTS

// Internal path length through the pigmented fibre for TRT (mm).
const HAIR_TRT_PATH_MM: f32 = 0.26;

// Task-173 pigment contract (`HairParameters::pigment_rgb`).
const HAIR_CANONICAL: vec3<f32> = vec3<f32>(0.055, 0.022, 0.009);
const HAIR_SIGMA_E: vec3<f32> = vec3<f32>(2.6, 3.4, 3.9);
const HAIR_SIGMA_P: vec3<f32> = vec3<f32>(0.2, 2.0, 3.2);
const HAIR_REF_EUMELANIN: f32 = 0.8;
const HAIR_REF_PHEOMELANIN: f32 = 0.2;

// Normalised pigment fractions -> d'Eon melanin concentrations (mm^-1).
const HAIR_EUMELANIN_CONC: f32 = 10.0;
const HAIR_PHEOMELANIN_CONC: f32 = 5.0;

fn hair_unit(v: vec3<f32>) -> vec3<f32> {
    return v * inverseSqrt(max(dot(v, v), 1e-12));
}

fn hair_hash31(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.yzx + vec3<f32>(33.33));
    return fract((q.x + q.y) * q.z);
}

// --- melanin absorption ---------------------------------------------------

// Inverts the task-173 pigment->linear-colour contract to normalised
// eumelanin/pheomelanin fractions in [0, 1]. The contract is
//   colour = canonical * exp(-(E*sigma_e + P*sigma_p)) / raw0
// so -ln(colour / (canonical/raw0)) = E*sigma_e + P*sigma_p is linear in E, P.
// The R and G channels solve E and P exactly; the B channel is redundant.
// Gray is not separable from a neutral RGB fibre colour, so neutral/grey hair
// clamps to P = 0 and keeps its low eumelanin estimate.
fn hair_pigment_from_colour(colour: vec3<f32>) -> vec2<f32> {
    let c = clamp(colour, vec3<f32>(0.0001), vec3<f32>(1.0));
    let raw0 = exp(-(HAIR_REF_EUMELANIN * HAIR_SIGMA_E + HAIR_REF_PHEOMELANIN * HAIR_SIGMA_P));
    let scale = HAIR_CANONICAL / raw0;
    let d = -log(clamp(c / scale, vec3<f32>(1e-4), vec3<f32>(1e4)));
    // E*2.6 + P*0.2 = d.x ; E*3.4 + P*2.0 = d.y
    let p = (d.y - (3.4 / 2.6) * d.x) / (2.0 - 3.4 * 0.2 / 2.6);
    let e = (d.x - 0.2 * p) / 2.6;
    return clamp(vec2<f32>(e, p), vec2<f32>(0.0), vec2<f32>(1.0));
}

// d'Eon et al. (2011) melanin absorption sigma_a in mm^-1, mirrored by
// `voxy_render::hair_melanin_absorption_sigma_a`.
fn hair_melanin_sigma_a(eumelanin: f32, pheomelanin: f32) -> vec3<f32> {
    let eu = max(eumelanin, 0.0);
    let ph = max(pheomelanin, 0.0);
    return eu * vec3<f32>(0.419, 0.697, 1.37) + ph * vec3<f32>(0.187, 0.4, 1.05);
}

// --- longitudinal and azimuthal lobes --------------------------------------

fn hair_gaussian(x: f32, center: f32, width: f32) -> f32 {
    let w = max(width, 0.0001);
    let d = (x - center) / w;
    return exp(-0.5 * d * d) / (w * HAIR_SQRT_2PI);
}

// Marschner longitudinal lobes [R, TT, TRT], mirrored by
// `female_hair::marschner_longitudinal_lobes`.
fn hair_longitudinal_lobes(theta_h: f32, cuticle_tilt: f32, beta: f32) -> vec3<f32> {
    let b = clamp(beta, 0.02, 0.5);
    return vec3<f32>(
        hair_gaussian(theta_h, 2.0 * cuticle_tilt, b),
        hair_gaussian(theta_h, -cuticle_tilt, 0.5 * b),
        hair_gaussian(theta_h, -3.0 * cuticle_tilt, 2.0 * b),
    );
}

// Marschner / d'Eon azimuthal distributions [N_R, N_TT, N_TRT], mirrored by
// `voxy_render::marschner_azimuthal_scattering_n`.
fn hair_azimuthal_n(cos_half_dphi: f32, roughness_azimuthal: f32) -> vec3<f32> {
    let c = clamp(cos_half_dphi, -1.0, 1.0);
    let beta = clamp(roughness_azimuthal, 0.05, 1.0);
    let s2 = max(beta * beta, 1e-4);
    let n_r = max(0.25 * abs(c), 0.0);
    let n_tt = exp((-c * c) / (2.0 * s2)) / sqrt(2.0 * HAIR_PI * s2);
    let trt_offset = abs(c) - 0.5;
    let n_trt = exp((-trt_offset * trt_offset) / (2.0 * s2)) / sqrt(2.0 * HAIR_PI * s2);
    return vec3<f32>(n_r, n_tt, n_trt);
}

// --- Fresnel, glint, dual scattering, diffuse -----------------------------

fn hair_fresnel(cos_theta: f32) -> f32 {
    let c = clamp(cos_theta, 0.0, 1.0);
    let m = 1.0 - c;
    let m2 = m * m;
    return HAIR_F0 + (1.0 - HAIR_F0) * (m2 * m2 * m);
}

// Elliptical-fibre caustic glint, mirrored by
// `female_hair::elliptical_fiber_eccentricity_glint`.
fn hair_eccentricity_glint(phi_rad: f32, aspect_ratio: f32) -> f32 {
    let ratio = clamp(aspect_ratio, 0.55, 1.0);
    let eccentricity = sqrt(max(1.0 - ratio * ratio, 0.0));
    let modulation = max(cos(2.0 * phi_rad), 0.0);
    return 1.0 + 1.8 * eccentricity * modulation * modulation;
}

// Zinke et al. (2008) dual-scattering forward attenuation, mirrored by
// `voxy_render::dual_scattering_hair_attenuation`.
fn hair_dual_scattering(forward_scatter: f32, strand_density: f32, optical_depth: f32) -> f32 {
    let a_f = clamp(forward_scatter, 0.0, 1.0);
    let n_b = min(max(strand_density, 0.0) * max(optical_depth, 0.0), 60.0);
    if (n_b <= 0.0) {
        return 1.0;
    }
    if (a_f <= 0.0) {
        return 0.0;
    }
    return clamp(pow(a_f, n_b) * exp(-n_b * (1.0 - a_f)), 0.0, 1.0);
}

// Thin-fibre Kajiya-Kay diffuse response; cos_theta_i = cos of the
// longitudinal incidence angle = sin(angle between tangent and light).
fn hair_kajiya_diffuse(cos_theta_i: f32) -> f32 {
    return 0.25 + 0.75 * clamp(cos_theta_i, 0.0, 1.0);
}

// Display-referred highlight shoulder (deterministic, bounded).
fn hair_tone_shoulder(rgb: vec3<f32>) -> vec3<f32> {
    let x = max(rgb, vec3<f32>(0.0));
    let over = max(x - vec3<f32>(HAIR_SHOULDER_START), vec3<f32>(0.0));
    let rolled = min(x, vec3<f32>(HAIR_SHOULDER_START))
        + vec3<f32>(HAIR_SHOULDER_RANGE) * (vec3<f32>(1.0) - exp(-over / HAIR_SHOULDER_RANGE));
    return clamp(rolled, vec3<f32>(0.0), vec3<f32>(0.98));
}

// --- back/rim light (task-192) ---------------------------------------------

// Transmission-weighted back light: the same Marschner R/TT/TRT profiles as
// the key light (cuticle tilt, longitudinal/azimuthal roughness, Fresnel,
// pigment absorption; no elliptical glint) plus a broad forward-scattered
// translucent glow. `l` points from the fragment toward the rim light; the
// glow is strongest when that light is behind the fibre relative to the view
// (`back = pow(0.5 - 0.5*dot(l,v), HAIR_RIM_POWER)`). The caller multiplies
// the result by `HAIR_RIM_GAIN` and the vertex exposure/AO (which carries the
// task-191 directional self-shadow), so occluded/back layers are attenuated.
fn hair_rim_radiance(
    t: vec3<f32>,
    _n: vec3<f32>,
    l: vec3<f32>,
    v: vec3<f32>,
    fibre_colour: vec3<f32>,
    cuticle_tilt: f32,
    long_roughness: f32,
    az_roughness: f32,
) -> vec3<f32> {
    let tint = clamp(fibre_colour, vec3<f32>(0.0001), vec3<f32>(1.0));
    let sin_theta_i = clamp(dot(t, l), -1.0, 0.9995);
    let sin_theta_o = clamp(dot(t, v), -1.0, 0.9995);
    let cos_theta_i = sqrt(max(1.0 - sin_theta_i * sin_theta_i, 0.0));
    let cos_theta_o = sqrt(max(1.0 - sin_theta_o * sin_theta_o, 0.0));
    let theta_h = 0.5 * (asin(sin_theta_i) + asin(sin_theta_o));
    let beta_l = clamp(long_roughness, 0.02, 0.5);
    let beta_n = clamp(az_roughness, 0.05, 1.0);
    let lobes = hair_longitudinal_lobes(theta_h, cuticle_tilt, beta_l);
    let lobe_peaks = vec3<f32>(beta_l, 0.5 * beta_l, 2.0 * beta_l) * HAIR_SQRT_2PI;
    let ml = lobes * lobe_peaks;
    let l_perp = l - t * sin_theta_i;
    let v_perp = v - t * sin_theta_o;
    let cos_dphi = dot(l_perp, v_perp) / max(length(l_perp) * length(v_perp), 1e-6);
    let cos_half = sqrt(clamp(0.5 * (1.0 + cos_dphi), 0.0, 1.0));
    let az = hair_azimuthal_n(cos_half, beta_n);
    let az_peak = 1.0 / (beta_n * HAIR_SQRT_2PI);
    let an = vec3<f32>(az.x / 0.25, az.y / az_peak, az.z / az_peak);
    let fresnel = hair_fresnel(cos_theta_i);
    let one_minus_f = 1.0 - fresnel;
    let pigment = hair_pigment_from_colour(tint);
    let sigma_a = hair_melanin_sigma_a(
        pigment.x * HAIR_EUMELANIN_CONC,
        pigment.y * HAIR_PHEOMELANIN_CONC,
    );
    let cuticle_filter = exp(-sigma_a * HAIR_CUTICLE_PATH_MM);
    let trt_filter = exp(-sigma_a * HAIR_TRT_PATH_MM);
    let r_lobe = ml.x * an.x * fresnel * cuticle_filter;
    let tt_lobe = ml.y * an.y * one_minus_f * one_minus_f * tint * cuticle_filter;
    let trt_lobe = ml.z * an.z * fresnel * one_minus_f * one_minus_f * trt_filter;
    // Reflection is a minor part of a back light; transmission carries it.
    let direct = HAIR_RIM_RADIANCE * cos_theta_i
        * (r_lobe * HAIR_R_GAIN * 0.30 + tt_lobe * HAIR_TT_GAIN + trt_lobe * HAIR_TRT_GAIN);
    let back = pow(clamp(0.5 - 0.5 * dot(l, v), 0.0, 1.0), HAIR_RIM_POWER);
    let veil = 0.35 + 0.65 * pow(clamp(0.5 + 0.5 * dot(t, l), 0.0, 1.0), 1.5);
    let glow = (tint * 0.85 + vec3<f32>(0.02)) * HAIR_RIM_RADIANCE
        * HAIR_RIM_GLOW * back * veil * (0.35 + 0.65 * cos_theta_i * cos_theta_o);
    return direct + glow;
}

// --- assembled BSDF --------------------------------------------------------

// Evaluates linear radiance for one fibre fragment with explicit fibre
// parameters. `tangent` runs root->tip, `normal` is the section normal used
// for the sky hemisphere and elliptical glint reference, `light`/`view` point
// away from the fragment, `fibre_colour` is the linear vertex rgb and
// `exposure` the vertex alpha (exposure/AO).
fn hair_bsdf_eval(
    tangent: vec3<f32>,
    normal: vec3<f32>,
    light: vec3<f32>,
    view: vec3<f32>,
    fibre_colour: vec3<f32>,
    exposure: f32,
    cuticle_tilt: f32,
    long_roughness: f32,
    az_roughness: f32,
    aspect_ratio: f32,
) -> vec3<f32> {
    let t = hair_unit(tangent);
    let n = hair_unit(normal);
    let l = hair_unit(light);
    let v = hair_unit(view);
    let tint = clamp(fibre_colour, vec3<f32>(0.0001), vec3<f32>(1.0));
    let ao_raw = clamp(exposure, 0.0, 1.0);
    let ao = 1.0 - HAIR_AO_STRENGTH * (1.0 - ao_raw);

    // Longitudinal angles relative to the fibre's normal plane.
    let sin_theta_i = clamp(dot(t, l), -1.0, 0.9995);
    let sin_theta_o = clamp(dot(t, v), -1.0, 0.9995);
    let cos_theta_i = sqrt(max(1.0 - sin_theta_i * sin_theta_i, 0.0));
    let theta_i = asin(sin_theta_i);
    let theta_o = asin(sin_theta_o);
    let theta_h = 0.5 * (theta_i + theta_o);

    let beta_l = clamp(long_roughness, 0.02, 0.5);
    let beta_n = clamp(az_roughness, 0.05, 1.0);

    // Longitudinal densities -> unit-peak profiles: peaks 1 at the lobe centres.
    let lobes = hair_longitudinal_lobes(theta_h, cuticle_tilt, beta_l);
    let lobe_peaks = vec3<f32>(beta_l, 0.5 * beta_l, 2.0 * beta_l) * HAIR_SQRT_2PI;
    let ml = lobes * lobe_peaks;

    // Azimuthal half-angle between the projections of light and view on the
    // plane perpendicular to the fibre.
    let l_perp = l - t * sin_theta_i;
    let v_perp = v - t * sin_theta_o;
    let l_len = length(l_perp);
    let v_len = length(v_perp);
    let cos_dphi = dot(l_perp, v_perp) / max(l_len * v_len, 1e-6);
    let cos_half = sqrt(clamp(0.5 * (1.0 + cos_dphi), 0.0, 1.0));
    let az = hair_azimuthal_n(cos_half, beta_n);
    let az_peak = 1.0 / (beta_n * HAIR_SQRT_2PI);
    let an = vec3<f32>(az.x / 0.25, az.y / az_peak, az.z / az_peak);

    // Cuticle Fresnel.
    let fresnel = hair_fresnel(cos_theta_i);
    let one_minus_f = 1.0 - fresnel;

    // Elliptical glint azimuth: half vector in the normal plane, measured
    // from the section normal n around the fibre tangent.
    let h_perp_raw = l_perp / max(l_len, 1e-6) + v_perp / max(v_len, 1e-6);
    let h_perp_len = length(h_perp_raw);
    let t_cross_n = cross(t, n);
    let b = hair_unit(select(
        hair_unit(cross(t, vec3<f32>(0.31, 0.57, 0.76))),
        t_cross_n,
        dot(t_cross_n, t_cross_n) > 1e-8,
    ));
    var phi_h = 0.0;
    if (h_perp_len > 1e-5) {
        let h_perp = h_perp_raw / h_perp_len;
        phi_h = atan2(dot(b, h_perp), dot(n, h_perp));
    }
    let glint_raw = hair_eccentricity_glint(phi_h, aspect_ratio);
    let glint = 1.0 + (glint_raw - 1.0) * HAIR_GLINT_STRENGTH;
    let glint_r = mix(1.0, glint, 0.35);

    // Melanin absorption: invert the pigment contract, convert to d'Eon
    // concentrations, then evaluate sigma_a.
    let pigment = hair_pigment_from_colour(tint);
    let sigma_a = hair_melanin_sigma_a(
        pigment.x * HAIR_EUMELANIN_CONC,
        pigment.y * HAIR_PHEOMELANIN_CONC,
    );
    let cuticle_filter = exp(-sigma_a * HAIR_CUTICLE_PATH_MM);
    let trt_filter = exp(-sigma_a * HAIR_TRT_PATH_MM);

    // Dual scattering: denser/occluded bundles have a deeper optical path.
    let dual_depth = HAIR_DUAL_DEPTH * (1.2 - 0.5 * ao);
    let t_f = hair_dual_scattering(HAIR_DUAL_FORWARD, HAIR_DUAL_DENSITY, dual_depth);
    let bundle = mix(1.0, t_f, 0.55);

    // R: untinted cuticle reflection with a short cuticle absorption filter.
    let r_col = cuticle_filter * glint_r;
    // TT: transmitted light anchored to the declared fibre colour.
    let tt_col = tint * cuticle_filter;
    // TRT: internal reflection after a longer pigmented path (absolute sigma_a).
    let trt_col = trt_filter;

    let r_lobe = ml.x * an.x * fresnel * r_col;
    let tt_lobe = ml.y * an.y * one_minus_f * one_minus_f * tt_col * bundle;
    let trt_lobe = ml.z * an.z * fresnel * one_minus_f * one_minus_f * trt_col * glint;

    let direct = HAIR_KEY_RADIANCE * cos_theta_i
        * (r_lobe * HAIR_R_GAIN + tt_lobe * HAIR_TT_GAIN + trt_lobe * HAIR_TRT_GAIN);

    // Thin-fibre Kajiya-Kay diffuse under the key light.
    let kajiya = hair_kajiya_diffuse(cos_theta_i);
    let direct_diffuse = tint * HAIR_KEY_RADIANCE * HAIR_DIFFUSE_GAIN * kajiya;

    // Hemispheric ambient/sky fill and multiple-scattering glow. The forward
    // attenuation T_f removes coherent transmission; the remaining energy is
    // approximated as a diffuse multiple-scattering term.
    let sky_t0 = clamp(0.5 + 0.5 * n.y, 0.0, 1.0);
    let sky_t = select(pow(sky_t0, HAIR_SKY_GRADIENT), sky_t0, abs(HAIR_SKY_GRADIENT - 1.0) < 1e-6);
    let sky = mix(HAIR_SKY_HORIZON, HAIR_SKY_ZENITH, sky_t) * HAIR_SKY_GAIN;
    let ambient = tint * sky * HAIR_AMBIENT_GAIN;
    let multiple = (tint * 0.75 + vec3<f32>(0.02)) * sky * (1.0 - t_f) * HAIR_MS_GAIN;

    // Back/rim light: transmission-weighted lobes + broad forward-scattered
    // translucency (task-192). Consumes the same exposure/AO as the key path.
    let rim = hair_rim_radiance(
        t, n, hair_unit(HAIR_RIM_DIR), v, tint, cuticle_tilt, beta_l, beta_n,
    ) * HAIR_RIM_GAIN;

    // With the key behind the bundle, only exposed fibres receive a
    // coherent beam. Redistribute the occluded fraction into a broad
    // pigment-filtered fill instead of lighting each crossing in isolation.
    let back = clamp(-dot(l, v) * 1.65, 0.0, 1.0);
    let scatter = back * back * (3.0 - 2.0 * back) * (1.0 - t_f) * (1.0 - ao * ao);
    let fill = tint * HAIR_KEY_RADIANCE * HAIR_MS_GAIN * 0.68;
    let total = (mix(direct + direct_diffuse, fill, scatter) + ambient + multiple + rim) * ao;
    return max(total, vec3<f32>(0.0));
}

// Applies deterministic per-fibre cuticle tilt, longitudinal/azimuthal
// roughness and cross-section aspect variation, evaluates the BSDF and maps
// the linear radiance through the display shoulder.
fn hair_shade(
    tangent: vec3<f32>,
    normal: vec3<f32>,
    light: vec3<f32>,
    view: vec3<f32>,
    fibre_colour: vec3<f32>,
    exposure: f32,
    arc: f32,
) -> vec3<f32> {
    let c = clamp(fibre_colour, vec3<f32>(0.0001), vec3<f32>(1.0));
    // Continuous material-space variation. Hashing interpolated arc
    // coordinates causes subpixel sparkling even on a straight fibre.
    let phase = dot(c, vec3<f32>(91.0, 157.0, 217.0));
    let h1 = 0.5 + 0.5 * sin(phase * 1.0 + arc * 2.1);
    let h2 = 0.5 + 0.5 * sin(phase * 1.7 + arc * 1.3);
    let h3 = 0.5 + 0.5 * sin(phase * 2.3 + arc * 2.7);
    let h4 = 0.5 + 0.5 * sin(phase * 3.1 + arc * 1.9);
    let tilt = HAIR_CUTICLE_TILT * (0.72 + 0.56 * h1) * (1.0 + 0.22 * sin(arc * 9.0 + h2 * 6.2831853));
    let long_roughness = HAIR_LONG_ROUGHNESS * (0.82 + 0.36 * h3);
    let az_roughness = HAIR_AZ_ROUGHNESS * (0.85 + 0.30 * h4);
    let aspect = clamp(HAIR_ASPECT_RATIO + 0.07 * (h2 - 0.5), 0.72, 0.95);
    let radiance = hair_bsdf_eval(
        tangent,
        normal,
        light,
        view,
        c,
        exposure,
        tilt,
        long_roughness,
        az_roughness,
        aspect,
    );
    return hair_tone_shoulder(radiance);
}
