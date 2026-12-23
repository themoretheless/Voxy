use super::*;
use voxy_scene::Transform;

fn lifecycle_emitter(rate: f32) -> ParticleEmitter3D {
    ParticleEmitter3D {
        rate,
        lifetime: 5.0,
        speed: 0.0,
        gravity: 0.0,
        size: 1.0,
        ..ParticleEmitter3D::default()
    }
}

fn lifecycle_scene(emitter: ParticleEmitter3D) -> (SceneGraph, NodeId) {
    lifecycle_scene_at(emitter, [0.0; 3])
}

fn lifecycle_scene_at(emitter: ParticleEmitter3D, translation: [f32; 3]) -> (SceneGraph, NodeId) {
    let mut scene = SceneGraph::new(1);
    let owner = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::from_array(translation),
                ..Transform::default()
            },
        )
        .unwrap();
    scene.insert_component(owner, emitter).unwrap();
    (scene, owner)
}

fn burst(time: f32, count: u32, cycles: u32, interval: f32) -> ParticleBurst3D {
    ParticleBurst3D {
        time,
        count,
        cycles,
        interval,
    }
}

fn shift(scene: &mut SceneGraph, owner: NodeId, delta: Vec3) {
    let mut transform = scene.local(owner).unwrap();
    transform.translation += delta;
    scene.set_local(owner, transform).unwrap();
}

fn hash_f32(state: &mut u64, value: f32) {
    *state ^= u64::from(value.to_bits());
    *state = state.wrapping_mul(0x100_0000_01b3);
}

fn sample_shape(shape: ParticleShape3D, count: usize) -> Vec<Vec3> {
    let mut emitter = lifecycle_emitter(0.0);
    emitter.shape = shape;
    emitter.lifetime = 30.0;
    let (scene, owner) = lifecycle_scene(emitter);
    let mut system = ParticleSystem::build(&scene, count).unwrap();
    assert_eq!(system.burst(&scene, owner, count).unwrap(), count);
    system
        .particles()
        .iter()
        .map(|particle| Vec3::from_array(particle.position))
        .collect()
}

fn hash_lifecycle_run(scene: &SceneGraph, system: &mut ParticleSystem) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for step in 0..40 {
        system.step(scene, 0.07).unwrap();
        hash_f32(&mut hash, step as f32);
        for particle in system.particles() {
            for value in particle.position {
                hash_f32(&mut hash, value);
            }
            for value in particle.velocity {
                hash_f32(&mut hash, value);
            }
            hash_f32(&mut hash, particle.age);
            hash_f32(&mut hash, particle.lifetime);
            for value in particle.color {
                hash_f32(&mut hash, value);
            }
            for value in particle.end_color {
                hash_f32(&mut hash, value);
            }
            hash_f32(&mut hash, particle.size);
            hash_f32(&mut hash, particle.end_size);
            hash_f32(&mut hash, particle.damping);
            hash_f32(&mut hash, particle.rotation);
            hash_f32(&mut hash, particle.angular_velocity);
        }
    }
    hash
}

