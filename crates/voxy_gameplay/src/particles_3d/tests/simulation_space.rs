//! Unity-style `simulation_space` coverage: serde defaults and validation,
//! World default parity, Local translation/rotation/scale following, velocity
//! rotation, trails, prewarm, teleport, zero dt, pause, reactivation, burst
//! catch-up, space switches, world-space gravity and world collision on the
//! followed world positions, and local sub-emitter spawn anchors.

use super::*;
use crate::BoxCollider;
use glam::Quat;
use voxy_scene::Transform;

fn close(actual: f32, expected: f32, context: &str) {
    assert!(
        (actual - expected).abs() <= 1.0e-4,
        "{context}: expected {expected}, got {actual}"
    );
}

fn close_vec(actual: [f32; 3], expected: [f32; 3], context: &str) {
    for axis in 0..3 {
        close(actual[axis], expected[axis], &format!("{context}[{axis}]"));
    }
}

/// One particle emitted along local +X at speed 2 with no gravity or modules.
fn moving_emitter(space: ParticleSimulationSpace3D) -> ParticleEmitter3D {
    let mut emitter = module_emitter(0.0, Vec::new());
    emitter.simulation_space = space;
    emitter.speed = 2.0;
    emitter.direction = Some([1.0, 0.0, 0.0]);
    emitter.cone_angle = Some(0.0);
    emitter.lifetime = 5.0;
    emitter.initial_burst = 1;
    emitter
}

fn scene_with(
    emitter: ParticleEmitter3D,
    translation: Vec3,
    rotation: Quat,
    scale: Vec3,
) -> (SceneGraph, NodeId, ParticleSystem) {
    let mut scene = SceneGraph::new(4);
    let owner = scene
        .spawn(
            None,
            Transform {
                translation,
                rotation,
                scale,
            },
        )
        .unwrap();
    scene.insert_component(owner, emitter).unwrap();
    let system = ParticleSystem::build(&scene, 16).unwrap();
    (scene, owner, system)
}

fn set_transform(
    scene: &mut SceneGraph,
    owner: NodeId,
    translation: Vec3,
    rotation: Quat,
    scale: Vec3,
) {
    scene
        .set_local(
            owner,
            Transform {
                translation,
                rotation,
                scale,
            },
        )
        .unwrap();
}

fn shift(scene: &mut SceneGraph, owner: NodeId, delta: Vec3) {
    let mut transform = scene.local(owner).unwrap();
    transform.translation += delta;
    scene.set_local(owner, transform).unwrap();
}

#[test]
fn simulation_space_serde_defaults_roundtrip_and_validation() {
    let default = ParticleEmitter3D::default();
    assert_eq!(default.simulation_space, ParticleSimulationSpace3D::World);
    assert_eq!(
        ParticleSimulationSpace3D::default(),
        ParticleSimulationSpace3D::World
    );
    assert!(default.valid());
    let default_json = serde_json::to_value(&default).unwrap();
    assert!(
        default_json.get("simulation_space").is_none(),
        "World is skipped so legacy serialization stays byte-identical"
    );

    let minimal: ParticleEmitter3D =
        serde_json::from_str(r#"{"rate":0.0,"lifetime":1.0,"speed":0.0}"#).unwrap();
    assert_eq!(minimal.simulation_space, ParticleSimulationSpace3D::World);
    assert!(minimal.valid());

    let local: ParticleEmitter3D = serde_json::from_str(
        r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"simulation_space":"local"}"#,
    )
    .unwrap();
    assert_eq!(local.simulation_space, ParticleSimulationSpace3D::Local);
    assert!(local.valid());
    let encoded = serde_json::to_string(&local).unwrap();
    assert!(
        encoded.contains(r#""simulation_space":"local""#),
        "{encoded}"
    );
    let restored: ParticleEmitter3D = serde_json::from_str(&encoded).unwrap();
    assert_eq!(restored, local);

    let world: ParticleEmitter3D = serde_json::from_str(
        r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"simulation_space":"world"}"#,
    )
    .unwrap();
    assert_eq!(world.simulation_space, ParticleSimulationSpace3D::World);
    assert!(
        !serde_json::to_string(&world)
            .unwrap()
            .contains("simulation_space")
    );

    for invalid in [
        r#"{"simulation_space":"custom"}"#,
        r#"{"simulation_space":"Local"}"#,
        r#"{"simulation_space":true}"#,
        r#"{"simulation_space":null}"#,
    ] {
        assert!(
            serde_json::from_str::<ParticleEmitter3D>(invalid).is_err(),
            "{invalid}"
        );
    }

    // Local descriptors are accepted by the same builder/validator gates.
    let (scene, _, _) = scene_with(
        moving_emitter(ParticleSimulationSpace3D::Local),
        Vec3::ZERO,
        Quat::IDENTITY,
        Vec3::ONE,
    );
    assert_eq!(scene.active_components::<ParticleEmitter3D>().count(), 1);
}

