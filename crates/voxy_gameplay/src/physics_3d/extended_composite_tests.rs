//! Scene-level tests for composite parts with capsule geometry and per-part
//! local rotations: schema/serde defaults, oriented composite physics, static
//! parts, mesh/joint integration, queries, checkpoint v10 and editor authoring.
use super::*;
use crate::joints::{PhysicsJoint, PhysicsJointKind};
use physics::oriented_3d::quat_angle_between;
use physics::oriented_composite_3d::CompositeWorldShape;
use voxy_scene::ObjectId;

fn static_box_at(
    scene: &mut SceneGraph,
    center: [f32; 3],
    size: [f32; 3],
    rotation: Quat,
) -> NodeId {
    let mut local = body_transform_3d(center);
    local.rotation = rotation;
    let owner = scene.spawn(None, local).unwrap();
    scene
        .insert_component(
            owner,
            StaticBody3D {
                size,
                restitution: 0.0,
                friction: 0.8,
            },
        )
        .unwrap();
    owner
}

fn plain_target(scene: &mut SceneGraph, center: [f32; 3], rotation: Quat) -> NodeId {
    let mut local = body_transform_3d(center);
    local.rotation = rotation;
    scene.spawn(None, local).unwrap()
}

fn box_part(center: [f32; 3], size: [f32; 3], rotation: Quat) -> CompositePart3D {
    CompositePart3D {
        center,
        size,
        local_rotation: rotation.to_array(),
        ..Default::default()
    }
}

fn capsule_part(
    center: [f32; 3],
    radius: f32,
    half_height: f32,
    rotation: Quat,
) -> CompositePart3D {
    CompositePart3D {
        center,
        shape: CompositePartShape3D::Capsule,
        radius,
        half_height,
        local_rotation: rotation.to_array(),
        ..Default::default()
    }
}

fn composite_at(
    scene: &mut SceneGraph,
    center: [f32; 3],
    rotation: Quat,
    mass: f32,
    parts: Vec<CompositePart3D>,
) -> NodeId {
    let mut local = body_transform_3d(center);
    local.rotation = rotation;
    let owner = scene.spawn(None, local).unwrap();
    scene
        .insert_component(
            owner,
            crate::RigidComposite3D {
                parts,
                mass,
                restitution: 0.0,
                friction: 0.7,
            },
        )
        .unwrap();
    owner
}

fn static_composite_at(
    scene: &mut SceneGraph,
    center: [f32; 3],
    rotation: Quat,
    parts: Vec<CompositePart3D>,
) -> NodeId {
    let mut local = body_transform_3d(center);
    local.rotation = rotation;
    let owner = scene.spawn(None, local).unwrap();
    scene
        .insert_component(owner, crate::CompositeCollider3D { parts })
        .unwrap();
    owner
}

fn checkpoint_version<T: serde::Serialize>(value: &T) -> u64 {
    serde_json::to_value(value)
        .unwrap()
        .get("version")
        .and_then(serde_json::Value::as_u64)
        .expect("version field")
}

fn wire_record_mut<'a>(
    wire: &'a mut serde_json::Value,
    family: &str,
    owner: &str,
) -> &'a mut serde_json::Value {
    wire[family]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|record| record["owner"] == owner)
        .unwrap_or_else(|| panic!("missing {family} record for {owner}"))
}

fn world_part_bounds(physics: &Scene3dPhysics, owner: NodeId) -> Vec<([f64; 3], [f64; 3])> {
    let group = physics
        .groups
        .iter()
        .find(|group| group.owner == owner)
        .expect("composite group");
    group
        .extended_world_parts()
        .iter()
        .map(|part| {
            let aabb = part.aabb();
            (
                std::array::from_fn(|axis| aabb.center[axis] - aabb.half_extents[axis]),
                std::array::from_fn(|axis| aabb.center[axis] + aabb.half_extents[axis]),
            )
        })
        .collect()
}

fn flat_mesh(scene: &mut SceneGraph, center: [f32; 3], rotation: Quat, half: f32) -> NodeId {
    let mut local = body_transform_3d(center);
    local.rotation = rotation;
    let owner = scene.spawn(None, local).unwrap();
    scene
        .insert_component(
            owner,
            crate::TriangleMesh3D {
                triangles: vec![
                    [[-half, 0.0, -half], [half, 0.0, -half], [half, 0.0, half]],
                    [[-half, 0.0, -half], [half, 0.0, half], [-half, 0.0, half]],
                ],
            },
        )
        .unwrap();
    owner
}

fn spring(
    target: ObjectId,
    target_anchor: [f32; 3],
    local_anchor: [f32; 3],
    rest: f32,
) -> PhysicsJoint {
    PhysicsJoint {
        target,
        target_anchor,
        local_anchor,
        kind: PhysicsJointKind::DistanceSpring {
            rest_length: rest,
            stiffness: 40.0,
            damping: 4.0,
        },
    }
}

fn weld(
    target: ObjectId,
    target_anchor: [f32; 3],
    local_anchor: [f32; 3],
    relative_rotation: Quat,
) -> PhysicsJoint {
    PhysicsJoint {
        target,
        target_anchor,
        local_anchor,
        kind: PhysicsJointKind::Fixed {
            relative_rotation: relative_rotation.to_array(),
        },
    }
}

fn anchor_world(center: [f64; 3], orientation: [f64; 4], local: [f64; 3]) -> [f64; 3] {
    let rotated = physics::oriented_3d::quat_rotate(orientation, local);
    std::array::from_fn(|axis| center[axis] + rotated[axis])
}

