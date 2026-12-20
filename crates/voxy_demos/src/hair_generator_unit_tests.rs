//! Unit tests for the procedural hairstyle generator internals.
use super::*;
use crate::hair_parameters::{Hairstyle, Parting};

#[test]
fn style_recipes_and_length_caps_are_bounded() {
    for style in Hairstyle::ALL {
        let min = style_min_length(style);
        let max = style_max_length(style);
        assert!(min > 0.0 && max > min, "{}", style.as_str());
        assert!(max <= 0.85);
    }
    let mut params = HairParameters {
        style: Hairstyle::Bob,
        length_m: 0.60,
        ..HairParameters::default()
    };
    assert!((params.effective_length() - style_max_length(Hairstyle::Bob)).abs() < 1e-6);
    params.style = Hairstyle::Pixie;
    assert!(params.effective_length() <= 0.15);
}

#[test]
fn deterministic_hashes_and_texture_are_stable() {
    assert_eq!(hash_cell([1, 2, 3]), hash_cell([1, 2, 3]));
    assert_ne!(hash_cell([1, 2, 3]), hash_cell([3, 2, 1]));
    let params = HairParameters::default()
        .patched(&serde_json::json!({"style": "curly"}))
        .unwrap();
    let recipe = recipe(Hairstyle::Curly);
    let input = GuideInput {
        root: Vec3::new(0.01, 0.80, 0.04),
        polar: 0.4,
        azim: 1.2,
        seed: 42,
        index: 0,
        count: 1,
        length: 0.25,
        fringe: false,
        tie_height: 0.75,
        wrap: None,
        baby: false,
    };
    let curve = build_curve(&params, &recipe, &input);
    let start = curve.texture_start.unwrap();
    let first = apply_texture(&curve.points, &params, &recipe, input.seed, start);
    let second = apply_texture(&curve.points, &params, &recipe, input.seed, start);
    assert_eq!(first, second);
    let a = resample(&first, input.length).unwrap();
    let b = resample(&second, input.length).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.len(), GUIDE_NODES);
    assert!((Vec3::from_array(a[0].map(|x| x as f32)) - input.root).length() < 1e-6);
}

#[test]
fn parting_and_hairline_mask_scalp_correctly() {
    let asset = voxy_render::ObjAsset::parse(
        include_str!("../../../assets/characters/blender-female/body.obj"),
        voxy_render::ObjLimits::default(),
    )
    .unwrap();
    let base = sample_follicles(
        asset.mesh.vertices(),
        asset.mesh.indices(),
        &HairParameters::default(),
    )
    .unwrap();
    let parted = HairParameters::default()
        .patched(&serde_json::json!({"parting": "left", "parting_depth": 1.0}))
        .unwrap();
    let left = sample_follicles(asset.mesh.vertices(), asset.mesh.indices(), &parted).unwrap();
    assert!(left.len() < base.len(), "parting must remove follicles");
    assert!(left.iter().all(|f| {
        let p = asset.mesh.vertices()[f.vertex].position;
        !(p[2] > 0.01 && (p[0] - 0.022).abs() < 0.012)
    }));
    let receded = HairParameters::default()
        .patched(&serde_json::json!({"hairline_height": 1.0, "temple_recession": 1.0}))
        .unwrap();
    let high = sample_follicles(asset.mesh.vertices(), asset.mesh.indices(), &receded).unwrap();
    assert!(
        high.len() < base.len(),
        "receded hairline must remove follicles"
    );
    assert_eq!(Parting::Left.line_x(), Some(0.022));
    let dense = HairParameters::default()
        .patched(&serde_json::json!({"density": 1.7}))
        .unwrap();
    let dense_follicles =
        sample_follicles(asset.mesh.vertices(), asset.mesh.indices(), &dense).unwrap();
    assert!(dense_follicles.len() <= crate::hair_parameters::MAX_GUIDE_COUNT);
    assert!(dense_follicles.len() > base.len());
}

#[test]
fn guide_material_matches_canonical_defaults_and_hold_boost() {
    let default = guide_material(&HairParameters::default());
    let reference = HairMaterial::default();
    assert_eq!(default.radius, reference.radius);
    assert_eq!(default.density, reference.density);
    assert_eq!(default.young_modulus, reference.young_modulus);
    assert_eq!(default.damping, reference.damping);
    let tied = HairParameters::default()
        .patched(&serde_json::json!({"style": "high-ponytail"}))
        .unwrap();
    let held = guide_material(&tied);
    assert!(held.young_modulus > reference.young_modulus * 10.0);
    assert!(held.damping > reference.damping);
    let thick = HairParameters::default()
        .patched(&serde_json::json!({"strand_thickness_mm": 0.14}))
        .unwrap();
    assert!((guide_material(&thick).radius - 70e-6).abs() < 1e-12);
}

#[test]
fn frontal_wisps_follow_the_hairline_above_the_brows() {
    let asset = voxy_render::ObjAsset::parse(
        include_str!("../../../assets/characters/blender-female/body.obj"),
        voxy_render::ObjLimits::default(),
    )
    .unwrap();
    let parameters = HairParameters::from_file(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/characters/hair-presets/braid.json"),
    )
    .unwrap();
    let vertices = asset.mesh.vertices();
    let babies =
        sample_baby_follicles(vertices, asset.mesh.indices(), &parameters, usize::MAX).unwrap();
    let mut front_count = 0;
    for follicle in babies {
        let [x, y, z] = vertices[follicle.vertex].position;
        if z >= SCALP_FRONT_Z {
            front_count += 1;
            assert!((y - shaped_front_y(&parameters, x)).abs() <= 0.006);
        }
    }
    assert!(front_count > 0);
}

#[test]
fn neighbouring_soft_waves_share_a_bend_without_matching_exactly() {
    let parameters = HairParameters::default()
        .patched(&serde_json::json!({"style":"soft-waves","wave_frequency":2.0}))
        .unwrap();
    let style = recipe(parameters.style);
    let base: Vec<_> = (0..=40)
        .map(|i| HEAD_CENTER - Vec3::Y * (i as f32 * 0.01))
        .collect();
    let left = apply_texture(&base, &parameters, &style, 17, 0.0);
    let right = apply_texture(&base, &parameters, &style, 811, 0.0);
    let mut dot = 0.0;
    let mut energy = 0.0;
    for (a, b) in left.iter().zip(&right) {
        dot += a.x * b.x;
        energy += a.x * a.x + b.x * b.x;
    }
    assert!(2.0 * dot > 0.4 * energy);
    assert_ne!(left, right);
}
