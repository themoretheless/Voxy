//! Tests for the Unity-style lifetime modules: velocity, force, speed limit,
//! inherited emitter velocity and speed-driven colour/size/rotation.

use super::*;
use glam::Quat;

const WORLD: ParticleModuleSpace3D = ParticleModuleSpace3D::World;
const LOCAL: ParticleModuleSpace3D = ParticleModuleSpace3D::Local;

fn close(actual: f32, expected: f32) -> bool {
    (actual - expected).abs() <= 1.0e-4
}

fn assert_close(actual: f32, expected: f32, context: &str) {
    assert!(
        close(actual, expected),
        "{context}: expected {expected}, got {actual}"
    );
}

fn assert_vec(actual: [f32; 3], expected: [f32; 3], context: &str) {
    for axis in 0..3 {
        assert_close(actual[axis], expected[axis], &format!("{context}[{axis}]"));
    }
}

fn velocity_with(
    linear: [f32; 3],
    orbital: [f32; 3],
    orbital_offset: [f32; 3],
    radial: f32,
    speed_modifier: f32,
    space: ParticleModuleSpace3D,
) -> ParticleModule3D {
    ParticleModule3D::VelocityOverLifetime {
        linear,
        orbital,
        orbital_offset,
        radial,
        speed_modifier,
        space,
    }
}

fn velocity_default() -> ParticleModule3D {
    velocity_with([0.0; 3], [0.0; 3], [0.0; 3], 0.0, 1.0, WORLD)
}

fn force_default() -> ParticleModule3D {
    ParticleModule3D::ForceOverLifetime {
        force: [0.0; 3],
        randomized: false,
        space: WORLD,
    }
}

fn force_with(force: [f32; 3], randomized: bool, space: ParticleModuleSpace3D) -> ParticleModule3D {
    ParticleModule3D::ForceOverLifetime {
        force,
        randomized,
        space,
    }
}

fn limit_with(limit: f32, dampen: f32, drag: f32) -> ParticleModule3D {
    ParticleModule3D::LimitVelocityOverLifetime {
        limit,
        dampen,
        drag,
    }
}

fn limit_default() -> ParticleModule3D {
    limit_with(0.0, 1.0, 0.0)
}

fn inherit(multiplier: f32) -> ParticleModule3D {
    ParticleModule3D::InheritVelocity { multiplier }
}

fn color_by_speed(
    speed_range: [f32; 2],
    tint_min: [f32; 4],
    tint_max: [f32; 4],
) -> ParticleModule3D {
    ParticleModule3D::ColorBySpeed {
        speed_range,
        tint_min,
        tint_max,
    }
}

fn color_default() -> ParticleModule3D {
    color_by_speed([0.0, 1.0], [1.0; 4], [1.0; 4])
}

fn size_by_speed(speed_range: [f32; 2], scale: [f32; 2]) -> ParticleModule3D {
    ParticleModule3D::SizeBySpeed { speed_range, scale }
}

fn size_default() -> ParticleModule3D {
    size_by_speed([0.0, 1.0], [1.0, 1.0])
}

fn rotation_by_speed(speed_range: [f32; 2], angular_velocity: [f32; 2]) -> ParticleModule3D {
    ParticleModule3D::RotationBySpeed {
        speed_range,
        angular_velocity,
    }
}

fn rotation_default() -> ParticleModule3D {
    rotation_by_speed([0.0, 1.0], [0.0, 0.0])
}

fn one_step(modules: Vec<ParticleModule3D>, dt: f32) -> Particle3D {
    let (scene, _, mut system) = module_scene([0.0; 3], module_emitter(0.0, modules));
    system.step(&scene, dt).unwrap();
    system.particles()[0]
}

fn speed_emitter(speed: f32, modules: Vec<ParticleModule3D>) -> ParticleEmitter3D {
    let mut emitter = module_emitter(0.0, modules);
    emitter.speed = speed;
    emitter.direction = Some([1.0, 0.0, 0.0]);
    emitter.cone_angle = Some(0.0);
    emitter
}

fn one_step_speed(speed: f32, modules: Vec<ParticleModule3D>, dt: f32) -> Particle3D {
    let (scene, _, mut system) = module_scene([0.0; 3], speed_emitter(speed, modules));
    system.step(&scene, dt).unwrap();
    system.particles()[0]
}

