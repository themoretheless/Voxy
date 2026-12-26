//! `LifetimeByEmitterSpeed` coverage: serde/validation, slow/fast linear
//! mapping and clamping, degenerate ranges, spawn-only application, multiple
//! module composition and lifetime bounds, stored-velocity/prewarm semantics
//! and legacy RNG/lifetime isolation.

use super::*;
use voxy_scene::Transform;

fn close(actual: f32, expected: f32, context: &str) {
    assert!(
        (actual - expected).abs() <= 1.0e-4,
        "{context}: expected {expected}, got {actual}"
    );
}

fn lifetime_module(speed_range: [f32; 2], lifetime_multiplier: [f32; 2]) -> ParticleModule3D {
    ParticleModule3D::LifetimeByEmitterSpeed {
        speed_range,
        lifetime_multiplier,
    }
}

fn configured_emitter(lifetime: f32, modules: Vec<ParticleModule3D>) -> ParticleEmitter3D {
    let mut emitter = module_emitter(0.0, modules);
    emitter.lifetime = lifetime;
    emitter.initial_burst = 0;
    emitter.rate = 0.0;
    emitter
}

fn shift(scene: &mut SceneGraph, owner: NodeId, delta: [f32; 3]) {
    let mut transform = scene.local(owner).unwrap();
    transform.translation += Vec3::from_array(delta);
    scene.set_local(owner, transform).unwrap();
}

fn scene_with(emitter: ParticleEmitter3D, capacity: usize) -> (SceneGraph, NodeId, ParticleSystem) {
    let mut scene = SceneGraph::new(2);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(owner, emitter).unwrap();
    let system = ParticleSystem::build(&scene, capacity).unwrap();
    (scene, owner, system)
}

/// Moves an idle emitter by `delta`, steps `dt` seconds so the step measures
/// `delta / effective_dt`, then bursts one particle, which reads that stored
/// velocity at spawn.
fn spawn_at_measured_speed(
    lifetime: f32,
    modules: Vec<ParticleModule3D>,
    delta: [f32; 3],
    dt: f32,
) -> Particle3D {
    let (mut scene, owner, mut system) = scene_with(configured_emitter(lifetime, modules), 4);
    if delta != [0.0; 3] {
        shift(&mut scene, owner, delta);
    }
    system.step(&scene, dt).unwrap();
    assert!(system.is_empty());
    assert_eq!(system.burst(&scene, owner, 1).unwrap(), 1);
    system.particles()[0]
}

#[test]
fn lifetime_by_emitter_speed_serde_defaults_type_name_and_validation_bounds() {
    let default: ParticleModule3D =
        serde_json::from_str(r#"{"type":"lifetime_by_emitter_speed"}"#).unwrap();
    assert_eq!(default, lifetime_module([0.0, 1.0], [1.0, 1.0]));
    assert!(default.valid());
    assert_eq!(
        serde_json::to_value(&default).unwrap()["type"],
        "lifetime_by_emitter_speed"
    );

    let configured: ParticleModule3D = serde_json::from_str(
        r#"{"type":"lifetime_by_emitter_speed","speed_range":[0.0,10000.0],"lifetime_multiplier":[0.0,16.0]}"#,
    )
    .unwrap();
    assert_eq!(configured, lifetime_module([0.0, 10_000.0], [0.0, 16.0]));
    assert!(configured.valid());
    let json = serde_json::to_string(&configured).unwrap();
    let restored: ParticleModule3D = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, configured);
    assert!(
        serde_json::from_str::<ParticleModule3D>(
            r#"{"type":"lifetime_by_emitter_speed","bogus":1}"#
        )
        .is_err()
    );

    // Degenerate ranges and both endpoints remain valid descriptors.
    for module in [
        lifetime_module([0.0, 0.0], [1.0, 1.0]),
        lifetime_module([5.0, 5.0], [0.0, 16.0]),
        lifetime_module([0.0, 10.0], [16.0, 0.0]),
        lifetime_module([10_000.0, 10_000.0], [0.0, 16.0]),
    ] {
        assert!(module.valid(), "{module:?}");
    }

    let invalid_ranges = [
        [-0.01, 1.0],
        [0.0, 10_000.1],
        [5.0, 4.0],
        [f32::NAN, 1.0],
        [0.0, f32::INFINITY],
    ];
    for range in invalid_ranges {
        let module = lifetime_module(range, [1.0, 1.0]);
        assert!(!module.valid(), "{range:?}");
    }
    let invalid_multipliers = [
        [-0.01, 1.0],
        [1.0, 16.01],
        [f32::NAN, 1.0],
        [1.0, f32::INFINITY],
    ];
    for multiplier in invalid_multipliers {
        let module = lifetime_module([0.0, 10.0], multiplier);
        assert!(!module.valid(), "{multiplier:?}");
    }

    // An emitter carrying an invalid module is rejected at build like every
    // other module descriptor.
    let mut emitter = configured_emitter(4.0, vec![lifetime_module([5.0, 4.0], [1.0, 1.0])]);
    assert!(!emitter.valid());
    let (scene, _) = {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, emitter.clone()).unwrap();
        (scene, owner)
    };
    assert!(ParticleSystem::build(&scene, 4).is_err());
    emitter.modules = vec![lifetime_module([0.0, 10.0], [1.0, 1.0])];
    assert!(emitter.valid());
}

