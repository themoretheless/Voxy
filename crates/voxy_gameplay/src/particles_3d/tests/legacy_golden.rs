//! Golden evidence that adding over-lifetime curves leaves the legacy emitter
//! path, its RNG stream, its particle results and its JSON encoding unchanged.
//!
//! The hashes below were captured from the pre-curve implementation on this
//! workspace and assert the complete `Particle3D` bit pattern (position,
//! velocity, age, lifetime, colour, end colour, size, end size, damping,
//! rotation, angular velocity) after every step and a mid-run burst. The
//! scenarios deliberately avoid trigonometric / exponential functions: they use
//! a fixed spawn direction, point-shaped volumes and zero damping, so the
//! arithmetic is plain f32 mul/add/sqrt plus the legacy LCG stream.

use super::*;
use voxy_scene::Transform;

const PLAIN_HASH: u64 = 0x1f82_0fa4_3e8d_4411;
const PLAIN_NO_BURST_HASH: u64 = 0xaffb_c4b0_808c_da06;
const MODULES_HASH: u64 = 0xccf6_5fc2_5d99_8ba1;

fn fnv(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

fn hash_particles(hash: &mut u64, particles: &[Particle3D]) {
    fnv(hash, particles.len() as u64);
    for particle in particles {
        for value in particle.position {
            fnv(hash, u64::from(value.to_bits()));
        }
        for value in particle.velocity {
            fnv(hash, u64::from(value.to_bits()));
        }
        fnv(hash, u64::from(particle.age.to_bits()));
        fnv(hash, u64::from(particle.lifetime.to_bits()));
        for value in particle.color {
            fnv(hash, u64::from(value.to_bits()));
        }
        for value in particle.end_color {
            fnv(hash, u64::from(value.to_bits()));
        }
        fnv(hash, u64::from(particle.size.to_bits()));
        fnv(hash, u64::from(particle.end_size.to_bits()));
        fnv(hash, u64::from(particle.damping.to_bits()));
        fnv(hash, u64::from(particle.rotation.to_bits()));
        fnv(hash, u64::from(particle.angular_velocity.to_bits()));
    }
}

fn legacy_hash(emitter: ParticleEmitter3D, steps: usize, dt: f32, burst_at: usize) -> u64 {
    let mut scene = SceneGraph::new(2);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(owner, emitter).unwrap();
    let mut system = ParticleSystem::build(&scene, 64).unwrap();
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    hash_particles(&mut hash, system.particles());
    for step in 0..steps {
        if step == burst_at {
            system.burst(&scene, owner, 2).unwrap();
            hash_particles(&mut hash, system.particles());
        }
        system.step(&scene, dt).unwrap();
        hash_particles(&mut hash, system.particles());
    }
    hash
}

fn plain_legacy_emitter() -> ParticleEmitter3D {
    ParticleEmitter3D {
        rate: 7.0,
        lifetime: 0.9,
        speed: 1.5,
        spread: 0.0,
        gravity: -2.5,
        color: [0.8, 0.4, 0.2, 0.9],
        size: 3.0,
        color_end: Some([0.1, 0.2, 0.3, 0.4]),
        size_end: Some(0.7),
        color_over_lifetime: None,
        size_over_lifetime: None,
        rotation_over_lifetime: None,
        shape: ParticleShape3D::Point,
        direction: Some([0.6, 0.8, 0.0]),
        cone_angle: Some(0.0),
        enabled: true,
        initial_burst: 3,
        duration: 0.0,
        looping: true,
        start_delay: 0.0,
        prewarm: false,
        simulation_speed: 1.0,
        rate_over_distance: 0.0,
        bursts: Vec::new(),
        damping: 0.0,
        color_jitter: 0.3,
        size_jitter: 0.2,
        modules: Vec::new(),
        name: None,
        rotation_min: -0.5,
        rotation_max: 0.75,
        angular_velocity_min: -1.0,
        angular_velocity_max: 2.0,
        sub_emitters: Vec::new(),
        trail: None,
        texture: None,
        texture_sheet: None,
        simulation_space: ParticleSimulationSpace3D::World,
    }
}

fn module_legacy_emitter() -> ParticleEmitter3D {
    let mut emitter = module_emitter(
        0.0,
        vec![
            ParticleModule3D::ForceOverLifetime {
                force: [0.5, 0.0, -0.25],
                randomized: false,
                space: ParticleModuleSpace3D::World,
            },
            ParticleModule3D::ColorBySpeed {
                speed_range: [0.0, 5.0],
                tint_min: [1.0, 1.0, 1.0, 1.0],
                tint_max: [0.5, 1.0, 0.5, 0.75],
            },
            ParticleModule3D::SizeBySpeed {
                speed_range: [0.0, 5.0],
                scale: [1.0, 1.5],
            },
            ParticleModule3D::RotationBySpeed {
                speed_range: [0.0, 5.0],
                angular_velocity: [0.0, 2.0],
            },
        ],
    );
    emitter.rate = 6.0;
    emitter.lifetime = 0.8;
    emitter.speed = 1.5;
    emitter.direction = Some([0.6, 0.8, 0.0]);
    emitter.cone_angle = Some(0.0);
    emitter.gravity = -1.5;
    emitter.color = [0.8, 0.4, 0.2, 0.9];
    emitter.color_end = Some([0.1, 0.2, 0.3, 0.4]);
    emitter.size = 3.0;
    emitter.size_end = Some(0.7);
    emitter.color_jitter = 0.3;
    emitter.size_jitter = 0.2;
    emitter.rotation_min = -0.5;
    emitter.rotation_max = 0.75;
    emitter.angular_velocity_min = -1.0;
    emitter.angular_velocity_max = 2.0;
    emitter.initial_burst = 2;
    emitter
}

#[test]
fn legacy_simulation_bits_and_rng_stream_are_unchanged() {
    assert_eq!(
        legacy_hash(plain_legacy_emitter(), 20, 0.05, 10),
        PLAIN_HASH
    );
    let mut no_burst = plain_legacy_emitter();
    no_burst.initial_burst = 0;
    assert_eq!(legacy_hash(no_burst, 20, 0.05, 10), PLAIN_NO_BURST_HASH);
    assert_eq!(
        legacy_hash(module_legacy_emitter(), 20, 0.05, 10),
        MODULES_HASH
    );
}

#[test]
fn legacy_json_is_unchanged_and_new_fields_default_to_none() {
    // Exact pre-curve encoding of a default emitter (new optional fields are
    // skipped when absent, so the byte sequence is unchanged).
    let default_json = serde_json::to_string(&ParticleEmitter3D::default()).unwrap();
    assert_eq!(
        default_json,
        concat!(
            r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"spread":0.0,"gravity":-9.81,"#,
            r#""color":[1.0,0.8,0.3,1.0],"size":2.0,"shape":{"type":"point"},"#,
            r#""enabled":true,"initial_burst":0,"damping":0.0,"color_jitter":0.0,"#,
            r#""size_jitter":0.0,"rotation_min":0.0,"rotation_max":0.0,"#,
            r#""angular_velocity_min":0.0,"angular_velocity_max":0.0}"#
        )
    );
    // A minimal legacy document deserialises with the new fields defaulted to
    // `None` and serialises back without any `*_over_lifetime` key.
    let minimal: ParticleEmitter3D =
        serde_json::from_str(r#"{"rate":1.0,"lifetime":2.0,"speed":0.0}"#).unwrap();
    assert_eq!(minimal.color_over_lifetime, None);
    assert_eq!(minimal.size_over_lifetime, None);
    assert_eq!(minimal.rotation_over_lifetime, None);
    let json = serde_json::to_string(&minimal).unwrap();
    assert!(!json.contains("over_lifetime"));
    assert_eq!(
        json,
        concat!(
            r#"{"rate":1.0,"lifetime":2.0,"speed":0.0,"spread":0.0,"gravity":-9.81,"#,
            r#""color":[1.0,0.8,0.3,1.0],"size":2.0,"shape":{"type":"point"},"#,
            r#""enabled":true,"initial_burst":0,"damping":0.0,"color_jitter":0.0,"#,
            r#""size_jitter":0.0,"rotation_min":0.0,"rotation_max":0.0,"#,
            r#""angular_velocity_min":0.0,"angular_velocity_max":0.0}"#
        )
    );
    // A full legacy emitter (including every optional pre-curve field) still
    // round-trips without the new keys.
    let full = plain_legacy_emitter();
    let full_json = serde_json::to_string(&full).unwrap();
    assert!(!full_json.contains("over_lifetime"));
    let restored: ParticleEmitter3D = serde_json::from_str(&full_json).unwrap();
    assert_eq!(restored, full);
}
