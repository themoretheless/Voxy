use super::*;
use voxy_scene::Transform;

fn emitter_scene(rate: f32, lifetime: f32) -> (SceneGraph, NodeId) {
    let mut scene = SceneGraph::new(1);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(
            owner,
            ParticleEmitter3D {
                rate,
                lifetime,
                speed: 2.0,
                spread: 0.5,
                gravity: -1.0,
                color: [1.0, 0.5, 0.25, 1.0],
                size: 3.0,
                color_end: None,
                size_end: None,
                color_over_lifetime: None,
                size_over_lifetime: None,
                rotation_over_lifetime: None,
                shape: ParticleShape3D::Point,
                direction: None,
                cone_angle: None,
                enabled: true,
                initial_burst: 0,
                duration: 0.0,
                looping: true,
                start_delay: 0.0,
                prewarm: false,
                simulation_speed: 1.0,
                rate_over_distance: 0.0,
                bursts: Vec::new(),
                damping: 0.0,
                color_jitter: 0.0,
                size_jitter: 0.0,
                name: None,
                rotation_min: 0.0,
                rotation_max: 0.0,
                angular_velocity_min: 0.0,
                angular_velocity_max: 0.0,
                sub_emitters: Vec::new(),
                modules: Vec::new(),
                trail: None,
                texture: None,
                texture_sheet: None,
                simulation_space: ParticleSimulationSpace3D::World,
            },
        )
        .unwrap();
    (scene, owner)
}

#[test]
fn particles_spawn_integrate_and_expire_deterministically() {
    let (scene, _) = emitter_scene(10.0, 0.25);
    let mut first = ParticleSystem::build(&scene, 64).unwrap();
    let mut second = ParticleSystem::build(&scene, 64).unwrap();
    first.step(&scene, 0.1).unwrap();
    second.step(&scene, 0.1).unwrap();
    assert_eq!(first.len(), 1);
    assert_eq!(first.particles(), second.particles());
    assert_eq!(first.emitter_count(), 1);
    first.clear();
    assert!(first.is_empty());
    assert!(first.step(&scene, f32::NAN).is_err());
    let (short_scene, _) = emitter_scene(10.0, 0.05);
    let mut short = ParticleSystem::build(&short_scene, 8).unwrap();
    short.step(&short_scene, 0.1).unwrap();
    assert!(short.is_empty());
}