#[test]
fn lifetime_by_emitter_speed_maps_slow_fast_and_clamps() {
    let modules = vec![lifetime_module([0.0, 10.0], [0.5, 2.0])];
    // speed 0 -> t=0 -> 4 * 0.5 = 2
    let rest = spawn_at_measured_speed(4.0, modules.clone(), [0.0; 3], 1.0);
    close(rest.lifetime, 2.0, "at rest");
    // speed 10 -> t=1 -> 4 * 2 = 8
    let fast = spawn_at_measured_speed(4.0, modules.clone(), [10.0, 0.0, 0.0], 1.0);
    close(fast.lifetime, 8.0, "fast endpoint");
    // speed 5 -> t=0.5 -> 4 * 1.25 = 5
    let middle = spawn_at_measured_speed(4.0, modules.clone(), [5.0, 0.0, 0.0], 1.0);
    close(middle.lifetime, 5.0, "midpoint");
    // Same speed via a different delta/dt pair.
    let dt_scaled = spawn_at_measured_speed(4.0, modules.clone(), [1.25, 0.0, 0.0], 0.25);
    close(dt_scaled.lifetime, 5.0, "delta / dt");
    // speed 20 clamps to the fast endpoint; speed 100 likewise.
    let over = spawn_at_measured_speed(4.0, modules.clone(), [20.0, 0.0, 0.0], 1.0);
    close(over.lifetime, 8.0, "above range clamps high");
    let far_over = spawn_at_measured_speed(4.0, modules.clone(), [100.0, 0.0, 0.0], 1.0);
    close(far_over.lifetime, 8.0, "far above range clamps high");

    // A speed below the range start clamps to the slow endpoint.
    let below = spawn_at_measured_speed(
        4.0,
        vec![lifetime_module([10.0, 20.0], [0.5, 2.0])],
        [5.0, 0.0, 0.0],
        1.0,
    );
    close(below.lifetime, 2.0, "below range clamps low");
    // And a non-trivial interpolation inside a non-zero-based range.
    let offset_range = spawn_at_measured_speed(
        4.0,
        vec![lifetime_module([10.0, 30.0], [1.0, 3.0])],
        [15.0, 0.0, 0.0],
        1.0,
    );
    close(offset_range.lifetime, 6.0, "offset range midpoint");

    // The measured velocity is `delta / effective_dt` (dt * simulation_speed),
    // matching the `InheritVelocity` measurement.
    let mut emitter = configured_emitter(4.0, modules);
    emitter.simulation_speed = 2.0;
    let (mut scene, owner, mut system) = scene_with(emitter, 4);
    shift(&mut scene, owner, [5.0, 0.0, 0.0]);
    system.step(&scene, 0.5).unwrap();
    assert!(system.is_empty());
    system.burst(&scene, owner, 1).unwrap();
    close(
        system.particles()[0].lifetime,
        5.0,
        "simulation_speed scales effective dt",
    );
}

