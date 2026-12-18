//! Lights module coverage: serde defaults/validation, colour/alpha/size
//! derivation, oldest-first `max_lights`, per-emitter and global bounds, dead /
//! zero-alpha removal, prewarm, Local space, trails, triggers and legacy bit
//! parity.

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

fn light_module(
    color: [f32; 4],
    range: f32,
    intensity: f32,
    max_lights: u8,
    use_particle_color: bool,
    size_affects_range: bool,
    alpha_affects_intensity: bool,
) -> ParticleModule3D {
    ParticleModule3D::Lights {
        color,
        range,
        intensity,
        max_lights,
        use_particle_color,
        size_affects_range,
        alpha_affects_intensity,
    }
}

fn default_lights() -> ParticleModule3D {
    light_module([1.0; 4], 5.0, 1.0, 8, true, false, false)
}

fn emitter_with(modules: Vec<ParticleModule3D>) -> ParticleEmitter3D {
    let mut emitter = module_emitter(0.0, modules);
    emitter.initial_burst = 1;
    emitter
}

fn scene_with(emitter: ParticleEmitter3D) -> (SceneGraph, NodeId) {
    let mut scene = SceneGraph::new(2);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(owner, emitter).unwrap();
    (scene, owner)
}

fn two_emitter_scene(
    first: ParticleEmitter3D,
    second: ParticleEmitter3D,
) -> (SceneGraph, NodeId, NodeId) {
    let mut scene = SceneGraph::new(4);
    let first_owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(first_owner, first).unwrap();
    let second_owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(second_owner, second).unwrap();
    (scene, first_owner, second_owner)
}