#[test]
fn particle_capacity_is_bounded() {
    let (scene, _) = emitter_scene(1000.0, 5.0);
    let mut system = ParticleSystem::build(&scene, 4).unwrap();
    system.step(&scene, 1.0).unwrap();
    assert_eq!(system.len(), 4);
    assert!(ParticleSystem::build(&scene, 0).is_err());
    assert!(ParticleSystem::build(&scene, 5000).is_err());
}
#[test]
fn bursts_and_emitter_replacement_are_bounded() {
    let (scene, owner) = emitter_scene(0.0, 1.0);
    let mut system = ParticleSystem::build(&scene, 3).unwrap();
    assert_eq!(system.burst(&scene, owner, 10).unwrap(), 3);
    assert_eq!(system.len(), 3);
    assert!(
        system
            .set_emitter(
                owner,
                ParticleEmitter3D {
                    rate: 1.0,
                    lifetime: 0.5,
                    speed: 1.0,
                    spread: 0.0,
                    gravity: 0.0,
                    color: [1.0; 4],
                    size: 2.0,
                    color_end: None,
                    size_end: None,
                    color_over_lifetime: None,
                    size_over_lifetime: None,
                    rotation_over_lifetime: None,
                    shape: ParticleShape3D::Point,
                    direction: None,
                    cone_angle: None,
                    enabled: true,
                    initial_burst: 0,
                    duration: 0.0,
                    looping: true,
                    start_delay: 0.0,
                    prewarm: false,
                    simulation_speed: 1.0,
                    rate_over_distance: 0.0,
                    bursts: Vec::new(),
                    damping: 0.0,
                    color_jitter: 0.0,
                    size_jitter: 0.0,
                    name: None,
                    rotation_min: 0.0,
                    rotation_max: 0.0,
                    angular_velocity_min: 0.0,
                    angular_velocity_max: 0.0,
                    sub_emitters: Vec::new(),
                    modules: Vec::new(),
                    trail: None,
                    texture: None,
                    texture_sheet: None,
                    simulation_space: ParticleSimulationSpace3D::World,
                }
            )
            .unwrap()
    );
    assert!(
        system
            .set_emitter(
                owner,
                ParticleEmitter3D {
                    rate: -1.0,
                    lifetime: 0.5,
                    speed: 1.0,
                    spread: 0.0,
                    gravity: 0.0,
                    color: [1.0; 4],
                    size: 2.0,
                    color_end: None,
                    size_end: None,
                    color_over_lifetime: None,
                    size_over_lifetime: None,
                    rotation_over_lifetime: None,
                    shape: ParticleShape3D::Point,
                    direction: None,
                    cone_angle: None,
                    enabled: true,
                    initial_burst: 0,
                    duration: 0.0,
                    looping: true,
                    start_delay: 0.0,
                    prewarm: false,
                    simulation_speed: 1.0,
                    rate_over_distance: 0.0,
                    bursts: Vec::new(),
                    damping: 0.0,
                    color_jitter: 0.0,
                    size_jitter: 0.0,
                    name: None,
                    rotation_min: 0.0,
                    rotation_max: 0.0,
                    angular_velocity_min: 0.0,
                    angular_velocity_max: 0.0,
                    sub_emitters: Vec::new(),
                    modules: Vec::new(),
                    trail: None,
                    texture: None,
                    texture_sheet: None,
                    simulation_space: ParticleSimulationSpace3D::World,
                }
            )
            .is_err()
    );
}
#[test]
fn spawn_shapes_bound_particle_origins() {
    let mut scene = SceneGraph::new(1);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(
            owner,
            ParticleEmitter3D {
                rate: 0.0,
                lifetime: 1.0,
                speed: 0.0,
                spread: 0.0,
                gravity: 0.0,
                color: [1.0; 4],
                size: 1.0,
                color_end: None,
                size_end: None,
                color_over_lifetime: None,
                size_over_lifetime: None,
                rotation_over_lifetime: None,
                shape: ParticleShape3D::Sphere { radius: 2.0 },
                direction: None,
                cone_angle: None,
                enabled: true,
                initial_burst: 0,
                duration: 0.0,
                looping: true,
                start_delay: 0.0,
                prewarm: false,
                simulation_speed: 1.0,
                rate_over_distance: 0.0,
                bursts: Vec::new(),
                damping: 0.0,
                color_jitter: 0.0,
                size_jitter: 0.0,
                name: None,
                rotation_min: 0.0,
                rotation_max: 0.0,
                angular_velocity_min: 0.0,
                angular_velocity_max: 0.0,
                sub_emitters: Vec::new(),
                modules: Vec::new(),
                trail: None,
                texture: None,
                texture_sheet: None,
                simulation_space: ParticleSimulationSpace3D::World,
            },
        )
        .unwrap();
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    assert_eq!(system.burst(&scene, owner, 8).unwrap(), 8);
    for particle in system.particles() {
        let distance = Vec3::from_array(particle.position).length();
        assert!(distance <= 2.0 + 1e-4);
    }
    assert!(!ParticleShape3D::Sphere { radius: -1.0 }.valid());
    assert!(
        !ParticleShape3D::Box {
            half_extents: [1.0, f32::NAN, 1.0]
        }
        .valid()
    );
}
#[test]
fn cone_emitter_aligns_velocities_with_direction() {
    let mut scene = SceneGraph::new(1);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(
            owner,
            ParticleEmitter3D {
                rate: 0.0,
                lifetime: 1.0,
                speed: 3.0,
                spread: 0.0,
                gravity: 0.0,
                color: [1.0; 4],
                size: 1.0,
                color_end: None,
                size_end: None,
                color_over_lifetime: None,
                size_over_lifetime: None,
                rotation_over_lifetime: None,
                shape: ParticleShape3D::Point,
                direction: Some([1.0, 0.0, 0.0]),
                cone_angle: Some(0.0),
                enabled: true,
                initial_burst: 0,
                duration: 0.0,
                looping: true,
                start_delay: 0.0,
                prewarm: false,
                simulation_speed: 1.0,
                rate_over_distance: 0.0,
                bursts: Vec::new(),
                damping: 0.0,
                color_jitter: 0.0,
                size_jitter: 0.0,
                name: None,
                rotation_min: 0.0,
                rotation_max: 0.0,
                angular_velocity_min: 0.0,
                angular_velocity_max: 0.0,
                sub_emitters: Vec::new(),
                modules: Vec::new(),
                trail: None,
                texture: None,
                texture_sheet: None,
                simulation_space: ParticleSimulationSpace3D::World,
            },
        )
        .unwrap();
    let mut system = ParticleSystem::build(&scene, 4).unwrap();
    system.burst(&scene, owner, 4).unwrap();
    for particle in system.particles() {
        assert!((particle.velocity[0] - 3.0).abs() < 1e-4);
        assert!(particle.velocity[1].abs() < 1e-4);
        assert!(particle.velocity[2].abs() < 1e-4);
    }
    assert!(
        !ParticleEmitter3D {
            rate: 0.0,
            lifetime: 1.0,
            speed: 0.0,
            spread: 0.0,
            gravity: 0.0,
            color: [1.0; 4],
            size: 1.0,
            color_end: None,
            size_end: None,
            color_over_lifetime: None,
            size_over_lifetime: None,
            rotation_over_lifetime: None,
            shape: ParticleShape3D::Point,
            direction: Some([0.0; 3]),
            cone_angle: None,
            enabled: true,
            initial_burst: 0,
            duration: 0.0,
            looping: true,
            start_delay: 0.0,
            prewarm: false,
            simulation_speed: 1.0,
            rate_over_distance: 0.0,
            bursts: Vec::new(),
            damping: 0.0,
            color_jitter: 0.0,
            size_jitter: 0.0,
            name: None,
            rotation_min: 0.0,
            rotation_max: 0.0,
            angular_velocity_min: 0.0,
            angular_velocity_max: 0.0,
            sub_emitters: Vec::new(),
            modules: Vec::new(),
            trail: None,
            texture: None,
            texture_sheet: None,
            simulation_space: ParticleSimulationSpace3D::World,
        }
        .valid()
    );
}
#[test]
fn initial_burst_and_enabled_toggle_work() {
    let (mut scene, owner) = emitter_scene(10.0, 1.0);
    let mut emitter = scene
        .component::<ParticleEmitter3D>(owner)
        .unwrap()
        .cloned()
        .unwrap();
    emitter.initial_burst = 3;
    scene.insert_component(owner, emitter).unwrap();
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    assert_eq!(system.len(), 3);
    assert!(system.set_enabled(owner, false).unwrap());
    let before = system.len();
    system.step(&scene, 0.2).unwrap();
    assert!(system.len() <= before);
    assert!(system.set_enabled(owner, true).unwrap());
    system.step(&scene, 0.2).unwrap();
    assert!(!system.is_empty());
    assert!(system.set_enabled(owner, true).unwrap());
}
#[test]
fn damping_decays_particle_velocity() {
    let mut scene = SceneGraph::new(1);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(
            owner,
            ParticleEmitter3D {
                rate: 0.0,
                lifetime: 2.0,
                speed: 10.0,
                spread: 0.0,
                gravity: 0.0,
                color: [1.0; 4],
                size: 1.0,
                color_end: None,
                size_end: None,
                color_over_lifetime: None,
                size_over_lifetime: None,
                rotation_over_lifetime: None,
                shape: ParticleShape3D::Point,
                direction: Some([0.0, 1.0, 0.0]),
                cone_angle: Some(0.0),
                enabled: true,
                initial_burst: 0,
                duration: 0.0,
                looping: true,
                start_delay: 0.0,
                prewarm: false,
                simulation_speed: 1.0,
                rate_over_distance: 0.0,
                bursts: Vec::new(),
                damping: 5.0,
                color_jitter: 0.0,
                size_jitter: 0.0,
                name: None,
                rotation_min: 0.0,
                rotation_max: 0.0,
                angular_velocity_min: 0.0,
                angular_velocity_max: 0.0,
                sub_emitters: Vec::new(),
                modules: Vec::new(),
                trail: None,
                texture: None,
                texture_sheet: None,
                simulation_space: ParticleSimulationSpace3D::World,
            },
        )
        .unwrap();
    let mut system = ParticleSystem::build(&scene, 1).unwrap();
    system.burst(&scene, owner, 1).unwrap();
    system.step(&scene, 0.1).unwrap();
    let velocity = system.particles()[0].velocity[1];
    assert!(velocity > 4.0 && velocity < 10.0);
}
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one jitter scenario keeps both explicit legacy emitter literals and their bounds visible"
)]
fn color_and_size_jitter_are_bounded_and_varied() {
    let mut scene = SceneGraph::new(1);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(
            owner,
            ParticleEmitter3D {
                rate: 0.0,
                lifetime: 1.0,
                speed: 0.0,
                spread: 0.0,
                gravity: 0.0,
                color: [0.5, 0.5, 0.5, 1.0],
                size: 2.0,
                color_end: None,
                size_end: None,
                color_over_lifetime: None,
                size_over_lifetime: None,
                rotation_over_lifetime: None,
                shape: ParticleShape3D::Point,
                direction: None,
                cone_angle: None,
                enabled: true,
                initial_burst: 0,
                duration: 0.0,
                looping: true,
                start_delay: 0.0,
                prewarm: false,
                simulation_speed: 1.0,
                rate_over_distance: 0.0,
                bursts: Vec::new(),
                damping: 0.0,
                color_jitter: 1.0,
                size_jitter: 1.0,
                name: None,
                rotation_min: 0.0,
                rotation_max: 0.0,
                angular_velocity_min: 0.0,
                angular_velocity_max: 0.0,
                sub_emitters: Vec::new(),
                modules: Vec::new(),
                trail: None,
                texture: None,
                texture_sheet: None,
                simulation_space: ParticleSimulationSpace3D::World,
            },
        )
        .unwrap();
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    system.burst(&scene, owner, 8).unwrap();
    let colors: std::collections::BTreeSet<u32> = system
        .particles()
        .iter()
        .map(|particle| particle.color[0].to_bits())
        .collect();
    assert!(colors.len() > 1);
    assert!(
        system
            .particles()
            .iter()
            .all(|particle| (1.0..=3.0).contains(&particle.size))
    );
    assert!(
        !ParticleEmitter3D {
            rate: 0.0,
            lifetime: 1.0,
            speed: 0.0,
            spread: 0.0,
            gravity: 0.0,
            color: [1.0; 4],
            size: 1.0,
            color_end: None,
            size_end: None,
            color_over_lifetime: None,
            size_over_lifetime: None,
            rotation_over_lifetime: None,
            shape: ParticleShape3D::Point,
            direction: None,
            cone_angle: None,
            enabled: true,
            initial_burst: 0,
            duration: 0.0,
            looping: true,
            start_delay: 0.0,
            prewarm: false,
            simulation_speed: 1.0,
            rate_over_distance: 0.0,
            bursts: Vec::new(),
            damping: 0.0,
            color_jitter: 2.0,
            size_jitter: 0.0,
            name: None,
            rotation_min: 0.0,
            rotation_max: 0.0,
            angular_velocity_min: 0.0,
            angular_velocity_max: 0.0,
            sub_emitters: Vec::new(),
            modules: Vec::new(),
            trail: None,
            texture: None,
            texture_sheet: None,
            simulation_space: ParticleSimulationSpace3D::World,
        }
        .valid()
    );
}
#[test]
fn runtime_spawn_sync_and_remove_emitter() {
    let mut scene = SceneGraph::new(4);
    let mut system = ParticleSystem::build(&scene, 16).unwrap();
    let emitter = ParticleEmitter3D {
        rate: 0.0,
        lifetime: 1.0,
        speed: 0.0,
        spread: 0.0,
        gravity: 0.0,
        color: [1.0; 4],
        size: 1.0,
        color_end: None,
        size_end: None,
        color_over_lifetime: None,
        size_over_lifetime: None,
        rotation_over_lifetime: None,
        shape: ParticleShape3D::Point,
        direction: None,
        cone_angle: None,
        enabled: true,
        initial_burst: 2,
        duration: 0.0,
        looping: true,
        start_delay: 0.0,
        prewarm: false,
        simulation_speed: 1.0,
        rate_over_distance: 0.0,
        bursts: Vec::new(),
        damping: 0.0,
        color_jitter: 0.0,
        size_jitter: 0.0,
        name: None,
        rotation_min: 0.0,
        rotation_max: 0.0,
        angular_velocity_min: 0.0,
        angular_velocity_max: 0.0,
        sub_emitters: Vec::new(),
        modules: Vec::new(),
        trail: None,
        texture: None,
        texture_sheet: None,
        simulation_space: ParticleSimulationSpace3D::World,
    };
    let owner = system
        .spawn(&mut scene, None, Transform::default(), emitter.clone())
        .unwrap();
    assert_eq!(system.particles().len(), 2);
    assert_eq!(system.emitter_count(), 1);
    let other = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(other, emitter).unwrap();
    system.sync(&scene).unwrap();
    assert_eq!(system.emitter_count(), 2);
    assert!(system.remove(&mut scene, owner).unwrap());
    assert_eq!(system.emitter_count(), 1);
    assert!(scene.component::<ParticleEmitter3D>(owner).is_err());
}
#[test]
fn particle_pause_freezes_state_until_resumed() {
    let (scene, _) = emitter_scene(10.0, 0.5);
    let mut system = ParticleSystem::build(&scene, 64).unwrap();
    system.step(&scene, 0.1).unwrap();
    assert!(!system.is_empty());
    system.set_paused(true);
    assert!(system.paused());
    let count = system.len();
    system.step(&scene, 1.0).unwrap();
    assert_eq!(system.len(), count);
    system.set_paused(false);
    system.step(&scene, 0.1).unwrap();
    assert!(system.len() >= count);
}

