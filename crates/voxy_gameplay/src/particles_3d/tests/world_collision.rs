//! World-collision module coverage: serde/validation, floor and wall contact
//! response (bounce, dampen, lifetime loss, kill), layer filtering,
//! determinism, bounded query work, prewarm parity and legacy isolation.

use super::*;
use crate::{BoxCollider, CollisionLayers};
use voxy_scene::Transform;

fn close(actual: f32, expected: f32, context: &str) -> bool {
    let close = (actual - expected).abs() <= 1.0e-4;
    assert!(close, "{context}: expected {expected}, got {actual}");
    close
}

fn world_collision(bounce: f32, dampen: f32, lifetime_loss: f32, kill: bool) -> ParticleModule3D {
    ParticleModule3D::WorldCollision {
        bounce,
        dampen,
        lifetime_loss,
        kill,
        collides_with: None,
    }
}

/// The default module is a perfect, frictionless bounce with no lifetime loss.
fn default_world_collision() -> ParticleModule3D {
    world_collision(1.0, 0.0, 0.0, false)
}

/// Adds a floor with its top face at world `y = 0` (box centre `y = -0.5`).
fn add_floor(scene: &mut SceneGraph) -> NodeId {
    add_box(scene, [0.0, -0.5, 0.0], [20.0, 0.5, 20.0])
}

fn add_box(scene: &mut SceneGraph, translation: [f32; 3], half_extents: [f32; 3]) -> NodeId {
    let node = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::from_array(translation),
                ..Transform::default()
            },
        )
        .unwrap();
    scene
        .insert_component(node, BoxCollider { half_extents })
        .unwrap();
    node
}

/// Emitter at `translation` with one particle moving at `speed` along
/// `direction` (zero cone, zero gravity).
fn moving_emitter(
    translation: [f32; 3],
    direction: [f32; 3],
    speed: f32,
    modules: Vec<ParticleModule3D>,
) -> (SceneGraph, NodeId, ParticleSystem) {
    let mut emitter = module_emitter(0.0, modules);
    emitter.speed = speed;
    emitter.direction = Some(direction);
    emitter.cone_angle = Some(0.0);
    module_scene(translation, emitter)
}

