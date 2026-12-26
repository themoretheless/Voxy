//! Trigger module coverage: serde/validation, enter/exit crossings, spawn-inside
//! state, kill flags, offsets and rotated emitters, bounded event log, clear
//! and drain/reset, module ordering and reauthoring re-baseline.

use super::*;
use voxy_scene::Transform;

fn close(actual: f32, expected: f32, context: &str) -> bool {
    let close = (actual - expected).abs() <= 1.0e-4;
    assert!(close, "{context}: expected {expected}, got {actual}");
    close
}

fn sphere(radius: f32) -> ParticleFieldShape3D {
    ParticleFieldShape3D::Sphere { radius }
}

fn trigger(
    shape: ParticleFieldShape3D,
    offset: [f32; 3],
    kill_on_enter: bool,
    kill_on_exit: bool,
) -> ParticleModule3D {
    ParticleModule3D::Trigger {
        shape,
        offset,
        kill_on_enter,
        kill_on_exit,
        emit_on_enter: None,
        emit_on_exit: None,
        emit_count: 1,
        emit_max_depth: 1,
        emit_inherit_velocity: 0.0,
    }
}

#[allow(clippy::too_many_arguments)] // mirrors the authored Trigger fields in test tables
fn trigger_emitting(
    shape: ParticleFieldShape3D,
    offset: [f32; 3],
    kill_on_enter: bool,
    kill_on_exit: bool,
    emit_on_enter: Option<&str>,
    emit_on_exit: Option<&str>,
    emit_count: u32,
    emit_max_depth: u32,
    emit_inherit_velocity: f32,
) -> ParticleModule3D {
    ParticleModule3D::Trigger {
        shape,
        offset,
        kill_on_enter,
        kill_on_exit,
        emit_on_enter: emit_on_enter.map(str::to_owned),
        emit_on_exit: emit_on_exit.map(str::to_owned),
        emit_count,
        emit_max_depth,
        emit_inherit_velocity,
    }
}

fn trigger_target(name: &str, color: [f32; 4], size: f32, speed: f32) -> ParticleEmitter3D {
    let mut emitter = named_emitter(name);
    emitter.lifetime = 10.0;
    emitter.color = color;
    emitter.size = size;
    emitter.speed = speed;
    emitter.direction = Some([1.0, 0.0, 0.0]);
    emitter.cone_angle = Some(0.0);
    emitter
}

fn trigger_emit_scene(
    parent: ParticleEmitter3D,
    targets: impl IntoIterator<Item = (Vec3, ParticleEmitter3D)>,
) -> (SceneGraph, NodeId) {
    let mut scene = SceneGraph::new(8);
    for (translation, emitter) in targets {
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation,
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(owner, emitter).unwrap();
    }
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(owner, parent).unwrap();
    (scene, owner)
}

fn crossing_emitter(modules: Vec<ParticleModule3D>, speed: f32) -> ParticleEmitter3D {
    let mut emitter = module_emitter(0.0, modules);
    emitter.speed = speed;
    emitter.direction = Some([1.0, 0.0, 0.0]);
    emitter.cone_angle = Some(0.0);
    emitter
}

fn scene_with_rotated_emitter(
    rotation: glam::Quat,
    emitter: ParticleEmitter3D,
) -> (SceneGraph, NodeId, ParticleSystem) {
    let mut scene = SceneGraph::new(2);
    let owner = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::ZERO,
                rotation,
                scale: Vec3::ONE,
            },
        )
        .unwrap();
    scene.insert_component(owner, emitter).unwrap();
    let system = ParticleSystem::build(&scene, 4).unwrap();
    (scene, owner, system)
}

