//! Procedural hairstyle generator, parameter, preset and admission tests.
//!
//! Heavy full-preset sweeps and `FemaleDemo` rebuilds are behind the
//! `slow-tests` feature, matching the existing groom/face reload tests. A
//! fast representative subset runs in the default test profile.
use super::*;
use crate::hair_generator::render_follower_offsets;
use crate::hair_parameters::{
    FOLLOWERS_PER_GUIDE, HairParameters, Hairstyle, MAX_GUIDE_COUNT, MIN_GUIDE_COUNT,
    hair_fibre_base_color, hair_fibre_exposure,
};
use glam::Mat4;
use std::path::PathBuf;

fn body() -> voxy_render::ObjAsset {
    voxy_render::ObjAsset::parse(
        include_str!("../../../assets/characters/blender-female/body.obj"),
        voxy_render::ObjLimits::default(),
    )
    .unwrap()
}

fn prepared_body() -> voxy_render::ObjAsset {
    voxy_render::ObjAsset::parse(
        include_str!(
            "../../../assets/characters/blender-female/prepared/body-forehead-refined.obj"
        ),
        voxy_render::ObjLimits::default(),
    )
    .unwrap()
}

fn preset_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/characters/hair-presets")
}

fn preset_files() -> Vec<PathBuf> {
    let mut files: Vec<_> = std::fs::read_dir(preset_dir())
        .expect("hair presets directory")
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    files.sort();
    files
}

fn custom(patch: serde_json::Value) -> HairParameters {
    HairParameters::default().patched(&patch).unwrap()
}

fn build(body: &voxy_render::ObjAsset, parameters: &HairParameters) -> FemaleHair {
    FemaleHair::new_parameterized_with_groom_and_hair_parameters(
        body.mesh.vertices(),
        body.mesh.indices(),
        Default::default(),
        false,
        parameters.clone(),
    )
    .unwrap_or_else(|error| panic!("groom build failed: {error}"))
}

fn free_patch(style: &str, length: f32) -> serde_json::Value {
    serde_json::json!({
        "style": style,
        "length_m": length,
        "density": 0.38,
        "fringe_length_m": 0.0,
        "layering": 0.0,
        "volume_lift": 0.0,
        "wave_amplitude_m": 0.0,
        "wave_frequency": 0.0,
        "curl_tightness": 0.0,
        "tie_style": "none",
        "frizz": 0.0,
        "flyaways": 0.0,
        "clump_strength": 0.0,
    })
}

fn guide_arc(rod: &HairRod) -> f64 {
    rod.rest_positions()
        .windows(2)
        .map(|pair| {
            let d: [f64; 3] = std::array::from_fn(|a| pair[1][a] - pair[0][a]);
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        })
        .sum()
}

/// Mean turning per metre between consecutive rest segments: a local curvature
/// signature that is insensitive to the overall head-route shape.
fn turning_per_metre(rod: &HairRod) -> f64 {
    let points = rod.rest_positions();
    let directions: Vec<[f64; 3]> = points
        .windows(2)
        .map(|pair| {
            let d: [f64; 3] = std::array::from_fn(|a| pair[1][a] - pair[0][a]);
            let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-12);
            d.map(|x| x / length)
        })
        .collect();
    let turning: f64 = directions
        .windows(2)
        .map(|pair| {
            let dot: f64 = (0..3).map(|a| pair[0][a] * pair[1][a]).sum();
            dot.clamp(-1.0, 1.0).acos()
        })
        .sum();
    turning / guide_arc(rod).max(1e-9)
}

fn mean_turning(hair: &FemaleHair) -> f64 {
    let sum: f64 = hair.system.rods().iter().map(turning_per_metre).sum();
    sum / hair.system.rods().len() as f64
}

fn mean_arc(hair: &FemaleHair) -> f64 {
    let sum: f64 = hair.system.rods().iter().map(guide_arc).sum();
    sum / hair.system.rods().len() as f64
}

fn arc_std(hair: &FemaleHair) -> f64 {
    let mean = mean_arc(hair);
    let variance: f64 = hair
        .system
        .rods()
        .iter()
        .map(|rod| (guide_arc(rod) - mean).powi(2))
        .sum::<f64>()
        / hair.system.rods().len() as f64;
    variance.sqrt()
}

fn offset_rms(offsets: &[Vec<Vec3>]) -> f64 {
    let mut sum = 0.0f64;
    let mut count = 0usize;
    for guide in offsets {
        for offset in guide {
            sum += f64::from(offset.length_squared());
            count += 1;
        }
    }
    (sum / count as f64).sqrt()
}

fn offset_max(offsets: &[Vec<Vec3>]) -> f64 {
    offsets
        .iter()
        .flatten()
        .map(|offset| f64::from(offset.length()))
        .fold(0.0, f64::max)
}

/// Mean nearest-neighbour distance among the 60 followers of one node. Lower
/// values mean tighter clumping; sampled every few nodes for speed.
fn follower_nearest_neighbour_mean(offsets: &[Vec<Vec3>]) -> f64 {
    let mut total = 0.0f64;
    let mut samples = 0usize;
    for guide in offsets.iter().step_by(3) {
        let points = &guide[..];
        for node in (0..points.len() / FOLLOWERS_PER_GUIDE).step_by(5) {
            let slice = &points[node * FOLLOWERS_PER_GUIDE..(node + 1) * FOLLOWERS_PER_GUIDE];
            for (fibre, a) in slice.iter().enumerate() {
                let nearest = slice
                    .iter()
                    .enumerate()
                    .filter(|(other, _)| *other != fibre)
                    .map(|(_, b)| f64::from(a.distance(*b)))
                    .fold(f64::INFINITY, f64::min);
                if nearest.is_finite() {
                    total += nearest * nearest;
                    samples += 1;
                }
            }
        }
    }
    (total / samples.max(1) as f64).sqrt()
}

fn assert_groom_invariants(hair: &FemaleHair, parameters: &HairParameters, label: &str) {
    let rods = hair.system.rods();
    assert!(
        (MIN_GUIDE_COUNT..=MAX_GUIDE_COUNT).contains(&rods.len()),
        "{label}: guide count {} outside bounds",
        rods.len()
    );
    assert_eq!(hair.roots.len(), rods.len(), "{label}: root count");
    assert_eq!(hair.targets.len(), rods.len(), "{label}: target count");
    assert_eq!(
        hair.root_bindings.len(),
        rods.len(),
        "{label}: binding count"
    );
    assert_eq!(
        hair.render_offsets.len(),
        rods.len(),
        "{label}: offset count"
    );
    for (guide, rod) in rods.iter().enumerate() {
        assert_eq!(rod.positions().len(), 21, "{label}: guide node count");
        assert_eq!(
            hair.render_offsets[guide].len(),
            21 * FOLLOWERS_PER_GUIDE,
            "{label}: follower count"
        );
        assert!(
            rod.positions()
                .iter()
                .flatten()
                .all(|value| value.is_finite()),
            "{label}: nonfinite guide position"
        );
        assert!(
            rod.rest_positions()
                .iter()
                .flatten()
                .all(|value| value.is_finite()),
            "{label}: nonfinite rest position"
        );
        let root = Vec3::from_array(rod.positions()[0].map(|x| x as f32));
        assert!(
            root.distance(hair.targets[guide]) < 1e-5,
            "{label}: guide {guide} root left its scalp target"
        );
        let stretch = rod.max_relative_stretch();
        assert!(stretch < 0.05, "{label}: guide {guide} strain {stretch:.4}");
        // Authored rest curves and their segments must clear the closed body.
        for (index, point) in rod.rest_positions().iter().enumerate().skip(1) {
            let (signed, _) = hair.collider.signed_distance_closed(*point).unwrap();
            assert!(
                signed >= 0.001 - 1e-6,
                "{label}: guide {guide} node {index} rest clearance {signed:.6}"
            );
        }
        for (segment, pair) in rod.rest_positions().windows(2).enumerate() {
            let start = if segment == 0 {
                std::array::from_fn(|k| 0.85 * pair[0][k] + 0.15 * pair[1][k])
            } else {
                pair[0]
            };
            assert!(
                hair.collider
                    .first_segment_hit(start, pair[1])
                    .unwrap()
                    .is_none(),
                "{label}: guide {guide} rest segment {segment} traverses the body"
            );
        }
        for offset in &hair.render_offsets[guide] {
            assert!(offset.is_finite(), "{label}: nonfinite follower offset");
        }
    }
    hair.verify(Mat4::IDENTITY)
        .unwrap_or_else(|error| panic!("{label}: verify failed: {error}"));
    assert_eq!(hair.hair_parameters(), parameters);
}