#[test]
fn world_collision_serde_defaults_type_name_and_validation_bounds() {
    let default: ParticleModule3D = serde_json::from_str(r#"{"type":"world_collision"}"#).unwrap();
    assert_eq!(default, default_world_collision());
    assert!(default.valid());
    assert_eq!(
        serde_json::to_value(&default).unwrap()["type"],
        "world_collision"
    );
    assert!(
        serde_json::from_str::<ParticleModule3D>(r#"{"type":"world_collision","bogus":1}"#)
            .is_err()
    );
    assert!(
        serde_json::from_str::<ParticleModule3D>(r#"{"type":"world_collision","bounce":1.5}"#)
            .is_ok()
    );

    let layered: ParticleModule3D = serde_json::from_str(
        r#"{"type":"world_collision","bounce":0.25,"dampen":0.5,"lifetime_loss":1.5,"kill":true,"collides_with":{"membership":2,"mask":3}}"#,
    )
    .unwrap();
    assert_eq!(
        layered,
        ParticleModule3D::WorldCollision {
            bounce: 0.25,
            dampen: 0.5,
            lifetime_loss: 1.5,
            kill: true,
            collides_with: Some(CollisionLayers {
                membership: 2,
                mask: 3,
            }),
        }
    );
    assert!(layered.valid());
    let json = serde_json::to_string(&layered).unwrap();
    let restored: ParticleModule3D = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, layered);
    assert!(
        serde_json::from_str::<ParticleModule3D>(
            r#"{"type":"world_collision","collides_with":{"membership":2}}"#
        )
        .is_err()
    );

    let valid = [
        world_collision(0.0, 0.0, 0.0, false),
        world_collision(1.0, 1.0, 60.0, true),
        world_collision(0.5, 0.25, 0.5, true),
    ];
    for module in &valid {
        assert!(module.valid(), "{module:?}");
    }
    let invalid = [
        world_collision(-0.01, 0.0, 0.0, false),
        world_collision(1.01, 0.0, 0.0, false),
        world_collision(f32::NAN, 0.0, 0.0, false),
        world_collision(f32::INFINITY, 0.0, 0.0, false),
        world_collision(1.0, -0.01, 0.0, false),
        world_collision(1.0, 1.01, 0.0, false),
        world_collision(1.0, f32::NAN, 0.0, false),
        world_collision(1.0, 0.0, -0.01, false),
        world_collision(1.0, 0.0, 60.01, false),
        world_collision(1.0, 0.0, f32::NAN, false),
    ];
    for module in &invalid {
        assert!(!module.valid(), "{module:?}");
    }
    // An emitter carrying an invalid WorldCollision is rejected at build and
    // by set_emitter, like every other module.
    let (scene, owner, _) = moving_emitter(
        [0.0, 2.0, 0.0],
        [0.0, -1.0, 0.0],
        5.0,
        vec![valid[0].clone()],
    );
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    assert!(
        system
            .set_emitter(owner, {
                let mut emitter = module_emitter(0.0, vec![invalid[0].clone()]);
                emitter.speed = 5.0;
                emitter.direction = Some([0.0, -1.0, 0.0]);
                emitter.cone_angle = Some(0.0);
                emitter
            })
            .is_err()
    );
    let mut bad_scene = SceneGraph::new(2);
    let bad_owner = bad_scene.spawn(None, Transform::default()).unwrap();
    let mut bad_emitter = module_emitter(0.0, vec![invalid[1].clone()]);
    bad_emitter.initial_burst = 1;
    bad_scene.insert_component(bad_owner, bad_emitter).unwrap();
    assert!(ParticleSystem::build(&bad_scene, 8).is_err());
}

#[test]
fn world_collision_bounces_off_a_floor_with_restitution() {
    let (mut scene, _, mut system) = moving_emitter(
        [0.0, 2.0, 0.0],
        [0.0, -1.0, 0.0],
        5.0,
        vec![world_collision(0.5, 0.25, 0.0, false)],
    );
    add_floor(&mut scene);

    system.step(&scene, 0.25).unwrap();
    let above = system.particles()[0];
    assert!(close(above.position[1], 0.75, "falls 1.25 units"));
    assert!(close(above.velocity[1], -5.0, "still falling"));
    assert!(close(above.age, 0.25, "age"));

    system.step(&scene, 0.25).unwrap();
    let bounced = system.particles()[0];
    assert!(
        close(bounced.position[1], 1.0e-4, "pushed out of the floor face"),
        "position {:?}",
        bounced.position
    );
    assert!(close(bounced.position[0], 0.0, "x unchanged"));
    assert!(close(
        bounced.velocity[1],
        2.5,
        "restitution 0.5 reflects 5"
    ));
    assert!(close(bounced.age, 0.5, "age"));
    assert!(close(bounced.lifetime, 4.0, "no lifetime loss"));

    // The reflected particle leaves the floor: no contact on the next step.
    system.step(&scene, 0.25).unwrap();
    let leaving = system.particles()[0];
    assert!(close(leaving.position[1], 0.6251, "flies up after bounce"));
    assert!(close(leaving.velocity[1], 2.5, "velocity unchanged in air"));
}

#[test]
fn world_collision_dampens_tangential_velocity_on_an_oblique_contact() {
    let (mut scene, _, mut system) = moving_emitter(
        [0.0, 2.0, 0.0],
        [0.6, -0.8, 0.0],
        5.0,
        vec![world_collision(0.5, 0.25, 0.0, false)],
    );
    add_floor(&mut scene);
    for _ in 0..2 {
        system.step(&scene, 0.2).unwrap();
    }
    let above = system.particles()[0];
    assert!(close(above.position[1], 0.4, "before contact"));
    assert!(close(above.position[0], 1.2, "before contact x"));

    system.step(&scene, 0.2).unwrap();
    let bounced = system.particles()[0];
    assert!(close(bounced.position[0], 1.5, "contact at mid-segment"));
    assert!(close(bounced.position[1], 1.0e-4, "snapped to floor skin"));
    assert!(
        close(bounced.velocity[0], 2.25, "tangent dampen 0.25 keeps 75%"),
        "velocity {:?}",
        bounced.velocity
    );
    assert!(close(bounced.velocity[1], 2.0, "normal rebound 0.5 * 4"));
}

#[test]
fn world_collision_uses_the_contact_normal_for_walls_and_rotated_boxes() {
    // +X wall: box spans x = 1.5..2.5 with an exact -X entry normal.
    let (mut scene, _, mut system) = moving_emitter(
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        4.0,
        vec![default_world_collision()],
    );
    add_box(&mut scene, [2.0, 0.0, 0.0], [0.5, 5.0, 5.0]);
    system.step(&scene, 0.25).unwrap();
    assert!(close(system.particles()[0].position[0], 1.0, "before wall"));
    system.step(&scene, 0.25).unwrap();
    let bounced = system.particles()[0];
    assert!(close(
        bounced.position[0],
        1.4999,
        "pushed back from the wall"
    ));
    assert!(close(bounced.velocity[0], -4.0, "perfect -X wall bounce"));
    assert!(close(bounced.position[1], 0.0, "y untouched"));

    // A box rotated 45 degrees around Y: the entry normal is no longer an axis,
    // so the bounce must follow the query's world-space normal.
    let mut rotated = SceneGraph::new(4);
    let owner = rotated.spawn(None, Transform::default()).unwrap();
    let mut emitter = module_emitter(0.0, vec![default_world_collision()]);
    emitter.speed = 4.0;
    emitter.direction = Some([1.0, 0.0, 0.0]);
    emitter.cone_angle = Some(0.0);
    rotated.insert_component(owner, emitter).unwrap();
    let wall = rotated
        .spawn(
            None,
            Transform {
                translation: Vec3::new(2.0, 0.0, 0.0),
                rotation: glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_4),
                scale: Vec3::ONE,
            },
        )
        .unwrap();
    rotated
        .insert_component(
            wall,
            BoxCollider {
                half_extents: [0.5, 5.0, 5.0],
            },
        )
        .unwrap();
    let mut system = ParticleSystem::build(&rotated, 8).unwrap();
    let mut hit = None;
    for _ in 0..8 {
        system.step(&rotated, 0.05).unwrap();
        if system.particles()[0].velocity[2] > 0.5 {
            hit = Some(system.particles()[0]);
            break;
        }
    }
    let hit = hit.expect("rotated wall contact");
    let speed = Vec3::from_array(hit.velocity).length();
    assert!(close(speed, 4.0, "perfect bounce preserves speed"));
    assert!(
        hit.position[0] < 2.0,
        "bounced before the rotated wall centre"
    );
}

#[test]
fn world_collision_kill_removes_the_particle_on_the_first_contact() {
    let (mut scene, _, mut system) = moving_emitter(
        [0.0, 2.0, 0.0],
        [0.0, -1.0, 0.0],
        5.0,
        vec![world_collision(1.0, 0.0, 0.0, true)],
    );
    add_floor(&mut scene);
    system.step(&scene, 0.25).unwrap();
    assert_eq!(system.len(), 1, "no contact while above the floor");
    system.step(&scene, 0.25).unwrap();
    assert!(system.is_empty(), "kill removes the particle on contact");
    assert!(system.trigger_events().is_empty(), "no trigger events");
}

#[test]
fn world_collision_lifetime_loss_shrinks_lifetime_and_can_end_the_particle() {
    let (mut scene, _, mut system) = moving_emitter(
        [0.0, 2.0, 0.0],
        [0.0, -1.0, 0.0],
        5.0,
        vec![world_collision(0.0, 0.0, 1.0, false)],
    );
    add_floor(&mut scene);
    system.step(&scene, 0.25).unwrap();
    system.step(&scene, 0.25).unwrap();
    let stopped = system.particles()[0];
    assert!(close(stopped.lifetime, 3.0, "one second lost"));
    assert!(close(
        stopped.age,
        0.5,
        "age is not touched by lifetime loss"
    ));
    assert!(close(
        stopped.velocity[1],
        0.0,
        "bounce 0 stops the normal speed"
    ));

    // Gravity brings it back onto the floor: a second contact loses another
    // second of lifetime.
    let mut second = module_emitter(-9.81, vec![world_collision(0.0, 0.0, 1.0, false)]);
    second.speed = 5.0;
    second.direction = Some([0.0, -1.0, 0.0]);
    second.cone_angle = Some(0.0);
    let (mut scene, _, mut system) = module_scene([0.0, 2.0, 0.0], second);
    add_floor(&mut scene);
    system.step(&scene, 0.25).unwrap();
    system.step(&scene, 0.25).unwrap();
    assert!(close(system.particles()[0].lifetime, 3.0, "first contact"));
    for _ in 0..4 {
        system.step(&scene, 0.05).unwrap();
        if system.is_empty() || system.particles()[0].lifetime < 3.0 {
            break;
        }
    }
    let after = system.particles()[0];
    assert!(
        after.lifetime < 3.0,
        "gravity re-contact loses more lifetime"
    );
    assert!(after.age <= after.lifetime + 1.0e-4);

    // A loss larger than the remaining lifetime removes the particle.
    let (mut scene, _, mut system) = moving_emitter(
        [0.0, 2.0, 0.0],
        [0.0, -1.0, 0.0],
        5.0,
        vec![world_collision(0.0, 0.0, 4.0, false)],
    );
    add_floor(&mut scene);
    system.step(&scene, 0.25).unwrap();
    assert_eq!(system.len(), 1);
    system.step(&scene, 0.25).unwrap();
    assert!(
        system.is_empty(),
        "lifetime loss clamps the lifetime and dies"
    );
}

#[test]
fn world_collision_ignores_a_zero_distance_hit_when_moving_away_from_a_face() {
    // Spawn exactly on the floor top (y = 0) moving up. A solid ray reports a
    // zero-distance outer hit there, but the particle is leaving the face, so
    // no contact (and no kill / lifetime loss) may be applied.
    let mut emitter = module_emitter(0.0, vec![world_collision(1.0, 0.0, 1.0, true)]);
    emitter.speed = 2.0;
    emitter.direction = Some([0.0, 1.0, 0.0]);
    emitter.cone_angle = Some(0.0);
    let (mut scene, _, mut system) = module_scene([0.0, 0.0, 0.0], emitter);
    add_floor(&mut scene);
    system.step(&scene, 0.25).unwrap();
    assert_eq!(system.len(), 1, "leaving a face is not a contact");
    assert!(close(system.particles()[0].position[1], 0.5, "flies up"));
    assert!(close(
        system.particles()[0].lifetime,
        4.0,
        "no lifetime loss"
    ));
}

#[test]
fn world_collision_detects_a_one_step_pass_through_at_the_entry_face() {
    // The 20 u/s particle would end at x = 5.0, past the wall (1.5..2.5): the
    // segment still resolves the entry face instead of the endpoint.
    let (mut scene, _, mut system) = moving_emitter(
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        20.0,
        vec![default_world_collision()],
    );
    add_box(&mut scene, [2.0, 0.0, 0.0], [0.5, 5.0, 5.0]);
    system.step(&scene, 0.25).unwrap();
    let particle = system.particles()[0];
    assert!(close(
        particle.position[0],
        1.4999,
        "snapped to the entry face"
    ));
    assert!(close(
        particle.velocity[0],
        -20.0,
        "bounced from the entry face"
    ));
}

#[test]
fn world_collision_ignores_a_particle_that_starts_inside_a_collider() {
    // The floor box spans y = -1..0. Spawning at its centre and moving down
    // only yields a started-inside exit hit, which is not an entry contact.
    let (mut scene, _, mut system) = moving_emitter(
        [0.0, -0.5, 0.0],
        [0.0, -1.0, 0.0],
        5.0,
        vec![world_collision(1.0, 0.0, 1.0, true)],
    );
    add_floor(&mut scene);
    system.step(&scene, 0.25).unwrap();
    assert_eq!(system.len(), 1, "starting inside is not a contact");
    assert!(close(
        system.particles()[0].position[1],
        -1.75,
        "passes through"
    ));
    assert!(close(
        system.particles()[0].velocity[1],
        -5.0,
        "velocity untouched"
    ));
    assert!(close(
        system.particles()[0].lifetime,
        4.0,
        "no lifetime loss"
    ));
}

#[test]
fn world_collision_layer_filter_skips_non_matching_colliders() {
    for (module_layers, should_bounce) in [
        (
            CollisionLayers {
                membership: 1,
                mask: 1,
            },
            false,
        ),
        (
            CollisionLayers {
                membership: 2,
                mask: 2,
            },
            true,
        ),
    ] {
        let module = ParticleModule3D::WorldCollision {
            bounce: 0.5,
            dampen: 0.0,
            lifetime_loss: 0.0,
            kill: false,
            collides_with: Some(module_layers),
        };
        let (mut scene, _, mut system) =
            moving_emitter([0.0, 2.0, 0.0], [0.0, -1.0, 0.0], 5.0, vec![module]);
        let floor = add_floor(&mut scene);
        scene
            .insert_component(
                floor,
                CollisionLayers {
                    membership: 2,
                    mask: 2,
                },
            )
            .unwrap();
        system.step(&scene, 0.25).unwrap();
        system.step(&scene, 0.25).unwrap();
        let particle = system.particles()[0];
        if should_bounce {
            assert!(close(
                particle.position[1],
                1.0e-4,
                "matching layer bounces"
            ));
            assert!(close(particle.velocity[1], 2.5, "matching layer reflects"));
        } else {
            assert!(close(
                particle.position[1],
                -0.5,
                "non-matching layer passes"
            ));
            assert!(close(particle.velocity[1], -5.0, "velocity untouched"));
        }
    }
}

#[test]
fn world_collision_is_deterministic_across_identical_systems() {
    let build = || {
        let (mut scene, _, system) = moving_emitter(
            [0.0, 2.0, 0.0],
            [0.6, -0.8, 0.0],
            5.0,
            vec![world_collision(0.5, 0.25, 0.1, false)],
        );
        add_floor(&mut scene);
        (scene, system)
    };
    let (scene_a, mut a) = build();
    let (scene_b, mut b) = build();
    for step in 0..12 {
        a.step(&scene_a, 0.05).unwrap();
        b.step(&scene_b, 0.05).unwrap();
        assert_eq!(a.particles(), b.particles(), "step {step}");
    }
}

#[test]
fn world_collision_query_budget_bounds_a_heavy_step() {
    // 64 colliders (one floor + 63 far decoys) cost 64 budget units per probe.
    // The per-step budget of 16384 therefore resolves exactly 256 contacts.
    let budget_contacts = WORLD_COLLISION_QUERY_BUDGET / 64;
    assert_eq!(budget_contacts, 256);

    let mut scene = SceneGraph::new(80);
    let owner = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::new(0.0, 2.0, 0.0),
                ..Transform::default()
            },
        )
        .unwrap();
    let mut emitter = module_emitter(0.0, vec![world_collision(0.5, 0.0, 0.0, false)]);
    emitter.speed = 5.0;
    emitter.direction = Some([0.0, -1.0, 0.0]);
    emitter.cone_angle = Some(0.0);
    emitter.initial_burst = budget_contacts as u32 + 144;
    emitter.lifetime = 10.0;
    scene.insert_component(owner, emitter).unwrap();
    add_floor(&mut scene);
    for index in 0..63 {
        add_box(
            &mut scene,
            [100.0 + index as f32 * 3.0, 30.0, 0.0],
            [0.5, 0.5, 0.5],
        );
    }
    assert_eq!(scene.active_components::<BoxCollider>().count(), 64);
    let mut system = ParticleSystem::build(&scene, 512).unwrap();
    assert_eq!(system.len(), 400);
    system.step(&scene, 0.25).unwrap();
    system.step(&scene, 0.25).unwrap();
    assert_eq!(system.len(), 400, "capped probes keep particles alive");

    let bounced = system
        .particles()
        .iter()
        .filter(|particle| particle.velocity[1] > 0.0)
        .count();
    assert_eq!(
        bounced, budget_contacts,
        "budget exhaustion deterministically skips the remaining probes"
    );
    assert!(
        system.particles()[budget_contacts..]
            .iter()
            .all(|particle| close(
                particle.position[1],
                -0.5,
                "unprobed particle falls through"
            ))
    );
}