#[test]
fn local_particles_follow_emitter_translation_while_world_particles_stay() {
    let (mut local_scene, local_owner, mut local) = scene_with(
        moving_emitter(ParticleSimulationSpace3D::Local),
        Vec3::ZERO,
        Quat::IDENTITY,
        Vec3::ONE,
    );
    let (mut world_scene, world_owner, mut world) = scene_with(
        moving_emitter(ParticleSimulationSpace3D::World),
        Vec3::ZERO,
        Quat::IDENTITY,
        Vec3::ONE,
    );

    local.step(&local_scene, 0.25).unwrap();
    world.step(&world_scene, 0.25).unwrap();
    close_vec(
        local.particles()[0].position,
        [0.5, 0.0, 0.0],
        "local spawn step",
    );
    close_vec(
        world.particles()[0].position,
        [0.5, 0.0, 0.0],
        "world spawn step",
    );

    shift(&mut local_scene, local_owner, Vec3::new(3.0, 4.0, 0.0));
    shift(&mut world_scene, world_owner, Vec3::new(3.0, 4.0, 0.0));

    // Zero dt still follows the geometric delta, without integrating velocity
    // or ageing the particle.
    local.step(&local_scene, 0.0).unwrap();
    world.step(&world_scene, 0.0).unwrap();
    close_vec(
        local.particles()[0].position,
        [3.5, 4.0, 0.0],
        "local follows at dt=0",
    );
    close_vec(
        world.particles()[0].position,
        [0.5, 0.0, 0.0],
        "world stays at dt=0",
    );
    assert_eq!(local.particles()[0].age, 0.25);
    assert_eq!(world.particles()[0].age, 0.25);

    local.step(&local_scene, 0.25).unwrap();
    world.step(&world_scene, 0.25).unwrap();
    close_vec(
        local.particles()[0].position,
        [4.0, 4.0, 0.0],
        "local integrates after follow",
    );
    close_vec(
        world.particles()[0].position,
        [1.0, 0.0, 0.0],
        "world integrates unchanged",
    );
    close_vec(
        local.particles()[0].velocity,
        [2.0, 0.0, 0.0],
        "local velocity unchanged by translation",
    );
    close_vec(
        world.particles()[0].velocity,
        [2.0, 0.0, 0.0],
        "world velocity unchanged",
    );
}

#[test]
fn local_rotation_orbits_offsets_and_rotates_velocity() {
    let rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let new_origin = Vec3::new(2.0, -1.0, 0.5);
    let (mut scene, owner, mut system) = scene_with(
        moving_emitter(ParticleSimulationSpace3D::Local),
        Vec3::ZERO,
        Quat::IDENTITY,
        Vec3::ONE,
    );
    system.step(&scene, 0.25).unwrap();
    let before = system.particles()[0];
    close_vec(before.position, [0.5, 0.0, 0.0], "before rotation");
    close_vec(before.velocity, [2.0, 0.0, 0.0], "before rotation velocity");

    // Translate and rotate between ticks: the particle keeps its emitter-local
    // coordinate [0.5, 0, 0] and its local velocity [2, 0, 0].
    set_transform(&mut scene, owner, new_origin, rotation, Vec3::ONE);
    system.step(&scene, 0.25).unwrap();
    let after = system.particles()[0];
    let expected_local = Vec3::new(0.5, 0.0, 0.0) + Vec3::new(2.0, 0.0, 0.0) * 0.25;
    let expected_position = new_origin + rotation * expected_local;
    let expected_velocity = rotation * Vec3::new(2.0, 0.0, 0.0);
    close_vec(
        after.position,
        expected_position.to_array(),
        "rotated orbit position",
    );
    close_vec(
        after.velocity,
        expected_velocity.to_array(),
        "rotated velocity direction",
    );
    assert!(
        (expected_velocity - Vec3::new(2.0, 0.0, 0.0)).length() > 1.0,
        "rotation actually changed the direction"
    );
    assert!(
        (after.position[0] - before.position[0]).abs() > 1.0,
        "position moved"
    );
    // Local coordinate preserved: inverse rotation returns the local offset.
    let local_after = rotation.inverse() * (Vec3::from_array(after.position) - new_origin);
    close_vec(
        local_after.to_array(),
        expected_local.to_array(),
        "local coordinate preserved",
    );
    assert_eq!(after.age, 0.5);
    assert_eq!(after.lifetime, 5.0);
}