#[test]
fn legacy_lifecycle_defaults_keep_serde_and_rng_stream() {
    let legacy: ParticleEmitter3D = serde_json::from_str(
        r#"{
            "rate":17.0,"lifetime":1.3,"speed":3.0,"spread":0.4,"gravity":-2.0,
            "color":[0.9,0.6,0.3,1.0],"size":2.5,
            "color_end":[0.2,0.3,0.8,0.5],"size_end":0.5,
            "shape":{"type":"sphere","radius":1.5},
            "direction":[0.2,1.0,0.3],"cone_angle":30.0,"enabled":true,
            "initial_burst":5,"damping":0.5,"color_jitter":0.3,"size_jitter":0.4,
            "rotation_min":-0.4,"rotation_max":0.6,
            "angular_velocity_min":-1.0,"angular_velocity_max":2.0
        }"#,
    )
    .unwrap();
    assert_eq!(legacy.duration, 0.0);
    assert!(legacy.looping);
    assert_eq!(legacy.start_delay, 0.0);
    assert_eq!(legacy.rate_over_distance, 0.0);
    assert!(legacy.bursts.is_empty());
    assert!(legacy.valid());
    let value = serde_json::to_value(&legacy).unwrap();
    for key in [
        "duration",
        "looping",
        "start_delay",
        "rate_over_distance",
        "bursts",
    ] {
        assert!(
            value.get(key).is_none(),
            "{key} must stay absent at defaults"
        );
    }
    assert_eq!(
        serde_json::from_value::<ParticleEmitter3D>(value.clone()).unwrap(),
        legacy
    );
    assert!(ParticleEmitter3D::default().valid());

    // Compare against explicit pre-lifecycle defaults rather than a fixed
    // float-bit hash so last-ULP differences in OS libm functions (for example
    // Windows UCRT) do not change the expected constant, while any change to
    // serde defaults or the RNG draw sequence still changes the hash.
    let mut explicit_value = value;
    let object = explicit_value.as_object_mut().unwrap();
    object.insert("duration".into(), serde_json::json!(0.0));
    object.insert("looping".into(), serde_json::json!(true));
    object.insert("start_delay".into(), serde_json::json!(0.0));
    object.insert("rate_over_distance".into(), serde_json::json!(0.0));
    object.insert("bursts".into(), serde_json::json!([]));
    let explicit: ParticleEmitter3D = serde_json::from_value(explicit_value).unwrap();

    let (scene, _) = lifecycle_scene_at(legacy, [1.5, -0.25, 4.0]);
    let mut system = ParticleSystem::build(&scene, 512).unwrap();
    let (explicit_scene, _) = lifecycle_scene_at(explicit, [1.5, -0.25, 4.0]);
    let mut explicit_system = ParticleSystem::build(&explicit_scene, 512).unwrap();

    let hash = hash_lifecycle_run(&scene, &mut system);
    let explicit_hash = hash_lifecycle_run(&explicit_scene, &mut explicit_system);
    assert_eq!(system.len(), 21);
    assert_eq!(explicit_system.len(), 21);
    assert_eq!(
        hash, explicit_hash,
        "legacy lifecycle defaults must keep the pre-lifecycle RNG stream"
    );
}

#[test]
fn finite_duration_stops_without_loop_and_loop_restarts() {
    let mut emitter = lifecycle_emitter(8.0);
    emitter.duration = 0.375;
    emitter.looping = false;
    let (scene, _) = lifecycle_scene(emitter);
    let mut system = ParticleSystem::build(&scene, 64).unwrap();
    for expected in 1..=3 {
        system.step(&scene, 0.125).unwrap();
        assert_eq!(system.len(), expected);
    }
    for _ in 0..5 {
        system.step(&scene, 0.125).unwrap();
    }
    assert_eq!(
        system.len(),
        3,
        "non-looping emission stopped after duration"
    );

    let mut looping = lifecycle_emitter(8.0);
    looping.duration = 0.375;
    looping.looping = true;
    let (scene, _) = lifecycle_scene(looping);
    let mut system = ParticleSystem::build(&scene, 64).unwrap();
    for expected in 1..=9 {
        system.step(&scene, 0.125).unwrap();
        assert_eq!(system.len(), expected, "looping restarts every cycle");
    }
}

#[test]
fn start_delay_waits_and_reapplies_each_loop() {
    let mut delayed = lifecycle_emitter(8.0);
    delayed.start_delay = 0.25;
    let (scene, _) = lifecycle_scene(delayed);
    let mut system = ParticleSystem::build(&scene, 64).unwrap();
    system.step(&scene, 0.125).unwrap();
    assert!(system.is_empty());
    system.step(&scene, 0.125).unwrap();
    assert!(
        system.is_empty(),
        "window opens only at the end of this step"
    );
    system.step(&scene, 0.125).unwrap();
    assert_eq!(system.len(), 1);
    system.step(&scene, 0.125).unwrap();
    assert_eq!(system.len(), 2);

    let mut looping = lifecycle_emitter(8.0);
    looping.start_delay = 0.125;
    looping.duration = 0.25;
    looping.looping = true;
    let (scene, _) = lifecycle_scene(looping);
    let mut system = ParticleSystem::build(&scene, 64).unwrap();
    let mut counts = Vec::new();
    for _ in 0..7 {
        system.step(&scene, 0.125).unwrap();
        counts.push(system.len());
    }
    assert_eq!(counts, vec![0, 1, 2, 2, 3, 4, 4]);
}