#[test]
fn world_collision_does_not_run_without_the_module_and_legacy_emitters_ignore_colliders() {
    // A module-free emitter (identical to the legacy path) falls straight
    // through a scene collider: only WorldCollision opts into scene queries.
    let (mut scene, _, mut system) =
        moving_emitter([0.0, 2.0, 0.0], [0.0, -1.0, 0.0], 5.0, Vec::new());
    add_floor(&mut scene);
    system.step(&scene, 0.25).unwrap();
    system.step(&scene, 0.25).unwrap();
    let particle = system.particles()[0];
    assert!(close(
        particle.position[1],
        -0.5,
        "legacy path ignores colliders"
    ));
    assert!(close(
        particle.velocity[1],
        -5.0,
        "legacy velocity untouched"
    ));
}

#[test]
fn world_collision_runs_during_prewarm_when_a_scene_is_available() {
    // Prewarm compares byte-for-byte with the same fixed-step simulation: the
    // scene snapshot is passed through build and each prewarm substep.
    let mut emitter = module_emitter(0.0, vec![world_collision(0.5, 0.0, 0.0, false)]);
    emitter.speed = 5.0;
    emitter.direction = Some([0.0, -1.0, 0.0]);
    emitter.cone_angle = Some(0.0);
    emitter.lifetime = 5.0;
    emitter.rate = 4.0;
    emitter.duration = 0.5;
    emitter.looping = false;
    emitter.prewarm = true;
    let mut scene = SceneGraph::new(2);
    let owner = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::new(0.0, 2.0, 0.0),
                ..Transform::default()
            },
        )
        .unwrap();
    scene.insert_component(owner, emitter.clone()).unwrap();
    add_floor(&mut scene);
    let prewarmed = ParticleSystem::build(&scene, 64).unwrap();
    assert!(!prewarmed.is_empty());
    assert!(
        prewarmed
            .particles()
            .iter()
            .any(|particle| particle.velocity[1] > 0.0),
        "prewarm integrates the floor bounce"
    );

    let mut manual_emitter = emitter;
    manual_emitter.prewarm = false;
    let mut manual_scene = SceneGraph::new(2);
    let manual_owner = manual_scene
        .spawn(
            None,
            Transform {
                translation: Vec3::new(0.0, 2.0, 0.0),
                ..Transform::default()
            },
        )
        .unwrap();
    manual_scene
        .insert_component(manual_owner, manual_emitter.clone())
        .unwrap();
    add_floor(&mut manual_scene);
    let mut manual = ParticleSystem::build(&manual_scene, 64).unwrap();
    for dt in super::prewarm::prewarm_step_dts(&manual_emitter) {
        manual.step(&manual_scene, dt).unwrap();
    }
    assert_eq!(prewarmed.particles(), manual.particles());
}
