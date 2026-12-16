//! Deterministic procedural hairstyle generation on the anatomical scalp.
//!
//! The all-default [`HairParameters`] do not pass through this module: they are
//! handled by the canonical groom branch in `female_hair.rs`, preserving the
//! historical 469-guide groom bit-for-bit. Any non-default style/geometry control
//! is sampled and authored here from the same bind-pose scalp:
//!
//! 1. scalp follicles are sampled on the anatomical vertices with hairline,
//!    temple and parting masks (bounded count from `density`);
//! 2. each follicle gets a deterministic authored curve for the requested style
//!    (free/swept/halo, tied ponytail/bun/half-up/twin-tails/braid/crown);
//! 3. wave/curl texture is applied along a transported frame, then the curve is
//!    arc-length resampled to 20 segments, morphed with the body parameters,
//!    pushed outside the exact collider and fitted with the existing authored
//!    guide fitter;
//! 4. render follower offsets add clumping, frizz and flyaways on top of the
//!    canonical golden-angle distribution, always projected outside the skin.
//!
//! Tied styles use an authored held-groom mode: gathered guides lie on the scalp
//! (supported by the existing contact solver) and the material stiffness/damping
//! is raised by `tie_hold` so the tail/bun/braid keeps its authored shape. This is
//! a single Cosserat solve with stiffer rest curves, not a second constraint
//! solver and not a claim of measured product rheology.
use crate::body_parameters::BodyParameters;
use crate::hair_parameters::{FOLLOWERS_PER_GUIDE, HairParameters, Hairstyle, Parting, TieStyle};
use glam::{Quat, Vec3};
use physics::hair::{HairMaterial, HairRod, TriangleMesh};
use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use voxy_render::SceneVertex;

/// Number of nodes per guide (20 segments), matching the canonical groom.
pub(crate) const GUIDE_NODES: usize = 21;
/// Samples used to author one guide before arc-length resampling.
const CURVE_SAMPLES: usize = 80;
/// Fitted authoring ellipsoid of the head in bind coordinates (metres).
const HEAD_CENTER: Vec3 = Vec3::new(0.0, 0.73, 0.045);
const HEAD_RADII: Vec3 = Vec3::new(0.088, 0.096, 0.108);
const HEAD_RADIUS_MEAN: f32 = 0.097;
/// Clearance used for authored rest curves and follower projection.
const CURVE_CLEARANCE: f64 = 0.001;
/// Larger clearance for the hanging drape column so chords between 2.5 cm
/// nodes do not cut back into convex torso/hip surfaces.
const DRAPE_CLEARANCE: f64 = 0.004;
const FOLLOWER_CLEARANCE: f32 = 0.0002;
/// Default gather scale for tied styles (sits just outside the scalp).
const GATHER_SCALE: f32 = 1.06;
/// Scalp region shared with the canonical anatomical groom.
const SCALP_Y_MIN: f32 = 0.735;
const SCALP_FRONT_Z: f32 = 0.095;
const SCALP_NORMAL_CENTER: Vec3 = Vec3::new(0.0, 0.72, 0.055);

/// One generated guide set: morphed root targets, scalp bindings and fitted rods.
pub(crate) struct GeneratedGuides {
    pub(crate) roots: Vec<Vec3>,
    pub(crate) root_bindings: Vec<(usize, Vec3)>,
    pub(crate) rods: Vec<HairRod>,
}

#[derive(Clone, Copy)]
struct Recipe {
    release_polar: f32,
    sweep: f32,
    wave_amp: f32,
    wave_freq: f32,
    curl: f32,
    lift: f32,
    layer_bonus: f32,
    tip_curve: f32,
    tie_height_bias: f32,
    hold_bonus: f32,
}

const BASE_RECIPE: Recipe = Recipe {
    release_polar: 1.90,
    sweep: 1.0,
    wave_amp: 0.0,
    wave_freq: 0.0,
    curl: 0.0,
    lift: 0.0,
    layer_bonus: 0.0,
    tip_curve: 0.0,
    tie_height_bias: 0.0,
    hold_bonus: 0.0,
};

#[allow(clippy::too_many_lines)]
fn recipe(style: Hairstyle) -> Recipe {
    match style {
        Hairstyle::ShortLayered => BASE_RECIPE,
        Hairstyle::Straight => Recipe {
            layer_bonus: 0.10,
            ..BASE_RECIPE
        },
        Hairstyle::SleekLong => Recipe {
            lift: 0.05,
            ..BASE_RECIPE
        },
        Hairstyle::SoftWaves => Recipe {
            release_polar: 1.85,
            wave_amp: 0.008,
            wave_freq: 14.0,
            lift: 0.10,
            layer_bonus: 0.10,
            ..BASE_RECIPE
        },
        Hairstyle::BeachWaves => Recipe {
            release_polar: 1.85,
            wave_amp: 0.013,
            wave_freq: 11.0,
            lift: 0.15,
            layer_bonus: 0.25,
            ..BASE_RECIPE
        },
        Hairstyle::Bob => Recipe {
            release_polar: 1.55,
            lift: 0.12,
            layer_bonus: -0.15,
            tip_curve: 0.0,
            ..BASE_RECIPE
        },
        Hairstyle::Lob => Recipe {
            release_polar: 1.72,
            wave_amp: 0.003,
            wave_freq: 10.0,
            lift: 0.08,
            tip_curve: 0.10,
            ..BASE_RECIPE
        },
        Hairstyle::Pixie => Recipe {
            release_polar: 1.35,
            lift: 0.45,
            layer_bonus: 0.30,
            tip_curve: 0.20,
            ..BASE_RECIPE
        },
        Hairstyle::Curly => Recipe {
            release_polar: 1.80,
            curl: 0.62,
            lift: 0.25,
            layer_bonus: 0.15,
            ..BASE_RECIPE
        },
        Hairstyle::Coily => Recipe {
            release_polar: 1.50,
            curl: 0.90,
            lift: 0.35,
            layer_bonus: 0.10,
            ..BASE_RECIPE
        },
        Hairstyle::Afro => Recipe {
            release_polar: 1.15,
            curl: 0.95,
            lift: 0.90,
            layer_bonus: 0.10,
            ..BASE_RECIPE
        },
        Hairstyle::SideSweptBangs => Recipe {
            lift: 0.08,
            layer_bonus: 0.10,
            ..BASE_RECIPE
        },
        Hairstyle::LongLayered => Recipe {
            wave_amp: 0.002,
            wave_freq: 9.0,
            lift: 0.05,
            layer_bonus: 0.45,
            ..BASE_RECIPE
        },
        Hairstyle::HighPonytail => Recipe {
            lift: 0.05,
            tie_height_bias: 0.20,
            hold_bonus: 0.20,
            ..BASE_RECIPE
        },
        Hairstyle::LowPonytail | Hairstyle::LowBun => Recipe {
            lift: 0.05,
            tie_height_bias: -0.63,
            hold_bonus: 0.40,
            ..BASE_RECIPE
        },
        Hairstyle::Bun => Recipe {
            lift: 0.05,
            tie_height_bias: -0.10,
            hold_bonus: 0.40,
            ..BASE_RECIPE
        },
        Hairstyle::HalfUp => Recipe {
            lift: 0.08,
            tie_height_bias: 0.15,
            hold_bonus: 0.30,
            ..BASE_RECIPE
        },
        Hairstyle::TwinTails => Recipe {
            lift: 0.08,
            tie_height_bias: 0.0,
            hold_bonus: 0.20,
            ..BASE_RECIPE
        },
        Hairstyle::Braid => Recipe {
            lift: 0.05,
            tie_height_bias: -0.50,
            hold_bonus: 0.30,
            ..BASE_RECIPE
        },
        Hairstyle::BraidedCrown => Recipe {
            lift: 0.05,
            hold_bonus: 0.50,
            ..BASE_RECIPE
        },
    }
}

