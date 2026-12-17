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
    }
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
