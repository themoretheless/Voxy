//! Colour, pigment, gradient/highlight and exposure/AO helpers for hair fibres.
//!
//! Split out of `hair_parameters.rs` to keep that module under the 1500-line
//! limit; re-exported from `hair_parameters` for all existing callers.
use super::*;

/// Linear-light pigment colour for the given melanin concentrations and grey
/// fraction. The formula is a Beer–Lambert-style absorption model normalised so
/// the default `(0.80, 0.20, 0.0)` produces [`CANONICAL_BROWN_LINEAR`] exactly.
#[must_use]
pub fn pigment_rgb(eumelanin: f32, pheomelanin: f32, gray: f32) -> [f32; 3] {
    let e = eumelanin.clamp(0.0, 1.0);
    let p = pheomelanin.clamp(0.0, 1.0);
    let g = gray.clamp(0.0, 1.0);
    let raw = |e: f32, p: f32| -> [f32; 3] {
        std::array::from_fn(|i| (-(e * EUMELANIN_SIGMA[i] + p * PHEOMELANIN_SIGMA[i])).exp())
    };
    let reference = raw(DEFAULT_EUMELANIN, DEFAULT_PHEOMELANIN);
    let current = raw(e, p);
    std::array::from_fn(|i| {
        let mut c = CANONICAL_BROWN_LINEAR[i] * current[i] / reference[i];
        if g > 0.0 {
            c = c * (1.0 - 0.85 * g) + GRAY_TARGET_LINEAR[i] * 0.85 * g;
        }
        c
    })
}

/// Deterministic per-fibre brightness variation for non-default pigment or active
/// colour effects. Returns `1.0` at the default pigment with no colour effects so
/// the canonical constant is preserved exactly.
#[must_use]
pub fn hair_fibre_shade(parameters: &HairParameters, guide: usize, fibre: usize) -> f32 {
    let shade = 0.8 + ((guide + fibre) % 7) as f32 * 0.04;
    if parameters.pigment_is_default() && !has_colour_effects(parameters) {
        shade
    } else {
        let hash = fibre_hash(guide, fibre);
        shade * (0.90 + 0.20 * hash)
    }
}

