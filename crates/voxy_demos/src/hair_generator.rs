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
mod recipes;
mod texture;
#[path = "hair_generator_tied.rs"]
mod tied;
use recipes::{Recipe, recipe};
pub(crate) use recipes::{style_max_length, style_min_length};
use texture::apply_texture;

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
    /// Per-guide flag: `true` for authored wrap/tie-band coils (darker fibre
    /// colour through `wrap_band_darkness`).
    pub(crate) wrap_guides: Vec<bool>,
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

pub(crate) fn undercoat(guide: usize, fibre: usize) -> bool {
    hash_stream(guide as u32, 288, fibre) < 0.43
}

pub(crate) fn hash_stream(seed: u32, stream: u32, fibre: usize) -> f32 {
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
        TieStyle::Chignon => -0.58,
        TieStyle::HalfUpBun => 0.15,
        TieStyle::BraidedBun => -0.05,
        _ => recipe.tie_height_bias,
    };
    (parameters.tie_height + bias).clamp(0.0, 1.0)
}

pub(crate) fn tie_origin(parameters: &HairParameters) -> Vec3 {
    let h = effective_tie_height(parameters, &recipe(parameters.style));
    tie_point(tie_polar(h), -FRAC_PI_2)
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

/// Precomputed wrap/tie-band guide: a short hair wrap that encircles the
/// gathered bundle at the tie, bun base or braid top.
#[derive(Clone, Copy)]
struct WrapInput {
    /// Tie point used for the gather path.
    tie_polar: f32,
    tie_azim: f32,
    /// Ring centre and axis (bundle/tail direction).
    center: Vec3,
    axis: Vec3,
    radius: f32,
    axial: f32,
    phase: f32,
    turns: f32,
    puff: f32,
    lift: f32,
    bundle: Vec3,
}

#[derive(Clone, Copy)]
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
    wrap: Option<WrapInput>,
    /// Short fine hairline baby-hair guide.
    baby: bool,
}

/// Authored dense curve plus optional texture start and hanging drape direction.
struct CurveOutput {
    points: Vec<Vec3>,
    texture_start: Option<f32>,
    /// Hanging direction (`+Z` front drape, `-Z` back drape) and the arc distance
    /// from the root from which that drape direction applies.
    drape: Option<(Vec3, f32)>,
    /// Overrides the resample target length (used by wrap guides so the whole
    /// ring is kept instead of being truncated to the style guide length).
    resample_target: Option<f32>,
}

impl CurveOutput {
    fn head_only(points: Vec<Vec3>, texture_start: Option<f32>) -> Self {
        Self {
            points,
            texture_start,
            drape: None,
            resample_target: None,
        }
    }
}

fn build_curve(parameters: &HairParameters, recipe: &Recipe, input: &GuideInput) -> CurveOutput {
    if input.baby {
        return baby_curve(parameters, input);
    }
    if let Some(wrap) = input.wrap {
        return tied::wrap_curve(parameters, recipe, input, wrap);
    }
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
                tied::ponytail_curve(parameters, recipe, input, true)
            } else if input.fringe {
                fringe_curve(parameters, recipe, input)
            } else {
                free_curve(parameters, recipe, input)
            }
        }
        TieStyle::Ponytail | TieStyle::HighPonytail | TieStyle::LowPonytail => {
            tied::ponytail_curve(parameters, recipe, input, input.tie_height > 0.45)
        }
        TieStyle::TwinTails => tied::twin_tails_curve(parameters, recipe, input),
        TieStyle::Bun | TieStyle::LowBun => tied::bun_curve(parameters, recipe, input),
        TieStyle::Braid => tied::braid_curve(parameters, recipe, input),
        TieStyle::FishtailBraid => tied::fishtail_curve(parameters, recipe, input),
        TieStyle::SpaceBuns => tied::space_buns_curve(parameters, recipe, input),
        TieStyle::BraidedCrown => tied::crown_curve(parameters, recipe, input),
        TieStyle::FrenchBraid => tied::french_braid_curve(parameters, recipe, input, false),
        TieStyle::DutchBraid => tied::french_braid_curve(parameters, recipe, input, true),
        TieStyle::BraidedBun => tied::braided_bun_curve(parameters, recipe, input),
        TieStyle::Chignon => tied::chignon_curve(parameters, recipe, input),
        TieStyle::HalfUpBun => {
            if input.polar < 0.95 {
                tied::half_up_bun_curve(parameters, recipe, input)
            } else if input.fringe {
                fringe_curve(parameters, recipe, input)
            } else {
                free_curve(parameters, recipe, input)
            }
        }
        TieStyle::BubblePonytail => tied::bubble_ponytail_curve(parameters, recipe, input),
        TieStyle::BraidedHalfUp => {
            if input.polar < 0.95 {
                tied::braid_curve(parameters, recipe, input)
            } else if input.fringe {
                fringe_curve(parameters, recipe, input)
            } else {
                free_curve(parameters, recipe, input)
            }
        }
        TieStyle::LooseTendrils => tied::loose_tendrils_curve(parameters, recipe, input),
        TieStyle::FishtailCrown => tied::fishtail_crown_curve(parameters, recipe, input),
        TieStyle::Auto => free_curve(parameters, recipe, input),
    }
}