#[test]
fn local_uniform_scale_scales_offsets_and_velocities_not_particle_size() {
    let (mut scene, owner, mut system) = scene_with(
        moving_emitter(ParticleSimulationSpace3D::Local),
        Vec3::ZERO,
        Quat::IDENTITY,
        Vec3::ONE,
    );
    system.step(&scene, 0.25).unwrap();
    let before = system.particles()[0];
    close_vec(before.position, [0.5, 0.0, 0.0], "before scale");
    close_vec(before.velocity, [2.0, 0.0, 0.0], "before scale velocity");

    set_transform(
        &mut scene,
        owner,
        Vec3::ZERO,
        Quat::IDENTITY,
        Vec3::splat(2.0),
    );
    system.step(&scene, 0.0).unwrap();
    let scaled = system.particles()[0];
    close_vec(scaled.position, [1.0, 0.0, 0.0], "offset doubled");
    close_vec(scaled.velocity, [4.0, 0.0, 0.0], "velocity doubled");
    assert_eq!(scaled.size, before.size, "particle size is not scaled");
    assert_eq!(scaled.end_size, before.end_size);
    assert_eq!(scaled.lifetime, before.lifetime);
    assert_eq!(scaled.age, before.age);

    system.step(&scene, 0.25).unwrap();
    close_vec(
        system.particles()[0].position,
        [2.0, 0.0, 0.0],
        "scaled velocity integrates",
    );

    set_transform(&mut scene, owner, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE);
    system.step(&scene, 0.0).unwrap();
    let restored = system.particles()[0];
    close_vec(
        restored.position,
        [1.0, 0.0, 0.0],
        "offset returns with scale",
    );
    close_vec(
        restored.velocity,
        [2.0, 0.0, 0.0],
        "velocity returns with scale",
    );
    assert_eq!(restored.size, before.size);
    assert_eq!(restored.lifetime, before.lifetime);
}

#[test]
fn local_singular_scale_falls_back_to_translation_without_nan() {
    let (mut scene, owner, mut system) = scene_with(
        moving_emitter(ParticleSimulationSpace3D::Local),
        Vec3::ZERO,
        Quat::IDENTITY,
        Vec3::ONE,
    );
    system.step(&scene, 0.25).unwrap();
    close_vec(
        system.particles()[0].position,
        [0.5, 0.0, 0.0],
        "before collapse",
    );

    // A zero scale collapses offsets and velocity onto the new origin.
    set_transform(
        &mut scene,
        owner,
        Vec3::new(2.0, 0.0, 0.0),
        Quat::IDENTITY,
        Vec3::ZERO,
    );
    system.step(&scene, 0.0).unwrap();
    let collapsed = system.particles()[0];
    close_vec(
        collapsed.position,
        [2.0, 0.0, 0.0],
        "zero scale collapses offsets",
    );
    close_vec(
        collapsed.velocity,
        [0.0; 3],
        "zero scale collapses velocity",
    );
    assert!(
        collapsed.position.iter().all(|value| value.is_finite())
            && collapsed.velocity.iter().all(|value| value.is_finite()),
        "singular scale must not produce NaN"
    );

    // The previous transform is singular now: only its origin translation is
    // followed, deterministically, once the scale is restored.
    set_transform(
        &mut scene,
        owner,
        Vec3::new(3.0, 0.0, 0.0),
        Quat::IDENTITY,
        Vec3::ONE,
    );
    system.step(&scene, 0.0).unwrap();
    let restored = system.particles()[0];
    close_vec(
        restored.position,
        [3.0, 0.0, 0.0],
        "translation-only singular fallback",
    );
    assert!(restored.position.iter().all(|value| value.is_finite()));
}