/// Back-view coverage over the torso band (`y 0.30..0.64`, behind the back
/// `z < -0.018`): fraction of 16 x-bins occupied and count of guides reaching
/// the centre strip (`|x| < 0.015`). A centre-back gap shows up as low coverage
/// and zero centre guides.
fn back_band_coverage(hair: &FemaleHair) -> (f64, usize, usize) {
    const BINS: usize = 16;
    const X_MIN: f32 = -0.085;
    const X_MAX: f32 = 0.085;
    let mut bins = [0usize; BINS];
    let mut centre_guides = 0usize;
    for rod in hair.system.rods() {
        let mut reaches_centre = false;
        for point in rod.rest_positions() {
            let p = Vec3::from_array(point.map(|x| x as f32));
            if !(0.30..=0.64).contains(&p.y) || p.z >= -0.018 {
                continue;
            }
            if p.x.abs() < 0.015 {
                reaches_centre = true;
            }
            if (X_MIN..=X_MAX).contains(&p.x) {
                let bin = (((p.x - X_MIN) / (X_MAX - X_MIN)) * BINS as f32).floor() as usize;
                bins[bin.min(BINS - 1)] += 1;
            }
        }
        if reaches_centre {
            centre_guides += 1;
        }
    }
    let occupied = bins.iter().filter(|count| **count > 0).count();
    let centre_bins = bins[6..10].iter().filter(|count| **count > 0).count();
    (occupied as f64 / BINS as f64, centre_guides, centre_bins)
}