#[test]
fn lifetime_by_emitter_speed_degenerate_range_matches_byspeed_semantics() {
    let modules = vec![lifetime_module([10.0, 10.0], [0.5, 2.0])];
    let below = spawn_at_measured_speed(4.0, modules.clone(), [5.0, 0.0, 0.0], 1.0);
    close(below.lifetime, 2.0, "below degenerate range");
    let at = spawn_at_measured_speed(4.0, modules.clone(), [10.0, 0.0, 0.0], 1.0);
    close(at.lifetime, 8.0, "at degenerate range");
    let above = spawn_at_measured_speed(4.0, modules.clone(), [20.0, 0.0, 0.0], 1.0);
    close(above.lifetime, 8.0, "above degenerate range");

    // [0, 0] at zero speed counts as `speed >= max` and takes the fast end,
    // exactly like a zero-width `speed_range` in the *BySpeed modules.
    let zero_range = vec![lifetime_module([0.0, 0.0], [0.5, 2.0])];
    let rest = spawn_at_measured_speed(4.0, zero_range.clone(), [0.0; 3], 1.0);
    close(rest.lifetime, 8.0, "zero range at zero speed");
    let moving = spawn_at_measured_speed(4.0, zero_range, [1.0, 0.0, 0.0], 1.0);
    close(moving.lifetime, 8.0, "zero range while moving");
}

#[test]
fn lifetime_by_emitter_speed_changes_only_new_particles_at_spawn() {
    let modules = vec![lifetime_module([0.0, 10.0], [1.0, 2.0])];
    let (mut scene, owner, mut system) = scene_with(configured_emitter(4.0, modules), 8);
    // First step measures zero speed; two particles then spawn at 4 s.
    system.step(&scene, 0.25).unwrap();
    assert_eq!(system.burst(&scene, owner, 2).unwrap(), 2);
    assert!(
        system
            .particles()
            .iter()
            .all(|particle| particle.lifetime == 4.0)
    );

    // Moving 5 units over the next 1 s step measures speed 5; old particles
    // tick alongside but keep the lifetime they were born with.
    shift(&mut scene, owner, [5.0, 0.0, 0.0]);
    system.step(&scene, 1.0).unwrap();
    assert!(
        system
            .particles()
            .iter()
            .all(|particle| particle.lifetime == 4.0),
        "existing particles keep their lifetime"
    );
    assert_eq!(system.burst(&scene, owner, 1).unwrap(), 1);
    let newborn = system.particles().last().unwrap();
    close(newborn.lifetime, 6.0, "newborn at speed 5");
    assert_eq!(newborn.age, 0.0);
    assert!(
        system.particles()[..2]
            .iter()
            .all(|particle| particle.lifetime == 4.0)
    );

    // Adding the module later does not rewrite existing lifetimes either.
    let (mut plain_scene, plain_owner, mut plain) =
        scene_with(configured_emitter(4.0, Vec::new()), 4);
    plain.step(&plain_scene, 0.25).unwrap();
    plain.burst(&plain_scene, plain_owner, 1).unwrap();
    assert_eq!(plain.particles()[0].lifetime, 4.0);
    plain
        .set_emitter(
            plain_owner,
            configured_emitter(4.0, vec![lifetime_module([0.0, 10.0], [0.5, 2.0])]),
        )
        .unwrap();
    shift(&mut plain_scene, plain_owner, [10.0, 0.0, 0.0]);
    plain.step(&plain_scene, 1.0).unwrap();
    assert_eq!(plain.particles()[0].lifetime, 4.0);
}

#[test]
fn lifetime_by_emitter_speed_composes_modules_and_clamps_the_spawn_lifetime() {
    let doubled = spawn_at_measured_speed(
        4.0,
        vec![
            lifetime_module([0.0, 10.0], [0.5, 2.0]),
            lifetime_module([0.0, 10.0], [0.5, 2.0]),
        ],
        [0.0; 3],
        1.0,
    );
    close(
        doubled.lifetime,
        1.0,
        "two modules compose multiplicatively",
    );

    let maximum = spawn_at_measured_speed(
        60.0,
        vec![lifetime_module([0.0, 10.0], [16.0, 16.0])],
        [0.0; 3],
        1.0,
    );
    assert_eq!(maximum.lifetime, 960.0);

    let stacked = spawn_at_measured_speed(
        60.0,
        vec![
            lifetime_module([0.0, 10.0], [16.0, 16.0]),
            lifetime_module([0.0, 10.0], [16.0, 16.0]),
        ],
        [0.0; 3],
        1.0,
    );
    assert_eq!(stacked.lifetime, 960.0, "stacked multipliers stay bounded");
    assert!(stacked.lifetime.is_finite());

    let zero_multiplier = spawn_at_measured_speed(
        4.0,
        vec![lifetime_module([0.0, 10.0], [0.0, 0.0])],
        [0.0; 3],
        1.0,
    );
    assert_eq!(
        zero_multiplier.lifetime,
        ParticleEmitter3D::MIN_LIFETIME,
        "zero multiplier clamps to the minimum lifetime"
    );
    let tiny = spawn_at_measured_speed(
        0.01,
        vec![lifetime_module([0.0, 10.0], [0.5, 0.5])],
        [0.0; 3],
        1.0,
    );
    assert_eq!(tiny.lifetime, ParticleEmitter3D::MIN_LIFETIME);
    for lifetime in [maximum.lifetime, stacked.lifetime, zero_multiplier.lifetime] {
        assert!(lifetime.is_finite());
        assert!(lifetime >= ParticleEmitter3D::MIN_LIFETIME);
        assert!(lifetime <= 960.0);
    }
}