#[test]
fn lights_serde_defaults_roundtrip_and_type_name() {
    let defaults: ParticleModule3D = serde_json::from_str(r#"{"type":"lights"}"#).unwrap();
    assert_eq!(
        defaults,
        light_module([1.0; 4], 5.0, 1.0, 8, true, false, false)
    );
    assert_eq!(defaults, default_lights());
    assert!(defaults.valid());
    assert_eq!(serde_json::to_value(&defaults).unwrap()["type"], "lights");
    let encoded = serde_json::to_string(&defaults).unwrap();
    assert!(encoded.contains(r#""type":"lights""#), "{encoded}");
    assert!(
        encoded.contains(r#""color":[1.0,1.0,1.0,1.0]"#),
        "{encoded}"
    );
    assert_eq!(
        serde_json::from_str::<ParticleModule3D>(&encoded).unwrap(),
        defaults
    );
    assert!(
        serde_json::from_str::<ParticleModule3D>(r#"{"type":"lights","bogus":1}"#).is_err(),
        "unknown fields are rejected"
    );

    let full: ParticleModule3D = serde_json::from_str(
        r#"{"type":"lights","color":[0.9,0.8,0.7,0.6],"range":8.0,"intensity":2.0,"max_lights":4,"use_particle_color":false,"size_affects_range":true,"alpha_affects_intensity":true}"#,
    )
    .unwrap();
    assert_eq!(
        full,
        light_module([0.9, 0.8, 0.7, 0.6], 8.0, 2.0, 4, false, true, true)
    );
    assert!(full.valid());
    let json = serde_json::to_string(&full).unwrap();
    assert_eq!(
        serde_json::from_str::<ParticleModule3D>(&json).unwrap(),
        full
    );

    let emitter = emitter_with(vec![full.clone()]);
    assert!(emitter.valid());
    let json = serde_json::to_string(&emitter).unwrap();
    assert!(json.contains(r#""type":"lights""#), "{json}");
    let restored: ParticleEmitter3D = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, emitter);

    // Missing optional fields take the documented defaults.
    let partial: ParticleModule3D =
        serde_json::from_str(r#"{"type":"lights","range":3.0,"max_lights":2}"#).unwrap();
    assert_eq!(
        partial,
        light_module([1.0; 4], 3.0, 1.0, 2, true, false, false)
    );
    assert!(partial.valid());
}

#[test]
fn lights_validation_bounds_and_build_rejection() {
    assert_eq!(ParticleModule3D::MAX_LIGHT_RANGE, 1_000.0);
    assert_eq!(ParticleModule3D::MAX_LIGHT_INTENSITY, 1_000.0);
    assert_eq!(ParticleModule3D::MAX_LIGHTS_PER_EMITTER, 64);

    let with = |color: [f32; 4], range: f32, intensity: f32, max_lights: u8| {
        light_module(color, range, intensity, max_lights, true, false, false)
    };
    assert!(with([0.0, 0.5, 1.0, 1.0], 0.0, 0.0, 1).valid());
    assert!(with([1.0; 4], 1_000.0, 1_000.0, 64).valid());

    let invalid = [
        with([-0.01, 0.0, 0.0, 1.0], 5.0, 1.0, 8),
        with([1.01, 0.0, 0.0, 1.0], 5.0, 1.0, 8),
        with([0.0, 0.0, 0.0, 2.0], 5.0, 1.0, 8),
        with([0.0, 0.0, f32::NAN, 1.0], 5.0, 1.0, 8),
        with([1.0; 4], -0.01, 1.0, 8),
        with([1.0; 4], 1_000.1, 1.0, 8),
        with([1.0; 4], f32::NAN, 1.0, 8),
        with([1.0; 4], f32::INFINITY, 1.0, 8),
        with([1.0; 4], 5.0, -0.01, 8),
        with([1.0; 4], 5.0, 1_000.1, 8),
        with([1.0; 4], 5.0, f32::NAN, 8),
        with([1.0; 4], 5.0, 1.0, 0),
        with([1.0; 4], 5.0, 1.0, 65),
    ];
    for module in invalid {
        assert!(
            !module.valid(),
            "invalid lights module accepted: {module:?}"
        );
        let emitter = emitter_with(vec![module]);
        assert!(!emitter.valid());
        let (scene, _) = scene_with(emitter);
        assert!(ParticleSystem::build(&scene, 8).is_err());
    }

    assert!(
        serde_json::from_str::<ParticleModule3D>(r#"{"type":"lights","max_lights":256}"#).is_err(),
        "max_lights is a u8"
    );
    let out_of_range: ParticleModule3D =
        serde_json::from_str(r#"{"type":"lights","range":1001.0}"#).unwrap();
    assert!(!out_of_range.valid());
}

#[test]
fn lights_defaults_derive_from_particle_and_expose_owner_fields() {
    let mut emitter = emitter_with(vec![default_lights()]);
    emitter.color = [0.8, 0.4, 0.2, 1.0];
    emitter.size = 2.0;
    let (scene, owner) = scene_with(emitter);
    let mut system = ParticleSystem::build(&scene, 4).unwrap();
    assert_eq!(system.len(), 1);
    let lights = system.particle_lights();
    assert_eq!(lights.len(), 1);
    let light = lights[0];
    assert_eq!(light.owner, owner);
    assert_eq!(light.emitter, system.emitters[0].id);
    assert_eq!(light.particle, 0);
    assert_eq!(light.position, [0.0; 3]);
    assert_eq!(light.position, system.particles()[0].position);
    assert_color(light.color, [0.8, 0.4, 0.2, 1.0], "default light colour");
    assert_close(light.intensity, 1.0, "default intensity");
    assert_close(light.range, 5.0, "default range");
    assert!(light.intensity.is_finite() && light.range.is_finite());

    // Recomputing after a step without moving the particle is stable.
    system.step(&scene, 0.5).unwrap();
    let stepped = system.particle_lights();
    assert_eq!(stepped.len(), 1);
    assert_eq!(stepped[0].owner, owner);
    assert_eq!(stepped[0].particle, 0);
    // progress = 0.125: alpha = 1 * (1 - 0.125) = 0.875.
    assert_close(stepped[0].color[3], 0.875, "faded alpha");
    assert_close(stepped[0].intensity, 1.0, "default intensity ignores alpha");
}

#[test]
fn lights_use_particle_color_false_uses_only_the_module_color() {
    let module = light_module([0.5, 0.25, 0.75, 0.5], 7.0, 3.0, 8, false, false, false);
    let mut emitter = emitter_with(vec![module]);
    emitter.color = [0.9, 0.8, 0.7, 0.6];
    emitter.size = 2.0;
    let (scene, _) = scene_with(emitter);
    let system = ParticleSystem::build(&scene, 4).unwrap();
    let light = system.particle_lights()[0];
    assert_color(light.color, [0.5, 0.25, 0.75, 0.5], "module colour only");
    assert_close(light.intensity, 3.0, "module intensity");
    assert_close(light.range, 7.0, "module range");
}

#[test]
fn lights_interpolate_host_visible_color_and_alpha_fade_with_progress() {
    let module = light_module([0.5, 1.0, 0.5, 0.5], 5.0, 2.0, 8, true, false, false);
    let mut emitter = emitter_with(vec![module]);
    emitter.lifetime = 2.0;
    emitter.color = [0.8, 0.4, 0.2, 1.0];
    emitter.color_end = Some([0.2, 0.6, 0.4, 0.4]);
    emitter.size = 2.0;
    emitter.size_end = Some(4.0);
    let (scene, _) = scene_with(emitter);
    let mut system = ParticleSystem::build(&scene, 4).unwrap();

    // progress = 0: visible colour is the spawn colour; alpha fade is 1.
    let light = system.particle_lights()[0];
    assert_color(light.color, [0.4, 0.4, 0.1, 0.5], "birth colour");
    assert_close(light.intensity, 2.0, "birth intensity");
    assert_close(light.range, 5.0, "birth range");

    // progress = 0.5: RGB lerps colour -> end_color, alpha is lerped then
    // multiplied by (1 - progress), exactly like the billboard renderers.
    system.step(&scene, 1.0).unwrap();
    let light = system.particle_lights()[0];
    let expected_rgb = [0.5, 0.5, 0.3];
    let expected_alpha = (1.0 + (0.4 - 1.0) * 0.5) * 0.5;
    assert_close(expected_alpha, 0.35, "test arithmetic");
    assert_color(
        light.color,
        [
            expected_rgb[0] * 0.5,
            expected_rgb[1] * 1.0,
            expected_rgb[2] * 0.5,
            expected_alpha * 0.5,
        ],
        "mid-life colour",
    );
    assert_close(light.intensity, 2.0, "alpha flag off");
    assert_close(light.range, 5.0, "size flag off");
}

#[test]
fn lights_alpha_affects_intensity_and_zero_alpha_is_skipped() {
    let module = light_module([1.0; 4], 5.0, 2.0, 8, true, false, true);
    let mut emitter = emitter_with(vec![module]);
    emitter.lifetime = 2.0;
    emitter.color = [1.0, 1.0, 1.0, 0.8];
    emitter.color_end = Some([1.0, 1.0, 1.0, 0.4]);
    let (scene, _) = scene_with(emitter);
    let mut system = ParticleSystem::build(&scene, 4).unwrap();
    let light = system.particle_lights()[0];
    assert_close(light.intensity, 1.6, "intensity * spawn alpha");
    assert_close(light.color[3], 0.8, "light alpha is the particle alpha");

    system.step(&scene, 1.0).unwrap();
    let light = system.particle_lights()[0];
    let visible_alpha = (0.8 + (0.4 - 0.8) * 0.5) * 0.5;
    assert_close(visible_alpha, 0.3, "test arithmetic");
    assert_close(light.intensity, 0.6, "intensity * faded alpha");
    assert_close(light.color[3], 0.3, "light alpha follows the fade");

    // With the flag off the same particle keeps the authored intensity.
    let mut plain = emitter_with(vec![default_lights()]);
    plain.lifetime = 2.0;
    plain.color = [1.0, 1.0, 1.0, 0.8];
    plain.color_end = Some([1.0, 1.0, 1.0, 0.4]);
    let (scene, _) = scene_with(plain);
    let mut system = ParticleSystem::build(&scene, 4).unwrap();
    system.step(&scene, 1.0).unwrap();
    assert_close(system.particle_lights()[0].intensity, 1.0, "alpha flag off");

    // Zero-alpha particles emit no light, regardless of the two alpha flags.
    for module in [
        default_lights(),
        light_module([1.0; 4], 5.0, 2.0, 8, false, false, false),
        light_module([1.0; 4], 5.0, 2.0, 8, true, false, true),
    ] {
        let mut emitter = emitter_with(vec![module]);
        emitter.color = [1.0, 1.0, 1.0, 0.0];
        let (scene, _) = scene_with(emitter);
        let mut system = ParticleSystem::build(&scene, 4).unwrap();
        assert_eq!(system.len(), 1, "the particle itself exists");
        assert!(
            system.particle_lights().is_empty(),
            "zero-alpha particles are skipped"
        );
        system.step(&scene, 0.5).unwrap();
        assert!(system.particle_lights().is_empty());
    }
}

#[test]
fn lights_size_affects_range() {
    let mut module = light_module([1.0; 4], 5.0, 1.0, 8, true, true, false);
    if let ParticleModule3D::Lights {
        size_affects_range, ..
    } = &mut module
    {
        assert!(*size_affects_range);
    }
    let mut emitter = emitter_with(vec![module]);
    emitter.lifetime = 2.0;
    emitter.size = 2.0;
    emitter.size_end = Some(4.0);
    let (scene, _) = scene_with(emitter);
    let mut system = ParticleSystem::build(&scene, 4).unwrap();
    assert_close(
        system.particle_lights()[0].range,
        10.0,
        "range * spawn size",
    );
    system.step(&scene, 1.0).unwrap();
    assert_close(
        system.particle_lights()[0].range,
        15.0,
        "range * interpolated size (2 -> 4 at progress 0.5 = 3)",
    );

    // The flag off keeps the authored range throughout.
    let mut emitter = emitter_with(vec![default_lights()]);
    emitter.lifetime = 2.0;
    emitter.size = 2.0;
    emitter.size_end = Some(4.0);
    let (scene, _) = scene_with(emitter);
    let mut system = ParticleSystem::build(&scene, 4).unwrap();
    system.step(&scene, 1.0).unwrap();
    assert_close(system.particle_lights()[0].range, 5.0, "size flag off");
}

#[test]
fn lights_max_lights_selects_oldest_and_promotes_after_death() {
    let mut emitter = emitter_with(vec![light_module(
        [1.0; 4], 5.0, 1.0, 2, true, false, false,
    )]);
    emitter.lifetime = 1.0;
    emitter.initial_burst = 3;
    let (scene, _) = scene_with(emitter);
    let system = ParticleSystem::build(&scene, 8).unwrap();
    assert_eq!(system.len(), 3);
    let lights = system.particle_lights();
    assert_eq!(lights.len(), 2, "max_lights bounds the emitter's lights");
    assert_eq!(
        lights
            .iter()
            .map(|light| light.particle)
            .collect::<Vec<_>>(),
        vec![0, 1],
        "oldest live particles win, in live-particle index order"
    );

    // A single-light emitter promotes the next oldest particle once the older
    // one expires and compaction shifts the survivor to index 0.
    let mut emitter = emitter_with(vec![light_module(
        [1.0; 4], 5.0, 1.0, 1, true, false, false,
    )]);
    emitter.lifetime = 1.0;
    let (mut scene, owner) = scene_with(emitter);
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    assert_eq!(system.particle_lights().len(), 1);
    assert_eq!(system.particle_lights()[0].particle, 0);

    system.step(&scene, 0.5).unwrap();
    let mut transform = scene.local(owner).unwrap();
    transform.translation = Vec3::new(5.0, 0.0, 0.0);
    scene.set_local(owner, transform).unwrap();
    assert_eq!(system.burst(&scene, owner, 1).unwrap(), 1);
    assert_eq!(system.len(), 2);
    assert_eq!(system.particles()[1].position, [5.0, 0.0, 0.0]);
    assert_eq!(system.particle_lights().len(), 1);
    assert_eq!(
        system.particle_lights()[0].particle,
        0,
        "the older particle still owns the only light slot"
    );

    system.step(&scene, 0.6).unwrap();
    assert_eq!(system.len(), 1, "the older particle expired");
    let lights = system.particle_lights();
    assert_eq!(lights.len(), 1);
    assert_eq!(
        lights[0].particle, 0,
        "compacted index of the promoted particle"
    );
    assert_eq!(lights[0].position, [5.0, 0.0, 0.0]);
    assert_eq!(lights[0].position, system.particles()[0].position);
}

#[test]
fn lights_max_lights_is_per_emitter_and_total_is_bounded() {
    // Per-emitter budget: two emitters with 3 particles each and max_lights 1
    // contribute one light apiece.
    let module = light_module([1.0; 4], 5.0, 1.0, 1, true, false, false);
    let mut first = emitter_with(vec![module.clone()]);
    first.initial_burst = 3;
    first.lifetime = 5.0;
    let mut second = emitter_with(vec![module]);
    second.initial_burst = 3;
    second.lifetime = 5.0;
    let (scene, first_owner, second_owner) = two_emitter_scene(first, second);
    let system = ParticleSystem::build(&scene, 16).unwrap();
    assert_eq!(system.len(), 6);
    let lights = system.particle_lights();
    assert_eq!(lights.len(), 2, "max_lights is a per-emitter budget");
    assert_eq!(lights[0].owner, first_owner);
    assert_eq!(lights[1].owner, second_owner);
    assert_eq!(lights[0].particle, 0);
    assert_eq!(lights[1].particle, 3);

    // Global cap: one emitter asks for up to 64 lights and has 70 particles.
    let mut emitter = emitter_with(vec![light_module(
        [1.0; 4], 5.0, 1.0, 64, true, false, false,
    )]);
    emitter.initial_burst = 70;
    emitter.lifetime = 5.0;
    let (scene, _) = scene_with(emitter);
    let system = ParticleSystem::build(&scene, 128).unwrap();
    assert_eq!(system.len(), 70);
    assert_eq!(MAX_PARTICLE_LIGHTS, 64);
    let lights = system.particle_lights();
    assert_eq!(lights.len(), MAX_PARTICLE_LIGHTS);
    assert_eq!(
        lights
            .iter()
            .map(|light| light.particle)
            .collect::<Vec<_>>(),
        (0..64).collect::<Vec<_>>()
    );

    // The global cap is applied in live-particle (emission) order across
    // emitters: 40 from the first, the next 24 from the second.
    let mut first = emitter_with(vec![light_module(
        [1.0; 4], 5.0, 1.0, 64, true, false, false,
    )]);
    first.initial_burst = 40;
    first.lifetime = 5.0;
    let mut second = first.clone();
    second.initial_burst = 40;
    let (scene, _, _) = two_emitter_scene(first, second);
    let system = ParticleSystem::build(&scene, 128).unwrap();
    assert_eq!(system.len(), 80);
    let lights = system.particle_lights();
    assert_eq!(lights.len(), MAX_PARTICLE_LIGHTS);
    assert_eq!(
        lights
            .iter()
            .map(|light| light.particle)
            .collect::<Vec<_>>(),
        (0..64).collect::<Vec<_>>()
    );
    assert_eq!(lights[39].emitter, 0);
    assert_eq!(lights[40].emitter, 1);
}

#[test]
fn lights_disappear_on_expiry_clear_emitter_and_trigger_kill() {
    let mut emitter = emitter_with(vec![default_lights()]);
    emitter.lifetime = 0.5;
    emitter.initial_burst = 2;
    let (scene, _) = scene_with(emitter);
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    assert_eq!(system.len(), 2);
    assert_eq!(system.particle_lights().len(), 2);
    system.step(&scene, 0.25).unwrap();
    assert_eq!(system.particle_lights().len(), 2);
    system.step(&scene, 0.3).unwrap();
    assert!(system.is_empty());
    assert!(
        system.particle_lights().is_empty(),
        "dead particles emit no lights"
    );

    // clear_emitter removes only that emitter's lights, keeping the other
    // emitter's entries aligned with the compacted particle list.
    let mut first = emitter_with(vec![default_lights()]);
    first.initial_burst = 2;
    first.lifetime = 20.0;
    let mut second = emitter_with(vec![default_lights()]);
    second.initial_burst = 2;
    second.lifetime = 20.0;
    let (scene, first_owner, second_owner) = two_emitter_scene(first, second);
    let mut system = ParticleSystem::build(&scene, 16).unwrap();
    assert_eq!(system.len(), 4);
    assert_eq!(system.particle_lights().len(), 4);
    assert!(system.clear_emitter(first_owner).unwrap());
    assert_eq!(system.len(), 2);
    let lights = system.particle_lights();
    assert_eq!(lights.len(), 2);
    assert!(lights.iter().all(|light| light.owner == second_owner));
    assert_eq!(
        lights
            .iter()
            .map(|light| light.particle)
            .collect::<Vec<_>>(),
        vec![0, 1]
    );

    system.clear();
    assert!(system.is_empty());
    assert!(system.particle_lights().is_empty());

    // A Trigger kill removes the particle: its light disappears after the same
    // step (the 0.125 s boundary case from the trigger tests).
    let mut killer = emitter_with(vec![
        default_lights(),
        ParticleModule3D::Trigger {
            shape: ParticleFieldShape3D::Sphere { radius: 1.0 },
            offset: [2.0, 0.0, 0.0],
            kill_on_enter: true,
            kill_on_exit: false,
            emit_on_enter: None,
            emit_on_exit: None,
            emit_count: 1,
            emit_max_depth: 1,
            emit_inherit_velocity: 0.0,
        },
    ]);
    killer.lifetime = 10.0;
    killer.speed = 4.0;
    killer.direction = Some([1.0, 0.0, 0.0]);
    killer.cone_angle = Some(0.0);
    let (scene, _) = scene_with(killer);
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    assert_eq!(system.particle_lights().len(), 1);
    system.step(&scene, 0.25).unwrap(); // x = 1.0, just outside
    assert_eq!(system.particle_lights().len(), 1);
    system.step(&scene, 0.125).unwrap(); // x = 1.5, inside -> Enter + kill
    assert!(system.is_empty());
    assert!(
        system.particle_lights().is_empty(),
        "killed particle's light is gone"
    );
}

#[test]
fn lights_work_after_prewarm_and_rerun_after_clear() {
    let mut emitter = emitter_with(vec![light_module(
        [1.0; 4], 5.0, 1.0, 3, true, false, false,
    )]);
    emitter.rate = 10.0;
    emitter.lifetime = 10.0;
    emitter.duration = 0.5;
    emitter.prewarm = true;
    let (scene, _) = scene_with(emitter);
    let mut system = ParticleSystem::build(&scene, 32).unwrap();
    assert!(system.len() > 3, "prewarm spawned particles");
    let lights = system.particle_lights();
    assert_eq!(lights.len(), 3, "max_lights caps the prewarmed light list");
    assert_eq!(
        lights
            .iter()
            .map(|light| light.particle)
            .collect::<Vec<_>>(),
        vec![0, 1, 2]
    );
    for (index, light) in lights.iter().enumerate() {
        assert_eq!(light.particle, index as u32);
        assert_eq!(light.position, system.particles()[index].position);
    }
    system.step(&scene, 0.1).unwrap();
    assert_eq!(system.particle_lights().len(), 3);

    // `clear` re-runs prewarm for a prewarm emitter, so the light list is
    // rebuilt for the freshly prewarmed particles.
    system.clear();
    assert!(system.len() > 3);
    assert_eq!(system.particle_lights().len(), 3);
    for light in system.particle_lights() {
        let particle = &system.particles()[light.particle as usize];
        assert_eq!(light.position, particle.position);
        assert!(light.position.iter().all(|value| value.is_finite()));
    }
}

#[test]
fn lights_follow_local_particles_and_ignore_trail_vertices() {
    let mut emitter = emitter_with(vec![default_lights()]);
    emitter.simulation_space = ParticleSimulationSpace3D::Local;
    emitter.lifetime = 5.0;
    emitter.speed = 1.0;
    emitter.direction = Some([1.0, 0.0, 0.0]);
    emitter.cone_angle = Some(0.0);
    emitter.trail = Some(ParticleTrail3D::default());
    let mut scene = SceneGraph::new(2);
    let owner = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::new(10.0, 0.0, 0.0),
                ..Transform::default()
            },
        )
        .unwrap();
    scene.insert_component(owner, emitter).unwrap();
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    assert_eq!(system.particle_lights().len(), 1);
    assert_eq!(system.particle_lights()[0].position, [10.0, 0.0, 0.0]);

    let mut transform = scene.local(owner).unwrap();
    transform.translation = Vec3::new(12.0, 1.0, 0.0);
    scene.set_local(owner, transform).unwrap();
    system.step(&scene, 0.25).unwrap();
    assert_eq!(
        system.particle_lights().len(),
        1,
        "one light per particle, not per trail vertex"
    );
    let light = system.particle_lights()[0];
    assert_close(light.position[0], 12.25, "Local follow + world velocity");
    assert_eq!(light.position[1], 1.0);
    assert_eq!(light.position[2], 0.0);
    assert_eq!(light.position, system.particles()[0].position);
    assert!(
        system.trail_strips()[0].points.len() > 1,
        "the particle really has a trail, and the light still counts once"
    );
}

#[test]
fn lights_only_and_mixed_modules_keep_legacy_particle_bits_and_rng() {
    let mut base = module_emitter(0.0, Vec::new());
    base.rate = 5.0;
    base.lifetime = 1.5;
    base.speed = 1.5;
    base.spread = 0.3;
    base.color = [0.8, 0.4, 0.2, 0.9];
    base.size = 2.0;
    base.color_jitter = 0.3;
    base.size_jitter = 0.2;
    base.direction = Some([0.6, 0.8, 0.0]);
    base.cone_angle = Some(0.5);
    base.initial_burst = 2;
    base.rotation_min = -0.5;
    base.rotation_max = 0.5;
    base.angular_velocity_min = -1.0;
    base.angular_velocity_max = 1.0;

    // A Lights-only module never changes Particle3D bits or the legacy stream.
    let mut lights_only = base.clone();
    lights_only.modules = vec![default_lights()];
    let (plain_scene, _) = scene_with(base.clone());
    let (lights_scene, _) = scene_with(lights_only);
    let mut plain = ParticleSystem::build(&plain_scene, 32).unwrap();
    let mut lit = ParticleSystem::build(&lights_scene, 32).unwrap();
    assert_eq!(plain.particles(), lit.particles());
    assert_eq!(
        lit.particle_lights().len(),
        2,
        "the activation burst is lit"
    );
    for _ in 0..20 {
        plain.step(&plain_scene, 0.05).unwrap();
        lit.step(&lights_scene, 0.05).unwrap();
        assert_eq!(plain.particles(), lit.particles());
        assert_eq!(plain.next_particle_random, lit.next_particle_random);
        assert_eq!(plain.next_sprite_random, lit.next_sprite_random);
        assert_eq!(plain.seed, lit.seed);
    }
    assert!(!lit.particle_lights().is_empty());

    // Mixed modules (ForceOverLifetime + CustomData + Lights) behave exactly
    // like the same emitter with only the force module.
    let force = ParticleModule3D::ForceOverLifetime {
        force: [0.5, 0.0, -0.25],
        randomized: false,
        space: ParticleModuleSpace3D::World,
    };
    let mut force_only = base.clone();
    force_only.modules = vec![force.clone()];
    let mut mixed = base;
    mixed.modules = vec![force, custom_data_module_like(), default_lights()];
    let (force_scene, _) = scene_with(force_only);
    let (mixed_scene, _) = scene_with(mixed);
    let mut force_system = ParticleSystem::build(&force_scene, 32).unwrap();
    let mut mixed_system = ParticleSystem::build(&mixed_scene, 32).unwrap();
    for _ in 0..15 {
        force_system.step(&force_scene, 0.05).unwrap();
        mixed_system.step(&mixed_scene, 0.05).unwrap();
        assert_eq!(force_system.particles(), mixed_system.particles());
        assert_eq!(
            force_system.next_particle_random,
            mixed_system.next_particle_random
        );
        assert_eq!(
            force_system.next_sprite_random,
            mixed_system.next_sprite_random
        );
        assert_eq!(force_system.seed, mixed_system.seed);
        assert_eq!(
            mixed_system.particle_lights().len(),
            mixed_system.len().min(8)
        );
        for light in mixed_system.particle_lights() {
            assert_eq!(
                light.position,
                mixed_system.particles()[light.particle as usize].position
            );
        }
        assert_eq!(mixed_system.custom_data().len(), mixed_system.len());
        assert!(mixed_system.particle_custom_data(0).is_some());
    }
}

fn custom_data_module_like() -> ParticleModule3D {
    ParticleModule3D::CustomData {
        vector0: [1.0, 2.0, 3.0, 4.0],
        vector1: [5.0, 6.0, 7.0, 8.0],
        vector2: [-1.0, 0.0, 0.5, -0.5],
        vector3: [0.0; 4],
    }
}