fn module_emitter(gravity: f32, modules: Vec<ParticleModule3D>) -> ParticleEmitter3D {
    ParticleEmitter3D {
        rate: 0.0,
        lifetime: 4.0,
        speed: 0.0,
        spread: 0.0,
        gravity,
        color: [1.0; 4],
        size: 1.0,
        color_end: None,
        size_end: None,
        color_over_lifetime: None,
        size_over_lifetime: None,
        rotation_over_lifetime: None,
        shape: ParticleShape3D::Point,
        direction: None,
        cone_angle: None,
        enabled: true,
        initial_burst: 1,
        duration: 0.0,
        looping: true,
        start_delay: 0.0,
        prewarm: false,
        simulation_speed: 1.0,
        rate_over_distance: 0.0,
        bursts: Vec::new(),
        damping: 0.0,
        color_jitter: 0.0,
        size_jitter: 0.0,
        name: None,
        rotation_min: 0.0,
        rotation_max: 0.0,
        angular_velocity_min: 0.0,
        angular_velocity_max: 0.0,
        sub_emitters: Vec::new(),
        modules,
        trail: None,
        texture: None,
        texture_sheet: None,
        simulation_space: ParticleSimulationSpace3D::World,
    }
}

fn module_scene(
    translation: [f32; 3],
    emitter: ParticleEmitter3D,
) -> (SceneGraph, NodeId, ParticleSystem) {
    let mut scene = SceneGraph::new(2);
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
    let system = ParticleSystem::build(&scene, 4).unwrap();
    (scene, owner, system)
}

fn force_field(
    shape: ParticleFieldShape3D,
    offset: [f32; 3],
    directed: f32,
    vortex: f32,
    repulsive: f32,
    fixed: [f32; 3],
) -> ParticleModule3D {
    ParticleModule3D::ForceField {
        shape,
        offset,
        strength_inside: 1.0,
        strength_outside: 1.0,
        falloff_start: 0.0,
        falloff_end: 1.0,
        directed,
        vortex,
        repulsive,
        fixed,
        energy_conservation: 1.0,
    }
}