#[test]
fn lifetime_by_emitter_speed_prewarm_uses_zero_measured_speed_and_new_spawns_use_live_speed() {
    let mut emitter = configured_emitter(4.0, vec![lifetime_module([0.0, 10.0], [0.5, 2.0])]);
    emitter.rate = 2.0;
    emitter.duration = 1.0;
    emitter.prewarm = true;
    let (mut scene, owner, mut system) = scene_with(emitter, 32);
    assert!(!system.is_empty());
    assert!(
        system
            .particles()
            .iter()
            .all(|particle| (particle.lifetime - 2.0).abs() <= 1.0e-4),
        "prewarm holds the emitter still and measures zero speed"
    );
    let prewarmed_count = system.len();

    // Moving the emitter makes the next step measure 10; newly spawned
    // particles use the fast end while prewarmed particles keep 2 s.
    shift(&mut scene, owner, [10.0, 0.0, 0.0]);
    system.step(&scene, 1.0).unwrap();
    assert!(system.len() > prewarmed_count);
    let fast = system
        .particles()
        .iter()
        .filter(|particle| (particle.lifetime - 8.0).abs() <= 1.0e-4)
        .count();
    let slow = system
        .particles()
        .iter()
        .filter(|particle| (particle.lifetime - 2.0).abs() <= 1.0e-4)
        .count();
    assert!(fast > 0, "new spawns at measured speed 10 use multiplier 2");
    assert_eq!(slow + fast, system.len());
    assert!(slow > 0, "prewarm particles keep their 2 s lifetime");
}

#[test]
fn lifetime_by_emitter_speed_absent_or_neutral_keeps_legacy_rng_identity() {
    let mut template = module_emitter(0.0, Vec::new());
    template.rate = 20.0;
    template.lifetime = 3.0;
    template.speed = 1.5;
    template.spread = 0.4;
    template.gravity = -2.0;
    template.color_jitter = 0.6;
    template.size_jitter = 0.5;
    template.size = 1.5;
    template.shape = ParticleShape3D::Sphere { radius: 0.25 };
    template.direction = Some([0.0, 1.0, 0.0]);
    template.cone_angle = Some(20.0);
    template.rotation_min = -1.0;
    template.rotation_max = 1.0;
    template.angular_velocity_min = -2.0;
    template.angular_velocity_max = 2.0;
    template.initial_burst = 3;

    let build = |modules: Vec<ParticleModule3D>| {
        let mut emitter = template.clone();
        emitter.modules = modules;
        scene_with(emitter, 128)
    };

    let (mut legacy_scene, legacy_owner, mut legacy) = build(Vec::new());
    let (mut neutral_scene, neutral_owner, mut neutral) =
        build(vec![lifetime_module([0.0, 10.0], [1.0, 1.0])]);

    // No module: every particle has exactly the authored lifetime.
    assert!(
        legacy
            .particles()
            .iter()
            .all(|particle| particle.lifetime == 3.0)
    );
    for step in 0..12 {
        if step == 3 {
            shift(&mut legacy_scene, legacy_owner, [1.0, 0.0, 0.0]);
            shift(&mut neutral_scene, neutral_owner, [1.0, 0.0, 0.0]);
        }
        if step == 7 {
            shift(&mut legacy_scene, legacy_owner, [2.0, 0.0, 0.0]);
            shift(&mut neutral_scene, neutral_owner, [2.0, 0.0, 0.0]);
        }
        legacy.step(&legacy_scene, 0.05).unwrap();
        neutral.step(&neutral_scene, 0.05).unwrap();
        assert_eq!(
            legacy.particles(),
            neutral.particles(),
            "neutral module must not consume legacy RNG or alter lifetimes"
        );
    }
    assert!(legacy.len() > 3);
    assert!(
        legacy
            .particles()
            .iter()
            .all(|particle| particle.lifetime == 3.0)
    );
    assert!(
        neutral
            .particles()
            .iter()
            .all(|particle| particle.lifetime == 3.0)
    );
    // Randomised fields (jitter, rotation, spawn offsets) are identical, so the
    // legacy RNG stream has not moved by a single draw.
    assert_eq!(
        legacy.burst(&legacy_scene, legacy_owner, 4).unwrap(),
        neutral.burst(&neutral_scene, neutral_owner, 4).unwrap()
    );
    assert_eq!(legacy.particles(), neutral.particles());
}

