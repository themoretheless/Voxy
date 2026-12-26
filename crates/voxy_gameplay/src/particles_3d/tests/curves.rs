//! Tests for over-lifetime curves and gradients: serde/defaults/validation,
//! interpolation/clamping, host-visible colour+size+rotation effects, alpha
//! fade behaviour, legacy compatibility, curve removal, determinism and
//! composition with the BySpeed modules and trails.

use super::*;
use voxy_scene::Transform;

fn assert_close(actual: f32, expected: f32, context: &str) {
    assert!(
        (actual - expected).abs() <= 1.0e-4,
        "{context}: expected {expected}, got {actual}"
    );
}

fn assert_color(actual: [f32; 4], expected: [f32; 4], context: &str) {
    for channel in 0..4 {
        assert_close(
            actual[channel],
            expected[channel],
            &format!("{context}[{channel}]"),
        );
    }
}

fn curve(points: &[(f32, f32)]) -> ParticleCurve3D {
    ParticleCurve3D::from_keys(
        points
            .iter()
            .map(|&(time, value)| ParticleCurveKey3D { time, value })
            .collect(),
    )
}

fn gradient(points: &[(f32, [f32; 4])]) -> ParticleGradient3D {
    ParticleGradient3D::from_keys(
        points
            .iter()
            .map(|&(time, color)| ParticleGradientKey3D { time, color })
            .collect(),
    )
}

/// Exact replica of the host sprite read-out in `voxy_native_player` and the
/// editor: linear `color -> end_color` at `progress`, alpha multiplied by
/// `(1 - progress)`, size `size -> end_size` with the `0.5` floor.
fn host_sprite(particle: &Particle3D) -> ([f32; 4], f32) {
    let progress = (particle.age / particle.lifetime).clamp(0.0, 1.0);
    let size = (particle.size + (particle.end_size - particle.size) * progress).max(0.5);
    let mut color = particle.color;
    for channel in 0..3 {
        color[channel] += (particle.end_color[channel] - particle.color[channel]) * progress;
    }
    color[3] = (particle.color[3] + (particle.end_color[3] - particle.color[3]) * progress)
        * (1.0 - progress);
    (color, size)
}

/// One-particle emitter with a linear `color -> color_end` and
/// `size -> size_end` legacy ramp that curves can replace.
fn burst_emitter() -> ParticleEmitter3D {
    let mut emitter = module_emitter(0.0, Vec::new());
    emitter.initial_burst = 1;
    emitter.lifetime = 2.0;
    emitter.rate = 0.0;
    emitter.speed = 0.0;
    emitter.gravity = 0.0;
    emitter.color = [0.8, 0.6, 0.4, 1.0];
    emitter.color_end = Some([0.1, 0.1, 0.1, 0.1]);
    emitter.size = 4.0;
    emitter.size_end = Some(1.0);
    emitter
}

fn scene_with(emitter: ParticleEmitter3D) -> SceneGraph {
    let mut scene = SceneGraph::new(2);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(owner, emitter).unwrap();
    scene
}