#[test]
fn trigger_serde_defaults_type_name_and_validation_bounds() {
    let default: ParticleModule3D =
        serde_json::from_str(r#"{"type":"trigger","shape":{"type":"sphere","radius":2.0}}"#)
            .unwrap();
    assert_eq!(default, trigger(sphere(2.0), [0.0; 3], false, false));
    assert!(default.valid());
    assert_eq!(serde_json::to_value(&default).unwrap()["type"], "trigger");
    assert!(
        serde_json::from_str::<ParticleModule3D>(
            r#"{"type":"trigger","shape":{"type":"sphere","radius":2.0},"bogus":1}"#
        )
        .is_err()
    );
    assert!(
        serde_json::from_str::<ParticleModule3D>(r#"{"type":"trigger"}"#).is_err(),
        "shape is required"
    );

    let full: ParticleModule3D = serde_json::from_str(
        r#"{"type":"trigger","shape":{"type":"box","half_extents":[1.0,2.0,3.0]},"offset":[4.0,5.0,6.0],"kill_on_enter":true,"kill_on_exit":true}"#,
    )
    .unwrap();
    assert_eq!(
        full,
        trigger(
            ParticleFieldShape3D::Box {
                half_extents: [1.0, 2.0, 3.0],
            },
            [4.0, 5.0, 6.0],
            true,
            true,
        )
    );
    assert!(full.valid());
    let json = serde_json::to_string(&full).unwrap();
    assert_eq!(
        serde_json::from_str::<ParticleModule3D>(&json).unwrap(),
        full
    );

    for invalid in [
        trigger(sphere(0.0), [0.0; 3], false, false),
        trigger(sphere(1.0), [1000.1, 0.0, 0.0], false, false),
        trigger(sphere(1.0), [f32::NAN, 0.0, 0.0], false, false),
        trigger(
            ParticleFieldShape3D::Box {
                half_extents: [1.0, 0.0, 1.0],
            },
            [0.0; 3],
            false,
            false,
        ),
    ] {
        assert!(!invalid.valid(), "{invalid:?}");
    }
    assert!(trigger(sphere(1.0), [1000.0, -1000.0, 1000.0], true, true).valid());

    let valid = trigger(sphere(1.0), [2.0, 0.0, 0.0], false, false);
    let (scene, owner, _) = module_scene([0.0; 3], crossing_emitter(vec![valid], 4.0));
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    assert!(
        system
            .set_emitter(
                owner,
                crossing_emitter(vec![trigger(sphere(0.0), [0.0; 3], false, false)], 4.0)
            )
            .is_err()
    );
}

#[test]
fn trigger_enter_and_exit_fire_once_per_crossing() {
    let module = trigger(sphere(1.0), [2.0, 0.0, 0.0], false, false);
    let (scene, owner, mut system) = module_scene([0.0; 3], crossing_emitter(vec![module], 4.0));

    system.step(&scene, 0.25).unwrap(); // x = 1.0, right on the boundary (outside)
    assert!(system.trigger_events().is_empty());

    system.step(&scene, 0.125).unwrap(); // x = 1.5, inside
    let events = system.trigger_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, ParticleTriggerKind3D::Enter);
    assert_eq!(events[0].position, [1.5, 0.0, 0.0]);
    assert_eq!(events[0].owner, owner);
    assert_eq!(events[0].emitter, 0);
    assert_eq!(events[0].particle, 0);
    assert_eq!(events[0].module, 0);
    assert!(!events[0].killed);

    // Staying inside logs nothing.
    system.step(&scene, 0.125).unwrap(); // 2.0
    system.step(&scene, 0.125).unwrap(); // 2.5
    assert_eq!(system.trigger_events().len(), 1);

    system.step(&scene, 0.125).unwrap(); // 3.0, boundary (outside) -> Exit
    let events = system.trigger_events();
    assert_eq!(events.len(), 2);
    assert_eq!(events[1].kind, ParticleTriggerKind3D::Exit);
    assert_eq!(events[1].position, [3.0, 0.0, 0.0]);
    assert!(!events[1].killed);

    // Once outside there is no repeated Exit.
    system.step(&scene, 0.125).unwrap();
    assert_eq!(system.trigger_events().len(), 2);

    // drain empties the log but keeps the containment state.
    let drained = system.drain_trigger_events();
    assert_eq!(drained.len(), 2);
    assert!(system.trigger_events().is_empty());
    system.step(&scene, 0.125).unwrap();
    assert!(system.trigger_events().is_empty());
}

#[test]
fn trigger_spawned_inside_starts_inside_and_logs_only_the_exit() {
    let module = trigger(sphere(1.0), [0.0; 3], false, false);
    let (scene, _, mut system) = module_scene([2.0, 0.0, 0.0], crossing_emitter(vec![module], 4.0));
    assert_eq!(system.len(), 1, "spawned at the volume centre");

    system.step(&scene, 0.25).unwrap(); // x = 3.0 boundary -> outside
    let events = system.trigger_events();
    assert_eq!(events.len(), 1, "no Enter for the birth, one Exit");
    assert_eq!(events[0].kind, ParticleTriggerKind3D::Exit);
    assert_eq!(events[0].position, [3.0, 0.0, 0.0]);
    assert!(!events[0].killed);
}

#[test]
fn trigger_expiry_inside_logs_no_synthetic_exit() {
    let module = trigger(sphere(1.0), [0.0; 3], false, false);
    let mut emitter = module_emitter(0.0, vec![module]);
    emitter.lifetime = 0.5;
    let (scene, _, mut system) = module_scene([2.0, 0.0, 0.0], emitter);
    system.step(&scene, 0.25).unwrap();
    assert_eq!(system.len(), 1, "inside volume, still alive");
    assert!(system.trigger_events().is_empty());
    system.step(&scene, 0.25).unwrap();
    assert!(system.is_empty(), "lifetime expired inside the volume");
    assert!(
        system.trigger_events().is_empty(),
        "no synthetic Exit on expiry"
    );
}

#[test]
fn trigger_kill_on_enter_and_kill_on_exit_end_the_particle() {
    let (scene, _, mut entering) = module_scene(
        [0.0; 3],
        crossing_emitter(
            vec![trigger(sphere(1.0), [2.0, 0.0, 0.0], true, false)],
            4.0,
        ),
    );
    entering.step(&scene, 0.25).unwrap(); // 1.0 outside
    assert_eq!(entering.len(), 1);
    entering.step(&scene, 0.125).unwrap(); // 1.5 inside -> Enter, killed
    assert!(entering.is_empty(), "kill_on_enter removes the particle");
    let events = entering.trigger_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, ParticleTriggerKind3D::Enter);
    assert!(events[0].killed);
    entering.step(&scene, 0.125).unwrap();
    assert_eq!(entering.trigger_events().len(), 1, "no further events");

    let (scene, _, mut exiting) = module_scene(
        [2.0, 0.0, 0.0],
        crossing_emitter(vec![trigger(sphere(1.0), [0.0; 3], false, true)], 4.0),
    );
    exiting.step(&scene, 0.25).unwrap(); // x = 3.0 leaving -> Exit, killed
    assert!(exiting.is_empty(), "kill_on_exit removes the particle");
    let events = exiting.trigger_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, ParticleTriggerKind3D::Exit);
    assert!(events[0].killed);
}