fn rotated_scene(
    rotation: Quat,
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

fn shift(scene: &mut SceneGraph, owner: NodeId, delta: Vec3) {
    let mut transform = scene.local(owner).unwrap();
    transform.translation += delta;
    scene.set_local(owner, transform).unwrap();
}

#[test]
fn new_module_serde_defaults_roundtrip_and_type_names() {
    let velocity: ParticleModule3D =
        serde_json::from_str(r#"{"type":"velocity_over_lifetime"}"#).unwrap();
    assert_eq!(velocity, velocity_default());
    assert!(velocity.valid());

    let force: ParticleModule3D =
        serde_json::from_str(r#"{"type":"force_over_lifetime"}"#).unwrap();
    assert_eq!(force, force_default());
    assert!(force.valid());

    let limit: ParticleModule3D =
        serde_json::from_str(r#"{"type":"limit_velocity_over_lifetime"}"#).unwrap();
    assert_eq!(limit, limit_default());
    assert!(limit.valid());

    let inherited: ParticleModule3D =
        serde_json::from_str(r#"{"type":"inherit_velocity"}"#).unwrap();
    assert_eq!(inherited, inherit(1.0));
    assert!(inherited.valid());

    let color: ParticleModule3D = serde_json::from_str(r#"{"type":"color_by_speed"}"#).unwrap();
    assert_eq!(color, color_default());
    assert!(color.valid());

    let size: ParticleModule3D = serde_json::from_str(r#"{"type":"size_by_speed"}"#).unwrap();
    assert_eq!(size, size_default());
    assert!(size.valid());

    let rotation: ParticleModule3D =
        serde_json::from_str(r#"{"type":"rotation_by_speed"}"#).unwrap();
    assert_eq!(rotation, rotation_default());
    assert!(rotation.valid());

    let local: ParticleModule3D =
        serde_json::from_str(r#"{"type":"force_over_lifetime","space":"local"}"#).unwrap();
    assert_eq!(local, force_with([0.0; 3], false, LOCAL));
    assert!(
        serde_json::from_str::<ParticleModule3D>(
            r#"{"type":"force_over_lifetime","space":"galaxy"}"#
        )
        .is_err()
    );
    assert!(
        serde_json::from_str::<ParticleModule3D>(r#"{"type":"force_over_lifetime","bogus":1}"#)
            .is_err()
    );
    assert!(
        serde_json::from_str::<ParticleModule3D>(
            r#"{"type":"velocity_over_lifetime","linear":[0,0,0],"bogus":1}"#
        )
        .is_err()
    );

    let full = vec![
        velocity_with(
            [1.0, 2.0, 3.0],
            [0.1, 0.2, 0.3],
            [4.0, 5.0, 6.0],
            -7.0,
            0.5,
            LOCAL,
        ),
        force_with([-1.0, 0.5, 2.0], true, LOCAL),
        limit_with(3.0, 0.25, 0.5),
        inherit(0.75),
        color_by_speed([0.0, 8.0], [1.0, 0.5, 0.25, 1.0], [0.25, 0.5, 1.0, 0.5]),
        size_by_speed([0.0, 8.0], [0.5, 2.0]),
        rotation_by_speed([0.0, 8.0], [-1.0, 2.0]),
    ];
    let emitter = module_emitter(0.0, full.clone());
    assert!(emitter.valid());
    let json = serde_json::to_string(&emitter).unwrap();
    let restored: ParticleEmitter3D = serde_json::from_str(&json).unwrap();
    assert_eq!(restored.modules, full);

    for (module, name) in [
        (&velocity, "velocity_over_lifetime"),
        (&force, "force_over_lifetime"),
        (&limit, "limit_velocity_over_lifetime"),
        (&inherited, "inherit_velocity"),
        (&color, "color_by_speed"),
        (&size, "size_by_speed"),
        (&rotation, "rotation_by_speed"),
    ] {
        assert_eq!(serde_json::to_value(module).unwrap()["type"], name);
    }
    let world = serde_json::to_value(velocity_default()).unwrap();
    assert_eq!(world["space"], "world");
    assert_eq!(world["speed_modifier"], 1.0);
    let local_value = serde_json::to_value(force_with([0.0; 3], false, LOCAL)).unwrap();
    assert_eq!(local_value["space"], "local");
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one table of accepted and rejected boundary values per new module variant"
)]
fn new_module_validation_bounds_are_enforced() {
    let valid = |module: ParticleModule3D| module_emitter(0.0, vec![module]).valid();

    assert!(valid(velocity_with(
        [10_000.0, -10_000.0, 0.0],
        [1_000.0, -1_000.0, 0.0],
        [1_000.0; 3],
        -10_000.0,
        10.0,
        LOCAL
    )));
    assert!(valid(velocity_with(
        [0.0; 3], [0.0; 3], [0.0; 3], 0.0, 0.0, WORLD
    )));
    assert!(!valid(velocity_with(
        [10_000.1, 0.0, 0.0],
        [0.0; 3],
        [0.0; 3],
        0.0,
        1.0,
        WORLD
    )));
    assert!(!valid(velocity_with(
        [f32::NAN, 0.0, 0.0],
        [0.0; 3],
        [0.0; 3],
        0.0,
        1.0,
        WORLD
    )));
    assert!(!valid(velocity_with(
        [0.0; 3],
        [1_000.1, 0.0, 0.0],
        [0.0; 3],
        0.0,
        1.0,
        WORLD
    )));
    assert!(!valid(velocity_with(
        [0.0; 3],
        [0.0; 3],
        [0.0, -1_000.1, 0.0],
        0.0,
        1.0,
        WORLD
    )));
    assert!(!valid(velocity_with(
        [0.0; 3], [0.0; 3], [0.0; 3], 10_000.1, 1.0, WORLD
    )));
    assert!(!valid(velocity_with(
        [0.0; 3], [0.0; 3], [0.0; 3], 0.0, -0.01, WORLD
    )));
    assert!(!valid(velocity_with(
        [0.0; 3], [0.0; 3], [0.0; 3], 0.0, 10.1, WORLD
    )));
    assert!(!valid(velocity_with(
        [0.0; 3],
        [0.0; 3],
        [0.0; 3],
        0.0,
        f32::INFINITY,
        WORLD
    )));

    assert!(valid(force_with([-10_000.0, 0.0, 10_000.0], true, LOCAL)));
    assert!(!valid(force_with([10_000.1, 0.0, 0.0], false, WORLD)));
    assert!(!valid(force_with([0.0, f32::NAN, 0.0], true, WORLD)));

    assert!(valid(limit_with(10_000.0, 1.0, 1_000.0)));
    assert!(valid(limit_with(0.0, 0.0, 0.0)));
    assert!(!valid(limit_with(-0.01, 1.0, 0.0)));
    assert!(!valid(limit_with(10_000.1, 1.0, 0.0)));
    assert!(!valid(limit_with(1.0, 1.1, 0.0)));
    assert!(!valid(limit_with(1.0, -0.01, 0.0)));
    assert!(!valid(limit_with(1.0, f32::NAN, 0.0)));
    assert!(!valid(limit_with(1.0, 1.0, -0.1)));
    assert!(!valid(limit_with(1.0, 1.0, 1_000.1)));
    assert!(!valid(limit_with(1.0, 1.0, f32::INFINITY)));

    assert!(valid(inherit(10.0)));
    assert!(valid(inherit(-10.0)));
    assert!(!valid(inherit(10.01)));
    assert!(!valid(inherit(f32::NAN)));

    assert!(valid(color_by_speed(
        [0.0, 10_000.0],
        [0.0, 0.0, 0.0, 0.0],
        [1.0; 4]
    )));
    assert!(valid(color_by_speed([5.0, 5.0], [1.0; 4], [1.0; 4])));
    assert!(!valid(color_by_speed([1.0, 0.0], [1.0; 4], [1.0; 4])));
    assert!(!valid(color_by_speed([0.0, 10_000.1], [1.0; 4], [1.0; 4])));
    assert!(!valid(color_by_speed([f32::NAN, 1.0], [1.0; 4], [1.0; 4])));
    assert!(!valid(color_by_speed(
        [0.0, 1.0],
        [1.1, 0.0, 0.0, 0.0],
        [1.0; 4]
    )));
    assert!(!valid(color_by_speed(
        [0.0, 1.0],
        [1.0; 4],
        [1.0, -0.1, 1.0, 1.0]
    )));
    assert!(!valid(color_by_speed(
        [0.0, 1.0],
        [1.0; 4],
        [1.0, 1.0, f32::NAN, 1.0]
    )));

    assert!(valid(size_by_speed([0.0, 10.0], [0.0, 16.0])));
    assert!(!valid(size_by_speed([0.0, 10.0], [-0.01, 1.0])));
    assert!(!valid(size_by_speed([0.0, 10.0], [1.0, 16.1])));
    assert!(!valid(size_by_speed([0.0, 10.0], [1.0, f32::NAN])));
    assert!(!valid(size_by_speed([10.0, 0.0], [1.0, 1.0])));

    assert!(valid(rotation_by_speed([0.0, 1.0], [-1_000.0, 1_000.0])));
    assert!(!valid(rotation_by_speed([0.0, 10.0], [1_000.1, 0.0])));
    assert!(!valid(rotation_by_speed([0.0, 10.0], [0.0, f32::NAN])));
    assert!(!valid(rotation_by_speed([-1.0, 10.0], [0.0, 0.0])));

    // The hard module limit stays 16 and now counts the new variants too.
    assert_eq!(ParticleModule3D::MAX_PER_EMITTER, 16);
    let mut at_limit = module_emitter(0.0, vec![force_default(); 16]);
    assert!(at_limit.valid());
    at_limit.modules.push(velocity_default());
    assert!(!at_limit.valid());
    let mut at_limit_new = module_emitter(0.0, vec![rotation_by_speed([0.0, 1.0], [0.0, 0.0]); 16]);
    assert!(at_limit_new.valid());
    at_limit_new.modules.push(limit_default());
    assert!(!at_limit_new.valid());
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one test walks linear, radial, all three orbital axes and speed_modifier for exact values"
)]
fn velocity_over_lifetime_linear_radial_orbital_and_speed_modifier() {
    let linear = one_step(
        vec![velocity_with(
            [2.0, -4.0, 0.0],
            [0.0; 3],
            [0.0; 3],
            0.0,
            1.0,
            WORLD,
        )],
        0.5,
    );
    assert_vec(linear.velocity, [1.0, -2.0, 0.0], "linear velocity");
    assert_vec(linear.position, [0.5, -1.0, 0.0], "linear position");

    let radial = one_step(
        vec![velocity_with(
            [0.0; 3],
            [0.0; 3],
            [2.0, 0.0, 0.0],
            4.0,
            1.0,
            WORLD,
        )],
        0.5,
    );
    assert_vec(radial.velocity, [-2.0, 0.0, 0.0], "radial velocity");
    assert_vec(radial.position, [-1.0, 0.0, 0.0], "radial position");

    let quarter = std::f32::consts::FRAC_PI_4;
    let cos = quarter.cos();
    let sin = quarter.sin();

    let x_axis = one_step(
        vec![velocity_with(
            [0.0; 3],
            [std::f32::consts::FRAC_PI_2, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            0.0,
            1.0,
            WORLD,
        )],
        0.5,
    );
    assert_vec(x_axis.velocity, [0.0; 3], "orbital-x velocity");
    assert_vec(
        x_axis.position,
        [0.0, 1.0 - cos, -sin],
        "orbital-x position",
    );

    let y_axis = one_step(
        vec![velocity_with(
            [0.0; 3],
            [0.0, std::f32::consts::FRAC_PI_2, 0.0],
            [0.0, 0.0, 1.0],
            0.0,
            1.0,
            WORLD,
        )],
        0.5,
    );
    assert_vec(y_axis.velocity, [0.0; 3], "orbital-y velocity");
    assert_vec(
        y_axis.position,
        [-sin, 0.0, 1.0 - cos],
        "orbital-y position",
    );

    let z_axis = one_step(
        vec![velocity_with(
            [0.0; 3],
            [0.0, 0.0, std::f32::consts::FRAC_PI_2],
            [1.0, 0.0, 0.0],
            0.0,
            1.0,
            WORLD,
        )],
        0.5,
    );
    assert_vec(z_axis.velocity, [0.0; 3], "orbital-z velocity");
    assert_vec(
        z_axis.position,
        [1.0 - cos, -sin, 0.0],
        "orbital-z position",
    );

    // speed_modifier scales the stored velocity by speed_modifier^dt.
    let fast = one_step_speed(
        1.0,
        vec![velocity_with([0.0; 3], [0.0; 3], [0.0; 3], 0.0, 4.0, WORLD)],
        0.5,
    );
    assert_vec(fast.velocity, [2.0, 0.0, 0.0], "speed_modifier velocity");
    assert_vec(fast.position, [1.0, 0.0, 0.0], "speed_modifier position");

    let frozen = one_step_speed(
        1.0,
        vec![velocity_with([0.0; 3], [0.0; 3], [0.0; 3], 0.0, 0.0, WORLD)],
        0.5,
    );
    assert_vec(frozen.velocity, [0.0; 3], "zero speed_modifier velocity");
    assert_vec(frozen.position, [0.0; 3], "zero speed_modifier position");

    // The modifier also scales orbital displacement of the same module.
    let scaled_orbit = one_step(
        vec![velocity_with(
            [0.0; 3],
            [0.0, 0.0, std::f32::consts::FRAC_PI_2],
            [1.0, 0.0, 0.0],
            0.0,
            0.5,
            WORLD,
        )],
        0.5,
    );
    let scale = 0.5_f32.sqrt();
    assert_vec(
        scaled_orbit.position,
        [(1.0 - cos) * scale, -sin * scale, 0.0],
        "speed_modifier orbital position",
    );
}

#[test]
fn velocity_and_force_modules_respect_local_space() {
    let z_rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let local_linear = rotated_scene(
        z_rotation,
        module_emitter(
            0.0,
            vec![velocity_with(
                [1.0, 0.0, 0.0],
                [0.0; 3],
                [0.0; 3],
                0.0,
                1.0,
                LOCAL,
            )],
        ),
    );
    let (scene, _, mut system) = local_linear;
    system.step(&scene, 0.5).unwrap();
    let particle = system.particles()[0];
    assert_vec(particle.velocity, [0.0, 0.5, 0.0], "local linear velocity");
    assert_vec(particle.position, [0.0, 0.25, 0.0], "local linear position");

    let world_linear = one_step(
        vec![velocity_with(
            [1.0, 0.0, 0.0],
            [0.0; 3],
            [0.0; 3],
            0.0,
            1.0,
            WORLD,
        )],
        0.5,
    );
    assert_vec(
        world_linear.velocity,
        [0.5, 0.0, 0.0],
        "world linear velocity",
    );

    let (scene, _, mut system) = rotated_scene(
        z_rotation,
        module_emitter(0.0, vec![force_with([1.0, 0.0, 0.0], false, LOCAL)]),
    );
    system.step(&scene, 0.5).unwrap();
    let particle = system.particles()[0];
    assert_vec(particle.velocity, [0.0, 0.5, 0.0], "local force velocity");
    assert_vec(particle.position, [0.0, 0.25, 0.0], "local force position");

    // Local orbital axes and offset follow the emitter rotation: rotating the
    // emitter 90 degrees around Y turns local Z into world X and local X offset
    // into world -Z.
    let y_rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let (scene, _, mut system) = rotated_scene(
        y_rotation,
        module_emitter(
            0.0,
            vec![velocity_with(
                [0.0; 3],
                [0.0, 0.0, std::f32::consts::FRAC_PI_2],
                [1.0, 0.0, 0.0],
                0.0,
                1.0,
                LOCAL,
            )],
        ),
    );
    system.step(&scene, 0.5).unwrap();
    let particle = system.particles()[0];
    let quarter = std::f32::consts::FRAC_PI_4;
    assert_vec(
        particle.position,
        [0.0, -quarter.sin(), quarter.cos() - 1.0],
        "local orbital position",
    );
    let world_orbit = one_step(
        vec![velocity_with(
            [0.0; 3],
            [0.0, 0.0, std::f32::consts::FRAC_PI_2],
            [1.0, 0.0, 0.0],
            0.0,
            1.0,
            WORLD,
        )],
        0.5,
    );
    assert_vec(
        world_orbit.position,
        [1.0 - quarter.cos(), -quarter.sin(), 0.0],
        "world orbital position",
    );
}

#[test]
fn force_over_lifetime_is_additive_and_deterministically_randomized() {
    let force = one_step(vec![force_with([0.0, 10.0, 0.0], false, WORLD)], 0.25);
    assert_vec(force.velocity, [0.0, 2.5, 0.0], "force velocity");
    assert_vec(force.position, [0.0, 0.625, 0.0], "force position");

    let mut emitter = module_emitter(0.0, vec![force_with([0.0, 8.0, 0.0], true, WORLD)]);
    emitter.lifetime = 4.0;
    let (scene, _, mut first) = module_scene([0.0; 3], emitter.clone());
    let (second_scene, _, mut second) = module_scene([0.0; 3], emitter);
    first.step(&scene, 0.25).unwrap();
    second.step(&second_scene, 0.25).unwrap();
    assert_eq!(first.particles(), second.particles());
    let particle = first.particles()[0];
    assert_close(
        Vec3::from_array(particle.velocity).length(),
        2.0,
        "randomized force magnitude",
    );
    assert!(
        particle.velocity[0].abs() + particle.velocity[2].abs() > 1.0e-4,
        "randomized force should not keep the authored +Y direction"
    );
    let direction = Vec3::from_array(particle.velocity).normalize();
    first.step(&scene, 0.25).unwrap();
    let second_step = first.particles()[0];
    assert_close(
        Vec3::from_array(second_step.velocity).length(),
        4.0,
        "randomized force magnitude after two steps",
    );
    assert!(
        (Vec3::from_array(second_step.velocity).normalize() - direction).length() < 1.0e-4,
        "a particle keeps its random force direction for its whole life"
    );

    // A randomized force module must not consume the legacy particle RNG
    // stream: spawn positions/rotations stay identical to a module-free emitter.
    let mut plain = module_emitter(0.0, Vec::new());
    plain.rate = 4.0;
    plain.initial_burst = 0;
    let mut randomized = module_emitter(0.0, vec![force_with([0.0, 8.0, 0.0], true, WORLD)]);
    randomized.rate = 4.0;
    randomized.initial_burst = 0;
    let (scene_plain, owner_plain, mut plain_system) = module_scene([0.0; 3], plain);
    let (scene_random, owner_random, mut random_system) = module_scene([0.0; 3], randomized);
    plain_system.step(&scene_plain, 0.5).unwrap();
    random_system.step(&scene_random, 0.5).unwrap();
    plain_system.burst(&scene_plain, owner_plain, 2).unwrap();
    random_system.burst(&scene_random, owner_random, 2).unwrap();
    let plain_last = plain_system.particles().last().unwrap();
    let random_last = random_system.particles().last().unwrap();
    assert_vec(plain_last.position, random_last.position, "RNG position");
    assert_eq!(plain_last.rotation, random_last.rotation);
    assert_eq!(plain_last.color, random_last.color);
    assert_eq!(plain_last.size, random_last.size);
}

#[test]
fn limit_velocity_clamps_dampens_and_drags() {
    let clamped = one_step_speed(10.0, vec![limit_with(4.0, 1.0, 0.0)], 0.25);
    assert_vec(clamped.velocity, [4.0, 0.0, 0.0], "limit velocity");
    assert_vec(clamped.position, [1.0, 0.0, 0.0], "limit position");

    let half = one_step_speed(10.0, vec![limit_with(4.0, 0.5, 0.0)], 0.25);
    assert_close(half.velocity[0], 7.0, "dampen 0.5 velocity");
    assert_close(half.position[0], 1.75, "dampen 0.5 position");

    let undamped = one_step_speed(10.0, vec![limit_with(4.0, 0.0, 0.0)], 0.25);
    assert_close(undamped.velocity[0], 10.0, "dampen 0 velocity");
    assert_close(undamped.position[0], 2.5, "dampen 0 position");

    let below = one_step_speed(2.0, vec![limit_with(4.0, 1.0, 0.0)], 0.25);
    assert_close(below.velocity[0], 2.0, "below-limit velocity");
    assert_close(below.position[0], 0.5, "below-limit position");

    let dragged = one_step_speed(10.0, vec![limit_with(0.0, 1.0, 2.0)], 0.5);
    let expected = 10.0 * (-2.0_f32 * 0.5).exp();
    assert_close(dragged.velocity[0], expected, "drag velocity");
    assert_close(dragged.position[0], expected * 0.5, "drag position");

    let dragged_then_clamped = one_step_speed(10.0, vec![limit_with(1.0, 1.0, 2.0)], 0.5);
    assert_close(
        dragged_then_clamped.velocity[0],
        1.0,
        "post-drag clamp velocity",
    );
    assert_close(
        dragged_then_clamped.position[0],
        0.5,
        "post-drag clamp position",
    );

    let no_op = one_step_speed(10.0, vec![limit_default()], 0.25);
    assert_close(no_op.velocity[0], 10.0, "default limit velocity");
    assert_close(no_op.position[0], 2.5, "default limit position");
}

#[test]
fn compounded_speed_modifier_stays_finite_and_bounded() {
    let mut emitter = speed_emitter(
        10.0,
        vec![velocity_with(
            [0.0; 3], [0.0; 3], [0.0; 3], 0.0, 10.0, WORLD,
        )],
    );
    emitter.lifetime = 60.0;
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    for _ in 0..40 {
        system.step(&scene, 1.0).unwrap();
    }
    let particle = system.particles()[0];
    let speed = Vec3::from_array(particle.velocity).length();
    assert!(speed.is_finite(), "speed must stay finite");
    assert!(
        speed <= ParticleModule3D::MAX_PARTICLE_SPEED + 1.0e-3,
        "speed {speed} exceeded the integration bound"
    );
    assert!(speed > ParticleModule3D::MAX_PARTICLE_SPEED * 0.99);
    assert!(particle.position.iter().all(|value| value.is_finite()));
}

#[test]
fn inherit_velocity_uses_emitter_step_motion_at_spawn_only() {
    let mut emitter = module_emitter(0.0, vec![inherit(1.0)]);
    emitter.initial_burst = 0;
    emitter.rate = 8.0;
    emitter.lifetime = 10.0;
    let (mut scene, owner, mut system) = module_scene([0.0; 3], emitter);
    shift(&mut scene, owner, Vec3::new(2.0, 0.0, 0.0));
    system.step(&scene, 0.25).unwrap();
    assert_eq!(system.len(), 2);
    for particle in system.particles() {
        assert_vec(particle.velocity, [8.0, 0.0, 0.0], "inherited velocity");
        assert_close(particle.position[0], 4.0, "inherited position");
    }

    // The emitter stops moving: particles spawned by the next step inherit
    // nothing, while the already-spawned particles keep their velocity.
    system.step(&scene, 0.25).unwrap();
    assert_eq!(system.len(), 4);
    assert_vec(
        system.particles()[0].velocity,
        [8.0, 0.0, 0.0],
        "old velocity",
    );
    assert_close(system.particles()[0].position[0], 6.0, "old position");
    assert_vec(system.particles()[2].velocity, [0.0; 3], "new velocity");
    assert_close(system.particles()[2].position[0], 2.0, "new position");

    let mut half = module_emitter(0.0, vec![inherit(0.5)]);
    half.initial_burst = 0;
    half.rate = 8.0;
    let (mut scene, owner, mut half_system) = module_scene([0.0; 3], half);
    shift(&mut scene, owner, Vec3::new(2.0, 0.0, 0.0));
    half_system.step(&scene, 0.25).unwrap();
    assert_vec(
        half_system.particles()[0].velocity,
        [4.0, 0.0, 0.0],
        "half velocity",
    );
    assert_close(half_system.particles()[0].position[0], 3.0, "half position");

    // Summed multipliers and the bounded emitter velocity.
    let mut summed = module_emitter(0.0, vec![inherit(0.25), inherit(0.75)]);
    summed.initial_burst = 0;
    summed.rate = 8.0;
    let (mut scene, owner, mut summed_system) = module_scene([0.0; 3], summed);
    shift(&mut scene, owner, Vec3::new(2.0, 0.0, 0.0));
    summed_system.step(&scene, 0.25).unwrap();
    assert_vec(
        summed_system.particles()[0].velocity,
        [8.0, 0.0, 0.0],
        "summed velocity",
    );

    let mut teleport = module_emitter(0.0, vec![inherit(1.0)]);
    teleport.initial_burst = 0;
    teleport.rate = 8.0;
    let (mut scene, owner, mut teleport_system) = module_scene([0.0; 3], teleport);
    shift(&mut scene, owner, Vec3::new(500.0, 0.0, 0.0));
    teleport_system.step(&scene, 0.25).unwrap();
    assert_close(
        teleport_system.particles()[0].velocity[0],
        ParticleModule3D::MAX_INHERITED_SPEED,
        "inherited velocity clamp",
    );
    assert_close(
        teleport_system.particles()[0].position[0],
        750.0,
        "clamped position",
    );

    // Initial bursts happen before the first step and inherit zero.
    let (mut scene, owner, mut burst_system) =
        module_scene([0.0; 3], module_emitter(0.0, vec![inherit(1.0)]));
    shift(&mut scene, owner, Vec3::new(2.0, 0.0, 0.0));
    burst_system.step(&scene, 0.25).unwrap();
    assert_vec(
        burst_system.particles()[0].velocity,
        [0.0; 3],
        "initial burst velocity",
    );
    assert_vec(
        burst_system.particles()[0].position,
        [0.0; 3],
        "initial burst position",
    );
}

#[test]
fn color_by_speed_tints_start_and_end_colors_without_compounding() {
    let mut emitter = speed_emitter(
        10.0,
        vec![color_by_speed(
            [0.0, 10.0],
            [1.0; 4],
            [0.5, 0.25, 0.75, 0.5],
        )],
    );
    emitter.color = [1.0, 0.5, 0.25, 1.0];
    emitter.color_end = Some([0.25, 0.5, 0.75, 0.5]);
    let (scene, owner, mut system) = module_scene([0.0; 3], emitter);
    system.step(&scene, 0.5).unwrap();
    let first = system.particles()[0];
    for (channel, expected) in [0.5, 0.125, 0.1875, 0.5].into_iter().enumerate() {
        assert_close(first.color[channel], expected, "tinted color");
    }
    for (channel, expected) in [0.125, 0.125, 0.5625, 0.25].into_iter().enumerate() {
        assert_close(first.end_color[channel], expected, "tinted end color");
    }
    system.step(&scene, 0.5).unwrap();
    let second = system.particles()[0];
    assert_eq!(second.color, first.color, "tint must not compound");
    assert_eq!(
        second.end_color, first.end_color,
        "end tint must not compound"
    );

    // Halfway through the speed range interpolates linearly between the tints.
    let halfway = one_step_speed(
        5.0,
        vec![color_by_speed(
            [0.0, 10.0],
            [1.0, 1.0, 1.0, 1.0],
            [0.5, 0.25, 0.75, 0.5],
        )],
        0.5,
    );
    for (channel, expected) in [0.75, 0.625, 0.875, 0.75].into_iter().enumerate() {
        assert_close(halfway.color[channel], expected, "half-range tint");
    }

    // Removing the module restores the spawn-time base values next step.
    let mut bare = scene
        .component::<ParticleEmitter3D>(owner)
        .unwrap()
        .cloned()
        .unwrap();
    bare.modules.clear();
    assert!(system.set_emitter(owner, bare).unwrap());
    system.step(&scene, 0.5).unwrap();
    let restored = system.particles()[0];
    assert_eq!(restored.color, [1.0, 0.5, 0.25, 1.0]);
    assert_eq!(restored.end_color, [0.25, 0.5, 0.75, 0.5]);
}

#[test]
fn size_by_speed_scales_start_and_end_size_without_compounding() {
    let mut emitter = speed_emitter(10.0, vec![size_by_speed([0.0, 10.0], [1.0, 2.0])]);
    emitter.size = 2.0;
    emitter.size_end = Some(4.0);
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    system.step(&scene, 0.5).unwrap();
    let first = system.particles()[0];
    assert_close(first.size, 4.0, "scaled size");
    assert_close(first.end_size, 8.0, "scaled end_size");
    system.step(&scene, 0.5).unwrap();
    let second = system.particles()[0];
    assert_close(second.size, 4.0, "size must not compound");
    assert_close(second.end_size, 8.0, "end_size must not compound");

    let halfway = one_step_speed(5.0, vec![size_by_speed([0.0, 10.0], [1.0, 2.0])], 0.5);
    assert_close(halfway.size, 1.5, "half-range size");
    assert_close(halfway.end_size, 1.5, "half-range end size");

    // Degenerate range: the low endpoint applies below the range, the high
    // endpoint at or above it.
    let high = one_step_speed(10.0, vec![size_by_speed([10.0, 10.0], [1.0, 2.0])], 0.5);
    assert_close(high.size, 2.0, "degenerate high size");
    let low = one_step_speed(9.0, vec![size_by_speed([10.0, 10.0], [1.0, 2.0])], 0.5);
    assert_close(low.size, 1.0, "degenerate low size");
}

#[test]
fn rotation_by_speed_adds_a_speed_mapped_spin_rate() {
    let mut emitter = speed_emitter(10.0, vec![rotation_by_speed([0.0, 10.0], [0.0, 2.0])]);
    emitter.angular_velocity_min = 0.5;
    emitter.angular_velocity_max = 0.5;
    let (scene, _, mut system) = module_scene([0.0; 3], emitter);
    system.step(&scene, 0.5).unwrap();
    let first = system.particles()[0];
    assert_close(first.angular_velocity, 2.5, "rotation-by-speed rate");
    assert_close(first.rotation, 1.25, "rotation-by-speed rotation");
    system.step(&scene, 0.5).unwrap();
    let second = system.particles()[0];
    assert_close(second.angular_velocity, 2.5, "rate must not compound");
    assert_close(second.rotation, 2.5, "rotation accumulates");

    let halfway = {
        let mut emitter = speed_emitter(5.0, vec![rotation_by_speed([0.0, 10.0], [-2.0, 2.0])]);
        emitter.angular_velocity_min = 0.5;
        emitter.angular_velocity_max = 0.5;
        let (scene, _, mut system) = module_scene([0.0; 3], emitter);
        system.step(&scene, 0.5).unwrap();
        system.particles()[0]
    };
    assert_close(halfway.angular_velocity, 0.5, "half-range additive rate");
    assert_close(halfway.rotation, 0.25, "half-range rotation");

    // Zero-rate defaults keep the emitter's own angular velocity untouched.
    let plain = {
        let mut emitter = speed_emitter(10.0, Vec::new());
        emitter.angular_velocity_min = 0.5;
        emitter.angular_velocity_max = 0.5;
        let (scene, _, mut system) = module_scene([0.0; 3], emitter);
        system.step(&scene, 0.5).unwrap();
        system.particles()[0]
    };
    let neutral = {
        let mut emitter = speed_emitter(10.0, vec![rotation_default()]);
        emitter.angular_velocity_min = 0.5;
        emitter.angular_velocity_max = 0.5;
        let (scene, _, mut system) = module_scene([0.0; 3], emitter);
        system.step(&scene, 0.5).unwrap();
        system.particles()[0]
    };
    assert_eq!(neutral.rotation, plain.rotation);
    assert_eq!(neutral.angular_velocity, plain.angular_velocity);
}

#[test]
fn limit_velocity_runs_after_all_force_stages_and_byspeed_sees_limited_speed() {
    let modules = vec![
        limit_with(3.0, 1.0, 0.0),
        velocity_with([40.0, 0.0, 0.0], [0.0; 3], [0.0; 3], 0.0, 1.0, WORLD),
        force_with([60.0, 0.0, 0.0], false, WORLD),
        color_by_speed([0.0, 3.0], [1.0; 4], [0.0, 1.0, 1.0, 1.0]),
        size_by_speed([0.0, 3.0], [1.0, 2.0]),
    ];
    let particle = one_step(modules, 0.25);
    // 40 + 60 = 100 acceleration units for 0.25 s = 25, limited to 3.
    assert_vec(particle.velocity, [3.0, 0.0, 0.0], "post-limit velocity");
    assert_vec(particle.position, [0.75, 0.0, 0.0], "post-limit position");
    // ColorBySpeed/SizeBySpeed sampled the clamped speed of 3, not 25.
    assert_close(particle.color[0], 0.0, "color-by-speed red");
    assert_close(particle.color[1], 1.0, "color-by-speed green");
    assert_close(particle.size, 2.0, "size-by-speed at the range maximum");
}

#[test]
fn new_module_defaults_keep_legacy_particles_bit_identical() {
    let no_op_modules = vec![
        velocity_default(),
        force_default(),
        limit_default(),
        inherit(1.0),
        color_default(),
        size_default(),
        rotation_default(),
    ];
    let (scene_plain, _, mut plain) = module_scene([0.0; 3], module_emitter(-9.81, Vec::new()));
    let (scene_decorated, _, mut decorated) =
        module_scene([0.0; 3], module_emitter(-9.81, no_op_modules));
    plain.step(&scene_plain, 0.5).unwrap();
    decorated.step(&scene_decorated, 0.5).unwrap();
    assert_eq!(plain.particles(), decorated.particles());
}

#[test]
fn new_modules_are_deterministic_across_identical_systems() {
    let modules = vec![
        velocity_with(
            [3.0, 1.0, -2.0],
            [0.0, 0.3, 0.5],
            [0.5, 0.0, 0.0],
            1.5,
            0.9,
            LOCAL,
        ),
        force_with([1.0, -2.0, 0.5], true, WORLD),
        limit_with(4.0, 0.8, 0.2),
        color_by_speed([0.0, 4.0], [1.0; 4], [0.5, 0.5, 0.5, 1.0]),
        size_by_speed([0.0, 4.0], [0.5, 1.5]),
        rotation_by_speed([0.0, 4.0], [-1.0, 1.0]),
        inherit(0.5),
    ];
    let mut emitter = module_emitter(0.0, modules);
    emitter.rate = 20.0;
    emitter.lifetime = 3.0;
    emitter.initial_burst = 2;
    emitter.speed = 3.0;
    emitter.spread = 0.3;
    let (mut scene_a, owner_a, mut a) = module_scene([1.0, 0.0, 0.0], emitter.clone());
    let (mut scene_b, owner_b, mut b) = module_scene([1.0, 0.0, 0.0], emitter);
    for step in 0..8 {
        let delta = Vec3::new(0.05 * step as f32, 0.0, 0.0);
        shift(&mut scene_a, owner_a, delta);
        shift(&mut scene_b, owner_b, delta);
        a.step(&scene_a, 0.1).unwrap();
        b.step(&scene_b, 0.1).unwrap();
        assert_eq!(a.particles(), b.particles());
        assert!(a.particles().iter().all(|particle| {
            particle.position.iter().all(|value| value.is_finite())
                && particle.velocity.iter().all(|value| value.is_finite())
                && particle.color.iter().all(|value| value.is_finite())
                && particle.rotation.is_finite()
        }));
    }
    assert!(!a.is_empty());
}
