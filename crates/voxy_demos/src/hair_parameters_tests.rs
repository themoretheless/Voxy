//! Unit tests for hairstyle parameters, pigment, gradients, AO and validation.
use super::*;

#[test]
fn defaults_match_schema_and_schema_matches_compiled_asset() {
    let asset: serde_json::Value = serde_json::from_str(include_str!(
        "../../../assets/characters/hair-controls.json"
    ))
    .expect("compiled hair control schema");
    assert_eq!(HairParameters::schema(), asset);
    let defaults = HairParameters::default();
    assert_eq!(
        defaults.to_json()["style"],
        serde_json::json!("short-layered")
    );
    assert_eq!(defaults.to_json()["tie_style"], serde_json::json!("auto"));
    assert_eq!(defaults.to_json()["parting"], serde_json::json!("none"));
    assert_eq!(defaults.eumelanin, 0.80);
    for c in all_controls() {
        if c.options.is_empty() {
            let value = defaults.value(c.key).unwrap();
            assert_eq!(value, c.default as f32, "{} default drift", c.key);
        } else {
            assert_eq!(defaults.option(c.key).unwrap(), default_option(c));
        }
    }
    assert!(defaults.validate().is_ok());
    assert!(defaults.geometry_is_default());
    assert!(defaults.followers_are_default());
    assert!(defaults.pigment_is_default());
    assert_eq!(defaults.bounded_guide_count(), 469);
}