#[test]
fn gravity_is_read_from_the_emitter_and_can_be_disabled() {
    let (scene, _, mut system) = module_scene([0.0; 3], module_emitter(0.0, Vec::new()));
    system.step(&scene, 0.25).unwrap();
    let particle = system.particles()[0];
    assert_eq!(particle.position, [0.0; 3]);
    assert_eq!(particle.velocity, [0.0; 3]);
    let (scene, _, mut falling) = module_scene([0.0; 3], module_emitter(-4.0, Vec::new()));
    falling.step(&scene, 0.25).unwrap();
    let particle = falling.particles()[0];
    assert!((particle.velocity[1] + 1.0).abs() < 1.0e-6);
    assert!((particle.position[1] + 0.25).abs() < 1.0e-6);
}

#[test]
fn force_field_repulsive_vortex_directed_and_fixed_accelerate_particles() {
    let sphere = ParticleFieldShape3D::Sphere { radius: 1.0 };
    let (scene, _, mut repulsive) = module_scene(
        [1.0, 0.0, 0.0],
        module_emitter(
            0.0,
            vec![force_field(
                sphere,
                [-1.0, 0.0, 0.0],
                0.0,
                0.0,
                2.0,
                [0.0; 3],
            )],
        ),
    );
    repulsive.step(&scene, 0.25).unwrap();
    let particle = repulsive.particles()[0];
    assert!((particle.velocity[0] - 0.5).abs() < 1.0e-5);
    assert!(particle.position[0] > 1.0);

    let (scene, _, mut vortex) = module_scene(
        [1.0, 0.0, 0.0],
        module_emitter(
            0.0,
            vec![force_field(
                sphere,
                [-1.0, 0.0, 0.0],
                0.0,
                1.0,
                0.0,
                [0.0; 3],
            )],
        ),
    );
    vortex.step(&scene, 0.25).unwrap();
    let particle = vortex.particles()[0];
    assert!(particle.velocity[2] < -0.2);
    assert!(particle.velocity[0].abs() < 1.0e-6);

    let (scene, _, mut directed) = module_scene(
        [1.0, 0.0, 0.0],
        module_emitter(
            0.0,
            vec![force_field(
                sphere,
                [-1.0, 0.0, 0.0],
                1.0,
                0.0,
                0.0,
                [0.0; 3],
            )],
        ),
    );
    directed.step(&scene, 0.25).unwrap();
    let particle = directed.particles()[0];
    assert!((particle.velocity[1] - 0.25).abs() < 1.0e-5);

    let (scene, _, mut fixed) = module_scene(
        [1.0, 0.0, 0.0],
        module_emitter(
            0.0,
            vec![force_field(
                sphere,
                [-1.0, 0.0, 0.0],
                0.0,
                0.0,
                0.0,
                [0.0, 2.0, 0.0],
            )],
        ),
    );
    fixed.step(&scene, 0.25).unwrap();
    let particle = fixed.particles()[0];
    assert!((particle.velocity[1] - 0.5).abs() < 1.0e-5);
}

#[test]
fn force_field_falloff_and_energy_conservation_blend_velocity_and_position() {
    let module = ParticleModule3D::ForceField {
        shape: ParticleFieldShape3D::Sphere { radius: 1.0 },
        offset: [-1.0, 0.0, 0.0],
        strength_inside: 2.0,
        strength_outside: 0.4,
        falloff_start: 0.5,
        falloff_end: 2.0,
        directed: 0.0,
        vortex: 0.0,
        repulsive: 1.0,
        fixed: [0.0; 3],
        energy_conservation: 0.5,
    };
    let (scene, _, mut system) = module_scene([1.0, 0.0, 0.0], module_emitter(0.0, vec![module]));
    system.step(&scene, 0.2).unwrap();
    let particle = system.particles()[0];
    let strength = 2.0 + (0.4 - 2.0) * ((1.0 - 0.5) / (2.0 - 0.5));
    let expected_velocity = strength * 0.5 * 0.2;
    let expected_displacement = strength * 0.5 * 0.2;
    assert!((particle.velocity[0] - expected_velocity).abs() < 1.0e-5);
    assert!(
        (particle.position[0] - (1.0 + expected_displacement + expected_velocity * 0.2)).abs()
            < 1.0e-5
    );
}

#[test]
fn field_basis_handles_sphere_box_cylinder_and_torus_distances() {
    let sphere = ParticleFieldShape3D::Sphere { radius: 2.0 };
    assert!((field_basis(&sphere, Vec3::new(0.0, 3.0, 0.0)).0 - 1.5).abs() < 1e-6);
    let cuboid = ParticleFieldShape3D::Box {
        half_extents: [1.0, 2.0, 1.0],
    };
    assert!((field_basis(&cuboid, Vec3::new(2.0, 0.0, 0.0)).0 - 2.0).abs() < 1e-6);
    assert!((field_basis(&cuboid, Vec3::new(0.0, 4.0, 0.0)).0 - 2.0).abs() < 1e-6);
    let cylinder = ParticleFieldShape3D::Cylinder {
        radius: 2.0,
        half_height: 1.0,
    };
    assert!((field_basis(&cylinder, Vec3::new(1.0, 0.5, 0.0)).0 - 0.5).abs() < 1e-6);
    assert!((field_basis(&cylinder, Vec3::new(1.0, 2.0, 0.0)).0 - 2.0).abs() < 1e-6);
    let torus = ParticleFieldShape3D::Torus {
        major_radius: 2.0,
        minor_radius: 0.5,
    };
    let (distance, radial, axis, tangent) = field_basis(&torus, Vec3::new(2.25, 0.0, 0.0));
    assert!((distance - 0.5).abs() < 1e-6);
    assert!((radial - Vec3::X).length() < 1e-6);
    assert!((axis - (-Vec3::Z)).length() < 1e-6);
    assert!(tangent.is_finite());
}

#[test]
fn sphere_collider_bounces_with_restitution_and_friction() {
    let module = ParticleModule3D::Collider {
        shape: ParticleFieldShape3D::Sphere { radius: 1.0 },
        offset: [2.0, 0.0, 0.0],
        hollow: false,
        kill: false,
        restitution: 0.5,
        friction: 0.0,
    };
    let mut emitter = module_emitter(0.0, vec![module]);
    emitter.speed = 4.0;
    emitter.direction = Some([1.0, 0.0, 0.0]);
    emitter.cone_angle = Some(0.0);
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    system.step(&scene, 0.3).unwrap();
    let particle = system.particles()[0];
    assert!(particle.position[0] > 0.99 && particle.position[0] < 1.0);
    assert!((particle.velocity[0] + 2.0).abs() < 1.0e-5);
}

