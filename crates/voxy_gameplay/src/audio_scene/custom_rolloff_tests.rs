//! Unit-level parity tests for `AudioRolloffMode::Custom`,
//! `AudioSource.rolloff_custom_curve` and the metadata-only `spatialize` flags.

use super::*;
use glam::Vec3;
use voxy_scene::{SceneGraph, Transform};

const NEAR: f32 = 8.0;
const FAR: f32 = 20.0;

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "expected {expected}, got {actual}"
    );
}

fn custom_at(distance: f64, curve: &[f32]) -> f64 {
    AudioRolloffMode::Custom
        .attenuation_with_rolloff_factor_and_curve(distance, NEAR, FAR, 1.0, curve)
}

fn valid_source() -> AudioSource {
    AudioSource {
        asset: "tone".into(),
        near: NEAR,
        far: FAR,
        ..Default::default()
    }
}

#[test]
fn custom_rolloff_curve_interpolates_uniform_anchors_and_holds_endpoints() {
    // Two anchors: linear interpolation over t, held inside near and beyond far.
    let two = [1.0_f32, 0.25];
    assert_eq!(custom_at(0.0, &two), 1.0);
    assert_eq!(custom_at(f64::from(NEAR), &two), 1.0);
    assert_close(custom_at(14.0, &two), 0.625);
    assert_eq!(custom_at(f64::from(FAR), &two), 0.25);
    assert_eq!(custom_at(80.0, &two), 0.25);

    // Four uniform anchors: t = 0.5 is halfway between anchors 1 and 2.
    let uniform = [1.0_f32, 0.8, 0.4, 0.0];
    assert_close(custom_at(14.0, &uniform), 0.6);
    assert_close(custom_at(11.0, &uniform), 0.85);
    assert_close(custom_at(17.0, &uniform), 0.3);
    assert_eq!(custom_at(f64::from(NEAR), &uniform), 1.0);
    assert_eq!(custom_at(f64::from(FAR), &uniform), 0.0);

    // One anchor is a constant curve, including outside the authored range.
    for distance in [0.0, 4.0, 14.0, 20.0, 40.0] {
        assert_eq!(custom_at(distance, &[0.4]), f64::from(0.4_f32));
    }

    // The first/last anchors hold at near and beyond far; they need not be 1/0
    // and the curve need not be monotonic.
    let endpoints = [0.3_f32, 0.7];
    assert_eq!(custom_at(0.0, &endpoints), f64::from(0.3_f32));
    assert_eq!(custom_at(f64::from(NEAR), &endpoints), f64::from(0.3_f32));
    assert_eq!(custom_at(f64::from(FAR), &endpoints), f64::from(0.7_f32));
    assert_eq!(custom_at(80.0, &endpoints), f64::from(0.7_f32));
    let hump = [0.2_f32, 0.9, 0.1];
    assert_eq!(custom_at(f64::from(NEAR), &hump), f64::from(0.2_f32));
    assert_eq!(custom_at(14.0, &hump), f64::from(0.9_f32));
    assert_eq!(custom_at(f64::from(FAR), &hump), f64::from(0.1_f32));
    assert_close(custom_at(11.0, &hump), 0.55);

    // Malformed curves and geometry defensively return silence.
    for invalid in [
        &[][..],
        &[0.5; 33][..],
        &[1.1][..],
        &[-0.1][..],
        &[f32::NAN][..],
        &[f32::INFINITY][..],
    ] {
        assert_eq!(custom_at(14.0, invalid), 0.0);
    }
    assert_eq!(
        AudioRolloffMode::Custom
            .attenuation_with_rolloff_factor_and_curve(14.0, 8.0, 8.0, 1.0, &two,),
        0.0
    );
    assert_eq!(
        AudioRolloffMode::Custom
            .attenuation_with_rolloff_factor_and_curve(14.0, NEAR, FAR, 0.0, &two,),
        0.0
    );
    assert_eq!(custom_at(-1.0, &two), 0.0);
    assert_eq!(custom_at(f64::NAN, &two), 0.0);
    // The curve-less mode helpers cannot sample Custom and defensively return 0.
    assert_eq!(AudioRolloffMode::Custom.attenuation(14.0, NEAR, FAR), 0.0);
    assert_eq!(
        AudioRolloffMode::Custom.attenuation_with_rolloff_factor(14.0, NEAR, FAR, 1.0),
        0.0
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "covers custom curve defaults, validation, serde alongside extraction and metadata flags"
)]
fn custom_rolloff_curve_validation_defaults_serde_and_extraction() {
    let legacy = valid_source();
    assert_eq!(legacy.rolloff_mode, AudioRolloffMode::Legacy);
    assert!(legacy.rolloff_custom_curve.is_empty());
    assert!(!legacy.spatialize);
    assert!(!legacy.spatialize_post_effects);
    assert!(legacy.valid());
    let legacy_json = serde_json::to_value(&legacy).unwrap();
    for field in [
        "rolloff_custom_curve",
        "spatialize",
        "spatialize_post_effects",
    ] {
        assert!(legacy_json.get(field).is_none(), "{field}: {legacy_json}");
    }
    let parsed: AudioSource = serde_json::from_str(
        r#"{"asset":"tone","bus":0,"gain":1.0,"looping":false,"spatial":true,"near":8.0,"far":20.0}"#,
    )
    .unwrap();
    assert_eq!(parsed, legacy);

    assert_eq!(
        serde_json::to_string(&AudioRolloffMode::Custom).unwrap(),
        r#""custom""#
    );
    assert_eq!(
        serde_json::from_str::<AudioRolloffMode>(r#""custom""#).unwrap(),
        AudioRolloffMode::Custom
    );
    assert_eq!(AudioRolloffMode::default(), AudioRolloffMode::Legacy);
    assert!(rolloff_custom_curve_valid(&[]));
    assert!(rolloff_custom_curve_valid(&[0.5]));
    assert!(rolloff_custom_curve_valid(&[0.5; 32]));
    assert!(!rolloff_custom_curve_valid(&[0.5; 33]));
    assert!(!rolloff_custom_curve_valid(&[-0.1]));
    assert!(!rolloff_custom_curve_valid(&[1.1]));
    assert!(!rolloff_custom_curve_valid(&[f32::NAN]));
    assert!(!rolloff_custom_curve_valid(&[f32::INFINITY]));

    let mut custom = legacy.clone();
    custom.rolloff_mode = AudioRolloffMode::Custom;
    custom.rolloff_custom_curve = vec![1.0, 0.5, 0.0];
    custom.spatialize = true;
    custom.spatialize_post_effects = true;
    assert!(custom.valid());
    let custom_json = serde_json::to_value(&custom).unwrap();
    assert_eq!(custom_json["rolloff_mode"], "custom");
    assert_eq!(
        custom_json["rolloff_custom_curve"],
        serde_json::json!([1.0, 0.5, 0.0])
    );
    assert_eq!(custom_json["spatialize"], true);
    assert_eq!(custom_json["spatialize_post_effects"], true);
    assert_eq!(
        serde_json::from_value::<AudioSource>(custom_json).unwrap(),
        custom
    );

    // A Custom source requires 1..=32 finite anchors in 0..=1; one anchor is a
    // valid constant curve. Non-custom modes ignore the curve for attenuation
    // but the anchor shape is still validated whenever present.
    for valid in [
        vec![0.5],
        vec![0.5; 32],
        vec![0.0, 1.0],
        vec![1.0, 0.75, 0.5, 0.25, 0.0],
    ] {
        custom.rolloff_custom_curve = valid;
        assert!(custom.valid());
    }
    for invalid in [
        vec![],
        vec![0.5; 33],
        vec![1.1],
        vec![-0.1],
        vec![f32::NAN],
        vec![f32::INFINITY],
    ] {
        custom.rolloff_custom_curve = invalid;
        assert!(!custom.valid());
    }
    custom.rolloff_mode = AudioRolloffMode::Linear;
    custom.rolloff_custom_curve = vec![1.1];
    assert!(!custom.valid());
    custom.rolloff_custom_curve = vec![];
    assert!(custom.valid());
    custom.rolloff_mode = AudioRolloffMode::Custom;
    assert!(!custom.valid());

    // Extraction carries the custom curve and both metadata flags verbatim in
    // the snapshot descriptor and rejects an empty Custom curve through the
    // schema-labelled descriptor error.
    custom.rolloff_custom_curve = vec![1.0, 0.5, 0.0];
    assert!(custom.valid());
    let mut scene = SceneGraph::new(2);
    let listener = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(listener, AudioListener::default())
        .unwrap();
    let owner = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::new(14.0, 0.0, 0.0),
                ..Transform::default()
            },
        )
        .unwrap();
    scene.insert_component(owner, custom.clone()).unwrap();
    let snapshot = extract_scene_audio(&scene, 8).unwrap();
    assert_eq!(snapshot.sources[0].descriptor, custom);
    assert_eq!(
        snapshot.sources[0].descriptor.rolloff_mode,
        AudioRolloffMode::Custom
    );
    assert!(snapshot.sources[0].descriptor.spatialize);
    assert!(snapshot.sources[0].descriptor.spatialize_post_effects);

    let mut invalid = custom;
    invalid.rolloff_custom_curve.clear();
    scene.insert_component(owner, invalid).unwrap();
    let error = extract_scene_audio(&scene, 8).unwrap_err().to_string();
    assert!(error.contains("game.audio-source.v1"), "{error}");
    let error = crate::validate_game_descriptors(&scene, 8)
        .unwrap_err()
        .to_string();
    assert!(error.contains("game.audio-source.v1"), "{error}");
}