#[test]
fn disabled_local_emitter_still_follows_while_particles_live() {
    let (mut scene, owner, mut system) = scene_with(
        moving_emitter(ParticleSimulationSpace3D::Local),
        Vec3::ZERO,
        Quat::IDENTITY,
        Vec3::ONE,
    );
    system.step(&scene, 0.25).unwrap();
    assert!(system.set_enabled(owner, false).unwrap());
    shift(&mut scene, owner, Vec3::new(4.0, 0.0, 0.0));
    system.step(&scene, 0.25).unwrap();
    // Emission stopped, but the existing particle follows and integrates.
    assert_eq!(system.len(), 1);
    close_vec(
        system.particles()[0].position,
        [5.0, 0.0, 0.0],
        "disabled local particle follows",
    );
    close_vec(
        system.particles()[0].velocity,
        [2.0, 0.0, 0.0],
        "disabled local velocity survives",
    );
}

#[test]
fn local_follow_handles_first_step_teleport_pause_and_clear() {
    let mut emitter = moving_emitter(ParticleSimulationSpace3D::Local);
    emitter.speed = 0.0;
    emitter.initial_burst = 1;
    let (mut scene, owner, mut system) = scene_with(emitter, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE);

    // A reposition before the first step is a delta from the activation transform.
    set_transform(
        &mut scene,
        owner,
        Vec3::new(100.0, -250.0, 30.0),
        Quat::IDENTITY,
        Vec3::ONE,
    );
    system.step(&scene, 0.0).unwrap();
    close_vec(
        system.particles()[0].position,
        [100.0, -250.0, 30.0],
        "first step teleport",
    );
    assert_eq!(system.particles()[0].age, 0.0);

    // Paused steps do nothing; the next unpaused step catches up to the node.
    system.set_paused(true);
    shift(&mut scene, owner, Vec3::new(5.0, 0.0, 0.0));
    system.step(&scene, 0.25).unwrap();
    close_vec(
        system.particles()[0].position,
        [100.0, -250.0, 30.0],
        "paused step does not move particles",
    );
    system.set_paused(false);
    system.step(&scene, 0.0).unwrap();
    close_vec(
        system.particles()[0].position,
        [105.0, -250.0, 30.0],
        "resume applies the accumulated delta",
    );

    // clear() resets follow tracking to the last observed world transform.
    let observed = system.emitters[0].world;
    system.clear();
    assert_eq!(system.emitters[0].local_world, observed);
    shift(&mut scene, owner, Vec3::new(1.0, 0.0, 0.0));
    system.step(&scene, 0.0).unwrap();
    assert!(system.is_empty());
    assert_eq!(
        system.emitters[0].local_world, system.emitters[0].world,
        "tracking follows the scene again after clear"
    );
}

#[test]
fn local_follow_applies_when_simulation_speed_is_zero() {
    let mut emitter = moving_emitter(ParticleSimulationSpace3D::Local);
    emitter.simulation_speed = 0.0;
    let (mut scene, owner, mut system) = scene_with(emitter, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE);
    shift(&mut scene, owner, Vec3::new(2.0, 0.0, 0.0));
    system.step(&scene, 0.25).unwrap();
    let particle = system.particles()[0];
    close_vec(
        particle.position,
        [2.0, 0.0, 0.0],
        "frame following is geometric, not simulation time",
    );
    close_vec(
        particle.velocity,
        [2.0, 0.0, 0.0],
        "spawn velocity is not integrated at speed 0",
    );
    assert_eq!(particle.age, 0.0, "frozen simulation time does not age");
}

#[test]
fn local_particles_follow_across_deactivation_and_reactivation() {
    let mut emitter = moving_emitter(ParticleSimulationSpace3D::Local);
    emitter.speed = 0.0;
    emitter.initial_burst = 1;
    let (mut scene, owner, mut system) = scene_with(emitter, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE);
    system.step(&scene, 0.0).unwrap();

    scene.set_active(owner, false).unwrap();
    system.sync(&scene).unwrap();
    shift(&mut scene, owner, Vec3::new(7.0, 0.0, 0.0));
    scene.set_active(owner, true).unwrap();
    system.sync(&scene).unwrap();
    assert_eq!(system.len(), 2, "reactivation delivers its initial burst");
    system.step(&scene, 0.0).unwrap();
    for particle in system.particles() {
        close_vec(
            particle.position,
            [7.0, 0.0, 0.0],
            "reactivation catches retained and freshly burst local particles up",
        );
    }
}