#[test]
fn trigger_volume_follows_emitter_translation_offset_and_rotation() {
    // Emitter translated to x = 10 with a +5 offset: the sphere centre is 15.
    let module = trigger(sphere(1.0), [5.0, 0.0, 0.0], false, false);
    let (scene, _, mut system) =
        module_scene([10.0, 0.0, 0.0], crossing_emitter(vec![module], 4.0));
    for _ in 0..4 {
        system.step(&scene, 0.25).unwrap(); // 11..14, still outside
    }
    assert!(system.trigger_events().is_empty());
    system.step(&scene, 0.25).unwrap(); // 15, inside
    assert_eq!(system.trigger_events().len(), 1);
    assert_eq!(system.trigger_events()[0].position, [15.0, 0.0, 0.0]);
    assert_eq!(
        system.trigger_events()[0].kind,
        ParticleTriggerKind3D::Enter
    );
    system.step(&scene, 0.25).unwrap(); // 16 boundary -> Exit
    assert_eq!(system.trigger_events().len(), 2);
    assert_eq!(system.trigger_events()[1].position, [16.0, 0.0, 0.0]);
    assert_eq!(system.trigger_events()[1].kind, ParticleTriggerKind3D::Exit);

    // Emitter rotated +90 degrees about Y maps local [2,0,0] to world (0,0,-2).
    let module = trigger(
        ParticleFieldShape3D::Box {
            half_extents: [0.5, 0.5, 0.5],
        },
        [2.0, 0.0, 0.0],
        false,
        false,
    );
    let mut emitter = module_emitter(0.0, vec![module]);
    emitter.speed = 4.0;
    emitter.direction = Some([0.0, 0.0, -1.0]);
    emitter.cone_angle = Some(0.0);
    let (scene, _, mut system) = scene_with_rotated_emitter(
        glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        emitter,
    );
    system.step(&scene, 0.25).unwrap(); // z = -1.0, outside
    assert!(system.trigger_events().is_empty());
    system.step(&scene, 0.25).unwrap(); // z = -2.0, inside the rotated volume
    assert_eq!(system.trigger_events().len(), 1);
    assert_eq!(
        system.trigger_events()[0].kind,
        ParticleTriggerKind3D::Enter
    );
    assert_eq!(system.trigger_events()[0].position, [0.0, 0.0, -2.0]);
    system.step(&scene, 0.25).unwrap(); // z = -3.0, outside
    assert_eq!(system.trigger_events().len(), 2);
    assert_eq!(system.trigger_events()[1].kind, ParticleTriggerKind3D::Exit);
    assert!(close(
        system.trigger_events()[1].position[2],
        -3.0,
        "exit z"
    ));
}

#[test]
fn trigger_event_log_keeps_only_the_latest_events_at_the_cap() {
    let module = trigger(sphere(0.5), [1.0, 0.0, 0.0], false, false);
    let mut emitter = crossing_emitter(vec![module], 4.0);
    emitter.initial_burst = 300;
    let mut scene = SceneGraph::new(2);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(owner, emitter).unwrap();
    let mut system = ParticleSystem::build(&scene, 512).unwrap();
    assert_eq!(system.len(), 300);

    system.step(&scene, 0.25).unwrap(); // x = 1.0: all 300 enter
    assert_eq!(system.trigger_events().len(), MAX_TRIGGER_EVENTS);
    assert!(
        system
            .trigger_events()
            .iter()
            .all(|event| event.kind == ParticleTriggerKind3D::Enter)
    );
    assert_eq!(
        system.trigger_events()[0].particle,
        (300 - MAX_TRIGGER_EVENTS) as u32,
        "oldest events were dropped"
    );
    assert_eq!(system.trigger_events().last().unwrap().particle, 299);
    assert_eq!(system.drain_trigger_events().len(), MAX_TRIGGER_EVENTS);

    system.step(&scene, 0.25).unwrap(); // x = 2.0: all 300 exit
    assert_eq!(system.trigger_events().len(), MAX_TRIGGER_EVENTS);
    assert!(
        system
            .trigger_events()
            .iter()
            .all(|event| event.kind == ParticleTriggerKind3D::Exit)
    );
    assert_eq!(system.trigger_events()[0].particle, 44);
    assert_eq!(system.trigger_events().last().unwrap().particle, 299);
}