/// Style maximum guide length in metres for `length_m`.
pub(crate) fn style_max_length(style: Hairstyle) -> f32 {
    match style {
        Hairstyle::Pixie => 0.15,
        Hairstyle::Bob => 0.24,
        Hairstyle::Afro => 0.26,
        Hairstyle::Coily => 0.32,
        Hairstyle::Lob => 0.38,
        Hairstyle::Curly => 0.48,
        Hairstyle::BraidedCrown => 0.46,
        _ => 0.85,
    }
}

/// Style minimum guide length in metres for `length_m`.
pub(crate) fn style_min_length(style: Hairstyle) -> f32 {
    match style {
        Hairstyle::Pixie => 0.06,
        Hairstyle::Afro | Hairstyle::Coily => 0.10,
        Hairstyle::Bob => 0.12,
        Hairstyle::Curly => 0.14,
        Hairstyle::Lob => 0.20,
        _ => 0.06,
    }
}

/// Material for generated guides. Default controls reproduce `HairMaterial::default()`;
/// tied styles use the authored held-groom stiffness/damping boost.
pub(crate) fn guide_material(parameters: &HairParameters) -> HairMaterial {
    let default = HairMaterial::default();
    let radius = crate::hair_parameters::physical_strand_radius(parameters);
    let (young, damping) = if parameters.uses_hold() {
        let hold = f64::from(parameters.tie_hold);
        let recipe = recipe(parameters.style);
        let holdup = (1.0 + 24.0 * hold + 8.0 * f64::from(recipe.hold_bonus)).min(1.0e12);
        (default.young_modulus * holdup, default.damping + 2.0 * hold)
    } else {
        (default.young_modulus, default.damping)
    };
    HairMaterial {
        radius,
        density: default.density,
        young_modulus: young,
        poisson_ratio: default.poisson_ratio,
        damping,
        friction: default.friction,
        air_drag: default.air_drag,
    }
}

fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

fn hash_unit(seed: u32) -> f32 {
    (hash_u32(seed) >> 8) as f32 / (1u32 << 24) as f32
}

fn hash_cell(cell: [i32; 3]) -> u32 {
    hash_u32(
        (cell[0] as u32)
            .wrapping_mul(73_856_093)
            .wrapping_add((cell[1] as u32).wrapping_mul(19_349_663))
            .wrapping_add((cell[2] as u32).wrapping_mul(83_492_791)),
    )
}

fn hash_stream(seed: u32, stream: u32, fibre: usize) -> f32 {
    hash_unit(
        seed ^ stream
            .wrapping_mul(0x9e37_79b9)
            .wrapping_add((fibre as u32).wrapping_mul(0x85eb_ca6b))
            .wrapping_add((fibre as u32) << 13),
    )
}