#[test]
fn local_trails_follow_the_particles_and_world_trails_stay() {
    for (space, follows) in [
        (ParticleSimulationSpace3D::Local, true),
        (ParticleSimulationSpace3D::World, false),
    ] {
        let mut emitter = moving_emitter(space);
        emitter.trail = Some(ParticleTrail3D {
            lifetime: 5.0,
            ..ParticleTrail3D::default()
        });
        let (mut scene, owner, mut system) =
            scene_with(emitter, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE);
        system.step(&scene, 0.25).unwrap();
        let before: Vec<[f32; 3]> = system.trail_strips()[0]
            .points
            .iter()
            .map(|point| point.position)
            .collect();
        assert!(before.len() >= 2, "the first move records trail vertices");

        shift(&mut scene, owner, Vec3::new(10.0, 0.0, 0.0));
        system.step(&scene, 0.25).unwrap();
        let strips = system.trail_strips();
        assert_eq!(strips.len(), 1);
        let points = &strips[0].points;
        assert!(points.len() >= before.len());
        for (index, old) in before.iter().enumerate() {
            let expected = if follows {
                [old[0] + 10.0, old[1], old[2]]
            } else {
                *old
            };
            close_vec(
                points[index].position,
                expected,
                "stored trail vertex follows only in Local space",
            );
        }
        close_vec(
            points.last().unwrap().position,
            system.particles()[0].position,
            "newest trail vertex is the current particle position",
        );
    }
}

#[test]
fn local_prewarm_spawns_transformed_and_matches_manual_fixed_steps() {
    let rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let translation = Vec3::new(3.0, 1.0, -2.0);
    let mut emitter = module_emitter(0.0, Vec::new());
    emitter.simulation_space = ParticleSimulationSpace3D::Local;
    emitter.rate = 20.0;
    emitter.lifetime = 0.6;
    emitter.speed = 1.5;
    emitter.direction = Some([1.0, 0.0, 0.0]);
    emitter.cone_angle = Some(0.0);
    emitter.initial_burst = 0;
    emitter.duration = 0.5;
    emitter.looping = true;
    emitter.prewarm = true;

    let (_scene, _owner, prewarmed) = scene_with(emitter.clone(), translation, rotation, Vec3::ONE);
    assert!(!prewarmed.is_empty());
    let mut manual_emitter = emitter.clone();
    manual_emitter.prewarm = false;
    let (manual_scene, _owner, mut manual) =
        scene_with(manual_emitter.clone(), translation, rotation, Vec3::ONE);
    for dt in super::super::prewarm::prewarm_step_dts(&manual_emitter) {
        manual.step(&manual_scene, dt).unwrap();
    }
    assert_eq!(
        prewarmed.particles(),
        manual.particles(),
        "prewarm equals the same fixed-step local simulation"
    );

    let direction = rotation * Vec3::X;
    for particle in prewarmed.particles() {
        close_vec(
            particle.velocity,
            (direction * 1.5).to_array(),
            "prewarmed local velocity is rotated to world",
        );
        let offset = Vec3::from_array(particle.position) - translation;
        close_vec(
            offset.to_array(),
            (direction * (1.5 * particle.age)).to_array(),
            "prewarmed particle follows the rotated local path",
        );
    }
}

#[test]
fn local_burst_catches_up_without_double_delta_and_uses_the_current_frame() {
    let rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let expected_velocity = rotation * Vec3::new(1.0, 0.0, 0.0);
    let mut emitter = moving_emitter(ParticleSimulationSpace3D::Local);
    emitter.speed = 1.0;
    emitter.initial_burst = 0;
    let (mut scene, owner, mut system) = scene_with(emitter, Vec3::ZERO, rotation, Vec3::ONE);
    assert_eq!(system.burst(&scene, owner, 1).unwrap(), 1);
    close_vec(
        system.particles()[0].velocity,
        expected_velocity.to_array(),
        "burst spawn direction uses the local frame",
    );

    shift(&mut scene, owner, Vec3::new(5.0, 0.0, 0.0));
    assert_eq!(system.burst(&scene, owner, 1).unwrap(), 1);
    assert_eq!(system.len(), 2);
    for particle in system.particles() {
        close_vec(
            particle.position,
            [5.0, 0.0, 0.0],
            "burst catches existing particles up",
        );
        close_vec(
            particle.velocity,
            expected_velocity.to_array(),
            "burst velocity",
        );
    }

    system.step(&scene, 0.25).unwrap();
    let expected_position = Vec3::new(5.0, 0.0, 0.0) + expected_velocity * 0.25;
    for particle in system.particles() {
        close_vec(
            particle.position,
            expected_position.to_array(),
            "no double delta after burst catch-up",
        );
    }
}