#[test]
fn trigger_clear_drain_and_clear_events_reset_the_log_and_state() {
    let module = trigger(sphere(1.0), [2.0, 0.0, 0.0], false, false);
    let (scene, owner, mut system) = module_scene([0.0; 3], crossing_emitter(vec![module], 4.0));
    system.step(&scene, 0.25).unwrap(); // 1.0
    system.step(&scene, 0.125).unwrap(); // 1.5 -> Enter
    assert_eq!(system.trigger_events().len(), 1);

    system.clear_trigger_events();
    assert!(system.trigger_events().is_empty());
    system.step(&scene, 0.125).unwrap(); // 2.0, still inside: no new event
    assert!(system.trigger_events().is_empty());
    system.step(&scene, 0.125).unwrap(); // 2.5
    system.step(&scene, 0.125).unwrap(); // 3.0 -> Exit
    assert_eq!(system.trigger_events().len(), 1);
    assert_eq!(system.trigger_events()[0].kind, ParticleTriggerKind3D::Exit);
    assert_eq!(system.drain_trigger_events().len(), 1);
    assert!(system.trigger_events().is_empty());

    // clear() resets the particles, their containment bits and the events.
    system.clear();
    assert!(system.is_empty());
    assert!(system.trigger_events().is_empty());
    assert_eq!(system.burst(&scene, owner, 1).unwrap(), 1);
    system.step(&scene, 0.25).unwrap(); // 1.0, boundary outside
    system.step(&scene, 0.25).unwrap(); // 2.0 -> fresh Enter
    assert_eq!(system.trigger_events().len(), 1);
    assert_eq!(
        system.trigger_events()[0].kind,
        ParticleTriggerKind3D::Enter
    );
}

#[test]
fn trigger_events_are_deterministic() {
    let module = trigger(sphere(1.0), [2.0, 0.0, 0.0], false, false);
    let (scene, _, mut first) = module_scene([0.0; 3], crossing_emitter(vec![module], 4.0));
    let mut second = ParticleSystem::build(&scene, 4).unwrap();
    for step in 0..10 {
        first.step(&scene, 0.125).unwrap();
        second.step(&scene, 0.125).unwrap();
        assert_eq!(first.particles(), second.particles(), "step {step}");
        assert_eq!(
            first.trigger_events(),
            second.trigger_events(),
            "step {step}"
        );
    }
    assert!(!first.trigger_events().is_empty());
}

#[test]
fn trigger_modules_are_authored_order_and_kill_stops_later_modules() {
    let near = trigger(sphere(0.5), [1.0, 0.0, 0.0], false, false);
    let far = trigger(sphere(0.5), [3.0, 0.0, 0.0], false, false);
    let (scene, _, mut system) = module_scene(
        [0.0; 3],
        crossing_emitter(vec![near.clone(), far.clone()], 4.0),
    );
    let mut kinds = Vec::new();
    for _ in 0..4 {
        system.step(&scene, 0.25).unwrap();
        if let Some(event) = system.trigger_events().last() {
            kinds.push((event.module, event.kind));
        }
    }
    assert_eq!(
        kinds,
        vec![
            (0, ParticleTriggerKind3D::Enter),
            (0, ParticleTriggerKind3D::Exit),
            (1, ParticleTriggerKind3D::Enter),
            (1, ParticleTriggerKind3D::Exit),
        ]
    );

    // Two overlapping volumes: a kill in module 0 stops module 1 for that
    // particle in the same step.
    let killer = trigger(sphere(0.5), [1.0, 0.0, 0.0], true, false);
    let also = trigger(sphere(0.5), [1.0, 0.0, 0.0], false, false);
    let (scene, _, mut system) = module_scene([0.0; 3], crossing_emitter(vec![killer, also], 4.0));
    system.step(&scene, 0.25).unwrap();
    assert!(system.is_empty());
    let events = system.trigger_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].module, 0);
    assert!(events[0].killed);
}

#[test]
fn trigger_samples_endpoints_only_and_does_not_report_a_swept_crossing() {
    let module = trigger(sphere(0.5), [2.0, 0.0, 0.0], false, false);
    let (scene, _, mut system) = module_scene([0.0; 3], crossing_emitter(vec![module], 16.0));
    system.step(&scene, 0.25).unwrap(); // jumps straight from 0 to 4 through the volume
    assert!(system.trigger_events().is_empty());
    assert!(close(
        system.particles()[0].position[0],
        4.0,
        "endpoint outside"
    ));
    for _ in 0..4 {
        system.step(&scene, 0.25).unwrap();
    }
    assert!(system.trigger_events().is_empty());
}