#[test]
fn custom_rolloff_curve_samples_compose_with_rolloff_factor_and_volume_bounds() {
    let mut source = valid_source();
    source.rolloff_mode = AudioRolloffMode::Custom;
    source.rolloff_custom_curve = vec![1.0, 0.5, 0.0];
    assert_eq!(source.distance_attenuation(f64::from(NEAR)), 1.0);
    assert_eq!(source.distance_attenuation(14.0), 0.5);
    assert_eq!(source.distance_attenuation(f64::from(FAR)), 0.0);
    assert_eq!(source.distance_attenuation(26.0), 0.0);

    source.rolloff_custom_curve = vec![0.3, 0.7];
    assert_eq!(source.distance_attenuation(2.0), f64::from(0.3_f32));
    assert_eq!(source.distance_attenuation(26.0), f64::from(0.7_f32));

    source.rolloff_custom_curve = vec![1.0, 0.5, 0.0];
    for factor in [0.1_f32, 0.5, 1.0, 2.0, 10.0] {
        source.rolloff_factor = factor;
        let expected = 0.5_f64.powf(f64::from(factor));
        let actual = source.distance_attenuation(14.0);
        assert!(
            (actual - expected).abs() < 1e-12,
            "custom factor {factor}: {actual} vs {expected}"
        );
    }
    source.rolloff_factor = 1.0;
    assert_eq!(source.distance_attenuation(14.0), 0.5);

    // The distance-stage clamp runs after the curve sample and its power law.
    source.rolloff_factor = 2.0;
    assert_eq!(source.distance_attenuation(14.0), 0.25);
    source.min_volume = 0.3;
    assert!(
        (source.distance_attenuation(14.0) - f64::from(0.3_f32)).abs() < 1e-12,
        "min_volume floor"
    );
    source.min_volume = 0.0;
    source.max_volume = 0.2;
    assert_eq!(source.distance_attenuation(14.0), f64::from(0.2_f32));
    assert_eq!(
        source.distance_attenuation(f64::from(NEAR)),
        f64::from(0.2_f32)
    );
    source.min_volume = 0.4;
    source.max_volume = 0.4;
    assert_eq!(source.distance_attenuation(14.0), f64::from(0.4_f32));
    source.min_volume = 0.0;
    source.max_volume = 1.0;
    source.rolloff_factor = 1.0;
    assert_eq!(source.distance_attenuation(14.0), 0.5);
}