fn assert_vec_close(actual: [f64; 3], expected: [f64; 3], tolerance: f64, what: &str) {
    for axis in 0..3 {
        assert!(
            (actual[axis] - expected[axis]).abs() <= tolerance,
            "{what}[{axis}]: actual={actual:?} expected={expected:?}"
        );
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn extended_composite_capsule_and_rotated_box_rests_on_floor_and_queries()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = SceneGraph::new(4);
    let _floor = static_box_at(
        &mut scene,
        [0.0, -0.5, 0.0],
        [30.0, 1.0, 30.0],
        Quat::IDENTITY,
    );
    let owner = composite_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        Quat::IDENTITY,
        2.0,
        vec![
            box_part(
                [-0.6, 0.0, 0.0],
                [0.8, 1.2, 0.8],
                Quat::from_rotation_z(0.4),
            ),
            capsule_part([0.6, 0.2, 0.0], 0.3, 0.6, Quat::from_rotation_z(0.3)),
        ],
    );
    let mut physics = Scene3dPhysics::build(&scene, 8)?;
    assert!(physics.oriented_capable);
    assert!(physics.use_oriented_step());
    assert!(physics.composite_parts_extended);
    assert_eq!(physics.composite_state(owner).unwrap().0, [0.0, 2.0, 0.0]);
    let group = &physics.groups[0];
    assert!(group.is_extended());
    assert!(group.body_indices.is_empty());
    // Per-part local rotation contributes to the centre of mass and inertia:
    // equal part masses with offsets [-0.6, 0, 0] and [0.6, 0.2, 0] give
    // COM [0, 0.1, 0]; inertia is finite and includes the rotated capsule.
    let body = group.oriented_body(&physics.bodies)?;
    let com = body.center_of_mass_local();
    assert!(
        (com[0]).abs() < 1e-6 && (com[1] - 0.1).abs() < 1e-6 && com[2].abs() < 1e-6,
        "COM should be [0, 0.1, 0], got {com:?}"
    );
    assert!(
        body.inertia_local()
            .iter()
            .flatten()
            .all(|value| value.is_finite())
    );
    assert!(
        body.inverse_inertia_local()
            .iter()
            .flatten()
            .all(|value| value.is_finite())
    );
    // Off-centre impulse produces angular motion about the COM.
    assert!(physics.apply_impulse_at_point(owner, [0.0, 0.0, 2.0], [0.6, 0.2, 0.4])?);
    let (omega, _) = physics.angular_state(owner).unwrap();
    assert!(
        omega.iter().any(|value| value.abs() > 1e-6),
        "off-centre impulse must spin: {omega:?}"
    );
    // Restore the rest pose for the gravity settle.
    assert!(physics.set_angular_velocity(owner, [0.0; 3])?);
    assert!(physics.set_linear_velocity(owner, [0.0; 3])?);
    assert!(physics.set_translation(owner, [0.0, 2.0, 0.0])?);
    // Query the parts directly: a capsule part hit and rotated box hit both
    // report the composite owner under the Body target.
    let preview = world_part_bounds(&physics, owner);
    assert_eq!(preview.len(), 2);
    let (capsule_center, capsule_radius) = {
        let body = physics.groups[0].oriented_body(&physics.bodies)?;
        match body.world_parts()[1] {
            CompositeWorldShape::Capsule(capsule) => (capsule.center, capsule.radius),
            other => panic!("expected capsule part, got {other:?}"),
        }
    };
    let hits = physics.overlap_sphere(capsule_center, capsule_radius * 0.8, 8)?;
    let capsule_hit = hits
        .iter()
        .find(|hit| hit.owner == Some(owner))
        .ok_or("overlap should hit the capsule part")?;
    assert_eq!(capsule_hit.target, crate::RaycastTarget::Body(owner));
    let ray = physics.raycast(
        [
            capsule_center[0],
            capsule_center[1] + 2.0,
            capsule_center[2],
        ],
        [0.0, -1.0, 0.0],
        10.0,
    )?;
    let ray = ray.ok_or("ray should hit the capsule part")?;
    assert_eq!(ray.target, crate::RaycastTarget::Body(owner));
    assert_eq!(ray.owner, Some(owner));
    // The ray is vertical through the capsule centre; with the tilted capsule
    // axis the top hit lies between the centre+radius and centre+half_segment+
    // radius bounds (the sphere cap around the upper endpoint is hit first).
    assert!(
        ray.point[1] > capsule_center[1] + capsule_radius
            && ray.point[1] < capsule_center[1] + 0.6 + capsule_radius + 0.06,
        "ray should hit the capsule cap above its centre: {:?}",
        ray.point
    );
    // Settle on the floor: both parts rest without sinking, root stays above
    // the floor, and the assembly is finite/valid.
    for _ in 0..240 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    }
    physics.validate_scene_positions(&scene)?;
    let (root, _, _) = physics.composite_state(owner).unwrap();
    assert!(
        root[1] > 0.3 && root[1] < 1.2,
        "extended composite root after settle: {root:?}"
    );
    let bounds = world_part_bounds(&physics, owner);
    let lowest = bounds
        .iter()
        .map(|(min, _)| min[1])
        .fold(f64::INFINITY, f64::min);
    assert!(
        lowest > -0.12 && lowest < 0.3,
        "extended composite parts should rest on the floor: {bounds:?}"
    );
    let wire = serde_json::to_value(
        physics.checkpoint(|node| (node == owner).then(|| ObjectId("bar".into())))?,
    )?;
    assert_eq!(wire["version"], 10);
    let mut probe = wire.clone();
    let record = wire_record_mut(&mut probe, "bodies", "bar");
    assert_eq!(record["parts"].as_array().unwrap().len(), 2);
    for part in record["parts"].as_array().unwrap() {
        assert!(part.get("orientation").is_some());
        assert!(part.get("angular_velocity").is_some());
    }
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn extended_composite_checkpoint_v10_roundtrip_tamper_and_layout_gates()
-> Result<(), Box<dyn std::error::Error>> {
    let make_scene = || -> Result<(SceneGraph, NodeId, NodeId, NodeId, NodeId, NodeId), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(9);
        let _floor = static_box_at(&mut scene, [0.0, -0.5, 0.0], [40.0, 1.0, 40.0], Quat::IDENTITY);
        let bar = composite_at(
            &mut scene,
            [0.0, 2.0, 0.0],
            Quat::from_rotation_z(0.15),
            2.0,
            vec![
                box_part(
                    [-0.5, 0.0, 0.0],
                    [0.9, 1.1, 0.9],
                    Quat::from_rotation_z(0.35),
                ),
                capsule_part([0.5, 0.15, 0.0], 0.28, 0.55, Quat::from_rotation_x(0.4)),
            ],
        );
        // A legacy identity box composite in the same scene: mixed group
        // layouts under one v10 checkpoint.
        let legacy = composite_at(
            &mut scene,
            [4.0, 0.6, 0.0],
            Quat::IDENTITY,
            2.0,
            vec![
                box_part([-0.5, 0.0, 0.0], [1.0; 3], Quat::IDENTITY),
                box_part([0.5, 0.0, 0.0], [1.0; 3], Quat::IDENTITY),
            ],
        );
        let crate_owner = {
            let mut local = body_transform_3d([7.0, 2.0, 0.0]);
            local.rotation = Quat::from_rotation_x(0.3);
            let owner = scene.spawn(None, local).unwrap();
            scene
                .insert_component(
                    owner,
                    RigidBody3D {
                        size: [1.0; 3],
                        mass: 1.0,
                        restitution: 0.0,
                        friction: 0.6,
                    },
                )
                .unwrap();
            owner
        };
        let ball = {
            let owner = scene.spawn(None, body_transform_3d([10.0, 2.0, 0.0])).unwrap();
            scene
                .insert_component(
                    owner,
                    RigidSphere3D {
                        radius: 0.4,
                        mass: 1.0,
                        restitution: 0.0,
                        friction: 0.6,
                    },
                )
                .unwrap();
            owner
        };
        // Extended static composite (capsule part): scene data, not a dynamic
        // record, but it still selects the v10 layout.
        let _wall = static_composite_at(
            &mut scene,
            [14.0, 1.0, 0.0],
            Quat::from_rotation_y(0.2),
            vec![
                capsule_part([0.0, 0.0, 0.0], 0.3, 0.6, Quat::from_rotation_z(0.5)),
                box_part([0.8, 0.0, 0.0], [0.6; 3], Quat::from_rotation_x(0.3)),
            ],
        );
        let target = plain_target(&mut scene, [30.0, 0.0, 0.0], Quat::IDENTITY);
        Ok((scene, bar, legacy, crate_owner, ball, target))
    };
    let (mut scene, bar, legacy, crate_owner, ball, _target) = make_scene()?;
    let identify = |node: NodeId| match node {
        n if n == bar => Some(ObjectId("bar".into())),
        n if n == legacy => Some(ObjectId("legacy".into())),
        n if n == crate_owner => Some(ObjectId("crate".into())),
        n if n == ball => Some(ObjectId("ball".into())),
        _ => None,
    };
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "bar" => Some(bar),
        "legacy" => Some(legacy),
        "crate" => Some(crate_owner),
        "ball" => Some(ball),
        _ => None,
    };
    let mut physics = Scene3dPhysics::build(&scene, 12)?;
    assert!(physics.composite_parts_extended);
    for _ in 0..120 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    }
    physics.validate_scene_positions(&scene)?;
    let saved = physics.checkpoint(identify)?;
    let wire = serde_json::to_value(&saved)?;
    assert_eq!(wire["version"], 10);
    let bodies = wire["bodies"].as_array().unwrap();
    let bar_record = bodies
        .iter()
        .find(|record| record["owner"] == "bar")
        .unwrap();
    assert_eq!(bar_record["parts"].as_array().unwrap().len(), 2);
    let legacy_record = bodies
        .iter()
        .find(|record| record["owner"] == "legacy")
        .unwrap();
    assert_eq!(legacy_record["parts"].as_array().unwrap().len(), 2);
    let roots = wire["composite_roots"].as_array().unwrap();
    assert_eq!(roots.len(), 2);
    assert!(roots.iter().any(|root| root["owner"] == "bar"));
    assert!(roots.iter().any(|root| root["owner"] == "legacy"));

    let mut restored = Scene3dPhysics::build(&scene, 12)?;
    restored.restore(&saved, resolve)?;
    assert!(restored.use_oriented_step());
    restored.validate_scene_positions(&scene)?;
    assert_eq!(restored.checkpoint(identify)?, saved);
    for _ in 0..30 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
        restored.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    }
    assert_eq!(
        physics.checkpoint(identify)?,
        restored.checkpoint(identify)?
    );
    let current = physics.checkpoint(identify)?;
    // Future version.
    let mut bad = wire.clone();
    bad["version"] = 11.into();
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
    let error = restored.restore(&parsed, resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("unsupported rigid body checkpoint version"),
        "v11 future: {error}"
    );
    // Historical layouts are rejected on a non-empty extended composite scene
    // even when the resolve mapping is stale (layout gate before owner
    // resolution).
    for version in [1u32, 5, 6, 7, 8, 9] {
        let mut bad = wire.clone();
        bad["version"] = version.into();
        let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
        let error = restored.restore(&parsed, |_| None).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("rigid body checkpoint layout mismatch"),
            "v{version} on extended scene: {error}"
        );
        assert_eq!(restored.checkpoint(identify).unwrap(), current);
    }
    // v10 on a scene without extended composite parts (identity box composites
    // only).
    let mut box_only = SceneGraph::new(3);
    let _floor = static_box_at(
        &mut box_only,
        [0.0, -0.5, 0.0],
        [20.0, 1.0, 20.0],
        Quat::IDENTITY,
    );
    let boxed = composite_at(
        &mut box_only,
        [0.0, 1.0, 0.0],
        Quat::IDENTITY,
        2.0,
        vec![
            box_part([-0.5, 0.0, 0.0], [1.0; 3], Quat::IDENTITY),
            box_part([0.5, 0.0, 0.0], [1.0; 3], Quat::IDENTITY),
        ],
    );
    let mut box_only_physics = Scene3dPhysics::build(&box_only, 6)?;
    assert!(!box_only_physics.composite_parts_extended);
    let box_only_resolve = |id: &ObjectId| (id.0 == "bar").then_some(boxed);
    let error = box_only_physics
        .restore(&saved, box_only_resolve)
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("rigid body checkpoint layout mismatch"),
        "v10 on box-only scene: {error}"
    );

    // Tampering: part centre, orientation, angular, velocity, mass/material,
    // missing part/root and non-finite values.
    let mut bad = wire.clone();
    wire_record_mut(&mut bad, "bodies", "bar")["parts"][0]["center"][0] =
        serde_json::json!(0.7_f64.to_bits());
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
    let error = restored.restore(&parsed, resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("saved body position differs from the composite root and part offsets"),
        "part centre tamper: {error}"
    );
    // Swap part orientations: both are valid unit quaternions but the frames
    // no longer agree with the composite root orientation and local rotations.
    let mut bad = wire.clone();
    let swapped = wire_record_mut(&mut bad, "bodies", "bar")["parts"][1]["orientation"].clone();
    wire_record_mut(&mut bad, "bodies", "bar")["parts"][0]["orientation"] = swapped;
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
    let error = restored.restore(&parsed, resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("inconsistent rigid compound angular state"),
        "part orientation tamper: {error}"
    );
    let mut bad = wire.clone();
    wire_record_mut(&mut bad, "bodies", "bar")["parts"][1]["angular_velocity"][0] =
        serde_json::json!(1.5_f64.to_bits());
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
    let error = restored.restore(&parsed, resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("inconsistent rigid compound angular state"),
        "part angular tamper: {error}"
    );
    let mut bad = wire.clone();
    wire_record_mut(&mut bad, "bodies", "bar")["parts"][1]["velocity"][0] =
        serde_json::json!(1.5_f64.to_bits());
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
    let error = restored.restore(&parsed, resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("inconsistent rigid compound state"),
        "part velocity tamper: {error}"
    );
    for key in ["mass", "friction", "restitution"] {
        let mut bad = wire.clone();
        let value = match key {
            "mass" => 9.0_f64.to_bits(),
            "friction" => 0.1_f64.to_bits(),
            _ => 0.5_f64.to_bits(),
        };
        wire_record_mut(&mut bad, "bodies", "bar")["parts"][1][key] = serde_json::json!(value);
        let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
        let error = restored.restore(&parsed, resolve).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("inconsistent rigid compound state"),
            "part {key} tamper: {error}"
        );
    }
    let mut bad = wire.clone();
    wire_record_mut(&mut bad, "bodies", "bar")["parts"]
        .as_array_mut()
        .unwrap()
        .pop();
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
    let error = restored.restore(&parsed, resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("rigid body checkpoint layout mismatch"),
        "missing part: {error}"
    );
    let mut bad = wire.clone();
    let part = &mut wire_record_mut(&mut bad, "bodies", "bar")["parts"][0];
    part.as_object_mut().unwrap().remove("orientation");
    part.as_object_mut().unwrap().remove("angular_velocity");
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
    let error = restored.restore(&parsed, resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("rigid body checkpoint layout mismatch"),
        "missing part angular: {error}"
    );
    let mut bad = wire.clone();
    wire_record_mut(&mut bad, "bodies", "bar")["parts"][0]["orientation"][0] =
        serde_json::json!(f64::NAN.to_bits());
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
    let error = restored.restore(&parsed, resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("invalid rigid body checkpoint state"),
        "non-finite part orientation: {error}"
    );
    let mut bad = wire.clone();
    bad["composite_roots"].as_array_mut().unwrap().clear();
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
    let error = restored.restore(&parsed, resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("rigid body checkpoint count mismatch"),
        "missing composite roots: {error}"
    );
    let mut bad = wire.clone();
    bad["composite_roots"][0]["root"][0] = serde_json::json!(7.0_f64.to_bits());
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
    let error = restored.restore(&parsed, resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("saved body position differs from the composite root and part offsets")
            || error.to_string().contains("root inconsistent with parts"),
        "root tamper: {error}"
    );
    assert!(
        restored.checkpoint(identify).unwrap() == current,
        "tamper attempts mutated state"
    );

    // Static-only extended scene: empty dynamic state stays v1 and restores;
    // v10 is rejected as a layout/count mismatch.
    let mut static_only = SceneGraph::new(3);
    let wall = static_composite_at(
        &mut static_only,
        [0.0, 1.0, 0.0],
        Quat::IDENTITY,
        vec![capsule_part([0.0, 0.0, 0.0], 0.3, 0.5, Quat::IDENTITY)],
    );
    let static_physics = Scene3dPhysics::build(&static_only, 4)?;
    assert!(static_physics.composite_parts_extended);
    assert!(static_physics.use_oriented_step());
    let empty_identify = |node: NodeId| (node == wall).then(|| ObjectId("wall".into()));
    let empty_saved = static_physics.checkpoint(empty_identify)?;
    assert_eq!(serde_json::to_value(&empty_saved)?["version"], 1);
    let mut static_restore = Scene3dPhysics::build(&static_only, 4)?;
    static_restore.restore(&empty_saved, |_| None)?;
    assert_eq!(static_restore.checkpoint(empty_identify)?, empty_saved);
    let error = static_restore.restore(&saved, resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("rigid body checkpoint count mismatch"),
        "v10 on static-only extended scene: {error}"
    );
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn extended_composite_mesh_static_parts_and_joints() -> Result<(), Box<dyn std::error::Error>> {
    let mut scene = SceneGraph::new(10);
    let _floor = flat_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 12.0);
    // Static extended composite: a horizontal capsule lying on the mesh floor
    // (axis along X) that a falling box can rest on.
    let pad = static_composite_at(
        &mut scene,
        [2.0, 0.25, 0.0],
        Quat::IDENTITY,
        vec![capsule_part(
            [0.0, 0.0, 0.0],
            0.25,
            0.8,
            Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        )],
    );
    // Second static extended composite: a rotated box pad plus a tilted capsule
    // part, used for queries against rotated local parts.
    let tilted_pad = static_composite_at(
        &mut scene,
        [10.5, 0.5, 0.0],
        Quat::IDENTITY,
        vec![
            box_part([0.0, 0.0, 0.0], [1.5, 0.8, 1.5], Quat::from_rotation_z(0.2)),
            capsule_part([1.2, 0.2, 0.0], 0.2, 0.4, Quat::from_rotation_x(0.5)),
        ],
    );
    // Spring-held extended composite resting on the mesh floor.
    let bar_anchor = plain_target(&mut scene, [-2.0, 3.4, 0.0], Quat::IDENTITY);
    let bar = composite_at(
        &mut scene,
        [-2.0, 1.2, 0.0],
        Quat::from_rotation_z(0.1),
        2.0,
        vec![
            box_part(
                [-0.5, 0.0, 0.0],
                [0.9, 0.9, 0.9],
                Quat::from_rotation_z(0.3),
            ),
            capsule_part([0.5, 0.1, 0.0], 0.28, 0.5, Quat::from_rotation_x(0.4)),
        ],
    );
    scene.insert_component(
        bar,
        spring(ObjectId("bar_anchor".into()), [0.0; 3], [0.0; 3], 2.0),
    )?;
    // Welded extended composite pendulum (capsule + rotated box parts).
    let pend_anchor = plain_target(&mut scene, [5.0, 3.0, 0.0], Quat::IDENTITY);
    let pendulum = composite_at(
        &mut scene,
        [5.0, 2.0, 0.0],
        Quat::IDENTITY,
        1.0,
        vec![
            capsule_part([0.0, 0.0, 0.0], 0.25, 0.5, Quat::from_rotation_z(0.5)),
            box_part([0.5, 0.0, 0.0], [0.6; 3], Quat::from_rotation_x(0.3)),
        ],
    );
    scene.insert_component(
        pendulum,
        weld(
            ObjectId("pend_anchor".into()),
            [0.0; 3],
            [0.0, 1.0, 0.0],
            Quat::IDENTITY,
        ),
    )?;
    // Free box falling onto the static composite's horizontal capsule.
    let ball = {
        let owner = scene
            .spawn(None, body_transform_3d([2.0, 2.0, 0.0]))
            .unwrap();
        scene
            .insert_component(
                owner,
                RigidBody3D {
                    size: [0.8, 0.6, 0.8],
                    mass: 1.0,
                    restitution: 0.0,
                    friction: 0.7,
                },
            )
            .unwrap();
        owner
    };
    // Legacy box-only composite alongside the extended ones.
    let legacy = composite_at(
        &mut scene,
        [8.0, 0.7, 0.0],
        Quat::IDENTITY,
        2.0,
        vec![
            box_part([-0.5, 0.0, 0.0], [1.0; 3], Quat::IDENTITY),
            box_part([0.5, 0.0, 0.0], [1.0; 3], Quat::IDENTITY),
        ],
    );
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "bar_anchor" => Some(bar_anchor),
        "pend_anchor" => Some(pend_anchor),
        _ => None,
    };
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 14, resolve)?;
    assert!(physics.composite_parts_extended);
    assert!(physics.use_oriented_step());
    assert!(physics.mesh_available());
    // Static extended composites are exact: rays from above hit the capsule
    // pad (at x = 2) and the rotated box pad (at x = 10.5) before the mesh
    // floor,
    // reporting Static targets with the composite owners.
    // Cast at x = 2.6 (on the capsule segment, clear of the falling box at
    // x = 2.0).
    let ray = physics
        .raycast([2.6, 3.0, 0.0], [0.0, -1.0, 0.0], 10.0)?
        .ok_or("ray should hit the static extended capsule")?;
    assert_eq!(ray.target, crate::RaycastTarget::Static);
    assert_eq!(ray.owner, Some(pad));
    assert!(
        ray.point[1] > 0.4 && ray.point[1] < 0.7,
        "ray should hit the static capsule top above the mesh floor: {:?}",
        ray.point
    );
    let tilted_ray = physics
        .raycast([10.5, 3.0, 0.0], [0.0, -1.0, 0.0], 10.0)?
        .ok_or("ray should hit the static rotated box pad")?;
    assert_eq!(tilted_ray.target, crate::RaycastTarget::Static);
    assert_eq!(tilted_ray.owner, Some(tilted_pad));
    assert!(
        tilted_ray.point[1] > 0.6,
        "ray should hit the rotated static box pad above the mesh floor: {:?}",
        tilted_ray.point
    );
    let overlap = physics.overlap_sphere([2.0, 0.25, 0.0], 0.45, 16)?;
    assert!(
        overlap.iter().any(|hit| hit.owner == Some(pad)),
        "overlap should hit the static extended capsule: {overlap:?}"
    );
    let tilted_overlap = physics.overlap_sphere([11.7, 0.7, 0.0], 0.35, 16)?;
    assert!(
        tilted_overlap
            .iter()
            .any(|hit| hit.owner == Some(tilted_pad)),
        "overlap should hit the rotated static capsule part: {tilted_overlap:?}"
    );
    // Static extended colliders and non-physics nodes are never dynamic
    // sleepers: set_sleeping rejects them and is_sleeping reports None.
    assert!(!physics.set_sleeping(pad, true));
    assert_eq!(physics.is_sleeping(pad), None);
    assert!(!physics.set_sleeping(pend_anchor, true));
    assert_eq!(physics.is_sleeping(pend_anchor), None);
    for _ in 0..200 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 14)?;
    }
    physics.validate_scene_positions(&scene)?;
    let (bar_root, _, _) = physics.composite_state(bar).unwrap();
    assert!(
        bar_root[1] > 0.3 && bar_root[1] < 1.4,
        "spring extended composite on mesh floor: {bar_root:?}"
    );
    let bar_bounds = world_part_bounds(&physics, bar);
    let bar_lowest = bar_bounds
        .iter()
        .map(|(min, _)| min[1])
        .fold(f64::INFINITY, f64::min);
    assert!(
        bar_lowest > -0.12 && bar_lowest < 0.35,
        "spring extended composite parts should rest on the mesh floor: {bar_bounds:?}"
    );
    let (pend_root, _, _) = physics.composite_state(pendulum).unwrap();
    assert_vec_close(
        pend_root,
        [5.0, 2.0, 0.0],
        0.1,
        "welded extended composite root",
    );
    let (_, pend_orientation) = physics.angular_state(pendulum).unwrap();
    assert!(
        quat_angle_between(pend_orientation, [0.0, 0.0, 0.0, 1.0]) < 0.1,
        "welded extended composite orientation: {pend_orientation:?}"
    );
    let pend_pivot = anchor_world(pend_root, pend_orientation, [0.0, 1.0, 0.0]);
    assert_vec_close(
        pend_pivot,
        [5.0, 3.0, 0.0],
        0.1,
        "welded extended composite pivot",
    );
    let (ball_center, _, _) = physics.body_state(ball).unwrap();
    assert!(
        ball_center[1] > 0.55 && ball_center[1] < 1.4,
        "box should rest on the static extended capsule, not the mesh floor: {ball_center:?}"
    );
    assert!(
        (ball_center[0] - 2.0).abs() < 0.3 && ball_center[2].abs() < 0.4,
        "box should stay on the static capsule pad: {ball_center:?}"
    );
    let (legacy_root, _, _) = physics.composite_state(legacy).unwrap();
    assert!(
        legacy_root[1] > 0.4 && legacy_root[1] < 0.9,
        "legacy box composite alongside extended parts: {legacy_root:?}"
    );
    let identify = |node: NodeId| match node {
        n if n == bar => Some(ObjectId("bar".into())),
        n if n == pendulum => Some(ObjectId("pendulum".into())),
        n if n == legacy => Some(ObjectId("legacy".into())),
        n if n == ball => Some(ObjectId("ball".into())),
        _ => None,
    };
    let restore_resolve = |id: &ObjectId| match id.0.as_str() {
        "bar" => Some(bar),
        "pendulum" => Some(pendulum),
        "legacy" => Some(legacy),
        "ball" => Some(ball),
        "bar_anchor" => Some(bar_anchor),
        "pend_anchor" => Some(pend_anchor),
        _ => None,
    };
    let saved = physics.checkpoint(identify)?;
    assert_eq!(checkpoint_version(&saved), 10);
    assert_eq!(
        serde_json::to_value(&saved)?["composite_roots"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let mut restored = Scene3dPhysics::build_with_joints(&scene, 14, resolve)?;
    restored.restore(&saved, restore_resolve)?;
    restored.validate_scene_positions(&scene)?;
    assert_eq!(restored.checkpoint(identify)?, saved);
    for _ in 0..20 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 14)?;
        restored.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 14)?;
    }
    assert_eq!(
        physics.checkpoint(identify)?,
        restored.checkpoint(identify)?
    );
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn extended_composite_ccd_slope_and_rolling_capsule_part() -> Result<(), Box<dyn std::error::Error>>
{
    // 1. Thin static wall CCD: a fast extended composite (capsule + rotated
    // box parts) must not tunnel through the thin wall.
    let mut scene = SceneGraph::new(4);
    let _wall = static_box_at(&mut scene, [0.0, 2.0, 0.0], [0.2, 8.0, 8.0], Quat::IDENTITY);
    let runner = composite_at(
        &mut scene,
        [-2.0, 2.0, 0.0],
        Quat::IDENTITY,
        2.0,
        vec![
            capsule_part([-0.2, 0.0, 0.0], 0.25, 0.4, Quat::from_rotation_z(0.5)),
            box_part([0.3, 0.0, 0.0], [0.7; 3], Quat::from_rotation_x(0.4)),
        ],
    );
    let mut physics = Scene3dPhysics::build(&scene, 6)?;
    assert!(physics.use_oriented_step());
    assert!(physics.set_linear_velocity(runner, [120.0, 0.0, 0.0])?);
    physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 12)?;
    physics.validate_scene_positions(&scene)?;
    let (center, _, _) = physics.composite_state(runner).unwrap();
    assert!(
        center[0] < -0.2 && center[0] > -8.0,
        "fast extended composite tunneled the thin wall: {center:?}"
    );
    assert!(center.iter().all(|value| value.is_finite()));

    // 2. Tilted static box slope: a single-capsule-part composite rests on the
    // slope (local rotation turns the capsule axis along the slope tangent).
    let mut scene = SceneGraph::new(3);
    let _slope = static_box_at(
        &mut scene,
        [0.0, 0.0, 0.0],
        [30.0, 1.0, 30.0],
        Quat::from_rotation_z(0.25),
    );
    let normal = [-0.25_f64.sin(), 0.25_f64.cos(), 0.0];
    let start = [normal[0] * 0.42, normal[1] * 0.42, 0.0];
    let slope_owner = composite_at(
        &mut scene,
        start.map(|v| v as f32),
        Quat::IDENTITY,
        1.0,
        vec![capsule_part(
            [0.0; 3],
            0.32,
            0.5,
            Quat::from_rotation_z(0.25 + std::f32::consts::FRAC_PI_2),
        )],
    );
    let mut slope_physics = Scene3dPhysics::build(&scene, 4)?;
    for _ in 0..120 {
        slope_physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    }
    slope_physics.validate_scene_positions(&scene)?;
    let (slope_root, _, _) = slope_physics.composite_state(slope_owner).unwrap();
    let height = slope_root[0] * normal[0] + slope_root[1] * normal[1];
    assert!(
        height > 0.2 && height < 1.0,
        "capsule composite should stay on the slope: root={slope_root:?} height={height}"
    );
    assert!(slope_root.iter().all(|value| value.is_finite()));

    // 3. Rolling capsule part: a horizontal capsule (local +Y rotated to +Z by
    // an X quarter turn, axis perpendicular to the motion) rolls along +X,
    // changing orientation and position while staying on the floor.
    let mut scene = SceneGraph::new(3);
    let _floor = static_box_at(
        &mut scene,
        [0.0, -0.5, 0.0],
        [30.0, 1.0, 30.0],
        Quat::IDENTITY,
    );
    let roller = composite_at(
        &mut scene,
        [0.0, 0.35, 0.0],
        Quat::IDENTITY,
        1.0,
        vec![capsule_part(
            [0.0; 3],
            0.35,
            0.5,
            Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        )],
    );
    let mut rolling = Scene3dPhysics::build(&scene, 4)?;
    assert!(rolling.use_oriented_step());
    assert!(rolling.set_linear_velocity(roller, [1.0, 0.0, 0.0])?);
    for _ in 0..60 {
        rolling.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    }
    rolling.validate_scene_positions(&scene)?;
    let (roll_root, _, _) = rolling.composite_state(roller).unwrap();
    let (_, roll_orientation) = rolling.angular_state(roller).unwrap();
    let roll_angle = quat_angle_between(roll_orientation, [0.0, 0.0, 0.0, 1.0]);
    assert!(
        roll_root[0] > 0.2,
        "rolling capsule composite should travel: {roll_root:?}"
    );
    assert!(
        roll_root[1] > 0.25 && roll_root[1] < 0.55,
        "rolling capsule should stay on the floor: {roll_root:?}"
    );
    assert!(
        roll_angle > 0.15,
        "rolling capsule composite should rotate: angle={roll_angle} orientation={roll_orientation:?}"
    );
    assert_eq!(
        checkpoint_version(
            &rolling.checkpoint(|node| (node == roller).then(|| ObjectId("roller".into())))?
        ),
        10
    );
    Ok(())
}

