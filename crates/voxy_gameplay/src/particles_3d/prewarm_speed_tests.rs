//! Prewarm and per-emitter simulation-speed coverage.
//!
//! Prewarm assertions compare a prewarmed build byte-for-byte against a
//! non-prewarmed build followed by the same fixed-step simulation, which pins
//! down the seeded RNG order, lifecycle clock, burst timing and module
//! integration. Simulation-speed assertions compare a fast emitter at a
//! scaled-down dt against a speed-1 emitter at the equivalent dt.

use super::*;
use voxy_scene::Transform;

fn base_emitter() -> ParticleEmitter3D {
    ParticleEmitter3D {
        rate: 0.0,
        lifetime: 2.0,
        speed: 0.0,
        gravity: 0.0,
        size: 1.0,
        ..ParticleEmitter3D::default()
    }
}

fn scene_for(emitter: ParticleEmitter3D) -> (SceneGraph, NodeId) {
    let mut scene = SceneGraph::new(2);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(owner, emitter).unwrap();
    (scene, owner)
}

fn shift(scene: &mut SceneGraph, owner: NodeId, delta: Vec3) {
    let mut transform = scene.local(owner).unwrap();
    transform.translation += delta;
    scene.set_local(owner, transform).unwrap();
}

fn prewarm_steps(emitter: &ParticleEmitter3D) -> u32 {
    super::prewarm::prewarm_step_dts(emitter).len() as u32
}

fn manual_prewarm(system: &mut ParticleSystem, scene: &SceneGraph, emitter: &ParticleEmitter3D) {
    for step in super::prewarm::prewarm_step_dts(emitter) {
        system.step(scene, step).unwrap();
    }
}

/// Builds the same scene without prewarm, for a manual fixed-step reference.
fn reference_system(emitter: &ParticleEmitter3D, capacity: usize) -> (SceneGraph, ParticleSystem) {
    let mut manual = emitter.clone();
    manual.prewarm = false;
    let (scene, _) = scene_for(manual);
    let system = ParticleSystem::build(&scene, capacity).unwrap();
    (scene, system)
}

fn close(actual: f32, expected: f32, what: &str) {
    assert!(
        (actual - expected).abs() < 1.0e-4,
        "{what}: expected {expected}, got {actual}"
    );
}