#[test]
fn rate_over_distance_spawns_by_world_distance() {
    let mut emitter = lifecycle_emitter(0.0);
    emitter.rate_over_distance = 4.0;
    let (mut scene, owner) = lifecycle_scene(emitter);
    let mut system = ParticleSystem::build(&scene, 64).unwrap();
    system.step(&scene, 0.125).unwrap();
    assert!(system.is_empty(), "no distance travelled yet");

    shift(&mut scene, owner, Vec3::new(0.5, 0.0, 0.0));
    system.step(&scene, 0.125).unwrap();
    assert_eq!(system.len(), 2, "0.5 world units * 4 particles per unit");
    system.step(&scene, 0.125).unwrap();
    assert_eq!(system.len(), 2, "stationary emitter emits nothing extra");

    shift(&mut scene, owner, Vec3::new(0.125, 0.0, 0.0));
    system.step(&scene, 0.125).unwrap();
    assert_eq!(system.len(), 2, "fractional distance is carried");
    shift(&mut scene, owner, Vec3::new(0.125, 0.0, 0.0));
    system.step(&scene, 0.125).unwrap();
    assert_eq!(system.len(), 3, "fractional carry completes one particle");

    shift(&mut scene, owner, Vec3::new(1.0, 0.0, 0.0));
    system.step(&scene, 0.125).unwrap();
    assert_eq!(system.len(), 7);

    assert!(system.set_enabled(owner, false).unwrap());
    shift(&mut scene, owner, Vec3::new(1.0, 0.0, 0.0));
    system.step(&scene, 0.125).unwrap();
    assert_eq!(
        system.len(),
        7,
        "disabled emitter does not emit on distance"
    );
    assert!(system.set_enabled(owner, true).unwrap());
    system.step(&scene, 0.125).unwrap();
    assert_eq!(system.len(), 7, "movement while disabled is not backlogged");
    shift(&mut scene, owner, Vec3::new(0.25, 0.0, 0.0));
    system.step(&scene, 0.125).unwrap();
    assert_eq!(system.len(), 8);
    shift(&mut scene, owner, Vec3::new(0.25, 0.0, 0.0));
    system.step(&scene, 0.0).unwrap();
    assert_eq!(system.len(), 9, "distance emission also runs for a zero dt");
}

#[test]
fn rate_over_distance_respects_the_emission_window() {
    let mut emitter = lifecycle_emitter(0.0);
    emitter.rate_over_distance = 4.0;
    emitter.duration = 0.25;
    emitter.looping = false;
    let (mut scene, owner) = lifecycle_scene(emitter);
    let mut system = ParticleSystem::build(&scene, 32).unwrap();
    system.step(&scene, 0.125).unwrap();
    system.step(&scene, 0.125).unwrap();
    shift(&mut scene, owner, Vec3::new(0.5, 0.0, 0.0));
    system.step(&scene, 0.125).unwrap();
    assert!(
        system.is_empty(),
        "distance emission stops with the finite window"
    );
}

#[test]
fn timed_bursts_fire_at_cycle_times_and_repeat() {
    let mut emitter = lifecycle_emitter(0.0);
    emitter.duration = 1.0;
    emitter.looping = true;
    emitter.bursts = vec![burst(0.25, 2, 1, 0.0)];
    let (scene, _) = lifecycle_scene(emitter);
    let mut system = ParticleSystem::build(&scene, 64).unwrap();
    system.step(&scene, 0.125).unwrap();
    assert!(system.is_empty());
    system.step(&scene, 0.125).unwrap();
    assert_eq!(system.len(), 2, "burst fires when the clock reaches 0.25");
    for _ in 0..6 {
        system.step(&scene, 0.125).unwrap();
    }
    assert_eq!(system.len(), 2);
    system.step(&scene, 0.125).unwrap();
    system.step(&scene, 0.125).unwrap();
    assert_eq!(
        system.len(),
        4,
        "looping replays the burst in the next cycle"
    );

    let mut interval = lifecycle_emitter(0.0);
    interval.duration = 1.0;
    interval.looping = false;
    interval.bursts = vec![burst(0.125, 1, 3, 0.25)];
    let (scene, _) = lifecycle_scene(interval);
    let mut system = ParticleSystem::build(&scene, 64).unwrap();
    let mut counts = Vec::new();
    for _ in 0..8 {
        system.step(&scene, 0.125).unwrap();
        counts.push(system.len());
    }
    assert_eq!(counts, vec![1, 1, 2, 2, 3, 3, 3, 3]);

    let mut catch_up = lifecycle_emitter(0.0);
    catch_up.duration = 1.0;
    catch_up.looping = false;
    catch_up.bursts = vec![burst(0.125, 1, 3, 0.25)];
    let (scene, _) = lifecycle_scene(catch_up);
    let mut system = ParticleSystem::build(&scene, 64).unwrap();
    system.step(&scene, 0.5).unwrap();
    assert_eq!(system.len(), 2, "one large step catches up two firings");
    system.step(&scene, 0.5).unwrap();
    assert_eq!(system.len(), 3);

    let mut zero_time = lifecycle_emitter(0.0);
    zero_time.bursts = vec![burst(0.0, 1, 3, 0.0)];
    let (scene, _) = lifecycle_scene(zero_time);
    let mut system = ParticleSystem::build(&scene, 16).unwrap();
    system.step(&scene, 0.125).unwrap();
    assert_eq!(
        system.len(),
        3,
        "time zero fires cycles at the window start"
    );
    system.step(&scene, 0.125).unwrap();
    assert_eq!(system.len(), 3, "the time-zero burst only fires once");
}

