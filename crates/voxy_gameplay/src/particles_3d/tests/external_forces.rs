//! External-force volume module coverage: component serde/validation,
//! world-space shape containment, translation/offset and ignored node
//! rotation/scale, overlap summation, multiplier/order semantics, limit-stage
//! ordering, inactive/disabled volumes, budget, live scene edits, legacy
//! isolation and prewarm parity.

use super::*;
use glam::Quat;
use voxy_scene::Transform;

fn close(actual: f32, expected: f32, context: &str) {
    assert!(
        (actual - expected).abs() <= 1.0e-4,
        "{context}: expected {expected}, got {actual}"
    );
}

fn assert_vec(actual: [f32; 3], expected: [f32; 3], context: &str) {
    for axis in 0..3 {
        close(actual[axis], expected[axis], &format!("{context}[{axis}]"));
    }
}

fn force_module(multiplier: f32) -> ParticleModule3D {
    ParticleModule3D::ExternalForces { multiplier }
}

fn sphere(radius: f32) -> ParticleFieldShape3D {
    ParticleFieldShape3D::Sphere { radius }
}

fn force_element(shape: ParticleFieldShape3D, force: [f32; 3]) -> ParticleExternalForceElement {
    ParticleExternalForceElement {
        shape,
        offset: [0.0; 3],
        force,
        enabled: true,
    }
}

fn add_force_node(
    scene: &mut SceneGraph,
    translation: [f32; 3],
    element: ParticleExternalForceElement,
) -> NodeId {
    add_force_node_with(
        scene,
        Transform {
            translation: Vec3::from_array(translation),
            ..Transform::default()
        },
        element,
    )
}

fn add_force_node_with(
    scene: &mut SceneGraph,
    transform: Transform,
    element: ParticleExternalForceElement,
) -> NodeId {
    let node = scene.spawn(None, transform).unwrap();
    scene.insert_component(node, element).unwrap();
    node
}

/// One pre-built emitter particle (at `emitter_translation`, zero velocity)
/// stepped once against a volume added after `build` (a live scene edit).
fn step_against_volume(
    emitter_translation: [f32; 3],
    multiplier: f32,
    volume_transform: Transform,
    element: ParticleExternalForceElement,
    dt: f32,
) -> Particle3D {
    let (mut scene, _, mut system) = module_scene(
        emitter_translation,
        module_emitter(0.0, vec![force_module(multiplier)]),
    );
    add_force_node_with(&mut scene, volume_transform, element);
    system.step(&scene, dt).unwrap();
    assert_eq!(system.len(), 1);
    system.particles()[0]
}

fn step_against_volume_at(
    emitter_translation: [f32; 3],
    multiplier: f32,
    volume_translation: [f32; 3],
    element: ParticleExternalForceElement,
    dt: f32,
) -> Particle3D {
    let transform = Transform {
        translation: Vec3::from_array(volume_translation),
        ..Transform::default()
    };
    step_against_volume(emitter_translation, multiplier, transform, element, dt)
}

fn scene_with_emitter(emitter: ParticleEmitter3D) -> (SceneGraph, NodeId) {
    let mut scene = SceneGraph::new(3);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(owner, emitter).unwrap();
    (scene, owner)
}