#[test]
fn reauthoring_a_trigger_rebaselines_state_without_fabricating_a_crossing() {
    let module = trigger(sphere(1.0), [2.0, 0.0, 0.0], false, false);
    let (mut scene, owner, mut system) =
        module_scene([0.0; 3], crossing_emitter(vec![module], 4.0));
    system.step(&scene, 0.25).unwrap(); // 1.0
    system.step(&scene, 0.125).unwrap(); // 1.5 -> Enter
    assert_eq!(system.trigger_events().len(), 1);
    system.drain_trigger_events();

    // A sync with the same module list keeps the containment state: staying
    // inside does not fabricate another Enter.
    system.sync(&scene).unwrap();
    system.step(&scene, 0.125).unwrap(); // 2.0, still inside
    assert!(system.trigger_events().is_empty());

    // set_emitter moves the volume away: the state is re-baselined to the
    // particle's current position, so no Exit is fabricated.
    let moved = crossing_emitter(
        vec![trigger(sphere(1.0), [5.0, 0.0, 0.0], false, false)],
        4.0,
    );
    assert!(system.set_emitter(owner, moved.clone()).unwrap());
    system.step(&scene, 0.125).unwrap(); // 2.5, outside the new volume
    assert!(system.trigger_events().is_empty());
    for _ in 0..3 {
        system.step(&scene, 0.125).unwrap(); // 3.0, 3.5, 4.0
    }
    assert!(system.trigger_events().is_empty());
    system.step(&scene, 0.125).unwrap(); // 4.5 -> Enter the relocated volume
    assert_eq!(system.trigger_events().len(), 1);
    assert_eq!(
        system.trigger_events()[0].kind,
        ParticleTriggerKind3D::Enter
    );
    assert_eq!(system.trigger_events()[0].position, [4.5, 0.0, 0.0]);
    system.drain_trigger_events();

    // The same re-baseline happens for the sync path when the modules change.
    let mut relocated = moved;
    relocated.modules = vec![trigger(sphere(1.0), [10.0, 0.0, 0.0], false, false)];
    scene.insert_component(owner, relocated).unwrap();
    system.sync(&scene).unwrap();
    system.step(&scene, 0.125).unwrap(); // 5.0, outside the new volume
    assert!(system.trigger_events().is_empty());
    for _ in 0..9 {
        system.step(&scene, 0.125).unwrap(); // 5.5 .. 9.5
    }
    assert_eq!(system.trigger_events().len(), 1);
    assert_eq!(
        system.trigger_events()[0].kind,
        ParticleTriggerKind3D::Enter
    );
    assert_eq!(system.trigger_events()[0].position, [9.5, 0.0, 0.0]);
}

#[test]
fn trigger_emit_on_enter_and_exit_spawn_target_descriptor_children_at_the_particle() {
    let enter_target = trigger_target("enter_spark", [0.2, 0.4, 0.6, 1.0], 2.0, 1.0);
    let exit_target = trigger_target("exit_spark", [0.0, 0.0, 1.0, 1.0], 3.0, 2.0);
    let mut parent = crossing_emitter(
        vec![trigger_emitting(
            sphere(1.0),
            [2.0, 0.0, 0.0],
            false,
            false,
            Some("enter_spark"),
            Some("exit_spark"),
            2,
            1,
            0.0,
        )],
        4.0,
    );
    parent.name = Some("parent".into());
    parent.lifetime = 10.0;
    let (scene, _) = trigger_emit_scene(
        parent,
        [
            (Vec3::new(10.0, 0.0, 0.0), enter_target),
            (Vec3::new(-10.0, 0.0, 0.0), exit_target),
        ],
    );
    let mut system = ParticleSystem::build(&scene, 32).unwrap();
    assert_eq!(system.len(), 1);

    system.step(&scene, 0.25).unwrap(); // x = 1.0, boundary outside
    assert!(system.trigger_events().is_empty());
    assert_eq!(system.len(), 1);

    system.step(&scene, 0.125).unwrap(); // x = 1.5, Enter
    assert_eq!(system.len(), 3, "two enter children spawned");
    let events = system.trigger_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, ParticleTriggerKind3D::Enter);
    assert_eq!(events[0].position, [1.5, 0.0, 0.0]);
    assert!(!events[0].killed);
    assert!(system.collision_events().is_empty());
    for index in [1, 2] {
        let child = system.particles()[index];
        assert_eq!(
            child.position,
            [1.5, 0.0, 0.0],
            "children spawn at the triggering particle, not the target origin"
        );
        assert_eq!(child.velocity, [1.0, 0.0, 0.0], "enter target speed");
        assert_eq!(child.color, [0.2, 0.4, 0.6, 1.0], "enter target descriptor");
        assert!(close(child.size, 2.0, "enter target size"));
        assert!(close(child.lifetime, 10.0, "enter target lifetime"));
        assert_eq!(system.particle_depths[index], 1);
    }

    system.step(&scene, 0.125).unwrap(); // parent x = 2.0, inside
    system.step(&scene, 0.125).unwrap(); // parent x = 2.5, inside
    assert_eq!(system.trigger_events().len(), 1);
    assert_eq!(system.len(), 3);
    system.step(&scene, 0.125).unwrap(); // parent x = 3.0, boundary -> Exit
    assert_eq!(system.len(), 5, "two exit children spawned");
    let events = system.trigger_events();
    assert_eq!(events.len(), 2);
    assert_eq!(events[1].kind, ParticleTriggerKind3D::Exit);
    assert_eq!(events[1].position, [3.0, 0.0, 0.0]);
    assert!(!events[1].killed);
    for index in [3, 4] {
        let child = system.particles()[index];
        assert_eq!(child.position, [3.0, 0.0, 0.0]);
        assert_eq!(child.velocity, [2.0, 0.0, 0.0], "exit target speed");
        assert_eq!(child.color, [0.0, 0.0, 1.0, 1.0], "exit target descriptor");
        assert!(close(child.size, 3.0, "exit target size"));
        assert!(close(child.lifetime, 10.0, "exit target lifetime"));
        assert_eq!(system.particle_depths[index], 1);
    }
    assert!(close(
        system.particles()[1].position[0],
        1.875,
        "enter children first integrate on the following step"
    ));
}