#[test]
fn prewarm_and_simulation_speed_serde_defaults_and_bounds() {
    let default = ParticleEmitter3D::default();
    assert!(!default.prewarm);
    assert_eq!(default.simulation_speed, 1.0);
    assert!(default.valid());
    let json = serde_json::to_value(&default).unwrap();
    assert!(json.get("prewarm").is_none());
    assert!(json.get("simulation_speed").is_none());
    let minimal: ParticleEmitter3D =
        serde_json::from_str(r#"{"rate":1.0,"lifetime":2.0,"speed":0.0}"#).unwrap();
    assert_eq!(
        minimal,
        ParticleEmitter3D {
            rate: 1.0,
            lifetime: 2.0,
            speed: 0.0,
            ..ParticleEmitter3D::default()
        }
    );

    let mut timed = base_emitter();
    timed.duration = 0.5;
    timed.prewarm = true;
    timed.simulation_speed = 2.0;
    assert!(timed.valid());
    let json = serde_json::to_string(&timed).unwrap();
    assert!(json.contains("\"prewarm\":true"));
    assert!(json.contains("\"simulation_speed\":2.0"));
    assert_eq!(
        serde_json::from_str::<ParticleEmitter3D>(&json).unwrap(),
        timed
    );

    // `prewarm` requires a finite non-zero duration and a bounded cycle span.
    let mut zero_duration = timed.clone();
    zero_duration.duration = 0.0;
    assert!(!zero_duration.valid(), "prewarm with infinite duration");
    zero_duration.prewarm = false;
    assert!(zero_duration.valid());
    let mut boundary = timed.clone();
    boundary.start_delay = ParticleEmitter3D::MAX_PREWARM_SECONDS - boundary.duration;
    assert!(boundary.valid(), "span exactly at the cap is accepted");
    boundary.start_delay += 0.01;
    assert!(!boundary.valid(), "span above the cap is rejected");
    let mut huge = timed.clone();
    huge.start_delay = 0.0;
    huge.duration = 3600.0;
    assert!(!huge.valid(), "huge prewarm duration is rejected");
    huge.prewarm = false;
    assert!(huge.valid(), "non-prewarm long durations stay valid");

    let mut speed = base_emitter();
    for (value, expected) in [
        (0.0, true),
        (0.5, true),
        (1.0, true),
        (16.0, true),
        (-0.01, false),
        (16.01, false),
        (f32::NAN, false),
        (f32::INFINITY, false),
        (f32::NEG_INFINITY, false),
    ] {
        speed.simulation_speed = value;
        assert_eq!(speed.valid(), expected, "simulation_speed {value}");
    }

    let mut bad_prewarm = base_emitter();
    bad_prewarm.prewarm = true;
    let (scene, _) = scene_for(bad_prewarm);
    assert!(ParticleSystem::build(&scene, 8).is_err());
    let mut bad_speed = base_emitter();
    bad_speed.simulation_speed = -1.0;
    let (scene, _) = scene_for(bad_speed);
    assert!(ParticleSystem::build(&scene, 8).is_err());

    let mut bad = base_emitter();
    let (scene, owner) = scene_for(bad.clone());
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    bad.simulation_speed = 17.0;
    assert!(system.set_emitter(owner, bad).is_err());
}

#[test]
fn prewarm_finite_emitter_matches_manual_stepping_and_runs_once() {
    let mut emitter = base_emitter();
    emitter.rate = 8.0;
    emitter.lifetime = 5.0;
    emitter.speed = 2.0;
    emitter.direction = Some([1.0, 0.0, 0.0]);
    emitter.cone_angle = Some(0.0);
    emitter.duration = 0.5;
    emitter.looping = false;
    emitter.initial_burst = 2;
    emitter.prewarm = true;
    let (scene, _) = scene_for(emitter.clone());
    let mut system = ParticleSystem::build(&scene, 64).unwrap();
    assert_eq!(system.len(), 6, "2 initial burst + 8/s * 0.5 s");
    assert!(
        system
            .particles()
            .iter()
            .all(|particle| particle.age > 0.0 && particle.age <= 0.5 + 1.0e-4),
        "all particles are aged by the prewarm pass"
    );
    let ages_before: Vec<f32> = system
        .particles()
        .iter()
        .map(|particle| particle.age)
        .collect();
    assert!(ages_before.iter().any(|age| *age > 0.4));
    assert!(
        system
            .particles()
            .iter()
            .all(|particle| (particle.position[0] - 2.0 * particle.age).abs() < 1.0e-4),
        "prewarmed particles integrated at the emitter speed"
    );

    let again = ParticleSystem::build(&scene, 64).unwrap();
    assert_eq!(
        system.particles(),
        again.particles(),
        "deterministic repeat"
    );

    let (manual_scene, mut manual) = reference_system(&emitter, 64);
    assert_eq!(manual.len(), 2, "the reference only has its initial burst");
    manual_prewarm(&mut manual, &manual_scene, &emitter);
    assert_eq!(
        system.particles(),
        manual.particles(),
        "prewarm equals the same fixed-step simulation without prewarm"
    );

    // A zero-dt tick must not prewarm again or advance anything.
    let before_zero = system.particles().to_vec();
    system.step(&scene, 0.0).unwrap();
    assert_eq!(system.particles(), before_zero.as_slice());

    // The next normal tick advances exactly once from the prewarmed clock.
    system.step(&scene, 0.1).unwrap();
    manual.step(&manual_scene, 0.1).unwrap();
    assert_eq!(system.particles(), manual.particles());
    assert_eq!(system.len(), 6, "a closed finite window emits nothing new");
    for (index, before) in ages_before.iter().enumerate() {
        close(
            system.particles()[index].age,
            before + 0.1,
            "single normal tick after prewarm",
        );
    }
}

#[test]
fn prewarm_looping_emitter_ends_one_cycle_then_continues_normally() {
    let mut emitter = base_emitter();
    emitter.rate = 4.0;
    emitter.lifetime = 3.0;
    emitter.duration = 0.5;
    emitter.looping = true;
    emitter.prewarm = true;
    let (scene, _) = scene_for(emitter.clone());
    let mut system = ParticleSystem::build(&scene, 64).unwrap();
    assert_eq!(system.len(), 2, "one cycle of 4/s for 0.5 s");
    assert!(system.particles().iter().all(|particle| particle.age > 0.0));

    let (manual_scene, mut manual) = reference_system(&emitter, 64);
    manual_prewarm(&mut manual, &manual_scene, &emitter);
    assert_eq!(system.particles(), manual.particles());

    let before = system.particles().to_vec();
    system.step(&scene, 0.0).unwrap();
    assert_eq!(system.particles(), before.as_slice());

    for _ in 0..6 {
        system.step(&scene, 0.125).unwrap();
        manual.step(&manual_scene, 0.125).unwrap();
        assert_eq!(
            system.particles(),
            manual.particles(),
            "the next cycle continues from the prewarmed clock"
        );
    }
    assert!(
        system.len() > 2,
        "the looping window emits again on the next cycle"
    );
}

#[test]
fn prewarm_respects_start_delay() {
    let mut emitter = base_emitter();
    emitter.rate = 8.0;
    emitter.lifetime = 5.0;
    emitter.start_delay = 0.25;
    emitter.duration = 0.25;
    emitter.looping = false;
    emitter.prewarm = true;
    let (scene, _) = scene_for(emitter.clone());
    let system = ParticleSystem::build(&scene, 64).unwrap();
    assert_eq!(system.len(), 2, "only the window after the delay emits");
    assert!(
        system
            .particles()
            .iter()
            .all(|particle| particle.age > 0.0 && particle.age <= 0.25 + 1.0e-4),
        "the prewarm pass includes the delay then covers the full window"
    );
    let (manual_scene, mut manual) = reference_system(&emitter, 64);
    manual_prewarm(&mut manual, &manual_scene, &emitter);
    assert_eq!(system.particles(), manual.particles());

    let mut looping = emitter.clone();
    looping.looping = true;
    let (loop_scene, _) = scene_for(looping.clone());
    let looped = ParticleSystem::build(&loop_scene, 64).unwrap();
    assert_eq!(looped.len(), 2);
    assert!(
        looped
            .particles()
            .iter()
            .all(|particle| particle.age > 0.0 && particle.age <= 0.25 + 1.0e-4)
    );
    let (loop_manual_scene, mut loop_manual) = reference_system(&looping, 64);
    manual_prewarm(&mut loop_manual, &loop_manual_scene, &looping);
    assert_eq!(looped.particles(), loop_manual.particles());
}

#[test]
fn prewarm_non_aligned_duration_lands_on_the_cycle_boundary() {
    // 0.1 s is 6.4 steps of 1/64; the short final step must end the cycle
    // without leaking into the next loop (1000/s * 0.1 s = 100 particles).
    let mut looping = base_emitter();
    looping.rate = 1000.0;
    looping.lifetime = 5.0;
    looping.duration = 0.1;
    looping.looping = true;
    looping.prewarm = true;
    let (scene, _) = scene_for(looping.clone());
    let system = ParticleSystem::build(&scene, 256).unwrap();
    assert_eq!(system.len(), 100);
    let (manual_scene, mut manual) = reference_system(&looping, 256);
    manual_prewarm(&mut manual, &manual_scene, &looping);
    assert_eq!(system.particles(), manual.particles());

    // A burst scheduled exactly at the window end still fires once.
    let mut end_burst = looping.clone();
    end_burst.rate = 0.0;
    end_burst.bursts = vec![ParticleBurst3D {
        time: 0.1,
        count: 7,
        cycles: 1,
        interval: 0.0,
    }];
    let (burst_scene, _) = scene_for(end_burst.clone());
    let burst = ParticleSystem::build(&burst_scene, 32).unwrap();
    assert_eq!(
        burst.len(),
        7,
        "inclusive end-of-window burst fires in prewarm"
    );
    let (burst_manual_scene, mut burst_manual) = reference_system(&end_burst, 32);
    manual_prewarm(&mut burst_manual, &burst_manual_scene, &end_burst);
    assert_eq!(burst.particles(), burst_manual.particles());

    // Non-looping path: a short window still covers its whole trailing slice.
    let mut finite = looping.clone();
    finite.looping = false;
    let (finite_scene, _) = scene_for(finite.clone());
    let finite_system = ParticleSystem::build(&finite_scene, 256).unwrap();
    assert_eq!(finite_system.len(), 100);
    let (finite_manual_scene, mut finite_manual) = reference_system(&finite, 256);
    manual_prewarm(&mut finite_manual, &finite_manual_scene, &finite);
    assert_eq!(finite_system.particles(), finite_manual.particles());
}

#[test]
fn prewarm_fires_timed_bursts_and_initial_burst() {
    let mut emitter = base_emitter();
    emitter.lifetime = 5.0;
    emitter.duration = 1.0;
    emitter.looping = false;
    emitter.initial_burst = 1;
    emitter.bursts = vec![
        ParticleBurst3D {
            time: 0.0,
            count: 2,
            cycles: 1,
            interval: 0.0,
        },
        ParticleBurst3D {
            time: 0.5,
            count: 1,
            cycles: 2,
            interval: 0.25,
        },
    ];
    emitter.prewarm = true;
    let (scene, _) = scene_for(emitter.clone());
    let mut system = ParticleSystem::build(&scene, 64).unwrap();
    assert_eq!(
        system.len(),
        5,
        "initial 1 + time-zero burst 2 + interval firings at 0.5 and 0.75"
    );
    let ages: Vec<f32> = system
        .particles()
        .iter()
        .map(|particle| particle.age)
        .collect();
    close(ages[0], 1.0, "initial burst age after a full cycle");
    close(ages[1], ages[2], "time-zero burst particles share an age");
    assert!(ages[2] > ages[3]);
    assert!(ages[3] > ages[4]);
    assert!(ages[4] > 0.0);

    let (manual_scene, mut manual) = reference_system(&emitter, 64);
    manual_prewarm(&mut manual, &manual_scene, &emitter);
    assert_eq!(system.particles(), manual.particles());

    system.step(&scene, 0.25).unwrap();
    manual.step(&manual_scene, 0.25).unwrap();
    assert_eq!(system.particles(), manual.particles());
    assert_eq!(
        system.len(),
        5,
        "a closed non-looping window has no new bursts"
    );
}

#[test]
fn prewarm_is_bounded_by_capacity_and_rejects_huge_spans() {
    let mut emitter = base_emitter();
    emitter.rate = 1000.0;
    emitter.lifetime = 60.0;
    emitter.duration = ParticleEmitter3D::MAX_PREWARM_SECONDS;
    emitter.looping = true;
    emitter.prewarm = true;
    assert_eq!(
        prewarm_steps(&emitter),
        ParticleEmitter3D::MAX_PREWARM_STEPS
    );
    let (scene, _) = scene_for(emitter.clone());
    let mut system = ParticleSystem::build(&scene, 16).unwrap();
    assert_eq!(system.len(), 16, "capacity caps prewarm");
    assert!(system.particles().iter().all(|particle| {
        particle.age.is_finite()
            && particle.position.iter().all(|value| value.is_finite())
            && particle.velocity.iter().all(|value| value.is_finite())
    }));
    system.step(&scene, 0.05).unwrap();
    assert_eq!(system.len(), 16, "capacity stays bounded after prewarm");

    let mut huge = emitter.clone();
    huge.duration = 3600.0;
    assert!(!huge.valid());
    let (huge_scene, _) = scene_for(huge);
    assert!(ParticleSystem::build(&huge_scene, 16).is_err());

    let mut delayed = base_emitter();
    delayed.duration = 0.5;
    delayed.start_delay = 9.6;
    delayed.prewarm = true;
    assert!(!delayed.valid());
    delayed.start_delay = 9.5;
    assert!(delayed.valid());
}

#[test]
fn prewarm_rearms_on_clear_reactivation_and_remove_readd() {
    let mut emitter = base_emitter();
    emitter.rate = 8.0;
    emitter.lifetime = 5.0;
    emitter.duration = 0.5;
    emitter.looping = false;
    emitter.prewarm = true;
    let (mut scene, owner) = scene_for(emitter.clone());
    let mut system = ParticleSystem::build(&scene, 64).unwrap();
    let prewarmed = system.particles().to_vec();
    assert_eq!(prewarmed.len(), 4);
    assert!(prewarmed.iter().all(|particle| particle.age > 0.0));

    // Plain sync of an already-active emitter is not an activation.
    system.sync(&scene).unwrap();
    assert_eq!(system.particles(), prewarmed.as_slice());

    // A tick does not prewarm again; it advances prewarmed particles once.
    system.step(&scene, 0.1).unwrap();
    for (before, after) in prewarmed.iter().zip(system.particles()) {
        close(after.age, before.age + 0.1, "tick after prewarm");
    }

    // clear restarts the lifecycle and immediately re-prewarms.
    system.clear();
    assert_eq!(system.len(), prewarmed.len());
    assert!(system.particles().iter().all(|particle| particle.age > 0.0));

    // Deactivation + sync does not prewarm; reactivation does, once.
    scene.set_active(owner, false).unwrap();
    system.sync(&scene).unwrap();
    system.clear();
    assert!(system.is_empty(), "inactive emitters are not prewarmed");
    scene.set_active(owner, true).unwrap();
    system.sync(&scene).unwrap();
    assert_eq!(system.len(), prewarmed.len());
    assert!(system.particles().iter().all(|particle| particle.age > 0.0));
    let after_reactivation = system.particles().to_vec();
    system.sync(&scene).unwrap();
    assert_eq!(system.particles(), after_reactivation.as_slice());

    // `spawn` prewarms a new runtime emitter immediately.
    let mut fresh_scene = SceneGraph::new(2);
    let mut fresh = ParticleSystem::build(&fresh_scene, 64).unwrap();
    let spawned = fresh
        .spawn(
            &mut fresh_scene,
            None,
            Transform::default(),
            emitter.clone(),
        )
        .unwrap();
    assert_eq!(fresh.len(), prewarmed.len());
    assert!(fresh.particles().iter().all(|particle| particle.age > 0.0));
    assert!(fresh.remove(&mut fresh_scene, spawned).unwrap());
    assert_eq!(
        fresh.len(),
        prewarmed.len(),
        "live prewarmed particles outlive emitter removal"
    );

    // Remove a clean emitter, re-add through sync, and prewarm runs again.
    let mut clean_scene = SceneGraph::new(2);
    let clean_owner = clean_scene.spawn(None, Transform::default()).unwrap();
    clean_scene
        .insert_component(clean_owner, base_emitter())
        .unwrap();
    let mut clean = ParticleSystem::build(&clean_scene, 64).unwrap();
    assert!(clean.is_empty());
    assert!(clean.remove(&mut clean_scene, clean_owner).unwrap());
    let readded = clean_scene.spawn(None, Transform::default()).unwrap();
    clean_scene
        .insert_component(readded, emitter.clone())
        .unwrap();
    clean.sync(&clean_scene).unwrap();
    assert_eq!(clean.len(), prewarmed.len());
    assert!(clean.particles().iter().all(|particle| particle.age > 0.0));

    // set_emitter never re-runs prewarm; it is armed only by activation.
    let mut toggled = emitter.clone();
    toggled.prewarm = false;
    let (toggle_scene, toggle_owner) = scene_for(toggled.clone());
    let mut toggle = ParticleSystem::build(&toggle_scene, 64).unwrap();
    assert!(toggle.is_empty());
    toggled.prewarm = true;
    assert!(toggle.set_emitter(toggle_owner, toggled).unwrap());
    assert!(toggle.is_empty(), "set_emitter does not prewarm");
}

#[test]
fn prewarm_added_by_sync_does_not_advance_other_emitters() {
    let mut existing = base_emitter();
    existing.rate = 8.0;
    existing.lifetime = 5.0;
    let (mut scene, _) = scene_for(existing);
    let mut system = ParticleSystem::build(&scene, 64).unwrap();
    system.step(&scene, 0.25).unwrap();
    assert_eq!(system.len(), 2);
    let existing_before = system.particles().to_vec();

    let mut incoming = base_emitter();
    incoming.rate = 8.0;
    incoming.lifetime = 5.0;
    incoming.duration = 1.0;
    incoming.looping = false;
    incoming.prewarm = true;
    let incoming_owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(incoming_owner, incoming).unwrap();
    system.sync(&scene).unwrap();
    assert_eq!(system.len(), 2 + 8, "the incoming emitter prewarmed");
    assert_eq!(
        &system.particles()[..2],
        &existing_before[..],
        "the incoming prewarm pass leaves existing particles untouched"
    );
    assert!(
        system.particles()[2..]
            .iter()
            .all(|particle| particle.age > 0.0)
    );

    let before_tick = system.particles().to_vec();
    system.step(&scene, 0.125).unwrap();
    for (before, after) in before_tick[..2].iter().zip(&system.particles()[..2]) {
        close(
            after.age,
            before.age + 0.125,
            "existing emitter clock unchanged",
        );
    }
    assert_eq!(
        system.len(),
        2 + 8 + 1,
        "existing emitter emits its normal 1 particle for 0.125 s at 8/s"
    );
}

#[test]
fn prewarm_advances_sub_emitter_children_spawned_during_the_pass() {
    let mut parent = base_emitter();
    parent.rate = 8.0;
    parent.lifetime = 5.0;
    parent.duration = 0.5;
    parent.looping = false;
    parent.prewarm = true;
    parent.sub_emitters = vec![ParticleSubEmitter3D {
        target: "child".to_owned(),
        on_birth: true,
        on_death: false,
        count: 1,
        max_depth: 1,
        inherit_velocity: 0.0,
    }];
    let mut child = base_emitter();
    child.name = Some("child".to_owned());
    child.lifetime = 5.0;

    let mut scene = SceneGraph::new(4);
    let parent_owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(parent_owner, parent).unwrap();
    let child_owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(child_owner, child).unwrap();
    let system = ParticleSystem::build(&scene, 64).unwrap();
    assert_eq!(system.len(), 8, "4 parent births and 4 child children");
    let mut parent_particles = 0;
    let mut child_particles = 0;
    for (index, particle) in system.particles().iter().enumerate() {
        let name = system
            .emitter_for_particle(index)
            .and_then(|emitter| emitter.name.as_deref());
        if name == Some("child") {
            child_particles += 1;
            assert!(
                particle.age > 0.0,
                "children spawned during prewarm are advanced by the pass"
            );
        } else {
            parent_particles += 1;
        }
    }
    assert_eq!(parent_particles, 4);
    assert_eq!(child_particles, 4);
}

#[test]
fn simulation_speed_scales_rate_lifecycle_movement_and_lifetime() {
    let mut base = base_emitter();
    base.rate = 8.0;
    base.lifetime = 1.0;
    base.speed = 2.0;
    base.gravity = -3.0;
    base.direction = Some([1.0, 0.0, 0.0]);
    base.cone_angle = Some(0.0);
    base.duration = 1.0;
    base.looping = false;
    let (slow_scene, _) = scene_for(base.clone());
    let mut slow = ParticleSystem::build(&slow_scene, 64).unwrap();
    let mut fast = base.clone();
    fast.simulation_speed = 2.0;
    let (fast_scene, _) = scene_for(fast);
    let mut fast_system = ParticleSystem::build(&fast_scene, 64).unwrap();
    for _ in 0..4 {
        slow.step(&slow_scene, 0.25).unwrap();
        fast_system.step(&fast_scene, 0.125).unwrap();
        assert_eq!(
            slow.particles(),
            fast_system.particles(),
            "speed 2 at half dt equals speed 1 at full dt"
        );
    }
    assert!(!slow.is_empty());

    // Lifetime, movement and gravity use the scaled step: 0.5 s of lifetime
    // elapses in 0.25 real seconds at speed 2.
    let mut short = base_emitter();
    short.initial_burst = 1;
    short.lifetime = 0.5;
    short.speed = 2.0;
    short.direction = Some([1.0, 0.0, 0.0]);
    short.cone_angle = Some(0.0);
    short.simulation_speed = 2.0;
    let (short_scene, _) = scene_for(short);
    let mut short_system = ParticleSystem::build(&short_scene, 8).unwrap();
    short_system.step(&short_scene, 0.1).unwrap();
    close(short_system.particles()[0].age, 0.2, "scaled age");
    close(
        short_system.particles()[0].position[0],
        0.4,
        "scaled movement",
    );
    short_system.step(&short_scene, 0.15).unwrap();
    assert!(
        short_system.is_empty(),
        "lifetime expires on scaled simulation time"
    );

    // Bursts use the scaled lifecycle clock.
    let mut burst = base_emitter();
    burst.lifetime = 5.0;
    burst.duration = 1.0;
    burst.looping = false;
    burst.simulation_speed = 2.0;
    burst.bursts = vec![ParticleBurst3D {
        time: 0.5,
        count: 2,
        cycles: 1,
        interval: 0.0,
    }];
    let (burst_scene, _) = scene_for(burst);
    let mut burst_system = ParticleSystem::build(&burst_scene, 16).unwrap();
    assert!(burst_system.is_empty());
    burst_system.step(&burst_scene, 0.25).unwrap();
    assert_eq!(
        burst_system.len(),
        2,
        "0.25 real s at speed 2 reaches t=0.5"
    );
}

#[test]
fn simulation_speed_scales_curves_noise_and_trails() {
    let mut base = base_emitter();
    base.initial_burst = 1;
    base.lifetime = 2.0;
    base.speed = 1.0;
    base.direction = Some([1.0, 0.0, 0.0]);
    base.cone_angle = Some(0.0);
    base.size_over_lifetime = Some(ParticleCurve3D {
        constant: 1.0,
        keys: vec![
            ParticleCurveKey3D {
                time: 0.0,
                value: 0.5,
            },
            ParticleCurveKey3D {
                time: 1.0,
                value: 2.0,
            },
        ],
    });
    base.color_over_lifetime = Some(ParticleGradient3D {
        constant: [1.0; 4],
        keys: vec![
            ParticleGradientKey3D {
                time: 0.0,
                color: [1.0; 4],
            },
            ParticleGradientKey3D {
                time: 1.0,
                color: [0.25, 0.25, 0.25, 1.0],
            },
        ],
    });
    base.modules = vec![ParticleModule3D::Noise {
        strength: 4.0,
        frequency: 1.0,
        scroll: [0.0; 3],
        seed: 11,
        octaves: 2,
    }];
    base.trail = Some(ParticleTrail3D {
        enabled: true,
        lifetime: 1.0,
        min_vertex_distance: 0.0,
        max_points: 16,
        ..ParticleTrail3D::default()
    });
    let (slow_scene, _) = scene_for(base.clone());
    let mut slow = ParticleSystem::build(&slow_scene, 8).unwrap();
    let mut fast_emitter = base;
    fast_emitter.simulation_speed = 4.0;
    let (fast_scene, _) = scene_for(fast_emitter);
    let mut fast = ParticleSystem::build(&fast_scene, 8).unwrap();
    for _ in 0..5 {
        slow.step(&slow_scene, 0.1).unwrap();
        fast.step(&fast_scene, 0.025).unwrap();
        assert_eq!(slow.particles(), fast.particles());
        assert_eq!(slow.trail_strips(), fast.trail_strips());
    }
    let particle = fast.particles()[0];
    close(particle.age, 0.5, "scaled age for curves");
    close(
        particle.size,
        0.875,
        "size curve sampled at scaled progress",
    );
    close(
        particle.color[0],
        0.8125,
        "gradient sampled at scaled progress",
    );
    assert!(
        particle.position[2].abs() > 1.0e-3,
        "noise changed the path away from the straight line"
    );
    let strips = fast.trail_strips();
    assert_eq!(strips.len(), 1);
    assert!(
        strips[0].points.len() >= 4,
        "trails sampled positions during the scaled steps"
    );
}

#[test]
fn simulation_speed_zero_freezes_and_resumes_on_set_emitter() {
    let mut emitter = base_emitter();
    emitter.rate = 10.0;
    emitter.lifetime = 5.0;
    emitter.speed = 2.0;
    emitter.direction = Some([1.0, 0.0, 0.0]);
    emitter.cone_angle = Some(0.0);
    emitter.initial_burst = 2;
    emitter.rate_over_distance = 4.0;
    emitter.bursts = vec![ParticleBurst3D {
        time: 0.0,
        count: 3,
        cycles: 1,
        interval: 0.0,
    }];
    emitter.simulation_speed = 0.0;
    let (mut scene, owner) = scene_for(emitter.clone());
    let mut system = ParticleSystem::build(&scene, 64).unwrap();
    assert_eq!(
        system.len(),
        2,
        "initial_burst is immediate even at speed 0"
    );
    let frozen = system.particles().to_vec();
    for _ in 0..8 {
        system.step(&scene, 0.5).unwrap();
    }
    assert_eq!(
        system.particles(),
        frozen.as_slice(),
        "ages, positions and velocities stay frozen"
    );
    assert_eq!(
        system.len(),
        2,
        "no rate or timed burst emission at speed 0"
    );

    // Moving the emitter while frozen does not bank distance emission.
    shift(&mut scene, owner, Vec3::new(1.0, 0.0, 0.0));
    system.step(&scene, 0.5).unwrap();
    assert_eq!(system.len(), 2);
    assert_eq!(system.particles(), frozen.as_slice());

    // Resume from the untouched clock: 0.5 s at 10/s = 5 particles plus the
    // time-zero burst of 3. The pre-freeze particles use the new speed.
    let mut active = emitter.clone();
    active.simulation_speed = 1.0;
    assert!(system.set_emitter(owner, active).unwrap());
    system.step(&scene, 0.5).unwrap();
    assert_eq!(system.len(), 2 + 5 + 3);
    let resumed = system.particles()[0];
    close(resumed.age, 0.5, "frozen particle resumes aging");
    close(resumed.position[0], 1.0, "frozen particle resumes moving");
    close(resumed.velocity[0], 2.0, "frozen velocity unchanged");

    // Freezing again leaves the live particles untouched.
    let mut frozen_again = emitter;
    frozen_again.simulation_speed = 0.0;
    assert!(system.set_emitter(owner, frozen_again).unwrap());
    let before = system.particles().to_vec();
    system.step(&scene, 1.0).unwrap();
    assert_eq!(system.particles(), before.as_slice());
}

#[test]
fn live_particles_use_their_owning_emitters_current_speed() {
    let mut emitter = base_emitter();
    emitter.initial_burst = 1;
    emitter.lifetime = 10.0;
    emitter.speed = 1.0;
    emitter.direction = Some([1.0, 0.0, 0.0]);
    emitter.cone_angle = Some(0.0);
    let (scene, owner) = scene_for(emitter.clone());
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    system.step(&scene, 0.1).unwrap();
    close(system.particles()[0].age, 0.1, "speed 1 age");
    close(system.particles()[0].position[0], 0.1, "speed 1 position");

    let mut fast = emitter.clone();
    fast.simulation_speed = 3.0;
    assert!(system.set_emitter(owner, fast).unwrap());
    system.step(&scene, 0.1).unwrap();
    close(
        system.particles()[0].age,
        0.4,
        "existing particle uses new speed",
    );
    close(
        system.particles()[0].position[0],
        0.4,
        "existing particle moves at new speed",
    );

    let mut frozen = emitter;
    frozen.simulation_speed = 0.0;
    assert!(system.set_emitter(owner, frozen).unwrap());
    let before = system.particles().to_vec();
    system.step(&scene, 0.5).unwrap();
    assert_eq!(system.particles(), before.as_slice());
}

#[test]
fn prewarm_covers_full_simulation_window_regardless_of_speed() {
    let mut emitter = base_emitter();
    emitter.rate = 8.0;
    emitter.lifetime = 5.0;
    emitter.duration = 0.5;
    emitter.looping = false;
    emitter.prewarm = true;
    let (slow_scene, _) = scene_for(emitter.clone());
    let slow = ParticleSystem::build(&slow_scene, 64).unwrap();
    assert_eq!(slow.len(), 4);
    let mut fast = emitter.clone();
    fast.simulation_speed = 4.0;
    let (fast_scene, _) = scene_for(fast);
    let fast_system = ParticleSystem::build(&fast_scene, 64).unwrap();
    assert_eq!(
        slow.particles(),
        fast_system.particles(),
        "prewarm always covers the full cycle in simulation time"
    );

    let mut frozen = emitter;
    frozen.simulation_speed = 0.0;
    let (frozen_scene, _) = scene_for(frozen);
    let frozen_system = ParticleSystem::build(&frozen_scene, 64).unwrap();
    assert!(frozen_system.is_empty(), "speed 0 skips prewarm");
}