/// Short, fine hairline baby-hair guide: leaves the follicle along the scalp
/// surface, droops with gravity and sweeps slightly along the hairline. Bounded
/// to `baby_hair_length_m`; the fitter keeps it outside the body collider.
fn baby_curve(parameters: &HairParameters, input: &GuideInput) -> CurveOutput {
    // Wispy hairline fuzz: per-guide length, droop, sweep and curl vary so the
    // baby hairs read as irregular fine wisps instead of a uniform short row.
    let irregularity = parameters.hairline_irregularity.clamp(0.0, 1.0);
    let length = parameters.baby_hair_length_m.clamp(0.008, 0.050)
        * (0.68 + 0.64 * hash_stream(input.seed, 0xBE, 0));
    let outward = direction(input.polar, input.azim);
    // Tangent around the head at the root (increasing azimuth).
    let tangent = Vec3::new(-input.azim.sin(), 0.0, input.azim.cos());
    let side = if input.root.x >= 0.0 { 1.0 } else { -1.0 };
    let phase = hash_stream(input.seed, 0xBA, 0) * TAU;
    // Front wisps sweep outwards into the hairline. The azimuthal
    // tangent points towards negative X at the forehead.
    let frontal = input.root.z >= SCALP_FRONT_Z;
    let droop = if frontal { -0.42 } else { 0.58 } + 0.34 * hash_stream(input.seed, 0xBB, 0);
    let side = if frontal { -side } else { side };
    let sweep = (0.26 + 0.42 * hash_stream(input.seed, 0xBC, 0)) * (1.0 + 0.35 * irregularity);
    let curl = (0.0020 + 0.0030 * hash_stream(input.seed, 0xBD, 0)) * (1.0 + 0.8 * irregularity);
    let curl2 = 0.0012 + 0.0018 * hash_stream(input.seed, 0xBF, 0);
    let mut points = Vec::with_capacity(CURVE_SAMPLES + 1);
    for i in 0..=CURVE_SAMPLES {
        let u = i as f32 / CURVE_SAMPLES as f32;
        let d = u * length;
        let wobble = ((u * 7.0 + phase).sin() * curl + (u * 13.0 + phase * 1.7).sin() * curl2) * u;
        let offset = outward * (0.0035 * smoothstep(u / 0.35) + 0.0030 * u)
            + Vec3::new(0.0, -droop * d, 0.0)
            + tangent * (side * sweep * d)
            + Vec3::new(wobble * phase.cos(), 0.0, wobble * phase.sin());
        points.push(input.root + offset);
    }
    CurveOutput {
        points,
        texture_start: None,
        drape: None,
        resample_target: None,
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
        let layered = parameters.style == Hairstyle::SoftWaves
            && parameters.fringe_length_m > 0.0
            && root.x.abs() < parameters.fringe_width_m;
        let angle = if layered { 0.36 } else { 0.55 };
        let side_target = if side > 0.0 { angle } else { PI - angle };
        let sweep = if layered { 0.88 } else { 0.35 * recipe.sweep };
        azim + short_angle(azim, side_target) * sweep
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
        resample_target: None,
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
    // Centre-parting with no explicit sweep opens the fringe as two curtain
    // halves: left roots sweep toward +X, right roots toward -X.
    let curtain = parameters.parting == Parting::Center && parameters.fringe_side_sweep == 0.0;
    let sweep = if curtain {
        if root.x >= 0.0 { 0.55 } else { -0.55 }
    } else {
        parameters.fringe_side_sweep.clamp(-1.0, 1.0)
    };
    let target_azim = FRAC_PI_2 - sweep * 0.95;
    // Keep some separation between neighbouring fringe roots as they turn.
    let target_azim = if parameters.style == Hairstyle::SoftWaves {
        // Sweep neighbouring follicles together rather than pointing
        // them all at the same spot on the brow.
        let side = ((root.x - parameters.parting.line_x().unwrap_or(0.0)) / 0.023).clamp(-1., 1.);
        let sweep = 0.31 * side + 0.54 * parameters.fringe_side_sweep;
        azim + short_angle(azim, target_azim) * 0.22 - sweep
            + 0.044 * (root.x * 158. + root.z * 38.).sin()
    } else {
        target_azim
    };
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
            let mut lift_off = lift * 0.012 * (1.0 - smoothstep(d / 0.10));
            if parameters.style == Hairstyle::SoftWaves {
                lift_off += (PI * d / length).sin() * (0.002 + 0.0015 * (root.x * 180.).sin());
            }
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
    // A full wave is much larger than the short fringe's bend radius.
    // Let the authored comb arc set its shape instead.
    CurveOutput::head_only(
        points,
        (parameters.style != Hairstyle::SoftWaves).then_some(0.02),
    )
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

/// Front hairline height at lateral position `x`, including the widow's-peak
/// V shape and deterministic hairline wobble. At default controls
/// (`widow_peak = 0.5`, `hairline_irregularity = 0`) this is exactly
/// `0.775 + 0.04·(hairline_height − 0.5)`.
fn shaped_front_y(parameters: &HairParameters, x: f32) -> f32 {
    let base = 0.775 + 0.04 * (parameters.hairline_height - 0.5);
    let peak = (-(x / 0.030).powi(2)).exp();
    let widow = (parameters.widow_peak - 0.5) * 2.0;
    let irregularity = parameters.hairline_irregularity.clamp(0.0, 1.0);
    let wobble =
        0.012 * irregularity * ((x * 95.0 + 0.7).sin() * 0.6 + (x * 165.0 + 2.1).sin() * 0.4);
    base - widow * 0.018 * peak + wobble
}

/// Temple hairline position at depth `z` with deterministic wobble. Defaults
/// reproduce `0.075 + 0.06·(temple_recession − 0.5)` exactly.
fn shaped_temple_x(parameters: &HairParameters, z: f32) -> f32 {
    let base = 0.075 + 0.06 * (parameters.temple_recession - 0.5);
    let irregularity = parameters.hairline_irregularity.clamp(0.0, 1.0);
    base + 0.006 * irregularity * ((z * 70.0 + 1.3).sin() * 0.7 + (z * 110.0 + 0.4).sin() * 0.3)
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
    let part_x = parameters.parting.line_x();
    let part_min_z = 0.10 - 0.09 * parameters.parting_depth;
    let part_half =
        (0.002 + 0.010 * parameters.parting_depth.powi(3)) * (0.5 + parameters.part_width);
    let cell_size = 0.010 / parameters.density.clamp(0.35, 1.7).sqrt();
    let mut cells: BTreeMap<[i32; 3], (Vec3, usize)> = BTreeMap::new();
    for (i, vertex) in body.iter().enumerate() {
        let p = Vec3::from_array(vertex.position);
        let normal = normals[i].normalize_or_zero();
        let outward = normal.dot((p - SCALP_NORMAL_CENTER).normalize_or_zero()) > 0.5;
        let local_front_y = shaped_front_y(parameters, p.x);
        let local_temple_x = shaped_temple_x(parameters, p.z);
        let scalp = p.y > SCALP_Y_MIN
            && (p.z < SCALP_FRONT_Z || p.y > local_front_y || p.x.abs() > local_temple_x)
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

/// Deterministic hairline baby-hair follicles: short fine guides rooted in a
/// narrow band at the front hairline, temples and nape. Does not replace any
/// regular scalp follicle.
fn sample_baby_follicles(
    body: &[SceneVertex],
    indices: &[u32],
    parameters: &HairParameters,
    count: usize,
) -> Result<Vec<Follicle>, &'static str> {
    if count == 0 {
        return Ok(Vec::new());
    }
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
    let cell_size = 0.0075;
    let mut cells: BTreeMap<[i32; 3], (Vec3, usize)> = BTreeMap::new();
    for (i, vertex) in body.iter().enumerate() {
        let p = Vec3::from_array(vertex.position);
        let normal = normals[i].normalize_or_zero();
        let outward = normal.dot((p - SCALP_NORMAL_CENTER).normalize_or_zero()) > 0.5;
        if !outward || p.y < SCALP_Y_MIN - 0.02 {
            continue;
        }
        // Narrow hairline band: front edge, temples and nape. Uses the same
        // shaped front/temple hairline as regular follicles so wisps follow the
        // widow's peak and irregular hairline.
        let local_front_y = shaped_front_y(parameters, p.x);
        let local_temple_x = shaped_temple_x(parameters, p.z);
        let front_band = p.z >= SCALP_FRONT_Z && (0.0..0.006).contains(&(p.y - local_front_y));
        let temple_band =
            p.x.abs() > local_temple_x - 0.006 && (-0.03..SCALP_FRONT_Z).contains(&p.z);
        let nape_band = (p.y - SCALP_Y_MIN).abs() < 0.009 && p.z < 0.0;
        if !(front_band || temple_band || nape_band) {
            continue;
        }
        let cell = p.to_array().map(|x| (x / cell_size).floor() as i32);
        cells.entry(cell).or_insert((p + normal * 0.0015, i));
    }
    let mut selected: Vec<(u32, [i32; 3], Vec3, usize)> = cells
        .into_iter()
        .map(|(cell, (root, vertex))| (hash_cell(cell) ^ 0xBAB1_3A11, cell, root, vertex))
        .collect();
    selected.sort_by_key(|entry| (entry.0, entry.1));
    selected.truncate(count);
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
    let normal_follicles = sample_follicles(body, indices, parameters)?;
    let normal_count = normal_follicles.len();
    let mut follicles = normal_follicles;
    let baby_target = (parameters.baby_hair_strength.clamp(0.0, 1.0) * 48.0).round() as usize;
    let baby_count =
        baby_target.min(crate::hair_parameters::MAX_GUIDE_COUNT.saturating_sub(normal_count));
    if baby_count > 0 {
        let mut babies = sample_baby_follicles(body, indices, parameters, baby_count)?;
        follicles.append(&mut babies);
    }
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
    let mut wrap_guides = Vec::with_capacity(follicles.len());
    let guide_count = follicles.len();
    let wrap_plans = tied::plan_wraps(
        parameters,
        &style_recipe,
        tie_height,
        &follicles[..normal_count],
    );
    for (index, follicle) in follicles.iter().enumerate() {
        let local = (follicle.root - HEAD_CENTER) / HEAD_RADII;
        let local_len = local.length().max(1e-6);
        let polar = (local.y / local_len).clamp(-1.0, 1.0).acos();
        let azim = if local.x.abs() + local.z.abs() < 0.05 {
            -FRAC_PI_2
        } else {
            local.z.atan2(local.x)
        };
        let is_baby = index >= normal_count;
        let vary = hash_stream(follicle.cell_seed(), 0x51ED, 0) * 2.0 - 1.0;
        let length = target_length(parameters, &style_recipe, vary);
        let wrap = if is_baby { None } else { wrap_plans[index] };
        // A rectangular fringe extending all the way to the ear plane cuts
        // the crown into short stubble. Graduate the boundary towards the
        // temples so longer layers sweep over the sides of the fringe.
        let fringe_start = if parameters.style == Hairstyle::SoftWaves {
            0.046
                + 0.017 * (follicle.root.x / parameters.fringe_width_m.max(0.001)).powi(2)
                + 0.018 * (hash_stream(follicle.cell_seed(), 0xA12, 0) - 0.5)
        } else {
            0.03
        };
        let is_fringe = wrap.is_none()
            && !is_baby
            && fringe_allowed
            && parameters.fringe_length_m > 0.0
            && follicle.root.z > fringe_start
            && follicle.root.x.abs() < parameters.fringe_width_m;
        let guide_len = if is_baby {
            parameters.baby_hair_length_m.clamp(0.008, 0.050)
        } else if is_fringe {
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
            wrap,
            baby: is_baby,
        };
        let curve = build_curve(parameters, &style_recipe, &input);
        let target_len = curve.resample_target.unwrap_or(guide_len);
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
        let mut points: Vec<[f64; 3]> = resample(&projected, target_len)?;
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
        // A chord can cross an ear even with both endpoints clear. A
        // backwards drape retry runs along that fold. Lift only the crossing
        // neighbourhood laterally and recheck the entire guide instead.
        if fitted.is_err() {
            let mut lifted = points.clone();
            for (j, pair) in points.windows(2).enumerate().skip(1) {
                if collider.first_segment_hit(pair[0], pair[1])?.is_none() {
                    continue;
                }
                let x = pair[0][0];
                if pair[0][1] < 0.65 || x.abs() < 0.055 {
                    continue;
                }
                for (k, node) in lifted.iter_mut().enumerate().skip(1) {
                    let distance = (k as f64 - j as f64 - 0.5).abs();
                    node[0] += x.signum() * 0.014 * (1.0 - distance / 3.0).max(0.0);
                }
            }
            fitted = collider.fit_authored_guide(&lifted, CURVE_CLEARANCE);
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
        wrap_guides.push(wrap.is_some());
    }
    Ok(GeneratedGuides {
        roots,
        root_bindings,
        rods,
        wrap_guides,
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
#[expect(
    clippy::too_many_lines,
    reason = "follower offsets keep canonical, clump, frizz and flyaway formulas in one place"
)]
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
        let root = Vec3::from_array(positions[0].map(|x| x as f32));
        let waves =
            parameters.style == Hairstyle::SoftWaves && parameters.resolved_tie() == TieStyle::None;
        let temple = waves && (root.z - 0.03).abs() < 0.055;
        let plait =
            parameters.style == Hairstyle::Braid && parameters.resolved_tie() == TieStyle::Braid;
        let fringe = waves && root.z > 0.046 && rod.rest_lengths().iter().sum::<f64>() < 0.10;
        let pony = matches!(
            parameters.style,
            Hairstyle::HighPonytail | Hairstyle::LowPonytail
        ) && matches!(
            parameters.resolved_tie(),
            TieStyle::LowPonytail | TieStyle::HighPonytail | TieStyle::Ponytail
        ) && rod.rest_lengths().iter().sum::<f64>() > 0.30;
        let gathered = pony || plait && rod.rest_lengths().iter().sum::<f64>() > 0.30;
        let hairline = smoothstep((root.x.abs() - 0.051) / 0.022)
            * smoothstep((0.775 - root.y) / 0.035)
            * smoothstep((0.070 - (root.z - 0.053).abs()) / 0.040);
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
                    // Stagger visible roots along the guide so a bundle of 60
                    // fibres does not start on a single straight edge.
                    local.z +=
                        (hash_stream(seed, 16, fibre) - 0.5) * 0.009 * (1.0 - smoothstep(t / 0.18));
                    if parameters.style == Hairstyle::SoftWaves {
                        // Feather tips over several segments. Scale by the
                        // local segment length to keep short bangs intact.
                        let previous = positions[j.saturating_sub(1)];
                        let step = center.distance(Vec3::from_array(previous.map(|x| x as f32)));
                        let trim = hash_stream(seed, 17, fibre).powi(2);
                        local.z -= step * trim * 1.15 * smoothstep((t - 0.72) / 0.28);
                        local *= 1.0 - 0.22 * smoothstep((t - 0.83) / 0.17);
                    }
                    if parameters.style == Hairstyle::Braid {
                        // Break up the cap with shallow, coherent lock bends.
                        let phase = hash_stream(seed, 18, clump) * TAU + t * 15.0;
                        let crown = smoothstep((center.y - 0.71) / 0.07) * smoothstep(t / 0.09);
                        local += Vec3::new(phase.sin(), phase.cos(), 0.0) * (0.0018 * crown);
                    }
                    if frizz > 0.0 {
                        // Coherent bends in the material frame remain attached in motion.
                        let phase = TAU
                            * (hash_stream(seed, 13, fibre)
                                + t * (1.1 + 1.8 * hash_stream(seed, 14, fibre)));
                        let amp =
                            0.0035 * frizz * smoothstep(t / 0.22) * if fringe { 0.38 } else { 1. };
                        local += Vec3::new(phase.cos(), phase.sin(), 0.0) * amp;
                        local += Vec3::new(
                            (hash_stream(seed, 4, fibre) * 2.0 - 1.0) * amp * 1.6,
                            (hash_stream(seed, 5, fibre) * 2.0 - 1.0) * amp * 1.6,
                            (hash_stream(seed, 6, fibre) * 2.0 - 1.0) * amp * 1.2,
                        );
                    }
                    // Round-47 flyaway realism: the old excursion was a
                    // mid-guide bulge-and-return arc (`0.45u + 0.8 sin(pi u)`)
                    // of up to 6–22 mm released as early as 4% along the
                    // guide — it produced the large thin wire loops around
                    // the chignon bun. It is now a **distal, monotonic
                    // tip-directed stray**: later release (30–72%), smaller
                    // amplitude (3.5–13 mm), no return toward the guide, so
                    // the strand reads as a natural stray tip/silhouette hair
                    // instead of a closed loop. Selection is slightly lower
                    // (0.32 vs 0.35) and the count stays bounded.
                    if flyaways > 0.0 && hash_stream(seed, 7, fibre) < flyaways * 0.32 {
                        let angle = if local.length_squared() > 1e-12 {
                            local.y.atan2(local.x)
                        } else {
                            hash_stream(seed, 12, fibre) * TAU
                        };
                        let radial = Vec3::new(angle.cos(), angle.sin(), 0.0);
                        let extra = 0.0035 + 0.0095 * hash_stream(seed, 8, fibre);
                        let extra = if parameters.style == Hairstyle::SoftWaves {
                            extra.min(
                                0.12 * center
                                    .distance(Vec3::from_array(positions[0].map(|v| v as f32))),
                            )
                        } else {
                            extra
                        };
                        let excursion = radial * extra
                            + Vec3::new(
                                (hash_stream(seed, 9, fibre) * 2.0 - 1.0) * 0.002,
                                (hash_stream(seed, 10, fibre) * 2.0 - 1.0) * 0.003,
                                (hash_stream(seed, 11, fibre) * 2.0 - 1.0) * 0.002,
                            );
                        let release = 0.30 + 0.42 * hash_stream(seed, 15, fibre);
                        let u = smoothstep((t - release) / (1.0 - release));
                        // Monotonic outward stray: tip is furthest, no bulge-return.
                        local += excursion * (0.55 * u + 0.45 * u * u);
                    }
                    local
                };
                let mut point = center + frame * local;
                // Interleave a lower layer across the sparse crown guide
                // cells. Offset in scalp space before skin projection, then
                // transport in the guide frame. Leave the hairline alone.
                if waves && t < 0.64 && root.y > 0.775 {
                    let crown = smoothstep((root.y - 0.775) / 0.030);
                    let reach = crown * (1. - smoothstep(t / if fringe { 0.64 } else { 0.16 }));
                    let angle = fibre as f32 * 2.399963 + TAU * hash_stream(seed, 39, 0);
                    let radius = (if undercoat(guide, fibre) {
                        0.011
                    } else {
                        0.006
                    }) * reach
                        * hash_stream(seed, 40, fibre).sqrt();
                    point.x += angle.cos() * radius;
                    point.z += angle.sin() * radius;
                    if fringe {
                        // Sweep lower followers tangentially across the next
                        // root cell, then reunite them with the distal lock.
                        let spread = (hash_stream(seed, 41, fibre) - 0.5) * 0.024;
                        let arc = smoothstep(t / 0.18) * (1. - smoothstep((t - 0.23) / 0.41));
                        point.x += spread * crown * arc;
                    }
                }
                if plait || pony {
                    // A narrow meandering seam with interleaved fine roots.
                    // Fade the correction before the lock turns towards the ear.
                    if let Some(line) = parameters.parting.line_x().or_else(|| pony.then_some(0.)) {
                        let x = root.x - line;
                        let near = smoothstep((0.030 - x.abs()) / 0.020)
                            * smoothstep((root.z - 0.038) / 0.035)
                            * (1. - smoothstep(t / 0.115));
                        let drift = 0.0034 * (root.z * 85.).sin() + 0.00165 * (root.z * 156.).cos();
                        // Distribute crossing roots in small families before the skin
                        // clearance projection. Keep the guide attachment fixed.
                        let family = hash_stream(seed, 33, fibre % n_clumps);
                        let reach = hash_stream(seed, 32, fibre);
                        // Keep the crest free of loops. Interleave more strongly
                        // towards the exposed front of the part.
                        let front = smoothstep((root.z - 0.055) / 0.035);
                        let overlap = 0.0023
                            + 0.0044 * family
                            + 0.006 * reach.powi(4)
                            + front * (0.0013 + 0.0011 * family);
                        let overlap = if undercoat(guide, fibre) {
                            overlap + 0.0040 - 0.0015 * front
                        } else {
                            0.53 * overlap
                        };
                        point.x += near * (drift - x.signum() * overlap);
                        point.y += near * t.min(0.05) * (0.046 + 0.064 * family);
                        point.z += near * (reach - 0.5) * 0.0042;
                    }
                    // The guide cutoff is above the ear. Let lower locks follow
                    // the mastoid towards the nape before rising into the tie.
                    let side = smoothstep((center.x.abs() - 0.010) / 0.053);
                    let rear = smoothstep((0.050 - center.z) / 0.060);
                    let low = smoothstep((0.785 - center.y) / 0.046);
                    let skirt = low
                        * side
                        * smoothstep((0.110 - center.z) / 0.040)
                        * (0.016 + 0.024 * rear);
                    let strand = if undercoat(guide, fibre) {
                        hash_stream(seed, 46, fibre).powf(2.4)
                    } else {
                        hash_stream(seed, 29, fibre % n_clumps)
                    };
                    let drop = skirt
                        * (0.80 * strand + 0.20 * hash_stream(seed, 30, fibre))
                        * if pony { 0.74 } else { 1. };
                    point.y -= drop;
                    // Tuck the longest arcs back towards the neck. Large
                    // transverse offsets otherwise flare when a rod twists.
                    point.x -= center.x.signum() * drop * 0.21 * rear;
                    point.z -= drop * 0.27;
                    if gathered && hairline > 0. {
                        // The lower fan sweeps behind the ear. Blend from the
                        // temple into the neck before the guides enter the tie.
                        let family = 0.04 + 0.76 * strand + 0.20 * hash_stream(seed, 35, fibre);
                        let fall = hairline * family * (1. - smoothstep((t - 0.125) / 0.21));
                        let tuft = smoothstep((root.z - 0.044) / 0.022);
                        point.y -= (0.014 + 0.005 * tuft) * fall;
                        point.z -= (0.006 + 0.008 * tuft) * fall;
                        point.x -= 0.004 * fall * root.x.signum();
                    }
                }
                if gathered && t < 0.146 {
                    let front = smoothstep((root.z - 0.064) / 0.046);
                    let border = hairline.max(front * smoothstep((0.809 - root.y) / 0.027));
                    let family = hash_stream(seed, 44, fibre % n_clumps);
                    let taper = 1. - smoothstep(t / 0.146);
                    let wind = hash_stream(seed, 43, fibre) - 0.5;
                    let tuft = border * taper;
                    let reach = if undercoat(guide, fibre) {
                        0.0029 + 0.0024 * family
                    } else {
                        -0.0017 + 0.0045 * family
                    };
                    point.y += tuft * (reach + 0.0062 * wind);
                    point.z += tuft * (-0.0024 + 0.0048 * wind) * (1. - front);
                    point.x += tuft * 0.005 * (hash_stream(seed, 45, fibre) - 0.5) * front;
                    let widow = smoothstep((0.024 - root.x.abs()) / 0.018);
                    if undercoat(guide, fibre) {
                        point.z += 0.0044 * tuft * widow * family;
                        point.y -= 0.0009 * tuft * widow;
                    }
                    point.y += tuft * smoothstep(t / 0.046) * (0.0027 + 0.0017 * wind);
                }
                if fringe {
                    // Fan out along the brow instead of expanding equally in
                    // every direction. Related fibres share the same sweep.
                    let lock = hash_stream(seed, 27, fibre % n_clumps) - 0.5;
                    let fine = hash_stream(seed, 28, fibre) - 0.5;
                    // Interleave short roots on the crown. The distal fringe
                    // retains the authored hairline and independently cut tips.
                    let crown = smoothstep((root.y - 0.779) / 0.027);
                    point.x += crown * (1. - smoothstep(t / 0.52)) * (0.009 * fine + 0.004 * lock);
                    let along = smoothstep(t / 0.80);
                    // Curve the fringe in related groups, with wisps reaching
                    // different distances along the forehead.
                    let arc = (PI * t).sin() * smoothstep(t / 0.75);
                    point.x += arc * (0.004 * (root.x * 97.).sin() + 0.005 * lock);
                    point.y += along * along * (0.009 * lock - 0.003);
                    point.z += arc * 0.003 * lock;
                    point.x += (lock * 0.014 + fine * 0.008) * along;
                    point.y += (0.003 * fine + 0.009 * lock) * along;
                    point.z += along * (0.004 * lock + 0.002);
                    point.z += 0.0068 * smoothstep(t / 0.6) * hash_stream(seed, 31, fibre).powi(3);
                    if undercoat(guide, fibre) {
                        let radial = (center - SCALP_NORMAL_CENTER).normalize_or_zero();
                        let sink =
                            0.0060 * smoothstep(t / 0.13) * (1. - smoothstep((t - 0.59) / 0.37));
                        point -= radial * sink;
                        point.x += 0.009
                            * fine
                            * smoothstep(t / 0.25)
                            * (1. - smoothstep((t - 0.57) / 0.33));
                    } else {
                        // Keep the exposed fibres on swept arcs. A radial fan
                        // all the way to the tips breaks up the comb direction.
                        let radial = (center - SCALP_NORMAL_CENTER).normalize_or_zero();
                        let across = (Vec3::X - radial * radial.x).normalize_or_zero();
                        let part = parameters.parting.line_x().unwrap_or(0.);
                        let phase = (root.x - part) * 211. + root.z * 21.;
                        let flow = (phase + 0.68 * lock).sin();
                        let reach = smoothstep(t / 0.19);
                        let end = smoothstep((t - 0.38) / 0.56);
                        let arc = (PI * t).sin();
                        let d = point - center;
                        let height = 0.0020 + 0.0022 * flow + 0.0022 * lock + 0.0014 * fine;
                        let swept = d * (0.32 + 0.27 * end)
                            + radial * ((height + 0.0028 * arc) * (0.56 + 0.44 * crown))
                            + across
                                * ((0.0044 * flow + 0.0029 * lock) * arc
                                    + (0.0031 * flow + 0.0015 * fine) * end);
                        point = center + d.lerp(swept, reach);
                        let rest_lift = smoothstep((root.y - 0.806) / 0.012);
                        point -= radial * rest_lift * arc * (0.0018 + 0.0023 * crown);
                    }
                }
                // The ear separates the front and back drapes. Fan some
                // followers across the seam above the ear, then return them
                // to the solved lock before the shoulders. Project against
                // the skin below, then store in the moving material frame.
                if temple {
                    let band = smoothstep((center.y - 0.555) / 0.105)
                        * smoothstep((0.098 - (center.z - 0.03).abs()) / 0.060)
                        * smoothstep((center.x.abs() - 0.018) / 0.034);
                    let across =
                        (0.03 - center.z) * 1.35 + (hash_stream(seed, 25, fibre) - 0.5) * 0.018;
                    let drape = band
                        * (0.83 * hash_stream(seed, 26, fibre % n_clumps)
                            + 0.17 * hash_stream(seed, 26, fibre))
                        .powi(3);
                    // At the crown, keep the fan local to the seam. Below
                    // the ear the locks can travel further towards the neck.
                    let upper = if fringe {
                        1.
                    } else {
                        smoothstep((center.y - 0.685) / 0.050)
                    };
                    let scalp = smoothstep((0.040 - (root.z - 0.03).abs()) / 0.009)
                        * smoothstep((0.067 - (center.z - 0.03).abs()) / 0.040)
                        * smoothstep((center.x.abs() - 0.018) / 0.034)
                        * hash_stream(seed, 26, fibre).powi(3);
                    point.z += across * (drape * (1. - upper) + scalp * upper);
                    point.x +=
                        center.x.signum() * (0.011 * drape * (1. - upper) + 0.004 * scalp * upper);
                }
                // Let the inner layer follow the whole scalp patch between
                // guide roots. Spread in the local tangent plane, then land
                // every resulting follicle on the actual anatomical surface.
                let lining = undercoat(guide, fibre);
                let reach = if fringe { 0.46 } else { 0.14 };
                let patch = if lining && (waves || gathered) && t < reach {
                    let high = smoothstep((root.y - 0.782) / 0.026);
                    let depth = high * (1. - smoothstep(t / reach));
                    let normal = (root - SCALP_NORMAL_CENTER).normalize_or_zero();
                    let across = normal.cross(Vec3::X).normalize_or_zero();
                    let side = across.cross(normal);
                    let angle = 2.399963 * fibre as f32 + TAU * hash_stream(seed, 98, 0);
                    let radius = hash_stream(seed, 99, fibre).sqrt();
                    let span =
                        (across * (0.014 * angle.sin()) + side * (0.0105 * angle.cos())) * radius;
                    point += span * depth;
                    depth
                } else {
                    0.
                };
                // A radial guide fan diverges as it travels down the
                // forehead. Keep the short underlayer on a forward sweep
                // until the combed fringe breaks into separate locks.
                let forward = if fringe && lining {
                    let high = smoothstep((root.y - 0.786) / 0.024);
                    let reach = 1. - smoothstep((t - 0.43) / 0.39);
                    let width = 0.021 * (1. + 0.38 * t);
                    let u = ((fibre * 37 + guide) % FOLLOWERS_PER_GUIDE) as f32
                        / FOLLOWERS_PER_GUIDE as f32;
                    let v = hash_stream(seed, 104, fibre) - 0.5;
                    let advance = 0.026 * t + 0.48 * (center.z - root.z);
                    let x = root.x + (u - 0.5) * width + 0.22 * (center.x - root.x);
                    let z = root.z + 0.014 * v + advance;
                    let target = Vec3::new(x, center.y, z);
                    let factor = high * reach;
                    point = point.lerp(target, 0.89 * factor);
                    factor
                } else {
                    0.
                };
                let (nearest, normal) = surface.closest_surface(point.to_array().map(f64::from))?;
                let normal = Vec3::from_array(normal.map(|x| x as f32));
                let gap = (point - Vec3::from_array(nearest.map(|x| x as f32))).dot(normal);
                if forward > 0. {
                    let height = 0.0014
                        + 0.0014 * hash_stream(seed, 105, fibre)
                        + 0.0016 * smoothstep(t / 0.45);
                    let gap_target = (gap + (height - gap) * forward).max(FOLLOWER_CLEARANCE);
                    point += normal * (gap_target - gap);
                } else if gap < FOLLOWER_CLEARANCE {
                    point += normal * (FOLLOWER_CLEARANCE - gap);
                } else if patch > 0. {
                    let clearance = FOLLOWER_CLEARANCE + 0.00084 + 0.0016 * smoothstep(t / reach);
                    let drop = (gap - clearance).clamp(0., 0.021);
                    point -= normal * drop * patch;
                } else if gathered && j == 0 {
                    // Long locks emerge at the fitted skin, not at the
                    // outer edge of the spread of the follower bundle.
                    let border = hairline.max(smoothstep((root.z - 0.07) / 0.035));
                    let lift = if undercoat(guide, fibre) {
                        0.00045
                    } else {
                        0.0008
                    };
                    let pinch = (gap - lift).clamp(0., 0.010);
                    point -= normal * pinch * (0.48 + 0.36 * border);
                } else if waves && root.y > 0.796 && t < 0.22 {
                    let upper = smoothstep((root.y - 0.796) / 0.017) * (1. - smoothstep(t / 0.22));
                    let amount = (gap - 0.006).clamp(0., 0.012);
                    point -=
                        upper * 0.69 * amount * (center - SCALP_NORMAL_CENTER).normalize_or_zero();
                } else if gathered && t < 0.43 {
                    // Draw the outer envelope towards the head within the
                    // measured empty ball. Limit the displacement to keep
                    // the inner layer clear even where the ear is nearest.
                    let basin = smoothstep((point.y - 0.675) / 0.055)
                        * (1. - smoothstep((t - 0.21) / 0.22));
                    let side = smoothstep((center.x.abs() - 0.045) / 0.04);
                    let thickness = if undercoat(guide, fibre) {
                        0.0032
                    } else {
                        0.0075 + 0.0038 * hash_stream(seed, 36, fibre % n_clumps)
                    };
                    let sink = (gap - thickness).clamp(0., 0.016) * basin * (0.33 + 0.51 * side);
                    point -= (center - SCALP_NORMAL_CENTER).normalize_or_zero() * sink;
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