#[test]
fn hollow_collider_keeps_particles_inside_and_kill_removes_them() {
    let hollow = ParticleModule3D::Collider {
        shape: ParticleFieldShape3D::Box {
            half_extents: [1.0, 1.0, 1.0],
        },
        offset: [0.0; 3],
        hollow: true,
        kill: false,
        restitution: 1.0,
        friction: 0.0,
    };
    let mut emitter = module_emitter(0.0, vec![hollow]);
    emitter.speed = 10.0;
    emitter.direction = Some([1.0, 0.0, 0.0]);
    emitter.cone_angle = Some(0.0);
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    system.step(&scene, 0.2).unwrap();
    let particle = system.particles()[0];
    assert!(particle.position[0] < 1.0);
    assert!(particle.velocity[0] < 0.0);

    let kill = ParticleModule3D::Collider {
        shape: ParticleFieldShape3D::Sphere { radius: 1.0 },
        offset: [2.0, 0.0, 0.0],
        hollow: false,
        kill: true,
        restitution: 0.0,
        friction: 0.0,
    };
    let mut emitter = module_emitter(0.0, vec![kill]);
    emitter.speed = 4.0;
    emitter.direction = Some([1.0, 0.0, 0.0]);
    emitter.cone_angle = Some(0.0);
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    system.step(&scene, 0.3).unwrap();
    assert!(system.is_empty());
}

#[test]
fn particle_module_validation_and_serde_defaults_are_bounded() {
    let legacy: ParticleEmitter3D =
        serde_json::from_str(r#"{"rate":1.0,"lifetime":2.0,"speed":0.0}"#).unwrap();
    assert_eq!(legacy.gravity, -9.81);
    assert!(legacy.modules.is_empty());
    assert_eq!(legacy.name, None);
    assert_eq!(legacy.rotation_min, 0.0);
    assert_eq!(legacy.rotation_max, 0.0);
    assert_eq!(legacy.angular_velocity_min, 0.0);
    assert_eq!(legacy.angular_velocity_max, 0.0);
    assert!(legacy.sub_emitters.is_empty());
    let valid = module_emitter(
        0.0,
        vec![force_field(
            ParticleFieldShape3D::Sphere { radius: 1.0 },
            [1.0, 2.0, 3.0],
            1.0,
            0.0,
            0.0,
            [0.0; 3],
        )],
    );
    assert!(valid.valid());
    let json = serde_json::to_string(&valid).unwrap();
    let restored: ParticleEmitter3D = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, valid);
    assert!(
        !module_emitter(
            0.0,
            vec![ParticleModule3D::ForceField {
                shape: ParticleFieldShape3D::Sphere { radius: 0.0 },
                offset: [0.0; 3],
                strength_inside: 1.0,
                strength_outside: 0.0,
                falloff_start: 0.0,
                falloff_end: 1.0,
                directed: 0.0,
                vortex: 0.0,
                repulsive: 0.0,
                fixed: [0.0; 3],
                energy_conservation: 1.0,
            }],
        )
        .valid()
    );
    assert!(
        !module_emitter(
            0.0,
            vec![ParticleModule3D::Collider {
                shape: ParticleFieldShape3D::Sphere { radius: 1.0 },
                offset: [0.0; 3],
                hollow: false,
                kill: false,
                restitution: 1.5,
                friction: 0.0,
            }],
        )
        .valid()
    );
    let too_many = module_emitter(
        0.0,
        vec![
            force_field(
                ParticleFieldShape3D::Sphere { radius: 1.0 },
                [0.0; 3],
                0.0,
                0.0,
                0.0,
                [0.0; 3],
            );
            ParticleModule3D::MAX_PER_EMITTER + 1
        ],
    );
    assert!(!too_many.valid());
    assert!(!module_emitter(1001.0, Vec::new()).valid());
}

#[test]
fn retired_emitter_keeps_modules_for_live_particles() {
    let module = force_field(
        ParticleFieldShape3D::Sphere { radius: 1.0 },
        [-1.0, 0.0, 0.0],
        0.0,
        0.0,
        2.0,
        [0.0; 3],
    );
    let (mut scene, owner, mut system) =
        module_scene([1.0, 0.0, 0.0], module_emitter(0.0, vec![module]));
    assert!(system.remove(&mut scene, owner).unwrap());
    system.step(&scene, 0.25).unwrap();
    let particle = system.particles()[0];
    assert!((particle.velocity[0] - 0.5).abs() < 1.0e-5);
    assert_eq!(particle.velocity[1], 0.0);
    assert_eq!(particle.position[1], 0.0);
}

#[test]
fn streamed_in_emitter_delivers_initial_burst_once_per_activation() {
    let mut scene = SceneGraph::new(2);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    let mut emitter = module_emitter(0.0, Vec::new());
    emitter.initial_burst = 2;
    scene.insert_component(owner, emitter).unwrap();
    scene.set_active(owner, false).unwrap();
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    assert!(system.is_empty());
    scene.set_active(owner, true).unwrap();
    system.sync(&scene).unwrap();
    assert_eq!(system.len(), 2);
    system.sync(&scene).unwrap();
    assert_eq!(system.len(), 2);
    system.clear();
    scene.set_active(owner, false).unwrap();
    system.sync(&scene).unwrap();
    scene.set_active(owner, true).unwrap();
    system.sync(&scene).unwrap();
    assert_eq!(system.len(), 2);
}

#[test]
fn fast_particle_cannot_tunnel_through_solid_collider() {
    let module = ParticleModule3D::Collider {
        shape: ParticleFieldShape3D::Sphere { radius: 1.0 },
        offset: [3.0, 0.0, 0.0],
        hollow: false,
        kill: false,
        restitution: 0.5,
        friction: 0.0,
    };
    let mut emitter = module_emitter(0.0, vec![module]);
    emitter.speed = 20.0;
    emitter.direction = Some([1.0, 0.0, 0.0]);
    emitter.cone_angle = Some(0.0);
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    system.step(&scene, 0.25).unwrap();
    let particle = system.particles()[0];
    assert!((particle.position[0] - 1.9999).abs() < 1.0e-4);
    assert!((particle.velocity[0] + 10.0).abs() < 1.0e-5);
}

#[test]
fn segment_boundary_reports_entry_for_box_cylinder_and_torus() {
    let cuboid = ParticleFieldShape3D::Box {
        half_extents: [1.0, 1.0, 1.0],
    };
    let (surface, outward) =
        segment_boundary(&cuboid, Vec3::new(-3.0, 0.0, 0.0), Vec3::new(3.0, 0.0, 0.0)).unwrap();
    assert!((surface - Vec3::new(-1.0, 0.0, 0.0)).length() < 1.0e-5);
    assert!((outward - (-Vec3::X)).length() < 1.0e-5);
    let cylinder = ParticleFieldShape3D::Cylinder {
        radius: 1.0,
        half_height: 2.0,
    };
    let (surface, outward) = segment_boundary(
        &cylinder,
        Vec3::new(-3.0, 0.0, 0.0),
        Vec3::new(3.0, 0.0, 0.0),
    )
    .unwrap();
    assert!((surface - Vec3::new(-1.0, 0.0, 0.0)).length() < 1.0e-5);
    assert!((outward - (-Vec3::X)).length() < 1.0e-5);
    let torus = ParticleFieldShape3D::Torus {
        major_radius: 2.0,
        minor_radius: 0.5,
    };
    let (surface, outward) =
        segment_boundary(&torus, Vec3::new(-5.0, 0.0, 0.0), Vec3::new(5.0, 0.0, 0.0)).unwrap();
    assert!((surface - Vec3::new(-2.5, 0.0, 0.0)).length() < 1.0e-3);
    assert!((outward - (-Vec3::X)).length() < 1.0e-3);
}