#[test]
fn legacy_rolloff_modes_ignore_custom_curve_and_stay_bit_exact() {
    let curve = [0.0_f32, 1.0, 0.25, 0.5];
    for mode in [
        AudioRolloffMode::Legacy,
        AudioRolloffMode::Linear,
        AudioRolloffMode::Logarithmic,
    ] {
        for factor in [0.1_f32, 0.5, 1.0, 2.0, 10.0] {
            for distance in [0.0, 4.0, 8.0, 11.0, 14.0, 16.0, 20.0, 25.0, 80.0] {
                let plain = mode.attenuation_with_rolloff_factor(distance, NEAR, FAR, factor);
                let with_curve = mode
                    .attenuation_with_rolloff_factor_and_curve(distance, NEAR, FAR, factor, &curve);
                assert_eq!(
                    plain.to_bits(),
                    with_curve.to_bits(),
                    "{mode:?} factor {factor} distance {distance}"
                );
            }
        }
    }

    let mut source = valid_source();
    source.rolloff_mode = AudioRolloffMode::Linear;
    let base = source.distance_attenuation(16.0);
    assert!((base - 1.0 / 3.0).abs() < 1e-12);
    source.rolloff_custom_curve = curve.to_vec();
    assert_eq!(source.distance_attenuation(16.0).to_bits(), base.to_bits());
    assert_eq!(source.distance_attenuation(f64::from(NEAR)), 1.0);
    assert_eq!(source.distance_attenuation(f64::from(FAR)), 0.0);
    source.rolloff_mode = AudioRolloffMode::Legacy;
    assert_eq!(source.distance_attenuation(16.0).to_bits(), base.to_bits());
    source.rolloff_mode = AudioRolloffMode::Logarithmic;
    assert_eq!(source.distance_attenuation(16.0), 0.5);
    assert_close(source.distance_attenuation(25.0), 0.32);
    assert_close(source.distance_attenuation(80.0), 0.1);
}