#[test]
fn json_roundtrip_and_patching_are_atomic() {
    let p = HairParameters::default()
        .patched(&serde_json::json!({
            "style": "bob",
            "length_m": 0.22,
            "parting": "left",
            "frizz": 0.4,
            "eumelanin": 0.35,
            "pheomelanin": 0.6
        }))
        .unwrap();
    assert_eq!(p.style, Hairstyle::Bob);
    assert_eq!(p.parting, Parting::Left);
    assert!((p.length_m - 0.22).abs() < 1e-7);
    let roundtrip = HairParameters::from_json(&p.to_json().to_string()).unwrap();
    assert_eq!(roundtrip, p);
    assert_eq!(roundtrip.to_json(), p.to_json());
    // Invalid patch leaves the original untouched and rejects atomically.
    let before = p.clone();
    for bad in [
        serde_json::json!({"length_m": 1.2}),
        serde_json::json!({"unknown_key": 1.0}),
        serde_json::json!({"density": "dense"}),
        serde_json::json!({"style": "mohawk"}),
        serde_json::json!({"parting": "diagonal"}),
        serde_json::json!({"fringe_length_m": -1.0}),
        serde_json::json!({"length_m": 0.4, "density": 99.0}),
        serde_json::json!({"length_m": 0.4, "mystery": 1.0}),
        serde_json::json!([1, 2, 3]),
    ] {
        assert!(p.patched(&bad).is_err(), "accepted invalid patch {bad}");
    }
    assert_eq!(p, before);
    let nonfinite = serde_json::json!({"length_m": f64::NAN});
    assert!(p.patched(&nonfinite).is_err());
    assert!(
        p.patched(&serde_json::json!({"length_m": f64::INFINITY}))
            .is_err()
    );
    assert!(HairParameters::from_json("{not json").is_err());
    assert!(HairParameters::from_json(r#"{"length_m": 0.4}"#).is_ok());
}

#[test]
fn defaults_are_bit_identical_through_json() {
    let json = HairParameters::default().to_json();
    let decoded = HairParameters::from_json(&json.to_string()).unwrap();
    assert_eq!(decoded, HairParameters::default());
    assert!(decoded.geometry_is_default());
    assert_eq!(
        decoded.linear_fibre_color(),
        CANONICAL_BROWN_LINEAR,
        "default pigment formula must reproduce the canonical brown exactly"
    );
}

#[test]
fn pigment_monotonicity_and_gray_desaturation() {
    let base = pigment_rgb(0.80, 0.20, 0.0);
    assert_eq!(base, CANONICAL_BROWN_LINEAR);
    let black = pigment_rgb(0.98, 0.05, 0.0);
    let blonde = pigment_rgb(0.12, 0.18, 0.0);
    let red = pigment_rgb(0.25, 0.85, 0.0);
    let luma = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    assert!(luma(black) < luma(base));
    assert!(luma(base) < luma(blonde));
    assert!(
        red[0] / red[2] > base[0] / base[2],
        "pheomelanin must warm the hue"
    );
    assert!(blonde[0] / blonde[2] < red[0] / red[2]);
    let gray = pigment_rgb(0.80, 0.20, 0.85);
    assert!((gray[0] - gray[1]).abs() < 0.03);
    for c in [base, black, blonde, red, gray] {
        assert!(c.iter().all(|v| v.is_finite() && *v >= 0.0));
    }
}

#[test]
fn tie_resolution_and_guide_bounds() {
    let ties: Vec<_> = Hairstyle::ALL
        .iter()
        .map(|s| (s.as_str(), s.auto_tie()))
        .collect();
    assert_eq!(Hairstyle::HighPonytail.auto_tie(), TieStyle::Ponytail);
    assert_eq!(Hairstyle::BraidedCrown.auto_tie(), TieStyle::BraidedCrown);
    assert!(
        ties.iter()
            .any(|(name, tie)| *name == "bun" && *tie == TieStyle::Bun)
    );
    let p = HairParameters::default()
        .patched(&serde_json::json!({"tie_style": "none"}))
        .unwrap();
    assert_eq!(p.resolved_tie(), TieStyle::None);
    let tied = HairParameters::default()
        .patched(&serde_json::json!({"style": "braid"}))
        .unwrap();
    assert_eq!(tied.resolved_tie(), TieStyle::Braid);
    assert!(tied.uses_hold());
    for density in [0.35f64, 0.5, 1.0, 1.7] {
        let count = HairParameters::default()
            .patched(&serde_json::json!({"density": density}))
            .unwrap()
            .bounded_guide_count();
        assert!(
            (MIN_GUIDE_COUNT..=MAX_GUIDE_COUNT).contains(&count),
            "{count}"
        );
    }
    assert_eq!(
        HairParameters::default()
            .patched(&serde_json::json!({"density": 1.7}))
            .unwrap()
            .bounded_guide_count(),
        MAX_GUIDE_COUNT
    );
}

#[test]
fn tie_controls_are_inert_on_untied_styles_and_helpers_are_ordered() {
    // No-op tie controls on the default (untied) style must not abandon the
    // canonical fast path.
    for patch in [
        serde_json::json!({"tie_style": "none"}),
        serde_json::json!({"tie_hold": 0.5}),
        serde_json::json!({"tie_height": 0.8}),
        serde_json::json!({"tie_tightness": 0.2}),
        serde_json::json!({"tie_style": "none", "tie_hold": 0.1, "tie_height": 0.2}),
    ] {
        let parameters = HairParameters::default().patched(&patch).unwrap();
        assert!(
            parameters.geometry_is_default(),
            "no-op tie patch abandoned canonical path: {patch}"
        );
        assert_eq!(parameters.resolved_tie(), TieStyle::None);
        assert!(!parameters.uses_hold());
    }
    // A tie on an untied style or any change on a tied style is geometry.
    assert!(
        !HairParameters::default()
            .patched(&serde_json::json!({"tie_style": "ponytail"}))
            .unwrap()
            .geometry_is_default()
    );
    assert!(
        !HairParameters::default()
            .patched(&serde_json::json!({"style": "high-ponytail"}))
            .unwrap()
            .geometry_is_default()
    );
    let untied_ponytail = HairParameters::default()
        .patched(&serde_json::json!({"style": "high-ponytail", "tie_style": "none"}))
        .unwrap();
    assert!(!untied_ponytail.geometry_is_default());
    assert_eq!(untied_ponytail.resolved_tie(), TieStyle::None);
    assert!(!untied_ponytail.uses_hold());
    // effective_length clamps both ends.
    let short_pixie = HairParameters::default()
        .patched(&serde_json::json!({"style": "pixie", "length_m": 0.20}))
        .unwrap();
    assert!((short_pixie.effective_length() - 0.15).abs() < 1e-6);
    let tiny = HairParameters::default()
        .patched(&serde_json::json!({"style": "bob", "length_m": 0.06}))
        .unwrap();
    assert!((tiny.effective_length() - 0.12).abs() < 1e-6);
    // control_keys follows schema order and matches schema entries.
    let keys = control_keys();
    let schema_keys: Vec<_> = HairParameters::schema()
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["key"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        keys,
        schema_keys.iter().map(String::as_str).collect::<Vec<_>>()
    );
}

#[test]
fn fibre_encoding_default_and_variant() {
    let defaults = HairParameters::default();
    let shade = 0.8 + ((3 + 5) % 7) as f32 * 0.04;
    // Defaults preserve the historical RGB stream at every arc position.
    for t in [0.0f32, 0.5, 1.0] {
        assert_eq!(
            hair_fibre_color(&defaults, 3, 5, t),
            [0.055 * shade, 0.022 * shade, 0.009 * shade],
            "default RGB changed at t={t}"
        );
    }
    let blonde = HairParameters::default()
        .patched(&serde_json::json!({"eumelanin": 0.15, "pheomelanin": 0.2}))
        .unwrap();
    // Non-default pigment keeps the old formula: pigment × shade × 0.90..1.10.
    let reference = pigment_rgb(0.15, 0.2, 0.0);
    for (guide, fibre) in [(0usize, 0usize), (7, 13), (41, 59)] {
        // This test fixture pins the old formula with the same hash stream.
        let expected = [
            reference[0]
                * (0.8 + ((guide + fibre) % 7) as f32 * 0.04)
                * (0.90 + 0.20 * fibre_hash(guide, fibre)),
            reference[1]
                * (0.8 + ((guide + fibre) % 7) as f32 * 0.04)
                * (0.90 + 0.20 * fibre_hash(guide, fibre)),
            reference[2]
                * (0.8 + ((guide + fibre) % 7) as f32 * 0.04)
                * (0.90 + 0.20 * fibre_hash(guide, fibre)),
        ];
        let actual = hair_fibre_color(&blonde, guide, fibre, 0.0);
        for channel in 0..3 {
            assert!(
                (actual[channel] - expected[channel]).abs() < 1e-7,
                "non-default pigment RGB drifted at ({guide},{fibre})"
            );
        }
    }
    let a = hair_fibre_color(&blonde, 0, 0, 0.0);
    let b = hair_fibre_color(&blonde, 0, 1, 0.0);
    assert_ne!(a, b, "non-default pigment must vary per fibre");
    assert!(a[0] > hair_fibre_color(&defaults, 0, 0, 0.0)[0]);
    assert!(blonde.surface_material().strand_radius_m > 0.0);
    assert_eq!(render_fibre_radius(&defaults), 0.00030);
    // AO defaults: alpha in [0.15, 1.0], not flat 1.0; ao_strength = 0 disables.
    let root = [0.0, 0.80, 0.08];
    let root_alpha = hair_fibre_exposure(&defaults, 3, 5, 0.0, 0.004, root);
    let tip_alpha = hair_fibre_exposure(&defaults, 3, 5, 1.0, 0.004, root);
    assert!(
        root_alpha < tip_alpha && tip_alpha <= 1.0 && root_alpha >= 0.15,
        "root AO {root_alpha} should be darker than tip AO {tip_alpha}"
    );
    let encoding = hair_fibre_encoding(&defaults, 3, 5, 0.0, 0.004, root);
    assert_eq!(encoding[..3], hair_fibre_color(&defaults, 3, 5, 0.0));
    assert!((encoding[3] - root_alpha).abs() < 1e-7);
    let no_ao = HairParameters::default()
        .patched(&serde_json::json!({"ao_strength": 0.0}))
        .unwrap();
    for guide in 0..8 {
        for fibre in 0..60 {
            for t in [0.0f32, 0.3, 0.7, 1.0] {
                assert_eq!(
                    hair_fibre_exposure(&no_ao, guide, fibre, t, 0.0, [0.0, 0.7, -0.06]),
                    1.0
                );
            }
        }
    }
    // AO never changes RGB.
    for (guide, fibre) in [(0, 0), (5, 17), (31, 44)] {
        assert_eq!(
            hair_fibre_color(&defaults, guide, fibre, 0.4),
            hair_fibre_color(&no_ao, guide, fibre, 0.4)
        );
    }
}

#[test]
fn ao_is_deterministic_bounded_and_monotone() {
    let parameters = HairParameters::default();
    // Bounds and determinism across a grid of guides/fibres/t/offset/root.
    for guide in 0..12 {
        for fibre in 0..60 {
            for t in [0.0f32, 0.1, 0.25, 0.5, 0.75, 1.0] {
                for offset in [0.0f32, 0.002, 0.0048, 0.012] {
                    for root in [
                        [0.0f32, 0.82, 0.08],
                        [0.06, 0.80, 0.02],
                        [0.0, 0.70, -0.06],
                        [-0.05, 0.68, -0.04],
                    ] {
                        let a = hair_fibre_exposure(&parameters, guide, fibre, t, offset, root);
                        let b = hair_fibre_exposure(&parameters, guide, fibre, t, offset, root);
                        assert_eq!(a, b, "AO must be deterministic");
                        assert!((0.15..=1.0).contains(&a), "AO {a} outside [0.15, 1.0]");
                    }
                }
            }
        }
    }
    let front_root = [0.0f32, 0.80, 0.08];
    let back_root = [0.0f32, 0.80, -0.06];
    let low_root = [0.0f32, 0.68, 0.00];
    let tip = 1.0f32;
    // Root darkening: t=0 darker than t=1 on the same fibre.
    let root_ao = hair_fibre_exposure(&parameters, 2, 3, 0.0, 0.004, front_root);
    let tip_ao = hair_fibre_exposure(&parameters, 2, 3, tip, 0.004, front_root);
    assert!(root_ao < tip_ao - 0.2, "root {root_ao} vs tip {tip_ao}");
    // Inner follower fibres darker than outer ones.
    let inner_ao = hair_fibre_exposure(&parameters, 2, 3, tip, 0.0005, front_root);
    let outer_ao = hair_fibre_exposure(&parameters, 2, 3, tip, 0.0045, front_root);
    assert!(inner_ao < outer_ao, "inner {inner_ao} vs outer {outer_ao}");
    // Flyaway (offset beyond the normal spread) is fully exposed at the tip.
    let flyaway_ao = hair_fibre_exposure(&parameters, 2, 3, tip, 0.012, back_root);
    assert!(flyaway_ao > 0.95, "flyaway AO {flyaway_ao} should be ~1.0");
    // Back layer and low/under layer are darker than front/top.
    let front_tip = hair_fibre_exposure(&parameters, 2, 3, tip, 0.004, front_root);
    let back_tip = hair_fibre_exposure(&parameters, 2, 3, tip, 0.004, back_root);
    assert!(back_tip < front_tip, "back {back_tip} vs front {front_tip}");
    let top_tip = hair_fibre_exposure(&parameters, 2, 3, tip, 0.004, [0.0, 0.82, 0.02]);
    let low_tip = hair_fibre_exposure(&parameters, 2, 3, tip, 0.004, low_root);
    assert!(low_tip < top_tip, "low {low_tip} vs top {top_tip}");
    // ao_strength scales the darker-than-1 magnitude monotonically.
    let half = HairParameters::default()
        .patched(&serde_json::json!({"ao_strength": 0.5}))
        .unwrap();
    let half_root = hair_fibre_exposure(&half, 2, 3, 0.0, 0.004, front_root);
    assert!(root_ao < half_root && half_root < 1.0);
    // Low root clamp: back + low + inner + root occlusion saturates at 0.85.
    let extreme = hair_fibre_exposure(&parameters, 0, 0, 0.0, 0.0, [0.0, 0.68, -0.08]);
    assert!((extreme - 0.15).abs() < 0.06, "extreme root AO {extreme}");
}

#[test]
fn colour_gradient_highlights_lowlights_and_variation() {
    let base = HairParameters::default();
    let luma = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    // Root→tip gradient: darker root, lighter blonde tips.
    let ombre = HairParameters::default()
        .patched(&serde_json::json!({
            "eumelanin": 0.78, "pheomelanin": 0.24,
            "tip_eumelanin_delta": -0.58, "tip_pheomelanin_delta": 0.22,
        }))
        .unwrap();
    let root_p = hair_fibre_pigment(&ombre, 4, 8, 0.0);
    let tip_p = hair_fibre_pigment(&ombre, 4, 8, 1.0);
    assert!((root_p[0] - 0.78).abs() < 1e-6 && (root_p[1] - 0.24).abs() < 1e-6);
    assert!((tip_p[0] - 0.20).abs() < 1e-6 && (tip_p[1] - 0.46).abs() < 1e-6);
    let root_l = luma(hair_fibre_color(&ombre, 4, 8, 0.0));
    let mid_l = luma(hair_fibre_color(&ombre, 4, 8, 0.5));
    let tip_l = luma(hair_fibre_color(&ombre, 4, 8, 1.0));
    assert!(
        root_l < mid_l && mid_l < tip_l,
        "gradient not monotone: {root_l} {mid_l} {tip_l}"
    );
    for t in [0.0f32, 0.2, 0.5, 0.8, 1.0] {
        let p = hair_fibre_pigment(&ombre, 4, 8, t);
        assert!(p.iter().all(|v| (0.0..=1.0).contains(v)));
    }
    // Gray gradient: salt-and-pepper tips.
    let silver_tips = HairParameters::default()
        .patched(&serde_json::json!({"gray": 0.0, "tip_gray_delta": 0.5}))
        .unwrap();
    assert_eq!(hair_fibre_pigment(&silver_tips, 0, 0, 0.0)[2], 0.0);
    assert!((hair_fibre_pigment(&silver_tips, 0, 0, 1.0)[2] - 0.5).abs() < 1e-6);

    // Highlights brighten on average; lowlights darken.
    let mean_luma = |parameters: &HairParameters, t: f32| -> f32 {
        let mut sum = 0.0;
        let mut count = 0;
        for guide in 0..16 {
            for fibre in 0..60 {
                sum += luma(hair_fibre_color(parameters, guide, fibre, t));
                count += 1;
            }
        }
        sum / count as f32
    };
    let base_mean = mean_luma(&base, 0.6);
    let highlight = HairParameters::default()
        .patched(&serde_json::json!({"highlight_strength": 1.0, "highlight_frequency": 2.5}))
        .unwrap();
    let lowlight = HairParameters::default()
        .patched(&serde_json::json!({"lowlight_strength": 1.0, "highlight_frequency": 2.5}))
        .unwrap();
    let highlight_mean = mean_luma(&highlight, 0.6);
    let lowlight_mean = mean_luma(&lowlight, 0.6);
    assert!(
        highlight_mean > base_mean * 1.08,
        "highlight did not brighten: base {base_mean} highlight {highlight_mean}"
    );
    assert!(
        lowlight_mean < base_mean * 0.92,
        "lowlight did not darken: base {base_mean} lowlight {lowlight_mean}"
    );
    // Ribboning varies along the strand when highlight_frequency > 0.
    let mut min_l = f32::INFINITY;
    let mut max_l = 0.0f32;
    for step in 0..16 {
        let t = step as f32 / 15.0;
        let l = luma(hair_fibre_color(&highlight, 3, 7, t));
        min_l = min_l.min(l);
        max_l = max_l.max(l);
    }
    assert!(
        max_l > min_l * 1.1,
        "no ribbon variation along strand: {min_l}..{max_l}"
    );

    // Per-clump/per-fibre variation: with color_variation > 0, same-clump fibres
    // differ from other clumps and overall spread increases.
    let variation = HairParameters::default()
        .patched(&serde_json::json!({"color_variation": 1.0, "clump_size": 0.2}))
        .unwrap();
    let spread = |parameters: &HairParameters| -> f32 {
        let mut sum = 0.0;
        let mut sq = 0.0;
        let mut n = 0.0;
        for guide in 0..24 {
            for fibre in 0..60 {
                let l = luma(hair_fibre_color(parameters, guide, fibre, 0.5));
                sum += l;
                sq += l * l;
                n += 1.0;
            }
        }
        (sq / n - (sum / n).powi(2)).sqrt()
    };
    assert!(
        spread(&variation) > spread(&base) * 3.0,
        "colour variation did not widen spread: base {} variation {}",
        spread(&base),
        spread(&variation)
    );
    // Default colour controls are identity even with a gradient in the controls.
    let no_effects = HairParameters::default();
    assert_eq!(
        hair_fibre_pigment(&no_effects, 9, 17, 0.0),
        hair_fibre_pigment(&no_effects, 9, 17, 1.0)
    );
    assert_eq!(
        hair_fibre_pigment(&no_effects, 9, 17, 0.0),
        [0.80, 0.20, 0.0]
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn round30_styles_controls_and_baby_helpers() {
    let defaults = HairParameters::default();
    assert!(defaults.geometry_is_default());
    let schema = HairParameters::schema();
    let entries = schema.as_array().unwrap();
    assert_eq!(entries.len(), 45, "round-32 control count");
    let groups: std::collections::BTreeSet<&str> = entries
        .iter()
        .map(|entry| entry["group"].as_str().unwrap())
        .collect();
    assert_eq!(groups.len(), 7);
    let options = |key: &str| -> Vec<String> {
        entries.iter().find(|entry| entry["key"] == key).unwrap()["options"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(options("style").len(), 33);
    assert_eq!(options("tie_style").len(), 22);
    assert_eq!(
        options("style"),
        Hairstyle::ALL.map(Hairstyle::as_str).to_vec()
    );
    assert_eq!(
        options("tie_style"),
        TieStyle::ALL.map(TieStyle::as_str).to_vec()
    );
    for (name, style, tie) in [
        (
            "french-braid",
            Hairstyle::FrenchBraid,
            TieStyle::FrenchBraid,
        ),
        ("dutch-braid", Hairstyle::DutchBraid, TieStyle::DutchBraid),
        ("braided-bun", Hairstyle::BraidedBun, TieStyle::BraidedBun),
        ("half-up-bun", Hairstyle::HalfUpBun, TieStyle::HalfUpBun),
        ("chignon", Hairstyle::Chignon, TieStyle::Chignon),
        (
            "bubble-ponytail",
            Hairstyle::BubblePonytail,
            TieStyle::BubblePonytail,
        ),
        (
            "braided-half-up",
            Hairstyle::BraidedHalfUp,
            TieStyle::BraidedHalfUp,
        ),
        (
            "loose-tendrils",
            Hairstyle::LooseTendrils,
            TieStyle::LooseTendrils,
        ),
        (
            "fishtail-crown",
            Hairstyle::FishtailCrown,
            TieStyle::FishtailCrown,
        ),
    ] {
        assert_eq!(Hairstyle::parse(name), Some(style));
        assert_eq!(style.as_str(), name);
        assert_eq!(TieStyle::parse(name), Some(tie));
        assert_eq!(style.auto_tie(), tie);
        assert!(style.is_tied() && style.uses_hold());
    }
    for (key, min, max, default) in [
        ("baby_hair_strength", 0.0, 1.0, 0.0),
        ("baby_hair_length_m", 0.008, 0.050, 0.026),
        ("wrap_band_darkness", 0.0, 1.0, 0.35),
        ("self_shadow_strength", 0.0, 1.0, 1.0),
        ("widow_peak", 0.0, 1.0, 0.5),
        ("hairline_irregularity", 0.0, 1.0, 0.0),
        ("part_width", 0.0, 1.0, 0.5),
    ] {
        assert_eq!(defaults.value(key), Some(default));
        let control = entries.iter().find(|entry| entry["key"] == key).unwrap();
        assert_eq!(control["min"].as_f64().unwrap() as f32, min);
        assert_eq!(control["max"].as_f64().unwrap() as f32, max);
        assert_eq!(control["default"].as_f64().unwrap() as f32, default);
        let schema_min = control["min"].as_f64().unwrap();
        let schema_max = control["max"].as_f64().unwrap();
        let patch = |value: f64| {
            let mut object = serde_json::Map::new();
            object.insert(key.to_owned(), serde_json::json!(value));
            serde_json::Value::Object(object)
        };
        assert!(defaults.patched(&patch(schema_min)).is_ok());
        assert!(defaults.patched(&patch(schema_max)).is_ok());
        assert!(defaults.patched(&patch(schema_max + 0.5)).is_err());
    }
    // Geometry fast-path inertness: baby length and wrap darkening are inert
    // until baby strength is non-zero / a wrap actually exists.
    assert!(
        defaults
            .patched(&serde_json::json!({"baby_hair_length_m": 0.04}))
            .unwrap()
            .geometry_is_default()
    );
    assert!(
        defaults
            .patched(&serde_json::json!({"wrap_band_darkness": 0.9}))
            .unwrap()
            .geometry_is_default()
    );
    assert!(
        !defaults
            .patched(&serde_json::json!({"baby_hair_strength": 0.2}))
            .unwrap()
            .geometry_is_default()
    );
    // Round-32 hairline shaping: defaults are exact canonical geometry; a
    // non-default widow peak / irregularity / part width leaves the fast path.
    assert!(
        defaults
            .patched(&serde_json::json!({"widow_peak": 0.5, "part_width": 0.5}))
            .unwrap()
            .geometry_is_default()
    );
    assert!(
        !defaults
            .patched(&serde_json::json!({"widow_peak": 0.8}))
            .unwrap()
            .geometry_is_default()
    );
    assert!(
        !defaults
            .patched(&serde_json::json!({"part_width": 0.8}))
            .unwrap()
            .geometry_is_default()
    );
    assert!(
        !defaults
            .patched(&serde_json::json!({"hairline_irregularity": 0.4}))
            .unwrap()
            .geometry_is_default()
    );
    // GPU base colour helper: canonical base (no shade) and ombre gradient.
    let base = hair_fibre_base_color(&defaults, 0, 0.0);
    let canonical = pigment_rgb(defaults.eumelanin, defaults.pheomelanin, defaults.gray);
    for channel in 0..3 {
        assert!((base[channel] - canonical[channel]).abs() < 1e-7);
    }
    let shaded = hair_fibre_color(&defaults, 0, 0, 0.0);
    for channel in 0..3 {
        assert!((shaded[channel] - canonical[channel] * 0.8).abs() < 1e-6);
        assert!(shaded[channel] < base[channel]);
    }
    let ombre_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/characters/hair-presets/brown-to-blonde-ombre.json");
    let ombre = HairParameters::from_file(ombre_path).unwrap();
    let root = hair_fibre_base_color(&ombre, 0, 0.0);
    let tip = hair_fibre_base_color(&ombre, 0, 1.0);
    let luma = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    assert!(
        luma(tip) > luma(root) * 1.5,
        "ombre base colour gradient missing: root {} tip {}",
        luma(root),
        luma(tip)
    );
}

/// Legacy (round-30) AO formula, used to prove `self_shadow_strength = 0` is
/// bit-exact.
fn legacy_ao(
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

#[test]
fn self_shadow_ao_ordering_strength_and_legacy_exactness() {
    let defaults = HairParameters::default();
    let zero = defaults
        .patched(&serde_json::json!({"self_shadow_strength": 0.0}))
        .unwrap();
    assert!(zero.geometry_is_default());
    let samples = [
        (0usize, 0usize, 0.0f32, 0.003f32, [0.0f32, 0.82, 0.06]),
        (5, 3, 0.5, 0.004, [0.03, 0.80, 0.05]),
        (17, 11, 1.0, 0.002, [-0.04, 0.78, -0.08]),
        (40, 59, 0.25, 0.008, [0.0, 0.74, -0.09]),
        (7, 31, 0.75, 0.005, [0.06, 0.76, 0.01]),
    ];
    // self_shadow_strength = 0 reproduces the round-30 AO bit-for-bit.
    for &(guide, fibre, t, offset, root) in &samples {
        let expected = legacy_ao(&zero, guide, fibre, t, offset, root);
        let actual = hair_fibre_exposure(&zero, guide, fibre, t, offset, root);
        assert_eq!(
            actual.to_bits(),
            expected.to_bits(),
            "self_shadow_strength=0 not bit-exact for guide {guide} fibre {fibre}"
        );
    }
    // Bounds, determinism and range.
    for &(guide, fibre, t, offset, root) in &samples {
        let a = hair_fibre_exposure(&defaults, guide, fibre, t, offset, root);
        let b = hair_fibre_exposure(&defaults, guide, fibre, t, offset, root);
        assert_eq!(a.to_bits(), b.to_bits());
        assert!((0.15..=1.0).contains(&a), "exposure {a} outside bounds");
    }
    // Directional key-light ordering: front/lit > back/shadow side.
    let front = hair_fibre_exposure(&defaults, 3, 5, 0.6, 0.004, [0.0, 0.80, 0.09]);
    let back = hair_fibre_exposure(&defaults, 3, 5, 0.6, 0.004, [0.0, 0.80, -0.09]);
    assert!(
        front > back + 0.05,
        "key-light self-shadow missing: front {front} back {back}"
    );
    // Outer/flyaway fibres are lit above inner clump fibres on the same guide.
    let outer = hair_fibre_exposure(&defaults, 3, 5, 0.6, 0.009, [0.0, 0.80, -0.09]);
    let inner = hair_fibre_exposure(&defaults, 3, 5, 0.6, 0.0008, [0.0, 0.80, -0.09]);
    assert!(
        outer > inner + 0.02,
        "outer fibre not brighter than inner: outer {outer} inner {inner}"
    );
    // Guides lower under upper layers are darker than high guides.
    let high = hair_fibre_exposure(&defaults, 3, 5, 0.6, 0.004, [0.0, 0.86, 0.0]);
    let low = hair_fibre_exposure(&defaults, 3, 5, 0.6, 0.004, [0.0, 0.74, 0.0]);
    assert!(
        high > low + 0.03,
        "under-layer guide not darker: high {high} low {low}"
    );
    // Clumps on the shadow side of a bundle are darker than the lit side
    // (fibre 0 is the first = shadow-side clump; n_clumps for default clump_size
    // is 7, so fibre 6 is the lit side on the same guide/node).
    let clump_shadow = hair_fibre_exposure(&defaults, 9, 0, 0.6, 0.004, [0.0, 0.80, 0.0]);
    let clump_lit = hair_fibre_exposure(&defaults, 9, 6, 0.6, 0.004, [0.0, 0.80, 0.0]);
    assert!(
        clump_shadow < clump_lit,
        "clump self-shadow ordering missing: shadow {clump_shadow} lit {clump_lit}"
    );
    // Strength is monotone non-increasing and default differs from legacy AO on
    // back/under samples.
    let half = defaults
        .patched(&serde_json::json!({"self_shadow_strength": 0.5}))
        .unwrap();
    for &(guide, fibre, t, offset, root) in &samples {
        let e0 = hair_fibre_exposure(&zero, guide, fibre, t, offset, root);
        let e5 = hair_fibre_exposure(&half, guide, fibre, t, offset, root);
        let e1 = hair_fibre_exposure(&defaults, guide, fibre, t, offset, root);
        assert!(
            e0 + 1e-6 >= e5 && e5 + 1e-6 >= e1,
            "self-shadow not monotone: {e0} {e5} {e1}"
        );
    }
    let back_old = legacy_ao(&defaults, 3, 5, 0.6, 0.004, [0.0, 0.74, -0.09]);
    let back_new = hair_fibre_exposure(&defaults, 3, 5, 0.6, 0.004, [0.0, 0.74, -0.09]);
    assert!(
        back_new < back_old - 0.03,
        "default self-shadow does not darken back/under fibres: old {back_old} new {back_new}"
    );
    // ao_strength = 0 still disables exposure entirely.
    let no_ao = defaults
        .patched(&serde_json::json!({"ao_strength": 0.0, "self_shadow_strength": 1.0}))
        .unwrap();
    for &(guide, fibre, t, offset, root) in &samples {
        assert_eq!(
            hair_fibre_exposure(&no_ao, guide, fibre, t, offset, root),
            1.0
        );
    }
}

#[test]
fn plait_fill_preserves_core_shadow_without_inheriting_scalp_side() {
    let p = HairParameters::default()
        .patched(&serde_json::json!({"style":"braid","tie_style":"auto"}))
        .unwrap();
    let left = [-0.07, 0.79, 0.11];
    let right = [0.07, 0.74, -0.04];
    let exposure = |root, t, radius| hair_fibre_exposure(&p, 3, 1, t, radius, root);
    assert!(exposure(left, 0.15, 0.004) > exposure(right, 0.15, 0.004));
    assert!((exposure(left, 0.8, 0.004) - exposure(right, 0.8, 0.004)).abs() < 1e-6);
    assert!(exposure(left, 0.8, 0.001) < exposure(left, 0.8, 0.005));
}