fn named_emitter(name: &str) -> ParticleEmitter3D {
    let mut emitter = module_emitter(0.0, Vec::new());
    emitter.name = Some(name.to_owned());
    emitter.initial_burst = 0;
    emitter
}

fn sub_rule(
    target: &str,
    on_birth: bool,
    on_death: bool,
    count: u32,
    max_depth: u32,
) -> ParticleSubEmitter3D {
    ParticleSubEmitter3D {
        target: target.to_owned(),
        on_birth,
        on_death,
        count,
        max_depth,
        inherit_velocity: 0.0,
    }
}

fn two_emitter_scene(parent: ParticleEmitter3D, child: ParticleEmitter3D) -> (SceneGraph, NodeId) {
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
    scene
        .insert_component(parent_owner, parent.clone())
        .unwrap();
    (scene, parent_owner)
}

#[test]
fn billboard_rotation_ranges_default_to_zero_and_integrate() {
    let mut emitter = module_emitter(0.0, Vec::new());
    emitter.initial_burst = 2;
    emitter.rotation_min = -1.0;
    emitter.rotation_max = 1.0;
    emitter.angular_velocity_min = 2.0;
    emitter.angular_velocity_max = 2.0;
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    assert_eq!(system.len(), 2);
    let initial: Vec<f32> = system.particles().iter().map(|p| p.rotation).collect();
    assert!(
        initial
            .iter()
            .all(|rotation| (-1.0..=1.0).contains(rotation))
    );
    assert_ne!(initial[0], initial[1], "initial rotation samples the range");
    assert!(system.particles().iter().all(|p| p.angular_velocity == 2.0));
    system.step(&scene, 0.25).unwrap();
    for (particle, start) in system.particles().iter().zip(&initial) {
        let expected = wrap_billboard_rotation(start + 0.5);
        assert!((particle.rotation - expected).abs() < 1.0e-5);
        assert!((-std::f32::consts::PI..std::f32::consts::PI).contains(&particle.rotation));
    }
    let (scene, _, mut legacy) = module_scene([0.0; 3], module_emitter(0.0, Vec::new()));
    legacy.step(&scene, 0.25).unwrap();
    assert_eq!(legacy.particles()[0].rotation, 0.0);
    assert_eq!(legacy.particles()[0].angular_velocity, 0.0);
}

#[test]
fn zero_width_billboard_ranges_do_not_consume_the_random_stream() {
    let mut baseline = module_emitter(0.0, Vec::new());
    baseline.rate = 20.0;
    baseline.spread = 1.0;
    baseline.color_jitter = 1.0;
    baseline.size_jitter = 1.0;
    let mut fixed = baseline.clone();
    fixed.rotation_min = 0.7;
    fixed.rotation_max = 0.7;
    fixed.angular_velocity_min = -3.0;
    fixed.angular_velocity_max = -3.0;
    let (scene_a, _, mut a) = module_scene([0.0; 3], baseline);
    let (scene_b, _, mut b) = module_scene([0.0; 3], fixed);
    let shape = |system: &ParticleSystem| -> Vec<(Vec3, Vec3, f32, f32, [f32; 4], f32, f32)> {
        system
            .particles()
            .iter()
            .map(|p| {
                (
                    Vec3::from_array(p.position),
                    Vec3::from_array(p.velocity),
                    p.age,
                    p.lifetime,
                    p.color,
                    p.size,
                    p.damping,
                )
            })
            .collect()
    };
    for _ in 0..3 {
        a.step(&scene_a, 0.1).unwrap();
        b.step(&scene_b, 0.1).unwrap();
        assert_eq!(shape(&a), shape(&b));
    }
    assert!(!a.is_empty());
    assert!(b.particles().iter().all(|p| p.angular_velocity == -3.0));
    assert!(b.particles().iter().all(|p| (0..=3).any(|steps| {
        (p.rotation - wrap_billboard_rotation(0.7 - 0.3 * steps as f32)).abs() < 1.0e-5
    })));
}

#[test]
fn billboard_rotation_validation_rejects_unbounded_or_inverted_ranges() {
    let mut emitter = module_emitter(0.0, Vec::new());
    assert!(emitter.valid());
    emitter.rotation_min = 2.0;
    emitter.rotation_max = 1.0;
    assert!(!emitter.valid());
    emitter.rotation_min = 0.0;
    emitter.rotation_max = f32::NAN;
    assert!(!emitter.valid());
    emitter.rotation_max = ParticleEmitter3D::MAX_ROTATION + 1.0;
    assert!(!emitter.valid());
    emitter.rotation_max = 0.0;
    emitter.angular_velocity_min = -5.0;
    emitter.angular_velocity_max = -6.0;
    assert!(!emitter.valid());
    emitter.angular_velocity_min = 0.0;
    emitter.angular_velocity_max = f32::INFINITY;
    assert!(!emitter.valid());
    emitter.angular_velocity_max = -ParticleEmitter3D::MAX_ANGULAR_VELOCITY - 1.0;
    assert!(!emitter.valid());
    emitter.angular_velocity_min = -ParticleEmitter3D::MAX_ANGULAR_VELOCITY;
    emitter.angular_velocity_max = -ParticleEmitter3D::MAX_ANGULAR_VELOCITY;
    emitter.rotation_min = -ParticleEmitter3D::MAX_ROTATION;
    emitter.rotation_max = ParticleEmitter3D::MAX_ROTATION;
    assert!(emitter.valid());
}

