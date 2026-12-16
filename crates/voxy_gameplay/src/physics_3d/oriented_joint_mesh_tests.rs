//! Scene-level tests for oriented joints against static triangle meshes:
//! joint+mesh contacts, hinges/springs/welds on floors, slopes and walls,
//! CCD against thin meshes, checkpoint v9 and legacy joint layouts, moving
//! platforms, rebind/removal and determinism.
use super::*;
use crate::joints::{PhysicsJoint, PhysicsJointKind};
use physics::oriented_3d::quat_angle_between;
use serde_json::json;
use voxy_scene::ObjectId;

fn axis_angle(axis: [f32; 3], angle: f32) -> Quat {
    Quat::from_axis_angle(Vec3::from_array(axis).normalize(), angle)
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

fn wall_mesh(scene: &mut SceneGraph, center: [f32; 3], half: f32) -> NodeId {
    let owner = scene.spawn(None, body_transform_3d(center)).unwrap();
    scene
        .insert_component(
            owner,
            crate::TriangleMesh3D {
                triangles: vec![
                    [[0.0, -half, -half], [0.0, half, -half], [0.0, half, half]],
                    [[0.0, -half, -half], [0.0, half, half], [0.0, -half, half]],
                ],
            },
        )
        .unwrap();
    owner
}

fn degenerate_mesh(scene: &mut SceneGraph, center: [f32; 3]) -> NodeId {
    let owner = scene.spawn(None, body_transform_3d(center)).unwrap();
    scene
        .insert_component(
            owner,
            crate::TriangleMesh3D {
                triangles: vec![[[-1.0, 0.0, -1.0], [0.0, 0.0, -1.0], [1.0, 0.0, -1.0]]],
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

fn box_at(
    scene: &mut SceneGraph,
    center: [f32; 3],
    size: [f32; 3],
    rotation: Quat,
    mass: f32,
    friction: f32,
) -> NodeId {
    let mut local = body_transform_3d(center);
    local.rotation = rotation;
    let owner = scene.spawn(None, local).unwrap();
    scene
        .insert_component(
            owner,
            RigidBody3D {
                size,
                mass,
                restitution: 0.0,
                friction,
            },
        )
        .unwrap();
    owner
}

fn capsule_at(
    scene: &mut SceneGraph,
    center: [f32; 3],
    rotation: Quat,
    radius: f32,
    half_height: f32,
    mass: f32,
    friction: f32,
) -> NodeId {
    let mut local = body_transform_3d(center);
    local.rotation = rotation;
    let owner = scene.spawn(None, local).unwrap();
    scene
        .insert_component(
            owner,
            RigidCapsule3D {
                radius,
                half_height,
                mass,
                restitution: 0.0,
                friction,
            },
        )
        .unwrap();
    owner
}

fn sphere_at(scene: &mut SceneGraph, center: [f32; 3], radius: f32, mass: f32) -> NodeId {
    let owner = scene.spawn(None, body_transform_3d(center)).unwrap();
    scene
        .insert_component(
            owner,
            RigidSphere3D {
                radius,
                mass,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    owner
}

fn bar(
    scene: &mut SceneGraph,
    center: [f32; 3],
    rotation: Quat,
    mass: f32,
    friction: f32,
) -> NodeId {
    let mut local = body_transform_3d(center);
    local.rotation = rotation;
    let owner = scene.spawn(None, local).unwrap();
    scene
        .insert_component(
            owner,
            crate::RigidComposite3D {
                parts: vec![
                    crate::CompositePart3D {
                        center: [-0.5, 0.0, 0.0],
                        size: [1.0; 3],
                        ..Default::default()
                    },
                    crate::CompositePart3D {
                        center: [0.5, 0.0, 0.0],
                        size: [1.0; 3],
                        ..Default::default()
                    },
                ],
                mass,
                restitution: 0.0,
                friction,
            },
        )
        .unwrap();
    owner
}

#[allow(clippy::too_many_arguments)]
fn hinge(
    target: ObjectId,
    target_anchor: [f32; 3],
    local_anchor: [f32; 3],
    axis: [f32; 3],
    min_angle_rad: f32,
    max_angle_rad: f32,
    motor_target_velocity: f32,
    motor_max_torque: f32,
) -> PhysicsJoint {
    PhysicsJoint {
        target,
        target_anchor,
        local_anchor,
        kind: PhysicsJointKind::Hinge {
            axis,
            min_angle_rad,
            max_angle_rad,
            motor_target_velocity,
            motor_max_torque,
        },
    }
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
            stiffness: 80.0,
            damping: 8.0,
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

fn checkpoint_version<T: serde::Serialize>(value: &T) -> u64 {
    serde_json::to_value(value)
        .unwrap()
        .get("version")
        .and_then(serde_json::Value::as_u64)
        .expect("version field")
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_floor_supports_hinged_boxes_motor_limits_and_pendulum_swing()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. Hinged box resting on the mesh floor: pivot at (0, 1, 0), 0.5 m arm,
    // Z-axis hinge with limits +-0.5 and a motor. The floor contact, hinge
    // limit and motor all work in one mesh+joint step; v9 checkpoint.
    let mut scene = SceneGraph::new(5);
    let _floor = flat_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 10.0);
    let pivot = plain_target(&mut scene, [0.0, 1.0, 0.0], Quat::IDENTITY);
    let owner = box_at(
        &mut scene,
        [0.0, 0.5, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.7,
    );
    scene.insert_component(
        owner,
        hinge(
            ObjectId("pivot".into()),
            [0.0; 3],
            [0.0, 0.5, 0.0],
            [0.0, 0.0, 1.0],
            -0.5,
            0.5,
            0.8,
            2.0,
        ),
    )?;
    // 2. Pendulum on the mesh floor: 1 m arm from (4, 1.2, 0), Z hinge limits,
    // gravity; the box swings down onto the mesh floor and stays anchored.
    let pendulum_pivot = plain_target(&mut scene, [4.0, 1.2, 0.0], Quat::IDENTITY);
    let pendulum = box_at(
        &mut scene,
        [5.0, 1.2, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    scene.insert_component(
        pendulum,
        hinge(
            ObjectId("pendulum_pivot".into()),
            [0.0; 3],
            [-1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            -1.4,
            1.4,
            0.0,
            0.0,
        ),
    )?;
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "pivot" => Some(pivot),
        "pendulum_pivot" => Some(pendulum_pivot),
        _ => None,
    };
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 8, resolve)?;
    assert!(physics.use_oriented_step());
    assert!(physics.mesh_available());
    for _ in 0..180 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    }
    physics.validate_scene_positions(&scene)?;
    let (center, _, _) = physics.body_state(owner).unwrap();
    let (_, orientation) = physics.angular_state(owner).unwrap();
    assert!(
        center[1] > 0.35 && center[1] < 0.9,
        "hinged box should rest on the mesh floor: {center:?}"
    );
    let twist = quat_angle_between(orientation, [0.0, 0.0, 0.0, 1.0]);
    assert!(
        twist <= 0.55,
        "hinge limit must be enforced against the floor contact: twist={twist}"
    );
    let pivot_world = anchor_world(center, orientation, [0.0, 0.5, 0.0]);
    assert_vec_close(pivot_world, [0.0, 1.0, 0.0], 0.08, "hinged box pivot");
    let (pendulum_center, _, _) = physics.body_state(pendulum).unwrap();
    let (_, pendulum_orientation) = physics.angular_state(pendulum).unwrap();
    assert!(
        pendulum_center[1] > 0.35 && pendulum_center[1] < 1.1,
        "pendulum should be stopped by the mesh floor: {pendulum_center:?}"
    );
    let pendulum_twist = quat_angle_between(pendulum_orientation, [0.0, 0.0, 0.0, 1.0]);
    assert!(
        pendulum_twist <= 1.45,
        "pendulum limit exceeded: {pendulum_twist}"
    );
    let pendulum_anchor = anchor_world(pendulum_center, pendulum_orientation, [-1.0, 0.0, 0.0]);
    assert_vec_close(
        pendulum_anchor,
        [4.0, 1.2, 0.0],
        0.08,
        "pendulum hinge anchor",
    );
    let identify = |node: NodeId| match node {
        n if n == owner => Some(ObjectId("hinge_box".into())),
        n if n == pendulum => Some(ObjectId("pendulum".into())),
        _ => None,
    };
    let saved = physics.checkpoint(identify)?;
    assert_eq!(serde_json::to_value(&saved)?["version"], 9);
    // Round trip: restoring the v9 mesh+joint layout continues deterministically.
    let restore_resolve = |id: &ObjectId| match id.0.as_str() {
        "hinge_box" => Some(owner),
        "pendulum" => Some(pendulum),
        "pivot" => Some(pivot),
        "pendulum_pivot" => Some(pendulum_pivot),
        _ => None,
    };
    let mut restored = Scene3dPhysics::build_with_joints(&scene, 8, restore_resolve)?;
    restored.restore(&saved, restore_resolve)?;
    assert!(restored.use_oriented_step());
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
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_floor_welds_springs_composites_capsules_and_spheres()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = SceneGraph::new(9);
    let _floor = flat_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 12.0);
    // Welded box on the mesh floor whose top receives a free falling sphere.
    let weld_target = plain_target(&mut scene, [0.0, 3.0, 0.0], Quat::IDENTITY);
    let weld_box = box_at(
        &mut scene,
        [0.0, 0.7, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.7,
    );
    scene.insert_component(
        weld_box,
        weld(
            ObjectId("weld_target".into()),
            [0.0, -0.8, 0.0],
            [0.0, 0.5, 0.0],
            Quat::IDENTITY,
        ),
    )?;
    // Welded box is held with its top at y = 2.2 (anchor world [0, 2.2, 0]).
    let ball = sphere_at(&mut scene, [0.0, 2.8, 0.0], 0.4, 1.0);
    // Composite bar spring-held on the mesh floor.
    let composite_target = plain_target(&mut scene, [4.0, 2.0, 0.0], Quat::IDENTITY);
    let composite = bar(
        &mut scene,
        [4.0, 0.8, 0.0],
        axis_angle([1.0, 0.0, 0.0], 0.4),
        2.0,
        0.6,
    );
    scene.insert_component(
        composite,
        spring(ObjectId("composite_target".into()), [0.0; 3], [0.0; 3], 1.5),
    )?;
    // Capsule hinged above the mesh floor (Z hinge, limits) settles on it.
    let capsule_target = plain_target(&mut scene, [7.0, 1.4, 0.0], Quat::IDENTITY);
    let capsule = capsule_at(
        &mut scene,
        [7.0, 0.7, 0.0],
        axis_angle([1.0, 0.0, 0.0], 0.5),
        0.3,
        0.4,
        1.0,
        0.6,
    );
    scene.insert_component(
        capsule,
        hinge(
            ObjectId("capsule_target".into()),
            [0.0; 3],
            [0.0, 0.5, 0.0],
            [0.0, 0.0, 1.0],
            -0.8,
            0.8,
            0.0,
            0.0,
        ),
    )?;
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "weld_target" => Some(weld_target),
        "composite_target" => Some(composite_target),
        "capsule_target" => Some(capsule_target),
        _ => None,
    };
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 12, resolve)?;
    assert!(physics.use_oriented_step());
    for _ in 0..240 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 14)?;
    }
    physics.validate_scene_positions(&scene)?;
    // Weld keeps the box pose; the sphere rests on the welded box or the floor
    // but never tunnels.
    let (box_center, _, _) = physics.body_state(weld_box).unwrap();
    assert_vec_close(box_center, [0.0, 1.7, 0.0], 0.08, "welded box center");
    let (ball_center, _, _) = physics.sphere_state(ball).unwrap();
    assert!(
        ball_center[1] > 0.35,
        "sphere must not tunnel through the welded box/mesh floor: {ball_center:?}"
    );
    // Composite settles on the mesh floor under the spring.
    let (composite_root, _, _) = physics.composite_state(composite).unwrap();
    assert!(
        composite_root[1] > 0.35 && composite_root[1] < 1.0,
        "spring composite should rest on the mesh floor: {composite_root:?}"
    );
    for part in physics.groups[0]
        .oriented_body(&physics.bodies)?
        .world_parts()
    {
        let aabb = part.aabb();
        assert!(
            aabb.center[1] - aabb.half_extents[1] > -0.15,
            "composite part fell through the mesh floor: {:?}",
            aabb.center
        );
    }
    // Hinged capsule stays on its pivot and above the mesh floor.
    let (capsule_center, _, _) = physics.capsule_state(capsule).unwrap();
    let (_, capsule_orientation) = physics.angular_state(capsule).unwrap();
    let capsule_pivot = anchor_world(capsule_center, capsule_orientation, [0.0, 0.5, 0.0]);
    assert_vec_close(capsule_pivot, [7.0, 1.4, 0.0], 0.08, "capsule hinge anchor");
    assert!(
        capsule_center[1] > 0.35,
        "hinged capsule sank into the mesh floor: {capsule_center:?}"
    );
    let identify = |node: NodeId| match node {
        n if n == weld_box => Some(ObjectId("box".into())),
        n if n == composite => Some(ObjectId("frame".into())),
        n if n == capsule => Some(ObjectId("tube".into())),
        n if n == ball => Some(ObjectId("ball".into())),
        _ => None,
    };
    let wire = serde_json::to_value(physics.checkpoint(identify)?)?;
    assert_eq!(wire["version"], 9);
    assert_eq!(wire["composite_roots"].as_array().unwrap().len(), 1);
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_slope_spring_and_hinge_bodies_stay_on_surface() -> Result<(), Box<dyn std::error::Error>> {
    let angle = 0.3_f32;
    let rotation = Quat::from_rotation_z(angle);
    let (sin, cos) = (f64::from(angle.sin()), f64::from(angle.cos()));
    let normal = [-sin, cos, 0.0];
    let mut scene = SceneGraph::new(4);
    let _slope = flat_mesh(&mut scene, [0.0; 3], rotation, 10.0);
    // Marker one metre above the slope point (local x = 0), spring-held box.
    let marker = plain_target(
        &mut scene,
        [(normal[0]) as f32, (normal[1]) as f32, (normal[2]) as f32],
        Quat::IDENTITY,
    );
    let box_center = [
        (normal[0] * 0.62) as f32,
        (normal[1] * 0.62) as f32,
        (normal[2] * 0.62) as f32,
    ];
    let owner = box_at(&mut scene, box_center, [1.0; 3], rotation, 1.0, 0.7);
    scene.insert_component(
        owner,
        spring(ObjectId("marker".into()), [0.0; 3], [0.0; 3], 0.9),
    )?;
    // The authored slope rotation and rotated spring box require oriented
    // joint+mesh mode; the spring pulls the box onto the mesh slope.
    let resolve = |id: &ObjectId| (id.0 == "marker").then_some(marker);
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 4, resolve)?;
    assert!(physics.use_oriented_step());
    assert!(physics.mesh_available());
    for _ in 0..180 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 14)?;
    }
    physics.validate_scene_positions(&scene)?;
    let (center, _, _) = physics.body_state(owner).unwrap();
    // Height above the slope plane along the normal; the box must stay on or
    // very near the slope surface, not fall through or float away.
    let height = center[0] * normal[0] + center[1] * normal[1];
    assert!(
        height > 0.35 && height < 1.0,
        "spring box lost the mesh slope: center={center:?} height={height}"
    );
    let along = center[0] * cos + center[1] * sin;
    assert!(
        along.abs() < 3.0,
        "spring box slid off the mesh slope: center={center:?} along={along}"
    );
    let identify = |node: NodeId| (node == owner).then(|| ObjectId("box".into()));
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 9);
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_wall_ccd_blocks_fast_welded_pair_and_hinged_arm() -> Result<(), Box<dyn std::error::Error>>
{
    // Thin mesh wall at x = 0 (y, z in [-8, 8]).
    let mut scene = SceneGraph::new(5);
    let _wall = wall_mesh(&mut scene, [0.0; 3], 8.0);
    let target = box_at(
        &mut scene,
        [-2.0, 0.0, 0.0],
        [0.8; 3],
        axis_angle([1.0, 0.0, 0.0], 0.4),
        1.0,
        0.6,
    );
    let owner = box_at(
        &mut scene,
        [-1.0, 0.0, 0.0],
        [0.8; 3],
        axis_angle([1.0, 0.0, 0.0], 0.4),
        1.0,
        0.6,
    );
    // Anchors on facing faces: owner local [-0.4,0,0], target [0.4,0,0].
    scene.insert_component(
        owner,
        weld(
            ObjectId("target".into()),
            [0.4, 0.0, 0.0],
            [-0.4, 0.0, 0.0],
            Quat::IDENTITY,
        ),
    )?;
    let resolve = |id: &ObjectId| (id.0 == "target").then_some(target);
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 6, resolve)?;
    assert!(physics.use_oriented_step());
    assert!(physics.mesh_available());
    assert!(physics.set_linear_velocity(owner, [180.0, 0.0, 0.0])?);
    assert!(physics.set_linear_velocity(target, [180.0, 0.0, 0.0])?);
    physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 12)?;
    physics.validate_scene_positions(&scene)?;
    let (target_center, _, _) = physics.body_state(target).unwrap();
    let (owner_center, _, _) = physics.body_state(owner).unwrap();
    assert!(
        target_center[0] < 0.4 && owner_center[0] < 0.5,
        "fast welded pair tunneled through the mesh wall: target={target_center:?} owner={owner_center:?}"
    );
    assert!(
        target_center[0] > -8.0 && owner_center[0] > -8.0,
        "welded pair ended unbounded: target={target_center:?} owner={owner_center:?}"
    );
    let (_, target_orientation) = physics.angular_state(target).unwrap();
    let (_, owner_orientation) = physics.angular_state(owner).unwrap();
    assert!(
        quat_angle_between(owner_orientation, target_orientation) < 0.05,
        "weld orientation split by mesh wall impact"
    );
    let owner_anchor = anchor_world(owner_center, owner_orientation, [-0.4, 0.0, 0.0]);
    let target_anchor = anchor_world(target_center, target_orientation, [0.4, 0.0, 0.0]);
    assert_vec_close(
        owner_anchor,
        target_anchor,
        0.1,
        "welded anchors after mesh CCD",
    );
    let identify = |node: NodeId| match node {
        n if n == owner => Some(ObjectId("owner".into())),
        n if n == target => Some(ObjectId("target".into())),
        _ => None,
    };
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 9);

    // A fast spinning hinged arm whose pivot lies on the mesh wall: the
    // angular CCD bound includes the joint anchor arm, so the box cannot sweep
    // through the thin wall in one tick without an overlapping substep.
    let mut spin_scene = SceneGraph::new(4);
    let _spin_wall = wall_mesh(&mut spin_scene, [0.0; 3], 8.0);
    let spin_pivot = plain_target(&mut spin_scene, [0.0, 0.0, 0.0], Quat::IDENTITY);
    let spin_box = box_at(
        &mut spin_scene,
        [-0.5, 0.0, 0.0],
        [0.6; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    spin_scene.insert_component(
        spin_box,
        hinge(
            ObjectId("spin_pivot".into()),
            [0.0; 3],
            [0.5, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            -std::f32::consts::PI,
            std::f32::consts::PI,
            0.0,
            0.0,
        ),
    )?;
    let spin_resolve = |id: &ObjectId| (id.0 == "spin_pivot").then_some(spin_pivot);
    let mut spin = Scene3dPhysics::build_with_joints(&spin_scene, 4, spin_resolve)?;
    assert!(spin.use_oriented_step());
    // Drive the arm towards the wall at 30 rad/s (about 0.5 rad this tick).
    assert!(spin.apply_torque(spin_box, [0.0, 0.0, 1800.0], 1.0 / 60.0)?);
    spin.step(&mut spin_scene, [0.0; 3], 1.0 / 60.0, 12)?;
    spin.validate_scene_positions(&spin_scene)?;
    let (spin_center, _, _) = spin.body_state(spin_box).unwrap();
    let (_, spin_orientation) = spin.angular_state(spin_box).unwrap();
    assert!(
        spin_center.iter().all(|value| value.is_finite()),
        "spinning arm state must stay finite: {spin_center:?}"
    );
    assert!(
        spin_center[0] < 0.25,
        "spinning hinged arm swept through the thin mesh wall: {spin_center:?}"
    );
    let spin_anchor = anchor_world(spin_center, spin_orientation, [0.5, 0.0, 0.0]);
    assert_vec_close(spin_anchor, [0.0, 0.0, 0.0], 0.2, "spinning hinge anchor");
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_joint_moving_platform_follows_oriented_pose_without_legacy_fallback()
-> Result<(), Box<dyn std::error::Error>> {
    // A hinge with limits/motor on a moving kinematic platform: the oriented
    // joint scene is not legacy-representable, so a moving-support tick runs
    // the oriented joint+mesh solver with a moving world anchor carrying the
    // platform anchor velocity and frame angular velocity (position and
    // velocity follow continuously), keeping hinge limits/motor and mesh
    // contacts active.
    let mut scene = SceneGraph::new(4);
    let _floor = flat_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 10.0);
    let platform = scene
        .spawn(None, body_transform_3d([0.0, 2.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            platform,
            crate::BoxCollider {
                half_extents: [0.5, 0.25, 0.5],
            },
        )
        .unwrap();
    scene
        .insert_component(
            platform,
            crate::KinematicBody {
                velocity_m_s: [0.6, 0.0, 0.0],
            },
        )
        .unwrap();
    let owner = box_at(
        &mut scene,
        [0.0, 1.5, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    scene.insert_component(
        owner,
        hinge(
            ObjectId("platform".into()),
            [0.0; 3],
            [0.0, 0.5, 0.0],
            [0.0, 0.0, 1.0],
            -0.5,
            0.5,
            1.0,
            4.0,
        ),
    )?;
    let resolve = |id: &ObjectId| (id.0 == "platform").then_some(platform);
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 6, resolve)?;
    assert!(physics.use_oriented_step());
    assert!(physics.mesh_available());
    let dt = 1.0 / 60.0;
    // Stationary default platform motion: no moving support.
    let still = crate::PlatformMotion::default();
    assert!(!physics.has_moving_support(&scene, Some(&still))?);

    // Move the platform for 24 ticks: every moving-support tick runs the
    // oriented joint+mesh solver with the hinge pivot on the platform's current
    // pose and the motor/limits active.
    let mut last_dx = 0.0_f32;
    for tick in 0..24 {
        let motion = crate::step_kinematic_bodies(&mut scene, None, dt)?;
        let dx = scene.local(platform)?.translation.x;
        assert!(
            (dx - 0.6 * dt as f32 * (tick + 1) as f32).abs() < 2e-3,
            "kinematic platform should move by 0.6*dt per tick: tick={tick} dx={dx}"
        );
        assert!(physics.has_moving_support(&scene, Some(&motion))?);
        assert!(
            !physics.legacy_safe_for_moving_support(&scene)?,
            "hinge limits/motor must not use the legacy moving-support fallback"
        );
        physics.step_with_platform(&mut scene, [0.0, -9.81, 0.0], dt, 12, Some(&motion))?;
        last_dx = dx;
    }
    physics.validate_scene_positions(&scene)?;
    let (center, velocity, _) = physics.body_state(owner).unwrap();
    let (_, orientation) = physics.angular_state(owner).unwrap();
    let pivot_world = anchor_world(center, orientation, [0.0, 0.5, 0.0]);
    assert_vec_close(
        pivot_world,
        [f64::from(last_dx), 2.0, 0.0],
        0.1,
        "hinge pivot follows the moved platform pose",
    );
    // The motor/limit are simulated on the moving ticks (not dropped by a
    // legacy fallback): the box has rotated within its +-0.5 limit and stays
    // on its 0.5 m arm from the pivot.
    let twist = quat_angle_between(orientation, [0.0, 0.0, 0.0, 1.0]);
    assert!(
        twist > 0.1 && twist <= 0.55,
        "hinge motor/limit must stay active on moving-support ticks: twist={twist}"
    );
    // Position follows the platform pose plus the rotated arm, and the owner
    // inherits the moving anchor's velocity (platform x velocity plus the
    // rotational arm rate) through the oriented joint velocity constraint.
    let expected_center_x = f64::from(last_dx) + 0.5 * twist.sin();
    assert!(
        (center[0] - expected_center_x).abs() < 0.12,
        "oriented joint tick should track the moved pivot plus rotated arm: center={center:?} expected_x={expected_center_x} velocity={velocity:?}"
    );
    assert!(
        velocity[0] > 0.35 && velocity[0] < 1.3,
        "oriented joint tick should inherit the platform velocity: velocity={velocity:?}"
    );
    let arm = ((center[0] - pivot_world[0]).powi(2)
        + (center[1] - pivot_world[1]).powi(2)
        + (center[2] - pivot_world[2]).powi(2))
    .sqrt();
    assert!(
        (arm - 0.5).abs() < 0.08,
        "hinged box left its arm: arm={arm}"
    );
    assert!(
        center[1] > 0.5 && center[1] < 2.1,
        "owner left bounds: {center:?}"
    );
    let identify = |node: NodeId| (node == owner).then(|| ObjectId("box".into()));
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 9);

    // Stopping the platform returns to a stationary oriented joint tick; the
    // weld/hinge anchor stays on the platform pose and the limit holds.
    let mut kinematic = *scene
        .component::<crate::KinematicBody>(platform)?
        .ok_or("missing kinematic body")?;
    kinematic.velocity_m_s = [0.0; 3];
    scene.insert_component(platform, kinematic)?;
    let rest_motion = crate::step_kinematic_bodies(&mut scene, None, dt)?;
    assert!(!physics.has_moving_support(&scene, Some(&rest_motion))?);
    physics.step_with_platform(&mut scene, [0.0, -9.81, 0.0], dt, 12, Some(&rest_motion))?;
    physics.validate_scene_positions(&scene)?;
    let (center, _, _) = physics.body_state(owner).unwrap();
    let (_, orientation) = physics.angular_state(owner).unwrap();
    let pivot_world = anchor_world(center, orientation, [0.0, 0.5, 0.0]);
    assert_vec_close(
        pivot_world,
        [f64::from(last_dx), 2.0, 0.0],
        0.1,
        "stationary oriented hinge pivot",
    );
    let twist = quat_angle_between(orientation, [0.0, 0.0, 0.0, 1.0]);
    assert!(
        twist <= 0.55,
        "hinge limit exceeded after stopping: {twist}"
    );
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_joint_rebind_removal_deactivation_mesh_switch_and_determinism()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = SceneGraph::new(7);
    let mesh = flat_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 10.0);
    let pivot = plain_target(&mut scene, [0.0, 1.0, 0.0], Quat::IDENTITY);
    let box_owner = box_at(
        &mut scene,
        [0.0, 0.5, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    let hinge_joint = hinge(
        ObjectId("pivot".into()),
        [0.0; 3],
        [0.0, 0.5, 0.0],
        [0.0, 0.0, 1.0],
        -0.5,
        0.5,
        0.8,
        2.0,
    );
    scene.insert_component(box_owner, hinge_joint.clone())?;
    let spring_target = plain_target(&mut scene, [4.0, 2.0, 0.0], Quat::IDENTITY);
    let composite = bar(
        &mut scene,
        [4.0, 0.8, 0.0],
        axis_angle([1.0, 0.0, 0.0], 0.4),
        2.0,
        0.6,
    );
    scene.insert_component(
        composite,
        spring(ObjectId("spring_target".into()), [0.0; 3], [0.0; 3], 1.5),
    )?;
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "pivot" => Some(pivot),
        "spring_target" => Some(spring_target),
        _ => None,
    };
    let identify = |node: NodeId| match node {
        n if n == box_owner => Some(ObjectId("box".into())),
        n if n == composite => Some(ObjectId("frame".into())),
        _ => None,
    };
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 8, resolve)?;
    assert!(physics.use_oriented_step());
    for _ in 0..60 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    }
    physics.validate_scene_positions(&scene)?;
    assert_eq!(physics.joint_count(), 2);
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 9);

    // Remove the hinge joint: the spring joint remains, so the scene stays on
    // the oriented joint+mesh path (v9).
    scene.remove_component::<PhysicsJoint>(box_owner)?;
    crate::synchronize_rigid_bodies(&scene, None, Some(&mut physics), resolve)?;
    assert_eq!(physics.joint_count(), 1);
    assert!(physics.use_oriented_step());
    physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    physics.validate_scene_positions(&scene)?;
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 9);

    // Remove the remaining joint: mesh-only oriented path (v7).
    scene.remove_component::<PhysicsJoint>(composite)?;
    crate::synchronize_rigid_bodies(&scene, None, Some(&mut physics), resolve)?;
    assert_eq!(physics.joint_count(), 0);
    assert!(physics.use_oriented_step());
    physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    physics.validate_scene_positions(&scene)?;
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 7);

    // Re-add the hinge joint: oriented joint+mesh mode returns (v9).
    scene.insert_component(box_owner, hinge_joint.clone())?;
    crate::synchronize_rigid_bodies(&scene, None, Some(&mut physics), resolve)?;
    assert_eq!(physics.joint_count(), 1);
    assert!(physics.use_oriented_step());
    for _ in 0..30 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    }
    physics.validate_scene_positions(&scene)?;
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 9);

    // Remove the mesh: the same joint scene switches to the mesh-free oriented
    // joint path (v8); re-adding the mesh returns to joint+mesh (v9).
    scene.remove_component::<crate::TriangleMesh3D>(mesh)?;
    crate::synchronize_rigid_bodies(&scene, None, Some(&mut physics), resolve)?;
    assert!(!physics.mesh_available());
    assert!(physics.use_oriented_step());
    for _ in 0..30 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    }
    physics.validate_scene_positions(&scene)?;
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 8);
    let _mesh = flat_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 10.0);
    crate::synchronize_rigid_bodies(&scene, None, Some(&mut physics), resolve)?;
    assert!(physics.mesh_available());
    assert!(physics.use_oriented_step());
    for _ in 0..30 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    }
    physics.validate_scene_positions(&scene)?;
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 9);

    // Deactivating the hinge target skips the joint; the box falls onto the
    // mesh floor. Reactivating restores the hinge.
    let before = physics.body_state(box_owner).unwrap();
    scene.set_active(pivot, false)?;
    crate::synchronize_rigid_bodies(&scene, None, Some(&mut physics), resolve)?;
    for _ in 0..30 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    }
    let after = physics.body_state(box_owner).unwrap();
    assert!(
        after.0[1] < before.0[1] + 0.4 && after.0[1] > 0.3,
        "unjointed box should land on the mesh floor: before={:?} after={:?}",
        before.0,
        after.0
    );
    physics.validate_scene_positions(&scene)?;
    scene.set_active(pivot, true)?;
    crate::synchronize_rigid_bodies(&scene, None, Some(&mut physics), resolve)?;
    for _ in 0..30 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    }
    physics.validate_scene_positions(&scene)?;
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 9);

    // Determinism: two identical runs produce identical checkpoints.
    let run = || -> Result<Scene3dPhysicsCheckpoint, Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(5);
        let _floor = flat_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 10.0);
        let pivot = plain_target(&mut scene, [0.0, 1.0, 0.0], Quat::IDENTITY);
        let box_owner = box_at(
            &mut scene,
            [0.0, 0.5, 0.0],
            [1.0; 3],
            Quat::IDENTITY,
            1.0,
            0.6,
        );
        scene.insert_component(
            box_owner,
            hinge(
                ObjectId("pivot".into()),
                [0.0; 3],
                [0.0, 0.5, 0.0],
                [0.0, 0.0, 1.0],
                -0.6,
                0.6,
                0.9,
                2.5,
            ),
        )?;
        let spring_target = plain_target(&mut scene, [3.0, 2.0, 0.0], Quat::IDENTITY);
        let composite = bar(
            &mut scene,
            [3.0, 0.8, 0.0],
            axis_angle([1.0, 0.0, 0.0], 0.4),
            2.0,
            0.6,
        );
        scene.insert_component(
            composite,
            spring(ObjectId("spring_target".into()), [0.0; 3], [0.0; 3], 1.5),
        )?;
        let resolve = |id: &ObjectId| match id.0.as_str() {
            "pivot" => Some(pivot),
            "spring_target" => Some(spring_target),
            _ => None,
        };
        let mut physics = Scene3dPhysics::build_with_joints(&scene, 8, resolve)?;
        for _ in 0..120 {
            physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
        }
        let identify = |node: NodeId| match node {
            n if n == box_owner => Some(ObjectId("box".into())),
            n if n == composite => Some(ObjectId("frame".into())),
            _ => None,
        };
        Ok(physics.checkpoint(identify)?)
    };
    let first = run()?;
    assert_eq!(checkpoint_version(&first), 9);
    assert_eq!(first, run()?);
    Ok(())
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

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_joint_checkpoint_v9_tamper_legacy_saves_and_layout_gates()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. Oriented joint+mesh scene: floor mesh, limited/motor hinge box,
    // spring composite bar, limited capsule hinge, free sphere.
    let mut scene = SceneGraph::new(8);
    let _floor = flat_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 10.0);
    let pivot = plain_target(&mut scene, [0.0, 1.0, 0.0], Quat::IDENTITY);
    let box_owner = box_at(
        &mut scene,
        [0.0, 0.5, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    scene.insert_component(
        box_owner,
        hinge(
            ObjectId("pivot".into()),
            [0.0; 3],
            [0.0, 0.5, 0.0],
            [0.0, 0.0, 1.0],
            -0.5,
            0.5,
            1.0,
            4.0,
        ),
    )?;
    let spring_target = plain_target(&mut scene, [4.0, 2.0, 0.0], Quat::IDENTITY);
    let composite = bar(
        &mut scene,
        [4.0, 0.8, 0.0],
        axis_angle([1.0, 0.0, 0.0], 0.4),
        2.0,
        0.6,
    );
    scene.insert_component(
        composite,
        spring(ObjectId("spring_target".into()), [0.0; 3], [0.0; 3], 1.5),
    )?;
    let capsule_target = plain_target(&mut scene, [7.0, 1.4, 0.0], Quat::IDENTITY);
    let capsule = capsule_at(
        &mut scene,
        [7.0, 0.7, 0.0],
        axis_angle([1.0, 0.0, 0.0], 0.5),
        0.3,
        0.4,
        1.0,
        0.6,
    );
    scene.insert_component(
        capsule,
        hinge(
            ObjectId("capsule_target".into()),
            [0.0; 3],
            [0.0, 0.5, 0.0],
            [0.0, 0.0, 1.0],
            -0.8,
            0.8,
            0.0,
            0.0,
        ),
    )?;
    let ball = sphere_at(&mut scene, [10.0, 1.0, 0.0], 0.4, 1.0);
    let target_resolve = |id: &ObjectId| match id.0.as_str() {
        "pivot" => Some(pivot),
        "spring_target" => Some(spring_target),
        "capsule_target" => Some(capsule_target),
        _ => None,
    };
    let identify = |node: NodeId| match node {
        n if n == box_owner => Some(ObjectId("box".into())),
        n if n == composite => Some(ObjectId("frame".into())),
        n if n == capsule => Some(ObjectId("tube".into())),
        n if n == ball => Some(ObjectId("ball".into())),
        _ => None,
    };
    let restore_resolve = |id: &ObjectId| match id.0.as_str() {
        "box" => Some(box_owner),
        "frame" => Some(composite),
        "tube" => Some(capsule),
        "ball" => Some(ball),
        "pivot" => Some(pivot),
        "spring_target" => Some(spring_target),
        "capsule_target" => Some(capsule_target),
        _ => None,
    };
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 10, target_resolve)?;
    assert!(physics.use_oriented_step());
    for _ in 0..90 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    }
    physics.validate_scene_positions(&scene)?;
    let saved = physics.checkpoint(identify)?;
    let wire = serde_json::to_value(&saved)?;
    assert_eq!(wire["version"], 9);
    assert_eq!(wire["composite_roots"].as_array().unwrap().len(), 1);
    assert_eq!(wire["composite_roots"][0]["owner"], "frame");
    for (family, owner) in [
        ("bodies", "box"),
        ("bodies", "frame"),
        ("capsules", "tube"),
        ("spheres", "ball"),
    ] {
        let mut probe = wire.clone();
        let record = wire_record_mut(&mut probe, family, owner);
        assert!(
            record["parts"][0].get("angular_velocity").is_some()
                && record["parts"][0].get("orientation").is_some(),
            "v9 record {family}/{owner} must carry angular state"
        );
    }
    let mut restored = Scene3dPhysics::build_with_joints(&scene, 10, target_resolve)?;
    restored.restore(&saved, restore_resolve)?;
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

    // Tampering is rejected atomically: failed restores leave the live state
    // equal to the current checkpoint.
    let reject = |restored: &mut Scene3dPhysics, bad: serde_json::Value, what: &str| {
        let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
        let error = restored.restore(&parsed, restore_resolve).unwrap_err();
        eprintln!("reject {what}: {error}");
        assert!(
            restored.checkpoint(identify).unwrap() == current,
            "{what}: failed restore mutated state"
        );
    };
    // v10 (extended composite layout) on a scene without extended parts.
    let mut bad = wire.clone();
    bad["version"] = 10.into();
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
    let error = restored.restore(&parsed, restore_resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("rigid body checkpoint layout mismatch"),
        "v10 on non-extended mesh+joint scene: {error}"
    );
    // Unsupported future version.
    let mut bad = wire.clone();
    bad["version"] = 11.into();
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
    let error = restored.restore(&parsed, restore_resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("unsupported rigid body checkpoint version"),
        "v11 future: {error}"
    );
    // v8 (mesh-free joint layout) on a mesh+joint scene.
    let mut bad = wire.clone();
    bad["version"] = 8.into();
    reject(&mut restored, bad, "v8 on mesh+joint scene");
    let mut bad = wire.clone();
    bad["version"] = 8.into();
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
    let error = restored.restore(&parsed, restore_resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("oriented joint checkpoint requires an oriented joint scene"),
        "v8 layout reason: {error}"
    );
    // v7 (jointless mesh layout) on a mesh+joint scene.
    let mut bad = wire.clone();
    bad["version"] = 7.into();
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
    let error = restored.restore(&parsed, restore_resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("oriented triangle-mesh checkpoint requires an oriented mesh scene"),
        "v7 layout reason: {error}"
    );
    // v6 on a mesh+joint scene.
    let mut bad = wire.clone();
    bad["version"] = 6.into();
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
    let error = restored.restore(&parsed, restore_resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("rigid body checkpoint layout mismatch"),
        "v6 layout reason: {error}"
    );
    // Missing angular state in any family.
    for (family, owner) in [
        ("bodies", "box"),
        ("bodies", "frame"),
        ("capsules", "tube"),
        ("spheres", "ball"),
    ] {
        let mut bad = wire.clone();
        let part = &mut wire_record_mut(&mut bad, family, owner)["parts"]
            .as_array_mut()
            .unwrap()[0];
        part.as_object_mut().unwrap().remove("angular_velocity");
        part.as_object_mut().unwrap().remove("orientation");
        reject(
            &mut restored,
            bad,
            &format!("missing angular {family}/{owner}"),
        );
    }
    // Non-finite angular value.
    let mut bad = wire.clone();
    wire_record_mut(&mut bad, "bodies", "box")["parts"][0]["orientation"][0] =
        json!(f64::NAN.to_bits());
    reject(&mut restored, bad, "non-finite orientation");
    // Composite root tampering.
    let mut bad = wire.clone();
    bad["composite_roots"].as_array_mut().unwrap().clear();
    reject(&mut restored, bad, "missing composite root");
    let mut bad = wire.clone();
    bad["composite_roots"][0]["root"][0] = json!(3.0_f64.to_bits());
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
    let error = restored.restore(&parsed, restore_resolve).unwrap_err();
    eprintln!("reject root inconsistent: {error}");
    assert!(
        restored.checkpoint(identify).unwrap() == current,
        "root tamper mutated state"
    );
    let mut bad = wire.clone();
    bad["composite_roots"][0]["owner"] = "box".into();
    reject(&mut restored, bad, "composite root on non-composite owner");

    // v9 layout gates on the wrong scene shapes.
    let mut mesh_free_scene = SceneGraph::new(4);
    let mf_pivot = plain_target(&mut mesh_free_scene, [0.0, 1.0, 0.0], Quat::IDENTITY);
    let mf_box = box_at(
        &mut mesh_free_scene,
        [0.0, 0.5, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    mesh_free_scene.insert_component(
        mf_box,
        hinge(
            ObjectId("pivot".into()),
            [0.0; 3],
            [0.0, 0.5, 0.0],
            [0.0, 0.0, 1.0],
            -0.5,
            0.5,
            0.0,
            0.0,
        ),
    )?;
    let mf_resolve = |id: &ObjectId| (id.0 == "pivot").then_some(mf_pivot);
    let mut mesh_free = Scene3dPhysics::build_with_joints(&mesh_free_scene, 4, mf_resolve)?;
    assert!(!mesh_free.mesh_available());
    assert!(mesh_free.use_oriented_step());
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(wire.clone())?;
    let mf_owner_resolve = |id: &ObjectId| match id.0.as_str() {
        "pivot" => Some(mf_pivot),
        "box" => Some(mf_box),
        _ => None,
    };
    let error = mesh_free.restore(&parsed, mf_owner_resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("oriented joint mesh checkpoint requires an oriented joint+mesh scene"),
        "v9 on mesh-free joint scene: {error}"
    );
    let mut jointless_scene = SceneGraph::new(4);
    let _jointless_mesh = flat_mesh(&mut jointless_scene, [0.0; 3], Quat::IDENTITY, 10.0);
    let jointless_box = box_at(
        &mut jointless_scene,
        [0.0, 3.0, 0.0],
        [1.0; 3],
        axis_angle([0.0, 0.0, 1.0], 0.4),
        1.0,
        0.6,
    );
    let mut jointless = Scene3dPhysics::build(&jointless_scene, 4)?;
    let jl_owner_resolve = |id: &ObjectId| (id.0 == "box").then_some(jointless_box);
    let error = jointless.restore(&parsed, jl_owner_resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("oriented joint mesh checkpoint requires an oriented joint+mesh scene"),
        "v9 on jointless mesh scene: {error}"
    );

    // 2. v1-v5 legacy joint saves of mesh+joint scenes restore legacy and stay
    // idempotent. Identity/rest mesh+joint scenes still produce the legacy v2
    // layout on a valid mesh.
    let make_identity_legacy_scene =
        || -> Result<(SceneGraph, NodeId, NodeId), Box<dyn std::error::Error>> {
            let mut scene = SceneGraph::new(5);
            let _mesh = flat_mesh(&mut scene, [100.0, 0.0, 0.0], Quat::IDENTITY, 2.0);
            let _ground = static_box_at(
                &mut scene,
                [0.0, -0.5, 0.0],
                [20.0, 1.0, 20.0],
                Quat::IDENTITY,
            );
            let anchor = static_box_at(&mut scene, [0.0, 4.0, 0.0], [0.5; 3], Quat::IDENTITY);
            let dummy = box_at(
                &mut scene,
                [0.0, 0.5, 0.0],
                [1.0; 3],
                Quat::IDENTITY,
                1.0,
                0.6,
            );
            scene.insert_component(
                dummy,
                spring(ObjectId("anchor".into()), [0.0; 3], [0.0; 3], 2.0),
            )?;
            Ok((scene, anchor, dummy))
        };
    let (mut identity_scene, identity_anchor, identity_dummy) = make_identity_legacy_scene()?;
    let identity_resolve = |id: &ObjectId| (id.0 == "anchor").then_some(identity_anchor);
    let mut identity_physics =
        Scene3dPhysics::build_with_joints(&identity_scene, 6, identity_resolve)?;
    assert!(identity_physics.mesh_available());
    assert!(!identity_physics.use_oriented_step());
    for _ in 0..40 {
        identity_physics.step(&mut identity_scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)?;
    }
    let identity_identify =
        |node: NodeId| (node == identity_dummy).then(|| ObjectId("dummy".into()));
    let identity_saved = identity_physics.checkpoint(identity_identify)?;
    assert_eq!(serde_json::to_value(&identity_saved)?["version"], 2);
    let identity_restore_resolve = |id: &ObjectId| match id.0.as_str() {
        "anchor" => Some(identity_anchor),
        "dummy" => Some(identity_dummy),
        _ => None,
    };
    let mut identity_restored =
        Scene3dPhysics::build_with_joints(&identity_scene, 6, identity_resolve)?;
    identity_restored.restore(&identity_saved, identity_restore_resolve)?;
    assert!(!identity_restored.use_oriented_step());
    identity_restored.validate_scene_positions(&identity_scene)?;
    assert_eq!(
        identity_restored.checkpoint(identity_identify)?,
        identity_saved
    );
    for _ in 0..20 {
        identity_physics.step(&mut identity_scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)?;
        identity_restored.step(&mut identity_scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)?;
    }
    assert_eq!(
        identity_physics.checkpoint(identity_identify)?,
        identity_restored.checkpoint(identity_identify)?
    );

    // Old v5 mesh+joint saves (rotated unqueued box/capsule + spring joint)
    // were produced while all mesh+joint scenes ran legacy. Reproduce that wire
    // on an unconvertible-mesh scene, then restore it into the same transforms
    // with a valid mesh: the restore stays legacy (v5), idempotent, continues
    // like the wire scene, and can later enter oriented joint+mesh mode (v9).
    let make_v5_scene = |mesh_valid: bool| -> Result<
        (SceneGraph, NodeId, NodeId, NodeId, NodeId, NodeId),
        Box<dyn std::error::Error>,
    > {
        let mut scene = SceneGraph::new(9);
        let _mesh = if mesh_valid {
            flat_mesh(&mut scene, [100.0, 0.0, 0.0], Quat::IDENTITY, 2.0)
        } else {
            degenerate_mesh(&mut scene, [100.0, 0.0, 0.0])
        };
        let _ground = static_box_at(
            &mut scene,
            [0.0, -0.5, 0.0],
            [20.0, 1.0, 20.0],
            Quat::IDENTITY,
        );
        let anchor = static_box_at(&mut scene, [0.0, 4.0, 0.0], [0.5; 3], Quat::IDENTITY);
        let dummy = box_at(
            &mut scene,
            [0.0, 2.0, 0.0],
            [0.5; 3],
            Quat::IDENTITY,
            1.0,
            0.6,
        );
        scene.insert_component(
            dummy,
            spring(ObjectId("anchor".into()), [0.0; 3], [0.0; 3], 2.0),
        )?;
        let composite = bar(&mut scene, [0.0, 0.5, 0.0], Quat::IDENTITY, 2.0, 0.6);
        let box_owner = box_at(
            &mut scene,
            [3.0, 2.0, 0.0],
            [1.0; 3],
            axis_angle([0.0, 0.0, 1.0], 0.5),
            1.0,
            0.6,
        );
        let capsule = capsule_at(
            &mut scene,
            [6.0, 2.0, 0.0],
            axis_angle([0.0, 0.0, 1.0], 1.0),
            0.3,
            0.5,
            1.0,
            0.6,
        );
        Ok((scene, anchor, dummy, composite, box_owner, capsule))
    };
    let (mut wire_scene, wire_anchor, wire_dummy, wire_composite, wire_box, wire_capsule) =
        make_v5_scene(false)?;
    let wire_resolve = |id: &ObjectId| (id.0 == "anchor").then_some(wire_anchor);
    let mut wire_physics = Scene3dPhysics::build_with_joints(&wire_scene, 10, wire_resolve)?;
    assert!(!wire_physics.mesh_available());
    assert!(!wire_physics.use_oriented_step());
    let wire_identify = |node: NodeId| match node {
        n if n == wire_composite => Some(ObjectId("frame".into())),
        n if n == wire_box => Some(ObjectId("box".into())),
        n if n == wire_capsule => Some(ObjectId("tube".into())),
        n if n == wire_dummy => Some(ObjectId("dummy".into())),
        _ => None,
    };
    let v5_saved = wire_physics.checkpoint(wire_identify)?;
    let v5_wire = serde_json::to_value(&v5_saved)?;
    assert_eq!(v5_wire["version"], 5);
    assert!(v5_wire.get("composite_roots").is_none());

    let (
        mut restore_scene,
        restore_anchor,
        restore_dummy,
        restore_composite,
        restore_box,
        restore_capsule,
    ) = make_v5_scene(true)?;
    let restore_target_resolve = |id: &ObjectId| (id.0 == "anchor").then_some(restore_anchor);
    let restore_owner_resolve = |id: &ObjectId| match id.0.as_str() {
        "anchor" => Some(restore_anchor),
        "frame" => Some(restore_composite),
        "box" => Some(restore_box),
        "tube" => Some(restore_capsule),
        "dummy" => Some(restore_dummy),
        _ => None,
    };
    let restore_identify = |node: NodeId| match node {
        n if n == restore_composite => Some(ObjectId("frame".into())),
        n if n == restore_box => Some(ObjectId("box".into())),
        n if n == restore_capsule => Some(ObjectId("tube".into())),
        n if n == restore_dummy => Some(ObjectId("dummy".into())),
        _ => None,
    };
    let mut restore_physics =
        Scene3dPhysics::build_with_joints(&restore_scene, 10, restore_target_resolve)?;
    // The valid-mesh counterpart starts in oriented joint+mesh mode (authored
    // rotated state), then a legacy v5 wire switches it to the legacy layout.
    assert!(restore_physics.mesh_available());
    assert!(restore_physics.use_oriented_step());
    restore_physics.restore(&v5_saved, restore_owner_resolve)?;
    assert!(!restore_physics.use_oriented_step());
    restore_physics.validate_scene_positions(&restore_scene)?;
    let restored_v5 = restore_physics.checkpoint(restore_identify)?;
    assert_eq!(serde_json::to_value(&restored_v5)?["version"], 5);
    assert_eq!(restored_v5, v5_saved);
    for _ in 0..30 {
        wire_physics.step(&mut wire_scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)?;
        restore_physics.step(&mut restore_scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)?;
    }
    assert_eq!(
        restore_physics.checkpoint(restore_identify)?,
        wire_physics.checkpoint(wire_identify)?
    );
    restore_physics.validate_scene_positions(&restore_scene)?;
    // An angular command leaves the legacy joint layout and enters oriented
    // joint+mesh mode (v9), now simulating exact rotations on a valid mesh.
    assert!(restore_physics.apply_torque(restore_box, [0.0, 0.0, 1.0], 0.2)?);
    for _ in 0..10 {
        restore_physics.step(&mut restore_scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 10)?;
    }
    restore_physics.validate_scene_positions(&restore_scene)?;
    assert_eq!(
        serde_json::to_value(restore_physics.checkpoint(restore_identify)?)?["version"],
        9
    );

    // 3. Historical legacy joint saves restore on the legacy layout even when
    // the current scene's joints carry oriented features (the documented
    // migration route): restoring a v2 wire into a valid-mesh scene with a
    // limited Z hinge stays legacy (v2, hinge not simulated), validates and can
    // then be upgraded to oriented joint+mesh (v9) by an angular command.
    let mut legacy_scene = SceneGraph::new(5);
    // Unconvertible mesh so this historical wire scene builds legacy.
    let _legacy_mesh = degenerate_mesh(&mut legacy_scene, [100.0, 0.0, 0.0]);
    let _legacy_floor = static_box_at(
        &mut legacy_scene,
        [0.0, -0.5, 0.0],
        [20.0, 1.0, 20.0],
        Quat::IDENTITY,
    );
    let _legacy_anchor =
        static_box_at(&mut legacy_scene, [0.0, 4.0, 0.0], [0.5; 3], Quat::IDENTITY);
    let legacy_dummy = box_at(
        &mut legacy_scene,
        [0.0, 2.0, 0.0],
        [0.5; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    legacy_scene.insert_component(
        legacy_dummy,
        spring(ObjectId("anchor".into()), [0.0; 3], [0.0, 2.0, 0.0], 2.0),
    )?;
    let legacy_resolve = |id: &ObjectId| (id.0 == "anchor").then_some(_legacy_anchor);
    let legacy_physics = Scene3dPhysics::build_with_joints(&legacy_scene, 6, legacy_resolve)?;
    assert!(!legacy_physics.use_oriented_step());
    let legacy_saved = legacy_physics
        .checkpoint(|node| (node == legacy_dummy).then(|| ObjectId("dummy".into())))?;
    let legacy_wire = serde_json::to_value(&legacy_saved)?;
    assert_eq!(legacy_wire["version"], 2);

    let mut feature_scene = SceneGraph::new(6);
    let _mesh = flat_mesh(&mut feature_scene, [0.0; 3], Quat::IDENTITY, 10.0);
    let _feature_floor = static_box_at(
        &mut feature_scene,
        [0.0, -0.5, 0.0],
        [20.0, 1.0, 20.0],
        Quat::IDENTITY,
    );
    let feature_anchor = static_box_at(
        &mut feature_scene,
        [0.0, 4.0, 0.0],
        [0.5; 3],
        Quat::IDENTITY,
    );
    let feature_dummy = box_at(
        &mut feature_scene,
        [0.0, 2.0, 0.0],
        [0.5; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    feature_scene.insert_component(
        feature_dummy,
        hinge(
            ObjectId("anchor".into()),
            [0.0; 3],
            [0.0, 2.0, 0.0],
            [0.0, 0.0, 1.0],
            -0.5,
            0.5,
            0.0,
            0.0,
        ),
    )?;
    let feature_resolve = |id: &ObjectId| (id.0 == "anchor").then_some(feature_anchor);
    let feature_owner_resolve = |id: &ObjectId| match id.0.as_str() {
        "anchor" => Some(feature_anchor),
        "dummy" => Some(feature_dummy),
        _ => None,
    };
    let feature_identify = |node: NodeId| (node == feature_dummy).then(|| ObjectId("dummy".into()));
    let mut feature_physics =
        Scene3dPhysics::build_with_joints(&feature_scene, 6, feature_resolve)?;
    assert!(feature_physics.use_oriented_step());
    assert_eq!(
        checkpoint_version(&feature_physics.checkpoint(feature_identify)?),
        9
    );
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(legacy_wire.clone())?;
    feature_physics.restore(&parsed, feature_owner_resolve)?;
    assert!(
        !feature_physics.use_oriented_step(),
        "historical legacy wire restores on the legacy layout"
    );
    feature_physics.validate_scene_positions(&feature_scene)?;
    let migrated = feature_physics.checkpoint(feature_identify)?;
    assert_eq!(serde_json::to_value(&migrated)?["version"], 2);
    assert_eq!(migrated, legacy_saved);
    // Legacy continuation ignores the hinge (point-locked) but stays valid.
    for _ in 0..20 {
        feature_physics.step(&mut feature_scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)?;
    }
    feature_physics.validate_scene_positions(&feature_scene)?;
    assert_eq!(
        checkpoint_version(&feature_physics.checkpoint(feature_identify)?),
        2
    );
    // An angular command upgrades the restored legacy scene to oriented
    // joint+mesh (v9): the limited Z hinge is now simulated. Keep driving the
    // hinge with torque so the +-0.5 angular limit is exercised.
    assert!(feature_physics.apply_torque(feature_dummy, [0.0, 0.0, 8.0], 1.0 / 60.0)?);
    for _ in 0..90 {
        assert!(feature_physics.apply_torque(feature_dummy, [0.0, 0.0, 8.0], 1.0 / 60.0)?);
        feature_physics.step(&mut feature_scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    }
    feature_physics.validate_scene_positions(&feature_scene)?;
    let (center, _, _) = feature_physics.body_state(feature_dummy).unwrap();
    let (_, orientation) = feature_physics.angular_state(feature_dummy).unwrap();
    let twist = quat_angle_between(orientation, [0.0, 0.0, 0.0, 1.0]);
    assert!(
        twist > 0.3 && twist <= 0.55,
        "upgraded mesh+joint hinge should reach and hold its +-0.5 limit: twist={twist}"
    );
    let anchor = anchor_world(center, orientation, [0.0, 2.0, 0.0]);
    assert_vec_close(anchor, [0.0, 4.0, 0.0], 0.08, "upgraded hinge anchor");
    assert_eq!(
        checkpoint_version(&feature_physics.checkpoint(feature_identify)?),
        9
    );
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_joint_moving_platform_does_not_degrade_oriented_state_and_keeps_legacy_safe_fallback()
-> Result<(), Box<dyn std::error::Error>> {
    // P2 regression on a mesh+joint scene: a valid mesh, a moving kinematic
    // platform, an axis-aligned welded owner, and an unrelated tilted bystander
    // box. The scene is oriented only through the bystander, which must not be
    // degraded by a legacy moving-support tick: it falls flat onto the mesh
    // floor at y ~ 0.5 instead of freezing at 0.6785.
    let mut scene = SceneGraph::new(5);
    let _floor = flat_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 10.0);
    let platform = scene
        .spawn(None, body_transform_3d([0.0, 2.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            platform,
            crate::BoxCollider {
                half_extents: [0.5, 0.25, 0.5],
            },
        )
        .unwrap();
    scene
        .insert_component(
            platform,
            crate::KinematicBody {
                velocity_m_s: [0.6, 0.0, 0.0],
            },
        )
        .unwrap();
    let owner = box_at(
        &mut scene,
        [0.0, 1.5, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    scene.insert_component(
        owner,
        weld(
            ObjectId("platform".into()),
            [0.0; 3],
            [0.0, 0.5, 0.0],
            Quat::IDENTITY,
        ),
    )?;
    let bystander = box_at(
        &mut scene,
        [5.0, 2.0, 0.0],
        [1.0; 3],
        axis_angle([0.0, 0.0, 1.0], 0.5),
        1.0,
        0.6,
    );
    let resolve = |id: &ObjectId| (id.0 == "platform").then_some(platform);
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 6, resolve)?;
    assert!(physics.use_oriented_step());
    assert!(physics.mesh_available());
    assert!(
        !physics.legacy_safe_for_moving_support(&scene)?,
        "a rotated bystander must keep the oriented joint+mesh tick"
    );
    let dt = 1.0 / 60.0;
    let mut last_dx = 0.0_f32;
    for _ in 0..90 {
        let motion = crate::step_kinematic_bodies(&mut scene, None, dt)?;
        let dx = scene.local(platform)?.translation.x;
        assert!(physics.has_moving_support(&scene, Some(&motion))?);
        assert!(!physics.legacy_safe_for_moving_support(&scene)?);
        physics.step_with_platform(&mut scene, [0.0, -9.81, 0.0], dt, 12, Some(&motion))?;
        last_dx = dx;
    }
    physics.validate_scene_positions(&scene)?;
    let (center, velocity, _) = physics.body_state(owner).unwrap();
    assert_vec_close(
        center,
        [f64::from(last_dx), 1.5, 0.0],
        0.06,
        "welded owner follows the platform pose",
    );
    assert!(
        (velocity[0] - 0.6).abs() < 0.15,
        "oriented moving tick must inherit the platform velocity: velocity={velocity:?}"
    );
    let (bystander_center, bystander_velocity, _) = physics.body_state(bystander).unwrap();
    let (_, bystander_orientation) = physics.angular_state(bystander).unwrap();
    let bystander_angle = quat_angle_between(bystander_orientation, [0.0, 0.0, 0.0, 1.0]);
    assert!(
        bystander_center[1] > 0.42 && bystander_center[1] < 0.6,
        "tilted bystander was degraded (legacy AABB rest 0.6785): center={bystander_center:?}"
    );
    assert!(
        bystander_angle < 0.2,
        "bystander orientation stayed frozen at the authored 0.5 rad: angle={bystander_angle}"
    );
    assert!(
        bystander_velocity[1].abs() < 0.1,
        "bystander should rest on the mesh floor: velocity={bystander_velocity:?}"
    );
    let identify = |node: NodeId| match node {
        n if n == owner => Some(ObjectId("box".into())),
        n if n == bystander => Some(ObjectId("bystander".into())),
        _ => None,
    };
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 9);

    // Legacy-safe fallback on a mesh+joint scene: with no oriented bystanders
    // (sticky oriented mode via a torque that is then reset), the moving tick
    // falls back to the legacy link solver and carries the platform velocity;
    // stationary ticks use oriented joints and hold the weld.
    let mut scene = SceneGraph::new(4);
    let _floor = flat_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 10.0);
    let platform = scene
        .spawn(None, body_transform_3d([0.0, 2.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            platform,
            crate::BoxCollider {
                half_extents: [0.5, 0.25, 0.5],
            },
        )
        .unwrap();
    scene
        .insert_component(
            platform,
            crate::KinematicBody {
                velocity_m_s: [0.6, 0.0, 0.0],
            },
        )
        .unwrap();
    let owner = box_at(
        &mut scene,
        [0.0, 1.5, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    scene.insert_component(
        owner,
        weld(
            ObjectId("platform".into()),
            [0.0; 3],
            [0.0, 0.5, 0.0],
            Quat::IDENTITY,
        ),
    )?;
    let resolve = |id: &ObjectId| (id.0 == "platform").then_some(platform);
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 6, resolve)?;
    assert!(!physics.use_oriented_step());
    assert!(physics.legacy_safe_for_moving_support(&scene)?);
    assert!(physics.apply_torque(owner, [0.0, 0.0, 1.0], dt)?);
    assert!(physics.set_angular_velocity(owner, [0.0; 3])?);
    assert!(physics.use_oriented_step());
    assert!(physics.legacy_safe_for_moving_support(&scene)?);
    let motion = crate::step_kinematic_bodies(&mut scene, None, dt)?;
    let dx = scene.local(platform)?.translation.x;
    assert!(physics.has_moving_support(&scene, Some(&motion))?);
    physics.step_with_platform(&mut scene, [0.0, -9.81, 0.0], dt, 12, Some(&motion))?;
    physics.validate_scene_positions(&scene)?;
    let (center, velocity, _) = physics.body_state(owner).unwrap();
    assert_vec_close(
        center,
        [f64::from(dx), 1.5, 0.0],
        0.05,
        "legacy-fallback welded owner",
    );
    assert!(
        (velocity[0] - 0.6).abs() < 0.15,
        "legacy fallback should carry the platform velocity: velocity={velocity:?}"
    );
    let identify = |node: NodeId| (node == owner).then(|| ObjectId("box".into()));
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 9);
    let mut kinematic = *scene
        .component::<crate::KinematicBody>(platform)?
        .ok_or("missing kinematic body")?;
    kinematic.velocity_m_s = [0.0; 3];
    scene.insert_component(platform, kinematic)?;
    let rest_motion = crate::step_kinematic_bodies(&mut scene, None, dt)?;
    assert!(!physics.has_moving_support(&scene, Some(&rest_motion))?);
    physics.step_with_platform(&mut scene, [0.0, -9.81, 0.0], dt, 12, Some(&rest_motion))?;
    physics.validate_scene_positions(&scene)?;
    let (center, velocity, _) = physics.body_state(owner).unwrap();
    assert_vec_close(
        center,
        [f64::from(dx), 1.5, 0.0],
        0.05,
        "stationary welded owner",
    );
    assert!(
        velocity[0].abs() < 0.1,
        "stationary oriented tick must not inherit the platform velocity: velocity={velocity:?}"
    );
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_moving_platform_oriented_capsule_hinge_inherits_velocity_and_tracks_pivot()
-> Result<(), Box<dyn std::error::Error>> {
    // A tilted capsule hinged at its centre to a moving kinematic platform in
    // a mesh scene: the oriented joint+mesh path carries the platform anchor
    // velocity into the hinge, so the capsule tracks the moving pivot and
    // inherits the platform velocity without falling through the mesh floor.
    let mut scene = SceneGraph::new(4);
    let _floor = flat_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 10.0);
    let platform = scene
        .spawn(None, body_transform_3d([0.0, 2.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            platform,
            crate::BoxCollider {
                half_extents: [0.5, 0.25, 0.5],
            },
        )
        .unwrap();
    scene
        .insert_component(
            platform,
            crate::KinematicBody {
                velocity_m_s: [0.6, 0.0, 0.0],
            },
        )
        .unwrap();
    let owner = capsule_at(
        &mut scene,
        [0.0, 1.2, 0.0],
        axis_angle([1.0, 0.0, 0.0], 0.35),
        0.25,
        0.4,
        1.0,
        0.6,
    );
    scene.insert_component(
        owner,
        hinge(
            ObjectId("platform".into()),
            [0.0, -0.8, 0.0],
            [0.0; 3],
            [0.0, 0.0, 1.0],
            -0.4,
            0.4,
            0.0,
            0.0,
        ),
    )?;
    let resolve = |id: &ObjectId| (id.0 == "platform").then_some(platform);
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 6, resolve)?;
    assert!(physics.use_oriented_step());
    assert!(physics.mesh_available());
    let dt = 1.0 / 60.0;
    let mut last_dx = 0.0_f32;
    for _ in 0..90 {
        let motion = crate::step_kinematic_bodies(&mut scene, None, dt)?;
        assert!(physics.has_moving_support(&scene, Some(&motion))?);
        assert!(!physics.legacy_safe_for_moving_support(&scene)?);
        physics.step_with_platform(&mut scene, [0.0, -9.81, 0.0], dt, 12, Some(&motion))?;
        last_dx = scene.local(platform)?.translation.x;
    }
    physics.validate_scene_positions(&scene)?;
    let (center, velocity, _) = physics.capsule_state(owner).unwrap();
    let (_, orientation) = physics.angular_state(owner).unwrap();
    let pivot = anchor_world(center, orientation, [0.0; 3]);
    assert_vec_close(
        pivot,
        [f64::from(last_dx), 1.2, 0.0],
        0.06,
        "capsule hinge pivot tracks moving platform",
    );
    assert!(
        (velocity[0] - 0.6).abs() < 0.2,
        "hinged capsule inherits platform velocity: {velocity:?}"
    );
    assert!(
        center[1] > 0.7,
        "capsule should stay above the mesh floor: {center:?}"
    );
    let identify = |node: NodeId| (node == owner).then(|| ObjectId("capsule".into()));
    // Joint + mesh + moving platform keeps the v9 joint+mesh layout.
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 9);
    Ok(())
}

#[test]
fn mesh_joint_body_sleeps_roundtrips_v9_checkpoint_and_wakes()
-> Result<(), Box<dyn std::error::Error>> {
    let dt = 1.0 / 60.0;
    let mut scene = SceneGraph::new(6);
    let _floor = flat_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 10.0);
    let pivot = plain_target(&mut scene, [0.0, 1.0, 0.0], Quat::IDENTITY);
    let owner = box_at(
        &mut scene,
        [0.0, 0.5, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.7,
    );
    scene.insert_component(
        owner,
        hinge(
            ObjectId("pivot".into()),
            [0.0; 3],
            [0.0, 0.5, 0.0],
            [0.0, 0.0, 1.0],
            -0.5,
            0.5,
            0.0,
            0.0,
        ),
    )?;
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "pivot" => Some(pivot),
        "owner" => Some(owner),
        _ => None,
    };
    let identify = |node: NodeId| (node == owner).then_some(ObjectId("owner".into()));
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 6, resolve)?;
    assert!(physics.use_oriented_step());
    for _ in 0..60 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], dt, 12)?;
    }
    physics.validate_scene_positions(&scene)?;
    assert_eq!(
        physics.is_sleeping(owner),
        Some(true),
        "hinged box resting on the mesh floor should sleep"
    );
    let saved = physics.checkpoint(identify)?;
    assert_eq!(checkpoint_version(&saved), 9);
    let wire = serde_json::to_value(&saved)?;
    let record = wire["bodies"]
        .as_array()
        .expect("bodies")
        .iter()
        .find(|record| record["owner"] == "owner")
        .expect("owner checkpoint record");
    assert!(
        record["parts"]
            .as_array()
            .expect("parts")
            .iter()
            .all(|part| part["sleeping"] == true),
        "v9 mesh joint checkpoint must carry sleeping=true: {record}"
    );
    let mut restored = Scene3dPhysics::build_with_joints(&scene, 8, resolve)?;
    restored.restore(&saved, resolve)?;
    assert_eq!(restored.is_sleeping(owner), Some(true));
    assert_eq!(
        restored.body_state(owner).unwrap(),
        physics.body_state(owner).unwrap()
    );
    for _ in 0..20 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], dt, 12)?;
        restored.step(&mut scene, [0.0, -9.81, 0.0], dt, 12)?;
        assert_eq!(
            physics.checkpoint(identify)?,
            restored.checkpoint(identify)?
        );
    }
    // An impulse wakes the mesh-supported jointed body; it responds (moves or
    // stays awake) instead of remaining frozen at the saved pose. The floor
    // hinge may absorb the swing and put it back to sleep at a new rest pose.
    restored.restore(&saved, resolve)?;
    let resting = restored.body_state(owner).unwrap();
    restored.apply_impulse_at_point(owner, [2.0, 0.0, 0.0], [0.0, 0.0, 0.0])?;
    assert_eq!(restored.is_sleeping(owner), Some(false));
    restored.step(&mut scene, [0.0, -9.81, 0.0], dt, 12)?;
    let after = restored.body_state(owner).unwrap();
    assert!(
        after != resting || restored.is_sleeping(owner) == Some(false),
        "impulse-woken mesh jointed body must respond: before={resting:?} after={after:?}"
    );
    restored.validate_scene_positions(&scene)?;
    Ok(())
}