#[test]
fn switching_simulation_space_rebases_without_a_retroactive_jump() {
    let mut emitter = module_emitter(0.0, Vec::new());
    emitter.initial_burst = 1;
    emitter.speed = 0.0;
    emitter.lifetime = 5.0;
    let (mut scene, owner, mut system) =
        scene_with(emitter.clone(), Vec3::ZERO, Quat::IDENTITY, Vec3::ONE);
    system.step(&scene, 0.25).unwrap();

    shift(&mut scene, owner, Vec3::new(4.0, 0.0, 0.0));
    system.sync(&scene).unwrap();
    system.step(&scene, 0.25).unwrap();
    close_vec(
        system.particles()[0].position,
        [0.0; 3],
        "world emitter stays put",
    );

    emitter.simulation_space = ParticleSimulationSpace3D::Local;
    assert!(system.set_emitter(owner, emitter.clone()).unwrap());
    system.step(&scene, 0.25).unwrap();
    close_vec(
        system.particles()[0].position,
        [0.0; 3],
        "switching to Local does not apply a stale delta",
    );
    shift(&mut scene, owner, Vec3::new(1.0, 2.0, 0.0));
    system.step(&scene, 0.0).unwrap();
    close_vec(
        system.particles()[0].position,
        [1.0, 2.0, 0.0],
        "subsequent movement follows in Local",
    );

    // A sync-side descriptor edit also rebases instead of applying the pending
    // transform delta that accumulated while the emitter was still Local.
    let mut local_emitter = emitter;
    local_emitter.simulation_space = ParticleSimulationSpace3D::Local;
    let (mut scene, owner, mut system) =
        scene_with(local_emitter, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE);
    system.step(&scene, 0.25).unwrap();
    shift(&mut scene, owner, Vec3::new(6.0, 0.0, 0.0));
    system.sync(&scene).unwrap();
    scene
        .component_mut::<ParticleEmitter3D>(owner)
        .unwrap()
        .unwrap()
        .simulation_space = ParticleSimulationSpace3D::World;
    system.sync(&scene).unwrap();
    system.step(&scene, 0.25).unwrap();
    close_vec(
        system.particles()[0].position,
        [0.0; 3],
        "sync-side space switch drops the pending delta",
    );
    assert_eq!(system.emitters[0].local_world, system.emitters[0].world);
}

#[test]
fn local_gravity_stays_world_space_after_rotation() {
    let mut emitter = module_emitter(-10.0, Vec::new());
    emitter.simulation_space = ParticleSimulationSpace3D::Local;
    emitter.speed = 0.0;
    emitter.initial_burst = 1;
    emitter.lifetime = 5.0;
    let (mut scene, owner, mut system) = scene_with(emitter, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE);
    system.step(&scene, 0.1).unwrap();
    close_vec(
        system.particles()[0].position,
        [0.0, -0.1, 0.0],
        "gravity start",
    );
    close_vec(
        system.particles()[0].velocity,
        [0.0, -1.0, 0.0],
        "gravity start velocity",
    );

    set_transform(
        &mut scene,
        owner,
        Vec3::ZERO,
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        Vec3::ONE,
    );
    system.step(&scene, 0.1).unwrap();
    // The local delta rotates the old world position/velocity, then world
    // gravity (0, -10, 0) integrates in world space: velocity becomes
    // [1, -1, 0] and position [0.2, -0.1, 0].
    close_vec(
        system.particles()[0].position,
        [0.2, -0.1, 0.0],
        "world gravity after rotation",
    );
    close_vec(
        system.particles()[0].velocity,
        [1.0, -1.0, 0.0],
        "world gravity velocity",
    );
}