#[test]
fn composite_part_schema_serde_defaults_and_validation() -> Result<(), Box<dyn std::error::Error>> {
    // Historical box-only part JSON round-trips byte-identically: missing
    // shape/radius/half_height/local_rotation default to box/0/0/identity and
    // are skipped when serializing.
    let old_box = r#"{"center":[0.25,1.0,0.0],"size":[1.0,2.0,0.5]}"#;
    let parsed: CompositePart3D = serde_json::from_str(old_box)?;
    assert_eq!(parsed.shape, CompositePartShape3D::Box);
    assert_eq!(parsed.local_rotation, [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(parsed.radius, 0.0);
    assert_eq!(parsed.half_height, 0.0);
    assert!(parsed.valid());
    assert!(!parsed.is_extended());
    assert_eq!(serde_json::to_string(&parsed)?, old_box);

    // Historical box-only composite components also round-trip byte-identically.
    let old_rigid = r#"{"parts":[{"center":[0.0,0.0,0.0],"size":[1.0,1.0,1.0]},{"center":[1.0,0.0,0.0],"size":[1.0,1.0,1.0]}],"mass":2.0,"restitution":0.0,"friction":0.6}"#;
    let parsed: crate::RigidComposite3D = serde_json::from_str(old_rigid)?;
    assert!(parsed.valid());
    assert_eq!(serde_json::to_string(&parsed)?, old_rigid);
    let old_static = r#"{"parts":[{"center":[0.0,0.0,0.0],"size":[1.0,1.0,1.0]}]}"#;
    let parsed: crate::CompositeCollider3D = serde_json::from_str(old_static)?;
    assert!(parsed.valid());
    assert_eq!(serde_json::to_string(&parsed)?, old_static);

    // Capsule part with a local rotation: shape/radius/half_height/rotation are
    // serialized (size defaults to zero and is skipped); the rotation is in
    // the part's root frame and a capsule's axis is its local +Y.
    let capsule = capsule_part(
        [0.5, 0.25, 0.0],
        0.3,
        0.6,
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
    );
    assert!(capsule.valid());
    assert!(capsule.is_extended());
    let json = serde_json::to_value(capsule)?;
    assert_eq!(json["shape"], "capsule");
    assert!((json["radius"].as_f64().unwrap() - 0.3).abs() < 1e-6);
    assert!((json["half_height"].as_f64().unwrap() - 0.6).abs() < 1e-6);
    assert!(json.get("size").is_none());
    assert!(json["local_rotation"].is_array());
    let roundtrip: CompositePart3D = serde_json::from_value(json.clone())?;
    assert_eq!(roundtrip, capsule);
    assert_eq!(
        roundtrip
            .rotation_quat()
            .angle_between(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
        0.0
    );
    // A rotated box part serializes size + local_rotation without capsule data.
    let rotated_box = box_part([0.0; 3], [1.0; 3], Quat::from_rotation_x(0.4));
    let json = serde_json::to_value(rotated_box)?;
    assert!(json.get("shape").is_none());
    assert!(json.get("radius").is_none());
    assert!(json.get("half_height").is_none());
    assert_eq!(json["size"], serde_json::json!([1.0, 1.0, 1.0]));
    assert!(rotated_box.is_extended());

    // Validation: positive radius/non-negative half_height/extents, finite
    // centre and non-zero rotation; zero/default parts are invalid.
    assert!(!CompositePart3D::default().valid());
    assert!(!box_part([0.0; 3], [1.0, 0.0, 1.0], Quat::IDENTITY).valid());
    assert!(!box_part([0.0; 3], [1.0; 3], Quat::from_xyzw(0.0, 0.0, 0.0, 0.0)).valid());
    assert!(!capsule_part([0.0; 3], 0.0, 0.5, Quat::IDENTITY).valid());
    assert!(!capsule_part([0.0; 3], 0.3, -0.1, Quat::IDENTITY).valid());
    assert!(!capsule_part([f32::NAN, 0.0, 0.0], 0.3, 0.5, Quat::IDENTITY).valid());
    // Zero half_height is a sphere-like capsule and valid.
    assert!(capsule_part([0.0; 3], 0.3, 0.0, Quat::IDENTITY).valid());
    let composite = crate::RigidComposite3D {
        parts: vec![capsule_part([0.0; 3], 0.0, 0.5, Quat::IDENTITY)],
        mass: 1.0,
        restitution: 0.0,
        friction: 0.5,
    };
    assert!(!composite.valid());
    let collider = crate::CompositeCollider3D {
        parts: vec![capsule_part([0.0; 3], 0.3, 0.5, Quat::IDENTITY)],
    };
    assert!(collider.valid());
    // Unknown part fields are rejected.
    assert!(
        serde_json::from_str::<CompositePart3D>(r#"{"center":[0,0,0],"size":[1,1,1],"bogus":1}"#)
            .is_err()
    );
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn extended_composite_uniform_scale_dynamic_shape_pairs_and_commands()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. Extended composite vs dynamic single sphere and capsule on the floor.
    let mut scene = SceneGraph::new(6);
    let _floor = static_box_at(
        &mut scene,
        [0.0, -0.5, 0.0],
        [30.0, 1.0, 30.0],
        Quat::IDENTITY,
    );
    let bar = composite_at(
        &mut scene,
        [0.0, 1.4, 0.0],
        Quat::IDENTITY,
        2.0,
        vec![
            box_part([-0.5, 0.0, 0.0], [1.0; 3], Quat::from_rotation_z(0.3)),
            capsule_part([0.5, 0.0, 0.0], 0.3, 0.4, Quat::from_rotation_x(0.4)),
        ],
    );
    let sphere = {
        let owner = scene
            .spawn(None, body_transform_3d([-0.4, 2.6, 0.0]))
            .unwrap();
        scene
            .insert_component(
                owner,
                RigidSphere3D {
                    radius: 0.3,
                    mass: 1.0,
                    restitution: 0.0,
                    friction: 0.6,
                },
            )
            .unwrap();
        owner
    };
    let capsule = {
        let mut local = body_transform_3d([0.6, 2.6, 0.0]);
        local.rotation = Quat::from_rotation_x(0.4);
        let owner = scene.spawn(None, local).unwrap();
        scene
            .insert_component(
                owner,
                RigidCapsule3D {
                    radius: 0.25,
                    half_height: 0.4,
                    mass: 1.0,
                    restitution: 0.0,
                    friction: 0.6,
                },
            )
            .unwrap();
        owner
    };
    let pair_unknown = plain_target(&mut scene, [0.0, 9.0, 0.0], Quat::IDENTITY);
    let mut physics = Scene3dPhysics::build(&scene, 8)?;
    assert!(physics.use_oriented_step());
    for _ in 0..150 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    }
    physics.validate_scene_positions(&scene)?;
    let (root, _, _) = physics.composite_state(bar).unwrap();
    assert!(
        root[1] > 0.3 && root[1] < 1.2,
        "extended composite root: {root:?}"
    );
    let (sphere_center, _, _) = physics.sphere_state(sphere).unwrap();
    assert!(
        sphere_center[1] > 0.2 && sphere_center[1] < 2.2,
        "sphere pair partner left bounds: {sphere_center:?}"
    );
    let (capsule_center, _, _) = physics.capsule_state(capsule).unwrap();
    assert!(
        capsule_center[1] > 0.2 && capsule_center[1] < 2.5,
        "capsule pair partner left bounds: {capsule_center:?}"
    );
    // body_state falls back to the extended composite root; composite_state and
    // angular_state expose the same state, and the command surface accepts the
    // extended composite.
    assert_eq!(physics.body_state(bar), physics.composite_state(bar));
    assert!(physics.angular_state(bar).is_some());
    assert!(physics.set_material(bar, 0.4, 0.1)?);
    assert!(physics.set_mass(bar, 4.0)?);
    // set_sleeping/is_sleeping symmetry for the extended group: sleeping,
    // composite_state, body_state and is_sleeping agree on both edges.
    assert!(physics.set_sleeping(bar, true));
    assert_eq!(physics.is_sleeping(bar), Some(true));
    assert!(physics.composite_state(bar).unwrap().2);
    assert!(physics.body_state(bar).unwrap().2);
    assert!(physics.set_sleeping(bar, false));
    assert_eq!(physics.is_sleeping(bar), Some(false));
    assert!(!physics.composite_state(bar).unwrap().2);
    assert!(!physics.body_state(bar).unwrap().2);
    assert!(!physics.set_sleeping(pair_unknown, true));
    assert_eq!(physics.is_sleeping(pair_unknown), None);
    assert!(physics.set_linear_velocity(bar, [0.0, 0.5, 0.0])?);
    assert!(physics.set_angular_velocity(bar, [0.0, 0.0, 0.5])?);
    assert!(physics.apply_impulse(bar, [0.0, 0.2, 0.0])?);
    assert!(physics.set_translation(bar, [0.0, 1.0, 0.0])?);
    let (center, velocity, sleeping) = physics.composite_state(bar).unwrap();
    assert_eq!(center, [0.0, 1.0, 0.0]);
    assert!(velocity[1] > 0.5 && !sleeping);
    let pair_identify = |node: NodeId| match node {
        n if n == bar => Some(ObjectId("bar".into())),
        n if n == sphere => Some(ObjectId("sphere".into())),
        n if n == capsule => Some(ObjectId("capsule".into())),
        _ => None,
    };
    assert_eq!(checkpoint_version(&physics.checkpoint(pair_identify)?), 10);

    // 2. Capsule parts require equal root scale on the axes perpendicular to
    // their local +Y axis; unequal x/z scale would make the cross-section
    // elliptical and is rejected with a clear error (dynamic and static).
    let mut scene = SceneGraph::new(3);
    let _floor = static_box_at(
        &mut scene,
        [0.0, -0.5, 0.0],
        [20.0, 1.0, 20.0],
        Quat::IDENTITY,
    );
    let mut local = body_transform_3d([0.0, 2.0, 0.0]);
    local.scale = Vec3::new(2.0, 1.0, 1.0);
    let owner = scene.spawn(None, local).unwrap();
    scene
        .insert_component(
            owner,
            crate::RigidComposite3D {
                parts: vec![capsule_part([0.0; 3], 0.2, 0.3, Quat::IDENTITY)],
                mass: 1.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let error = Scene3dPhysics::build(&scene, 4).expect_err("capsule perpendicular scale mismatch");
    assert!(
        error
            .to_string()
            .contains("capsule composite part requires equal root scale on the axes perpendicular to its local Y axis (x and z)"),
        "capsule x/z mismatch: {error}"
    );
    let mut scene = SceneGraph::new(3);
    let mut local = body_transform_3d([0.0, 1.0, 0.0]);
    local.scale = Vec3::new(1.0, 1.0, 2.0);
    let owner = scene.spawn(None, local).unwrap();
    scene
        .insert_component(
            owner,
            crate::CompositeCollider3D {
                parts: vec![capsule_part([0.0; 3], 0.2, 0.3, Quat::IDENTITY)],
            },
        )
        .unwrap();
    let error =
        Scene3dPhysics::build(&scene, 4).expect_err("static capsule perpendicular mismatch");
    assert!(
        error
            .to_string()
            .contains("capsule composite part requires equal root scale on the axes perpendicular to its local Y axis (x and z)"),
        "static capsule x/z mismatch: {error}"
    );
    // Equal perpendicular scale with a different axis scale is well-defined: a
    // capsule stretched along its local +Y axis (scaled half-height) with its
    // radius scaled by the equal x/z factor.
    let mut scene = SceneGraph::new(3);
    let _floor = static_box_at(
        &mut scene,
        [0.0, -0.5, 0.0],
        [20.0, 1.0, 20.0],
        Quat::IDENTITY,
    );
    let mut local = body_transform_3d([0.0, 2.0, 0.0]);
    local.scale = Vec3::new(2.0, 1.5, 2.0);
    let owner = scene.spawn(None, local).unwrap();
    scene
        .insert_component(
            owner,
            crate::RigidComposite3D {
                parts: vec![capsule_part(
                    [0.5, 0.0, 0.0],
                    0.2,
                    0.3,
                    Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
                )],
                mass: 1.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let mut scaled = Scene3dPhysics::build(&scene, 4)?;
    assert!(scaled.use_oriented_step());
    assert!(scaled.composite_parts_extended);
    let parts = scaled.groups[0].extended_world_parts();
    match parts[0] {
        CompositeWorldShape::Capsule(capsule) => {
            assert_vec_close(
                capsule.center,
                [1.0, 2.0, 0.0],
                1e-6,
                "stretched capsule centre",
            );
            assert!(
                (capsule.half_segment - 0.45).abs() < 1e-6,
                "axis half-length should scale with root y: {capsule:?}"
            );
            assert!(
                (capsule.radius - 0.4).abs() < 1e-6,
                "radius should scale with equal x/z root scale: {capsule:?}"
            );
            // Local Z quarter turn maps the local +Y axis to -X; the visual
            // axis direction is symmetric.
            assert!(
                capsule.axis[0].abs() > 0.99 && capsule.axis[1].abs() < 1e-6,
                "capsule axis should follow the local rotation after scaling: {capsule:?}"
            );
        }
        other => panic!("expected stretched capsule part, got {other:?}"),
    }
    for _ in 0..30 {
        scaled.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)?;
    }
    scaled.validate_scene_positions(&scene)?;

    // Historical identity box composite keeps non-uniform scale support.
    let mut scene = SceneGraph::new(3);
    let _floor = static_box_at(
        &mut scene,
        [0.0, -0.5, 0.0],
        [20.0, 1.0, 20.0],
        Quat::IDENTITY,
    );
    let mut local = body_transform_3d([0.0, 1.0, 0.0]);
    local.scale = Vec3::new(2.0, 1.0, 0.5);
    let owner = scene.spawn(None, local).unwrap();
    scene
        .insert_component(
            owner,
            crate::RigidComposite3D {
                parts: vec![
                    box_part([-0.5, 0.0, 0.0], [1.0; 3], Quat::IDENTITY),
                    box_part([0.5, 0.0, 0.0], [1.0; 3], Quat::IDENTITY),
                ],
                mass: 2.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let mut legacy = Scene3dPhysics::build(&scene, 4)?;
    assert!(!legacy.composite_parts_extended);
    // Identity box composites keep the historical legacy-mixed layout (here a
    // non-uniform root scale with no oriented state) and checkpoint version 2.
    assert!(!legacy.use_oriented_step());
    legacy.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)?;
    legacy.validate_scene_positions(&scene)?;
    assert_eq!(
        checkpoint_version(
            &legacy.checkpoint(|node| (node == owner).then(|| ObjectId("bar".into())))?
        ),
        2
    );
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn extended_composite_sleep_toggle_checkpoint_sleep_state_and_static_edges()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = SceneGraph::new(7);
    let _floor = static_box_at(
        &mut scene,
        [0.0, -0.5, 0.0],
        [30.0, 1.0, 30.0],
        Quat::IDENTITY,
    );
    let bar = composite_at(
        &mut scene,
        [0.0, 1.0, 0.0],
        Quat::IDENTITY,
        2.0,
        vec![
            box_part([-0.5, 0.0, 0.0], [1.0; 3], Quat::from_rotation_z(0.3)),
            capsule_part([0.5, 0.0, 0.0], 0.25, 0.4, Quat::from_rotation_x(0.4)),
        ],
    );
    let legacy = composite_at(
        &mut scene,
        [4.0, 0.6, 0.0],
        Quat::IDENTITY,
        2.0,
        vec![
            box_part([-0.5, 0.0, 0.0], [1.0; 3], Quat::IDENTITY),
            box_part([0.5, 0.0, 0.0], [1.0; 3], Quat::IDENTITY),
        ],
    );
    let pad = static_composite_at(
        &mut scene,
        [8.0, 0.5, 0.0],
        Quat::IDENTITY,
        vec![capsule_part([0.0; 3], 0.3, 0.5, Quat::from_rotation_z(0.4))],
    );
    let marker = plain_target(&mut scene, [10.0, 0.0, 0.0], Quat::IDENTITY);
    let identify = |node: NodeId| match node {
        n if n == bar => Some(ObjectId("bar".into())),
        n if n == legacy => Some(ObjectId("legacy".into())),
        _ => None,
    };
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "bar" => Some(bar),
        "legacy" => Some(legacy),
        _ => None,
    };
    let mut physics = Scene3dPhysics::build(&scene, 8)?;
    assert!(physics.use_oriented_step());
    assert!(physics.composite_parts_extended);
    assert_eq!(physics.is_sleeping(bar), Some(false));
    assert_eq!(physics.is_sleeping(legacy), Some(false));
    assert_eq!(physics.is_sleeping(pad), None);
    assert_eq!(physics.is_sleeping(marker), None);
    assert!(!physics.set_sleeping(marker, true));
    assert!(!physics.set_sleeping(pad, true));
    assert_eq!(physics.is_sleeping(pad), None);

    // Extended composite sleep/wake symmetry: set_sleeping, is_sleeping,
    // composite_state and body_state all agree.
    assert!(physics.set_sleeping(bar, true));
    assert_eq!(physics.is_sleeping(bar), Some(true));
    assert!(physics.composite_state(bar).unwrap().2);
    assert!(physics.body_state(bar).unwrap().2);
    assert!(physics.set_sleeping(bar, false));
    assert_eq!(physics.is_sleeping(bar), Some(false));
    assert!(!physics.composite_state(bar).unwrap().2);
    assert!(!physics.body_state(bar).unwrap().2);
    // Commands that change motion wake a sleeping extended composite (linear
    // velocity, angular velocity, centre impulse and translation each report
    // the woken flag through is_sleeping).
    assert!(physics.set_sleeping(bar, true));
    assert!(physics.set_linear_velocity(bar, [0.0, 0.0, 0.0])?);
    assert_eq!(physics.is_sleeping(bar), Some(false));
    assert!(physics.set_sleeping(bar, true));
    assert!(physics.set_angular_velocity(bar, [0.0, 0.0, 0.0])?);
    assert_eq!(physics.is_sleeping(bar), Some(false));
    assert!(physics.set_sleeping(bar, true));
    assert!(physics.apply_impulse(bar, [0.0, 0.0, 0.0])?);
    assert_eq!(physics.is_sleeping(bar), Some(false));
    assert!(physics.set_sleeping(bar, true));
    assert!(physics.set_translation(bar, [0.0, 1.0, 0.0])?);
    assert_eq!(physics.is_sleeping(bar), Some(false));
    assert!(physics.set_sleeping(bar, true));
    // Legacy box composites keep reporting their part-box sleeping flag.
    assert!(physics.set_sleeping(legacy, true));
    assert_eq!(physics.is_sleeping(legacy), Some(true));
    assert!(physics.composite_state(legacy).unwrap().2);
    assert!(physics.body_state(legacy).unwrap().2);
    assert!(physics.set_sleeping(legacy, false));
    assert_eq!(physics.is_sleeping(legacy), Some(false));
    assert!(physics.set_sleeping(legacy, true));

    let saved = physics.checkpoint(identify)?;
    assert_eq!(checkpoint_version(&saved), 10);
    let wire = serde_json::to_value(&saved)?;
    let bar_record = wire["bodies"]
        .as_array()
        .unwrap()
        .iter()
        .find(|record| record["owner"] == "bar")
        .unwrap();
    assert_eq!(bar_record["parts"][0]["sleeping"], true);
    assert_eq!(bar_record["parts"][1]["sleeping"], true);
    let legacy_record = wire["bodies"]
        .as_array()
        .unwrap()
        .iter()
        .find(|record| record["owner"] == "legacy")
        .unwrap();
    assert_eq!(legacy_record["parts"][0]["sleeping"], true);
    let mut restored = Scene3dPhysics::build(&scene, 8)?;
    restored.restore(&saved, resolve)?;
    assert_eq!(restored.is_sleeping(bar), Some(true));
    assert!(restored.composite_state(bar).unwrap().2);
    assert!(restored.body_state(bar).unwrap().2);
    assert_eq!(restored.is_sleeping(legacy), Some(true));
    assert_eq!(restored.checkpoint(identify)?, saved);
    // Waking a restored extended composite updates both the group and the
    // published state; is_sleeping follows immediately, and a motion command
    // also wakes it.
    assert!(restored.set_sleeping(bar, false));
    assert_eq!(restored.is_sleeping(bar), Some(false));
    assert!(!restored.composite_state(bar).unwrap().2);
    assert!(restored.set_sleeping(bar, true));
    assert_eq!(restored.is_sleeping(bar), Some(true));
    assert!(restored.set_linear_velocity(bar, [0.0, 0.0, 0.0])?);
    assert_eq!(restored.is_sleeping(bar), Some(false));
    assert!(restored.set_sleeping(bar, true));
    assert_eq!(restored.checkpoint(identify)?, saved);

    // Static-only extended scene: no dynamic state -> v1, static colliders
    // report no sleeping state, and set_sleeping rejects them.
    let mut static_scene = SceneGraph::new(3);
    let wall = static_composite_at(
        &mut static_scene,
        [0.0, 1.0, 0.0],
        Quat::IDENTITY,
        vec![capsule_part([0.0; 3], 0.3, 0.5, Quat::IDENTITY)],
    );
    let static_identify = |node: NodeId| (node == wall).then(|| ObjectId("wall".into()));
    let mut static_physics = Scene3dPhysics::build(&static_scene, 4)?;
    assert_eq!(static_physics.is_sleeping(wall), None);
    assert!(!static_physics.set_sleeping(wall, true));
    let empty_saved = static_physics.checkpoint(static_identify)?;
    assert_eq!(checkpoint_version(&empty_saved), 1);
    // v1 carries no composite roots and no dynamic records for the static
    // extended collider (it is scene data).
    let empty_wire = serde_json::to_value(&empty_saved)?;
    assert!(empty_wire.get("composite_roots").is_none());
    assert_eq!(empty_wire["bodies"], serde_json::json!([]));
    static_physics.restore(&empty_saved, |_| None)?;
    assert_eq!(static_physics.is_sleeping(wall), None);
    assert_eq!(static_physics.checkpoint(static_identify)?, empty_saved);
    Ok(())
}

fn quat64(q: Quat) -> [f64; 4] {
    physics::oriented_3d::quat_normalize([
        f64::from(q.x),
        f64::from(q.y),
        f64::from(q.z),
        f64::from(q.w),
    ])
    .expect("unit quaternion")
}

fn expected_center(origin: [f64; 3], orientation: [f64; 4], offset: [f64; 3]) -> [f64; 3] {
    let rotated = physics::oriented_3d::quat_rotate(orientation, offset);
    std::array::from_fn(|axis| origin[axis] + rotated[axis])
}

#[test]
#[allow(clippy::too_many_lines)]
fn extended_composite_non_uniform_root_scale_transforms_queries_and_checkpoint()
-> Result<(), Box<dyn std::error::Error>> {
    let make = |scale: Vec3| -> Result<(SceneGraph, NodeId), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(4);
        let _floor = static_box_at(
            &mut scene,
            [0.0, -0.5, 0.0],
            [30.0, 1.0, 30.0],
            Quat::IDENTITY,
        );
        let mut local = body_transform_3d([0.0, 2.5, 0.0]);
        local.rotation = Quat::from_rotation_z(0.2);
        local.scale = scale;
        let owner = scene.spawn(None, local)?;
        scene.insert_component(
            owner,
            crate::RigidComposite3D {
                parts: vec![
                    // Rotated box part: scaled per axis in its local frame,
                    // then rotated 90 degrees about Z.
                    box_part(
                        [-0.5, 0.0, 0.0],
                        [1.0, 2.0, 0.6],
                        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
                    ),
                    // Tilted capsule part: half-height scales with y, radius
                    // with the equal x/z scale.
                    capsule_part([0.6, 0.0, 0.0], 0.2, 0.4, Quat::from_rotation_x(0.3)),
                    // Identity box part: root-frame per-axis scale, matching
                    // the historical identity-box semantics.
                    box_part([0.0, 0.5, 0.0], [0.4; 3], Quat::IDENTITY),
                ],
                mass: 3.0,
                restitution: 0.0,
                friction: 0.7,
            },
        )?;
        Ok((scene, owner))
    };
    let (mut scene, bar) = make(Vec3::new(2.0, 1.5, 2.0))?;
    let mut physics = Scene3dPhysics::build(&scene, 8)?;
    assert!(physics.use_oriented_step());
    assert!(physics.composite_parts_extended);
    let root_q = quat64(Quat::from_rotation_z(0.2));
    let origin = [0.0, 2.5, 0.0];
    let offsets = [[-1.0, 0.0, 0.0], [1.2, 0.0, 0.0], [0.0, 0.75, 0.0]];
    let parts = physics.groups[0].extended_world_parts();
    assert_eq!(parts.len(), 3);
    let expected_box_rotation = physics::oriented_3d::quat_mul(
        root_q,
        quat64(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
    );
    let expected_capsule_rotation =
        physics::oriented_3d::quat_mul(root_q, quat64(Quat::from_rotation_x(0.3)));
    match parts[0] {
        CompositeWorldShape::Box(obb) => {
            assert_vec_close(
                obb.center,
                expected_center(origin, root_q, offsets[0]),
                1e-6,
                "rotated box centre",
            );
            assert_vec_close(
                obb.half_extents,
                [1.0, 1.5, 0.6],
                1e-6,
                "rotated box half extents",
            );
            assert!(
                quat_angle_between(obb.rotation, expected_box_rotation) < 1e-4,
                "rotated box orientation: {:?} vs {expected_box_rotation:?}",
                obb.rotation
            );
        }
        other => panic!("expected box part, got {other:?}"),
    }
    match parts[1] {
        CompositeWorldShape::Capsule(capsule) => {
            assert_vec_close(
                capsule.center,
                expected_center(origin, root_q, offsets[1]),
                1e-6,
                "capsule centre",
            );
            assert!(
                (capsule.half_segment - 0.6).abs() < 1e-6,
                "capsule half segment: {capsule:?}"
            );
            assert!(
                (capsule.radius - 0.4).abs() < 1e-6,
                "capsule radius: {capsule:?}"
            );
            let expected_axis =
                physics::oriented_3d::quat_rotate(expected_capsule_rotation, [0.0, 1.0, 0.0]);
            assert!(
                capsule
                    .axis
                    .iter()
                    .zip(expected_axis)
                    .all(|(a, b)| (a - b).abs() < 1e-5),
                "capsule axis: {:?} vs {expected_axis:?}",
                capsule.axis
            );
        }
        other => panic!("expected capsule part, got {other:?}"),
    }
    match parts[2] {
        CompositeWorldShape::Box(obb) => {
            assert_vec_close(
                obb.center,
                expected_center(origin, root_q, offsets[2]),
                1e-6,
                "identity box centre",
            );
            assert_vec_close(
                obb.half_extents,
                [0.4, 0.3, 0.4],
                1e-6,
                "identity box half extents",
            );
            assert!(
                quat_angle_between(obb.rotation, root_q) < 1e-4,
                "identity box orientation: {:?}",
                obb.rotation
            );
        }
        other => panic!("expected identity box part, got {other:?}"),
    }
    // Equal part masses make the COM the average scaled offset in the root
    // frame: [-1+1.2+0, 0+0+0.75, 0] / 3.
    let body = physics.groups[0].oriented_body(&physics.bodies)?;
    assert_vec_close(
        body.center_of_mass_local(),
        [0.2 / 3.0, 0.25, 0.0],
        1e-6,
        "non-uniform composite COM",
    );
    let inertia = body.inertia_local();
    assert!(inertia.iter().flatten().all(|value| value.is_finite()));
    assert!(
        (0..3).all(|axis| inertia[axis][axis] > 0.0),
        "inertia diagonal should be positive: {inertia:?}"
    );
    // Queries hit the scaled rotated box and scaled capsule parts.
    let box_center = expected_center(origin, root_q, offsets[0]);
    let capsule_center = expected_center(origin, root_q, offsets[1]);
    let box_hit = physics
        .overlap_sphere(box_center, 0.25, 8)?
        .into_iter()
        .find(|hit| hit.owner == Some(bar))
        .ok_or("overlap should hit the scaled rotated box part")?;
    assert_eq!(box_hit.target, crate::RaycastTarget::Body(bar));
    let capsule_hit = physics
        .overlap_sphere(capsule_center, 0.2, 8)?
        .into_iter()
        .find(|hit| hit.owner == Some(bar))
        .ok_or("overlap should hit the scaled capsule part")?;
    assert_eq!(capsule_hit.target, crate::RaycastTarget::Body(bar));
    let ray = physics
        .raycast(
            [box_center[0], origin[1] + 3.0, box_center[2]],
            [0.0, -1.0, 0.0],
            10.0,
        )?
        .ok_or("ray should hit the scaled rotated box part")?;
    assert_eq!(ray.target, crate::RaycastTarget::Body(bar));
    assert_eq!(ray.owner, Some(bar));

    for _ in 0..240 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    }
    physics.validate_scene_positions(&scene)?;
    let (rest_root, _, _) = physics.composite_state(bar).unwrap();
    assert!(
        rest_root[1] > 0.3 && rest_root[1] < 1.6,
        "non-uniform composite root after settle: {rest_root:?}"
    );
    let bounds = world_part_bounds(&physics, bar);
    let lowest = bounds
        .iter()
        .map(|(min, _)| min[1])
        .fold(f64::INFINITY, f64::min);
    assert!(
        lowest > -0.12 && lowest < 0.35,
        "non-uniform composite parts should rest on the floor: {bounds:?}"
    );
    let identify = |node: NodeId| (node == bar).then(|| ObjectId("bar".into()));
    let saved = physics.checkpoint(identify)?;
    assert_eq!(checkpoint_version(&saved), 10);
    let wire = serde_json::to_value(&saved)?;
    assert_eq!(wire["bodies"][0]["parts"].as_array().unwrap().len(), 3);
    let mut restored = Scene3dPhysics::build(&scene, 8)?;
    restored.restore(&saved, |id| (id.0 == "bar").then_some(bar))?;
    restored.validate_scene_positions(&scene)?;
    assert_eq!(restored.checkpoint(identify)?, saved);
    for _ in 0..20 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
        restored.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    }
    assert_eq!(
        physics.checkpoint(identify)?,
        restored.checkpoint(identify)?
    );

    // Root scale is scene data, not checkpoint data: restoring the v10 wire
    // into a scene with different root scale must reject the changed part
    // offsets instead of silently reinterpreting the saved world centres.
    let (mut scaled_scene, scaled_bar) = make(Vec3::new(1.5, 1.5, 1.5))?;
    let mut scaled_physics = Scene3dPhysics::build(&scaled_scene, 8)?;
    let error = scaled_physics
        .restore(&saved, |id| (id.0 == "bar").then_some(scaled_bar))
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("saved body position differs from the composite root and part offsets"),
        "root scale change must be detected as a shape change: {error}"
    );
    scaled_physics.step(&mut scaled_scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)?;
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn extended_static_composite_non_uniform_root_scale_contacts_and_queries()
-> Result<(), Box<dyn std::error::Error>> {
    // Static composite with non-uniform root scale [2, 1.5, 2]: the flat box
    // part has scaled extents and a dynamic probe box can rest on it, while the
    // rotated box and capsule parts exercise per-part scaling and queries.
    let mut scene = SceneGraph::new(5);
    let _floor = static_box_at(
        &mut scene,
        [0.0, -0.5, 0.0],
        [30.0, 1.0, 30.0],
        Quat::IDENTITY,
    );
    let mut static_local = body_transform_3d([0.0, 0.5, 0.0]);
    static_local.scale = Vec3::new(2.0, 1.5, 2.0);
    let slab = scene.spawn(None, static_local)?;
    scene.insert_component(
        slab,
        crate::CompositeCollider3D {
            parts: vec![
                // Flat support: local half extents [0.8,0.2,0.8] scaled to
                // [1.6,0.3,1.6], top at y = 0.5 + 0.8*1.5 + 0.3 = 2.0.
                box_part([0.0, 0.8, 0.0], [1.6, 0.4, 1.6], Quat::IDENTITY),
                box_part([0.7, 0.0, 0.0], [1.0; 3], Quat::from_rotation_z(0.4)),
                capsule_part(
                    [-0.7, 0.0, 0.0],
                    0.2,
                    0.4,
                    Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
                ),
            ],
        },
    )?;
    let probe = scene.spawn(None, body_transform_3d([0.0, 2.8, 0.0]))?;
    scene.insert_component(
        probe,
        RigidBody3D {
            size: [0.5; 3],
            mass: 1.0,
            restitution: 0.0,
            friction: 0.8,
        },
    )?;
    let mut physics = Scene3dPhysics::build(&scene, 8)?;
    assert!(physics.composite_parts_extended);
    assert!(physics.use_oriented_step());
    let parts = physics.static_composites[0].body.world_parts();
    assert_eq!(parts.len(), 3);
    match parts[0] {
        CompositeWorldShape::Box(obb) => {
            assert_vec_close(
                obb.center,
                [0.0, 0.5 + 0.8 * 1.5, 0.0],
                1e-6,
                "slab box centre",
            );
            assert_vec_close(
                obb.half_extents,
                [1.6, 0.3, 1.6],
                1e-6,
                "slab box half extents",
            );
        }
        other => panic!("expected slab box, got {other:?}"),
    }
    match parts[1] {
        CompositeWorldShape::Box(obb) => {
            assert_vec_close(
                obb.center,
                [0.7 * 2.0, 0.5, 0.0],
                1e-6,
                "rotated static box centre",
            );
            assert_vec_close(
                obb.half_extents,
                [1.0, 0.75, 1.0],
                1e-6,
                "rotated static box half extents",
            );
            let expected = quat64(Quat::from_rotation_z(0.4));
            assert!(
                quat_angle_between(obb.rotation, expected) < 1e-4,
                "rotated static box orientation: {:?}",
                obb.rotation
            );
        }
        other => panic!("expected rotated static box, got {other:?}"),
    }
    match parts[2] {
        CompositeWorldShape::Capsule(capsule) => {
            assert_vec_close(
                capsule.center,
                [-0.7 * 2.0, 0.5, 0.0],
                1e-6,
                "static capsule centre",
            );
            assert!(
                (capsule.half_segment - 0.6).abs() < 1e-6,
                "static capsule half segment"
            );
            assert!((capsule.radius - 0.4).abs() < 1e-6, "static capsule radius");
            assert!(
                capsule.axis[0].abs() > 0.99 && capsule.axis[1].abs() < 1e-6,
                "static capsule axis: {:?}",
                capsule.axis
            );
        }
        other => panic!("expected static capsule part, got {other:?}"),
    }
    // Queries hit the scaled static parts above the floor.
    // Cast at x = 0.6 (on the slab, clear of the falling probe box at x = 0).
    let slab_ray = physics
        .raycast([0.6, 4.0, 0.0], [0.0, -1.0, 0.0], 10.0)?
        .ok_or("ray should hit the scaled static slab")?;
    assert_eq!(slab_ray.target, crate::RaycastTarget::Static);
    assert_eq!(slab_ray.owner, Some(slab));
    assert!(
        (slab_ray.point[1] - 2.0).abs() < 0.05,
        "slab top should be y=2.0: {:?}",
        slab_ray.point
    );
    let capsule_ray = physics
        .raycast([-1.4, 4.0, 0.0], [0.0, -1.0, 0.0], 10.0)?
        .ok_or("ray should hit the scaled static capsule")?;
    assert_eq!(capsule_ray.target, crate::RaycastTarget::Static);
    assert_eq!(capsule_ray.owner, Some(slab));
    assert!(
        capsule_ray.point[1] > 0.8,
        "capsule ray should hit above the floor: {:?}",
        capsule_ray.point
    );
    let overlap = physics.overlap_sphere([1.4, 0.5, 0.0], 0.6, 16)?;
    assert!(
        overlap.iter().any(|hit| hit.owner == Some(slab)),
        "overlap should hit the scaled rotated static box: {overlap:?}"
    );
    // The probe box rests on the scaled slab top (y = 2.0 + 0.25 = 2.25), not
    // on the floor.
    for _ in 0..180 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    }
    physics.validate_scene_positions(&scene)?;
    let (probe_center, _, _) = physics.body_state(probe).unwrap();
    assert!(
        probe_center[1] > 1.9 && probe_center[1] < 2.6,
        "probe should rest on the scaled static slab, not the floor: {probe_center:?}"
    );
    let identify = |node: NodeId| (node == probe).then(|| ObjectId("probe".into()));
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 10);

    // A rotated root frame also scales offsets in the root frame before the
    // root rotation: static composite with root Z 0.3 and scale [2,1.5,2] has
    // its scaled rotated-box part at R * (c * scale).
    let mut scene = SceneGraph::new(3);
    let mut local = body_transform_3d([0.0, 0.0, 0.0]);
    local.rotation = Quat::from_rotation_z(0.3);
    local.scale = Vec3::new(2.0, 1.5, 2.0);
    let rotated_slab = scene.spawn(None, local)?;
    scene.insert_component(
        rotated_slab,
        crate::CompositeCollider3D {
            parts: vec![box_part(
                [0.5, 0.0, 0.0],
                [1.0, 2.0, 1.0],
                Quat::from_rotation_x(0.4),
            )],
        },
    )?;
    let physics = Scene3dPhysics::build(&scene, 4)?;
    let parts = physics.static_composites[0].body.world_parts();
    let root_q = quat64(Quat::from_rotation_z(0.3));
    match parts[0] {
        CompositeWorldShape::Box(obb) => {
            assert_vec_close(
                obb.center,
                expected_center([0.0; 3], root_q, [1.0, 0.0, 0.0]),
                1e-6,
                "rotated-root static box centre",
            );
            assert_vec_close(
                obb.half_extents,
                [1.0, 1.5, 1.0],
                1e-6,
                "rotated-root static half extents",
            );
            let expected =
                physics::oriented_3d::quat_mul(root_q, quat64(Quat::from_rotation_x(0.4)));
            assert!(
                quat_angle_between(obb.rotation, expected) < 1e-4,
                "rotated-root static box orientation: {:?}",
                obb.rotation
            );
        }
        other => panic!("expected rotated-root static box, got {other:?}"),
    }
    Ok(())
}