/// `module_scene` equivalent with enough scene node slots for extra volumes.
fn module_scene_with_nodes(
    translation: [f32; 3],
    emitter: ParticleEmitter3D,
    node_capacity: usize,
) -> (SceneGraph, NodeId, ParticleSystem) {
    let mut scene = SceneGraph::new(node_capacity);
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

#[test]
fn external_force_element_serde_defaults_roundtrip_and_validation_bounds() {
    let element: ParticleExternalForceElement =
        serde_json::from_str(r#"{"shape":{"type":"sphere","radius":2.0},"force":[1.0,-2.0,3.5]}"#)
            .unwrap();
    assert_eq!(element.offset, [0.0; 3]);
    assert!(element.enabled);
    assert!(element.valid());
    let value = serde_json::to_value(&element).unwrap();
    assert_eq!(value["shape"]["type"], "sphere");
    assert_eq!(value["enabled"], serde_json::json!(true));
    assert_eq!(value["offset"], serde_json::json!([0.0, 0.0, 0.0]));
    let restored: ParticleExternalForceElement = serde_json::from_str(&value.to_string()).unwrap();
    assert_eq!(restored, element);

    let full: ParticleExternalForceElement = serde_json::from_str(
        r#"{"shape":{"type":"box","half_extents":[1.0,2.0,3.0]},"offset":[1.0,-2.0,3.0],"force":[4.0,5.0,6.0],"enabled":false}"#,
    )
    .unwrap();
    assert_eq!(full.offset, [1.0, -2.0, 3.0]);
    assert!(!full.enabled);
    assert!(full.valid());
    assert_eq!(
        serde_json::to_value(&full).unwrap()["shape"]["half_extents"],
        serde_json::json!([1.0, 2.0, 3.0])
    );
    assert!(
        !serde_json::to_value(&full).unwrap()["enabled"]
            .as_bool()
            .unwrap()
    );

    // Unknown/missing fields are rejected by the serde contract.
    for bad in [
        r#"{"shape":{"type":"sphere","radius":1.0},"force":[0.0,0.0,0.0],"bogus":1}"#,
        r#"{"shape":{"type":"sphere","radius":1.0,"bogus":1},"force":[0.0,0.0,0.0]}"#,
        r#"{"shape":{"type":"sphere","radius":1.0}}"#,
        r#"{"force":[0.0,0.0,0.0]}"#,
    ] {
        assert!(
            serde_json::from_str::<ParticleExternalForceElement>(bad).is_err(),
            "{bad}"
        );
    }

    // Boundary values and every shape family are accepted when valid.
    let mut boundary = force_element(sphere(1.0), [10_000.0, -10_000.0, 0.0]);
    boundary.offset = [1_000.0, -1_000.0, 0.0];
    assert!(boundary.valid());
    for shape in [
        sphere(0.001),
        ParticleFieldShape3D::Box {
            half_extents: [0.001, 1_000.0, 1.0],
        },
        ParticleFieldShape3D::Cylinder {
            radius: 1_000.0,
            half_height: 0.001,
        },
        ParticleFieldShape3D::Torus {
            major_radius: 2.0,
            minor_radius: 1.0,
        },
    ] {
        let mut element = force_element(shape, [0.0; 3]);
        element.offset = [0.0; 3];
        assert!(element.valid(), "{element:?}");
    }

    let mut invalid = force_element(sphere(1.0), [0.0; 3]);
    invalid.shape = sphere(0.0);
    assert!(!invalid.valid());
    invalid.shape = sphere(1_001.0);
    assert!(!invalid.valid());
    invalid.shape = ParticleFieldShape3D::Box {
        half_extents: [1.0, 0.0, 1.0],
    };
    assert!(!invalid.valid());
    invalid.shape = ParticleFieldShape3D::Cylinder {
        radius: 1.0,
        half_height: f32::NAN,
    };
    assert!(!invalid.valid());
    invalid.shape = ParticleFieldShape3D::Torus {
        major_radius: 1.0,
        minor_radius: 1.0,
    };
    assert!(!invalid.valid());

    let mut bad_offset = force_element(sphere(1.0), [0.0; 3]);
    bad_offset.offset = [1_000.1, 0.0, 0.0];
    assert!(!bad_offset.valid());
    bad_offset.offset = [0.0, f32::NAN, 0.0];
    assert!(!bad_offset.valid());
    let mut bad_force = force_element(sphere(1.0), [10_000.1, 0.0, 0.0]);
    assert!(!bad_force.valid());
    bad_force.force = [0.0, f32::INFINITY, 0.0];
    assert!(!bad_force.valid());
    bad_force.force = [0.0, 0.0, f32::NAN];
    assert!(!bad_force.valid());
}

#[test]
fn external_forces_module_serde_defaults_validation_and_build_rejection() {
    let default: ParticleModule3D = serde_json::from_str(r#"{"type":"external_forces"}"#).unwrap();
    assert_eq!(default, force_module(1.0));
    assert!(default.valid());
    assert_eq!(
        serde_json::to_value(&default).unwrap()["type"],
        "external_forces"
    );

    let configured: ParticleModule3D =
        serde_json::from_str(r#"{"type":"external_forces","multiplier":2.5}"#).unwrap();
    assert_eq!(configured, force_module(2.5));
    assert!(configured.valid());
    assert!(
        serde_json::from_str::<ParticleModule3D>(r#"{"type":"external_forces","bogus":1}"#)
            .is_err()
    );

    for multiplier in [0.0, 1.0, 100.0] {
        assert!(force_module(multiplier).valid(), "{multiplier}");
    }
    for multiplier in [-0.01, 100.01, f32::NAN, f32::INFINITY] {
        assert!(!force_module(multiplier).valid(), "{multiplier}");
    }
    let out_of_range: ParticleModule3D =
        serde_json::from_str(r#"{"type":"external_forces","multiplier":101.0}"#).unwrap();
    assert!(!out_of_range.valid());

    let mut emitter = module_emitter(0.0, vec![force_module(101.0)]);
    assert!(!emitter.valid());
    let (scene, _) = scene_with_emitter(emitter.clone());
    let error = ParticleSystem::build(&scene, 4).unwrap_err();
    assert!(error.to_string().contains("particle-emitter"));
    emitter = module_emitter(0.0, vec![force_module(100.0)]);
    assert!(emitter.valid());

    // A malformed volume descriptor is rejected before any particle system is
    // built (the same metadata check `validate_particle_external_forces` runs).
    let (mut scene, _) = scene_with_emitter(module_emitter(0.0, vec![force_module(1.0)]));
    let mut invalid = force_element(sphere(1.0), [0.0; 3]);
    invalid.force = [20_000.0, 0.0, 0.0];
    add_force_node(&mut scene, [0.0; 3], invalid);
    let error = validate_particle_external_forces(&scene).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("game.particle-external-force.v1")
    );
    let error = ParticleSystem::build(&scene, 4).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("game.particle-external-force.v1")
    );

    // An invalid descriptor on an inactive node is still a metadata error.
    let (mut scene, _) = scene_with_emitter(module_emitter(0.0, vec![force_module(1.0)]));
    let mut invalid = force_element(sphere(1.0), [0.0; 3]);
    invalid.offset = [2_000.0, 0.0, 0.0];
    let node = add_force_node(&mut scene, [0.0; 3], invalid);
    scene.set_active(node, false).unwrap();
    assert!(validate_particle_external_forces(&scene).is_err());
}

#[test]
fn external_forces_shapes_and_inside_outside_boundary_semantics() {
    // Sphere: strictly inside gets the force; boundary and outside do not.
    let inside = step_against_volume_at(
        [0.0; 3],
        1.0,
        [0.0; 3],
        force_element(sphere(1.0), [4.0, 0.0, 0.0]),
        0.5,
    );
    assert_vec(inside.velocity, [2.0, 0.0, 0.0], "sphere inside");
    let outside = step_against_volume_at(
        [2.0, 0.0, 0.0],
        1.0,
        [0.0; 3],
        force_element(sphere(1.0), [4.0, 0.0, 0.0]),
        0.5,
    );
    assert_vec(outside.velocity, [0.0; 3], "sphere outside");
    let boundary = step_against_volume_at(
        [1.0, 0.0, 0.0],
        1.0,
        [0.0; 3],
        force_element(sphere(1.0), [4.0, 0.0, 0.0]),
        0.5,
    );
    assert_vec(boundary.velocity, [0.0; 3], "sphere boundary");

    // Box / cylinder / torus share the same strict containment table.
    let cases = [
        (
            ParticleFieldShape3D::Box {
                half_extents: [1.0, 2.0, 3.0],
            },
            [0.5, 1.5, 2.9],
            [0.0, 2.1, 0.0],
            [1.0, 0.0, 0.0],
        ),
        (
            ParticleFieldShape3D::Cylinder {
                radius: 2.0,
                half_height: 1.0,
            },
            [1.9, 0.9, 0.0],
            [2.1, 0.0, 0.0],
            [2.0, 0.0, 0.0],
        ),
        (
            ParticleFieldShape3D::Torus {
                major_radius: 2.0,
                minor_radius: 0.5,
            },
            [2.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            [2.5, 0.0, 0.0],
        ),
    ];
    for (shape, inside_at, outside_at, boundary_at) in cases {
        let element = force_element(shape, [1.0, 2.0, 3.0]);
        let inside = step_against_volume_at(inside_at, 1.0, [0.0; 3], element.clone(), 0.25);
        assert_vec(inside.velocity, [0.25, 0.5, 0.75], "shape inside");
        for (label, at) in [("outside", outside_at), ("boundary", boundary_at)] {
            let outside = step_against_volume_at(at, 1.0, [0.0; 3], element.clone(), 0.25);
            assert_vec(outside.velocity, [0.0; 3], &format!("{shape:?} {label}"));
        }
    }
}

#[test]
fn external_forces_translation_offset_and_ignored_rotation_scale() {
    let mut element = force_element(sphere(1.0), [0.0, 3.0, 0.0]);
    element.offset = [0.0, 1.0, 0.0];
    let offset_inside = step_against_volume_at(
        [10.0, 1.0, 0.0],
        1.0,
        [10.0, 0.0, 0.0],
        element.clone(),
        0.5,
    );
    assert_vec(offset_inside.velocity, [0.0, 1.5, 0.0], "node + offset");
    let offset_outside =
        step_against_volume_at([10.0, 0.0, 0.0], 1.0, [10.0, 0.0, 0.0], element, 0.5);
    assert_vec(
        offset_outside.velocity,
        [0.0; 3],
        "offset puts particle on boundary",
    );

    // Rotation and scale are ignored: the box stays world-aligned with its
    // authored half extents. A 90-degree Z rotation would otherwise map the
    // point [0, 1, 0] inside the 5-unit Y extent; a 0.01 scale would shrink it.
    let rotated_scaled = Transform {
        translation: Vec3::ZERO,
        rotation: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        scale: Vec3::splat(0.01),
    };
    let long_box = force_element(
        ParticleFieldShape3D::Box {
            half_extents: [5.0, 0.2, 0.2],
        },
        [0.0, 4.0, 0.0],
    );
    let would_be_inside_if_rotated =
        step_against_volume([0.0, 1.0, 0.0], 1.0, rotated_scaled, long_box.clone(), 0.5);
    assert_vec(
        would_be_inside_if_rotated.velocity,
        [0.0; 3],
        "rotation ignored",
    );
    let inside_authored_box =
        step_against_volume([4.0, 0.0, 0.0], 1.0, rotated_scaled, long_box, 0.5);
    assert_vec(
        inside_authored_box.velocity,
        [0.0, 2.0, 0.0],
        "scale ignored",
    );
}

#[test]
fn external_forces_sum_overlapping_volumes_and_scale_with_multiplier() {
    let (mut scene, _, mut system) =
        module_scene_with_nodes([0.0; 3], module_emitter(0.0, vec![force_module(2.0)]), 16);
    add_force_node(
        &mut scene,
        [0.0; 3],
        force_element(sphere(2.0), [1.0, 0.0, 0.0]),
    );
    add_force_node(
        &mut scene,
        [0.5, 0.0, 0.0],
        force_element(sphere(2.0), [0.0, 2.0, 0.0]),
    );
    add_force_node(
        &mut scene,
        [0.5, 0.0, 0.0],
        force_element(sphere(2.0), [0.0, 0.0, -4.0]),
    );
    // Far-away volume is not inside the particle and does not contribute.
    add_force_node(
        &mut scene,
        [10.0, 0.0, 0.0],
        force_element(sphere(1.0), [100.0, 0.0, 0.0]),
    );
    system.step(&scene, 0.25).unwrap();
    let particle = system.particles()[0];
    assert_vec(
        particle.velocity,
        [0.5, 1.0, -2.0],
        "overlap sum * multiplier * dt",
    );
    assert_vec(
        particle.position,
        [0.125, 0.25, -0.5],
        "integrated position",
    );

    // multiplier 0 removes the whole contribution even inside the volumes.
    let (mut scene, _, mut system) =
        module_scene_with_nodes([0.0; 3], module_emitter(0.0, vec![force_module(0.0)]), 16);
    add_force_node(
        &mut scene,
        [0.0; 3],
        force_element(sphere(2.0), [4.0, 0.0, 0.0]),
    );
    system.step(&scene, 0.25).unwrap();
    assert_vec(system.particles()[0].velocity, [0.0; 3], "zero multiplier");

    // Several ExternalForces modules on one emitter each add the summed force
    // in authored order: 4*1*0.5 + 4*0.5*0.5 = 3.
    let (mut scene, _, mut system) = module_scene_with_nodes(
        [0.0; 3],
        module_emitter(0.0, vec![force_module(1.0), force_module(0.5)]),
        16,
    );
    add_force_node(
        &mut scene,
        [0.0; 3],
        force_element(sphere(2.0), [4.0, 0.0, 0.0]),
    );
    system.step(&scene, 0.5).unwrap();
    assert_vec(
        system.particles()[0].velocity,
        [3.0, 0.0, 0.0],
        "two modules",
    );
}

#[test]
fn external_forces_are_applied_before_the_limit_velocity_stage() {
    let modules = vec![
        force_module(1.0),
        ParticleModule3D::LimitVelocityOverLifetime {
            limit: 2.0,
            dampen: 1.0,
            drag: 0.0,
        },
    ];
    let (mut scene, _, mut system) = module_scene([0.0; 3], module_emitter(0.0, modules));
    add_force_node(
        &mut scene,
        [0.0; 3],
        force_element(sphere(2.0), [10.0, 0.0, 0.0]),
    );
    system.step(&scene, 1.0).unwrap();
    let particle = system.particles()[0];
    // The volume adds 10 to velocity before the cap clamps it to 2.
    assert_vec(
        particle.velocity,
        [2.0, 0.0, 0.0],
        "limit sees external force",
    );
    assert_vec(
        particle.position,
        [2.0, 0.0, 0.0],
        "limited velocity integrates",
    );

    // Without the limit module the same force is fully visible.
    let (mut scene, _, mut system) =
        module_scene([0.0; 3], module_emitter(0.0, vec![force_module(1.0)]));
    add_force_node(
        &mut scene,
        [0.0; 3],
        force_element(sphere(2.0), [10.0, 0.0, 0.0]),
    );
    system.step(&scene, 1.0).unwrap();
    assert_vec(
        system.particles()[0].velocity,
        [10.0, 0.0, 0.0],
        "unlimited",
    );
}

#[test]
fn external_forces_sum_in_deterministic_scene_slot_order() {
    // Floating-point addition is not associative: (10000 + -10000) + 0.0001 is
    // 0.0001, while (0.0001 + -10000) + 10000 rounds to 0. The scene sums in
    // NodeId / slot order, so inserting the volumes in a different order changes
    // the low bits exactly as documented.
    let build = |forces: [[f32; 3]; 3]| -> f32 {
        let (mut scene, _, mut system) =
            module_scene_with_nodes([0.0; 3], module_emitter(0.0, vec![force_module(1.0)]), 16);
        for force in forces {
            add_force_node(&mut scene, [0.0; 3], force_element(sphere(10.0), force));
        }
        system.step(&scene, 1.0).unwrap();
        system.particles()[0].velocity[0]
    };
    let first = build([
        [10_000.0, 0.0, 0.0],
        [-10_000.0, 0.0, 0.0],
        [0.0001, 0.0, 0.0],
    ]);
    let repeated = build([
        [10_000.0, 0.0, 0.0],
        [-10_000.0, 0.0, 0.0],
        [0.0001, 0.0, 0.0],
    ]);
    let reversed = build([
        [0.0001, 0.0, 0.0],
        [-10_000.0, 0.0, 0.0],
        [10_000.0, 0.0, 0.0],
    ]);
    assert_eq!(first, (10_000.0_f32 + -10_000.0_f32) + 0.0001_f32);
    assert_eq!(first, 0.0001_f32);
    assert_eq!(first, repeated, "same slot order is bit-deterministic");
    assert_eq!(reversed, (0.0001_f32 + -10_000.0_f32) + 10_000.0_f32);
    assert_eq!(reversed, 0.0);
    assert_ne!(first, reversed, "slot order is part of the contract");
}

#[test]
fn external_forces_ignore_disabled_and_inactive_volumes() {
    let (mut scene, _, mut system) =
        module_scene_with_nodes([0.0; 3], module_emitter(0.0, vec![force_module(1.0)]), 16);
    let mut disabled = force_element(sphere(100.0), [100.0, 0.0, 0.0]);
    disabled.enabled = false;
    add_force_node(&mut scene, [0.0; 3], disabled);
    let inactive = add_force_node(
        &mut scene,
        [0.0; 3],
        force_element(sphere(100.0), [100.0, 0.0, 0.0]),
    );
    scene.set_active(inactive, false).unwrap();
    system.step(&scene, 0.25).unwrap();
    assert_vec(
        system.particles()[0].velocity,
        [0.0; 3],
        "disabled/inactive",
    );

    // Re-enabling the node makes its volume live on the next step (no sync).
    scene.set_active(inactive, true).unwrap();
    system.step(&scene, 0.25).unwrap();
    assert_vec(
        system.particles()[0].velocity,
        [25.0, 0.0, 0.0],
        "node active again",
    );

    // Flipping `enabled` on the component is also live.
    let disabled_node = scene
        .active_components::<ParticleExternalForceElement>()
        .find(|(_, element)| !element.enabled)
        .map(|(node, _)| node)
        .unwrap();
    scene
        .component_mut::<ParticleExternalForceElement>(disabled_node)
        .unwrap()
        .unwrap()
        .enabled = true;
    system.step(&scene, 0.25).unwrap();
    assert_vec(
        system.particles()[0].velocity,
        [75.0, 0.0, 0.0],
        "enabled flip",
    );
}

#[test]
fn external_forces_are_skipped_without_the_module_and_leave_legacy_particles_identical() {
    let mut emitter = module_emitter(0.0, Vec::new());
    emitter.rate = 25.0;
    emitter.lifetime = 2.0;
    emitter.speed = 2.0;
    emitter.spread = 0.5;
    emitter.gravity = -1.0;
    emitter.color_end = Some([0.2, 0.4, 0.6, 0.8]);
    emitter.size_end = Some(0.5);
    emitter.color_jitter = 0.4;
    emitter.size_jitter = 0.4;
    emitter.rotation_min = -0.5;
    emitter.rotation_max = 0.5;
    emitter.angular_velocity_min = -1.0;
    emitter.angular_velocity_max = 1.0;
    emitter.shape = ParticleShape3D::Sphere { radius: 0.25 };
    emitter.direction = Some([1.0, 0.5, 0.0]);
    emitter.cone_angle = Some(30.0);
    emitter.initial_burst = 5;

    let build = |modules: Vec<ParticleModule3D>| {
        let mut scene = SceneGraph::new(4);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut configured = emitter.clone();
        configured.modules = modules;
        scene.insert_component(owner, configured).unwrap();
        let system = ParticleSystem::build(&scene, 64).unwrap();
        (scene, owner, system)
    };

    for modules in [
        Vec::new(),
        vec![ParticleModule3D::ForceOverLifetime {
            force: [0.0, 1.0, 0.0],
            randomized: true,
            space: ParticleModuleSpace3D::World,
        }],
    ] {
        let (baseline_scene, baseline_owner, mut baseline) = build(modules.clone());
        let (mut forced_scene, forced_owner, mut forced) = build(modules);
        add_force_node(
            &mut forced_scene,
            [0.0; 3],
            force_element(sphere(50.0), [500.0, 500.0, 500.0]),
        );
        for _ in 0..20 {
            baseline.step(&baseline_scene, 0.05).unwrap();
            forced.step(&forced_scene, 0.05).unwrap();
            assert_eq!(baseline.particles(), forced.particles());
        }
        assert!(!baseline.is_empty());
        assert_eq!(
            baseline.burst(&baseline_scene, baseline_owner, 3).unwrap(),
            3
        );
        assert_eq!(forced.burst(&forced_scene, forced_owner, 3).unwrap(), 3);
        assert_eq!(baseline.particles(), forced.particles());
    }
}

#[test]
fn external_forces_budget_counts_only_enabled_active_volumes() {
    assert_eq!(MAX_EXTERNAL_FORCE_VOLUMES, 32);

    let build_with = |enabled: usize, disabled: usize, inactive: usize| {
        let mut scene = SceneGraph::new(2 + enabled + disabled + inactive);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, module_emitter(0.0, vec![force_module(1.0)]))
            .unwrap();
        for index in 0..enabled {
            let at = [index as f32, 0.0, 0.0];
            add_force_node(&mut scene, at, force_element(sphere(1.0), [1.0, 0.0, 0.0]));
        }
        for index in 0..disabled {
            let mut element = force_element(sphere(1.0), [1.0, 0.0, 0.0]);
            element.enabled = false;
            add_force_node(&mut scene, [index as f32, 20.0, 0.0], element);
        }
        for index in 0..inactive {
            let node = add_force_node(
                &mut scene,
                [index as f32, 40.0, 0.0],
                force_element(sphere(1.0), [1.0, 0.0, 0.0]),
            );
            scene.set_active(node, false).unwrap();
        }
        scene
    };

    // 32 enabled active volumes are accepted; disabled and inactive volumes do
    // not count toward the budget and are skipped by sampling.
    let scene = build_with(MAX_EXTERNAL_FORCE_VOLUMES, 5, 5);
    assert!(validate_particle_external_forces(&scene).is_ok());
    let mut system = ParticleSystem::build(&scene, 4).unwrap();
    system.step(&scene, 0.25).unwrap();
    // The particle starts at the origin, the centre of volume 0 only.
    assert_vec(
        system.particles()[0].velocity,
        [0.25, 0.0, 0.0],
        "32 volumes sampled",
    );

    // One more enabled active volume exceeds the bounded budget.
    let over = build_with(MAX_EXTERNAL_FORCE_VOLUMES + 1, 0, 0);
    let error = validate_particle_external_forces(&over).unwrap_err();
    assert!(error.to_string().contains("capacity"));
    let error = ParticleSystem::build(&over, 4).unwrap_err();
    assert!(error.to_string().contains("capacity"));

    // Adding the 33rd volume after build is rejected by both step and sync.
    let mut scene = build_with(MAX_EXTERNAL_FORCE_VOLUMES, 0, 0);
    let mut system = ParticleSystem::build(&scene, 4).unwrap();
    add_force_node(
        &mut scene,
        [100.0, 0.0, 0.0],
        force_element(sphere(1.0), [1.0, 0.0, 0.0]),
    );
    let error = system.step(&scene, 0.25).unwrap_err();
    assert!(error.to_string().contains("capacity"));
    let error = system.sync(&scene).unwrap_err();
    assert!(error.to_string().contains("capacity"));

    // A 33rd volume on an inactive node or with `enabled=false` is ignored.
    let mut scene = build_with(MAX_EXTERNAL_FORCE_VOLUMES, 0, 0);
    let node = add_force_node(
        &mut scene,
        [100.0, 0.0, 0.0],
        force_element(sphere(1.0), [1.0, 0.0, 0.0]),
    );
    scene.set_active(node, false).unwrap();
    assert!(validate_particle_external_forces(&scene).is_ok());
    let mut system = ParticleSystem::build(&scene, 4).unwrap();
    system.step(&scene, 0.25).unwrap();

    // An invalid descriptor hidden on a disabled volume is still rejected by
    // metadata validation and build.
    let mut scene = build_with(0, 0, 0);
    let mut invalid = force_element(sphere(1.0), [0.0; 3]);
    invalid.force = [20_000.0, 0.0, 0.0];
    invalid.enabled = false;
    add_force_node(&mut scene, [0.0; 3], invalid);
    assert!(validate_particle_external_forces(&scene).is_err());
    assert!(ParticleSystem::build(&scene, 4).is_err());
}

#[test]
fn external_forces_are_sampled_live_from_the_scene_and_only_when_the_module_is_present() {
    let (mut scene, _owner, mut system) =
        module_scene([0.0; 3], module_emitter(0.0, vec![force_module(1.0)]));
    // Adding a volume after build takes effect on the next step without sync.
    let volume = add_force_node(
        &mut scene,
        [0.0; 3],
        force_element(sphere(10.0), [2.0, 0.0, 0.0]),
    );
    system.step(&scene, 0.25).unwrap();
    assert_vec(system.particles()[0].velocity, [0.5, 0.0, 0.0], "live add");

    // Mutating the force and the node translation is live too.
    scene
        .component_mut::<ParticleExternalForceElement>(volume)
        .unwrap()
        .unwrap()
        .force = [0.0, 4.0, 0.0];
    let mut transform = scene.local(volume).unwrap();
    transform.translation = Vec3::new(100.0, 0.0, 0.0);
    scene.set_local(volume, transform).unwrap();
    system.step(&scene, 0.25).unwrap();
    assert_vec(
        system.particles()[0].velocity,
        [0.5, 0.0, 0.0],
        "moved outside",
    );
    transform.translation = Vec3::ZERO;
    scene.set_local(volume, transform).unwrap();
    system.step(&scene, 0.25).unwrap();
    assert_vec(
        system.particles()[0].velocity,
        [0.5, 1.0, 0.0],
        "moved back inside",
    );

    // With no module, the scene is not sampled: even an invalid volume added
    // after build does not fail `step`.
    let (mut scene, owner, mut system) = module_scene([0.0; 3], module_emitter(0.0, Vec::new()));
    let mut invalid = force_element(sphere(1.0), [0.0; 3]);
    invalid.force = [20_000.0, 0.0, 0.0];
    add_force_node(&mut scene, [0.0; 3], invalid);
    system.step(&scene, 0.25).unwrap();
    assert!(
        system.sync(&scene).is_err(),
        "sync validates metadata regardless"
    );
    // Adding the module makes the next step sample and reject the descriptor.
    system
        .set_emitter(owner, module_emitter(0.0, vec![force_module(1.0)]))
        .unwrap();
    let error = system.step(&scene, 0.25).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("game.particle-external-force.v1")
    );
}

#[test]
fn external_forces_run_during_prewarm_with_a_scene_and_are_skipped_by_clear_reprewarm() {
    let mut emitter = module_emitter(0.0, vec![force_module(1.0)]);
    emitter.rate = 4.0;
    emitter.lifetime = 4.0;
    emitter.duration = 1.0;
    emitter.prewarm = true;
    emitter.initial_burst = 0;

    let build = |prewarm: bool| {
        let mut scene = SceneGraph::new(3);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut configured = emitter.clone();
        configured.prewarm = prewarm;
        scene.insert_component(owner, configured).unwrap();
        add_force_node(
            &mut scene,
            [0.0; 3],
            force_element(sphere(50.0), [0.0, 8.0, 0.0]),
        );
        let system = ParticleSystem::build(&scene, 64).unwrap();
        (scene, system)
    };

    let (prewarm_scene, mut prewarmed) = build(true);
    let (manual_scene, mut manual) = build(false);
    for _ in 0..64 {
        manual.step(&manual_scene, 1.0 / 64.0).unwrap();
    }
    assert!(!prewarmed.is_empty());
    assert_eq!(prewarmed.len(), manual.len());
    assert_eq!(prewarmed.particles(), manual.particles());
    assert!(
        prewarmed
            .particles()
            .iter()
            .all(|particle| particle.velocity[1] > 0.0),
        "prewarm sampled the force volume in every substep"
    );

    // The scene-less `clear()` re-prewarm cannot sample volumes; it still runs
    // the normal prewarm pass with zero external force (like WorldCollision).
    prewarmed.clear();
    assert!(!prewarmed.is_empty());
    assert!(
        prewarmed
            .particles()
            .iter()
            .all(|particle| particle.velocity == [0.0; 3]),
        "scene-less clear() re-prewarm skips external forces"
    );
    // The next normal step sees the scene again.
    prewarmed.step(&prewarm_scene, 1.0 / 64.0).unwrap();
    assert!(
        prewarmed
            .particles()
            .iter()
            .all(|particle| particle.velocity[1] > 0.0)
    );
}
