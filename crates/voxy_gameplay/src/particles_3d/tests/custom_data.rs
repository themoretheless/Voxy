//! CustomData module coverage: serde defaults/validation, spawn-time channel
//! assignment, last-authored-wins, compaction, reauthoring/sync, prewarm,
//! clear, Local space/trails/trigger interactions and the emit override.

use super::*;
use voxy_scene::Transform;

fn channel(base: f32) -> [f32; 4] {
    [base, base + 0.5, base + 1.0, base + 1.5]
}

fn custom_data(
    vector0: [f32; 4],
    vector1: [f32; 4],
    vector2: [f32; 4],
    vector3: [f32; 4],
) -> ParticleModule3D {
    ParticleModule3D::CustomData {
        vector0,
        vector1,
        vector2,
        vector3,
    }
}

fn payload() -> ParticleCustomData3D {
    [channel(2.0), channel(3.0), channel(4.0), channel(5.0)]
}

fn second_payload() -> ParticleCustomData3D {
    [channel(10.0), channel(11.0), channel(12.0), channel(13.0)]
}

fn custom_data_module(payload: ParticleCustomData3D) -> ParticleModule3D {
    custom_data(payload[0], payload[1], payload[2], payload[3])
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

fn trigger_kill_on_enter(center: [f32; 3]) -> ParticleModule3D {
    ParticleModule3D::Trigger {
        shape: ParticleFieldShape3D::Sphere { radius: 1.0 },
        offset: center,
        kill_on_enter: true,
        kill_on_exit: false,
        emit_on_enter: None,
        emit_on_exit: None,
        emit_count: 1,
        emit_max_depth: 1,
        emit_inherit_velocity: 0.0,
    }
}

#[test]
fn custom_data_serde_defaults_roundtrip_and_type_name() {
    let defaults: ParticleModule3D = serde_json::from_str(r#"{"type":"custom_data"}"#).unwrap();
    assert_eq!(
        defaults,
        custom_data([1.0; 4], [1.0; 4], [1.0; 4], [1.0; 4])
    );
    assert!(defaults.valid());
    assert_eq!(
        serde_json::to_value(&defaults).unwrap()["type"],
        "custom_data"
    );
    let encoded = serde_json::to_string(&defaults).unwrap();
    assert!(encoded.contains(r#""type":"custom_data""#), "{encoded}");
    assert!(
        encoded.contains(r#""vector0":[1.0,1.0,1.0,1.0]"#),
        "{encoded}"
    );
    assert_eq!(
        serde_json::from_str::<ParticleModule3D>(&encoded).unwrap(),
        defaults
    );
    assert!(
        serde_json::from_str::<ParticleModule3D>(r#"{"type":"custom_data","bogus":1}"#).is_err(),
        "unknown fields are rejected"
    );

    // Missing channels fall back to the documented `[1, 1, 1, 1]` default.
    let partial: ParticleModule3D =
        serde_json::from_str(r#"{"type":"custom_data","vector2":[1.0,2.0,3.0,4.0]}"#).unwrap();
    assert_eq!(
        partial,
        custom_data([1.0; 4], [1.0; 4], [1.0, 2.0, 3.0, 4.0], [1.0; 4])
    );
    assert!(partial.valid());

    let full: ParticleModule3D = serde_json::from_str(
        r#"{"type":"custom_data","vector0":[1.0,2.0,3.0,4.0],"vector1":[-1.0,0.0,0.25,0.5],"vector2":[5.0,6.0,7.0,8.0],"vector3":[-2.0,-3.0,-4.0,-5.0]}"#,
    )
    .unwrap();
    assert_eq!(
        full,
        custom_data(
            [1.0, 2.0, 3.0, 4.0],
            [-1.0, 0.0, 0.25, 0.5],
            [5.0, 6.0, 7.0, 8.0],
            [-2.0, -3.0, -4.0, -5.0],
        )
    );
    assert!(full.valid());
    let json = serde_json::to_string(&full).unwrap();
    assert_eq!(
        serde_json::from_str::<ParticleModule3D>(&json).unwrap(),
        full
    );

    // Emitter roundtrip keeps the module type tag and payload exact.
    let emitter = emitter_with(vec![full.clone()]);
    assert!(emitter.valid());
    let json = serde_json::to_string(&emitter).unwrap();
    assert!(json.contains(r#""type":"custom_data""#), "{json}");
    let restored: ParticleEmitter3D = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, emitter);
}

#[test]
fn custom_data_validation_bounds_and_build_rejection() {
    let limit = ParticleModule3D::MAX_CUSTOM_DATA_COMPONENT;
    assert_eq!(limit, 1_000_000.0);
    let at_limit = custom_data([limit; 4], [-limit; 4], [limit, 0.0, -limit, 0.5], [0.0; 4]);
    assert!(at_limit.valid());
    assert!(emitter_with(vec![at_limit]).valid());

    let invalid = [
        custom_data([limit + 1.0, 0.0, 0.0, 0.0], [1.0; 4], [1.0; 4], [1.0; 4]),
        custom_data([0.0; 4], [0.0, -limit - 1.0, 0.0, 0.0], [1.0; 4], [1.0; 4]),
        custom_data([0.0; 4], [0.0; 4], [0.0, 0.0, f32::NAN, 0.0], [1.0; 4]),
        custom_data([0.0; 4], [0.0; 4], [0.0; 4], [f32::INFINITY, 0.0, 0.0, 0.0]),
    ];
    for module in invalid {
        assert!(!module.valid(), "invalid custom data accepted: {module:?}");
        let emitter = emitter_with(vec![module]);
        assert!(!emitter.valid());
        let (scene, _) = scene_with(emitter);
        assert!(ParticleSystem::build(&scene, 8).is_err());
    }

    // Deserialization accepts out-of-range numbers structurally; validation is
    // what rejects them (matching the rest of the module descriptors).
    let out_of_range: ParticleModule3D =
        serde_json::from_str(r#"{"type":"custom_data","vector0":[1000001.0,0.0,0.0,0.0]}"#)
            .unwrap();
    assert!(!out_of_range.valid());
    assert!(
        serde_json::from_str::<ParticleModule3D>(r#"{"type":"custom_data","vector0":[1.0,2.0]}"#)
            .is_err(),
        "a channel must have four components"
    );
}

#[test]
fn custom_data_assigns_constant_channels_at_spawn() {
    let data = payload();
    let mut emitter = emitter_with(vec![custom_data_module(data)]);
    emitter.initial_burst = 2;
    let (scene, _) = scene_with(emitter);
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    assert_eq!(system.len(), 2);
    assert_eq!(system.custom_data().len(), 2);
    for index in 0..2 {
        assert_eq!(system.particle_custom_data(index), Some(&data));
    }
    assert_eq!(system.particle_custom_data(2), None);
    assert_eq!(system.particle_custom_data(usize::MAX), None);
    let expected = [Some(data), Some(data)];
    assert_eq!(system.custom_data(), &expected[..]);

    // The payload is constant for the particle's lifetime and does not change
    // on ordinary steps.
    system.step(&scene, 0.5).unwrap();
    system.step(&scene, 0.75).unwrap();
    assert_eq!(system.len(), 2);
    let expected = [Some(data), Some(data)];
    assert_eq!(system.custom_data(), &expected[..]);
    for index in 0..2 {
        assert_eq!(system.particle_custom_data(index), Some(&data));
    }

    // CustomData alone is not a simulation stage: position/age stay legacy.
    system.step(&scene, 0.25).unwrap();
    let particle = system.particles()[0];
    assert_eq!(particle.position, [0.0; 3], "resting particle stays put");
    assert!((particle.age - 1.5).abs() < 1.0e-6);

    // A particle spawned without any CustomData module has no payload; the
    // parallel slice still has one `None` slot per live particle.
    let (plain_scene, _) = scene_with(emitter_with(Vec::new()));
    let plain = ParticleSystem::build(&plain_scene, 4).unwrap();
    assert_eq!(plain.len(), 1);
    assert_eq!(plain.particle_custom_data(0), None);
    assert_eq!(plain.particle_custom_data(1), None);
    let expected = [None];
    assert_eq!(plain.custom_data(), &expected[..]);
}

#[test]
fn multiple_custom_data_modules_last_authored_wins() {
    let first = payload();
    let second = second_payload();
    let emitter = emitter_with(vec![
        custom_data_module(first),
        ParticleModule3D::ForceOverLifetime {
            force: [0.0; 3],
            randomized: false,
            space: ParticleModuleSpace3D::World,
        },
        custom_data_module(second),
    ]);
    let (scene, _) = scene_with(emitter);
    let system = ParticleSystem::build(&scene, 4).unwrap();
    assert_eq!(system.particle_custom_data(0), Some(&second));
    assert_ne!(system.particle_custom_data(0), Some(&first));

    // Reversing the order flips the winner: the payload is never summed.
    let emitter = emitter_with(vec![custom_data_module(second), custom_data_module(first)]);
    let (scene, _) = scene_with(emitter);
    let system = ParticleSystem::build(&scene, 4).unwrap();
    assert_eq!(system.particle_custom_data(0), Some(&first));
}

#[test]
fn custom_data_follows_particles_through_step_compaction_and_reauthoring() {
    let first = payload();
    let second = second_payload();
    let mut emitter = emitter_with(vec![custom_data_module(first)]);
    emitter.lifetime = 1.0;
    let (scene, owner) = scene_with(emitter.clone());
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    assert_eq!(system.particle_custom_data(0), Some(&first));

    system.step(&scene, 0.5).unwrap();
    assert_eq!(system.particle_custom_data(0), Some(&first));

    // Reauthor the emitter: the existing particle keeps its spawn-time payload,
    // while particles spawned afterwards use the new module.
    emitter.modules = vec![custom_data_module(second)];
    assert!(system.set_emitter(owner, emitter).unwrap());
    assert_eq!(
        system.particle_custom_data(0),
        Some(&first),
        "existing payload is immutable across set_emitter"
    );
    assert_eq!(system.burst(&scene, owner, 1).unwrap(), 1);
    let expected = [Some(first), Some(second)];
    assert_eq!(system.custom_data(), &expected[..]);

    // The older (first) particle expires; compaction moves the surviving second
    // particle to index 0 and its payload must move with it.
    system.step(&scene, 0.6).unwrap();
    assert_eq!(system.len(), 1);
    assert_eq!(
        system.particle_custom_data(0),
        Some(&second),
        "the surviving particle's payload moved with it"
    );
    let expected = [Some(second)];
    assert_eq!(system.custom_data(), &expected[..]);
    assert!((system.particles()[0].age - 0.6).abs() < 1.0e-5);
}

#[test]
fn clear_emitter_keeps_other_emitters_custom_data_aligned() {
    let first = payload();
    let second = second_payload();
    let mut first_emitter = emitter_with(vec![custom_data_module(first)]);
    first_emitter.lifetime = 20.0;
    let mut second_emitter = emitter_with(vec![custom_data_module(second)]);
    second_emitter.lifetime = 20.0;
    let mut scene = SceneGraph::new(4);
    let first_owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(first_owner, first_emitter).unwrap();
    let second_owner = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(second_owner, second_emitter)
        .unwrap();
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    assert_eq!(system.len(), 2);
    assert_eq!(system.particle_custom_data(0), Some(&first));
    assert_eq!(system.particle_custom_data(1), Some(&second));

    assert!(system.clear_emitter(first_owner).unwrap());
    assert_eq!(system.len(), 1);
    assert_eq!(system.particle_custom_data(0), Some(&second));
    let expected = [Some(second)];
    assert_eq!(system.custom_data(), &expected[..]);
}

#[test]
fn custom_data_prewarm_clear_and_prewarm_rerun() {
    let data = payload();
    let mut emitter = emitter_with(vec![custom_data_module(data)]);
    emitter.rate = 10.0;
    emitter.lifetime = 5.0;
    emitter.duration = 0.5;
    emitter.prewarm = true;
    let (scene, owner) = scene_with(emitter);
    let mut system = ParticleSystem::build(&scene, 32).unwrap();
    assert!(!system.is_empty(), "prewarm spawned particles");
    for index in 0..system.len() {
        assert_eq!(system.particle_custom_data(index), Some(&data));
    }
    assert_eq!(system.custom_data().len(), system.len());

    system.step(&scene, 0.1).unwrap();
    for index in 0..system.len() {
        assert_eq!(system.particle_custom_data(index), Some(&data));
    }

    // `clear` re-runs prewarm for a prewarm emitter: the freshly prewarmed
    // particles all carry the module's payload again.
    system.clear();
    assert!(!system.is_empty(), "prewarm re-runs after clear");
    for index in 0..system.len() {
        assert_eq!(system.particle_custom_data(index), Some(&data));
    }

    // `clear_emitter` drops the particles and their payload slots.
    assert!(system.clear_emitter(owner).unwrap());
    assert!(system.is_empty());
    assert!(system.custom_data().is_empty());
    assert_eq!(system.particle_custom_data(0), None);
}

#[test]
fn custom_data_sync_reauthoring_admission_and_reactivation() {
    let first = payload();
    let second = second_payload();
    let third: ParticleCustomData3D = [channel(20.0), channel(21.0), channel(22.0), channel(23.0)];

    let mut emitter_a = emitter_with(vec![custom_data_module(first)]);
    emitter_a.lifetime = 20.0;
    let (mut scene, owner) = scene_with(emitter_a);
    let mut system = ParticleSystem::build(&scene, 16).unwrap();
    assert_eq!(system.particle_custom_data(0), Some(&first));

    // Reauthoring the scene component and syncing never rewrites existing
    // particles; the next burst uses the new module.
    let mut emitter_b = emitter_with(vec![custom_data_module(second)]);
    emitter_b.lifetime = 20.0;
    scene.insert_component(owner, emitter_b.clone()).unwrap();
    system.sync(&scene).unwrap();
    assert_eq!(system.len(), 1);
    assert_eq!(system.particle_custom_data(0), Some(&first));
    assert_eq!(system.burst(&scene, owner, 1).unwrap(), 1);
    assert_eq!(system.particle_custom_data(1), Some(&second));

    // A new emitter admitted by sync delivers its activation burst with its own
    // spawn-time payload.
    let mut emitter_c = emitter_with(vec![custom_data_module(third)]);
    emitter_c.lifetime = 20.0;
    let extra_owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(extra_owner, emitter_c).unwrap();
    system.sync(&scene).unwrap();
    assert_eq!(system.len(), 3);
    assert_eq!(system.particle_custom_data(2), Some(&third));

    // Deactivate/reactivate: existing particles keep their payloads; the
    // reactivation burst spawns with the current component's payload.
    scene.set_active(owner, false).unwrap();
    system.sync(&scene).unwrap();
    assert_eq!(system.len(), 3);
    assert_eq!(system.particle_custom_data(0), Some(&first));
    scene.set_active(owner, true).unwrap();
    system.sync(&scene).unwrap();
    assert_eq!(system.len(), 4);
    assert_eq!(system.particle_custom_data(3), Some(&second));
    let expected = [Some(first), Some(second), Some(third), Some(second)];
    assert_eq!(system.custom_data(), &expected[..]);
}

#[test]
fn custom_data_survives_local_simulation_space_and_trail_compaction() {
    let first = payload();
    let second = second_payload();
    let mut first_emitter = emitter_with(vec![custom_data_module(first)]);
    first_emitter.lifetime = 0.5;
    first_emitter.simulation_space = ParticleSimulationSpace3D::Local;
    first_emitter.trail = Some(ParticleTrail3D::default());
    let mut second_emitter = emitter_with(vec![custom_data_module(second)]);
    second_emitter.lifetime = 5.0;
    second_emitter.simulation_space = ParticleSimulationSpace3D::Local;
    second_emitter.trail = Some(ParticleTrail3D::default());

    let mut scene = SceneGraph::new(4);
    let first_owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(first_owner, first_emitter).unwrap();
    let second_owner = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::new(10.0, 0.0, 0.0),
                ..Transform::default()
            },
        )
        .unwrap();
    scene
        .insert_component(second_owner, second_emitter)
        .unwrap();
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    assert_eq!(system.len(), 2);
    assert_eq!(system.trail_strips().len(), 2);

    // Move both emitter nodes: Local particles (and their trails) follow.
    for owner in [first_owner, second_owner] {
        let mut transform = scene.local(owner).unwrap();
        transform.translation.x += 1.0;
        scene.set_local(owner, transform).unwrap();
    }
    system.step(&scene, 0.25).unwrap();
    assert_eq!(system.len(), 2);
    let strips = system.trail_strips();
    assert_eq!(strips.len(), 2);

    // The first emitter's shorter-lived particle expires; the second emitter's
    // particle, its trail and its CustomData payload all compact to index 0.
    system.step(&scene, 0.3).unwrap();
    assert_eq!(system.len(), 1);
    assert_eq!(system.particle_custom_data(0), Some(&second));
    let particle = system.particles()[0];
    assert_eq!(particle.position, [11.0, 0.0, 0.0]);
    let strips = system.trail_strips();
    assert_eq!(strips.len(), 1);
    assert_eq!(strips[0].particle_index, 0);
    assert_eq!(
        strips[0].points.last().unwrap().position,
        particle.position,
        "the surviving trail belongs to the surviving particle"
    );
}

#[test]
fn custom_data_trigger_kill_clears_slot_and_trigger_children_get_target_data() {
    // kill_on_enter removes the particle and its payload slot.
    let data = payload();
    let mut killer = emitter_with(vec![
        custom_data_module(data),
        trigger_kill_on_enter([2.0, 0.0, 0.0]),
    ]);
    killer.lifetime = 10.0;
    killer.speed = 4.0;
    killer.direction = Some([1.0, 0.0, 0.0]);
    killer.cone_angle = Some(0.0);
    let (scene, _) = scene_with(killer);
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    assert_eq!(system.particle_custom_data(0), Some(&data));
    system.step(&scene, 0.25).unwrap(); // x = 1.0, outside the sphere
    assert_eq!(system.len(), 1);
    assert_eq!(system.particle_custom_data(0), Some(&data));
    system.step(&scene, 0.125).unwrap(); // x = 1.5, inside -> Enter + kill
    assert!(system.is_empty());
    assert!(system.custom_data().is_empty());
    assert_eq!(system.particle_custom_data(0), None);

    // A particle spawned by Trigger emit_on_enter receives the target emitter's
    // spawn-time CustomData payload.
    let parent_data = payload();
    let child_data = second_payload();
    let mut child = named_emitter("custom_child");
    child.lifetime = 10.0;
    child.modules = vec![custom_data_module(child_data)];
    let mut parent = emitter_with(vec![
        custom_data_module(parent_data),
        ParticleModule3D::Trigger {
            shape: ParticleFieldShape3D::Sphere { radius: 1.0 },
            offset: [2.0, 0.0, 0.0],
            kill_on_enter: false,
            kill_on_exit: false,
            emit_on_enter: Some("custom_child".to_owned()),
            emit_on_exit: None,
            emit_count: 1,
            emit_max_depth: 1,
            emit_inherit_velocity: 0.0,
        },
    ]);
    parent.lifetime = 10.0;
    parent.speed = 4.0;
    parent.direction = Some([1.0, 0.0, 0.0]);
    parent.cone_angle = Some(0.0);
    let mut scene = SceneGraph::new(4);
    let child_owner = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::new(5.0, 0.0, 0.0),
                ..Transform::default()
            },
        )
        .unwrap();
    scene.insert_component(child_owner, child).unwrap();
    let parent_owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(parent_owner, parent).unwrap();
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    assert_eq!(system.len(), 1);
    assert_eq!(system.particle_custom_data(0), Some(&parent_data));
    system.step(&scene, 0.25).unwrap(); // outside
    system.step(&scene, 0.125).unwrap(); // Enter -> emit child
    assert_eq!(system.len(), 2);
    let expected = [Some(parent_data), Some(child_data)];
    assert_eq!(system.custom_data(), &expected[..]);
}

#[test]
fn custom_data_emit_params_override_and_validation() {
    let emitter_data = payload();
    let explicit = second_payload();
    let (scene, owner) = scene_with(emitter_with(vec![custom_data_module(emitter_data)]));
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    assert_eq!(system.len(), 1, "activation burst particle");
    assert_eq!(
        system
            .emit(owner, &ParticleEmitParams3D::default())
            .unwrap(),
        1
    );
    assert_eq!(system.particle_custom_data(0), Some(&emitter_data));
    assert_eq!(system.particle_custom_data(1), Some(&emitter_data));

    let params = ParticleEmitParams3D {
        count: 2,
        custom_data: Some(explicit),
        ..ParticleEmitParams3D::default()
    };
    assert!(params.valid());
    assert_eq!(system.emit(owner, &params).unwrap(), 2);
    assert_eq!(system.particle_custom_data(2), Some(&explicit));
    assert_eq!(system.particle_custom_data(3), Some(&explicit));
    let expected = [
        Some(emitter_data),
        Some(emitter_data),
        Some(explicit),
        Some(explicit),
    ];
    assert_eq!(system.custom_data(), &expected[..]);

    // Explicit payload works even when the emitter has no CustomData module.
    let (scene, owner) = scene_with(emitter_with(Vec::new()));
    let mut plain = ParticleSystem::build(&scene, 8).unwrap();
    plain.emit(owner, &ParticleEmitParams3D::default()).unwrap();
    assert_eq!(plain.particle_custom_data(0), None);
    assert_eq!(plain.particle_custom_data(1), None);
    assert_eq!(plain.emit(owner, &params).unwrap(), 2);
    assert_eq!(plain.particle_custom_data(2), Some(&explicit));
    assert_eq!(plain.particle_custom_data(3), Some(&explicit));

    // The serde default is `None` and an explicit JSON payload round-trips.
    let default: ParticleEmitParams3D = serde_json::from_str("{}").unwrap();
    assert_eq!(default.custom_data, None);
    let json = r#"{"count":1,"custom_data":[[1.0,2.0,3.0,4.0],[5.0,6.0,7.0,8.0],[-1.0,0.0,0.5,-0.5],[0.0,0.0,0.0,0.0]]}"#;
    let decoded: ParticleEmitParams3D = serde_json::from_str(json).unwrap();
    assert_eq!(
        decoded.custom_data,
        Some([
            [1.0, 2.0, 3.0, 4.0],
            [5.0, 6.0, 7.0, 8.0],
            [-1.0, 0.0, 0.5, -0.5],
            [0.0, 0.0, 0.0, 0.0],
        ])
    );
    assert!(decoded.valid());

    // Out-of-range explicit payloads are rejected before anything is created.
    let limit = ParticleModule3D::MAX_CUSTOM_DATA_COMPONENT;
    let invalid = [
        ParticleEmitParams3D {
            custom_data: Some([[limit + 1.0, 0.0, 0.0, 0.0], [0.0; 4], [0.0; 4], [0.0; 4]]),
            ..ParticleEmitParams3D::default()
        },
        ParticleEmitParams3D {
            custom_data: Some([[0.0; 4], [0.0, -limit - 1.0, 0.0, 0.0], [0.0; 4], [0.0; 4]]),
            ..ParticleEmitParams3D::default()
        },
        ParticleEmitParams3D {
            custom_data: Some([[0.0; 4], [0.0; 4], [0.0; 4], [f32::NAN, 0.0, 0.0, 0.0]]),
            ..ParticleEmitParams3D::default()
        },
    ];
    for invalid in invalid {
        assert!(!invalid.valid());
        assert!(plain.emit(owner, &invalid).is_err());
    }
    let before = plain.len();
    assert_eq!(before, 4, "rejected emits created nothing");
}

#[test]
fn custom_data_does_not_change_legacy_particle_bits_or_rng() {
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

    let mut with_data = base.clone();
    with_data.modules = vec![custom_data_module(payload())];
    let (plain_scene, _) = scene_with(base);
    let (data_scene, _) = scene_with(with_data);
    let mut plain = ParticleSystem::build(&plain_scene, 32).unwrap();
    let mut data = ParticleSystem::build(&data_scene, 32).unwrap();
    assert_eq!(plain.particles(), data.particles());
    assert_eq!(plain.next_particle_random, data.next_particle_random);
    assert_eq!(plain.next_sprite_random, data.next_sprite_random);
    assert_eq!(plain.seed, data.seed);
    assert_eq!(plain.particle_custom_data(0), None);
    assert!(data.particle_custom_data(0).is_some());

    for _ in 0..20 {
        plain.step(&plain_scene, 0.05).unwrap();
        data.step(&data_scene, 0.05).unwrap();
        assert_eq!(plain.particles(), data.particles());
        assert_eq!(plain.next_particle_random, data.next_particle_random);
        assert_eq!(plain.next_sprite_random, data.next_sprite_random);
        assert_eq!(plain.seed, data.seed);
        assert_eq!(plain.len(), data.len());
        for index in 0..data.len() {
            assert_eq!(
                data.particle_custom_data(index),
                Some(&payload()),
                "payload stays aligned on particle {index}"
            );
            assert_eq!(plain.particle_custom_data(index), None);
        }
    }
    assert!(!data.is_empty(), "scenario must keep particles alive");
}