#[test]
fn trigger_emit_inherits_a_fraction_of_the_parent_velocity() {
    let target = trigger_target("spark", [1.0; 4], 1.0, 1.0);
    let mut parent = crossing_emitter(
        vec![trigger_emitting(
            sphere(1.0),
            [2.0, 0.0, 0.0],
            false,
            false,
            Some("spark"),
            None,
            1,
            1,
            0.5,
        )],
        4.0,
    );
    parent.name = Some("parent".into());
    parent.lifetime = 10.0;
    let (scene, _) = two_emitter_scene(parent, target);
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    system.step(&scene, 0.25).unwrap();
    system.step(&scene, 0.125).unwrap();
    assert_eq!(system.len(), 2);
    let child = system.particles()[1];
    assert!(close(
        child.velocity[0],
        3.0,
        "target speed 1 + inherit 0.5 * parent speed 4"
    ));
    assert_eq!(system.particle_depths[1], 1);
    assert_eq!(child.position, [1.5, 0.0, 0.0]);
}

#[test]
fn trigger_emit_count_and_system_capacity_are_bounded() {
    // Count limits one firing when capacity is available.
    let target = trigger_target("spark", [1.0; 4], 1.0, 0.0);
    let mut parent = crossing_emitter(
        vec![trigger_emitting(
            sphere(1.0),
            [2.0, 0.0, 0.0],
            false,
            false,
            Some("spark"),
            None,
            3,
            1,
            0.0,
        )],
        4.0,
    );
    parent.name = Some("parent".into());
    parent.lifetime = 10.0;
    let (scene, _) = two_emitter_scene(parent.clone(), target.clone());
    let mut system = ParticleSystem::build(&scene, 32).unwrap();
    system.step(&scene, 0.25).unwrap();
    system.step(&scene, 0.125).unwrap();
    assert_eq!(system.len(), 4, "one parent plus emit_count = 3 children");

    // System capacity caps the same firing.
    let (scene, _) = two_emitter_scene(parent, target);
    let mut capped = ParticleSystem::build(&scene, 3).unwrap();
    assert_eq!(capped.len(), 1);
    capped.step(&scene, 0.25).unwrap();
    capped.step(&scene, 0.125).unwrap();
    assert_eq!(
        capped.len(),
        3,
        "capacity 3 leaves room for two of the emit_count = 3 children"
    );
    assert_eq!(capped.trigger_events().len(), 1);
}