#[test]
#[allow(clippy::too_many_lines)]
fn preset_assets_are_complete_validated_and_distinct() {
    let schema = HairParameters::schema();
    let keys: Vec<String> = schema
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["key"].as_str().unwrap().to_owned())
        .collect();
    for entry in schema.as_array().unwrap() {
        assert!(entry["group"].is_string(), "missing group: {entry}");
        assert!(entry["label"].is_string(), "missing label: {entry}");
        assert!(!entry["default"].is_null(), "missing default: {entry}");
        if entry["kind"] == "enum" {
            assert!(entry["options"].as_array().is_some_and(|o| !o.is_empty()));
        } else {
            assert!(entry["min"].is_number() && entry["max"].is_number());
            assert!(entry["step"].is_number());
            assert!(entry["unit"].is_string());
        }
    }
    let files = preset_files();
    let slugs: std::collections::BTreeSet<String> = files
        .iter()
        .map(|path| path.file_stem().unwrap().to_string_lossy().to_string())
        .collect();
    let expected_slugs: std::collections::BTreeSet<String> = [
        "afro-puff",
        "auburn-highlights",
        "beach-waves",
        "bob",
        "bob-with-bangs",
        "bob-with-curtain-bangs",
        "braid",
        "braided-bun",
        "braided-half-up",
        "braided-crown",
        "brown-to-blonde-ombre",
        "bubble-ponytail",
        "chignon",
        "coily-afro",
        "copper-red",
        "curly",
        "curly-fringe",
        "curly-pixie",
        "dutch-braid",
        "fishtail-braid",
        "fishtail-crown",
        "french-braid",
        "half-up",
        "half-up-bun",
        "high-ponytail",
        "jet-black",
        "lob",
        "long-curtain-bangs",
        "long-layers",
        "loose-tendrils",
        "low-bun",
        "low-twist",
        "pixie",
        "platinum-blonde",
        "platinum-roots",
        "ponytail-wrap",
        "salt-and-pepper",
        "side-swept-bangs",
        "silver-gray",
        "sleek-long",
        "soft-waves",
        "space-buns",
        "sun-kissed-balayage",
        "twin-tails",
        "wavy-bob",
        "wolf-cut",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    assert_eq!(
        slugs, expected_slugs,
        "preset slug set drifted from the documented 46-preset catalogue"
    );
    assert_eq!(files.len(), 46, "expected exactly 46 presets");
    assert_eq!(
        schema.as_array().unwrap().len(),
        45,
        "expected 45 controls in the schema"
    );
    assert_eq!(
        HairParameters::schema()
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["group"].as_str().unwrap())
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        7,
        "expected 7 control groups"
    );
    let mut styles: std::collections::BTreeSet<&'static str> = std::collections::BTreeSet::new();
    let mut pigment_variants = 0usize;
    let mut serialized: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    const COLOUR_PRESETS: [&str; 5] = [
        "brown-to-blonde-ombre",
        "sun-kissed-balayage",
        "auburn-highlights",
        "platinum-roots",
        "salt-and-pepper",
    ];
    // The 19 round-28 presets must stay colour-effect free (their values are
    // unchanged apart from the new default-valued keys).
    const LEGACY_PRESETS: [&str; 19] = [
        "beach-waves",
        "bob",
        "braid",
        "braided-crown",
        "coily-afro",
        "copper-red",
        "curly",
        "half-up",
        "high-ponytail",
        "jet-black",
        "lob",
        "low-bun",
        "pixie",
        "platinum-blonde",
        "side-swept-bangs",
        "silver-gray",
        "sleek-long",
        "soft-waves",
        "twin-tails",
    ];
    for path in &files {
        let slug = path.file_stem().unwrap().to_string_lossy().to_string();
        let text = std::fs::read_to_string(path).unwrap();
        let raw: serde_json::Value = serde_json::from_str(&text).unwrap();
        let object = raw.as_object().expect("preset must be a JSON object");
        assert_eq!(
            object
                .keys()
                .cloned()
                .collect::<std::collections::BTreeSet<_>>(),
            keys.iter()
                .cloned()
                .collect::<std::collections::BTreeSet<_>>(),
            "{}: preset must contain every schema key exactly once",
            path.display()
        );
        let parameters = HairParameters::from_json(&text)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        parameters.validate().unwrap();
        assert_eq!(
            parameters.to_json(),
            raw,
            "{}: to_json must round-trip cleanly",
            path.display()
        );
        assert!(
            serialized.insert(parameters.to_json().to_string()),
            "{slug}: duplicate preset values"
        );
        let has_colour_effect = parameters.tip_eumelanin_delta != 0.0
            || parameters.tip_pheomelanin_delta != 0.0
            || parameters.tip_gray_delta != 0.0
            || parameters.highlight_strength != 0.0
            || parameters.lowlight_strength != 0.0
            || parameters.color_variation != 0.0;
        if COLOUR_PRESETS.contains(&slug.as_str()) {
            assert!(
                has_colour_effect,
                "{slug}: colour preset has no colour effects"
            );
        } else if LEGACY_PRESETS.contains(&slug.as_str()) {
            assert!(
                !has_colour_effect,
                "{slug}: legacy round-28 preset gained colour effects"
            );
        }
        assert_eq!(parameters.ao_strength, 1.0, "{slug}: AO disabled in preset");
        assert!(
            (0.0..=1.0).contains(&parameters.self_shadow_strength),
            "{slug}: self-shadow strength out of range"
        );
        if parameters.geometry_is_default() {
            pigment_variants += 1;
            assert!(
                !parameters.pigment_is_default(),
                "{} is a no-op preset",
                path.display()
            );
        } else {
            styles.insert(parameters.style.as_str());
        }
    }
    // Presets cover 28 of the 33 style archetypes; the five without a dedicated
    // preset are short-layered (canonical), straight, coily, low-ponytail and
    // bun. This set is pinned so coverage changes are deliberate.
    let expected_styles: std::collections::BTreeSet<&'static str> = Hairstyle::ALL
        .into_iter()
        .filter(|style| {
            !matches!(
                style,
                Hairstyle::ShortLayered
                    | Hairstyle::Straight
                    | Hairstyle::Coily
                    | Hairstyle::LowPonytail
                    | Hairstyle::Bun
            )
        })
        .map(Hairstyle::as_str)
        .collect();
    assert_eq!(styles, expected_styles, "preset style coverage drifted");
    assert_eq!(expected_styles.len(), 28);
    assert_eq!(Hairstyle::ALL.len(), 33);
    assert_eq!(crate::hair_parameters::TieStyle::ALL.len(), 22);
    assert_eq!(
        pigment_variants, 4,
        "expected 4 canonical-geometry pigment variants"
    );
    assert_eq!(
        serialized.len(),
        files.len(),
        "preset values are not distinct"
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn default_parameters_are_bit_identical_to_canonical_groom() {
    let body = body();
    let canonical = FemaleHair::new(body.mesh.vertices(), body.mesh.indices()).unwrap();
    let default = HairParameters::default();
    let parameterized = build(&body, &default);
    assert!(default.geometry_is_default());
    assert_eq!(
        canonical.system.rods().len(),
        462,
        "plain body.obj canonical scalp cell count changed"
    );
    assert_eq!(
        serde_json::to_vec(&canonical.checkpoint()).unwrap(),
        serde_json::to_vec(&parameterized.checkpoint()).unwrap(),
        "default parameters changed the canonical guide/solver state"
    );
    assert_eq!(canonical.targets, parameterized.targets);
    assert_eq!(canonical.root_bindings, parameterized.root_bindings);
    assert_eq!(
        format!("{:?}", canonical.render_offsets),
        format!("{:?}", parameterized.render_offsets)
    );
    assert_eq!(canonical.render_indices, parameterized.render_indices);
    let (mut cv, mut ci) = (Vec::new(), Vec::new());
    canonical.append(&mut cv, &mut ci);
    let (mut pv, mut pi) = (Vec::new(), Vec::new());
    parameterized.append(&mut pv, &mut pi);
    assert_eq!(ci, pi, "default render topology changed");
    assert_eq!(cv.len(), pv.len());
    for (a, b) in cv.iter().zip(&pv) {
        assert_eq!(a.position, b.position, "default hair vertex moved");
        assert_eq!(a.uv, b.uv, "default hair uv changed");
        assert_eq!(a.color, b.color, "default hair colour changed");
        assert_eq!(a.uv, [-7.0, a.uv[1]]);
        assert!(
            (0.15..=1.0).contains(&a.color[3]),
            "default AO alpha outside [0.15, 1.0]: {}",
            a.color[3]
        );
    }
    // Empty JSON patch and a full default map both equal the default model.
    assert_eq!(HairParameters::from_json("{}").unwrap(), default);
    assert_eq!(
        HairParameters::from_json(&default.to_json().to_string()).unwrap(),
        default
    );
    // Pigment-only changes keep canonical guides and topology, change colour.
    let copper = HairParameters::from_file(preset_dir().join("copper-red.json")).unwrap();
    assert!(copper.geometry_is_default());
    assert!(!copper.pigment_is_default());
    let copper_hair = build(&body, &copper);
    assert_eq!(
        serde_json::to_vec(&canonical.checkpoint()).unwrap(),
        serde_json::to_vec(&copper_hair.checkpoint()).unwrap(),
        "pigment-only preset changed the canonical guides"
    );
    assert_eq!(canonical.render_indices, copper_hair.render_indices);
    let (mut xv, mut xi) = (Vec::new(), Vec::new());
    copper_hair.append(&mut xv, &mut xi);
    assert_eq!(xi, ci);
    let mut changed = 0usize;
    for (a, b) in cv.iter().zip(&xv) {
        assert_eq!(a.position, b.position, "pigment-only preset moved hair");
        assert_eq!(a.uv, b.uv);
        if a.color != b.color {
            changed += 1;
        }
        assert_eq!(b.uv[0], -7.0);
        assert!((0.15..=1.0).contains(&b.color[3]));
        assert!(
            b.color
                .iter()
                .all(|value| value.is_finite() && *value >= 0.0)
        );
    }
    assert!(
        changed > cv.len() / 2,
        "pigment preset did not recolour the hair"
    );

    // Semantically inert tie controls on the default (untied) style must stay
    // on the canonical fast path bit-for-bit.
    let noop_tie = custom(serde_json::json!({
        "tie_style": "none",
        "tie_height": 0.8,
        "tie_tightness": 0.2,
        "tie_hold": 0.5,
    }));
    assert!(noop_tie.geometry_is_default());
    assert_eq!(
        noop_tie.resolved_tie(),
        crate::hair_parameters::TieStyle::None
    );
    let noop_hair = build(&body, &noop_tie);
    assert_eq!(
        serde_json::to_vec(&canonical.checkpoint()).unwrap(),
        serde_json::to_vec(&noop_hair.checkpoint()).unwrap(),
        "no-op tie controls abandoned the canonical groom"
    );
    let (mut nv, mut ni) = (Vec::new(), Vec::new());
    noop_hair.append(&mut nv, &mut ni);
    assert_eq!(ni, ci);
    assert!(
        cv.iter()
            .zip(&nv)
            .all(|(a, b)| a.position == b.position && a.color == b.color && a.uv == b.uv),
        "no-op tie controls changed canonical hair vertices"
    );

    // Material-only `strand_thickness_mm` keeps canonical rest curves, roots and
    // topology while scaling physical radius/mass/contact and render radius.
    let thick_params = custom(serde_json::json!({"strand_thickness_mm": 0.16}));
    assert!(thick_params.geometry_is_default());
    let thick_hair = build(&body, &thick_params);
    assert_eq!(
        thick_hair.system.rods().len(),
        canonical.system.rods().len()
    );
    assert_eq!(thick_hair.targets, canonical.targets);
    assert_eq!(thick_hair.root_bindings, canonical.root_bindings);
    assert_eq!(thick_hair.render_indices, canonical.render_indices);
    for (base, thick) in canonical.system.rods().iter().zip(thick_hair.system.rods()) {
        assert_eq!(
            base.rest_positions(),
            thick.rest_positions(),
            "thickness-only change altered canonical rest geometry"
        );
        let ratio = thick.mass() / base.mass();
        assert!(
            (ratio - 4.0).abs() < 1e-6,
            "thickness 2x must scale rod mass 4x: {ratio}"
        );
    }
    assert!(
        (thick_hair.system.contact_radius - 80e-6).abs() < 1e-9,
        "contact radius not scaled: {}",
        thick_hair.system.contact_radius
    );
    assert!(
        ((thick_hair.system.contact_radius / canonical.system.contact_radius) - 2.0).abs() < 1e-6
    );
    assert!(
        (thick_hair.hair_surface_material().strand_radius_m - 80e-6).abs() < 1e-9,
        "render radius not scaled: {}",
        thick_hair.hair_surface_material().strand_radius_m
    );
    assert!((crate::hair_parameters::render_fibre_radius(&thick_params) - 0.00060).abs() < 1e-9);
    assert_groom_invariants(&thick_hair, &thick_params, "thick-canonical");
}

#[test]
fn back_centre_is_covered_without_gap() {
    let body = body();
    let long = build(
        &body,
        &custom(serde_json::json!({
            "style": "straight", "length_m": 0.55, "density": 0.55,
            "fringe_length_m": 0.0, "layering": 0.2,
        })),
    );
    let (coverage, centre_guides, centre_bins) = back_band_coverage(&long);
    eprintln!(
        "BACK COVERAGE straight-long: coverage={coverage:.3} centre_guides={centre_guides} centre_bins={centre_bins}"
    );
    assert!(
        coverage >= 0.85,
        "back-centre gap: only {coverage:.2} of back x-bins occupied"
    );
    assert!(
        centre_guides >= 8,
        "centre-back strip has {centre_guides} guides"
    );
    assert_eq!(centre_bins, 4, "centre back bins not all occupied");

    for name in ["bob", "curly"] {
        let parameters =
            HairParameters::from_file(preset_dir().join(format!("{name}.json"))).unwrap();
        let hair = build(&body, &parameters);
        let (coverage, centre_guides, centre_bins) = back_band_coverage(&hair);
        eprintln!(
            "BACK COVERAGE {name}: coverage={coverage:.3} centre_guides={centre_guides} centre_bins={centre_bins}"
        );
        assert!(coverage >= 0.85, "{name}: back-centre gap ({coverage:.2})");
        assert!(
            centre_guides >= 4,
            "{name}: only {centre_guides} centre-back guides"
        );
        assert_eq!(centre_bins, 4, "{name}: centre back bins not all occupied");
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn tied_styles_build_wrap_bands_and_plait() {
    let body = body();
    for (name, min_wraps) in [
        ("high-ponytail", 10),
        ("low-bun", 10),
        ("half-up", 8),
        ("twin-tails", 8),
        ("braid", 10),
        ("fishtail-braid", 10),
        ("space-buns", 8),
        ("braided-bun", 10),
        ("chignon", 10),
        ("half-up-bun", 8),
        ("bubble-ponytail", 10),
        ("braided-half-up", 8),
    ] {
        let parameters = HairParameters::from_file(preset_dir().join(format!("{name}.json")))
            .unwrap()
            .patched(&serde_json::json!({"density": 0.40, "baby_hair_strength": 0.0}))
            .unwrap();
        let hair = build(&body, &parameters);
        let total = hair.system.rods().len();
        let wraps = hair.wrap_guides.iter().filter(|flag| **flag).count();
        assert!(
            wraps >= min_wraps && wraps * 3 < total,
            "{name}: expected a minority wrap band >= {min_wraps}, got {wraps}/{total}"
        );
        let regular = hair
            .system
            .rods()
            .iter()
            .zip(&hair.wrap_guides)
            .filter(|(_, wrap)| !**wrap)
            .filter(|(rod, _)| guide_arc(rod) >= 0.34)
            .count();
        assert!(
            regular > total / 2,
            "{name}: too few regular guides: {regular}/{total}"
        );
    }
    // Braided crown has no wrap ring (its band is the braid itself), and its
    // regular guides follow the full band arc.
    let crown = HairParameters::from_file(preset_dir().join("braided-crown.json"))
        .unwrap()
        .patched(&serde_json::json!({"density": 0.40, "baby_hair_strength": 0.0}))
        .unwrap();
    let crown_hair = build(&body, &crown);
    assert!(
        crown_hair.wrap_guides.iter().all(|flag| !*flag),
        "braided-crown should not use tie wraps"
    );
    let crown_regular = crown_hair
        .system
        .rods()
        .iter()
        .filter(|rod| guide_arc(rod) > 0.36)
        .count();
    assert!(
        crown_regular > crown_hair.system.rods().len() / 2,
        "braided-crown regular guides too few: {crown_regular}"
    );

    // Fishtail crown: no wrap ring, full band arcs, two-strand herringbone.
    let fcrown = HairParameters::from_file(preset_dir().join("fishtail-crown.json"))
        .unwrap()
        .patched(&serde_json::json!({"density": 0.40, "baby_hair_strength": 0.0}))
        .unwrap();
    let fcrown_hair = build(&body, &fcrown);
    assert!(
        fcrown_hair.wrap_guides.iter().all(|flag| !*flag),
        "fishtail-crown should not use tie wraps"
    );
    let fcrown_regular = fcrown_hair
        .system
        .rods()
        .iter()
        .filter(|rod| guide_arc(rod) > 0.36)
        .count();
    assert!(
        fcrown_regular > fcrown_hair.system.rods().len() / 2,
        "fishtail-crown regular guides too few: {fcrown_regular}"
    );
    // Loose-tendrils updo: low chignon wrap band plus free short face tendrils.
    let tendrils = HairParameters::from_file(preset_dir().join("loose-tendrils.json"))
        .unwrap()
        .patched(&serde_json::json!({"density": 0.40, "baby_hair_strength": 0.0}))
        .unwrap();
    let tendril_hair = build(&body, &tendrils);
    let tendril_wraps = tendril_hair
        .wrap_guides
        .iter()
        .filter(|flag| **flag)
        .count();
    assert!(
        tendril_wraps >= 8,
        "loose-tendrils wrap band too small: {tendril_wraps}"
    );
    let free_tendrils = tendril_hair
        .system
        .rods()
        .iter()
        .zip(&tendril_hair.wrap_guides)
        .filter(|(rod, wrap)| !**wrap && guide_arc(rod) < 0.30)
        .count();
    assert!(
        free_tendrils >= 10,
        "loose-tendrils has too few free face tendrils: {free_tendrils}"
    );

    // Interleaved strand geometry: the 3-strand tail (braid) spreads laterally
    // into multiple strands at mid-tail; the 2-strand fishtail spreads less; the
    // crown band has genuine radial/polar ridge variation across strands.
    let lateral_spread = |name: &str| -> f32 {
        let parameters = HairParameters::from_file(preset_dir().join(format!("{name}.json")))
            .unwrap()
            .patched(&serde_json::json!({"density": 0.40, "baby_hair_strength": 0.0}))
            .unwrap();
        let hair = build(&body, &parameters);
        let xs: Vec<f32> = hair
            .system
            .rods()
            .iter()
            .zip(&hair.wrap_guides)
            .filter(|(_, wrap)| !**wrap)
            .filter_map(|(rod, _)| {
                let nodes = rod.positions();
                (nodes.len() > 15).then(|| nodes[nodes.len() / 2][0] as f32)
            })
            .collect();
        let min = xs.iter().copied().fold(f32::INFINITY, f32::min);
        let max = xs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        max - min
    };
    let braid_spread = lateral_spread("braid");
    assert!(
        braid_spread > 0.025,
        "braid tail has no interleaved strand spread: {braid_spread:.4} m"
    );
    let fishtail_spread = lateral_spread("fishtail-braid");
    assert!(
        fishtail_spread > 0.018,
        "fishtail tail has no herringbone strand spread: {fishtail_spread:.4} m"
    );
    let bubble_spread = lateral_spread("bubble-ponytail");
    assert!(
        bubble_spread > 0.018,
        "bubble ponytail tail has no segmented bundle spread: {bubble_spread:.4} m"
    );
    let crown_spread = lateral_spread("braided-crown");
    assert!(
        crown_spread > 0.02,
        "braided-crown band is flat: {crown_spread:.4} m"
    );

    // French/Dutch braids: no wrap flags, full back-braid arcs, and distinct
    // silhouettes (Dutch lifts the strands outward/inverted).
    let mut braid_directions = std::collections::BTreeSet::new();
    for name in ["french-braid", "dutch-braid"] {
        let parameters = HairParameters::from_file(preset_dir().join(format!("{name}.json")))
            .unwrap()
            .patched(&serde_json::json!({"density": 0.40, "baby_hair_strength": 0.0}))
            .unwrap();
        let hair = build(&body, &parameters);
        assert!(
            hair.wrap_guides.iter().all(|flag| !*flag),
            "{name}: back braid should not use tie wraps"
        );
        let total = hair.system.rods().len();
        let braided = hair
            .system
            .rods()
            .iter()
            .filter(|rod| guide_arc(rod) > 0.28)
            .count();
        assert!(
            braided > total * 3 / 4,
            "{name}: expected back-braid arcs, got {braided}/{total}"
        );
        // Mid-braid centre-of-mass depth distinguishes over/under ridge styling.
        let (mut mean_x, mut mean_y, mut mean_z, mut n) = (0.0f64, 0.0f64, 0.0f64, 0usize);
        for rod in hair.system.rods() {
            let nodes = rod.positions();
            if nodes.len() > 14 && guide_arc(rod) > 0.28 {
                let p = nodes[nodes.len() / 2];
                mean_x += p[0];
                mean_y += p[1];
                mean_z += p[2];
                n += 1;
            }
        }
        assert!(n > 0);
        braid_directions.insert((
            (mean_x / n as f64 * 1e4).round() as i64,
            (mean_y / n as f64 * 1e4).round() as i64,
            (mean_z / n as f64 * 1e4).round() as i64,
        ));
    }
    assert_eq!(
        braid_directions.len(),
        2,
        "French and Dutch braid silhouettes are identical"
    );
}

#[test]
fn representative_presets_build_admit_and_stay_bounded() {
    let body = body();
    for name in [
        "bob",
        "high-ponytail",
        "braided-crown",
        "braid",
        "soft-waves",
    ] {
        let parameters =
            HairParameters::from_file(preset_dir().join(format!("{name}.json"))).unwrap();
        let hair = build(&body, &parameters);
        assert_groom_invariants(&hair, &parameters, name);
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        hair.append(&mut vertices, &mut indices);
        assert_eq!(
            vertices.len(),
            hair.system.rods().len() * 21 * FOLLOWERS_PER_GUIDE * 4
        );
        assert_eq!(
            indices.len(),
            hair.system.rods().len() * 20 * FOLLOWERS_PER_GUIDE * 4 * 6
        );
        assert!(vertices.iter().all(|v| {
            v.position.iter().all(|x| x.is_finite())
                && v.color.iter().all(|x| x.is_finite())
                && v.uv[0] == -7.0
                && (0.0..=1.0).contains(&v.uv[1])
                && (0.15..=1.0).contains(&v.color[3])
        }));
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn style_signatures_are_measurable() {
    let body = body();
    let straight_short = build(&body, &custom(free_patch("straight", 0.20)));
    let straight_long = build(&body, &custom(free_patch("straight", 0.55)));
    assert_groom_invariants(
        &straight_short,
        &custom(free_patch("straight", 0.20)),
        "short",
    );
    let short_arc = mean_arc(&straight_short);
    let long_arc = mean_arc(&straight_long);
    assert!(
        long_arc > short_arc * 2.0 && long_arc > 0.45 && short_arc < 0.25,
        "length signature: short={short_arc:.3} long={long_arc:.3}"
    );

    // Layering: zero layering gives uniform arc lengths; full layering varies them.
    let blunt = build(
        &body,
        &custom(serde_json::json!({
            "style": "straight", "length_m": 0.40, "density": 0.38,
            "fringe_length_m": 0.0, "layering": 0.0, "volume_lift": 0.0,
        })),
    );
    let layered = build(
        &body,
        &custom(serde_json::json!({
            "style": "straight", "length_m": 0.40, "density": 0.38,
            "fringe_length_m": 0.0, "layering": 1.0, "volume_lift": 0.0,
        })),
    );
    assert!(
        arc_std(&blunt) < 0.006,
        "blunt cut should have near-uniform lengths: {}",
        arc_std(&blunt)
    );
    assert!(
        arc_std(&layered) > 0.02 && arc_std(&layered) > arc_std(&blunt) * 5.0,
        "layering signature: blunt={:.5} layered={:.5}",
        arc_std(&blunt),
        arc_std(&layered)
    );

    // Wave and curl add local turning at similar overall length.
    let straight_base = mean_turning(&straight_long);
    let wavy = build(
        &body,
        &custom(serde_json::json!({
            "style": "straight", "length_m": 0.45, "density": 0.38,
            "fringe_length_m": 0.0, "layering": 0.0, "volume_lift": 0.0,
            "wave_amplitude_m": 0.015, "wave_frequency": 18.0,
        })),
    );
    let wavy_turn = mean_turning(&wavy);
    assert!(
        wavy_turn > straight_base * 1.4,
        "wave signature: straight={straight_base:.2} wavy={wavy_turn:.2} rad/m"
    );
    let curly = build(
        &body,
        &custom(serde_json::json!({
            "style": "curly", "length_m": 0.34, "density": 0.38,
            "fringe_length_m": 0.0, "layering": 0.0, "volume_lift": 0.0,
        })),
    );
    let curly_turn = mean_turning(&curly);
    assert!(
        curly_turn > straight_base * 2.0,
        "curl signature: straight={straight_base:.2} curly={curly_turn:.2} rad/m"
    );
    let coily = build(
        &body,
        &custom(serde_json::json!({
            "style": "coily", "length_m": 0.22, "density": 0.38,
            "fringe_length_m": 0.0, "layering": 0.0, "volume_lift": 0.0,
            "curl_radius_m": 0.008,
        })),
    );
    let coily_turn = mean_turning(&coily);
    assert!(
        coily_turn > curly_turn * 1.05,
        "coil signature: curly={curly_turn:.2} coily={coily_turn:.2} rad/m"
    );

    // Fringe: roots in the front zone get short bangs; disabling the fringe makes
    // every guide follow the full requested length.
    let with_fringe = build(
        &body,
        &custom(serde_json::json!({
            "style": "straight", "length_m": 0.45, "density": 0.38,
            "fringe_length_m": 0.09, "fringe_width_m": 0.08,
            "layering": 0.0, "volume_lift": 0.0,
        })),
    );
    let short_bangs = with_fringe
        .system
        .rods()
        .iter()
        .enumerate()
        .filter(|(_, rod)| guide_arc(rod) < 0.12)
        .count();
    let plain_short = straight_long
        .system
        .rods()
        .iter()
        .filter(|rod| guide_arc(rod) < 0.12)
        .count();
    assert!(
        short_bangs > 10,
        "fringe signature: {short_bangs} short bangs"
    );
    assert_eq!(plain_short, 0);
    for (guide, rod) in with_fringe.system.rods().iter().enumerate() {
        if guide_arc(rod) < 0.12 {
            let root = with_fringe.roots[guide];
            assert!(
                root.z > 0.02 && root.x.abs() < 0.09,
                "bang root outside fringe zone"
            );
        }
    }

    // Density changes the bounded guide count.
    let dense = build(
        &body,
        &custom(serde_json::json!({
            "style": "straight", "length_m": 0.25, "density": 1.0, "fringe_length_m": 0.0,
        })),
    );
    assert!(
        dense.system.rods().len() > straight_long.system.rods().len() * 2,
        "density signature: {} vs {}",
        dense.system.rods().len(),
        straight_long.system.rods().len()
    );

    // Follower signatures: clumping lowers nearest-neighbour distance, frizz
    // raises RMS spread and flyaways raise the maximum outlier offset.
    let base_params = custom(free_patch("straight", 0.55));
    let base_offsets = render_follower_offsets(
        straight_long.system.rods(),
        &straight_long.collider,
        &base_params,
    )
    .unwrap();
    let clumped_params = custom(serde_json::json!({
        "style": "straight", "length_m": 0.55, "density": 0.38,
        "fringe_length_m": 0.0, "layering": 0.0, "volume_lift": 0.0,
        "clump_strength": 1.0, "clump_size": 0.2,
    }));
    let clumped_offsets = render_follower_offsets(
        straight_long.system.rods(),
        &straight_long.collider,
        &clumped_params,
    )
    .unwrap();
    let base_nn = follower_nearest_neighbour_mean(&base_offsets);
    let clumped_nn = follower_nearest_neighbour_mean(&clumped_offsets);
    assert!(
        clumped_nn < base_nn * 0.85,
        "clump signature: base_nn={base_nn:.5} clumped_nn={clumped_nn:.5}"
    );
    let frizz_params = custom(serde_json::json!({
        "style": "straight", "length_m": 0.55, "density": 0.38,
        "fringe_length_m": 0.0, "layering": 0.0, "volume_lift": 0.0,
        "frizz": 1.0,
    }));
    let frizz_offsets = render_follower_offsets(
        straight_long.system.rods(),
        &straight_long.collider,
        &frizz_params,
    )
    .unwrap();
    assert!(
        offset_rms(&frizz_offsets) > offset_rms(&base_offsets) * 1.15,
        "frizz signature: base={:.5} frizz={:.5}",
        offset_rms(&base_offsets),
        offset_rms(&frizz_offsets)
    );
    let flyaway_params = custom(serde_json::json!({
        "style": "straight", "length_m": 0.55, "density": 0.38,
        "fringe_length_m": 0.0, "layering": 0.0, "volume_lift": 0.0,
        "frizz": 0.02, "flyaways": 1.0,
    }));
    let flyaway_offsets = render_follower_offsets(
        straight_long.system.rods(),
        &straight_long.collider,
        &flyaway_params,
    )
    .unwrap();
    assert!(
        offset_max(&flyaway_offsets) > offset_max(&base_offsets) * 1.5,
        "flyaway signature: base={:.5} flyaway={:.5}",
        offset_max(&base_offsets),
        offset_max(&flyaway_offsets)
    );
    // Round-47 flyaway realism: excursions are distal, monotonic tip-directed
    // strays — not the old mid-guide bulge-and-return loop (0.45u + 0.8 sin(pi u)).
    // Isolate the flyaway excursion against an identical zero-flyaway offset set.
    let no_flyaway_params = custom(serde_json::json!({
        "style": "straight", "length_m": 0.55, "density": 0.38,
        "fringe_length_m": 0.0, "layering": 0.0, "volume_lift": 0.0,
        "frizz": 0.02, "flyaways": 0.0,
    }));
    let no_flyaway_offsets = render_follower_offsets(
        straight_long.system.rods(),
        &straight_long.collider,
        &no_flyaway_params,
    )
    .unwrap();
    let mut selected = 0usize;
    let mut bulge = 0usize;
    let mut max_delta = 0.0f32;
    let mut max_tip_delta = 0.0f32;
    let mut first_delta = 0.0f32;
    let mut total_fibres = 0usize;
    let mut min_ratio = 9.0f32;
    for (with, without) in flyaway_offsets.iter().zip(&no_flyaway_offsets) {
        assert_eq!(with.len(), without.len());
        let npos = with.len() / 60;
        total_fibres += 60;
        for fibre in 0..60 {
            let mut mx = 0.0f32;
            let mut last = 0.0f32;
            let mut first = 0.0f32;
            for j in 0..npos {
                let d = (with[j * 60 + fibre] - without[j * 60 + fibre]).length();
                mx = mx.max(d);
                if j == npos - 1 {
                    last = d;
                }
                if j == 0 {
                    first = d;
                }
            }
            if last > 0.002 {
                selected += 1;
                max_delta = max_delta.max(mx);
                max_tip_delta = max_tip_delta.max(last);
                first_delta = first_delta.max(first);
                // Old loop: mid-guide bulge 1.025x amplitude returns to 0.45x
                // at the tip (last/mx ≈ 0.44). Tamed stray: tip keeps most of
                // the excursion (skin-clearance projection can shave a little).
                let ratio = last / mx.max(1e-6);
                min_ratio = min_ratio.min(ratio);
                if ratio < 0.55 {
                    bulge += 1;
                }
            }
        }
    }
    let frac = selected as f32 / total_fibres as f32;
    assert!(
        (0.20..=0.42).contains(&frac),
        "flyaway follower share {selected}/{total_fibres} = {frac}"
    );
    // A few tips are shaved by the skin-clearance projection at the ends
    // (clearance outliers); the old bulge-and-return formula made *every*
    // selected fibre return to ~0.44x at the tip.
    assert!(
        bulge * 20 <= selected,
        "flyaway excursions bulge back toward the guide (loops): {bulge}/{selected}"
    );
    assert!(
        max_delta <= 0.018 && max_tip_delta > 0.006 && first_delta < 0.0015,
        "flyaway excursion bounds: max {max_delta:.4} tip {max_tip_delta:.4} root {first_delta:.5}"
    );
    for (label, offsets) in [
        ("base", &base_offsets),
        ("clumped", &clumped_offsets),
        ("frizz", &frizz_offsets),
        ("flyaway", &flyaway_offsets),
    ] {
        assert!(
            offsets.iter().flatten().all(|offset| offset.is_finite()),
            "{label}: nonfinite follower"
        );
    }
}

#[test]
fn generation_is_deterministic() {
    let body = body();
    let parameters = custom(serde_json::json!({
        "style": "curly", "length_m": 0.34, "density": 0.5,
        "fringe_length_m": 0.0, "frizz": 0.35, "flyaways": 0.3,
        "clump_strength": 0.6, "clump_size": 0.3,
    }));
    let first = build(&body, &parameters);
    let second = build(&body, &parameters);
    assert_eq!(
        serde_json::to_vec(&first.checkpoint()).unwrap(),
        serde_json::to_vec(&second.checkpoint()).unwrap(),
        "same parameters produced different solver state"
    );
    assert_eq!(first.targets, second.targets);
    assert_eq!(first.root_bindings, second.root_bindings);
    assert_eq!(
        format!("{:?}", first.render_offsets),
        format!("{:?}", second.render_offsets)
    );
    assert_eq!(first.render_indices, second.render_indices);
    let (mut av, mut ai) = (Vec::new(), Vec::new());
    first.append(&mut av, &mut ai);
    let (mut bv, mut bi) = (Vec::new(), Vec::new());
    second.append(&mut bv, &mut bi);
    assert_eq!(ai, bi);
    for (a, b) in av.iter().zip(&bv) {
        assert_eq!(a.position, b.position);
        assert_eq!(a.color, b.color);
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn free_and_tied_styles_settle_without_instability() {
    let body = body();
    let vertices = body.mesh.vertices();
    // Free wavy style: tips move under gravity/air but stay admitted.
    let wave_params = custom(serde_json::json!({
        "style": "soft-waves", "length_m": 0.42, "density": 0.42,
        "fringe_length_m": 0.0, "frizz": 0.1, "flyaways": 0.1,
    }));
    let mut wave = build(&body, &wave_params);
    let rest: Vec<Vec<[f64; 3]>> = wave
        .system
        .rods()
        .iter()
        .map(|rod| rod.rest_positions().to_vec())
        .collect();
    for tick in 1..=3 {
        wave.advance(
            1.0 / 120.0,
            f64::from(tick) / 120.0,
            Mat4::IDENTITY,
            vertices,
        )
        .unwrap_or_else(|error| panic!("free style tick {tick} rejected: {error}"));
        wave.verify(Mat4::IDENTITY).unwrap();
        for rod in wave.system.rods() {
            assert!(rod.max_relative_stretch() < 0.05);
        }
    }
    let movement = wave
        .system
        .rods()
        .iter()
        .zip(&rest)
        .flat_map(|(rod, rest)| {
            rod.positions()
                .iter()
                .zip(rest)
                .map(|(now, rest)| {
                    let d: [f64; 3] = std::array::from_fn(|a| now[a] - rest[a]);
                    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
                })
                .collect::<Vec<_>>()
        })
        .fold(0.0f64, f64::max);
    assert!(
        movement > 0.001 && movement < 0.30,
        "free style movement out of range: {movement:.4} m"
    );

    // Tied high ponytail: held-groom material keeps the gathered shape bounded.
    let tie_params = custom(serde_json::json!({
        "style": "high-ponytail", "length_m": 0.45, "density": 0.45,
        "fringe_length_m": 0.0, "tie_hold": 0.95,
    }));
    assert!(tie_params.uses_hold());
    let material = crate::hair_generator::guide_material(&tie_params);
    assert!(material.young_modulus > 5.0 * HairMaterial::default().young_modulus);
    let mut tied = build(&body, &tie_params);
    assert_groom_invariants(&tied, &tie_params, "tied-settle");
    let tied_rest: Vec<Vec<[f64; 3]>> = tied
        .system
        .rods()
        .iter()
        .map(|rod| rod.rest_positions().to_vec())
        .collect();
    for tick in 1..=3 {
        tied.advance(
            1.0 / 120.0,
            f64::from(tick) / 120.0,
            Mat4::IDENTITY,
            vertices,
        )
        .unwrap_or_else(|error| panic!("tied style tick {tick} rejected: {error}"));
        tied.verify(Mat4::IDENTITY).unwrap();
        for rod in tied.system.rods() {
            assert!(rod.max_relative_stretch() < 0.05);
        }
    }
    let tied_move = tied
        .system
        .rods()
        .iter()
        .zip(&tied_rest)
        .flat_map(|(rod, rest)| {
            rod.positions()
                .iter()
                .zip(rest)
                .map(|(now, rest)| {
                    let d: [f64; 3] = std::array::from_fn(|a| now[a] - rest[a]);
                    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
                })
                .collect::<Vec<_>>()
        })
        .fold(0.0f64, f64::max);
    assert!(
        tied_move < 0.25,
        "held groom lost its authored shape: {tied_move:.4} m"
    );
}

#[test]
#[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
fn every_preset_admits_without_penetration_and_stays_bounded() {
    let body = body();
    let mut count = 0usize;
    for path in preset_files() {
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let parameters = HairParameters::from_file(&path).unwrap();
        let hair = build(&body, &parameters);
        assert_groom_invariants(&hair, &parameters, &name);
        let free_long = parameters.resolved_tie() == crate::hair_parameters::TieStyle::None
            && parameters.length_m >= 0.20
            && matches!(
                parameters.style,
                Hairstyle::SleekLong
                    | Hairstyle::SoftWaves
                    | Hairstyle::BeachWaves
                    | Hairstyle::Bob
                    | Hairstyle::Lob
                    | Hairstyle::SideSweptBangs
                    | Hairstyle::HalfUp
                    | Hairstyle::Curly
            );
        if free_long {
            let (coverage, centre_guides, centre_bins) = back_band_coverage(&hair);
            assert!(
                coverage >= 0.85,
                "{name}: back-centre gap, coverage {coverage:.2}"
            );
            assert!(
                centre_guides >= 4 && centre_bins == 4,
                "{name}: centre-back not covered (guides={centre_guides}, bins={centre_bins})"
            );
        }
        // Density controls regular scalp guides; hairline baby hairs are extra
        // short fine guides on top of that target (clamped to MAX_GUIDE_COUNT).
        let baby_extra = (parameters.baby_hair_strength.clamp(0.0, 1.0) * 48.0).round() as usize;
        let expected = (parameters.bounded_guide_count() + baby_extra).min(MAX_GUIDE_COUNT);
        assert!(
            hair.system.rods().len() <= expected,
            "{name}: {} guides exceed density + baby target {expected}",
            hair.system.rods().len()
        );
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        hair.append(&mut vertices, &mut indices);
        assert_eq!(
            vertices.len(),
            hair.system.rods().len() * 21 * FOLLOWERS_PER_GUIDE * 4,
            "{name}: full render topology"
        );
        for (index, vertex) in vertices.iter().enumerate() {
            assert!(
                vertex.position.iter().all(|x| x.is_finite()),
                "{name}: nonfinite vertex {index}"
            );
            assert_eq!(vertex.uv[0], -7.0, "{name}: hair uv marker");
            assert!((0.0..=1.0).contains(&vertex.uv[1]), "{name}: uv.y");
            assert!(
                (0.15..=1.0).contains(&vertex.color[3]),
                "{name}: alpha {} outside AO bounds",
                vertex.color[3]
            );
            assert!(
                vertex.color[..3].iter().all(|x| x.is_finite() && *x >= 0.0),
                "{name}: colour"
            );
        }
        count += 1;
    }
    assert_eq!(count, 46, "slow sweep must cover all 46 presets");
    // Prepared-body canonical count is 469; default on the plain asset is the
    // same canonical cell selection, keeping both assets on the same path.
    let prepared = prepared_body();
    let prepared_default =
        FemaleHair::new(prepared.mesh.vertices(), prepared.mesh.indices()).unwrap();
    assert_eq!(prepared_default.system.rods().len(), 469);
    let prepared_parameterized = build(&prepared, &HairParameters::default());
    assert_eq!(
        serde_json::to_vec(&prepared_default.checkpoint()).unwrap(),
        serde_json::to_vec(&prepared_parameterized.checkpoint()).unwrap()
    );
}

/// Full preset settle sweep (every preset, 3 ticks) for release/slow verification.
#[test]
#[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
fn every_preset_settles_for_a_few_ticks() {
    let body = body();
    let vertices = body.mesh.vertices();
    for path in preset_files() {
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let parameters = HairParameters::from_file(&path).unwrap();
        let mut hair = build(&body, &parameters);
        for tick in 1..=3 {
            hair.advance(
                1.0 / 120.0,
                f64::from(tick) / 120.0,
                Mat4::IDENTITY,
                vertices,
            )
            .unwrap_or_else(|error| panic!("{name}: tick {tick} rejected: {error}"));
            hair.verify(Mat4::IDENTITY)
                .unwrap_or_else(|error| panic!("{name}: {error}"));
            for rod in hair.system.rods() {
                assert!(
                    rod.max_relative_stretch() < 0.05,
                    "{name}: strain {} at tick {tick}",
                    rod.max_relative_stretch()
                );
            }
        }
    }
}

#[path = "hair_scatter_tests.rs"]
mod scatter_tests;

#[test]
#[ignore = "builds the physical wave and braid presets and the full follower cache"]
fn ribbon_reuse_after_zoom_matches_the_cold_groom() {
    let asset = body();
    for style in ["soft-waves", "braid"] {
        let parameters =
            HairParameters::from_file(preset_dir().join(format!("{style}.json"))).unwrap();
        let hair = FemaleHair::new_parameterized_with_groom_and_hair_parameters(
            asset.mesh.vertices(),
            asset.mesh.indices(),
            Default::default(),
            false,
            parameters,
        )
        .unwrap();
        let cold = hair
            .ribbon_frame(Mat4::IDENTITY, RibbonDetail::Figure)
            .unwrap()
            .0;
        let mut samples = Vec::new();
        hair.ribbon_centres(RibbonDetail::Full, &mut samples);
        // Different density, retained memory, and all material channels.
        for detail in [RibbonDetail::Tiny, RibbonDetail::Figure] {
            hair.ribbon_centres(detail, &mut samples);
            let (mesh, _) = hair.ribbon_frame(Mat4::IDENTITY, detail).unwrap();
            let coords = mesh.explicit_material_coordinates().unwrap();
            let normals = mesh.authored_normals().unwrap();
            assert_eq!(samples.len() * 2, mesh.vertices().len());
            for (i, sample) in samples.iter().enumerate() {
                let [r, w, light] = sample.profile;
                assert_eq!(coords[2 * i], [-r, -w, light]);
                assert_eq!(coords[2 * i + 1], sample.profile);
                for v in [2 * i, 2 * i + 1] {
                    assert_eq!(sample.centre, mesh.vertices()[v]);
                    assert_eq!(sample.tangent, normals[v]);
                }
            }
            if detail == RibbonDetail::Figure {
                assert_eq!(mesh.vertices(), cold.vertices());
                assert_eq!(mesh.authored_normals(), cold.authored_normals());
                assert_eq!(
                    mesh.explicit_material_coordinates(),
                    cold.explicit_material_coordinates()
                );
                assert_eq!(mesh.indices(), cold.indices());
            }
        }
    }
}

#[test]
#[ignore = "slow: builds all 46 physical grooms and their cubic ribbon meshes"]
#[allow(clippy::too_many_lines)]
fn ribbon_catalogue_geometry() {
    let asset = body();
    let paths = preset_files();
    assert_eq!(paths.len(), 46);
    let mut failures = Vec::new();
    for path in paths {
        let parameters = HairParameters::from_file(&path).unwrap();
        let result = FemaleHair::new_parameterized_with_groom_and_hair_parameters(
            asset.mesh.vertices(),
            asset.mesh.indices(),
            Default::default(),
            false,
            parameters,
        );
        let hair = match result {
            Ok(hair) => hair,
            Err(reason) => {
                failures.push((path, reason));
                continue;
            }
        };
        let mesh = hair.ribbons(Mat4::IDENTITY).unwrap();
        let (stub_verts, stub_indices) = hair.stubble_counts();
        let (fray_verts, fray_indices) = hair.fray_counts(RibbonDetail::Full);
        {
            let forks = hair.fray_forks_total();
            println!(
                "R62 PRESET {:<24} fray_verts={:<6} fray_idx={:<7} forks={:<6} guides={}",
                path.file_stem().unwrap().to_string_lossy(),
                fray_verts,
                fray_indices,
                forks,
                hair.system.rods().len()
            );
        }
        assert!(
            // 12,550 = 8,000 stubble + 700 baby + 1,950 wisps + 1,000 fringe
            // + 900 halo (short styles without guides >=0.16 m, e.g.
            // curly-pixie, get no escape layer); long-guide presets add 1,500
            // escape = 14,050.
            (12400..=14200).contains(&hair.stubble_len()),
            "{}: scalp stubble+baby+wisp+fringe+halo+escape count {} outside 12400..=14200",
            path.display(),
            hair.stubble_len()
        );
        assert!(stub_verts > 0 && stub_indices > 0);
        // Tip-fray is a hanging-end layer: free-end styles get it, up-dos
        // (e.g. space-buns) legitimately get none; vertices and indices must
        // both be zero or both positive.
        assert_eq!(
            fray_verts == 0,
            fray_indices == 0,
            "{}: fray vertices {fray_verts} vs indices {fray_indices}",
            path.display()
        );
        // Round-61 up-do proof: pure bun/tie styles (no free hanging ends) get
        // ZERO tip-fray; free-end styles get the medium tier (and stay <3% of
        // guide vertices; heavy long tails ~2.2–2.6%).
        let stem = path.file_stem().unwrap().to_string_lossy().to_string();
        // Round-62: the up-do zero-proof now classifies ALL 46 presets. Pure
        // up-dos / tied buns / crown braids / short styles (no free hanging
        // ends) get exactly 0; the other presets get frays on their hanging
        // ends only. Anything not in either list fails ("unclassified").
        let updo_zero = [
            "afro-puff",
            "braided-bun",
            "braided-crown",
            "chignon",
            "coily-afro",
            "curly-pixie",
            "dutch-braid",
            "fishtail-crown",
            "loose-tendrils",
            "low-bun",
            "low-twist",
            "pixie",
            "space-buns",
        ];
        let hanging = [
            "auburn-highlights",
            "beach-waves",
            "bob",
            "bob-with-bangs",
            "bob-with-curtain-bangs",
            "braid",
            "braided-half-up",
            "brown-to-blonde-ombre",
            "bubble-ponytail",
            "copper-red",
            "curly",
            "curly-fringe",
            "fishtail-braid",
            "french-braid",
            "half-up",
            "half-up-bun",
            "high-ponytail",
            "jet-black",
            "lob",
            "long-curtain-bangs",
            "long-layers",
            "platinum-blonde",
            "platinum-roots",
            "ponytail-wrap",
            "salt-and-pepper",
            "side-swept-bangs",
            "silver-gray",
            "sleek-long",
            "soft-waves",
            "sun-kissed-balayage",
            "twin-tails",
            "wavy-bob",
            "wolf-cut",
        ];
        assert_eq!(
            updo_zero.len() + hanging.len(),
            46,
            "46-preset classification"
        );
        assert!(
            updo_zero.contains(&stem.as_str()) || hanging.contains(&stem.as_str()),
            "{}: preset not classified in the 46-preset up-do proof",
            path.display()
        );
        if updo_zero.contains(&stem.as_str()) {
            assert_eq!(
                (fray_verts, fray_indices),
                (0, 0),
                "{}: pure up-do must get no tip-fray",
                path.display()
            );
        }
        if hanging.contains(&stem.as_str()) {
            assert!(
                fray_verts > 0 && fray_indices > 0,
                "{}: hanging ends need tip-fray",
                path.display()
            );
        }
        assert!(
            fray_verts * 100 < hair.system.rods().len() * 60 * 82 * 3,
            "{}: fray {fray_verts} exceeds 3% of guide verts",
            path.display()
        );
        assert_eq!(
            mesh.indices().len(),
            hair.system.rods().len() * 60 * 40 * 6 + fray_indices + stub_indices,
            "{}: guide ribbon + tip-fray + stubble index count",
            path.display()
        );
        assert_eq!(
            mesh.vertices().len(),
            hair.system.rods().len() * 60 * 82 + fray_verts + stub_verts,
            "{}: guide ribbon + tip-fray + stubble vertex count",
            path.display()
        );
        assert!(
            mesh.vertices().iter().all(|vertex| {
                vertex.position.iter().all(|value| value.is_finite())
                    && (0.15..=1.0).contains(&vertex.color[3])
            }),
            "{}: nonfinite ribbon vertex or AO outside bounds",
            path.display()
        );
        assert!(
            mesh.explicit_material_coordinates()
                .unwrap()
                .chunks_exact(2)
                .all(|pair| {
                    pair[0][0] < 0.0
                        && pair[0][0] == -pair[1][0]
                        && (0.0..=1.0).contains(&pair[0][2])
                        && pair[0][0].is_finite()
                }),
            "{}",
            path.display()
        );
    }
    assert!(failures.is_empty(), "{failures:?}");
}