#[test]
fn lifetime_by_emitter_speed_multiplier_only_changes_lifetime_and_not_the_spawn_stream() {
    let mut template = module_emitter(0.0, Vec::new());
    template.rate = 20.0;
    template.speed = 1.0;
    template.color_jitter = 0.5;
    template.size_jitter = 0.5;
    template.initial_burst = 2;

    let build = |modules: Vec<ParticleModule3D>| {
        let mut emitter = template.clone();
        emitter.lifetime = 3.0;
        emitter.modules = modules;
        scene_with(emitter, 64)
    };
    let (plain_scene, plain_owner, mut plain) = build(Vec::new());
    let (scaled_scene, scaled_owner, mut scaled) =
        build(vec![lifetime_module([0.0, 10.0], [0.5, 1.5])]);
    plain.step(&plain_scene, 0.05).unwrap();
    scaled.step(&scaled_scene, 0.05).unwrap();
    assert_eq!(plain.particles().len(), scaled.particles().len());
    for (left, right) in plain.particles().iter().zip(scaled.particles().iter()) {
        assert_eq!(left.position, right.position);
        assert_eq!(left.velocity, right.velocity);
        assert_eq!(left.color, right.color);
        assert_eq!(left.size, right.size);
        assert_eq!(left.rotation, right.rotation);
        assert_eq!(left.lifetime, 3.0);
        assert_eq!(right.lifetime, 1.5);
    }
    // A later burst keeps the same legacy RNG stream too.
    let plain_burst = plain.burst(&plain_scene, plain_owner, 2).unwrap();
    let scaled_burst = scaled.burst(&scaled_scene, scaled_owner, 2).unwrap();
    assert_eq!(plain_burst, scaled_burst);
    let plain_tail = &plain.particles()[plain.particles().len() - 2..];
    let scaled_tail = &scaled.particles()[scaled.particles().len() - 2..];
    for (left, right) in plain_tail.iter().zip(scaled_tail.iter()) {
        assert_eq!(left.position, right.position);
        assert_eq!(left.color, right.color);
        assert_eq!(left.size, right.size);
    }
}

#[test]
fn lifetime_by_emitter_speed_does_not_consume_random_numbers() {
    // A neutral module is compared against no module above; this test also
    // proves a non-neutral module keeps the legacy random draws identical for
    // the spawn-time fields while only lifetimes differ. The rate stream stays
    // on the same legacy RNG; differing lifetimes may change when particles
    // expire but not which random values the next spawn consumes.
    let mut template = module_emitter(0.0, Vec::new());
    template.rate = 16.0;
    template.lifetime = 2.0;
    template.speed = 2.0;
    template.spread = 0.6;
    template.color_jitter = 0.5;
    template.size_jitter = 0.5;
    template.initial_burst = 2;
    let mut plain_emitter = template.clone();
    let mut scaled_emitter = template;
    scaled_emitter.modules = vec![lifetime_module([0.0, 10.0], [1.0, 2.0])];
    let (plain_scene, _, mut plain) = scene_with(plain_emitter.clone(), 64);
    let (scaled_scene, _, mut scaled) = scene_with(scaled_emitter, 64);
    plain_emitter.modules.clear();
    for _ in 0..5 {
        plain.step(&plain_scene, 0.05).unwrap();
        scaled.step(&scaled_scene, 0.05).unwrap();
    }
    assert_eq!(plain.len(), scaled.len());
    for (left, right) in plain.particles().iter().zip(scaled.particles().iter()) {
        assert_eq!(left.position, right.position);
        assert_eq!(left.velocity, right.velocity);
        assert_eq!(left.color, right.color);
        assert_eq!(left.size, right.size);
        assert_eq!(left.rotation, right.rotation);
    }
}