#[test]
fn trigger_emit_max_depth_limits_child_generations() {
    let build = |b_max_depth: u32| {
        let mut b = named_emitter("b");
        b.lifetime = 10.0;
        b.speed = 8.0;
        b.direction = Some([1.0, 0.0, 0.0]);
        b.cone_angle = Some(0.0);
        b.modules = vec![trigger_emitting(
            sphere(1.0),
            [6.0, 0.0, 0.0],
            false,
            false,
            Some("c"),
            None,
            1,
            b_max_depth,
            0.0,
        )];
        let c = named_emitter("c");
        let mut a = named_emitter("a");
        a.initial_burst = 1;
        a.lifetime = 10.0;
        a.speed = 8.0;
        a.direction = Some([1.0, 0.0, 0.0]);
        a.cone_angle = Some(0.0);
        a.modules = vec![trigger_emitting(
            sphere(1.0),
            [2.0, 0.0, 0.0],
            false,
            false,
            Some("b"),
            None,
            1,
            2,
            0.0,
        )];
        let (scene, _) = trigger_emit_scene(a, [(Vec3::ZERO, b), (Vec3::ZERO, c)]);
        let system = ParticleSystem::build(&scene, 32).unwrap();
        (scene, system)
    };

    for (b_max_depth, expected_depths) in [(1_u32, vec![0_u32, 1]), (2, vec![0, 1, 2])] {
        let (scene, mut system) = build(b_max_depth);
        assert_eq!(system.len(), 1);
        system.step(&scene, 0.25).unwrap(); // a enters its volume, emits b (depth 1)
        assert_eq!(system.len(), 2, "max_depth {b_max_depth}: first generation");
        assert_eq!(system.particle_depths, vec![0, 1]);
        system.step(&scene, 0.25).unwrap(); // b is still outside its own volume
        assert_eq!(system.len(), 2);
        system.step(&scene, 0.25).unwrap(); // b enters -> may emit c (depth 2)
        assert_eq!(
            system.len(),
            expected_depths.len(),
            "max_depth {b_max_depth} bounds the second generation"
        );
        assert_eq!(system.particle_depths, expected_depths);
        // The parent entered at x = 2 and left at x = 4; the depth-1 child
        // entered the second volume at x = 6.
        assert_eq!(system.trigger_events().len(), 3);
        assert_eq!(system.trigger_events()[1].kind, ParticleTriggerKind3D::Exit);
        assert_eq!(
            system.trigger_events()[2].kind,
            ParticleTriggerKind3D::Enter
        );
        assert_eq!(system.trigger_events()[2].position, [6.0, 0.0, 0.0]);
        assert!(system.trigger_events().iter().all(|event| !event.killed));
        if b_max_depth == 2 {
            assert_eq!(system.particles()[2].position, [6.0, 0.0, 0.0]);
        }
    }
}

#[test]
fn trigger_emit_self_target_is_bounded_and_does_not_recurse_within_a_step() {
    let mut recur = named_emitter("recur");
    recur.lifetime = 10.0;
    recur.initial_burst = 1;
    recur.speed = 8.0;
    recur.direction = Some([1.0, 0.0, 0.0]);
    recur.cone_angle = Some(0.0);
    recur.modules = vec![trigger_emitting(
        sphere(1.0),
        [2.0, 0.0, 0.0],
        false,
        false,
        Some("recur"),
        None,
        2,
        ParticleSubEmitter3D::MAX_DEPTH,
        0.0,
    )];
    let mut scene = SceneGraph::new(2);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(owner, recur).unwrap();
    let mut system = ParticleSystem::build(&scene, 64).unwrap();
    assert_eq!(system.len(), 1);
    system.step(&scene, 0.25).unwrap(); // x = 2, Enter
    assert_eq!(
        system.len(),
        3,
        "one parent plus two children; children are not integrated in the same step"
    );
    assert_eq!(system.particle_depths, vec![0, 1, 1]);
    assert_eq!(system.trigger_events().len(), 1);
    for _ in 0..5 {
        system.step(&scene, 0.25).unwrap();
    }
    assert_eq!(system.len(), 3, "no unbounded self-emission cascade");
}

#[test]
fn trigger_emit_fires_on_the_same_transition_as_kill() {
    let target = trigger_target("spark", [0.1, 0.2, 0.3, 1.0], 2.0, 0.0);
    let mut parent = crossing_emitter(
        vec![trigger_emitting(
            sphere(1.0),
            [2.0, 0.0, 0.0],
            true,
            false,
            Some("spark"),
            None,
            1,
            1,
            0.0,
        )],
        4.0,
    );
    parent.name = Some("parent".into());
    parent.lifetime = 10.0;
    let (scene, _) = two_emitter_scene(parent, target);
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    system.step(&scene, 0.25).unwrap(); // x = 1.0, boundary outside
    assert_eq!(system.len(), 1);
    system.step(&scene, 0.125).unwrap(); // x = 1.5, Enter + kill_on_enter + emit

    let events = system.trigger_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, ParticleTriggerKind3D::Enter);
    assert!(events[0].killed, "the event reports the kill");
    assert_eq!(events[0].position, [1.5, 0.0, 0.0]);
    assert_eq!(
        system.len(),
        1,
        "the killed parent is replaced by its emitted child"
    );
    let child = system.particles()[0];
    assert_eq!(
        child.position,
        [1.5, 0.0, 0.0],
        "the child spawns at the transition position"
    );
    assert_eq!(child.color, [0.1, 0.2, 0.3, 1.0]);
    assert_eq!(system.particle_depths, vec![1]);
}