#[test]
fn noise_module_is_deterministic_bounded_and_zero_strength_bypasses() {
    let mut emitter = module_emitter(0.0, Vec::new());
    emitter.initial_burst = 8;
    emitter.shape = ParticleShape3D::Sphere { radius: 2.0 };
    emitter.spread = 1.0;
    emitter.speed = 1.0;
    emitter.modules = vec![ParticleModule3D::Noise {
        strength: 5.0,
        frequency: 0.75,
        scroll: [0.25, -0.5, 0.125],
        seed: 42,
        octaves: 3,
    }];
    let mut scene = SceneGraph::new(2);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(owner, emitter).unwrap();
    let mut first = ParticleSystem::build(&scene, 64).unwrap();
    let mut second = ParticleSystem::build(&scene, 64).unwrap();
    assert_eq!(first.len(), 8);
    for _ in 0..5 {
        let before: Vec<[f32; 3]> = first.particles().iter().map(|p| p.velocity).collect();
        first.step(&scene, 0.05).unwrap();
        second.step(&scene, 0.05).unwrap();
        assert_eq!(first.particles(), second.particles());
        for (particle, previous) in first.particles().iter().zip(&before) {
            assert!(particle.velocity.iter().all(|value| value.is_finite()));
            let delta = Vec3::from_array(particle.velocity) - Vec3::from_array(*previous);
            assert!(delta.length() <= 5.0 * 0.05 + 1.0e-4);
        }
    }

    let baseline = module_emitter(0.0, Vec::new());
    let mut zero = baseline.clone();
    zero.modules = vec![ParticleModule3D::Noise {
        strength: 0.0,
        frequency: 2.0,
        scroll: [1.0, 2.0, 3.0],
        seed: 9,
        octaves: 8,
    }];
    let (scene_a, _, mut plain) = module_scene([0.0; 3], baseline);
    let (scene_b, _, mut bypassed) = module_scene([0.0; 3], zero);
    plain.step(&scene_a, 0.1).unwrap();
    bypassed.step(&scene_b, 0.1).unwrap();
    assert_eq!(plain.particles(), bypassed.particles());
    assert_eq!(bypassed.particles()[0].velocity, [0.0; 3]);
    assert_eq!(bypassed.particles()[0].position, [0.0; 3]);

    let mut maximum = 0.0_f32;
    for x in 0..13 {
        for y in 0..7 {
            for z in 0..9 {
                let point = Vec3::new(
                    x as f32 * 0.37 - 1.7,
                    y as f32 * 0.53 - 0.4,
                    z as f32 * 0.41 + 0.2,
                );
                for octaves in [1, 2, 5, 8] {
                    let a = particle_noise_sample(point, 0.9, [10.0, -3.0, 0.5], 77, octaves);
                    let b = particle_noise_sample(point, 0.9, [10.0, -3.0, 0.5], 77, octaves);
                    assert_eq!(a, b);
                    assert!(a.is_finite());
                    maximum = maximum.max(a.length());
                }
            }
        }
    }
    assert!(maximum <= 1.0 + 1.0e-5);
    assert!(maximum > 0.1);
}

#[test]
fn noise_acceleration_follows_emitter_translation_and_rotation() {
    let module = ParticleModule3D::Noise {
        strength: 4.0,
        frequency: 0.6,
        scroll: [0.3, -0.2, 0.7],
        seed: 11,
        octaves: 2,
    };
    let emitter = module_emitter(0.0, vec![module]);
    let sample = particle_noise_sample(Vec3::ZERO, 0.6, [0.3, -0.2, 0.7], 11, 2);
    assert!(sample.length() > 0.05, "test seed must produce a force");
    let (scene_base, _, mut base) = module_scene([0.0; 3], emitter.clone());
    base.step(&scene_base, 0.1).unwrap();
    let base_velocity = Vec3::from_array(base.particles()[0].velocity);
    assert!(base_velocity.length() > 1.0e-4);

    let (scene_shifted, _, mut shifted) = module_scene([3.0, -4.0, 5.0], emitter.clone());
    shifted.step(&scene_shifted, 0.1).unwrap();
    let shifted_velocity = Vec3::from_array(shifted.particles()[0].velocity);
    assert!((shifted_velocity - base_velocity).length() < 1.0e-5);

    let rotation = glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let mut scene_rotated = SceneGraph::new(2);
    let owner = scene_rotated
        .spawn(
            None,
            Transform {
                rotation,
                ..Transform::default()
            },
        )
        .unwrap();
    scene_rotated.insert_component(owner, emitter).unwrap();
    let mut rotated = ParticleSystem::build(&scene_rotated, 4).unwrap();
    rotated.step(&scene_rotated, 0.1).unwrap();
    let rotated_velocity = Vec3::from_array(rotated.particles()[0].velocity);
    assert!((rotated_velocity - rotation.mul_vec3(base_velocity)).length() < 1.0e-5);
    assert!(rotated_velocity.length() > 1.0e-4);
}