#[test]
fn lifecycle_validation_and_burst_bounds_are_enforced() {
    let mut emitter = lifecycle_emitter(0.0);
    assert!(emitter.valid());
    for (duration, expected) in [
        (0.0, true),
        (0.01, true),
        (3600.0, true),
        (0.009, false),
        (-0.1, false),
        (3600.5, false),
        (f32::NAN, false),
    ] {
        emitter.duration = duration;
        assert_eq!(emitter.valid(), expected, "duration {duration}");
    }
    emitter.duration = 1.0;
    for (delay, expected) in [
        (0.0, true),
        (3600.0, true),
        (-0.1, false),
        (3600.5, false),
        (f32::INFINITY, false),
    ] {
        emitter.start_delay = delay;
        assert_eq!(emitter.valid(), expected, "start_delay {delay}");
    }
    emitter.start_delay = 0.0;
    for (rate, expected) in [
        (0.0, true),
        (1000.0, true),
        (-0.1, false),
        (1000.5, false),
        (f32::NAN, false),
    ] {
        emitter.rate_over_distance = rate;
        assert_eq!(emitter.valid(), expected, "rate_over_distance {rate}");
    }
    emitter.rate_over_distance = 0.0;

    let mut rule = burst(0.5, 2, 2, 0.25);
    assert!(rule.valid());
    rule.time = 3601.0;
    assert!(!rule.valid());
    rule.time = 0.5;
    rule.interval = -0.1;
    assert!(!rule.valid());
    rule.interval = 0.0;
    rule.count = 0;
    assert!(!rule.valid());
    rule.count = 4097;
    assert!(!rule.valid());
    rule.count = 1;
    rule.cycles = 0;
    assert!(!rule.valid());
    rule.cycles = 65;
    assert!(!rule.valid());
    rule.cycles = 1;
    rule.time = f32::NAN;
    assert!(!rule.valid());
    assert!(burst(3600.0, 4096, 64, 3600.0).valid());

    emitter.bursts = vec![burst(0.0, 1, 1, 0.0); ParticleEmitter3D::MAX_BURSTS];
    assert!(emitter.valid());
    emitter.bursts.push(burst(0.0, 1, 1, 0.0));
    assert!(!emitter.valid());

    let parsed: ParticleEmitter3D = serde_json::from_str(
        r#"{
            "rate":1.0,"lifetime":2.0,"speed":0.0,
            "duration":1.5,"looping":false,"start_delay":0.25,
            "rate_over_distance":2.0,
            "bursts":[{"time":0.5}]
        }"#,
    )
    .unwrap();
    assert_eq!(parsed.duration, 1.5);
    assert!(!parsed.looping);
    assert_eq!(parsed.start_delay, 0.25);
    assert_eq!(parsed.rate_over_distance, 2.0);
    assert_eq!(parsed.bursts, vec![burst(0.5, 1, 1, 0.0)]);
    assert_eq!(
        serde_json::from_str::<ParticleEmitter3D>(&serde_json::to_string(&parsed).unwrap())
            .unwrap(),
        parsed
    );
    assert!(serde_json::from_str::<ParticleBurst3D>(r#"{"time":0,"bogus":1}"#).is_err());

    let mut bad = lifecycle_emitter(0.0);
    bad.duration = 0.001;
    let mut scene = SceneGraph::new(1);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(owner, bad).unwrap();
    assert!(ParticleSystem::build(&scene, 8).is_err());
}

#[test]
fn new_shapes_validate_and_round_trip_with_defaults() {
    let shapes = [
        ParticleShape3D::Circle { radius: 2.0 },
        ParticleShape3D::Hemisphere { radius: 2.0 },
        ParticleShape3D::Cone {
            angle: 30.0,
            radius: 2.0,
            length: 4.0,
        },
        ParticleShape3D::Rectangle {
            half_extents: [2.0, 3.0],
        },
        ParticleShape3D::Donut {
            radius: 2.0,
            tube_radius: 0.5,
        },
    ];
    for shape in shapes {
        assert!(shape.valid());
        let round_trip: ParticleShape3D =
            serde_json::from_str(&serde_json::to_string(&shape).unwrap()).unwrap();
        assert_eq!(round_trip, shape);
    }
    assert_eq!(
        serde_json::from_str::<ParticleShape3D>(r#"{"type":"cone"}"#).unwrap(),
        ParticleShape3D::Cone {
            angle: 25.0,
            radius: 1.0,
            length: 5.0,
        }
    );
    assert_eq!(
        serde_json::from_str::<ParticleShape3D>(r#"{"type":"circle"}"#).unwrap(),
        ParticleShape3D::Circle { radius: 1.0 }
    );
    assert_eq!(
        serde_json::from_str::<ParticleShape3D>(r#"{"type":"hemisphere"}"#).unwrap(),
        ParticleShape3D::Hemisphere { radius: 1.0 }
    );
    assert_eq!(
        serde_json::from_str::<ParticleShape3D>(r#"{"type":"rectangle"}"#).unwrap(),
        ParticleShape3D::Rectangle {
            half_extents: [1.0, 1.0],
        }
    );
    assert_eq!(
        serde_json::from_str::<ParticleShape3D>(r#"{"type":"donut"}"#).unwrap(),
        ParticleShape3D::Donut {
            radius: 1.0,
            tube_radius: 0.25,
        }
    );
    assert!(serde_json::from_str::<ParticleShape3D>(r#"{"type":"circle","bogus":1}"#).is_err());
    assert!(serde_json::from_str::<ParticleShape3D>(r#"{"type":"sphere","radius":2.0}"#).is_ok());
}

#[test]
fn new_shapes_reject_out_of_bounds_values() {
    let invalid = [
        ParticleShape3D::Circle { radius: -0.1 },
        ParticleShape3D::Circle { radius: 1000.1 },
        ParticleShape3D::Hemisphere { radius: f32::NAN },
        ParticleShape3D::Cone {
            angle: 90.1,
            radius: 1.0,
            length: 1.0,
        },
        ParticleShape3D::Cone {
            angle: -0.1,
            radius: 1.0,
            length: 1.0,
        },
        ParticleShape3D::Cone {
            angle: 30.0,
            radius: 1.0,
            length: -1.0,
        },
        ParticleShape3D::Rectangle {
            half_extents: [1.0, -1.0],
        },
        ParticleShape3D::Donut {
            radius: 1.0,
            tube_radius: 1.5,
        },
    ];
    for shape in invalid {
        assert!(!shape.valid(), "{shape:?} should be rejected");
    }
    assert!(
        ParticleShape3D::Cone {
            angle: 90.0,
            radius: 0.0,
            length: 0.0,
        }
        .valid()
    );
}

#[test]
fn new_shapes_sample_the_documented_bounded_regions() {
    let count = 512;
    let circle = sample_shape(ParticleShape3D::Circle { radius: 2.0 }, count);
    assert!(circle.iter().all(|point| point.y == 0.0));
    assert!(
        circle
            .iter()
            .all(|point| (point.x * point.x + point.z * point.z).sqrt() <= 2.0 + 1.0e-4)
    );
    assert!(circle.iter().any(|point| point.x > 0.5));
    assert!(circle.iter().any(|point| point.x < -0.5));

    let cone = sample_shape(
        ParticleShape3D::Cone {
            angle: 45.0,
            radius: 4.0,
            length: 2.0,
        },
        count,
    );
    let base = (2.0_f32 * 45.0_f32.to_radians().tan()).min(4.0);
    assert!(
        cone.iter()
            .all(|point| point.y >= 0.0 && point.y <= 2.0 + 1.0e-4)
    );
    assert!(cone.iter().all(|point| {
        let radial = (point.x * point.x + point.z * point.z).sqrt();
        let cone_radius = base * point.y / 2.0;
        radial <= cone_radius + 1.0e-3 && radial <= base + 1.0e-3
    }));
    assert!(cone.iter().any(|point| point.y > 1.5));

    let hemisphere = sample_shape(ParticleShape3D::Hemisphere { radius: 3.0 }, count);
    assert!(hemisphere.iter().all(|point| point.y >= 0.0));
    assert!(
        hemisphere
            .iter()
            .all(|point| point.length() <= 3.0 + 1.0e-4)
    );
    assert!(hemisphere.iter().any(|point| point.y > 1.0));

    let rectangle = sample_shape(
        ParticleShape3D::Rectangle {
            half_extents: [2.0, 3.0],
        },
        count,
    );
    assert!(rectangle.iter().all(|point| point.y == 0.0));
    assert!(rectangle.iter().all(|point| point.x.abs() <= 2.0));
    assert!(rectangle.iter().all(|point| point.z.abs() <= 3.0));
    assert!(rectangle.iter().any(|point| point.x > 1.0));
    assert!(rectangle.iter().any(|point| point.z < -1.5));

    let donut = sample_shape(
        ParticleShape3D::Donut {
            radius: 3.0,
            tube_radius: 1.0,
        },
        count,
    );
    assert!(donut.iter().all(|point| {
        let radial = (point.x * point.x + point.z * point.z).sqrt();
        let tube_offset = radial - 3.0;
        (tube_offset * tube_offset + point.y * point.y).sqrt() <= 1.0 + 1.0e-4
    }));
    assert!(donut.iter().any(|point| point.y.abs() > 0.5));

    assert_eq!(
        sample_shape(
            ParticleShape3D::Cone {
                angle: 45.0,
                radius: 4.0,
                length: 2.0,
            },
            count,
        ),
        cone,
        "shape sampling is deterministic"
    );
    assert_eq!(
        sample_shape(
            ParticleShape3D::Donut {
                radius: 3.0,
                tube_radius: 1.0,
            },
            count,
        ),
        donut
    );
}

#[test]
fn lifecycle_clock_resets_on_clear_sync_reactivation_and_keeps_initial_burst() {
    let mut emitter = lifecycle_emitter(8.0);
    emitter.duration = 0.25;
    emitter.looping = false;
    let (mut scene, owner) = lifecycle_scene(emitter);
    let mut system = ParticleSystem::build(&scene, 64).unwrap();
    system.step(&scene, 0.125).unwrap();
    system.step(&scene, 0.125).unwrap();
    assert_eq!(system.len(), 2);
    system.step(&scene, 0.125).unwrap();
    assert_eq!(system.len(), 2, "emission window has closed");
    system.clear();
    system.step(&scene, 0.125).unwrap();
    assert_eq!(system.len(), 1, "clear restarts the lifecycle clock");
    system.step(&scene, 0.125).unwrap();
    assert_eq!(system.len(), 2);
    system.step(&scene, 0.125).unwrap();
    assert_eq!(system.len(), 2, "the finite window closed again");
    scene.set_active(owner, false).unwrap();
    system.sync(&scene).unwrap();
    scene.set_active(owner, true).unwrap();
    system.sync(&scene).unwrap();
    system.step(&scene, 0.125).unwrap();
    assert_eq!(
        system.len(),
        3,
        "reactivation starts a fresh lifecycle window"
    );

    let mut invalid = lifecycle_emitter(8.0);
    invalid.duration = -1.0;
    assert!(system.set_emitter(owner, invalid).is_err());

    let mut immediate = lifecycle_emitter(0.0);
    immediate.initial_burst = 2;
    immediate.start_delay = 1.0;
    immediate.duration = 1.0;
    immediate.looping = false;
    let (scene, _) = lifecycle_scene(immediate);
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    assert_eq!(
        system.len(),
        2,
        "initial_burst stays immediate on activation"
    );
    system.step(&scene, 0.125).unwrap();
    assert_eq!(system.len(), 2);
}