#[test]
fn curve_and_gradient_defaults_are_identity_and_serde_compact() {
    let curve = ParticleCurve3D::default();
    assert_eq!(curve.constant, 1.0);
    assert!(curve.keys.is_empty());
    assert!(curve.valid());
    for time in [-1.0, 0.0, 0.25, 0.5, 1.0, 2.0, f32::NAN, f32::INFINITY] {
        assert_eq!(curve.sample(time), 1.0, "time={time}");
    }
    assert_eq!(serde_json::to_string(&curve).unwrap(), "{}");
    assert_eq!(
        serde_json::from_str::<ParticleCurve3D>("{}").unwrap(),
        curve
    );
    assert_eq!(ParticleCurve3D::constant(0.25).sample(0.5), 0.25);
    assert_eq!(ParticleCurve3D::constant(0.25).constant, 0.25);
    assert!(ParticleCurve3D::constant(0.25).valid());
    assert_eq!(
        serde_json::to_value(ParticleCurve3D::constant(0.5)).unwrap(),
        serde_json::json!({"constant": 0.5})
    );

    let gradient = ParticleGradient3D::default();
    assert_eq!(gradient.constant, [1.0; 4]);
    assert!(gradient.keys.is_empty());
    assert!(gradient.valid());
    assert_eq!(gradient.sample(0.5), [1.0; 4]);
    assert_eq!(serde_json::to_string(&gradient).unwrap(), "{}");
    assert_eq!(
        serde_json::from_str::<ParticleGradient3D>("{}").unwrap(),
        gradient
    );
    let tinted = ParticleGradient3D::constant([0.2, 0.3, 0.4, 0.5]);
    assert!(tinted.valid());
    assert_eq!(tinted.sample(0.75), [0.2, 0.3, 0.4, 0.5]);
    let tinted_json = serde_json::to_value(&tinted).unwrap();
    assert_eq!(tinted_json["constant"].as_array().map(Vec::len), Some(4));
    assert!(tinted_json.get("keys").is_none());
    assert_eq!(
        serde_json::from_value::<ParticleGradient3D>(tinted_json).unwrap(),
        tinted
    );

    // Emitter defaults leave the three optional fields absent, so a legacy
    // document is unchanged (the exact pre-curve JSON lives in legacy_golden).
    let legacy: ParticleEmitter3D =
        serde_json::from_str(r#"{"rate":1.0,"lifetime":2.0,"speed":0.0}"#).unwrap();
    assert_eq!(legacy.color_over_lifetime, None);
    assert_eq!(legacy.size_over_lifetime, None);
    assert_eq!(legacy.rotation_over_lifetime, None);
    let value = serde_json::to_value(&legacy).unwrap();
    assert!(value.get("color_over_lifetime").is_none());
    assert!(value.get("size_over_lifetime").is_none());
    assert!(value.get("rotation_over_lifetime").is_none());
}

#[test]
fn curve_and_gradient_serde_field_names_and_roundtrip() {
    let sampled_curve = curve(&[(0.0, 1.0), (0.5, 2.25), (1.0, 0.25)]);
    assert!(sampled_curve.valid());
    let value = serde_json::to_value(&sampled_curve).unwrap();
    assert_eq!(
        value,
        serde_json::json!({
            "keys": [
                {"time": 0.0, "value": 1.0},
                {"time": 0.5, "value": 2.25},
                {"time": 1.0, "value": 0.25}
            ]
        })
    );
    assert_eq!(
        serde_json::from_value::<ParticleCurve3D>(value).unwrap(),
        sampled_curve
    );
    // Missing optional `constant` restores the identity fallback.
    let sparse: ParticleCurve3D =
        serde_json::from_str(r#"{"keys":[{"time":0.5,"value":2.0}]}"#).unwrap();
    assert_eq!(sparse.constant, 1.0);
    assert!(sparse.valid());

    let gradient = gradient(&[
        (0.0, [1.0, 0.0, 0.0, 1.0]),
        (0.5, [0.0, 1.0, 0.0, 0.5]),
        (1.0, [0.0, 0.0, 1.0, 0.0]),
    ]);
    assert!(gradient.valid());
    let value = serde_json::to_value(&gradient).unwrap();
    assert_eq!(
        value["keys"][1],
        serde_json::json!({"time": 0.5, "color": [0.0, 1.0, 0.0, 0.5]})
    );
    assert_eq!(value["keys"][0]["time"], 0.0);
    assert_eq!(
        serde_json::from_value::<ParticleGradient3D>(value).unwrap(),
        gradient
    );

    let mut emitter = burst_emitter();
    emitter.color_over_lifetime = Some(gradient.clone());
    emitter.size_over_lifetime = Some(sampled_curve.clone());
    emitter.rotation_over_lifetime = Some(curve(&[(0.0, 0.5), (1.0, 1.5)]));
    assert!(emitter.valid());
    let json = serde_json::to_string(&emitter).unwrap();
    assert!(
        json.contains(r#""color_over_lifetime":{"keys":[{"time":0.0,"color":[1.0,0.0,0.0,1.0]}"#)
    );
    assert!(json.contains(r#""size_over_lifetime":{"keys":[{"time":0.0,"value":1.0}"#));
    assert!(json.contains(r#""rotation_over_lifetime":{"keys":[{"time":0.0,"value":0.5}"#));
    let restored: ParticleEmitter3D = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, emitter);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one table keeps every accepted/rejected curve and gradient boundary visible"
)]
fn curve_and_gradient_validation_is_bounded_sorted_and_denies_unknown_fields() {
    assert!(curve(&[(0.0, 0.5), (0.5, 2.0), (1.0, 1.0)]).valid());
    assert!(ParticleCurve3D::constant(0.0).valid());
    assert!(ParticleCurve3D::constant(16.0).valid());
    let boundary = curve(&[(0.0, 0.0), (1.0, 16.0)]);
    assert!(boundary.valid());
    assert_eq!(boundary.sample(0.5), 8.0);
    // 16 keys is the inclusive maximum.
    let max_keys = ParticleCurve3D::from_keys(
        (0..ParticleCurve3D::MAX_KEYS)
            .map(|index| ParticleCurveKey3D {
                time: index as f32 / (ParticleCurve3D::MAX_KEYS - 1) as f32,
                value: 1.0,
            })
            .collect(),
    );
    assert!(max_keys.valid());
    assert!(
        !ParticleCurve3D::from_keys(
            (0..=ParticleCurve3D::MAX_KEYS)
                .map(|index| ParticleCurveKey3D {
                    time: index as f32 / ParticleCurve3D::MAX_KEYS as f32,
                    value: 1.0,
                })
                .collect(),
        )
        .valid()
    );

    let gradients = [
        ParticleGradient3D::default(),
        gradient(&[(0.0, [0.0; 4]), (1.0, [1.0; 4])]),
    ];
    assert!(gradients.iter().all(ParticleGradient3D::valid));

    for invalid in [
        ParticleCurve3D {
            constant: -0.01,
            ..ParticleCurve3D::default()
        },
        ParticleCurve3D {
            constant: 16.01,
            ..ParticleCurve3D::default()
        },
        ParticleCurve3D {
            constant: f32::NAN,
            ..ParticleCurve3D::default()
        },
        ParticleCurve3D {
            constant: f32::INFINITY,
            ..ParticleCurve3D::default()
        },
        curve(&[(-0.01, 1.0)]),
        curve(&[(1.01, 1.0)]),
        curve(&[(0.0, -0.01)]),
        curve(&[(0.0, 16.01)]),
        curve(&[(0.0, f32::NAN)]),
        curve(&[(f32::NAN, 1.0)]),
        curve(&[(0.5, 1.0), (0.25, 2.0)]),
        curve(&[(0.5, 1.0), (0.5, 2.0)]),
        ParticleCurve3D::from_keys(
            (0..=ParticleCurve3D::MAX_KEYS)
                .map(|index| ParticleCurveKey3D {
                    time: index as f32 / ParticleCurve3D::MAX_KEYS as f32,
                    value: 1.0,
                })
                .collect(),
        ),
    ] {
        assert!(!invalid.valid(), "{invalid:?}");
    }
    for invalid in [
        ParticleGradient3D {
            constant: [-0.01, 0.0, 0.0, 1.0],
            ..ParticleGradient3D::default()
        },
        ParticleGradient3D {
            constant: [1.01, 1.0, 1.0, 1.0],
            ..ParticleGradient3D::default()
        },
        ParticleGradient3D {
            constant: [1.0, f32::NAN, 1.0, 1.0],
            ..ParticleGradient3D::default()
        },
        gradient(&[(-0.01, [1.0; 4])]),
        gradient(&[(1.01, [1.0; 4])]),
        gradient(&[(0.0, [1.0, -0.01, 1.0, 1.0])]),
        gradient(&[(0.0, [1.0, 1.0, 1.0, 1.01])]),
        gradient(&[(0.0, [f32::NAN, 1.0, 1.0, 1.0])]),
        gradient(&[(0.5, [1.0; 4]), (0.25, [1.0; 4])]),
        gradient(&[(0.5, [1.0; 4]), (0.5, [0.5; 4])]),
        ParticleGradient3D::from_keys(
            (0..=ParticleGradient3D::MAX_KEYS)
                .map(|index| ParticleGradientKey3D {
                    time: index as f32 / ParticleGradient3D::MAX_KEYS as f32,
                    color: [1.0; 4],
                })
                .collect(),
        ),
    ] {
        assert!(!invalid.valid(), "{invalid:?}");
    }

    // Serde rejects unknown fields at every level and missing key fields.
    assert!(serde_json::from_str::<ParticleCurve3D>(r#"{"keys":[],"bogus":1}"#).is_err());
    assert!(
        serde_json::from_str::<ParticleCurveKey3D>(r#"{"time":0.0,"value":1.0,"bogus":1}"#)
            .is_err()
    );
    assert!(serde_json::from_str::<ParticleGradient3D>(r#"{"bogus":1}"#).is_err());
    assert!(
        serde_json::from_str::<ParticleGradientKey3D>(
            r#"{"time":0.0,"color":[1,1,1,1],"bogus":1}"#
        )
        .is_err()
    );
    assert!(serde_json::from_str::<ParticleCurveKey3D>(r#"{"time":0.0}"#).is_err());
    assert!(serde_json::from_str::<ParticleGradientKey3D>(r#"{"time":0.0}"#).is_err());

    // A structurally valid document with an out-of-range curve deserialises,
    // fails `valid()`, and is rejected by `ParticleSystem::build` and
    // `set_emitter`.
    let mut json = serde_json::to_value(burst_emitter()).unwrap();
    json["size_over_lifetime"] =
        serde_json::json!({"keys": [{"time": 0.0, "value": 1.0}, {"time": 0.5, "value": 17.0}]});
    let invalid_emitter: ParticleEmitter3D = serde_json::from_value(json).unwrap();
    assert!(!invalid_emitter.valid());
    let invalid_scene = scene_with(invalid_emitter.clone());
    let error = ParticleSystem::build(&invalid_scene, 4).unwrap_err();
    assert!(error.to_string().contains("particle"), "{error}");

    let mut json = serde_json::to_value(burst_emitter()).unwrap();
    json["color_over_lifetime"] =
        serde_json::json!({"keys": [{"time": 0.0, "color": [1.0, 1.0, 1.0, 2.0]}]});
    let invalid_gradient: ParticleEmitter3D = serde_json::from_value(json).unwrap();
    assert!(!invalid_gradient.valid());

    let mut json = serde_json::to_value(burst_emitter()).unwrap();
    json["rotation_over_lifetime"] =
        serde_json::json!({"keys": [{"time": 0.5, "value": 1.0}, {"time": 0.25, "value": 2.0}]});
    let invalid_rotation: ParticleEmitter3D = serde_json::from_value(json).unwrap();
    assert!(!invalid_rotation.valid());

    let (scene, owner, mut system) = module_scene([0.0; 3], burst_emitter());
    assert!(system.set_emitter(owner, invalid_emitter).is_err());
    assert!(system.set_emitter(owner, invalid_gradient).is_err());
    assert!(system.set_emitter(owner, invalid_rotation).is_err());
    assert_eq!(system.len(), 1);
    assert!(ParticleSystem::build(&scene, 4).is_ok());
}

#[test]
fn curves_interpolate_between_keys_and_clamp_outside_range() {
    let sampled = curve(&[(0.25, 2.0), (0.5, 4.0), (0.75, 1.0)]);
    assert!(sampled.valid());
    assert_eq!(sampled.sample(-1.0), 2.0);
    assert_eq!(sampled.sample(0.0), 2.0);
    assert_eq!(sampled.sample(0.25), 2.0);
    assert_eq!(sampled.sample(0.375), 3.0);
    assert_eq!(sampled.sample(0.5), 4.0);
    assert_eq!(sampled.sample(0.625), 2.5);
    assert_eq!(sampled.sample(0.75), 1.0);
    assert_eq!(sampled.sample(1.0), 1.0);
    assert_eq!(sampled.sample(2.0), 1.0);
    // Non-finite time reads as zero; outside the key range it clamps.
    assert_eq!(sampled.sample(f32::NAN), 2.0);
    // Any non-finite time reads as `0.0`, which clamps to the first key.
    assert_eq!(sampled.sample(f32::INFINITY), 2.0);
    assert_eq!(sampled.sample(f32::NEG_INFINITY), 2.0);

    let single = curve(&[(0.5, 3.0)]);
    assert_eq!(single.sample(0.0), 3.0);
    assert_eq!(single.sample(0.5), 3.0);
    assert_eq!(single.sample(1.0), 3.0);

    let grad = gradient(&[
        (0.0, [0.0, 0.0, 0.0, 1.0]),
        (0.5, [1.0, 0.5, 0.25, 0.5]),
        (1.0, [1.0, 1.0, 1.0, 0.0]),
    ]);
    assert_eq!(grad.sample(-1.0), [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(grad.sample(0.25), [0.5, 0.25, 0.125, 0.75]);
    assert_eq!(grad.sample(0.5), [1.0, 0.5, 0.25, 0.5]);
    assert_eq!(grad.sample(0.75), [1.0, 0.75, 0.625, 0.25]);
    assert_eq!(grad.sample(1.0), [1.0, 1.0, 1.0, 0.0]);
    assert_eq!(grad.sample(2.0), [1.0, 1.0, 1.0, 0.0]);
    assert_eq!(grad.sample(f32::NAN), [0.0, 0.0, 0.0, 1.0]);

    // Even an invalid un-checked curve samples to a finite bounded value.
    let unchecked = ParticleCurve3D {
        constant: 100.0,
        ..ParticleCurve3D::default()
    };
    assert!(!unchecked.valid());
    assert_eq!(unchecked.sample(0.5), 16.0);
    let nan_constant = ParticleCurve3D {
        constant: f32::NAN,
        ..ParticleCurve3D::default()
    };
    assert_eq!(nan_constant.sample(0.5), 1.0);
    let overshoot = gradient(&[(0.0, [0.0; 4]), (1.0, [1.0; 4])]);
    assert!(overshoot.valid());
    // Determinism: repeated samples are bit-identical.
    for time in [0.0, 0.1, 0.33, 0.5, 0.99, 1.0] {
        assert_eq!(
            sampled.sample(time).to_bits(),
            sampled.sample(time).to_bits()
        );
        assert_eq!(
            grad.sample(time).map(f32::to_bits),
            grad.sample(time).map(f32::to_bits)
        );
    }
}

#[test]
fn color_gradient_and_size_curve_drive_host_visible_fields_at_several_ages() {
    let mut emitter = burst_emitter();
    emitter.color_over_lifetime = Some(gradient(&[
        (0.0, [1.0, 1.0, 1.0, 1.0]),
        (0.5, [0.5, 0.25, 1.0, 0.5]),
        (1.0, [0.0, 0.0, 0.0, 0.0]),
    ]));
    emitter.size_over_lifetime = Some(curve(&[(0.0, 1.0), (0.5, 2.0), (1.0, 0.25)]));
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    assert_eq!(system.len(), 1);

    // At birth both endpoints already hold the gradient(0) * spawn colour.
    let birth = system.particles()[0];
    assert_eq!(birth.age, 0.0);
    assert_color(birth.color, [0.8, 0.6, 0.4, 1.0], "birth color");
    assert_eq!(birth.end_color, birth.color);
    assert_eq!(birth.size, 4.0);
    assert_eq!(birth.end_size, 4.0);

    let expectations = [
        (
            0.5_f32,
            0.25_f32,
            [0.6_f32, 0.375, 0.4, 0.75],
            6.0_f32,
            0.5625_f32,
        ),
        (0.5, 0.5, [0.4, 0.15, 0.4, 0.5], 8.0, 0.25),
        (0.5, 0.75, [0.2, 0.075, 0.2, 0.25], 4.5, 0.0625),
        (0.25, 0.875, [0.1, 0.0375, 0.1, 0.125], 2.75, 0.015625),
    ];
    for (dt, progress, expected_color, expected_size, expected_host_alpha) in expectations {
        system.step(&scene, dt).unwrap();
        assert_eq!(system.len(), 1);
        let particle = system.particles()[0];
        assert_close(
            particle.age / particle.lifetime,
            progress,
            &format!("progress at {progress}"),
        );
        assert_color(particle.color, expected_color, "visible color");
        assert_eq!(particle.end_color, particle.color);
        assert_eq!(particle.size, expected_size);
        assert_eq!(particle.end_size, particle.size);
        // The hosts' linear interpolation between equal endpoints reproduces
        // the sampled value, then applies their (1 - progress) alpha fade.
        let (host_color, host_size) = host_sprite(&particle);
        assert_color(
            host_color,
            [
                expected_color[0],
                expected_color[1],
                expected_color[2],
                expected_host_alpha,
            ],
            "host interpolated color",
        );
        assert_eq!(host_size, expected_size);
    }
    system.step(&scene, 0.25).unwrap();
    assert!(system.is_empty());
}

#[test]
fn curves_apply_at_spawn_and_only_replace_their_own_legacy_ramp() {
    // Spawn: initial burst already shows gradient(0), curve(0) and curve(0).
    let mut emitter = burst_emitter();
    emitter.initial_burst = 2;
    emitter.rotation_min = 0.0;
    emitter.rotation_max = 0.0;
    emitter.angular_velocity_min = 4.0;
    emitter.angular_velocity_max = 4.0;
    emitter.color_over_lifetime = Some(gradient(&[(0.0, [0.5, 1.0, 1.0, 0.5]), (1.0, [1.0; 4])]));
    emitter.size_over_lifetime = Some(curve(&[(0.0, 2.0), (1.0, 1.0)]));
    emitter.rotation_over_lifetime = Some(curve(&[(0.0, 0.5), (1.0, 1.0)]));
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    assert_eq!(system.len(), 2);
    for particle in system.particles() {
        assert_eq!(particle.age, 0.0);
        assert_color(particle.color, [0.4, 0.6, 0.4, 0.5], "birth color");
        assert_eq!(particle.end_color, particle.color);
        assert_eq!(particle.size, 8.0);
        assert_eq!(particle.end_size, 8.0);
        assert_eq!(particle.angular_velocity, 2.0);
        assert_eq!(particle.rotation, 0.0);
    }
    system.step(&scene, 0.25).unwrap();
    let particle = system.particles()[0];
    assert_close(particle.age / particle.lifetime, 0.125, "progress");
    // gradient at 0.125: base [0.5,1,1,0.5] -> [1,1,1,1] => [0.5625,1,1,0.5625].
    assert_color(particle.color, [0.45, 0.6, 0.4, 0.5625], "color at 0.125");
    assert_eq!(particle.end_color, particle.color);
    assert_close(particle.size, 7.5, "size at 0.125");
    assert_eq!(particle.end_size, particle.size);
    assert_close(particle.angular_velocity, 2.25, "angular velocity at 0.125");
    assert_close(particle.rotation, 2.25 * 0.25, "rotation at 0.125");

    // Only a gradient: the legacy linear size ramp is untouched.
    let mut emitter = burst_emitter();
    emitter.color_over_lifetime = Some(gradient(&[(0.0, [0.5, 0.5, 0.5, 1.0]), (1.0, [1.0; 4])]));
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    system.step(&scene, 0.5).unwrap();
    let particle = system.particles()[0];
    assert_color(particle.color, [0.5, 0.375, 0.25, 1.0], "gradient only");
    assert_eq!(particle.end_color, particle.color);
    assert_eq!(particle.size, 4.0);
    assert_eq!(particle.end_size, 1.0);
    assert_close(host_sprite(&particle).1, 3.25, "legacy size ramp");
    assert_color(
        host_sprite(&particle).0,
        [0.5, 0.375, 0.25, 0.75],
        "gradient only host color",
    );

    // Only a size curve: the legacy linear colour ramp is untouched.
    let mut emitter = burst_emitter();
    emitter.size_over_lifetime = Some(curve(&[(0.0, 1.0), (0.5, 2.0), (1.0, 1.0)]));
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    system.step(&scene, 0.5).unwrap();
    let particle = system.particles()[0];
    assert_eq!(particle.color, [0.8, 0.6, 0.4, 1.0]);
    assert_eq!(particle.end_color, [0.1, 0.1, 0.1, 0.1]);
    assert_close(particle.size, 6.0, "size curve at 0.25");
    assert_eq!(particle.end_size, particle.size);
    let (host_color, host_size) = host_sprite(&particle);
    assert_color(
        host_color,
        [0.625, 0.475, 0.325, 0.775 * 0.75],
        "legacy color ramp",
    );
    assert_close(host_size, 6.0, "size curve host size");
}

#[test]
fn keyless_constant_curves_apply_their_configured_multipliers() {
    let mut emitter = burst_emitter();
    emitter.color_over_lifetime = Some(ParticleGradient3D::constant([0.5, 0.5, 0.5, 0.5]));
    emitter.size_over_lifetime = Some(ParticleCurve3D::constant(1.5));
    emitter.rotation_min = 0.0;
    emitter.rotation_max = 0.0;
    emitter.angular_velocity_min = 2.0;
    emitter.angular_velocity_max = 2.0;
    emitter.rotation_over_lifetime = Some(ParticleCurve3D::constant(0.5));
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    let born = system.particles()[0];
    assert_color(
        born.color,
        [0.4, 0.3, 0.2, 0.5],
        "constant gradient at birth",
    );
    assert_eq!(born.end_color, born.color);
    assert_eq!(born.size, 6.0);
    assert_eq!(born.end_size, 6.0);
    assert_eq!(born.angular_velocity, 1.0);
    system.step(&scene, 0.5).unwrap();
    let particle = system.particles()[0];
    assert_color(
        particle.color,
        [0.4, 0.3, 0.2, 0.5],
        "constant gradient after step",
    );
    assert_eq!(particle.size, 6.0);
    assert_eq!(particle.angular_velocity, 1.0);
    assert_close(particle.rotation, 0.5, "constant rotation multiplier");
}

#[test]
fn gradient_alpha_is_pre_fade_and_the_host_progress_fade_still_applies() {
    let mut emitter = burst_emitter();
    emitter.color = [0.8, 0.6, 0.4, 0.8];
    emitter.color_over_lifetime = Some(gradient(&[
        (0.0, [1.0, 1.0, 1.0, 1.0]),
        (0.5, [1.0, 1.0, 1.0, 0.5]),
        (1.0, [1.0, 1.0, 1.0, 1.0]),
    ]));
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    let cases = [
        (0.5_f32, 0.25_f32, 0.75_f32, 0.45_f32),
        (0.5, 0.5, 0.5, 0.2),
        (0.5, 0.75, 0.75, 0.15),
    ];
    for (dt, progress, gradient_alpha, host_alpha) in cases {
        system.step(&scene, dt).unwrap();
        let particle = system.particles()[0];
        assert_close(particle.age / particle.lifetime, progress, "progress");
        // Pre-fade alpha is spawn_alpha * gradient_alpha; every endpoint holds
        // it so the host's own interpolation adds no further change.
        assert_close(
            particle.color[3],
            0.8 * gradient_alpha,
            &format!("pre-fade alpha at {progress}"),
        );
        assert_eq!(particle.end_color[3], particle.color[3]);
        let (host_color, _) = host_sprite(&particle);
        assert_close(
            host_color[3],
            host_alpha,
            &format!("host alpha at {progress}"),
        );
        assert_close(host_color[0], 0.8, "rgb unaffected by fade");
        assert_close(host_color[1], 0.6, "rgb unaffected by fade");
        assert_close(host_color[2], 0.4, "rgb unaffected by fade");
    }

    // A constant opaque gradient still fades out because the host's
    // (1 - progress) factor is outside the simulation's control.
    let mut emitter = burst_emitter();
    emitter.color = [1.0, 1.0, 1.0, 1.0];
    emitter.color_over_lifetime = Some(ParticleGradient3D::constant([1.0; 4]));
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    system.step(&scene, 0.75).unwrap();
    system.step(&scene, 0.75).unwrap(); // progress = 0.75
    let particle = system.particles()[0];
    assert_eq!(particle.color[3], 1.0);
    assert_close(host_sprite(&particle).0[3], 0.25, "host fade at 0.75");
}

#[test]
fn size_curve_zero_is_bounded_by_the_host_minimum_sprite_size() {
    let mut emitter = burst_emitter();
    emitter.lifetime = 1.0;
    emitter.size = 2.0;
    emitter.size_end = Some(2.0);
    emitter.size_over_lifetime = Some(curve(&[(0.0, 1.0), (0.5, 0.0), (1.0, 1.0)]));
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    system.step(&scene, 0.5).unwrap();
    let particle = system.particles()[0];
    assert_close(particle.age / particle.lifetime, 0.5, "progress");
    assert_eq!(particle.size, 0.0);
    assert_eq!(particle.end_size, 0.0);
    // The host's existing max(..., 0.5) sprite floor still applies.
    assert_eq!(host_sprite(&particle).1, 0.5);
}

#[test]
fn rotation_curve_scales_angular_velocity_and_integrated_rotation() {
    let mut emitter = module_emitter(0.0, Vec::new());
    emitter.lifetime = 1.0;
    emitter.initial_burst = 1;
    emitter.rotation_min = 0.0;
    emitter.rotation_max = 0.0;
    emitter.angular_velocity_min = 4.0;
    emitter.angular_velocity_max = 4.0;
    emitter.rotation_over_lifetime = Some(curve(&[(0.0, 0.0), (0.5, 1.0), (1.0, 2.0)]));
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    let cases = [
        (0.25_f32, 2.0_f32, 0.5_f32),
        (0.25, 4.0, 1.5),
        (0.25, 6.0, 3.0),
    ];
    for (dt, angular_velocity, rotation) in cases {
        system.step(&scene, dt).unwrap();
        let particle = system.particles()[0];
        assert_close(
            particle.angular_velocity,
            angular_velocity,
            "angular velocity",
        );
        assert_close(particle.rotation, rotation, "integrated rotation");
    }
    system.step(&scene, 0.25).unwrap();
    assert!(system.is_empty());

    // Without the curve the angular velocity stays constant (legacy path).
    let mut legacy = module_emitter(0.0, Vec::new());
    legacy.lifetime = 1.0;
    legacy.initial_burst = 1;
    legacy.angular_velocity_min = 4.0;
    legacy.angular_velocity_max = 4.0;
    let (scene, _, mut system) = module_scene([0.0; 3], legacy);
    system.step(&scene, 0.25).unwrap();
    let particle = system.particles()[0];
    assert_eq!(particle.angular_velocity, 4.0);
    assert_close(particle.rotation, 1.0, "legacy rotation");
}

#[test]
fn curves_compose_with_by_speed_modules_after_the_speed_stage() {
    let mut emitter = module_emitter(
        0.0,
        vec![
            ParticleModule3D::ColorBySpeed {
                speed_range: [0.0, 4.0],
                tint_min: [1.0; 4],
                tint_max: [0.5, 1.0, 1.0, 1.0],
            },
            ParticleModule3D::SizeBySpeed {
                speed_range: [0.0, 4.0],
                scale: [1.0, 2.0],
            },
            ParticleModule3D::RotationBySpeed {
                speed_range: [0.0, 4.0],
                angular_velocity: [0.0, 2.0],
            },
        ],
    );
    emitter.initial_burst = 1;
    emitter.lifetime = 2.0;
    emitter.speed = 2.0;
    emitter.direction = Some([1.0, 0.0, 0.0]);
    emitter.cone_angle = Some(0.0);
    emitter.gravity = 0.0;
    emitter.color = [1.0; 4];
    emitter.size = 2.0;
    emitter.rotation_min = 0.0;
    emitter.rotation_max = 0.0;
    emitter.angular_velocity_min = 1.0;
    emitter.angular_velocity_max = 1.0;
    emitter.color_over_lifetime = Some(gradient(&[(0.0, [0.5; 4]), (1.0, [0.5; 4])]));
    emitter.size_over_lifetime = Some(curve(&[(0.0, 2.0), (1.0, 2.0)]));
    emitter.rotation_over_lifetime = Some(curve(&[(0.0, 0.75), (1.0, 0.75)]));

    let (scene, _, mut system) = module_scene([0.0; 3], emitter.clone());
    system.step(&scene, 0.5).unwrap(); // speed 2 => speed fraction 0.5
    let particle = system.particles()[0];
    assert_close(particle.age / particle.lifetime, 0.25, "progress");
    // BySpeed: tint [0.75, 1, 1, 1], size scale 1.5, rate addition 1.0.
    // Curves then multiply: gradient [0.5; 4], size x2, rate x0.75.
    assert_color(particle.color, [0.375, 0.5, 0.5, 0.5], "composed color");
    assert_eq!(particle.end_color, particle.color);
    assert_close(particle.size, 6.0, "composed size");
    assert_eq!(particle.end_size, particle.size);
    assert_close(particle.angular_velocity, 1.5, "composed angular velocity");
    assert_close(particle.rotation, 0.75, "composed rotation");

    // Same emitter without curves proves the BySpeed stage alone and the
    // ordering: the curves multiply the BySpeed results, not the reverse.
    let mut legacy = emitter;
    legacy.color_over_lifetime = None;
    legacy.size_over_lifetime = None;
    legacy.rotation_over_lifetime = None;
    let (scene, _, mut system) = module_scene([0.0; 3], legacy);
    system.step(&scene, 0.5).unwrap();
    let particle = system.particles()[0];
    assert_color(particle.color, [0.75, 1.0, 1.0, 1.0], "byspeed color");
    assert_close(particle.size, 3.0, "byspeed size");
    assert_close(particle.angular_velocity, 2.0, "byspeed angular velocity");
    assert_close(particle.rotation, 1.0, "byspeed rotation");
}

#[test]
fn removing_curves_restores_spawn_bases_on_the_next_step() {
    let mut emitter = burst_emitter();
    emitter.rotation_min = 0.25;
    emitter.rotation_max = 0.25;
    emitter.angular_velocity_min = 2.0;
    emitter.angular_velocity_max = 2.0;
    emitter.color_over_lifetime = Some(gradient(&[(0.0, [0.5, 0.5, 0.5, 0.5]), (1.0, [0.25; 4])]));
    emitter.size_over_lifetime = Some(curve(&[(0.0, 2.0), (1.0, 1.0)]));
    emitter.rotation_over_lifetime = Some(curve(&[(0.0, 2.0), (1.0, 1.0)]));
    let (scene, owner, mut system) = module_scene([0.0; 3], emitter.clone());

    system.step(&scene, 0.5).unwrap(); // progress 0.25
    let curved = system.particles()[0];
    assert_color(
        curved.color,
        [
            0.5 * 0.8 * 0.875,
            0.5 * 0.6 * 0.875,
            0.5 * 0.4 * 0.875,
            0.5 * 0.875,
        ],
        "curved color before removal",
    );
    assert_close(curved.size, 4.0 * 1.75, "curved size before removal");
    assert_close(curved.angular_velocity, 2.0 * 1.75, "curved rate");
    assert_close(curved.rotation, 0.25 + 3.5 * 0.5, "curved rotation");

    // Remove all three curves through the documented `set_emitter` path.
    emitter.color_over_lifetime = None;
    emitter.size_over_lifetime = None;
    emitter.rotation_over_lifetime = None;
    assert!(system.set_emitter(owner, emitter.clone()).unwrap());
    system.step(&scene, 0.5).unwrap(); // age 1.0, progress 0.5
    let restored = system.particles()[0];
    assert_eq!(restored.color, emitter.color);
    assert_eq!(restored.end_color, emitter.color_end.unwrap());
    assert_eq!(restored.size, emitter.size);
    assert_eq!(restored.end_size, emitter.size_end.unwrap());
    assert_eq!(restored.angular_velocity, 2.0);
    assert_close(restored.rotation, 2.0 + 2.0 * 0.5, "restored rotation");
    // Host sees the legacy linear ramps again at progress 0.5.
    let (host_color, host_size) = host_sprite(&restored);
    assert_color(
        host_color,
        [0.45, 0.35, 0.25, 0.55 * 0.5],
        "restored host color",
    );
    assert_close(host_size, 2.5, "restored host size");

    // New particles spawned after the removal start from the bases too.
    system.burst(&scene, owner, 1).unwrap();
    let fresh = system.particles().last().unwrap();
    assert_eq!(fresh.color, emitter.color);
    assert_eq!(fresh.end_color, emitter.color_end.unwrap());
    assert_eq!(fresh.size, emitter.size);
    assert_eq!(fresh.end_size, emitter.size_end.unwrap());
    assert_eq!(fresh.angular_velocity, 2.0);

    // Re-adding the curves applies them to the untouched bases (no
    // compounding): at age 1.5 (progress 0.75) the gradient is 0.3125.
    emitter.color_over_lifetime = Some(gradient(&[(0.0, [0.5, 0.5, 0.5, 0.5]), (1.0, [0.25; 4])]));
    emitter.size_over_lifetime = Some(curve(&[(0.0, 2.0), (1.0, 1.0)]));
    emitter.rotation_over_lifetime = Some(curve(&[(0.0, 2.0), (1.0, 1.0)]));
    assert!(system.set_emitter(owner, emitter).unwrap());
    system.step(&scene, 0.5).unwrap(); // old particle age 1.5, progress 0.75
    let readded = system
        .particles()
        .iter()
        .find(|particle| particle.age > 1.0)
        .expect("old particle still alive");
    assert_color(
        readded.color,
        [0.8 * 0.3125, 0.6 * 0.3125, 0.4 * 0.3125, 0.3125],
        "re-added gradient on bases",
    );
    assert_close(readded.size, 4.0 * 1.25, "re-added size curve on bases");
    assert_close(
        readded.angular_velocity,
        2.0 * 1.25,
        "re-added rotation curve on bases",
    );
}

#[test]
fn curves_are_deterministic_and_leave_the_legacy_rng_stream_unchanged() {
    let mut curved = module_emitter(0.0, Vec::new());
    curved.rate = 6.0;
    curved.lifetime = 0.7;
    curved.speed = 2.0;
    curved.direction = Some([1.0, 0.0, 0.0]);
    curved.cone_angle = Some(0.0);
    curved.initial_burst = 2;
    curved.color_jitter = 0.5;
    curved.size_jitter = 0.4;
    curved.rotation_min = -0.5;
    curved.rotation_max = 0.5;
    curved.angular_velocity_min = -1.0;
    curved.angular_velocity_max = 1.0;
    curved.color_over_lifetime = Some(gradient(&[
        (0.0, [1.0; 4]),
        (0.5, [0.25, 0.5, 1.0, 0.5]),
        (1.0, [0.0; 4]),
    ]));
    curved.size_over_lifetime = Some(curve(&[(0.0, 0.5), (0.5, 2.0), (1.0, 0.25)]));
    let mut plain = curved.clone();
    plain.color_over_lifetime = None;
    plain.size_over_lifetime = None;

    let (scene_a, _, mut first) = module_scene([0.0; 3], curved.clone());
    let (scene_b, _, mut second) = module_scene([0.0; 3], curved);
    let (scene_c, _, mut baseline) = module_scene([0.0; 3], plain);
    for _ in 0..12 {
        first.step(&scene_a, 0.05).unwrap();
        second.step(&scene_b, 0.05).unwrap();
        baseline.step(&scene_c, 0.05).unwrap();
    }
    // Two runs of the curve emitter are bit-identical.
    assert_eq!(first.particles(), second.particles());
    assert!(!first.is_empty());
    // Curves consume no RNG: population, positions, velocities, rotations and
    // ages match the curve-free twin bit-for-bit; only colour/size differ.
    assert_eq!(first.len(), baseline.len());
    let mut saw_colour_difference = false;
    let mut saw_size_difference = false;
    for (with, without) in first.particles().iter().zip(baseline.particles()) {
        assert_eq!(with.position, without.position);
        assert_eq!(with.velocity, without.velocity);
        assert_eq!(with.age, without.age);
        assert_eq!(with.lifetime, without.lifetime);
        assert_eq!(with.rotation, without.rotation);
        assert_eq!(with.damping, without.damping);
        saw_colour_difference |= with.color != without.color;
        saw_size_difference |= with.size != without.size;
    }
    assert!(saw_colour_difference);
    assert!(saw_size_difference);
}

#[test]
fn gradient_trails_reflect_the_current_visible_colour() {
    let mut emitter = module_emitter(0.0, Vec::new());
    emitter.initial_burst = 1;
    emitter.lifetime = 2.0;
    emitter.speed = 4.0;
    emitter.direction = Some([1.0, 0.0, 0.0]);
    emitter.cone_angle = Some(0.0);
    emitter.gravity = 0.0;
    emitter.color = [1.0; 4];
    emitter.color_over_lifetime = Some(gradient(&[
        (0.0, [1.0, 0.0, 0.0, 1.0]),
        (1.0, [0.0, 1.0, 0.0, 1.0]),
    ]));
    emitter.trail = Some(ParticleTrail3D {
        enabled: true,
        lifetime: 2.0,
        min_vertex_distance: 0.1,
        max_points: 8,
        width_start: 2.0,
        width_end: 0.0,
        alpha_start: 1.0,
        alpha_end: 0.0,
        texture: None,
        texture_mode: ParticleTrailTextureMode::Stretch,
        texture_scale: 1.0,
        ..ParticleTrail3D::default()
    });
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    system.step(&scene, 0.25).unwrap();
    system.step(&scene, 0.25).unwrap();
    let particle = system.particles()[0];
    assert_close(particle.age / particle.lifetime, 0.25, "progress");
    let strips = system.trail_strips();
    assert_eq!(strips.len(), 1);
    assert!(strips[0].points.len() >= 2, "trail has history vertices");
    // The gradient at progress 0.25 is [0.75, 0.25, 0.0, 1.0]. Both host
    // endpoints equal that sample, so every strip vertex carries the current
    // gradient colour (only the strip's alpha ramp varies per vertex).
    let span = (strips[0].points.len() - 1).max(1) as f32;
    for (index, point) in strips[0].points.iter().enumerate() {
        let along = index as f32 / span;
        assert_close(point.color[0], 0.75, "trail red");
        assert_close(point.color[1], 0.25, "trail green");
        assert_close(point.color[2], 0.0, "trail blue");
        assert_close(point.color[3], along, "trail alpha ramp");
    }
}