pub fn fibre_hash(guide: usize, fibre: usize) -> f32 {
    let mut x = (guide as u32)
        .wrapping_mul(747_796_405)
        .wrapping_add((fibre as u32).wrapping_mul(2_891_336_453));
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

/// Hash over `(guide, slot, stream)` used for clump/fibre colour effects.
pub fn colour_hash(guide: usize, slot: usize, stream: u32) -> f32 {
    let mut x = (guide as u32)
        .wrapping_mul(0x9e37_79b9)
        .wrapping_add((slot as u32).wrapping_mul(0x85eb_ca6b))
        .wrapping_add(stream.wrapping_mul(0xc2b2_ae35));
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297a_2d39);
    x ^= x >> 15;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

pub fn smooth01(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn clump_count(parameters: &HairParameters) -> usize {
    (2.0 + ((1.0 - parameters.clump_size.clamp(0.0, 1.0)) * 10.0).round()) as usize
}

/// True when any gradient/highlight/lowlight/variation control is non-default.
pub fn has_colour_effects(parameters: &HairParameters) -> bool {
    parameters.tip_eumelanin_delta != 0.0
        || parameters.tip_pheomelanin_delta != 0.0
        || parameters.tip_gray_delta != 0.0
        || parameters.highlight_strength != 0.0
        || parameters.lowlight_strength != 0.0
        || parameters.color_variation != 0.0
}

/// Deterministic pigment `(eumelanin, pheomelanin, gray)` for one fibre at arc
/// position `t` (`0` root, `1` tip), including root→tip gradient, per-clump and
/// per-fibre variation, highlight ribboning and lowlights. All components are
/// clamped to `0..=1` so the BSDF inversion always receives valid pigment.
#[must_use]
pub fn hair_fibre_pigment(
    parameters: &HairParameters,
    guide: usize,
    fibre: usize,
    t: f32,
) -> [f32; 3] {
    let ease = smooth01(t);
    let mut e = parameters.eumelanin + parameters.tip_eumelanin_delta * ease;
    let mut p = parameters.pheomelanin + parameters.tip_pheomelanin_delta * ease;
    let mut g = parameters.gray + parameters.tip_gray_delta * ease;
    let clump = fibre % clump_count(parameters);
    let variation = parameters.color_variation.clamp(0.0, 1.0);
    if variation > 0.0 {
        let clump_tone = colour_hash(guide, clump, 11) * 2.0 - 1.0;
        let fibre_tone = colour_hash(guide, fibre, 12) * 2.0 - 1.0;
        e += (0.16 * clump_tone + 0.08 * fibre_tone) * variation;
        p += (0.12 * clump_tone + 0.06 * fibre_tone) * variation;
        g += 0.10 * clump_tone * variation;
    }
    let freq = parameters.highlight_frequency.max(0.0);
    let highlight = parameters.highlight_strength.clamp(0.0, 1.0);
    if highlight > 0.0 {
        let phase = colour_hash(guide, clump, 13) * std::f32::consts::TAU;
        let ribbon = 0.5 + 0.5 * (std::f32::consts::TAU * freq * t + phase).sin();
        let clump_weight = 0.30 + 0.70 * colour_hash(guide, clump, 14);
        let fibre_weight = 0.65 + 0.35 * colour_hash(guide, fibre, 15);
        let weight = highlight * clump_weight * fibre_weight * (0.35 + 0.65 * ribbon);
        e *= 1.0 - 0.60 * weight;
        p *= 1.0 - 0.25 * weight;
    }
    let lowlight = parameters.lowlight_strength.clamp(0.0, 1.0);
    if lowlight > 0.0 {
        let phase = colour_hash(guide, clump, 16) * std::f32::consts::TAU;
        let ribbon = 0.5 + 0.5 * (std::f32::consts::TAU * freq * t + phase).sin();
        let clump_weight = 0.30 + 0.70 * colour_hash(guide, clump, 17);
        let fibre_weight = 0.65 + 0.35 * colour_hash(guide, fibre, 18);
        let weight = lowlight * clump_weight * fibre_weight * (0.35 + 0.65 * ribbon);
        e += (1.0 - e) * 0.90 * weight;
        p *= 1.0 - 0.50 * weight;
    }
    [e.clamp(0.0, 1.0), p.clamp(0.0, 1.0), g.clamp(0.0, 1.0)]
}

/// Linear-light RGB colour for one rendered fibre at arc position `t`, including
/// root→tip gradient/highlights/lowlights/variation and the guide/fibre shade.
/// At default controls the result is exactly the historical
/// `(0.055, 0.022, 0.009) * shade` stream.
#[must_use]
pub fn hair_fibre_color(
    parameters: &HairParameters,
    guide: usize,
    fibre: usize,
    t: f32,
) -> [f32; 3] {
    let pigment = hair_fibre_pigment(parameters, guide, fibre, t);
    let base = pigment_rgb(pigment[0], pigment[1], pigment[2]);
    let shade = hair_fibre_shade(parameters, guide, fibre);
    let extra = 1.0
        + 0.20
            * parameters.color_variation.clamp(0.0, 1.0)
            * (colour_hash(guide, fibre, 19) * 2.0 - 1.0);
    let scale = shade * extra;
    [base[0] * scale, base[1] * scale, base[2] * scale]
}

/// Guide-level base linear colour at arc `t` for GPU-resident scatter parity:
/// the pigment/gradient/highlight/lowlight colour for the guide's representative
/// fibre (fibre 0), **without** the canonical per-fibre guide shade or the
/// per-fibre brightness variation. GPU frames carry this value in their `w`
/// components, while the per-follower shade multiplier stays in `offsets.w`.
pub fn hair_fibre_base_color(parameters: &HairParameters, guide: usize, t: f32) -> [f32; 3] {
    let [eumelanin, pheomelanin, gray] = hair_fibre_pigment(parameters, guide, 0, t);
    pigment_rgb(eumelanin, pheomelanin, gray)
}

/// Per-fibre exposure/AO in `[0.15, 1.0]`: root darkening near the scalp, lower
/// exposure on back and low/under layers and on inner follower fibres, full
/// exposure on outer/flyaway fibres. Deterministic; `ao_strength = 0` returns
/// exactly `1.0`.
#[must_use]
pub fn hair_fibre_exposure(
    parameters: &HairParameters,
    guide: usize,
    fibre: usize,
    t: f32,
    offset_length: f32,
    root: [f32; 3],
) -> f32 {
    let strength = parameters.ao_strength.clamp(0.0, 1.0);
    if strength <= 0.0 {
        return 1.0;
    }
    let t = t.clamp(0.0, 1.0);
    let radius = (offset_length.max(0.0) / 0.005).clamp(0.0, 1.5);
    let outer = ((radius - 1.0) / 0.5).clamp(0.0, 1.0);
    let root_dark = 0.50 * (1.0 - smooth01(t / 0.20));
    let layer = (0.22 * smooth01(-root[2] / 0.10) + 0.18 * smooth01((0.80 - root[1]) / 0.12))
        * (1.0 - 0.75 * outer);
    let inner = 0.22 * (1.0 - radius.min(1.0)) * (1.0 - 0.75 * outer);
    let jitter = (colour_hash(guide, fibre, 21) - 0.5) * 0.06;
    let occlusion = (root_dark + layer + inner + jitter).clamp(0.0, 0.85);
    (1.0 - strength * occlusion).clamp(0.15, 1.0)
}

/// Complete per-fibre vertex colour: `[r, g, b, exposure/AO]`.
#[must_use]
pub fn hair_fibre_encoding(
    parameters: &HairParameters,
    guide: usize,
    fibre: usize,
    t: f32,
    offset_length: f32,
    root: [f32; 3],
) -> [f32; 4] {
    let rgb = hair_fibre_color(parameters, guide, fibre, t);
    let exposure = hair_fibre_exposure(parameters, guide, fibre, t, offset_length, root);
    [rgb[0], rgb[1], rgb[2], exposure]
}