fn smoothstep(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn short_angle(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

fn direction(polar: f32, azim: f32) -> Vec3 {
    Vec3::new(
        polar.sin() * azim.cos(),
        polar.cos(),
        polar.sin() * azim.sin(),
    )
}

fn envelope(polar: f32, azim: f32, scale: f32) -> Vec3 {
    HEAD_CENTER + HEAD_RADII * (direction(polar, azim) * scale)
}

fn part_side(parameters: &HairParameters, x: f32) -> f32 {
    let line_x = match parameters.parting {
        Parting::None | Parting::Center => 0.0,
        Parting::Left => 0.022,
        Parting::Right => -0.022,
    };
    if x >= line_x { 1.0 } else { -1.0 }
}

fn effective_tie_height(parameters: &HairParameters, recipe: &Recipe) -> f32 {
    let bias = match parameters.resolved_tie() {
        TieStyle::HighPonytail => 0.20,
        TieStyle::LowPonytail | TieStyle::LowBun => -0.63,
        _ => recipe.tie_height_bias,
    };
    (parameters.tie_height + bias).clamp(0.0, 1.0)
}

fn tie_polar(height: f32) -> f32 {
    1.90 - 1.35 * height
}

fn tie_point(polar: f32, azim: f32) -> Vec3 {
    let radial = direction(polar, azim);
    envelope(polar, azim, GATHER_SCALE) + radial * 0.004
}

/// Orthonormal frame around a tie point: outward normal plus two lateral axes.
fn tie_basis(polar: f32, azim: f32) -> (Vec3, Vec3, Vec3) {
    let outward = direction(polar, azim);
    let mut e1 = outward.cross(Vec3::Y);
    if e1.length_squared() < 1e-4 {
        e1 = Vec3::X;
    }
    e1 = e1.normalize();
    let e2 = outward.cross(e1).normalize_or_zero();
    (outward, e1, e2)
}

/// Deterministic Vogel-spiral position inside the tie bundle cross-section. A
/// single tie point for every guide would make all 400+ guides coincide and fight
/// through self-contact; spreading them across a finite bundle keeps spacing well
/// above the capsule contact radius.
fn bundle_offset(input: &GuideInput, polar: f32, azim: f32, radius: f32) -> Vec3 {
    let (_, e1, e2) = tie_basis(polar, azim);
    let fraction = (input.index as f32 + 0.5) / input.count as f32;
    let angle = input.index as f32 * 2.399963;
    let r = radius * fraction.sqrt();
    e1 * (r * angle.cos()) + e2 * (r * angle.sin())
}

fn cubic_bezier(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, u: f32) -> Vec3 {
    let v = 1.0 - u;
    p0 * (v * v * v) + p1 * (3.0 * v * v * u) + p2 * (3.0 * v * u * u) + p3 * (u * u * u)
}

/// Mixes total guide length set by style, layering and per-guide variation.
fn target_length(parameters: &HairParameters, recipe: &Recipe, vary: f32) -> f32 {
    let base = parameters.length_m.clamp(
        style_min_length(parameters.style),
        style_max_length(parameters.style),
    );
    let layering = (parameters.layering + recipe.layer_bonus).clamp(0.0, 1.0);
    (base * (1.0 - 0.16 * layering * vary)).max(0.03)
}

/// Builds the continuous gather path from a follicle to a tie point.
#[allow(clippy::too_many_arguments)]
fn gather_point(
    root: Vec3,
    polar: f32,
    azim: f32,
    tie_polar: f32,
    tie_azim: f32,
    u: f32,
    puff: f32,
    lift: f32,
    bundle: Vec3,
) -> Vec3 {
    let e = smoothstep(u);
    let p = polar + (tie_polar - polar) * e;
    let a = azim + short_angle(azim, tie_azim) * e;
    let radial = direction(p, a);
    let scale = GATHER_SCALE + puff * (PI * u).sin() + 0.01 * lift;
    let point = envelope(p, a, scale)
        + radial * (0.004 * e + lift * 0.010 * (1.0 - u))
        + bundle * smoothstep((u - 0.25) / 0.75);
    root.lerp(point, ((u * HEAD_RADIUS_MEAN) / 0.012).min(1.0))
}

/// Arc distance along the scalp from a follicle to a tie point.
fn gather_distance(polar: f32, azim: f32, tie_polar: f32, tie_azim: f32) -> f32 {
    let angle = direction(polar, azim).angle_between(direction(tie_polar, tie_azim));
    (HEAD_RADIUS_MEAN * angle).max(0.0)
}

struct GuideInput {
    root: Vec3,
    polar: f32,
    azim: f32,
    seed: u32,
    index: usize,
    count: usize,
    length: f32,
    fringe: bool,
    tie_height: f32,
}

/// Authored dense curve plus optional texture start and hanging drape direction.
struct CurveOutput {
    points: Vec<Vec3>,
    texture_start: Option<f32>,
    /// Hanging direction (`+Z` front drape, `-Z` back drape) and the arc distance
    /// from the root from which that drape direction applies.
    drape: Option<(Vec3, f32)>,
}

impl CurveOutput {
    fn head_only(points: Vec<Vec3>, texture_start: Option<f32>) -> Self {
        Self {
            points,
            texture_start,
            drape: None,
        }
    }
}

fn build_curve(parameters: &HairParameters, recipe: &Recipe, input: &GuideInput) -> CurveOutput {
    let tie = parameters.resolved_tie();
    match tie {
        TieStyle::None => {
            if input.fringe {
                fringe_curve(parameters, recipe, input)
            } else {
                free_curve(parameters, recipe, input)
            }
        }
        TieStyle::HalfUp => {
            if input.polar < 0.95 {
                ponytail_curve(parameters, recipe, input, true)
            } else if input.fringe {
                fringe_curve(parameters, recipe, input)
            } else {
                free_curve(parameters, recipe, input)
            }
        }
        TieStyle::Ponytail | TieStyle::HighPonytail | TieStyle::LowPonytail => {
            ponytail_curve(parameters, recipe, input, input.tie_height > 0.45)
        }
        TieStyle::TwinTails => twin_tails_curve(parameters, recipe, input),
        TieStyle::Bun | TieStyle::LowBun => bun_curve(parameters, recipe, input),
        TieStyle::Braid => braid_curve(parameters, recipe, input),
        TieStyle::BraidedCrown => crown_curve(parameters, recipe, input),
        TieStyle::Auto => free_curve(parameters, recipe, input),
    }
}

fn free_curve(parameters: &HairParameters, recipe: &Recipe, input: &GuideInput) -> CurveOutput {
    let GuideInput {
        root,
        polar,
        azim,
        length,
        ..
    } = *input;
    let side = part_side(parameters, root.x);
    // Long hair cannot hang straight down at the side of the head: the shoulders
    // and torso are much wider than the head. Front hair drapes over the
    // shoulder/chest, back hair hangs behind the back, and the split follows the
    // ear line. This keeps the hanging column on one continuous body surface so
    // closest-surface projection never flips between opposite sides of the torso.
    // Preserve the root's azimuth spread: collapsing every front root onto one
    // side azimuth would stack hundreds of hanging guides on one line and make
    // the self-contact active set unsolvable at high density.
    // The anatomical ear protrudes around x = ±0.08, y = 0.66..0.71, z = 0.02..0.05.
    // Only roots in front of the ear line sweep forward; roots at/behind the ear
    // gather behind it, so no authored curve has to cross the ear.
    const EAR_LINE_Z: f32 = 0.03;
    let front_drape = root.z >= EAR_LINE_Z;
    let target = if front_drape {
        // Front/top hair stays beside the face and drapes forward over the
        // shoulder and chest; the root azimuth range maps to a fan beside the
        // face (x ≈ 0.03..0.08 m) instead of a single column.
        let side_target = if side > 0.0 { 0.55 } else { PI - 0.55 };
        azim + short_angle(azim, side_target) * 0.35 * recipe.sweep
    } else {
        // Back hair hangs behind the back. Only roots near the ear are pulled
        // toward the back-centre; centre-back roots keep their own azimuth so
        // the fan covers the full centre-back strip continuously (a fixed
        // per-side target split centre-back roots left/right and left a vertical
        // bare gap, and pulling every back root to the centre bunched them).
        let pull = 0.20 * smoothstep((azim + FRAC_PI_2).abs() / 0.45);
        azim + short_angle(azim, -FRAC_PI_2) * pull * recipe.sweep
    };
    let release = recipe.release_polar;
    let d_scalp = ((release - polar).max(0.0)) * HEAD_RADIUS_MEAN;
    let lift = (recipe.lift + parameters.volume_lift).clamp(0.0, 1.0);
    let scale = 1.0 + 0.015 * lift;
    let mut points = Vec::with_capacity(CURVE_SAMPLES + 1);
    for i in 0..=CURVE_SAMPLES {
        let d = length * i as f32 / CURVE_SAMPLES as f32;
        let transition = (d / 0.012).min(1.0);
        let point = if d <= d_scalp {
            let polar_d = (polar + d / HEAD_RADIUS_MEAN).min(PI - 0.05);
            let comb = smoothstep((d / 0.075).min(1.0));
            let azim_d = azim + short_angle(azim, target) * comb;
            let radial = direction(polar_d, azim_d);
            let lift_off = lift * 0.028 * (1.0 - smoothstep((d - 0.015) / 0.15));
            envelope(polar_d, azim_d, scale) + radial * lift_off
        } else {
            let rel_polar = (polar + d_scalp / HEAD_RADIUS_MEAN).min(PI - 0.05);
            let comb = smoothstep((d_scalp / 0.075).min(1.0));
            let rel_azim = azim + short_angle(azim, target) * comb;
            let radial = direction(rel_polar, rel_azim);
            let lift_r = lift * 0.028 * (1.0 - smoothstep((d_scalp - 0.015) / 0.15));
            let release_point = envelope(rel_polar, rel_azim, scale) + radial * lift_r;
            let h = d - d_scalp;
            let horizontal = Vec3::new(radial.x, 0.0, radial.z).normalize_or_zero();
            let inward = -horizontal
                * (recipe.tip_curve * 0.024 * smoothstep((d - 0.55 * length) / (0.45 * length)));
            // Carry root lift into the hanging section so volumised styles keep
            // their halo clear of the cheeks instead of being pushed onto them.
            let halo = horizontal
                * (lift * 0.020 * (1.0 - 0.5 * smoothstep((d - 0.6 * length) / (0.4 * length))));
            release_point + Vec3::new(0.0, -h, 0.0) + inward + halo
        };
        points.push(root.lerp(point, transition));
    }
    CurveOutput {
        points,
        texture_start: Some(0.02),
        drape: Some((
            Vec3::new(
                if front_drape {
                    side * 0.35
                } else {
                    // Continuous centre-back lateral: centre roots drape straight
                    // back instead of being pushed left/right (which opened a seam).
                    (root.x / 0.055).clamp(-1.0, 1.0) * 0.35
                },
                0.0,
                if front_drape { 1.0 } else { -1.0 },
            )
            .normalize(),
            d_scalp,
        )),
    }
}

fn fringe_curve(parameters: &HairParameters, recipe: &Recipe, input: &GuideInput) -> CurveOutput {
    let GuideInput {
        root,
        polar,
        azim,
        length,
        ..
    } = *input;
    let sweep = parameters.fringe_side_sweep.clamp(-1.0, 1.0);
    let target_azim = FRAC_PI_2 - sweep * 0.95;
    let lift = (recipe.lift + parameters.volume_lift).clamp(0.0, 1.0);
    let scale = 1.0 + 0.01 * lift;
    let hang_polar = 2.0;
    let path_arc = ((hang_polar - polar).max(0.0)) * HEAD_RADIUS_MEAN;
    let mut points = Vec::with_capacity(CURVE_SAMPLES + 1);
    for i in 0..=CURVE_SAMPLES {
        let d = length * i as f32 / CURVE_SAMPLES as f32;
        let transition = (d / 0.012).min(1.0);
        let point = if d <= path_arc {
            let polar_d = (polar + d / HEAD_RADIUS_MEAN).min(hang_polar);
            let comb = smoothstep((d / 0.07).min(1.0));
            let azim_d = azim + short_angle(azim, target_azim) * comb;
            let radial = direction(polar_d, azim_d);
            let lift_off = lift * 0.012 * (1.0 - smoothstep(d / 0.10));
            envelope(polar_d, azim_d, scale) + radial * lift_off
        } else {
            let azim_d = azim + short_angle(azim, target_azim);
            let radial = direction(hang_polar, azim_d);
            let release_point = envelope(hang_polar, azim_d, scale);
            let h = d - path_arc;
            let side = Vec3::new(radial.x, 0.0, radial.z).normalize_or_zero();
            release_point + Vec3::new(0.0, -h, 0.0) + side * (0.10 * sweep * h)
        };
        points.push(root.lerp(point, transition));
    }
    CurveOutput::head_only(points, Some(0.02))
}

#[allow(clippy::too_many_arguments)]
fn gather_samples(
    points: &mut Vec<Vec3>,
    input: &GuideInput,
    tie_polar: f32,
    tie_azim: f32,
    d_gather: f32,
    puff: f32,
    lift: f32,
    bundle: Vec3,
    length: f32,
) {
    let gather_count = if length <= d_gather {
        CURVE_SAMPLES
    } else {
        ((CURVE_SAMPLES as f32) * (d_gather / length)).round() as usize
    }
    .clamp(2, CURVE_SAMPLES);
    for i in 0..=gather_count {
        let u = i as f32 / gather_count as f32;
        points.push(gather_point(
            input.root,
            input.polar,
            input.azim,
            tie_polar,
            tie_azim,
            u,
            puff,
            lift,
            bundle,
        ));
    }
}

fn twin_tails_curve(
    parameters: &HairParameters,
    recipe: &Recipe,
    input: &GuideInput,
) -> CurveOutput {
    let side_sign = if input.root.x >= 0.0 { 1.0 } else { -1.0 };
    let tie_azim = if side_sign > 0.0 { -0.25 } else { -PI + 0.25 };
    let tie_pol = (1.35 - 0.35 * (input.tie_height - 0.75)).clamp(1.05, 1.65);
    let d_gather = gather_distance(input.polar, input.azim, tie_pol, tie_azim);
    let lift = (recipe.lift + parameters.volume_lift).clamp(0.0, 1.0);
    let puff = (1.0 - parameters.tie_tightness) * 0.12;
    let bundle = bundle_offset(
        input,
        tie_pol,
        tie_azim,
        0.004 + 0.012 * parameters.tie_tightness,
    );
    let mut points = Vec::with_capacity(CURVE_SAMPLES + 1);
    if input.length <= d_gather {
        gather_samples(
            &mut points,
            input,
            tie_pol,
            tie_azim,
            d_gather,
            puff,
            lift,
            bundle,
            input.length,
        );
        return CurveOutput::head_only(points, Some(d_gather + 0.01));
    }
    gather_samples(
        &mut points,
        input,
        tie_pol,
        tie_azim,
        d_gather,
        puff,
        lift,
        bundle,
        input.length,
    );
    let tail_len = input.length - d_gather;
    let tie = tie_point(tie_pol, tie_azim) + bundle;
    let outward = direction(tie_pol, tie_azim);
    let p1 = tie + outward * 0.045 + Vec3::new(0.0, -0.010, -0.010);
    let p2 = tie + outward * 0.035 + Vec3::new(0.0, -0.110, -0.065);
    let p3 = tie + outward * 0.030 + Vec3::new(0.0, -(tail_len + 0.070), -0.070);
    let tail_samples = CURVE_SAMPLES - points.len() + 1;
    for i in 1..=tail_samples {
        let u = i as f32 / tail_samples as f32;
        points.push(cubic_bezier(tie, p1, p2, p3, u));
    }
    CurveOutput {
        points,
        texture_start: Some(d_gather + 0.01),
        drape: Some((Vec3::new(0.0, 0.0, -1.0), d_gather + 0.015)),
    }
}

fn ponytail_curve(
    parameters: &HairParameters,
    recipe: &Recipe,
    input: &GuideInput,
    high: bool,
) -> CurveOutput {
    let tie_pol = tie_polar(input.tie_height);
    let tie_azim = -FRAC_PI_2;
    let d_gather = gather_distance(input.polar, input.azim, tie_pol, tie_azim);
    let lift = (recipe.lift + parameters.volume_lift).clamp(0.0, 1.0);
    let puff = (1.0 - parameters.tie_tightness) * 0.12;
    let bundle = bundle_offset(
        input,
        tie_pol,
        tie_azim,
        0.004 + 0.012 * parameters.tie_tightness,
    );
    let mut points = Vec::with_capacity(CURVE_SAMPLES + 1);
    if input.length <= d_gather {
        gather_samples(
            &mut points,
            input,
            tie_pol,
            tie_azim,
            d_gather,
            puff,
            lift,
            bundle,
            input.length,
        );
        return CurveOutput::head_only(points, Some(d_gather + 0.01));
    }
    gather_samples(
        &mut points,
        input,
        tie_pol,
        tie_azim,
        d_gather,
        puff,
        lift,
        bundle,
        input.length,
    );
    let tail_len = input.length - d_gather;
    let tie = tie_point(tie_pol, tie_azim) + bundle;
    let outward = direction(tie_pol, tie_azim);
    let tight = parameters.tie_tightness;
    let (p1, p2, p3) = if high {
        (
            tie + outward * 0.045 + Vec3::new(0.0, 0.020, 0.0),
            tie + outward * (0.080 + 0.020 * tight) + Vec3::new(0.0, -0.090, 0.0),
            tie + outward * 0.072 + Vec3::new(0.0, -(tail_len + 0.10), 0.0),
        )
    } else {
        (
            tie + outward * 0.030 + Vec3::new(0.0, -0.020, 0.0),
            tie + outward * (0.038 + 0.015 * tight) + Vec3::new(0.0, -0.100, 0.0),
            tie + outward * 0.030 + Vec3::new(0.0, -(tail_len + 0.06), 0.0),
        )
    };
    let tail_samples = CURVE_SAMPLES - points.len() + 1;
    for i in 1..=tail_samples {
        let u = i as f32 / tail_samples as f32;
        points.push(cubic_bezier(tie, p1, p2, p3, u));
    }
    CurveOutput {
        points,
        texture_start: Some(d_gather + 0.01),
        drape: Some((Vec3::new(0.0, 0.0, -1.0), d_gather + 0.015)),
    }
}

fn bun_curve(parameters: &HairParameters, recipe: &Recipe, input: &GuideInput) -> CurveOutput {
    let tie_pol = tie_polar(input.tie_height);
    let tie_azim = -FRAC_PI_2;
    let d_gather = gather_distance(input.polar, input.azim, tie_pol, tie_azim);
    let lift = (recipe.lift + parameters.volume_lift).clamp(0.0, 1.0);
    let puff = (1.0 - parameters.tie_tightness) * 0.12;
    let bundle = bundle_offset(
        input,
        tie_pol,
        tie_azim,
        0.004 + 0.012 * parameters.tie_tightness,
    );
    let mut points = Vec::with_capacity(CURVE_SAMPLES + 1);
    if input.length <= d_gather + 0.02 {
        gather_samples(
            &mut points,
            input,
            tie_pol,
            tie_azim,
            d_gather,
            puff,
            lift,
            bundle,
            input.length,
        );
        return CurveOutput::head_only(points, None);
    }
    gather_samples(
        &mut points,
        input,
        tie_pol,
        tie_azim,
        d_gather,
        puff,
        lift,
        bundle,
        input.length,
    );
    let tie = tie_point(tie_pol, tie_azim) + bundle;
    let outward = direction(tie_pol, tie_azim);
    let mut e1 = outward.cross(Vec3::Y);
    if e1.length_squared() < 1e-4 {
        e1 = Vec3::X;
    }
    e1 = e1.normalize();
    let e2 = outward.cross(e1).normalize_or_zero();
    let tight = parameters.tie_tightness;
    let ring_center = tie + outward * (0.030 + 0.008 * tight);
    let ring_radius = 0.018 + 0.014 * hash_stream(input.seed, 0x77, 0);
    let axial = (hash_stream(input.seed, 0x79, 0) - 0.5) * 0.020;
    let turns = 1.1 + 1.6 * tight;
    let phase = hash_stream(input.seed, 0x33, 0) * TAU;
    let tail_samples = CURVE_SAMPLES - points.len() + 1;
    for i in 1..=tail_samples {
        let u = i as f32 / tail_samples as f32;
        let blend = smoothstep(u / 0.22);
        let angle = phase + TAU * turns * u;
        let ring =
            ring_center + (e1 * angle.cos() + e2 * angle.sin()) * ring_radius + outward * axial;
        points.push(tie.lerp(ring, blend));
    }
    CurveOutput::head_only(points, None)
}

fn braid_curve(parameters: &HairParameters, recipe: &Recipe, input: &GuideInput) -> CurveOutput {
    let tie_pol = tie_polar(input.tie_height);
    let tie_azim = -FRAC_PI_2;
    let d_gather = gather_distance(input.polar, input.azim, tie_pol, tie_azim);
    let lift = (recipe.lift + parameters.volume_lift).clamp(0.0, 1.0);
    let puff = (1.0 - parameters.tie_tightness) * 0.12;
    let bundle = bundle_offset(
        input,
        tie_pol,
        tie_azim,
        0.003 + 0.008 * parameters.tie_tightness,
    );
    let mut points = Vec::with_capacity(CURVE_SAMPLES + 1);
    if input.length <= d_gather + 0.02 {
        gather_samples(
            &mut points,
            input,
            tie_pol,
            tie_azim,
            d_gather,
            puff,
            lift,
            bundle,
            input.length,
        );
        return CurveOutput::head_only(points, Some(d_gather + 0.01));
    }
    gather_samples(
        &mut points,
        input,
        tie_pol,
        tie_azim,
        d_gather,
        puff,
        lift,
        bundle,
        input.length,
    );
    let tie = tie_point(tie_pol, tie_azim) + bundle;
    let tight = parameters.tie_tightness;
    let plait_len = 0.070 - 0.025 * tight;
    let amplitude = 0.010 + 0.012 * tight;
    let slot = ((input.index as f32 + 0.5) / input.count as f32).sqrt();
    let phase = input.index as f32 * 2.399963 + hash_stream(input.seed, 0x55, 0) * 0.9;
    let lateral_amp = amplitude * (0.35 + 0.65 * slot);
    let tail_len = input.length - d_gather;
    let tail_samples = CURVE_SAMPLES - points.len() + 1;
    for i in 1..=tail_samples {
        let u = i as f32 / tail_samples as f32;
        let a = u * tail_len;
        let center = tie + Vec3::new(0.0, -a, -0.010 - 0.025 * smoothstep(a / 0.15));
        let angle = TAU * a / plait_len + phase;
        let taper = 1.0 - 0.55 * smoothstep((u - 0.82) / 0.18);
        let lateral = lateral_amp * angle.sin() * taper;
        let radial = lateral_amp * 0.8 * angle.cos() * taper;
        points.push(center + Vec3::new(lateral, 0.0, radial));
    }
    CurveOutput {
        points,
        texture_start: Some(d_gather + 0.01),
        drape: Some((Vec3::new(0.0, 0.0, -1.0), d_gather + 0.015)),
    }
}

fn crown_curve(parameters: &HairParameters, recipe: &Recipe, input: &GuideInput) -> CurveOutput {
    let guide_pol = input.polar;
    let guide_azim = input.azim;
    let band_polar = (1.05 - 0.35 * (input.tie_height - 0.75)).clamp(0.80, 1.35);
    let tight = parameters.tie_tightness;
    let plait_len = 0.070 - 0.025 * tight;
    let slot = ((input.index as f32 + 0.5) / input.count as f32).sqrt();
    let phase = input.index as f32 * 2.399963 + hash_stream(input.seed, 0x55, 0) * 0.7;
    let lift = (recipe.lift + parameters.volume_lift).clamp(0.0, 1.0);
    let mut points = Vec::with_capacity(CURVE_SAMPLES + 1);
    for i in 0..=CURVE_SAMPLES {
        let d = input.length * i as f32 / CURVE_SAMPLES as f32;
        let transition = (d / 0.012).min(1.0);
        let approach = smoothstep(d / 0.06);
        let polar_d = (guide_pol + (band_polar - guide_pol) * approach).clamp(0.35, 2.10);
        let sweep_angle = ((d - 0.04).max(0.0)) / 0.105;
        let azim_d = guide_azim + sweep_angle;
        let wobble_arc = (d - 0.04).max(0.0);
        let wobble = TAU * wobble_arc / plait_len + phase;
        let wobble_gate = approach * smoothstep(wobble_arc / 0.05);
        // Spread the overlapping crown-braid passes across a finite cross-section
        // so guides do not stack at the same band point (which would make the
        // contact active set unsolvable) and the braid reads as a thicker ridge.
        let polar_w =
            (polar_d + (0.050 + 0.035 * slot) * wobble.sin() * wobble_gate).clamp(0.35, 2.10);
        let scale = 0.985
            + (0.045 + 0.035 * slot) * tight * (0.5 + 0.5 * wobble.cos()) * wobble_gate
            + 0.020 * lift;
        let radial = direction(polar_w, azim_d);
        let point = envelope(polar_w, azim_d, scale)
            + radial
                * (0.004
                    + 0.010 * slot
                    + (0.007 + 0.008 * slot) * tight * wobble.cos() * wobble_gate
                    + lift * 0.012 * (1.0 - approach));
        points.push(input.root.lerp(point, transition));
    }
    CurveOutput::head_only(points, None)
}

/// Applies deterministic wave and curl offsets along a transported frame.
fn apply_texture(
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
        let e2 = t.cross(e1).normalize_or_zero();
        let mut offset = Vec3::ZERO;
        if wave_amp > 1e-6 && wave_freq > 1e-6 {
            let angle = TAU * wave_freq * s + phase0;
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

/// Arc-length resampling to the fixed 21-node guide topology.
fn resample(points: &[Vec3], target: f32) -> Result<Vec<[f64; 3]>, &'static str> {
    if points.len() < 2 {
        return Err("procedural hair curve has fewer than two samples");
    }
    let mut arc = vec![0.0f32];
    for pair in points.windows(2) {
        let step = pair[0].distance(pair[1]);
        if !step.is_finite() || !pair[1].is_finite() {
            return Err("procedural hair curve has nonfinite coordinates");
        }
        arc.push(arc.last().copied().unwrap_or(0.0) + step);
    }
    let total = arc.last().copied().unwrap_or(0.0).min(target);
    if total <= 1e-4 {
        return Err("procedural hair curve has degenerate arc length");
    }
    let mut out = Vec::with_capacity(GUIDE_NODES);
    for j in 0..GUIDE_NODES {
        let distance = total * j as f32 / (GUIDE_NODES - 1) as f32;
        let k = arc
            .partition_point(|a| *a < distance)
            .clamp(1, arc.len() - 1);
        let span = arc[k] - arc[k - 1];
        let t = if span > 1e-12 {
            (distance - arc[k - 1]) / span
        } else {
            0.0
        };
        out.push(points[k - 1].lerp(points[k], t).to_array().map(f64::from));
    }
    Ok(out)
}

#[derive(Clone, Copy)]
struct Follicle {
    cell: [i32; 3],
    root: Vec3,
    vertex: usize,
}

fn sample_follicles(
    body: &[SceneVertex],
    indices: &[u32],
    parameters: &HairParameters,
) -> Result<Vec<Follicle>, &'static str> {
    let mut normals = vec![Vec3::ZERO; body.len()];
    for triangle in indices.chunks_exact(3) {
        let [a, b, c] = [
            triangle[0] as usize,
            triangle[1] as usize,
            triangle[2] as usize,
        ];
        if a >= body.len() || b >= body.len() || c >= body.len() {
            return Err("scalp index outside body mesh");
        }
        let normal = (Vec3::from_array(body[b].position) - Vec3::from_array(body[a].position))
            .cross(Vec3::from_array(body[c].position) - Vec3::from_array(body[a].position));
        for i in [a, b, c] {
            normals[i] += normal;
        }
    }
    let front_y = 0.775 + 0.04 * (parameters.hairline_height - 0.5);
    let temple_x = 0.075 + 0.06 * (parameters.temple_recession - 0.5);
    let part_x = parameters.parting.line_x();
    let part_min_z = 0.10 - 0.09 * parameters.parting_depth;
    let part_half = 0.006 + 0.006 * parameters.parting_depth;
    let cell_size = 0.010 / parameters.density.clamp(0.35, 1.7).sqrt();
    let mut cells: BTreeMap<[i32; 3], (Vec3, usize)> = BTreeMap::new();
    for (i, vertex) in body.iter().enumerate() {
        let p = Vec3::from_array(vertex.position);
        let normal = normals[i].normalize_or_zero();
        let outward = normal.dot((p - SCALP_NORMAL_CENTER).normalize_or_zero()) > 0.5;
        let scalp = p.y > SCALP_Y_MIN
            && (p.z < SCALP_FRONT_Z || p.y > front_y || p.x.abs() > temple_x)
            && outward;
        if !scalp {
            continue;
        }
        if let Some(line_x) = part_x
            && p.z > part_min_z
            && (p.x - line_x).abs() < part_half
        {
            continue;
        }
        let cell = p.to_array().map(|x| (x / cell_size).floor() as i32);
        cells.entry(cell).or_insert((p + normal * 0.001, i));
    }
    if cells.is_empty() {
        return Err("hairline and parting exclude every scalp follicle");
    }
    let target = parameters.bounded_guide_count().min(cells.len());
    let mut selected: Vec<(u32, [i32; 3], Vec3, usize)> = cells
        .into_iter()
        .map(|(cell, (root, vertex))| (hash_cell(cell), cell, root, vertex))
        .collect();
    if selected.len() > target {
        selected.sort_by_key(|entry| (entry.0, entry.1));
        selected.truncate(target);
    }
    selected.sort_by_key(|entry| entry.1);
    Ok(selected
        .into_iter()
        .map(|(_, cell, root, vertex)| Follicle { cell, root, vertex })
        .collect())
}

/// Pushes a point out of the collider along a chosen horizontal drape direction.
/// Used for hanging hair so it lies on the front or back body silhouette instead
/// of being pulled into gaps between arm and torso by a nearest-normal push.
fn push_out_along(
    collider: &TriangleMesh,
    point: Vec3,
    direction: Vec3,
    clearance: f64,
) -> Result<Vec3, &'static str> {
    let mut p = point;
    for _ in 0..24 {
        let (signed, _) = collider.signed_distance_closed(p.to_array().map(f64::from))?;
        if signed >= clearance {
            return Ok(p);
        }
        let step = ((clearance - signed) as f32).clamp(0.0005, 0.06) * 1.15 + 0.0005;
        p += direction * step;
    }
    let array = p.to_array();
    let (surface, normal) = collider.closest_surface(array.map(f64::from))?;
    let delta: [f64; 3] = std::array::from_fn(|a| f64::from(array[a]) - surface[a]);
    let signed: f64 = (0..3).map(|a| delta[a] * normal[a]).sum();
    let normal = Vec3::from_array(normal.map(|x| x as f32));
    Ok(p + normal * ((clearance - signed).max(0.0) as f32))
}

/// Generates and fits the guide curves for non-default geometry parameters.
#[allow(clippy::too_many_lines)]
pub(crate) fn generate_guides(
    body: &[SceneVertex],
    indices: &[u32],
    body_parameters: BodyParameters,
    parameters: &HairParameters,
    collider: &TriangleMesh,
) -> Result<GeneratedGuides, &'static str> {
    parameters.validate()?;
    if parameters.geometry_is_default() {
        return Err("default hair parameters must use the canonical groom path");
    }
    let follicles = sample_follicles(body, indices, parameters)?;
    let style_recipe = recipe(parameters.style);
    let tie_height = effective_tie_height(parameters, &style_recipe);
    let body_default = body_parameters == BodyParameters::default();
    let morph = |p: [f64; 3]| {
        if body_default {
            p
        } else {
            body_parameters
                .transform(p.map(|x| x as f32))
                .map(f64::from)
        }
    };
    let material = guide_material(parameters);
    let tie = parameters.resolved_tie();
    let fringe_allowed = matches!(tie, TieStyle::None | TieStyle::HalfUp);
    let mut rods = Vec::with_capacity(follicles.len());
    let mut roots = Vec::with_capacity(follicles.len());
    let mut root_bindings = Vec::with_capacity(follicles.len());
    let guide_count = follicles.len();
    for (index, follicle) in follicles.iter().enumerate() {
        let local = (follicle.root - HEAD_CENTER) / HEAD_RADII;
        let local_len = local.length().max(1e-6);
        let polar = (local.y / local_len).clamp(-1.0, 1.0).acos();
        let azim = if local.x.abs() + local.z.abs() < 0.05 {
            -FRAC_PI_2
        } else {
            local.z.atan2(local.x)
        };
        let vary = hash_stream(follicle.cell_seed(), 0x51ED, 0) * 2.0 - 1.0;
        let length = target_length(parameters, &style_recipe, vary);
        let is_fringe = fringe_allowed
            && parameters.fringe_length_m > 0.0
            && follicle.root.z > 0.03
            && follicle.root.x.abs() < parameters.fringe_width_m;
        let guide_len = if is_fringe {
            // Lower hairline roots have less forehead to cross: scale the
            // requested fringe length by root height so bangs stop above the
            // eyes instead of covering them.
            let root_factor = 0.55 + 0.45 * (1.0 - smoothstep((polar - 0.60) / 0.70));
            length
                .min(parameters.fringe_length_m * root_factor * (1.0 + 0.15 * vary))
                .max(0.03)
        } else {
            length
        };
        let input = GuideInput {
            root: follicle.root,
            polar,
            azim,
            seed: follicle.cell_seed(),
            index,
            count: guide_count,
            length: guide_len,
            fringe: is_fringe,
            tie_height,
        };
        let curve = build_curve(parameters, &style_recipe, &input);
        let textured = match curve.texture_start {
            Some(start) => {
                apply_texture(&curve.points, parameters, &style_recipe, input.seed, start)
            }
            None => curve.points,
        };
        // Project the dense authored curve outside the exact collider before
        // arc-length resampling, so long hair drapes smoothly over shoulders,
        // chest and back instead of relying on a few node pushes that would
        // leave uneven rest segments and a stiff, contact-loaded start state.
        let mut projected: Vec<Vec3> = textured
            .iter()
            .map(|p| Vec3::from_array(morph(p.to_array().map(f64::from)).map(|x| x as f32)))
            .collect();
        let mut arc = 0.0f32;
        let mut raw_previous = projected[0];
        for i in 1..projected.len() {
            let raw = projected[i];
            arc += raw.distance(raw_previous);
            raw_previous = raw;
            if let Some((direction, from)) = curve.drape
                && arc >= from
            {
                projected[i] = push_out_along(collider, raw, direction, DRAPE_CLEARANCE)?;
                continue;
            }
            let array = raw.to_array();
            let (surface, normal) = collider.closest_surface(array.map(f64::from))?;
            let delta: [f64; 3] = std::array::from_fn(|a| f64::from(array[a]) - surface[a]);
            let signed: f64 = (0..3).map(|a| delta[a] * normal[a]).sum();
            if signed < CURVE_CLEARANCE {
                let normal = Vec3::from_array(normal.map(|x| x as f32));
                projected[i] = raw + normal * (CURVE_CLEARANCE - signed) as f32;
            }
        }
        let mut points: Vec<[f64; 3]> = resample(&projected, guide_len)?;
        // Keep the authored rest curve outside the exact anatomical collider,
        // using the same drape direction for hanging nodes as the dense curve.
        let mut arc = 0.0f32;
        let mut previous = points[0];
        for point in points.iter_mut().skip(1) {
            let raw = *point;
            arc += Vec3::from_array(raw.map(|x| x as f32))
                .distance(Vec3::from_array(previous.map(|x| x as f32)));
            previous = raw;
            if let Some((direction, from)) = curve.drape
                && arc >= from - 0.004
            {
                let pushed = push_out_along(
                    collider,
                    Vec3::from_array(raw.map(|x| x as f32)),
                    direction,
                    DRAPE_CLEARANCE,
                )?;
                *point = pushed.to_array().map(f64::from);
                continue;
            }
            let (surface, normal) = collider.closest_surface(raw)?;
            let delta: [f64; 3] = std::array::from_fn(|a| raw[a] - surface[a]);
            let signed: f64 = (0..3).map(|a| delta[a] * normal[a]).sum();
            if signed < CURVE_CLEARANCE {
                for axis in 0..3 {
                    point[axis] += normal[axis] * (CURVE_CLEARANCE - signed);
                }
            }
        }
        let mut fitted = collider.fit_authored_guide(&points, CURVE_CLEARANCE);
        // Concave shoulder/armpit/hip creases can still trap the fitter. Retry
        // with the authored curve lifted slightly further off the body along the
        // drape direction (or radially for head-only curves); the original
        // failure is reported if every retry also fails.
        let lift = curve.drape.map_or_else(
            || Vec3::from_array(points[points.len() / 2].map(|x| x as f32)).normalize_or_zero(),
            |(direction, _)| direction,
        );
        for extra in [0.004f32, 0.008] {
            if fitted.is_ok() {
                break;
            }
            let mut lifted = points.clone();
            for point in lifted.iter_mut().skip(1) {
                let raw = Vec3::from_array((*point).map(|x| x as f32));
                *point = (raw + lift * extra).to_array().map(f64::from);
            }
            fitted = collider.fit_authored_guide(&lifted, CURVE_CLEARANCE);
            if fitted.is_ok() {
                points = lifted;
            }
        }
        let fitted = match fitted {
            Ok(fitted) => fitted,
            Err(error) => {
                if std::env::var_os("VOXY_HAIR_FIT_DIAG").is_some() {
                    let inside = points
                        .iter()
                        .skip(1)
                        .filter(|p| {
                            collider
                                .signed_distance_closed(**p)
                                .is_ok_and(|(signed, _)| signed < CURVE_CLEARANCE)
                        })
                        .count();
                    eprintln!(
                        "FIT DIAG guide={index} root={:?} polar={polar:.3} azim={azim:.3} len={guide_len:.3} fringe={is_fringe} inside={inside} points={points:?}",
                        follicle.root.to_array()
                    );
                    let crossings: Vec<usize> = points
                        .windows(2)
                        .enumerate()
                        .filter_map(|(segment, pair)| {
                            let start = if segment == 0 {
                                std::array::from_fn(|k| 0.85 * pair[0][k] + 0.15 * pair[1][k])
                            } else {
                                pair[0]
                            };
                            collider
                                .first_segment_hit(start, pair[1])
                                .ok()
                                .flatten()
                                .map(|_| segment)
                        })
                        .collect();
                    let clearances: Vec<String> = points
                        .iter()
                        .skip(1)
                        .filter_map(|p| {
                            collider
                                .signed_distance_closed(*p)
                                .ok()
                                .map(|(signed, _)| format!("{signed:.4}"))
                        })
                        .collect();
                    eprintln!("FIT DIAG crossings={crossings:?} clearances={clearances:?}");
                }
                return Err(error);
            }
        };
        rods.push(HairRod::new(fitted, material)?);
        let source = Vec3::from_array(body[follicle.vertex].position);
        let mapped_source =
            Vec3::from_array(morph(source.to_array().map(f64::from)).map(|x| x as f32));
        let mapped_root =
            Vec3::from_array(morph(follicle.root.to_array().map(f64::from)).map(|x| x as f32));
        roots.push(mapped_root);
        root_bindings.push((follicle.vertex, mapped_root - mapped_source));
    }
    Ok(GeneratedGuides {
        roots,
        root_bindings,
        rods,
    })
}

