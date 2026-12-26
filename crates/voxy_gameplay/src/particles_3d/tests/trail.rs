use super::*;
use glam::Vec2;

fn trail_config(max_points: u8, min_vertex_distance: f32) -> ParticleTrail3D {
    ParticleTrail3D {
        enabled: true,
        lifetime: 60.0,
        min_vertex_distance,
        max_points,
        width_start: 4.0,
        width_end: 0.0,
        alpha_start: 1.0,
        alpha_end: 0.0,
        texture: None,
        texture_mode: ParticleTrailTextureMode::Stretch,
        texture_scale: 1.0,
        ..ParticleTrail3D::default()
    }
}

fn trail_emitter(trail: ParticleTrail3D) -> ParticleEmitter3D {
    let mut emitter = module_emitter(0.0, Vec::new());
    emitter.speed = 1.0;
    emitter.direction = Some([1.0, 0.0, 0.0]);
    emitter.trail = Some(trail);
    emitter
}

#[test]
fn particle_trails_are_opt_in_and_legacy_serde_is_unchanged() {
    let legacy = module_emitter(0.0, Vec::new());
    assert!(legacy.trail.is_none());
    assert!(
        serde_json::to_value(&legacy)
            .unwrap()
            .get("trail")
            .is_none()
    );
    let restored: ParticleEmitter3D =
        serde_json::from_str(r#"{"rate":1.0,"lifetime":2.0,"speed":0.0}"#).unwrap();
    assert!(restored.trail.is_none());
    assert!(restored.valid());

    let (scene, _, mut system) = module_scene([0.0; 3], module_emitter(0.0, Vec::new()));
    system.step(&scene, 0.1).unwrap();
    assert_eq!(system.len(), 1);
    assert!(
        system.trail_strips().is_empty(),
        "legacy emission has no trail"
    );

    let mut trailing = legacy.clone();
    trailing.trail = Some(ParticleTrail3D::default());
    let json = serde_json::to_string(&trailing).unwrap();
    assert!(json.contains("\"trail\""));
    let round_trip: ParticleEmitter3D = serde_json::from_str(&json).unwrap();
    assert_eq!(round_trip, trailing);

    let mut invalid = trailing.clone();
    invalid.trail = Some(ParticleTrail3D {
        max_points: 1,
        ..ParticleTrail3D::default()
    });
    assert!(!invalid.valid());
    let mut bad_scene = SceneGraph::new(1);
    let owner = bad_scene.spawn(None, Transform::default()).unwrap();
    bad_scene.insert_component(owner, invalid).unwrap();
    assert!(ParticleSystem::build(&bad_scene, 4).is_err());
}

#[test]
fn particle_trail_samples_follow_distance_cap_and_interpolate() {
    let emitter = trail_emitter(trail_config(4, 0.15));
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    let mut twin = ParticleSystem::build(&scene, 4).unwrap();
    assert_eq!(system.len(), 1);
    let initial = system.trail_strips();
    assert_eq!(initial.len(), 1);
    assert_eq!(initial[0].particle_index, 0);
    assert_eq!(initial[0].points.len(), 1);
    assert_eq!(system.trail_strips(), twin.trail_strips());

    system.step(&scene, 0.1).unwrap(); // x = 0.1 < 0.15
    twin.step(&scene, 0.1).unwrap();
    assert_eq!(system.trail_strips()[0].points.len(), 1);
    assert_eq!(system.trail_strips(), twin.trail_strips());

    system.step(&scene, 0.1).unwrap(); // x = 0.2: sampled
    twin.step(&scene, 0.1).unwrap();
    let strip = &system.trail_strips()[0];
    assert_eq!(strip.points.len(), 2);
    assert_eq!(strip.points[0].position, [0.0, 0.0, 0.0]);
    assert!((strip.points[1].position[0] - 0.2).abs() < 1.0e-5);
    assert_eq!(strip.points[0].width, 0.0, "tail uses width_end");
    assert_eq!(strip.points[1].width, 4.0, "head uses width_start");
    assert_eq!(strip.points[0].color[3], 0.0);
    assert_eq!(strip.points[1].color[3], 1.0);
    assert_eq!(system.trail_strips(), twin.trail_strips());

    for _ in 0..12 {
        system.step(&scene, 0.1).unwrap();
        twin.step(&scene, 0.1).unwrap();
    }
    let strip = &system.trail_strips()[0];
    assert_eq!(strip.points.len(), 4, "max_points caps the strip");
    assert!(
        strip.points[0].position[0] > 0.0,
        "oldest vertices slide off"
    );
    assert!(strip.points[0].width < strip.points[3].width);
    assert_eq!(strip.points[3].width, 4.0);
    assert_eq!(system.trail_strips(), twin.trail_strips());
}

#[test]
fn particle_trail_pause_freezes_and_death_clears_history() {
    let mut emitter = trail_emitter(trail_config(8, 0.0));
    emitter.lifetime = 0.3;
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    for _ in 0..2 {
        system.step(&scene, 0.1).unwrap();
    }
    let frozen_particles = system.particles().to_vec();
    let frozen = system.trail_strips();
    assert!(frozen[0].points.len() >= 3);
    system.set_paused(true);
    system.step(&scene, 0.25).unwrap();
    assert_eq!(system.particles(), frozen_particles.as_slice());
    assert_eq!(system.trail_strips(), frozen);
    system.set_paused(false);
    system.step(&scene, 0.05).unwrap();
    assert_ne!(system.trail_strips(), frozen);
    system.step(&scene, 0.1).unwrap(); // age 0.35 > lifetime 0.3
    assert!(system.is_empty());
    assert!(system.trail_strips().is_empty(), "death removes the trail");

    let (scene, _, mut system) = module_scene([0.0; 3], trail_emitter(trail_config(8, 0.0)));
    system.step(&scene, 0.1).unwrap();
    assert_eq!(system.trail_strips().len(), 1);
    system.clear();
    assert!(system.trail_strips().is_empty());
}

#[test]
fn particle_trail_sub_emitters_use_the_target_emitter_config() {
    let mut child = named_emitter("spark");
    child.lifetime = 10.0;
    child.speed = 2.0;
    child.direction = Some([1.0, 0.0, 0.0]);
    child.trail = Some(trail_config(3, 0.05));
    let mut parent = named_emitter("parent");
    parent.lifetime = 0.5;
    parent.initial_burst = 1;
    parent.sub_emitters = vec![sub_rule("spark", true, false, 2, 1)];
    let (scene, _) = two_emitter_scene(parent, child);
    let mut system = ParticleSystem::build(&scene, 32).unwrap();
    assert_eq!(system.len(), 3);
    let strips = system.trail_strips();
    assert_eq!(strips.len(), 2, "only the sub-emitter children trail");
    assert!(strips.iter().all(|strip| strip.particle_index != 0));
    assert!(strips.iter().all(|strip| strip.points.len() == 1));
    assert!(strips.iter().all(|strip| strip.points[0].width == 4.0));
    system.step(&scene, 0.1).unwrap();
    let strips = system.trail_strips();
    assert_eq!(strips.len(), 2);
    assert!(strips.iter().all(|strip| strip.points.len() == 2));
    let mut twin = ParticleSystem::build(&scene, 32).unwrap();
    twin.step(&scene, 0.1).unwrap();
    assert_eq!(system.trail_strips(), twin.trail_strips());
}

#[test]
fn particle_trail_indices_follow_particle_compaction() {
    let mut emitter = trail_emitter(trail_config(8, 0.0));
    emitter.rate = 20.0;
    emitter.initial_burst = 0;
    emitter.lifetime = 0.45;
    emitter.speed = 3.0;
    let mut scene = SceneGraph::new(2);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(owner, emitter).unwrap();
    let mut system = ParticleSystem::build(&scene, 32).unwrap();
    for _ in 0..8 {
        system.step(&scene, 0.1).unwrap();
    }
    assert!(!system.is_empty());
    let strips = system.trail_strips();
    assert!(!strips.is_empty());
    for strip in strips {
        let particle = &system.particles()[strip.particle_index];
        assert!(strip.points.len() >= 2);
        assert_eq!(
            strip.points.last().unwrap().position,
            particle.position,
            "strip index follows the compacted particle list"
        );
    }
}

fn textured_trail_emitter(texture: &str) -> ParticleEmitter3D {
    let mut emitter = trail_emitter(trail_config(8, 0.0));
    let trail = emitter.trail.as_mut().unwrap();
    trail.texture = Some(texture.to_owned());
    trail.texture_mode = ParticleTrailTextureMode::Tile;
    trail.texture_scale = 2.0;
    emitter
}

#[test]
fn particle_trail_texture_settings_and_keys_are_exposed_before_and_after_spawn() {
    // Before the first spawn the authored trail texture is still preloaded via
    // the emitter, but no live trail owns a strip yet.
    let mut emitter = textured_trail_emitter("fx/ribbon");
    emitter.initial_burst = 0;
    emitter.rate = 4.0;
    emitter.texture = Some("fx/sprite".into());
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    assert!(system.is_empty());
    assert!(!system.has_textured_trails());
    assert_eq!(system.trail_texture(0), None);
    assert_eq!(system.trail_texture_settings(0), None);
    assert!(system.trail_texture_keys().is_empty());
    assert_eq!(
        system
            .particle_texture_keys()
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["fx/ribbon", "fx/sprite"]
    );

    system.step(&scene, 0.25).unwrap();
    assert!(!system.is_empty());
    assert!(system.has_textured_trails());
    assert_eq!(system.trail_texture(0), Some("fx/ribbon"));
    let settings = system.trail_texture_settings(0).unwrap();
    assert_eq!(settings.texture, "fx/ribbon");
    assert_eq!(settings.mode, ParticleTrailTextureMode::Tile);
    assert_eq!(settings.scale, 2.0);
    assert_eq!(
        system.trail_texture_keys().into_iter().collect::<Vec<_>>(),
        vec!["fx/ribbon"]
    );
    // A billboard texture and a trail texture both contribute preload keys.
    assert_eq!(
        system
            .particle_texture_keys()
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["fx/ribbon", "fx/sprite"]
    );
    assert_eq!(system.trail_texture(99), None);
    assert_eq!(system.trail_texture_settings(99), None);
}

#[test]
fn particle_trail_texture_settings_are_captured_at_birth_like_the_other_trail_fields() {
    let mut emitter = textured_trail_emitter("fx/first");
    emitter.speed = 1.0;
    emitter.direction = Some([1.0, 0.0, 0.0]);
    let (scene, owner, mut system) = module_scene([0.0; 3], emitter.clone());
    assert_eq!(system.len(), 1);
    assert_eq!(system.trail_texture(0), Some("fx/first"));

    let mut changed = emitter;
    changed.trail.as_mut().unwrap().texture = Some("fx/second".into());
    changed.trail.as_mut().unwrap().texture_mode = ParticleTrailTextureMode::Stretch;
    changed.trail.as_mut().unwrap().texture_scale = 1.0;
    assert!(system.set_emitter(owner, changed).unwrap());
    assert_eq!(
        system.trail_texture(0),
        Some("fx/first"),
        "an existing trail keeps its captured texture"
    );
    assert_eq!(
        system.trail_texture_settings(0).unwrap().texture,
        "fx/first"
    );
    // Both the captured texture and the current emitter texture stay preloaded
    // until the old particle dies.
    assert_eq!(
        system
            .particle_texture_keys()
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["fx/first", "fx/second"]
    );

    assert_eq!(system.burst(&scene, owner, 1).unwrap(), 1);
    assert_eq!(system.len(), 2);
    assert_eq!(system.trail_texture(1), Some("fx/second"));
    let settings = system.trail_texture_settings(1).unwrap();
    assert_eq!(settings.mode, ParticleTrailTextureMode::Stretch);
    assert_eq!(settings.scale, 1.0);
    system.step(&scene, 0.1).unwrap();
}

#[test]
fn legacy_untextured_trails_have_no_texture_settings_or_textured_trail_flag() {
    let (scene, _, mut system) = module_scene([0.0; 3], trail_emitter(trail_config(8, 0.0)));
    assert_eq!(system.len(), 1);
    assert!(!system.has_textured_trails());
    assert_eq!(system.trail_texture(0), None);
    assert_eq!(system.trail_texture_settings(0), None);
    assert!(system.trail_texture_keys().is_empty());
    assert!(system.particle_texture_keys().is_empty());
    system.step(&scene, 0.1).unwrap();
    assert!(!system.has_textured_trails());
    assert!(!system.trail_strips().is_empty());
}

fn parity_trail_config() -> ParticleTrail3D {
    ParticleTrail3D {
        lifetime: 10.0,
        min_vertex_distance: 0.0,
        max_points: 16,
        width_start: 4.0,
        width_end: 2.0,
        alpha_start: 1.0,
        alpha_end: 0.0,
        width_over_trail: Some(ParticleCurve3D::from_keys(vec![
            ParticleCurveKey3D {
                time: 0.0,
                value: 0.5,
            },
            ParticleCurveKey3D {
                time: 0.5,
                value: 1.0,
            },
            ParticleCurveKey3D {
                time: 1.0,
                value: 2.0,
            },
        ])),
        color_over_trail: Some(ParticleGradient3D::from_keys(vec![
            ParticleGradientKey3D {
                time: 0.0,
                color: [1.0, 0.0, 0.0, 0.5],
            },
            ParticleGradientKey3D {
                time: 1.0,
                color: [0.0, 0.0, 1.0, 1.0],
            },
        ])),
        size_affects_width: true,
        ..ParticleTrail3D::default()
    }
}

#[test]
fn trail_parity_fields_are_serde_defaulted_and_validated_before_build() {
    // Defaults serialise exactly like the legacy trail: no parity keys appear.
    let trail = trail_config(8, 0.0);
    let json = serde_json::to_value(&trail).unwrap();
    for key in [
        "width_over_trail",
        "color_over_trail",
        "size_affects_width",
        "size_affects_lifetime",
        "inherit_particle_color",
    ] {
        assert!(json.get(key).is_none(), "default trail omits {key}");
    }
    assert_eq!(
        serde_json::from_value::<ParticleTrail3D>(json).unwrap(),
        trail
    );

    let parity: ParticleTrail3D = serde_json::from_str(
        r#"{
            "lifetime":10.0,"min_vertex_distance":0.0,"max_points":16,
            "width_start":4.0,"width_end":2.0,"alpha_start":1.0,"alpha_end":0.0,
            "width_over_trail":{"keys":[{"time":0.0,"value":0.5},{"time":1.0,"value":2.0}]},
            "color_over_trail":{"keys":[{"time":0.0,"color":[1.0,0.0,0.0,0.5]},{"time":1.0,"color":[0.0,0.0,1.0,1.0]}]},
            "size_affects_width":true,"size_affects_lifetime":true,
            "inherit_particle_color":false
        }"#,
    )
    .unwrap();
    assert!(parity.valid());
    let round_trip: ParticleTrail3D =
        serde_json::from_value(serde_json::to_value(&parity).unwrap()).unwrap();
    assert_eq!(round_trip, parity);
    // Unknown parity keys and wrong value types are serde errors.
    assert!(serde_json::from_str::<ParticleTrail3D>(r#"{"width_over_trail":7}"#).is_err());
    assert!(
        serde_json::from_str::<ParticleTrail3D>(r#"{"width_over_trail":{"bogus":1}}"#).is_err()
    );
    assert!(serde_json::from_str::<ParticleTrail3D>(r#"{"size_affects_width":1}"#).is_err());

    // Out-of-range curves deserialise but fail the same validation as the
    // emitter over-lifetime curves, and `build` rejects the descriptor.
    let out_of_range: ParticleTrail3D =
        serde_json::from_str(r#"{"width_over_trail":{"constant":17.0}}"#).unwrap();
    assert!(!out_of_range.valid());
    let mut invalid_emitter = trail_emitter(ParticleTrail3D {
        width_over_trail: Some(ParticleCurve3D::from_keys(vec![
            ParticleCurveKey3D {
                time: 0.5,
                value: 1.0,
            },
            ParticleCurveKey3D {
                time: 0.25,
                value: 1.0,
            },
        ])),
        ..trail_config(8, 0.0)
    });
    assert!(!invalid_emitter.valid());
    let mut scene = SceneGraph::new(1);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    invalid_emitter.trail = Some(ParticleTrail3D {
        color_over_trail: Some(ParticleGradient3D::constant([1.0, 1.0, 1.0, 1.5])),
        ..trail_config(8, 0.0)
    });
    scene.insert_component(owner, invalid_emitter).unwrap();
    assert!(ParticleSystem::build(&scene, 4).is_err());
}

#[test]
fn trail_curves_and_size_scaling_apply_to_live_snapshots() {
    let mut emitter = trail_emitter(parity_trail_config());
    emitter.lifetime = 1.0;
    emitter.size = 2.0;
    emitter.color = [0.8, 0.6, 0.4, 0.7];
    emitter.color_end = Some([0.2, 0.4, 0.6, 0.5]);
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    for _ in 0..3 {
        system.step(&scene, 0.1).unwrap();
    }
    let strips = system.trail_strips();
    assert_eq!(strips.len(), 1);
    let strip = &strips[0];
    assert_eq!(strip.points.len(), 4);
    // width = (width_end -> width_start) * width_over_trail(along) * particle.size
    // with along = 0, 1/3, 2/3, 1 and particle.size = 2.
    let widths: Vec<f32> = strip.points.iter().map(|point| point.width).collect();
    for (actual, expected) in widths.iter().zip([2.0_f32, 4.444_444_5, 8.888_889, 16.0]) {
        assert!((actual - expected).abs() < 1.0e-4, "{actual} vs {expected}");
    }
    // color = (color -> end_color at progress) * alpha ramp(along) * gradient(along).
    let expected_colors = [
        [0.8, 0.0, 0.0, 0.0],
        [0.493_333_32, 0.0, 0.14, 0.151_111_1],
        [0.226_666_67, 0.0, 0.293_333_32, 0.366_666_66],
        [0.0, 0.0, 0.46, 0.64],
    ];
    for (index, point) in strip.points.iter().enumerate() {
        for channel in 0..4 {
            let (actual, expected) = (point.color[channel], expected_colors[index][channel]);
            assert!(
                (actual - expected).abs() < 1.0e-4,
                "color[{channel}] at {index}: {actual} vs {expected}"
            );
        }
    }
    // The shared host projection still turns the curved strip into quads.
    let quads = particle_trail_strip_quads(strip, None, Mat4::IDENTITY, Vec2::new(100.0, 100.0));
    assert_eq!(quads.len(), 3);
}

#[test]
fn trail_size_affects_width_follows_size_over_lifetime() {
    let mut emitter = trail_emitter(ParticleTrail3D {
        lifetime: 10.0,
        min_vertex_distance: 0.0,
        max_points: 16,
        width_start: 4.0,
        width_end: 4.0,
        size_affects_width: true,
        ..ParticleTrail3D::default()
    });
    emitter.lifetime = 1.0;
    emitter.size = 2.0;
    emitter.size_over_lifetime = Some(ParticleCurve3D::from_keys(vec![
        ParticleCurveKey3D {
            time: 0.0,
            value: 0.5,
        },
        ParticleCurveKey3D {
            time: 1.0,
            value: 2.0,
        },
    ]));
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    for _ in 0..3 {
        system.step(&scene, 0.1).unwrap();
    }
    let particle = system.particles()[0];
    let strip = &system.trail_strips()[0];
    let progress = particle.age / particle.lifetime;
    let expected_size = 2.0 * (0.5 + 1.5 * progress);
    assert!((particle.size - expected_size).abs() < 1.0e-5);
    assert!(
        strip
            .points
            .iter()
            .all(|point| (point.width - 4.0 * particle.size).abs() < 1.0e-3),
        "every vertex uses the particle's current (over-lifetime) size"
    );
    assert!((strip.points[0].width - 7.6).abs() < 1.0e-2);
}

#[test]
fn trail_size_affects_lifetime_scales_the_retained_history() {
    // dt = 0.25 keeps every age exactly representable: with trail lifetime
    // 0.5 s and particle size 2.0 the scaled cap is 1.0 s.
    for (size_affects_lifetime, expected_points) in [(false, 3_usize), (true, 5)] {
        let mut emitter = trail_emitter(ParticleTrail3D {
            lifetime: 0.5,
            min_vertex_distance: 0.0,
            max_points: 16,
            width_start: 4.0,
            width_end: 0.0,
            size_affects_lifetime,
            ..ParticleTrail3D::default()
        });
        emitter.lifetime = 4.0;
        emitter.size = 2.0;
        let (scene, _, mut system) = module_scene([0.0; 3], emitter);
        for _ in 0..5 {
            system.step(&scene, 0.25).unwrap();
        }
        let strip = &system.trail_strips()[0];
        assert_eq!(
            strip.points.len(),
            expected_points,
            "size_affects_lifetime={size_affects_lifetime}"
        );
        assert_eq!(strip.points.last().unwrap().position[0], 1.25);
    }
}

#[test]
fn trail_inherit_particle_color_false_ignores_emitter_colour_gradients() {
    let make_emitter = |inherit: bool| {
        let mut emitter = trail_emitter(ParticleTrail3D {
            lifetime: 10.0,
            min_vertex_distance: 0.0,
            max_points: 16,
            width_start: 2.0,
            width_end: 2.0,
            alpha_start: 1.0,
            alpha_end: 1.0,
            inherit_particle_color: inherit,
            ..ParticleTrail3D::default()
        });
        emitter.color = [1.0, 0.0, 0.0, 1.0];
        emitter.color_over_lifetime = Some(ParticleGradient3D::from_keys(vec![
            ParticleGradientKey3D {
                time: 0.0,
                color: [1.0, 0.0, 0.0, 1.0],
            },
            ParticleGradientKey3D {
                time: 1.0,
                color: [0.0, 1.0, 0.0, 1.0],
            },
        ]));
        emitter
    };
    let (scene_neutral, _, mut neutral) = module_scene([0.0; 3], make_emitter(false));
    let (scene_inherited, _, mut inherited) = module_scene([0.0; 3], make_emitter(true));
    for _ in 0..3 {
        neutral.step(&scene_neutral, 0.1).unwrap();
        inherited.step(&scene_inherited, 0.1).unwrap();
    }
    for point in &neutral.trail_strips()[0].points {
        assert_eq!(point.color, [1.0, 1.0, 1.0, 1.0]);
    }
    // With inheritance the strip follows the current particle colour: the
    // red spawn colour multiplied by the emitter gradient at the current
    // progress.
    let particle = inherited.particles()[0];
    let progress = particle.age / particle.lifetime;
    let expected = [1.0 - progress, 0.0, 0.0, 1.0];
    for point in &inherited.trail_strips()[0].points {
        for channel in 0..4 {
            assert!(
                (point.color[channel] - expected[channel]).abs() < 1.0e-5,
                "color[{channel}] at progress {progress}: {:?} vs {expected:?}",
                point.color
            );
        }
    }
}

#[test]
fn trail_parity_config_is_captured_at_birth() {
    let mut emitter = trail_emitter(ParticleTrail3D {
        lifetime: 10.0,
        min_vertex_distance: 0.0,
        max_points: 16,
        width_start: 4.0,
        width_end: 4.0,
        width_over_trail: Some(ParticleCurve3D::constant(2.0)),
        color_over_trail: Some(ParticleGradient3D::constant([1.0, 0.0, 0.0, 1.0])),
        ..ParticleTrail3D::default()
    });
    emitter.color = [0.2, 0.8, 0.4, 1.0];
    let (scene, owner, mut system) = module_scene([0.0; 3], emitter.clone());
    system.step(&scene, 0.1).unwrap();
    let before = system.trail_strips()[0].clone();
    let head = before.points.last().unwrap();
    assert_eq!(head.width, 8.0, "4 px * width curve 2");
    assert_eq!(
        head.color,
        [0.2, 0.0, 0.0, 1.0],
        "particle colour * red gradient"
    );

    // Changing the emitter after birth only affects particles spawned later.
    let trail = emitter.trail.as_mut().unwrap();
    trail.width_over_trail = Some(ParticleCurve3D::constant(0.5));
    trail.color_over_trail = Some(ParticleGradient3D::constant([1.0, 1.0, 1.0, 1.0]));
    trail.inherit_particle_color = false;
    assert!(system.set_emitter(owner, emitter).unwrap());
    assert_eq!(system.trail_strips()[0], before, "captured config wins");

    assert_eq!(system.burst(&scene, owner, 1).unwrap(), 1);
    let strips = system.trail_strips();
    let fresh = strips.last().unwrap();
    assert_eq!(fresh.points.len(), 1);
    assert_eq!(fresh.points[0].width, 2.0, "4 px * new width curve 0.5");
    assert_eq!(fresh.points[0].color, [1.0, 1.0, 1.0, 1.0], "neutral white");
}