#[test]
fn local_world_collision_uses_current_world_positions() {
    let module = ParticleModule3D::WorldCollision {
        bounce: 1.0,
        dampen: 0.0,
        lifetime_loss: 0.0,
        kill: false,
        collides_with: None,
    };
    let mut emitter = module_emitter(0.0, vec![module]);
    emitter.simulation_space = ParticleSimulationSpace3D::Local;
    emitter.speed = 5.0;
    emitter.direction = Some([0.0, -1.0, 0.0]);
    emitter.cone_angle = Some(0.0);
    emitter.lifetime = 5.0;
    emitter.initial_burst = 1;
    let (mut scene, owner, mut system) =
        scene_with(emitter, Vec3::new(0.0, 3.0, 0.0), Quat::IDENTITY, Vec3::ONE);
    let floor = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::new(0.0, -0.5, 0.0),
                ..Transform::default()
            },
        )
        .unwrap();
    scene
        .insert_component(
            floor,
            BoxCollider {
                half_extents: [20.0, 0.5, 20.0],
            },
        )
        .unwrap();

    system.step(&scene, 0.1).unwrap();
    assert!(system.collision_events().is_empty());
    close_vec(
        system.particles()[0].position,
        [0.0, 2.5, 0.0],
        "above the floor",
    );

    // Teleport the local emitter so the followed particle starts just above
    // the floor, then integrates across the floor in world space.
    set_transform(
        &mut scene,
        owner,
        Vec3::new(0.0, 0.7, 0.0),
        Quat::IDENTITY,
        Vec3::ONE,
    );
    system.step(&scene, 0.1).unwrap();
    assert_eq!(
        system.collision_events().len(),
        1,
        "world collision probes the followed world position"
    );
    let event = system.collision_events()[0];
    close(event.position[1], 0.0, "contact on the floor top");
    let particle = system.particles()[0];
    close(particle.position[1], 1.0e-4, "contact skin push-out");
    close(
        particle.velocity[1],
        5.0,
        "bounce uses the incoming world speed",
    );
}

#[test]
fn local_sub_emitter_uses_parent_anchor_and_target_frame() {
    let rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let mut child = module_emitter(0.0, Vec::new());
    child.simulation_space = ParticleSimulationSpace3D::Local;
    child.name = Some("child".into());
    child.initial_burst = 0;
    child.speed = 3.0;
    child.direction = Some([1.0, 0.0, 0.0]);
    child.cone_angle = Some(0.0);
    child.lifetime = 5.0;
    let mut parent = module_emitter(0.0, Vec::new());
    parent.name = Some("parent".into());
    parent.initial_burst = 1;
    parent.speed = 0.0;
    parent.lifetime = 5.0;
    parent.sub_emitters = vec![sub_rule("child", true, false, 1, 1)];

    let mut scene = SceneGraph::new(4);
    let child_owner = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::new(100.0, 0.0, 0.0),
                rotation,
                ..Transform::default()
            },
        )
        .unwrap();
    scene.insert_component(child_owner, child).unwrap();
    let parent_owner = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::new(10.0, 0.0, 0.0),
                ..Transform::default()
            },
        )
        .unwrap();
    scene.insert_component(parent_owner, parent).unwrap();
    let mut system = ParticleSystem::build(&scene, 16).unwrap();
    assert_eq!(system.len(), 2, "parent burst plus one local child");
    let expected_velocity = rotation * Vec3::new(1.0, 0.0, 0.0) * 3.0;
    let child_particle = system
        .particles()
        .iter()
        .find(|particle| Vec3::from_array(particle.velocity).length() > 1.0)
        .unwrap();
    close_vec(
        child_particle.position,
        [10.0, 0.0, 0.0],
        "child uses the parent world anchor, not the target emitter origin",
    );
    close_vec(
        child_particle.velocity,
        expected_velocity.to_array(),
        "child direction uses the target emitter's local frame",
    );

    // The child belongs to the target emitter: moving the target moves it,
    // while the world-space parent particle stays at its spawn position.
    shift(&mut scene, child_owner, Vec3::new(1.0, 0.0, 0.0));
    system.step(&scene, 0.25).unwrap();
    let child_after = system
        .particles()
        .iter()
        .find(|particle| Vec3::from_array(particle.velocity).length() > 1.0)
        .unwrap();
    close_vec(
        child_after.position,
        [11.0, 0.0, -0.75],
        "child follows its target emitter frame",
    );
    let parent_after = system
        .particles()
        .iter()
        .find(|particle| Vec3::from_array(particle.velocity).length() < 1.0)
        .unwrap();
    close_vec(
        parent_after.position,
        [10.0, 0.0, 0.0],
        "parent world particle stays put",
    );
}