impl Follicle {
    fn cell_seed(&self) -> u32 {
        hash_cell(self.cell) ^ 0x9e37_79b9
    }
}

/// Computes follower offsets relative to each guide frame. All-default follower
/// controls reproduce the canonical golden-angle distribution and skin clearance
/// exactly; otherwise clumping, frizz and flyaways are layered on top.
pub(crate) fn render_follower_offsets(
    rods: &[HairRod],
    surface: &TriangleMesh,
    parameters: &HairParameters,
) -> Result<Vec<Vec<Vec3>>, &'static str> {
    let default_followers = parameters.followers_are_default();
    let frizz = parameters.frizz.clamp(0.0, 1.0);
    let flyaways = parameters.flyaways.clamp(0.0, 1.0);
    let clump_strength = parameters.clump_strength.clamp(0.0, 1.0);
    let clump_size = parameters.clump_size.clamp(0.0, 1.0);
    let n_clumps = (2.0 + ((1.0 - clump_size) * 10.0).round()) as usize;
    let mut result = Vec::with_capacity(rods.len());
    for (guide, rod) in rods.iter().enumerate() {
        let positions = rod.positions();
        let orientations = rod.orientations();
        let seed = hash_u32((guide as u32).wrapping_mul(0x9e37_79b9) ^ 0xA5A5_5A5A);
        let mut offsets = Vec::with_capacity(positions.len() * FOLLOWERS_PER_GUIDE);
        for (j, p) in positions.iter().enumerate() {
            let q = orientations[j.min(orientations.len() - 1)];
            let frame = Quat::from_array(q.map(|x| x as f32));
            let center = Vec3::from_array(p.map(|x| x as f32));
            let t = j as f32 / (positions.len() - 1) as f32;
            let spread = 0.005 * (1.0 - 0.3 * t);
            for fibre in 0..FOLLOWERS_PER_GUIDE {
                let local = if default_followers {
                    let angle = fibre as f32 * 2.399963;
                    let radius =
                        spread * ((fibre as f32 + 0.5) / FOLLOWERS_PER_GUIDE as f32).sqrt();
                    Vec3::new(angle.cos() * radius, angle.sin() * radius, 0.0)
                } else {
                    let clump = fibre % n_clumps;
                    let spread_mul = 1.0 + 0.45 * frizz + 0.25 * clump_strength;
                    let base = spread * spread_mul;
                    let clump_angle = clump as f32 * 2.399963 + hash_stream(seed, 1, clump) * 0.6;
                    let clump_radius = base * ((clump as f32 + 0.5) / n_clumps as f32).sqrt();
                    let scatter = base * 0.55 * (1.0 - 0.80 * clump_strength);
                    let a = hash_stream(seed, 2, fibre) * TAU;
                    let r = scatter * hash_stream(seed, 3, fibre).sqrt();
                    let mut local = Vec3::new(
                        clump_angle.cos() * clump_radius + a.cos() * r,
                        clump_angle.sin() * clump_radius + a.sin() * r,
                        0.0,
                    );
                    if frizz > 0.0 {
                        let amp = 0.0035 * frizz * (0.4 + 0.6 * t);
                        local += Vec3::new(
                            (hash_stream(seed, 4, fibre) * 2.0 - 1.0) * amp * 1.6,
                            (hash_stream(seed, 5, fibre) * 2.0 - 1.0) * amp * 1.6,
                            (hash_stream(seed, 6, fibre) * 2.0 - 1.0) * amp * 1.2,
                        );
                    }
                    if flyaways > 0.0 && hash_stream(seed, 7, fibre) < flyaways * 0.35 {
                        let angle = if local.length_squared() > 1e-12 {
                            local.y.atan2(local.x)
                        } else {
                            hash_stream(seed, 12, fibre) * TAU
                        };
                        let radial = Vec3::new(angle.cos(), angle.sin(), 0.0);
                        let extra = 0.006 + 0.016 * hash_stream(seed, 8, fibre);
                        local += radial * extra
                            + Vec3::new(
                                (hash_stream(seed, 9, fibre) * 2.0 - 1.0) * 0.004,
                                (hash_stream(seed, 10, fibre) * 2.0 - 1.0) * 0.006,
                                (hash_stream(seed, 11, fibre) * 2.0 - 1.0) * 0.004,
                            );
                    }
                    local
                };
                let mut point = center + frame * local;
                let (nearest, normal) = surface.closest_surface(point.to_array().map(f64::from))?;
                let normal = Vec3::from_array(normal.map(|x| x as f32));
                let gap = (point - Vec3::from_array(nearest.map(|x| x as f32))).dot(normal);
                if gap < FOLLOWER_CLEARANCE {
                    point += normal * (FOLLOWER_CLEARANCE - gap);
                }
                offsets.push(frame.conjugate() * (point - center));
            }
        }
        result.push(offsets);
    }
    Ok(result)
}

#[cfg(test)]
#[path = "hair_generator_unit_tests.rs"]
mod unit_tests;
