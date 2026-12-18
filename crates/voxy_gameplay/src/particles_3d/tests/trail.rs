use super::*;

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