#[test]
fn noise_module_serde_defaults_and_validation_are_bounded() {
    let defaults: ParticleModule3D = serde_json::from_str(r#"{"type":"noise"}"#).unwrap();
    assert_eq!(
        defaults,
        ParticleModule3D::Noise {
            strength: 1.0,
            frequency: 1.0,
            scroll: [0.0; 3],
            seed: 0,
            octaves: 1,
        }
    );
    assert!(defaults.valid());
    let valid = ParticleModule3D::Noise {
        strength: -2.5,
        frequency: 0.25,
        scroll: [1.0, -2.0, 3.0],
        seed: 123,
        octaves: 8,
    };
    assert!(valid.valid());
    let emitter = module_emitter(0.0, vec![valid]);
    assert!(emitter.valid());
    let json = serde_json::to_string(&emitter).unwrap();
    let restored: ParticleEmitter3D = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, emitter);
    assert!(json.contains(r#""type":"noise""#));

    let noise =
        |strength: f32, frequency: f32, scroll: [f32; 3], octaves: u8| -> ParticleModule3D {
            ParticleModule3D::Noise {
                strength,
                frequency,
                scroll,
                seed: 1,
                octaves,
            }
        };
    assert!(!noise(f32::NAN, 1.0, [0.0; 3], 1).valid());
    assert!(!noise(f32::INFINITY, 1.0, [0.0; 3], 1).valid());
    assert!(!noise(10_001.0, 1.0, [0.0; 3], 1).valid());
    assert!(noise(10_000.0, 1.0, [0.0; 3], 1).valid());
    assert!(!noise(1.0, -0.01, [0.0; 3], 1).valid());
    assert!(!noise(1.0, 1_000.1, [0.0; 3], 1).valid());
    assert!(noise(1.0, 1_000.0, [0.0; 3], 1).valid());
    assert!(!noise(1.0, 1.0, [f32::NAN, 0.0, 0.0], 1).valid());
    assert!(!noise(1.0, 1.0, [0.0, 10_001.0, 0.0], 1).valid());
    assert!(!noise(1.0, 1.0, [0.0; 3], 0).valid());
    assert!(!noise(1.0, 1.0, [0.0; 3], 9).valid());
    assert!(noise(1.0, 1.0, [0.0; 3], 8).valid());
    let sixteen = module_emitter(
        0.0,
        (0..ParticleModule3D::MAX_PER_EMITTER)
            .map(|_| noise(1.0, 1.0, [0.0; 3], 1))
            .collect(),
    );
    assert!(sixteen.valid());
    let seventeen = module_emitter(
        0.0,
        (0..=ParticleModule3D::MAX_PER_EMITTER)
            .map(|_| noise(1.0, 1.0, [0.0; 3], 1))
            .collect(),
    );
    assert!(!seventeen.valid());
}

#[test]
fn sub_emitters_spawn_children_on_birth_and_death_deterministically() {
    let mut child = named_emitter("spark");
    child.lifetime = 10.0;
    let mut parent = named_emitter("parent");
    parent.lifetime = 0.5;
    parent.initial_burst = 1;
    parent.sub_emitters = vec![sub_rule("spark", true, true, 2, 1)];
    let (scene, _) = two_emitter_scene(parent, child);
    let mut system = ParticleSystem::build(&scene, 32).unwrap();
    assert_eq!(system.len(), 3);
    assert!(
        system
            .particles()
            .iter()
            .all(|particle| particle.position == [0.0; 3])
    );
    system.step(&scene, 0.25).unwrap();
    assert_eq!(system.len(), 3);
    system.step(&scene, 0.25).unwrap();
    assert_eq!(system.len(), 4, "the dying parent spawns two more children");

    let mut first = ParticleSystem::build(&scene, 32).unwrap();
    let mut second = ParticleSystem::build(&scene, 32).unwrap();
    for _ in 0..4 {
        first.step(&scene, 0.2).unwrap();
        second.step(&scene, 0.2).unwrap();
        assert_eq!(first.particles(), second.particles());
    }
    assert!(!first.is_empty());
}

#[test]
fn sub_emitter_capacity_and_depth_are_bounded_deterministically() {
    let mut child = named_emitter("spark");
    child.lifetime = 50.0;
    let mut parent = named_emitter("parent");
    parent.lifetime = 50.0;
    parent.initial_burst = 1;
    parent.sub_emitters = vec![sub_rule("spark", true, false, 10, 1)];
    let (scene, _) = two_emitter_scene(parent, child);
    let capped = ParticleSystem::build(&scene, 5).unwrap();
    assert_eq!(capped.len(), 5);

    let mut recur = named_emitter("recur");
    recur.lifetime = 50.0;
    recur.initial_burst = 1;
    recur.sub_emitters = vec![sub_rule("recur", true, false, 2, 2)];
    let mut cyclic_scene = SceneGraph::new(2);
    let owner = cyclic_scene.spawn(None, Transform::default()).unwrap();
    cyclic_scene.insert_component(owner, recur).unwrap();
    let mut system = ParticleSystem::build(&cyclic_scene, 64).unwrap();
    let mut twin = ParticleSystem::build(&cyclic_scene, 64).unwrap();
    assert_eq!(system.len(), 7, "1 + 2 + 4 particles across three depths");
    assert_eq!(system.particles(), twin.particles());
    system.step(&cyclic_scene, 0.1).unwrap();
    twin.step(&cyclic_scene, 0.1).unwrap();
    assert_eq!(system.len(), 7);
    assert_eq!(system.particles(), twin.particles());
}

#[test]
fn sub_emitters_can_inherit_parent_velocity() {
    let child = named_emitter("spark");
    let mut parent = named_emitter("parent");
    parent.initial_burst = 1;
    parent.speed = 4.0;
    parent.direction = Some([1.0, 0.0, 0.0]);
    parent.cone_angle = Some(0.0);
    let mut rule = sub_rule("spark", true, false, 1, 1);
    rule.inherit_velocity = 0.5;
    parent.sub_emitters = vec![rule];
    let (scene, _) = two_emitter_scene(parent, child);
    let system = ParticleSystem::build(&scene, 8).unwrap();
    assert_eq!(system.len(), 2);
    assert!((system.particles()[0].velocity[0] - 4.0).abs() < 1.0e-5);
    assert!((system.particles()[1].velocity[0] - 2.0).abs() < 1.0e-5);
}

#[test]
fn sub_emitter_missing_target_duplicate_names_and_limits_are_rejected() {
    let mut scene = SceneGraph::new(8);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    let mut parent = named_emitter("parent");
    parent.sub_emitters = vec![sub_rule("ghost", true, false, 1, 1)];
    scene.insert_component(owner, parent.clone()).unwrap();
    assert!(ParticleSystem::build(&scene, 16).is_err());
    let child_owner = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(child_owner, named_emitter("ghost"))
        .unwrap();
    assert!(ParticleSystem::build(&scene, 16).is_ok());
    let duplicate = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(duplicate, named_emitter("ghost"))
        .unwrap();
    assert!(ParticleSystem::build(&scene, 16).is_err());

    let mut plain_scene = SceneGraph::new(8);
    let plain_owner = plain_scene.spawn(None, Transform::default()).unwrap();
    plain_scene
        .insert_component(plain_owner, named_emitter("plain"))
        .unwrap();
    let mut system = ParticleSystem::build(&plain_scene, 8).unwrap();
    let extra = plain_scene.spawn(None, Transform::default()).unwrap();
    plain_scene.insert_component(extra, parent.clone()).unwrap();
    assert!(system.sync(&plain_scene).is_err());
    assert_eq!(system.emitter_count(), 1);
    assert!(system.set_emitter(plain_owner, parent.clone()).is_err());

    let rule = sub_rule("target", true, false, 1, 1);
    assert!(rule.valid());
    for invalid in [
        ParticleSubEmitter3D {
            on_birth: false,
            ..rule.clone()
        },
        ParticleSubEmitter3D {
            target: String::new(),
            ..rule.clone()
        },
        ParticleSubEmitter3D {
            target: "x".repeat(ParticleEmitter3D::MAX_NAME_LEN + 1),
            ..rule.clone()
        },
        ParticleSubEmitter3D {
            count: 0,
            ..rule.clone()
        },
        ParticleSubEmitter3D {
            count: ParticleSubEmitter3D::MAX_COUNT + 1,
            ..rule.clone()
        },
        ParticleSubEmitter3D {
            max_depth: 0,
            ..rule.clone()
        },
        ParticleSubEmitter3D {
            max_depth: ParticleSubEmitter3D::MAX_DEPTH + 1,
            ..rule.clone()
        },
        ParticleSubEmitter3D {
            inherit_velocity: 1.5,
            ..rule.clone()
        },
        ParticleSubEmitter3D {
            inherit_velocity: f32::NAN,
            ..rule.clone()
        },
    ] {
        assert!(!invalid.valid());
    }
    let mut too_many = named_emitter("many");
    too_many.sub_emitters = vec![rule.clone(); ParticleSubEmitter3D::MAX_PER_EMITTER + 1];
    assert!(!too_many.valid());
    let mut named = named_emitter("named");
    named.sub_emitters = vec![rule];
    assert!(named.valid());
    let json = serde_json::to_string(&named).unwrap();
    let restored: ParticleEmitter3D = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, named);
    assert!(!{
        let mut invalid_name = named.clone();
        invalid_name.name = Some(String::new());
        invalid_name.valid()
    });
}

mod curves;
mod custom_data;
mod external_forces;
mod legacy_golden;
mod lifetime_by_emitter_speed;
mod lights;
mod modules;
mod simulation_space;
mod texture_sheet;
mod trail;
mod trigger;
mod world_collision;