#[test]
fn trigger_emit_fields_serialize_and_validate_bounds() {
    let default: ParticleModule3D =
        serde_json::from_str(r#"{"type":"trigger","shape":{"type":"sphere","radius":2.0}}"#)
            .unwrap();
    let ParticleModule3D::Trigger {
        emit_on_enter,
        emit_on_exit,
        emit_count,
        emit_max_depth,
        emit_inherit_velocity,
        ..
    } = &default
    else {
        unreachable!("a trigger module deserialized");
    };
    assert_eq!(*emit_on_enter, None);
    assert_eq!(*emit_on_exit, None);
    assert_eq!(*emit_count, 1);
    assert_eq!(*emit_max_depth, 1);
    assert_eq!(*emit_inherit_velocity, 0.0);
    assert!(default.valid(), "legacy JSON uses neutral emit defaults");

    let emitting: ParticleModule3D = serde_json::from_str(
        r#"{"type":"trigger","shape":{"type":"sphere","radius":2.0},"emit_on_enter":"spark","emit_on_exit":"spark","emit_count":3,"emit_max_depth":2,"emit_inherit_velocity":0.5}"#,
    )
    .unwrap();
    assert_eq!(
        emitting,
        trigger_emitting(
            sphere(2.0),
            [0.0; 3],
            false,
            false,
            Some("spark"),
            Some("spark"),
            3,
            2,
            0.5,
        )
    );
    assert!(emitting.valid());
    let json = serde_json::to_string(&emitting).unwrap();
    assert!(json.contains(r#""emit_on_enter":"spark""#));
    assert_eq!(
        serde_json::from_str::<ParticleModule3D>(&json).unwrap(),
        emitting
    );

    let emit =
        |on_enter: Option<&str>, on_exit: Option<&str>, count: u32, depth: u32, inherit: f32| {
            trigger_emitting(
                sphere(1.0),
                [0.0; 3],
                false,
                false,
                on_enter,
                on_exit,
                count,
                depth,
                inherit,
            )
        };
    assert!(
        emit(
            Some("spark"),
            Some("spark"),
            ParticleSubEmitter3D::MAX_COUNT,
            ParticleSubEmitter3D::MAX_DEPTH,
            1.0,
        )
        .valid()
    );
    let long_target = "x".repeat(ParticleEmitter3D::MAX_NAME_LEN + 1);
    let invalid = [
        emit(Some(""), None, 1, 1, 0.0),
        emit(None, Some(long_target.as_str()), 1, 1, 0.0),
        emit(Some("spark"), None, 0, 1, 0.0),
        emit(
            Some("spark"),
            None,
            ParticleSubEmitter3D::MAX_COUNT + 1,
            1,
            0.0,
        ),
        emit(Some("spark"), None, 1, 0, 0.0),
        emit(
            Some("spark"),
            None,
            1,
            ParticleSubEmitter3D::MAX_DEPTH + 1,
            0.0,
        ),
        emit(Some("spark"), None, 1, 1, -0.01),
        emit(Some("spark"), None, 1, 1, 1.01),
        emit(Some("spark"), None, 1, 1, f32::NAN),
    ];
    for module in &invalid {
        assert!(!module.valid(), "{module:?}");
    }
}

#[test]
fn trigger_emit_targets_require_unique_active_emitters() {
    let missing = trigger_emitting(
        sphere(1.0),
        [0.0; 3],
        false,
        false,
        Some("ghost"),
        None,
        1,
        1,
        0.0,
    );
    let mut parent = module_emitter(0.0, vec![missing.clone()]);
    parent.name = Some("parent".into());
    parent.initial_burst = 0;
    let mut scene = SceneGraph::new(8);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(owner, parent.clone()).unwrap();
    assert!(
        ParticleSystem::build(&scene, 16).is_err(),
        "build rejects a missing trigger emit target"
    );
    let ghost = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(ghost, named_emitter("ghost"))
        .unwrap();
    let mut system = ParticleSystem::build(&scene, 16).unwrap();

    let mut bad = module_emitter(
        0.0,
        vec![trigger_emitting(
            sphere(1.0),
            [0.0; 3],
            false,
            false,
            Some("nobody"),
            None,
            1,
            1,
            0.0,
        )],
    );
    bad.name = Some("bad".into());
    assert!(
        system.set_emitter(owner, bad.clone()).is_err(),
        "set_emitter rejects an unknown target"
    );
    assert_eq!(
        system.emitter_count(),
        2,
        "the rejected replacement is not applied"
    );
    let orphan = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(orphan, bad).unwrap();
    assert!(
        system.sync(&scene).is_err(),
        "sync rejects an emitter with a missing target"
    );
}

#[test]
fn trigger_without_emit_fields_spawns_nothing() {
    let mut parent = crossing_emitter(
        vec![trigger(sphere(1.0), [2.0, 0.0, 0.0], false, false)],
        4.0,
    );
    parent.name = Some("parent".into());
    parent.lifetime = 10.0;
    let target = named_emitter("spark");
    let (scene, _) = two_emitter_scene(parent, target);
    let mut system = ParticleSystem::build(&scene, 16).unwrap();
    system.step(&scene, 0.25).unwrap();
    system.step(&scene, 0.125).unwrap(); // Enter
    assert_eq!(system.trigger_events().len(), 1);
    assert_eq!(
        system.len(),
        1,
        "a Trigger without emit targets spawns no children"
    );
}
