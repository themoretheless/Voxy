//! Scene-level tests for oriented joints: distance springs, welds, hinges with
//! limits and motors, chains and composite/capsule/sphere links, contacts, CCD,
//! checkpoint v8, legacy joint saves, owner validation and rebind/removal.
use super::*;
use crate::joints::{PhysicsJoint, PhysicsJointKind};
use physics::oriented_3d::{quat_angle_between, quat_mul, quat_rotate};
use serde_json::json;
use voxy_scene::ObjectId;

fn axis_angle(axis: [f32; 3], angle: f32) -> Quat {
    Quat::from_axis_angle(Vec3::from_array(axis).normalize(), angle)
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

fn static_box_scaled_at(
    scene: &mut SceneGraph,
    center: [f32; 3],
    size: [f32; 3],
    rotation: Quat,
    scale: [f32; 3],
) -> NodeId {
    let mut local = body_transform_3d(center);
    local.rotation = rotation;
    local.scale = Vec3::from_array(scale);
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

#[allow(clippy::too_many_arguments)]
fn box_scaled_at(
    scene: &mut SceneGraph,
    center: [f32; 3],
    size: [f32; 3],
    rotation: Quat,
    scale: [f32; 3],
    mass: f32,
    friction: f32,
) -> NodeId {
    let mut local = body_transform_3d(center);
    local.rotation = rotation;
    local.scale = Vec3::from_array(scale);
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

fn out_of_plane_composite(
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
                        center: [-0.2, 0.0, 0.0],
                        size: [0.5; 3],
                        ..Default::default()
                    },
                    crate::CompositePart3D {
                        center: [0.6, 0.0, 0.0],
                        size: [0.5; 3],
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

fn anchor_world(center: [f64; 3], orientation: [f64; 4], local: [f64; 3]) -> [f64; 3] {
    let rotated = quat_rotate(orientation, local);
    std::array::from_fn(|axis| center[axis] + rotated[axis])
}

fn kinematic_platform(
    scene: &mut SceneGraph,
    center: [f32; 3],
    rotation: Quat,
    velocity: [f64; 3],
) -> NodeId {
    let mut local = body_transform_3d(center);
    local.rotation = rotation;
    let platform = scene.spawn(None, local).unwrap();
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
                velocity_m_s: velocity,
            },
        )
        .unwrap();
    platform
}

fn solid_box_inertia_z(mass: f64, half: [f64; 3]) -> f64 {
    mass / 3.0 * (half[0] * half[0] + half[1] * half[1])
}

fn assert_vec_close(actual: [f64; 3], expected: [f64; 3], tolerance: f64, what: &str) {
    for axis in 0..3 {
        assert!(
            (actual[axis] - expected[axis]).abs() <= tolerance,
            "{what}[{axis}]: actual={actual:?} expected={expected:?}"
        );
    }
}

fn assert_distance(a: [f64; 3], b: [f64; 3], expected: f64, tolerance: f64, what: &str) {
    let distance = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
    assert!(
        (distance - expected).abs() <= tolerance,
        "{what}: distance={distance} expected={expected} a={a:?} b={b:?}"
    );
}

fn quat_close(actual: [f64; 4], expected: [f64; 4], tolerance: f64, what: &str) {
    assert!(
        quat_angle_between(actual, expected) <= tolerance,
        "{what}: actual={actual:?} expected={expected:?}"
    );
}

fn unit_from_rotation(rotation: Quat) -> [f64; 4] {
    rotation.normalize().to_array().map(f64::from)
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
fn oriented_distance_spring_holds_rest_length_and_off_center_anchors()
-> Result<(), Box<dyn std::error::Error>> {
    // Body-body spring between a rotated box and a rotated capsule with
    // off-centre anchors; zero gravity. The spring pulls the anchor distance to
    // its rest length and couples linear/angular motion through the off-centre
    // attachments.
    let mut scene = SceneGraph::new(4);
    let anchor = plain_target(&mut scene, [0.0, 0.0, 0.0], Quat::IDENTITY);
    let a = box_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        [0.8, 0.6, 0.8],
        axis_angle([0.0, 0.0, 1.0], 0.4),
        1.0,
        0.6,
    );
    let b = capsule_at(
        &mut scene,
        [3.0, 0.0, 0.0],
        axis_angle([1.0, 0.0, 0.0], 0.5),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let c = box_at(
        &mut scene,
        [-3.0, 0.0, 0.0],
        [0.6; 3],
        axis_angle([0.0, 1.0, 0.0], 0.3),
        1.0,
        0.6,
    );
    scene.insert_component(
        a,
        spring(ObjectId("b".into()), [0.0, 0.5, 0.0], [0.4, 0.0, 0.0], 1.5),
    )?;
    scene.insert_component(
        b,
        spring(
            ObjectId("anchor".into()),
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            2.0,
        ),
    )?;
    scene.insert_component(
        c,
        spring(
            ObjectId("anchor".into()),
            [2.0, 0.0, 0.0],
            [0.3, 0.0, 0.0],
            1.2,
        ),
    )?;
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "anchor" => Some(anchor),
        "b" => Some(b),
        _ => None,
    };
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 8, resolve)?;
    assert!(physics.use_oriented_step());
    assert!(physics.angular_state(a).is_some());
    let start_b = physics.capsule_state(b).unwrap().0;
    let start_c = physics.body_state(c).unwrap().0;
    for _ in 0..240 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 12)?;
    }
    physics.validate_scene_positions(&scene)?;
    // A-B anchor distance equals the rest length.
    let (a_center, _, _) = physics.body_state(a).unwrap();
    let (_, a_orientation) = physics.angular_state(a).unwrap();
    let a_anchor = anchor_world(a_center, a_orientation, [0.4, 0.0, 0.0]);
    let (b_center, _, _) = physics.capsule_state(b).unwrap();
    let (_, b_orientation) = physics.angular_state(b).unwrap();
    let b_anchor = anchor_world(b_center, b_orientation, [0.0, 0.5, 0.0]);
    assert_distance(a_anchor, b_anchor, 1.5, 0.12, "A-B spring anchor distance");
    // B-anchor distance is the rest length 2.
    let b_origin = anchor_world(b_center, b_orientation, [0.0; 3]);
    assert_distance(b_origin, [0.0; 3], 2.0, 0.12, "B-anchor spring distance");
    // C's off-centre anchor is held at 1.2 from the target anchor [2, 0, 0].
    let (c_center, _, _) = physics.body_state(c).unwrap();
    let (_, c_orientation) = physics.angular_state(c).unwrap();
    let c_anchor = anchor_world(c_center, c_orientation, [0.3, 0.0, 0.0]);
    assert_distance(
        c_anchor,
        [2.0, 0.0, 0.0],
        1.2,
        0.12,
        "C-anchor spring distance",
    );
    // Off-centre spring forces couple into rotation: at least one body's
    // orientation changed from its authored pose and centres moved.
    assert!(
        quat_angle_between(
            a_orientation,
            unit_from_rotation(axis_angle([0.0, 0.0, 1.0], 0.4))
        ) > 1e-3
            || quat_angle_between(
                c_orientation,
                unit_from_rotation(axis_angle([0.0, 1.0, 0.0], 0.3)),
            ) > 1e-3,
        "off-centre springs must produce angular response"
    );
    assert!(
        (b_center[0] - start_b[0]).abs() > 0.1 || (c_center[1] - start_c[1]).abs() > 0.1,
        "springs must move bodies"
    );
    let identify = |node: NodeId| match node {
        n if n == a => Some(ObjectId("a".into())),
        n if n == b => Some(ObjectId("b".into())),
        n if n == c => Some(ObjectId("c".into())),
        _ => None,
    };
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 8);
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn oriented_weld_holds_relative_pose_for_box_capsule_sphere_and_composite()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = SceneGraph::new(8);
    // Target marker rotated Z 0.3; owner box authored rotated X 0.5. The weld
    // must align owner_world = target_world * relative_rotation and bring the
    // off-centre anchors together.
    let target_rotation = axis_angle([0.0, 0.0, 1.0], 0.3);
    let target = plain_target(&mut scene, [0.0, 3.0, 0.0], target_rotation);
    let owner_rotation = axis_angle([1.0, 0.0, 0.0], 0.5);
    let relative = target_rotation.inverse() * owner_rotation;
    let owner = box_at(
        &mut scene,
        [2.0, 1.0, 0.0],
        [1.0; 3],
        owner_rotation,
        1.0,
        0.6,
    );
    // Anchor at target local [0, -0.6, 0]; owner local [0.5, 0, 0].
    let desired = unit_from_rotation(target_rotation * relative);
    let target_anchor_world = anchor_world(
        [0.0, 3.0, 0.0],
        unit_from_rotation(target_rotation),
        [0.0, -0.6, 0.0],
    );
    let expected_owner_center = anchor_world(target_anchor_world, desired, [-0.5, 0.0, 0.0]);
    scene.insert_component(
        owner,
        weld(
            ObjectId("target".into()),
            [0.0, -0.6, 0.0],
            [0.5, 0.0, 0.0],
            relative,
        ),
    )?;

    // Composite (asymmetric COM) welded to a rotated marker at an off-centre
    // root-frame anchor: the root pose must satisfy the weld while the COM
    // offset stays handled by the solver.
    let composite_target = plain_target(
        &mut scene,
        [6.0, 2.0, 0.0],
        axis_angle([0.0, 1.0, 0.0], 0.4),
    );
    let composite_rotation = axis_angle([0.0, 0.0, 1.0], 0.3);
    let composite_relative = axis_angle([0.0, 1.0, 0.0], 0.4).inverse() * composite_rotation;
    let composite =
        out_of_plane_composite(&mut scene, [5.0, 1.0, 0.0], composite_rotation, 2.0, 0.6);
    let composite_target_anchor = anchor_world(
        [6.0, 2.0, 0.0],
        unit_from_rotation(axis_angle([0.0, 1.0, 0.0], 0.4)),
        [0.0, -0.5, 0.0],
    );
    let expected_composite_root = anchor_world(
        composite_target_anchor,
        unit_from_rotation(composite_rotation),
        [-0.6, 0.0, 0.0],
    );
    scene.insert_component(
        composite,
        weld(
            ObjectId("composite_target".into()),
            [0.0, -0.5, 0.0],
            [0.6, 0.0, 0.0],
            composite_relative,
        ),
    )?;

    // Capsule welded to a sphere: body-body weld with both orientation frames
    // and anchors off-centre.
    let capsule = capsule_at(
        &mut scene,
        [3.0, 1.0, 3.0],
        axis_angle([0.0, 0.0, 1.0], 0.6),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let capsule_world_rotation = axis_angle([0.0, 0.0, 1.0], 0.6);
    let capsule_anchor = anchor_world(
        [3.0, 1.0, 3.0],
        unit_from_rotation(capsule_world_rotation),
        [0.0, 0.5, 0.0],
    );
    // Owner capsule local anchor is the capsule top; the target sphere anchor is
    // the sphere centre placed at that point, so the weld holds the sphere
    // centre on the capsule top while preserving the relative rotation.
    let sphere_world_rotation = axis_angle([0.0, 0.0, 1.0], 0.2);
    let capsule_relative = sphere_world_rotation.inverse() * capsule_world_rotation;
    let sphere = sphere_at(
        &mut scene,
        [
            capsule_anchor[0] as f32,
            capsule_anchor[1] as f32,
            capsule_anchor[2] as f32,
        ],
        0.4,
        1.0,
    );
    let expected_sphere_center = capsule_anchor;
    scene.insert_component(
        capsule,
        weld(
            ObjectId("sphere".into()),
            [0.0; 3],
            [0.0, 0.5, 0.0],
            capsule_relative,
        ),
    )?;

    let resolve = |id: &ObjectId| match id.0.as_str() {
        "target" => Some(target),
        "composite_target" => Some(composite_target),
        "sphere" => Some(sphere),
        _ => None,
    };
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 8, resolve)?;
    assert!(physics.use_oriented_step());
    for _ in 0..30 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 12)?;
    }
    physics.validate_scene_positions(&scene)?;
    let (owner_center, _, _) = physics.body_state(owner).unwrap();
    assert_vec_close(
        owner_center,
        expected_owner_center,
        0.03,
        "weld owner center",
    );
    let (_, owner_orientation) = physics.angular_state(owner).unwrap();
    quat_close(owner_orientation, desired, 0.02, "weld owner orientation");
    let owner_anchor = anchor_world(owner_center, owner_orientation, [0.5, 0.0, 0.0]);
    assert_vec_close(owner_anchor, target_anchor_world, 0.03, "owner anchor");

    let (composite_root, _, _) = physics.composite_state(composite).unwrap();
    assert_vec_close(
        composite_root,
        expected_composite_root,
        0.04,
        "welded composite root",
    );
    let (_, composite_orientation) = physics.angular_state(composite).unwrap();
    quat_close(
        composite_orientation,
        unit_from_rotation(composite_rotation),
        0.02,
        "welded composite orientation",
    );

    let (sphere_center, _, _) = physics.sphere_state(sphere).unwrap();
    let (_, sphere_orientation) = physics.angular_state(sphere).unwrap();
    quat_close(
        sphere_orientation,
        unit_from_rotation(sphere_world_rotation),
        0.02,
        "welded sphere orientation",
    );
    assert_vec_close(
        sphere_center,
        expected_sphere_center,
        0.04,
        "welded sphere center",
    );
    let (capsule_center, _, _) = physics.capsule_state(capsule).unwrap();
    let (_, capsule_orientation) = physics.angular_state(capsule).unwrap();
    quat_close(
        capsule_orientation,
        unit_from_rotation(capsule_world_rotation),
        0.02,
        "welded capsule orientation",
    );
    let capsule_anchor_after = anchor_world(capsule_center, capsule_orientation, [0.0, 0.5, 0.0]);
    assert_vec_close(
        capsule_anchor_after,
        sphere_center,
        0.03,
        "capsule anchor on the sphere centre",
    );
    Ok(())
}

#[test]
fn oriented_hinge_limits_clamp_swing_and_hold_the_anchor() -> Result<(), Box<dyn std::error::Error>>
{
    let mut scene = SceneGraph::new(4);
    let anchor = plain_target(&mut scene, [0.0, 0.0, 0.0], Quat::IDENTITY);
    // Box hangs from the origin, top-centre anchor at the origin.
    let owner = box_at(
        &mut scene,
        [0.0, -1.0, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    scene.insert_component(
        owner,
        hinge(
            ObjectId("anchor".into()),
            [0.0; 3],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            -0.4,
            0.4,
            0.0,
            0.0,
        ),
    )?;
    // A second box starts outside its hinge limits (authored twist 1.2 rad):
    // projection must clamp it to the +0.4 limit.
    let clamped_target = plain_target(&mut scene, [4.0, 0.0, 0.0], Quat::IDENTITY);
    let authored_twist = 1.2_f32;
    let pivot = [4.0, 0.0, 0.0];
    let arm = 1.0_f32;
    let rotated_down = quat_rotate(
        unit_from_rotation(axis_angle([0.0, 0.0, 1.0], authored_twist)),
        [0.0, -arm as f64, 0.0],
    );
    let clamped_start = [
        pivot[0] - rotated_down[0] as f32,
        pivot[1] - rotated_down[1] as f32,
        pivot[2] - rotated_down[2] as f32,
    ];
    let clamped = box_at(
        &mut scene,
        clamped_start,
        [1.0; 3],
        axis_angle([0.0, 0.0, 1.0], authored_twist),
        1.0,
        0.6,
    );
    scene.insert_component(
        clamped,
        hinge(
            ObjectId("clamped_target".into()),
            [0.0; 3],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            -0.4,
            0.4,
            0.0,
            0.0,
        ),
    )?;
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "anchor" => Some(anchor),
        "clamped_target" => Some(clamped_target),
        _ => None,
    };
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 6, resolve)?;
    assert!(physics.use_oriented_step());
    // Drive the hanging box into its +limit.
    assert!(physics.set_angular_velocity(owner, [0.0, 0.0, 3.0])?);
    for _ in 0..90 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 12)?;
    }
    physics.validate_scene_positions(&scene)?;
    let (center, _, _) = physics.body_state(owner).unwrap();
    let (_, orientation) = physics.angular_state(owner).unwrap();
    let twist = quat_angle_between(orientation, unit_from_rotation(Quat::IDENTITY));
    assert!(
        twist <= 0.42,
        "applied spin must stay inside the hinge limit: twist={twist} orientation={orientation:?}"
    );
    assert!(
        twist > 0.2,
        "applied spin should reach near the limit: twist={twist}"
    );
    let top = anchor_world(center, orientation, [0.0, 1.0, 0.0]);
    assert_vec_close(top, [0.0; 3], 0.05, "hinge anchor");
    let arm = (center[0] * center[0] + center[1] * center[1] + center[2] * center[2]).sqrt();
    assert!(
        (arm - 1.0).abs() < 0.08,
        "box must stay on its 1 m arm: {center:?}"
    );
    // The out-of-limits box is clamped to +0.4 and its anchor stays at the
    // pivot.
    let (clamped_center, _, _) = physics.body_state(clamped).unwrap();
    let (_, clamped_orientation) = physics.angular_state(clamped).unwrap();
    let clamped_twist = quat_angle_between(clamped_orientation, unit_from_rotation(Quat::IDENTITY));
    assert!(
        (clamped_twist - 0.4).abs() < 0.03,
        "hinge limit projection should clamp authored twist 1.2 to 0.4: {clamped_twist}"
    );
    let clamped_top = anchor_world(clamped_center, clamped_orientation, [0.0, 1.0, 0.0]);
    assert_vec_close(clamped_top, [4.0, 0.0, 0.0], 0.05, "clamped hinge anchor");
    Ok(())
}

#[test]
fn oriented_hinge_pendulum_swings_under_gravity() -> Result<(), Box<dyn std::error::Error>> {
    let mut scene = SceneGraph::new(2);
    let anchor = plain_target(&mut scene, [0.0, 0.0, 0.0], Quat::IDENTITY);
    // Horizontal pendulum: centre at +X 1 m, pivot 1 m to its left.
    let owner = box_at(
        &mut scene,
        [1.0, 0.0, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    scene.insert_component(
        owner,
        hinge(
            ObjectId("anchor".into()),
            [0.0; 3],
            [-1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            -2.0,
            2.0,
            0.0,
            0.0,
        ),
    )?;
    let mut physics =
        Scene3dPhysics::build_with_joints(&scene, 4, |id| (id.0 == "anchor").then_some(anchor))?;
    assert!(physics.use_oriented_step());
    for _ in 0..90 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    }
    physics.validate_scene_positions(&scene)?;
    let (center, _, _) = physics.body_state(owner).unwrap();
    assert!(
        center[1] < -0.35,
        "pendulum should swing down under gravity: {center:?}"
    );
    assert!(
        ((center[0] * center[0] + center[1] * center[1]).sqrt() - 1.0).abs() < 0.1,
        "pendulum must stay on its 1 m arm: {center:?}"
    );
    let (omega, orientation) = physics.angular_state(owner).unwrap();
    assert!(
        omega[2].abs() > 0.3,
        "pendulum should still be swinging: omega={omega:?}"
    );
    let twist = quat_angle_between(orientation, unit_from_rotation(Quat::IDENTITY));
    assert!(
        twist <= 2.02,
        "pendulum swing exceeded hinge limits: twist={twist}"
    );
    let anchor_point = anchor_world(center, orientation, [-1.0, 0.0, 0.0]);
    assert_vec_close(anchor_point, [0.0; 3], 0.06, "pendulum hinge anchor");
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn oriented_hinge_motor_drives_and_respects_torque_cap() -> Result<(), Box<dyn std::error::Error>> {
    let make = |target_velocity: f32,
                max_torque: f32|
     -> Result<
        (SceneGraph, NodeId, NodeId, Scene3dPhysics),
        Box<dyn std::error::Error>,
    > {
        let mut scene = SceneGraph::new(2);
        let anchor = plain_target(&mut scene, [0.0, 0.0, 0.0], Quat::IDENTITY);
        let owner = box_at(
            &mut scene,
            [0.0, -1.0, 0.0],
            [1.0; 3],
            Quat::IDENTITY,
            1.0,
            0.6,
        );
        scene.insert_component(
            owner,
            hinge(
                ObjectId("anchor".into()),
                [0.0; 3],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
                -std::f32::consts::PI,
                std::f32::consts::PI,
                target_velocity,
                max_torque,
            ),
        )?;
        let physics = Scene3dPhysics::build_with_joints(&scene, 4, |id| {
            (id.0 == "anchor").then_some(anchor)
        })?;
        Ok((scene, anchor, owner, physics))
    };
    // Unlimited torque reaches the target angular velocity (positive = owner
    // relative to target about the target-space +Z axis).
    let (mut scene, _anchor, owner, mut physics) = make(2.0, 50.0)?;
    assert!(physics.use_oriented_step());
    for _ in 0..120 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 24)?;
    }
    physics.validate_scene_positions(&scene)?;
    let (omega, orientation) = physics.angular_state(owner).unwrap();
    assert!(
        (omega[2] - 2.0).abs() < 0.05,
        "motor target velocity: omega={omega:?}"
    );
    let (center, _, _) = physics.body_state(owner).unwrap();
    let pivot = anchor_world(center, orientation, [0.0, 1.0, 0.0]);
    assert_vec_close(pivot, [0.0; 3], 0.05, "motor hinge anchor");
    // Torque cap: first step angular velocity about the pivot is capped by
    // max_torque * dt / (I_com + m * r^2), I_com = 1/6, r = 1 m.
    let (mut scene, _anchor, owner, mut physics) = make(2.0, 0.5)?;
    physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 24)?;
    let (omega, _) = physics.angular_state(owner).unwrap();
    let pivot_inertia = solid_box_inertia_z(1.0, [0.5; 3]) + 1.0;
    let expected = 0.5 * (1.0 / 60.0) / pivot_inertia;
    assert!(
        (omega[2] - expected).abs() < 1e-6,
        "torque-capped motor omega={} expected={expected}",
        omega[2]
    );
    // Zero torque disables the motor; gravity-free arm keeps its zero spin.
    let (mut scene, _anchor, owner, mut physics) = make(2.0, 0.0)?;
    for _ in 0..30 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 24)?;
    }
    let (omega, _) = physics.angular_state(owner).unwrap();
    assert!(
        omega.iter().all(|value| value.abs() < 1e-9),
        "zero torque must disable the motor: omega={omega:?}"
    );
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn oriented_joint_chain_holds_hinge_weld_and_sphere_capsule_targets()
-> Result<(), Box<dyn std::error::Error>> {
    // Marker -> box A (hinge) -> capsule B (weld) -> sphere C (weld): a compound
    // chain under gravity. Both welds keep the relative pose; the hinge holds
    // its anchor and clamps the chain swing.
    let mut scene = SceneGraph::new(5);
    let anchor = plain_target(&mut scene, [0.0, 0.0, 0.0], Quat::IDENTITY);
    let a = box_at(
        &mut scene,
        [0.0, -1.0, 0.0],
        [0.8, 0.8, 0.8],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    let b = capsule_at(
        &mut scene,
        [0.0, -2.0, 0.0],
        axis_angle([1.0, 0.0, 0.0], 0.3),
        0.25,
        0.35,
        1.0,
        0.6,
    );
    // Welding a rotated capsule to the box: relative rotation is the capsule's
    // authored orientation. Anchor at the box bottom / capsule top along Y.
    let b_rotation = axis_angle([1.0, 0.0, 0.0], 0.3);
    let c = sphere_at(&mut scene, [0.0, -3.0, 0.0], 0.3, 1.0);
    scene.insert_component(
        a,
        hinge(
            ObjectId("anchor".into()),
            [0.0; 3],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            -1.2,
            1.2,
            0.0,
            0.0,
        ),
    )?;
    scene.insert_component(
        b,
        weld(
            ObjectId("a".into()),
            [0.0, -0.4, 0.0],
            [0.0, 0.6, 0.0],
            b_rotation,
        ),
    )?;
    // Weld B-C: B's bottom anchor is local [0,-0.7,0] on the capsule; C's top
    // anchor is local [0,0.3,0] on the sphere. Move the sphere initially to
    // B's bottom anchor so the chain starts near its rest pose.
    let b_bottom = anchor_world(
        [0.0, -2.0, 0.0],
        unit_from_rotation(b_rotation),
        [0.0, -0.7, 0.0],
    );
    let c_start = [
        b_bottom[0] as f32,
        (b_bottom[1] - 0.3) as f32,
        b_bottom[2] as f32,
    ];
    scene.set_local(c, body_transform_3d(c_start)).unwrap();
    scene.insert_component(
        c,
        weld(
            ObjectId("b".into()),
            [0.0, -0.7, 0.0],
            [0.0, 0.3, 0.0],
            Quat::IDENTITY,
        ),
    )?;
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "anchor" => Some(anchor),
        "a" => Some(a),
        "b" => Some(b),
        _ => None,
    };
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 6, resolve)?;
    assert!(physics.use_oriented_step());
    // Displace A sideways so the chain swings.
    assert!(physics.set_linear_velocity(a, [4.0, 0.0, 0.0])?);
    let mut max_swing = 0.0_f64;
    for _ in 0..120 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 14)?;
        let (center, _, _) = physics.body_state(a).unwrap();
        max_swing = max_swing.max(center[0].abs());
    }
    physics.validate_scene_positions(&scene)?;
    let (a_center, _, _) = physics.body_state(a).unwrap();
    let (_, a_orientation) = physics.angular_state(a).unwrap();
    let (b_center, _, _) = physics.capsule_state(b).unwrap();
    let (_, b_orientation) = physics.angular_state(b).unwrap();
    let (c_center, _, _) = physics.sphere_state(c).unwrap();
    let (_, c_orientation) = physics.angular_state(c).unwrap();
    // Hinge anchor on A stays at the marker origin.
    let a_top = anchor_world(a_center, a_orientation, [0.0, 1.0, 0.0]);
    assert_vec_close(a_top, [0.0; 3], 0.07, "chain hinge anchor");
    // Weld A-B: B's world orientation is A's world orientation composed with
    // the authored relative rotation (B's initial frame).
    let expected_b_orientation = quat_mul(a_orientation, unit_from_rotation(b_rotation));
    quat_close(
        b_orientation,
        expected_b_orientation,
        0.05,
        "chain A-B weld relative orientation",
    );
    // Weld B-C: identity relative rotation keeps C aligned with B.
    quat_close(
        c_orientation,
        b_orientation,
        0.05,
        "chain B-C weld relative orientation",
    );
    // Weld A-B anchors: A bottom local [0,-0.4,0], B top local [0,0.6,0].
    let a_bottom = anchor_world(a_center, a_orientation, [0.0, -0.4, 0.0]);
    let b_top = anchor_world(b_center, b_orientation, [0.0, 0.6, 0.0]);
    assert_vec_close(a_bottom, b_top, 0.07, "chain A-B weld anchors");
    // Weld B-C anchors coincide.
    let b_c_anchor = anchor_world(b_center, b_orientation, [0.0, -0.7, 0.0]);
    let c_top = anchor_world(c_center, c_orientation, [0.0, 0.3, 0.0]);
    assert_vec_close(b_c_anchor, c_top, 0.07, "chain B-C weld anchors");
    // The chain swung from the impulse and stayed suspended (not fallen).
    assert!(
        max_swing > 0.05,
        "chain should swing: max_swing={max_swing}"
    );
    assert!(
        a_center[1] > -1.8 && a_center[1] < 0.0,
        "chain should stay suspended: {a_center:?}"
    );
    let identify = |node: NodeId| match node {
        n if n == a => Some(ObjectId("a".into())),
        n if n == b => Some(ObjectId("b".into())),
        n if n == c => Some(ObjectId("c".into())),
        _ => None,
    };
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 8);
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn oriented_joints_hold_under_contacts_with_floor_and_unjointed_bodies()
-> Result<(), Box<dyn std::error::Error>> {
    // Welded box held by a marker; an unjointed sphere drops onto its top and
    // rests there while the weld keeps the box pose.
    let mut scene = SceneGraph::new(4);
    let _floor = static_box_at(
        &mut scene,
        [0.0, -0.5, 0.0],
        [20.0, 1.0, 20.0],
        Quat::IDENTITY,
    );
    let target_rotation = axis_angle([0.0, 0.0, 1.0], 0.3);
    let target = plain_target(&mut scene, [0.0, 3.0, 0.0], target_rotation);
    let owner = box_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        [1.0; 3],
        axis_angle([1.0, 0.0, 0.0], 0.4),
        1.0,
        0.7,
    );
    // Relative rotation keeps the owner axis-aligned; anchor on target at
    // local [0,-0.6,0] and on owner at local [0,0.5,0] (box top).
    let anchor_world_target = anchor_world(
        [0.0, 3.0, 0.0],
        unit_from_rotation(target_rotation),
        [0.0, -0.6, 0.0],
    );
    let expected_owner_center = [
        anchor_world_target[0],
        anchor_world_target[1] - 0.5,
        anchor_world_target[2],
    ];
    scene.insert_component(
        owner,
        weld(
            ObjectId("target".into()),
            [0.0, -0.6, 0.0],
            [0.0, 0.5, 0.0],
            target_rotation.inverse(),
        ),
    )?;
    let ball = sphere_at(
        &mut scene,
        [expected_owner_center[0] as f32, 3.1, 0.0],
        0.4,
        1.0,
    );
    let mut physics =
        Scene3dPhysics::build_with_joints(&scene, 6, |id| (id.0 == "target").then_some(target))?;
    assert!(physics.use_oriented_step());
    for _ in 0..180 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 14)?;
    }
    physics.validate_scene_positions(&scene)?;
    let (owner_center, _, _) = physics.body_state(owner).unwrap();
    assert_vec_close(
        owner_center,
        expected_owner_center,
        0.06,
        "welded box center",
    );
    let (_, owner_orientation) = physics.angular_state(owner).unwrap();
    quat_close(
        owner_orientation,
        unit_from_rotation(Quat::IDENTITY),
        0.03,
        "welded box orientation",
    );
    let (ball_center, _, _) = physics.sphere_state(ball).unwrap();
    let box_top = owner_center[1] + 0.5;
    // The sphere rests on the welded box top (or was nudged off it, but must
    // not tunnel through the welded box or the floor).
    assert!(
        ball_center[1] > 0.3,
        "sphere must not tunnel through the welded box/floor: {ball_center:?}"
    );
    if ball_center[1].abs() > 1.0 {
        assert!(
            (ball_center[1] - (box_top + 0.4)).abs() < 0.12,
            "sphere should rest on the welded box top: ball={ball_center:?} box_top={box_top}"
        );
    }

    // Hinged box resting on the floor: the hinge pivot stays on the marker
    // while the box settles against the floor without tunnelling.
    let mut scene = SceneGraph::new(3);
    let _floor = static_box_at(
        &mut scene,
        [0.0, -0.5, 0.0],
        [20.0, 1.0, 20.0],
        Quat::IDENTITY,
    );
    let pivot = plain_target(&mut scene, [2.5, 0.6, 0.0], Quat::IDENTITY);
    let box_owner = box_at(
        &mut scene,
        [3.0, 0.6, 0.0],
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
            [-0.5, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            -1.2,
            1.2,
            0.0,
            0.0,
        ),
    )?;
    let mut physics =
        Scene3dPhysics::build_with_joints(&scene, 4, |id| (id.0 == "pivot").then_some(pivot))?;
    assert!(physics.use_oriented_step());
    for _ in 0..180 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 14)?;
    }
    physics.validate_scene_positions(&scene)?;
    let (center, _, _) = physics.body_state(box_owner).unwrap();
    let (_, orientation) = physics.angular_state(box_owner).unwrap();
    let pivot_world = anchor_world(center, orientation, [-0.5, 0.0, 0.0]);
    assert_vec_close(pivot_world, [2.5, 0.6, 0.0], 0.08, "hinged floor box pivot");
    assert!(
        center[1] > 0.3 && center[1] < 0.9,
        "hinged box should rest on the floor without sinking: {center:?}"
    );
    let twist = quat_angle_between(orientation, unit_from_rotation(Quat::IDENTITY));
    assert!(twist <= 1.22, "hinge limit exceeded: {twist}");
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn oriented_joint_ccd_blocks_fast_welded_pair_and_stiff_spring()
-> Result<(), Box<dyn std::error::Error>> {
    // Thin static wall at x = 0.5 (x in [0.4, 0.6]).
    let wall = |scene: &mut SceneGraph| {
        static_box_at(scene, [0.5, 0.0, 0.0], [0.2, 12.0, 12.0], Quat::IDENTITY)
    };

    // A fast welded pair flying at the wall: one tick of unconstrained travel
    // would carry both far past it. CCD must stop the pair before the wall while
    // keeping the weld.
    let mut scene = SceneGraph::new(4);
    let _wall = wall(&mut scene);
    let target_box = box_at(
        &mut scene,
        [-3.0, 0.0, 0.0],
        [0.8; 3],
        axis_angle([1.0, 0.0, 0.0], 0.4),
        1.0,
        0.6,
    );
    let owner_box = box_at(
        &mut scene,
        [-2.0, 0.0, 0.0],
        [0.8; 3],
        axis_angle([1.0, 0.0, 0.0], 0.4),
        1.0,
        0.6,
    );
    // Anchors at the facing faces: owner local [-0.4,0,0], target [0.4,0,0].
    scene.insert_component(
        owner_box,
        weld(
            ObjectId("target_box".into()),
            [0.4, 0.0, 0.0],
            [-0.4, 0.0, 0.0],
            Quat::IDENTITY,
        ),
    )?;
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 6, |id| {
        (id.0 == "target_box").then_some(target_box)
    })?;
    assert!(physics.use_oriented_step());
    assert!(physics.set_linear_velocity(owner_box, [180.0, 0.0, 0.0])?);
    assert!(physics.set_linear_velocity(target_box, [180.0, 0.0, 0.0])?);
    physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 12)?;
    physics.validate_scene_positions(&scene)?;
    let (target_center, _, _) = physics.body_state(target_box).unwrap();
    let (owner_center, _, _) = physics.body_state(owner_box).unwrap();
    assert!(
        target_center[0] < 0.4 && owner_center[0] < 0.5,
        "fast welded pair tunneled through the thin wall: target={target_center:?} owner={owner_center:?}"
    );
    assert!(
        target_center[0] > -8.0 && owner_center[0] > -8.0,
        "welded pair ended unbounded: target={target_center:?} owner={owner_center:?}"
    );
    let (_, owner_orientation) = physics.angular_state(owner_box).unwrap();
    let (_, target_orientation) = physics.angular_state(target_box).unwrap();
    quat_close(
        owner_orientation,
        target_orientation,
        0.05,
        "welded pair orientation after CCD",
    );
    let owner_anchor = anchor_world(owner_center, owner_orientation, [-0.4, 0.0, 0.0]);
    let target_anchor = anchor_world(target_center, target_orientation, [0.4, 0.0, 0.0]);
    assert_vec_close(
        owner_anchor,
        target_anchor,
        0.08,
        "welded pair anchors after CCD",
    );

    // A stiff spring drags a rotated box toward a marker behind the wall; the
    // oriented joint CCD substeps must stop it at the wall.
    let mut scene = SceneGraph::new(3);
    let _wall = wall(&mut scene);
    let marker = plain_target(&mut scene, [4.0, 0.0, 0.0], Quat::IDENTITY);
    let box_owner = box_at(
        &mut scene,
        [-2.0, 0.0, 0.0],
        [1.0; 3],
        axis_angle([0.0, 0.0, 1.0], 0.3),
        1.0,
        0.6,
    );
    scene.insert_component(
        box_owner,
        PhysicsJoint {
            target: ObjectId("marker".into()),
            target_anchor: [0.0; 3],
            local_anchor: [0.0; 3],
            kind: PhysicsJointKind::DistanceSpring {
                rest_length: 0.5,
                stiffness: 150.0,
                damping: 0.0,
            },
        },
    )?;
    let mut physics =
        Scene3dPhysics::build_with_joints(&scene, 4, |id| (id.0 == "marker").then_some(marker))?;
    assert!(physics.use_oriented_step());
    for _ in 0..30 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 10)?;
    }
    physics.validate_scene_positions(&scene)?;
    let (center, _, _) = physics.body_state(box_owner).unwrap();
    assert!(
        center[0] < 0.45,
        "stiff spring dragged the box through the thin wall: {center:?}"
    );
    assert!(
        center.iter().all(|value| value.is_finite()) && center[0] > -4.0,
        "spring-driven box ended unbounded: {center:?}"
    );
    Ok(())
}

#[test]
fn oriented_joint_scene_is_deterministic() -> Result<(), Box<dyn std::error::Error>> {
    let run = || -> Result<Scene3dPhysicsCheckpoint, Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(8);
        let _floor = static_box_at(
            &mut scene,
            [0.0, -0.5, 0.0],
            [20.0, 1.0, 20.0],
            Quat::IDENTITY,
        );
        let hinge_target = plain_target(&mut scene, [0.0, 3.0, 0.0], Quat::IDENTITY);
        let box_owner = box_at(
            &mut scene,
            [0.0, 2.0, 0.0],
            [1.0; 3],
            Quat::IDENTITY,
            1.0,
            0.6,
        );
        scene.insert_component(
            box_owner,
            hinge(
                ObjectId("hinge_target".into()),
                [0.0; 3],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
                -0.8,
                0.8,
                0.6,
                3.0,
            ),
        )?;
        let spring_target = plain_target(&mut scene, [-3.0, 2.0, 0.0], Quat::IDENTITY);
        let capsule = capsule_at(
            &mut scene,
            [-3.0, 1.0, 0.0],
            axis_angle([0.0, 0.0, 1.0], 0.5),
            0.3,
            0.5,
            1.0,
            0.6,
        );
        scene.insert_component(
            capsule,
            spring(
                ObjectId("spring_target".into()),
                [0.0; 3],
                [0.0, 0.5, 0.0],
                1.0,
            ),
        )?;
        let weld_target = plain_target(&mut scene, [3.0, 2.0, 0.0], Quat::IDENTITY);
        let composite = bar(
            &mut scene,
            [3.0, 1.0, 0.0],
            axis_angle([1.0, 0.0, 0.0], 0.4),
            2.0,
            0.6,
        );
        scene.insert_component(
            composite,
            weld(
                ObjectId("weld_target".into()),
                [0.0, -0.5, 0.0],
                [0.0, 0.5, 0.0],
                axis_angle([1.0, 0.0, 0.0], 0.4),
            ),
        )?;
        let ball = sphere_at(&mut scene, [0.0, 1.0, 2.0], 0.4, 1.0);
        let resolve = |id: &ObjectId| match id.0.as_str() {
            "hinge_target" => Some(hinge_target),
            "spring_target" => Some(spring_target),
            "weld_target" => Some(weld_target),
            _ => None,
        };
        let mut physics = Scene3dPhysics::build_with_joints(&scene, 10, resolve)?;
        assert!(physics.use_oriented_step());
        assert!(physics.set_linear_velocity(ball, [0.8, 0.0, -0.4])?);
        for _ in 0..120 {
            physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
        }
        physics.validate_scene_positions(&scene)?;
        let identify = |node: NodeId| match node {
            n if n == box_owner => Some(ObjectId("box".into())),
            n if n == capsule => Some(ObjectId("capsule".into())),
            n if n == composite => Some(ObjectId("frame".into())),
            n if n == ball => Some(ObjectId("ball".into())),
            _ => None,
        };
        Ok(physics.checkpoint(identify)?)
    };
    let first = run()?;
    assert_eq!(checkpoint_version(&first), 8);
    assert_eq!(first, run()?);
    Ok(())
}

fn wire_part_mut<'a>(
    wire: &'a mut serde_json::Value,
    family: &str,
    owner: &str,
) -> &'a mut serde_json::Value {
    let record = wire[family]
        .as_array_mut()
        .expect("record family")
        .iter_mut()
        .find(|record| record["owner"] == owner)
        .unwrap_or_else(|| panic!("missing {family} record for {owner}"));
    &mut record["parts"].as_array_mut().expect("parts array")[0]
}

fn wire_part_at_mut<'a>(
    wire: &'a mut serde_json::Value,
    family: &str,
    owner: &str,
    index: usize,
) -> &'a mut serde_json::Value {
    let record = wire[family]
        .as_array_mut()
        .expect("record family")
        .iter_mut()
        .find(|record| record["owner"] == owner)
        .unwrap_or_else(|| panic!("missing {family} record for {owner}"));
    &mut record["parts"].as_array_mut().expect("parts array")[index]
}

fn oriented_joint_checkpoint_scene() -> Result<
    (
        SceneGraph,
        NodeId,
        NodeId,
        NodeId,
        NodeId,
        [NodeId; 3],
        Scene3dPhysics,
    ),
    Box<dyn std::error::Error>,
> {
    let mut scene = SceneGraph::new(8);
    let _floor = static_box_at(
        &mut scene,
        [0.0, -0.5, 0.0],
        [20.0, 1.0, 20.0],
        Quat::IDENTITY,
    );
    let hinge_target = plain_target(&mut scene, [0.0, 3.0, 0.0], Quat::IDENTITY);
    let box_owner = box_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        [1.0; 3],
        axis_angle([0.0, 0.0, 1.0], 0.3),
        1.0,
        0.6,
    );
    scene.insert_component(
        box_owner,
        hinge(
            ObjectId("hinge_target".into()),
            [0.0; 3],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            -0.8,
            0.8,
            0.5,
            2.0,
        ),
    )?;
    let spring_target = plain_target(&mut scene, [2.0, 2.5, 0.0], Quat::IDENTITY);
    let capsule = capsule_at(
        &mut scene,
        [2.0, 1.0, 0.0],
        axis_angle([1.0, 0.0, 0.0], 0.4),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    scene.insert_component(
        capsule,
        spring(
            ObjectId("spring_target".into()),
            [0.0; 3],
            [0.0, 0.5, 0.0],
            1.0,
        ),
    )?;
    let composite_target = plain_target(&mut scene, [-2.0, 2.0, 0.0], Quat::IDENTITY);
    let composite = bar(
        &mut scene,
        [-2.0, 0.55, 0.0],
        axis_angle([1.0, 0.0, 0.0], 0.4),
        2.0,
        0.6,
    );
    scene.insert_component(
        composite,
        spring(ObjectId("composite_target".into()), [0.0; 3], [0.0; 3], 1.5),
    )?;
    let ball = sphere_at(&mut scene, [4.0, 1.5, 0.0], 0.4, 1.0);
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "hinge_target" => Some(hinge_target),
        "spring_target" => Some(spring_target),
        "composite_target" => Some(composite_target),
        _ => None,
    };
    let physics = Scene3dPhysics::build_with_joints(&scene, 10, resolve)?;
    Ok((
        scene,
        hinge_target,
        box_owner,
        capsule,
        composite,
        [spring_target, composite_target, ball],
        physics,
    ))
}

#[test]
#[allow(clippy::too_many_lines)]
fn oriented_joint_checkpoint_v8_roundtrip_tamper_and_continuation()
-> Result<(), Box<dyn std::error::Error>> {
    let (
        mut scene,
        hinge_target,
        box_owner,
        capsule,
        composite,
        [spring_target, composite_target, ball],
        mut physics,
    ) = oriented_joint_checkpoint_scene()?;
    assert!(physics.use_oriented_step());
    for _ in 0..120 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
    }
    physics.validate_scene_positions(&scene)?;
    let identify = |node: NodeId| match node {
        n if n == box_owner => Some(ObjectId("box".into())),
        n if n == capsule => Some(ObjectId("tube".into())),
        n if n == composite => Some(ObjectId("frame".into())),
        n if n == ball => Some(ObjectId("ball".into())),
        _ => None,
    };
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "box" => Some(box_owner),
        "tube" => Some(capsule),
        "frame" => Some(composite),
        "ball" => Some(ball),
        "hinge_target" => Some(hinge_target),
        "spring_target" => Some(spring_target),
        "composite_target" => Some(composite_target),
        _ => None,
    };
    let saved = physics.checkpoint(identify)?;
    let wire = serde_json::to_value(&saved)?;
    assert_eq!(wire["version"], 8);
    for family in ["bodies", "spheres", "capsules"] {
        for record in wire[family].as_array().expect("record family") {
            for part in record["parts"].as_array().expect("parts") {
                assert!(
                    part.get("angular_velocity").is_some() && part.get("orientation").is_some(),
                    "{family} must carry angular state in v8"
                );
            }
        }
    }
    let roots = wire["composite_roots"].as_array().expect("roots");
    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0]["owner"], "frame");
    assert_eq!(
        roots[0]["root"][0].as_u64().expect("root bits"),
        physics.composite_state(composite).unwrap().0[0].to_bits()
    );
    // Round trip and deterministic continuation.
    let mut restored = Scene3dPhysics::build_with_joints(&scene, 10, resolve)?;
    restored.restore(&saved, resolve)?;
    assert!(restored.use_oriented_step());
    assert_eq!(
        restored.body_state(box_owner).unwrap(),
        physics.body_state(box_owner).unwrap()
    );
    assert_eq!(
        restored.capsule_state(capsule).unwrap(),
        physics.capsule_state(capsule).unwrap()
    );
    assert_eq!(
        restored.composite_state(composite).unwrap(),
        physics.composite_state(composite).unwrap()
    );
    assert_eq!(
        restored.sphere_state(ball).unwrap(),
        physics.sphere_state(ball).unwrap()
    );
    assert_eq!(
        restored.angular_state(box_owner).unwrap(),
        physics.angular_state(box_owner).unwrap()
    );
    assert_eq!(
        restored.angular_state(composite).unwrap(),
        physics.angular_state(composite).unwrap()
    );
    restored.validate_scene_positions(&scene)?;
    assert_eq!(restored.checkpoint(identify)?, saved);
    for _ in 0..20 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
        restored.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
        assert_eq!(
            physics.checkpoint(identify)?,
            restored.checkpoint(identify)?
        );
    }
    // Restore the saved state for tamper checks.
    restored.restore(&saved, resolve)?;
    let before = (
        restored.angular_state(box_owner).unwrap(),
        restored.capsule_state(capsule).unwrap(),
        restored.composite_state(composite).unwrap(),
        restored.sphere_state(ball).unwrap(),
        restored.angular_state(composite).unwrap(),
    );
    let reject_contains =
        |restored: &mut Scene3dPhysics, bad: serde_json::Value, needle: &str, what: &str| {
            let parsed: Scene3dPhysicsCheckpoint =
                serde_json::from_value(bad).expect("wire decode");
            let error = restored
                .restore(&parsed, resolve)
                .expect_err("tampered checkpoint must be rejected");
            assert!(
                error.to_string().contains(needle),
                "{what}: expected {needle:?}, got {error}"
            );
        };
    // Missing angular records in every family.
    for (family, owner) in [
        ("bodies", "box"),
        ("bodies", "frame"),
        ("capsules", "tube"),
        ("spheres", "ball"),
    ] {
        let mut bad = wire.clone();
        let part = wire_part_mut(&mut bad, family, owner);
        let object = part.as_object_mut().expect("part object");
        object.remove("angular_velocity");
        object.remove("orientation");
        reject_contains(
            &mut restored,
            bad,
            "rigid body checkpoint layout mismatch",
            &format!("missing angular {family}/{owner}"),
        );
    }
    // Invalid angular bits.
    let mut bad = wire.clone();
    wire_part_mut(&mut bad, "bodies", "frame")["orientation"][0] = json!(2.0_f64.to_bits());
    reject_contains(
        &mut restored,
        bad,
        "invalid rigid body checkpoint state",
        "non-unit orientation",
    );
    let mut bad = wire.clone();
    wire_part_mut(&mut bad, "capsules", "tube")["angular_velocity"] =
        json!([f64::NAN.to_bits(), 0_u64, 0]);
    reject_contains(
        &mut restored,
        bad,
        "invalid rigid body checkpoint state",
        "NaN angular velocity",
    );
    // Inconsistent composite records and composite roots.
    let unit_x = physics::oriented_3d::quat_from_axis_angle([1.0, 0.0, 0.0], 0.2)
        .expect("unit quaternion")
        .map(f64::to_bits);
    let mut bad = wire.clone();
    wire_part_at_mut(&mut bad, "bodies", "frame", 1)["orientation"] = json!(unit_x);
    reject_contains(
        &mut restored,
        bad,
        "rigid compound shape changed in checkpoint",
        "mixed composite orientation",
    );
    let mut bad = wire.clone();
    wire_part_at_mut(&mut bad, "bodies", "frame", 1)["angular_velocity"][0] =
        json!(1.5_f64.to_bits());
    reject_contains(
        &mut restored,
        bad,
        "inconsistent rigid compound angular state",
        "mixed composite angular velocity",
    );
    let mut bad = wire.clone();
    wire_part_mut(&mut bad, "bodies", "frame")["velocity"][0] = json!(1.5_f64.to_bits());
    reject_contains(
        &mut restored,
        bad,
        "inconsistent rigid compound state",
        "mixed composite velocity",
    );
    let mut bad = wire.clone();
    bad["composite_roots"]
        .as_array_mut()
        .expect("roots")
        .clear();
    reject_contains(
        &mut restored,
        bad,
        "rigid body checkpoint count mismatch",
        "missing composite root",
    );
    let mut bad = wire.clone();
    bad["composite_roots"][0]["root"][1] = json!(f64::NAN.to_bits());
    reject_contains(
        &mut restored,
        bad,
        "invalid rigid body checkpoint state",
        "non-finite composite root",
    );
    let mut bad = wire.clone();
    bad["composite_roots"][0]["owner"] = "ghost".into();
    reject_contains(
        &mut restored,
        bad,
        "unresolved physics owner",
        "unresolved composite root owner",
    );
    let mut bad = wire.clone();
    bad["composite_roots"][0]["owner"] = "box".into();
    reject_contains(
        &mut restored,
        bad,
        "missing or duplicate physics owner",
        "composite root owner is not a composite",
    );
    let mut bad = wire.clone();
    let duplicate = bad["composite_roots"][0].clone();
    bad["composite_roots"]
        .as_array_mut()
        .expect("roots")
        .push(duplicate);
    reject_contains(
        &mut restored,
        bad,
        "missing or duplicate physics owner",
        "duplicate composite root",
    );
    let mut bad = wire.clone();
    bad["composite_roots"][0]["root"][0] = json!(3.0_f64.to_bits());
    reject_contains(
        &mut restored,
        bad,
        "rigid compound shape changed in checkpoint",
        "root inconsistent with parts",
    );
    // Version/layout mismatches.
    let mut future = wire.clone();
    future["version"] = 11.into();
    reject_contains(
        &mut restored,
        future,
        "unsupported rigid body checkpoint version",
        "v11 future",
    );
    let mut v10 = wire.clone();
    v10["version"] = 10.into();
    reject_contains(
        &mut restored,
        v10,
        "rigid body checkpoint layout mismatch",
        "v10 extended-composite layout on a box-only joint scene",
    );
    let mut v9 = wire.clone();
    v9["version"] = 9.into();
    reject_contains(
        &mut restored,
        v9,
        "oriented joint mesh checkpoint requires an oriented joint+mesh scene",
        "v9 joint+mesh layout on mesh-free joint scene",
    );
    let mut v7 = wire.clone();
    v7["version"] = 7.into();
    reject_contains(
        &mut restored,
        v7,
        "oriented triangle-mesh checkpoint requires an oriented mesh scene",
        "v7 on joint scene",
    );
    // v8 on a scene whose joints were removed: layout mismatch before owner
    // resolution.
    for node in [box_owner, capsule, composite] {
        scene.remove_component::<PhysicsJoint>(node)?;
    }
    let mut jointless = Scene3dPhysics::build(&scene, 10)?;
    // The rotated bodies still run the non-joint oriented path, but the scene
    // has no joints, so a v8 joint-layout wire cannot be restored.
    let error = jointless
        .restore(&saved, resolve)
        .expect_err("v8 without joints");
    assert!(
        error
            .to_string()
            .contains("oriented joint checkpoint requires an oriented joint scene"),
        "v8 on jointless scene: {error}"
    );
    let error = jointless
        .restore(&saved, |_| None)
        .expect_err("v8 without joints and resolve");
    assert!(
        error
            .to_string()
            .contains("oriented joint checkpoint requires an oriented joint scene"),
        "v8 layout gate must precede owner resolution: {error}"
    );
    let _ = (hinge_target, spring_target, composite_target);
    // Every rejected restore left the solver untouched.
    assert_eq!(
        (
            restored.angular_state(box_owner).unwrap(),
            restored.capsule_state(capsule).unwrap(),
            restored.composite_state(composite).unwrap(),
            restored.sphere_state(ball).unwrap(),
            restored.angular_state(composite).unwrap(),
        ),
        before
    );
    assert_eq!(restored.checkpoint(identify)?, saved);
    Ok(())
}

#[allow(clippy::type_complexity, clippy::fn_params_excessive_bools)]
fn legacy_joint_scene(
    valid_mesh: bool,
    with_box: bool,
    with_capsule: bool,
    with_sphere: bool,
) -> Result<
    (
        SceneGraph,
        NodeId,
        NodeId,
        Option<NodeId>,
        Option<NodeId>,
        Option<NodeId>,
        Scene3dPhysics,
    ),
    Box<dyn std::error::Error>,
> {
    let mut scene = SceneGraph::new(8);
    let _floor = static_box_at(
        &mut scene,
        [0.0, -0.5, 0.0],
        [20.0, 1.0, 20.0],
        Quat::IDENTITY,
    );
    if valid_mesh {
        // An unconvertible (degenerate) triangle mesh: scenes with this mesh
        // stay on the historical legacy-mixed path, which is how old joint
        // saves of mesh scenes were produced before oriented joint+mesh support.
        let mesh = scene
            .spawn(None, body_transform_3d([100.0, 0.0, 0.0]))
            .unwrap();
        scene
            .insert_component(
                mesh,
                crate::TriangleMesh3D {
                    triangles: vec![[[-1.0, 0.0, -1.0], [0.0, 0.0, -1.0], [1.0, 0.0, -1.0]]],
                },
            )
            .unwrap();
    }
    let anchor = static_box_at(&mut scene, [0.0, 3.0, 0.0], [0.5; 3], Quat::IDENTITY);
    let composite = bar(&mut scene, [0.0, 0.5, 0.0], Quat::IDENTITY, 2.0, 0.6);
    scene.insert_component(
        composite,
        spring(ObjectId("anchor".into()), [0.0; 3], [0.0; 3], 2.5),
    )?;
    let mut box_owner = None;
    if with_box {
        box_owner = Some(box_at(
            &mut scene,
            [3.0, 2.0, 0.0],
            [1.0; 3],
            axis_angle([0.0, 0.0, 1.0], 0.5),
            1.0,
            0.6,
        ));
    }
    let mut capsule = None;
    if with_capsule {
        capsule = Some(capsule_at(
            &mut scene,
            [5.0, 2.0, 0.0],
            axis_angle([1.0, 0.0, 0.0], 0.8),
            0.3,
            0.5,
            1.0,
            0.6,
        ));
    }
    let mut ball = None;
    if with_sphere {
        ball = Some(sphere_at(&mut scene, [5.0, 2.0, 0.0], 0.5, 1.0));
    }
    let resolve = |id: &ObjectId| (id.0 == "anchor").then_some(anchor);
    let physics = Scene3dPhysics::build_with_joints(&scene, 8, resolve)?;
    Ok((scene, anchor, composite, box_owner, capsule, ball, physics))
}

#[test]
#[allow(clippy::too_many_lines)]
fn oriented_joint_legacy_v1_to_v6_saves_restore_on_legacy_path()
-> Result<(), Box<dyn std::error::Error>> {
    // Legacy joint saves were written while joint scenes ran the legacy mixed
    // solver. A mesh+joint scene with an unconvertible mesh reproduces those
    // wires; restoring them into the same transforms as a mesh-free joint scene
    // must stay legacy, validate, round-trip idempotently and continue
    // identically.
    let make_wire = |valid_mesh: bool, with_box: bool, with_capsule: bool, with_sphere: bool| {
        let (scene, anchor, composite, box_owner, capsule, ball, physics) =
            match legacy_joint_scene(valid_mesh, with_box, with_capsule, with_sphere) {
                Ok(value) => value,
                Err(error) => panic!("build failed: {error}"),
            };
        let identify = move |node: NodeId| match node {
            n if n == composite => Some(ObjectId("frame".into())),
            n if Some(n) == box_owner => Some(ObjectId("box".into())),
            n if Some(n) == capsule => Some(ObjectId("tube".into())),
            n if Some(n) == ball => Some(ObjectId("ball".into())),
            _ => None,
        };
        let wire = serde_json::to_value(physics.checkpoint(identify).unwrap()).unwrap();
        (
            scene, anchor, composite, box_owner, capsule, ball, physics, wire,
        )
    };

    // v5: rotated box + tilted capsule + identity composite with a spring joint.
    let (mut scene_a, anchor_a, composite_a, box_a, capsule_a, _ball_a, mut physics_a, wire_a) =
        make_wire(true, true, true, false);
    assert_eq!(wire_a["version"], 5);
    assert!(!physics_a.use_oriented_step());
    let (mut scene_b, anchor_b, composite_b, box_b, capsule_b, _ball_b, mut physics_b, wire_b) =
        make_wire(false, true, true, false);
    assert!(
        physics_b.use_oriented_step(),
        "authored rotations enter oriented joints"
    );
    assert_eq!(wire_b["version"], 8);
    let resolve_b = move |id: &ObjectId| match id.0.as_str() {
        "anchor" => Some(anchor_b),
        "frame" => Some(composite_b),
        "box" => box_b,
        "tube" => capsule_b,
        _ => None,
    };
    let identify_b = move |node: NodeId| match node {
        n if n == composite_b => Some(ObjectId("frame".into())),
        n if Some(n) == box_b => Some(ObjectId("box".into())),
        n if Some(n) == capsule_b => Some(ObjectId("tube".into())),
        _ => None,
    };
    let legacy_v5: Scene3dPhysicsCheckpoint = serde_json::from_value(wire_a.clone())?;
    physics_b.restore(&legacy_v5, resolve_b)?;
    assert!(!physics_b.use_oriented_step());
    physics_b.validate_scene_positions(&scene_b)?;
    assert_eq!(physics_b.checkpoint(identify_b)?, legacy_v5);
    // Bit-for-bit continuation with and without the far-away valid mesh.
    for _ in 0..5 {
        physics_a.step(&mut scene_a, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)?;
        physics_b.step(&mut scene_b, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)?;
    }
    let identify_a = move |node: NodeId| match node {
        n if n == composite_a => Some(ObjectId("frame".into())),
        n if Some(n) == box_a => Some(ObjectId("box".into())),
        n if Some(n) == capsule_a => Some(ObjectId("tube".into())),
        _ => None,
    };
    assert_eq!(
        physics_a.checkpoint(identify_a)?,
        physics_b.checkpoint(identify_b)?
    );
    physics_b.validate_scene_positions(&scene_b)?;
    // An angular command upgrades the restored legacy joint scene to v8.
    assert!(physics_b.apply_torque(box_b.unwrap(), [0.0, 0.0, 1.0], 0.1)?);
    assert!(physics_b.use_oriented_step());
    physics_b.step(&mut scene_b, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)?;
    physics_b.validate_scene_positions(&scene_b)?;
    assert_eq!(checkpoint_version(&physics_b.checkpoint(identify_b)?), 8);
    let _ = (anchor_a, composite_a, box_a, capsule_a);

    // v4: rotated box + identity composite (no capsule).
    let (scene_a, _anchor_a, composite_a, box_a, _capsule_a, _ball_a, physics_a, wire_a) =
        make_wire(true, true, false, false);
    assert_eq!(wire_a["version"], 4);
    let (scene_b, anchor_b, composite_b, box_b, _capsule_b, _ball_b, mut physics_b, wire_b) =
        make_wire(false, true, false, false);
    assert_eq!(wire_b["version"], 8);
    let resolve_b = move |id: &ObjectId| match id.0.as_str() {
        "anchor" => Some(anchor_b),
        "frame" => Some(composite_b),
        "box" => box_b,
        _ => None,
    };
    let identify_b = move |node: NodeId| match node {
        n if n == composite_b => Some(ObjectId("frame".into())),
        n if Some(n) == box_b => Some(ObjectId("box".into())),
        _ => None,
    };
    physics_b.restore(&serde_json::from_value(wire_a)?, resolve_b)?;
    assert!(!physics_b.use_oriented_step());
    physics_b.validate_scene_positions(&scene_b)?;
    let identify_a = move |node: NodeId| match node {
        n if n == composite_a => Some(ObjectId("frame".into())),
        n if Some(n) == box_a => Some(ObjectId("box".into())),
        _ => None,
    };
    assert_eq!(
        physics_b.checkpoint(identify_b)?,
        physics_a.checkpoint(identify_a)?
    );
    let _ = (scene_a, composite_a, box_a);

    // v3: identity composite + sphere (no oriented bodies); v2: identity
    // composite only.
    for with_sphere in [true, false] {
        let (scene_a, anchor_a, composite_a, _box_a, _capsule_a, ball_a, physics_a, wire_a) =
            make_wire(true, false, false, with_sphere);
        assert_eq!(
            wire_a["version"],
            if with_sphere { 3 } else { 2 },
            "legacy joint wire version"
        );
        let (mut scene_b, anchor_b, composite_b, _box_b, _capsule_b, ball_b, mut physics_b, _) =
            make_wire(false, false, false, with_sphere);
        // Identity joint scenes without oriented state already stay legacy.
        assert!(!physics_b.use_oriented_step());
        let resolve_b = move |id: &ObjectId| match id.0.as_str() {
            "anchor" => Some(anchor_b),
            "frame" => Some(composite_b),
            "ball" => ball_b,
            _ => None,
        };
        let identify_b = move |node: NodeId| match node {
            n if n == composite_b => Some(ObjectId("frame".into())),
            n if Some(n) == ball_b => Some(ObjectId("ball".into())),
            _ => None,
        };
        physics_b.restore(&serde_json::from_value(wire_a)?, resolve_b)?;
        assert!(!physics_b.use_oriented_step());
        physics_b.validate_scene_positions(&scene_b)?;
        let identify_a = move |node: NodeId| match node {
            n if n == composite_a => Some(ObjectId("frame".into())),
            n if Some(n) == ball_a => Some(ObjectId("ball".into())),
            _ => None,
        };
        assert_eq!(
            physics_b.checkpoint(identify_b)?,
            physics_a.checkpoint(identify_a)?
        );
        physics_b.step(&mut scene_b, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)?;
        physics_b.validate_scene_positions(&scene_b)?;
        let _ = (scene_a, anchor_a, composite_a, ball_a);
    }

    // v1 handcrafted legacy record fans out to all composite parts.
    let (mut scene, anchor, composite, _box, _capsule, _ball, mut physics, _) =
        make_wire(false, false, false, false);
    let v1: Scene3dPhysicsCheckpoint = serde_json::from_value(json!({
        "version": 1,
        "bodies": [{"owner": "frame", "velocity": [1.0, -2.0, 0.5], "sleeping": false}],
    }))?;
    physics.restore(&v1, move |id: &ObjectId| match id.0.as_str() {
        "anchor" => Some(anchor),
        "frame" => Some(composite),
        _ => None,
    })?;
    assert!(!physics.use_oriented_step());
    for index in [0, 1] {
        assert_eq!(physics.bodies[index].body.velocity, [1.0, -2.0, 0.5]);
    }
    physics.validate_scene_positions(&scene)?;
    let _ = &mut scene;
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn oriented_joint_v6_identity_layout_and_v7_mismatches() -> Result<(), Box<dyn std::error::Error>> {
    // A joint scene's legacy v6 wire can only be the identity/rest layout.
    let (scene, anchor, composite, _box, _capsule, _ball, physics) =
        legacy_joint_scene(false, false, false, false)?;
    assert!(!physics.use_oriented_step());
    let parts: Vec<serde_json::Value> = physics.groups[0]
        .body_indices
        .iter()
        .map(|&index| {
            let body = physics.bodies[index].body;
            json!({
                "center": body.center.map(f64::to_bits),
                "velocity": body.velocity.map(f64::to_bits),
                "mass": body.mass.to_bits(),
                "friction": body.friction.to_bits(),
                "restitution": body.restitution.to_bits(),
                "sleeping": body.sleeping,
                "angular_velocity": [0.0_f64.to_bits(), 0.0_f64.to_bits(), 0.0_f64.to_bits()],
                "orientation": [0.0_f64.to_bits(), 0.0_f64.to_bits(), 0.0_f64.to_bits(), 1.0_f64.to_bits()],
            })
        })
        .collect();
    let root = physics
        .composite_state(composite)
        .expect("composite state")
        .0
        .map(f64::to_bits);
    let v6_wire = json!({
        "version": 6,
        "bodies": [{"owner": "frame", "parts": parts}],
        "spheres": [],
        "capsules": [],
        "composite_roots": [{"owner": "frame", "root": root}],
    });
    let resolve = move |id: &ObjectId| match id.0.as_str() {
        "anchor" => Some(anchor),
        "frame" => Some(composite),
        _ => None,
    };
    let identify = move |node: NodeId| (node == composite).then(|| ObjectId("frame".into()));
    let mut scene = scene;
    let mut physics = physics;
    let v6: Scene3dPhysicsCheckpoint = serde_json::from_value(v6_wire.clone())?;
    physics.restore(&v6, resolve)?;
    assert!(
        !physics.use_oriented_step(),
        "identity v6 joint wire stays legacy"
    );
    physics.validate_scene_positions(&scene)?;
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 6);
    assert_eq!(physics.checkpoint(identify)?, v6);
    physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)?;
    physics.validate_scene_positions(&scene)?;
    assert!(!physics.use_oriented_step());

    // An oriented v6 record on a joint scene is rejected as a layout mismatch
    // and leaves the solver untouched.
    let mut oriented_wire = v6_wire.clone();
    let unit_x = physics::oriented_3d::quat_from_axis_angle([1.0, 0.0, 0.0], 0.2)
        .expect("unit quaternion")
        .map(f64::to_bits);
    wire_part_at_mut(&mut oriented_wire, "bodies", "frame", 1)["orientation"] = json!(unit_x);
    let before = (
        physics.composite_state(composite),
        physics.angular_state(composite),
    );
    let error = physics
        .restore(&serde_json::from_value(oriented_wire)?, resolve)
        .expect_err("oriented v6 on joint scene");
    assert!(
        error
            .to_string()
            .contains("rigid body checkpoint layout mismatch"),
        "oriented v6 on joint scene: {error}"
    );
    assert_eq!(
        (
            physics.composite_state(composite),
            physics.angular_state(composite)
        ),
        before
    );

    // v7 (oriented-mesh layout) is rejected for any joint scene: mesh-free joint
    // scenes have no mesh, and mesh+joint scenes are legacy-incapable.
    let v7_wire = json!({
        "version": 7,
        "bodies": [{"owner": "frame", "parts": v6_wire["bodies"][0]["parts"]}],
        "spheres": [],
        "capsules": [],
        "composite_roots": [{"owner": "frame", "root": root}],
    });
    let error = physics
        .restore(&serde_json::from_value(v7_wire.clone())?, resolve)
        .expect_err("v7 on mesh-free joint scene");
    assert!(
        error
            .to_string()
            .contains("oriented triangle-mesh checkpoint requires an oriented mesh scene"),
        "v7 on mesh-free joint scene: {error}"
    );
    let (mut mesh_scene, mesh_anchor, mesh_composite, _box, _capsule, _ball, mut mesh_physics) =
        legacy_joint_scene(true, false, false, false)?;
    let mesh_resolve = move |id: &ObjectId| match id.0.as_str() {
        "anchor" => Some(mesh_anchor),
        "frame" => Some(mesh_composite),
        _ => None,
    };
    let error = mesh_physics
        .restore(&serde_json::from_value(v7_wire)?, mesh_resolve)
        .expect_err("v7 on mesh+joint scene");
    assert!(
        error
            .to_string()
            .contains("oriented triangle-mesh checkpoint requires an oriented mesh scene"),
        "v7 on mesh+joint scene: {error}"
    );
    let _ = (scene, &mut mesh_scene);
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn oriented_joint_owner_validation_rejects_bad_descriptors()
-> Result<(), Box<dyn std::error::Error>> {
    // Self target.
    let mut scene = SceneGraph::new(2);
    let owner = box_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    scene.insert_component(
        owner,
        spring(ObjectId("owner".into()), [0.0; 3], [0.0; 3], 1.0),
    )?;
    let error =
        Scene3dPhysics::build_with_joints(&scene, 4, |id| (id.0 == "owner").then_some(owner))
            .expect_err("self target");
    assert!(
        error.to_string().contains("targets its own node"),
        "self target: {error}"
    );

    // Unresolved target.
    let mut scene = SceneGraph::new(2);
    let owner = box_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    scene.insert_component(
        owner,
        spring(ObjectId("ghost".into()), [0.0; 3], [0.0; 3], 1.0),
    )?;
    let error = Scene3dPhysics::build_with_joints(&scene, 4, |_| None).expect_err("unresolved");
    assert!(
        error.to_string().contains("is not in the scene"),
        "unresolved target: {error}"
    );

    // Invalid descriptor (reversed limits, non-unit axis, negative motor torque).
    for kind in [
        PhysicsJointKind::Hinge {
            axis: [0.0, 1.0, 0.0],
            min_angle_rad: 0.5,
            max_angle_rad: -0.5,
            motor_target_velocity: 0.0,
            motor_max_torque: 0.0,
        },
        PhysicsJointKind::Hinge {
            axis: [0.0, 2.0, 0.0],
            min_angle_rad: -0.5,
            max_angle_rad: 0.5,
            motor_target_velocity: 0.0,
            motor_max_torque: 0.0,
        },
        PhysicsJointKind::Hinge {
            axis: [0.0, 1.0, 0.0],
            min_angle_rad: -0.5,
            max_angle_rad: 0.5,
            motor_target_velocity: 0.0,
            motor_max_torque: -1.0,
        },
    ] {
        let mut scene = SceneGraph::new(2);
        let anchor = plain_target(&mut scene, [0.0; 3], Quat::IDENTITY);
        let owner = box_at(
            &mut scene,
            [0.0, 2.0, 0.0],
            [1.0; 3],
            Quat::IDENTITY,
            1.0,
            0.6,
        );
        scene.insert_component(
            owner,
            PhysicsJoint {
                target: ObjectId("anchor".into()),
                target_anchor: [0.0; 3],
                local_anchor: [0.0; 3],
                kind,
            },
        )?;
        let error =
            Scene3dPhysics::build_with_joints(&scene, 4, |id| (id.0 == "anchor").then_some(anchor))
                .expect_err("invalid descriptor");
        assert!(
            error
                .to_string()
                .contains("invalid game.physics-joint.v1 descriptor"),
            "invalid descriptor: {error}"
        );
    }

    // Near-antiparallel hinge axes are rejected before the first tick: target
    // world axis is +Y while the owner (rotated 180 deg about Z) points its
    // local +Y at -Y.
    let mut scene = SceneGraph::new(2);
    let anchor = plain_target(&mut scene, [0.0; 3], Quat::IDENTITY);
    let owner = box_at(
        &mut scene,
        [0.0, -1.0, 0.0],
        [1.0; 3],
        axis_angle([0.0, 0.0, 1.0], std::f32::consts::PI),
        1.0,
        0.6,
    );
    scene.insert_component(
        owner,
        hinge(
            ObjectId("anchor".into()),
            [0.0; 3],
            [0.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            -std::f32::consts::PI,
            std::f32::consts::PI,
            0.0,
            0.0,
        ),
    )?;
    let error =
        Scene3dPhysics::build_with_joints(&scene, 4, |id| (id.0 == "anchor").then_some(anchor))
            .expect_err("antiparallel hinge");
    assert!(
        error.to_string().contains("antiparallel"),
        "antiparallel hinge: {error}"
    );

    // Joint components on non-dynamic owners are ignored (legacy behavior).
    let mut scene = SceneGraph::new(2);
    let anchor = plain_target(&mut scene, [0.0; 3], Quat::IDENTITY);
    let fixed = static_box_at(&mut scene, [2.0, 1.0, 0.0], [1.0; 3], Quat::IDENTITY);
    scene.insert_component(
        fixed,
        spring(ObjectId("anchor".into()), [0.0; 3], [0.0; 3], 1.0),
    )?;
    let mut physics =
        Scene3dPhysics::build_with_joints(&scene, 4, |id| (id.0 == "anchor").then_some(anchor))?;
    assert_eq!(physics.joint_count(), 0);
    physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)?;
    physics.validate_scene_positions(&scene)?;
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn oriented_joint_removal_rebind_activation_and_multiple_joints()
-> Result<(), Box<dyn std::error::Error>> {
    // --- Joint removal, re-addition and target/owner deactivation ---
    let mut scene = SceneGraph::new(3);
    let _floor = static_box_at(
        &mut scene,
        [0.0, -0.5, 0.0],
        [20.0, 1.0, 20.0],
        Quat::IDENTITY,
    );
    let anchor = plain_target(&mut scene, [0.0, 3.0, 0.0], Quat::IDENTITY);
    let owner = box_at(
        &mut scene,
        [0.0, 1.5, 0.0],
        [1.0; 3],
        axis_angle([0.0, 0.0, 1.0], 0.3),
        1.0,
        0.6,
    );
    let joint = spring(ObjectId("anchor".into()), [0.0; 3], [0.0, 0.5, 0.0], 1.0);
    scene.insert_component(owner, joint.clone())?;
    let resolve = |id: &ObjectId| (id.0 == "anchor").then_some(anchor);
    let identify = |node: NodeId| (node == owner).then(|| ObjectId("box".into()));
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 4, resolve)?;
    assert!(physics.use_oriented_step());
    for _ in 0..30 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 10)?;
    }
    physics.validate_scene_positions(&scene)?;
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 8);
    let before = physics.body_state(owner).unwrap();

    // Removing the joint component drops the joint on rebind; the scene keeps
    // running the non-joint oriented path because the box is still rotated.
    scene.remove_component::<PhysicsJoint>(owner)?;
    crate::synchronize_rigid_bodies(&scene, None, Some(&mut physics), |id| {
        (id.0 == "anchor").then_some(anchor)
    })?;
    assert_eq!(physics.joint_count(), 0);
    assert!(physics.use_oriented_step());
    assert_eq!(physics.body_state(owner).unwrap(), before);
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 4);
    physics.validate_scene_positions(&scene)?;
    for _ in 0..5 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 10)?;
    }
    let free_fall = physics.body_state(owner).unwrap().0[1];
    assert!(
        free_fall < before.0[1],
        "unjointed box should fall: {free_fall}"
    );

    // Re-adding the joint restores oriented joint mode and v8.
    scene.insert_component(owner, joint.clone())?;
    crate::synchronize_rigid_bodies(&scene, None, Some(&mut physics), |id| {
        (id.0 == "anchor").then_some(anchor)
    })?;
    assert_eq!(physics.joint_count(), 1);
    assert!(physics.use_oriented_step());
    for _ in 0..20 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 10)?;
    }
    physics.validate_scene_positions(&scene)?;
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 8);

    // Deactivating the target skips the joint (no anchor error); the box falls
    // freely, and reactivating restores the spring.
    let before_target_off = physics.body_state(owner).unwrap().0;
    scene.set_active(anchor, false)?;
    crate::synchronize_rigid_bodies(&scene, None, Some(&mut physics), |id| {
        (id.0 == "anchor").then_some(anchor)
    })?;
    assert_eq!(physics.joint_count(), 1);
    for _ in 0..15 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 10)?;
    }
    assert!(physics.body_state(owner).unwrap().0[1] < before_target_off[1] - 0.1);
    physics.validate_scene_positions(&scene)?;
    scene.set_active(anchor, true)?;
    crate::synchronize_rigid_bodies(&scene, None, Some(&mut physics), |id| {
        (id.0 == "anchor").then_some(anchor)
    })?;
    let before_target_on = physics.body_state(owner).unwrap().0;
    for _ in 0..30 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 10)?;
    }
    assert!(
        physics.body_state(owner).unwrap().0[1] > before_target_on[1] - 0.05,
        "reactivated spring should hold/raise the box"
    );
    physics.validate_scene_positions(&scene)?;

    // Deactivating the owner drops its joint and body on rebind; reactivating
    // rebuilds both in oriented joint mode from the published rotation.
    scene.set_active(owner, false)?;
    crate::synchronize_rigid_bodies(&scene, None, Some(&mut physics), |id| {
        (id.0 == "anchor").then_some(anchor)
    })?;
    assert_eq!(physics.joint_count(), 0);
    physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 10)?;
    scene.set_active(owner, true)?;
    crate::synchronize_rigid_bodies(&scene, None, Some(&mut physics), |id| {
        (id.0 == "anchor").then_some(anchor)
    })?;
    assert_eq!(physics.joint_count(), 1);
    assert!(physics.use_oriented_step());
    physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 10)?;
    physics.validate_scene_positions(&scene)?;
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 8);

    // --- Adding a joint to an already-oriented non-joint scene ---
    let mut scene = SceneGraph::new(2);
    let box_owner = box_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        [1.0; 3],
        axis_angle([0.0, 0.0, 1.0], 0.4),
        1.0,
        0.6,
    );
    let marker = plain_target(&mut scene, [0.0, 0.0, 0.0], Quat::IDENTITY);
    let mut physics = Scene3dPhysics::build(&scene, 4)?;
    assert!(physics.use_oriented_step());
    physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)?;
    assert_eq!(
        checkpoint_version(
            &physics.checkpoint(|n| (n == box_owner).then(|| ObjectId("box".into())))?
        ),
        4
    );
    scene.insert_component(
        box_owner,
        spring(ObjectId("marker".into()), [0.0; 3], [0.0; 3], 1.0),
    )?;
    crate::synchronize_rigid_bodies(&scene, None, Some(&mut physics), |id| {
        (id.0 == "marker").then_some(marker)
    })?;
    assert_eq!(physics.joint_count(), 1);
    assert!(physics.use_oriented_step());
    physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)?;
    physics.validate_scene_positions(&scene)?;
    assert_eq!(
        checkpoint_version(
            &physics.checkpoint(|n| (n == box_owner).then(|| ObjectId("box".into())))?
        ),
        8
    );

    // --- Multiple joints: two opposing springs between the same pair (owned
    // by A and by B) plus a body-body weld owned by a third body C. Each owner
    // carries one `game.physics-joint.v1` component; the oriented joint solver
    // solves all three in deterministic owner order. ---
    let mut scene = SceneGraph::new(4);
    let a = box_at(
        &mut scene,
        [-1.2, 0.0, 0.0],
        [0.8; 3],
        axis_angle([0.0, 0.0, 1.0], 0.2),
        1.0,
        0.6,
    );
    let b_rotation = axis_angle([1.0, 0.0, 0.0], 0.2);
    let b = box_at(&mut scene, [1.0, 0.0, 0.0], [0.8; 3], b_rotation, 1.0, 0.6);
    // Sphere C is welded to B at their centres; `relative_rotation =
    // b_rotation^-1` keeps B at its authored X 0.2 frame and C at identity
    // (owner C world = target B world * relative).
    let c = sphere_at(&mut scene, [1.0, 0.0, 0.0], 0.4, 1.0);
    scene.insert_component(a, spring(ObjectId("b".into()), [0.0; 3], [0.0; 3], 2.0))?;
    scene.insert_component(b, spring(ObjectId("a".into()), [0.0; 3], [0.0; 3], 2.0))?;
    scene.insert_component(
        c,
        weld(
            ObjectId("b".into()),
            [0.0; 3],
            [0.0; 3],
            b_rotation.inverse(),
        ),
    )?;
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "a" => Some(a),
        "b" => Some(b),
        "c" => Some(c),
        _ => None,
    };
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 6, resolve)?;
    assert!(physics.use_oriented_step());
    // A -> B spring, B -> A spring, C -> B weld: all three components are
    // present and solved (B's spring is not overwritten by a component on B).
    assert_eq!(physics.joint_count(), 3);
    for _ in 0..90 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 10)?;
    }
    physics.validate_scene_positions(&scene)?;
    // The two opposing springs pull the boxes to their rest centre distance and
    // the B–C weld holds their centres and frames together.
    let (a_center, _, _) = physics.body_state(a).unwrap();
    let (b_center, _, _) = physics.body_state(b).unwrap();
    assert_distance(
        a_center,
        b_center,
        2.0,
        0.12,
        "opposing spring pair distance",
    );
    let (_, b_orientation) = physics.angular_state(b).unwrap();
    quat_close(
        b_orientation,
        unit_from_rotation(b_rotation),
        0.03,
        "welded box frame",
    );
    let (c_center, _, _) = physics.sphere_state(c).unwrap();
    assert_vec_close(c_center, b_center, 0.1, "sphere welded to box centre");
    let (_, c_orientation) = physics.angular_state(c).unwrap();
    quat_close(
        c_orientation,
        unit_from_rotation(Quat::IDENTITY),
        0.03,
        "welded sphere frame",
    );
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn oriented_joint_targets_use_static_composite_and_body_world_transforms()
-> Result<(), Box<dyn std::error::Error>> {
    // Three targets: a rotated static box, a rotated static composite, and a
    // dynamic composite body. Anchors are authored in each target's own frame;
    // the oriented joint path must place world anchors from the target's world
    // transform and preserve the weld frames.
    let mut scene = SceneGraph::new(8);
    let static_rotation = axis_angle([0.0, 0.0, 1.0], 0.3);
    let static_box = static_box_at(&mut scene, [0.0, 3.0, 0.0], [0.6; 3], static_rotation);
    let box_owner = box_at(
        &mut scene,
        [1.5, 1.0, 0.0],
        [1.0; 3],
        axis_angle([1.0, 0.0, 0.0], 0.5),
        1.0,
        0.6,
    );
    let static_anchor_world = anchor_world(
        [0.0, 3.0, 0.0],
        unit_from_rotation(static_rotation),
        [0.0, -0.6, 0.0],
    );
    let expected_box_center = [
        static_anchor_world[0],
        static_anchor_world[1] - 0.5,
        static_anchor_world[2],
    ];
    scene.insert_component(
        box_owner,
        weld(
            ObjectId("static_box".into()),
            [0.0, -0.6, 0.0],
            [0.0, 0.5, 0.0],
            static_rotation.inverse(),
        ),
    )?;

    // Static composite target: its world matrix places the target anchor.
    let composite_rotation = axis_angle([1.0, 0.0, 0.0], 0.4);
    let static_composite = scene
        .spawn(None, body_transform_3d([4.0, 3.0, 0.0]))
        .unwrap();
    let mut local = scene.local(static_composite).unwrap();
    local.rotation = composite_rotation;
    scene.set_local(static_composite, local).unwrap();
    scene
        .insert_component(
            static_composite,
            crate::CompositeCollider3D {
                parts: vec![crate::CompositePart3D {
                    center: [0.0; 3],
                    size: [0.8; 3],
                    ..Default::default()
                }],
            },
        )
        .unwrap();
    let static_composite_anchor = anchor_world(
        [4.0, 3.0, 0.0],
        unit_from_rotation(composite_rotation),
        [0.0, -0.5, 0.0],
    );
    let sphere = sphere_at(&mut scene, [4.0, 1.0, 0.0], 0.5, 1.0);
    let expected_sphere_center = [
        static_composite_anchor[0],
        static_composite_anchor[1] - 0.5,
        static_composite_anchor[2],
    ];
    scene.insert_component(
        sphere,
        weld(
            ObjectId("static_composite".into()),
            [0.0, -0.5, 0.0],
            [0.0, 0.5, 0.0],
            composite_rotation.inverse(),
        ),
    )?;

    // Dynamic composite target: both bodies adjust until anchors coincide and
    // the relative frame matches `target_world * relative`.
    let body_composite_rotation = axis_angle([0.0, 0.0, 1.0], 0.25);
    let body_composite = bar(
        &mut scene,
        [7.0, 2.0, 0.0],
        body_composite_rotation,
        2.0,
        0.6,
    );
    let capsule_rotation = axis_angle([1.0, 0.0, 0.0], 0.4);
    let capsule = capsule_at(
        &mut scene,
        [7.0, 0.8, 0.0],
        capsule_rotation,
        0.3,
        0.4,
        1.0,
        0.6,
    );
    let capsule_relative = body_composite_rotation.inverse() * capsule_rotation;
    scene.insert_component(
        capsule,
        weld(
            ObjectId("body_composite".into()),
            [0.0, 0.5, 0.0],
            [0.0, 0.6, 0.0],
            capsule_relative,
        ),
    )?;
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "static_box" => Some(static_box),
        "static_composite" => Some(static_composite),
        "body_composite" => Some(body_composite),
        _ => None,
    };
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 10, resolve)?;
    assert!(physics.use_oriented_step());
    for _ in 0..40 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 14)?;
    }
    physics.validate_scene_positions(&scene)?;
    let (box_center, _, _) = physics.body_state(box_owner).unwrap();
    assert_vec_close(
        box_center,
        expected_box_center,
        0.05,
        "static box target owner",
    );
    quat_close(
        physics.angular_state(box_owner).unwrap().1,
        unit_from_rotation(Quat::IDENTITY),
        0.03,
        "static box target weld frame",
    );
    let (sphere_center, _, _) = physics.sphere_state(sphere).unwrap();
    assert_vec_close(
        sphere_center,
        expected_sphere_center,
        0.06,
        "static composite target owner",
    );
    quat_close(
        physics.angular_state(sphere).unwrap().1,
        unit_from_rotation(Quat::IDENTITY),
        0.03,
        "static composite target weld frame",
    );
    let (composite_root, _, _) = physics.composite_state(body_composite).unwrap();
    let (_, composite_orientation) = physics.angular_state(body_composite).unwrap();
    let (capsule_center, _, _) = physics.capsule_state(capsule).unwrap();
    let (_, capsule_orientation) = physics.angular_state(capsule).unwrap();
    let composite_anchor = anchor_world(composite_root, composite_orientation, [0.0, 0.5, 0.0]);
    let capsule_anchor = anchor_world(capsule_center, capsule_orientation, [0.0, 0.6, 0.0]);
    assert_vec_close(
        composite_anchor,
        capsule_anchor,
        0.08,
        "dynamic composite target weld anchors",
    );
    quat_close(
        capsule_orientation,
        quat_mul(composite_orientation, unit_from_rotation(capsule_relative)),
        0.05,
        "dynamic composite target weld frame",
    );
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn oriented_joint_weld_respects_non_unit_owner_and_target_scale()
-> Result<(), Box<dyn std::error::Error>> {
    // Box and composite owners carry a (1, 2, 1) scale and a 90-degree Y
    // rotation; targets are an identity marker, a scaled+rotated static box and
    // a scaled+rotated dynamic box. Author-local anchors are scaled by the
    // owner's local scale, and target anchors come from the target's full world
    // transform (including its scale).
    let ry90 = axis_angle([0.0, 1.0, 0.0], std::f32::consts::FRAC_PI_2);
    let scale = [1.0, 2.0, 1.0];
    let mut scene = SceneGraph::new(8);

    // 1. Scaled/rotated box welded to an identity marker at (0, 3, 0).
    let marker = plain_target(&mut scene, [0.0, 3.0, 0.0], Quat::IDENTITY);
    let owner1 = box_scaled_at(&mut scene, [1.0, 1.0, 0.0], [0.6; 3], ry90, scale, 1.0, 0.6);
    // Body-frame anchor = [0.2, 0.25, 0.1] * (1, 2, 1) = [0.2, 0.5, 0.1];
    // target anchor world = [0, 2.5, 0]; R_y90 * anchor = (0.1, 0.5, -0.2).
    let expected_owner1 = [-0.1, 2.0, 0.2];
    scene.insert_component(
        owner1,
        weld(
            ObjectId("marker".into()),
            [0.0, -0.5, 0.0],
            [0.2, 0.25, 0.1],
            ry90,
        ),
    )?;

    // 2. Scaled/rotated box welded to a scaled+rotated static box.
    let static_target = static_box_scaled_at(&mut scene, [5.0, 3.0, 0.0], [0.8; 3], ry90, scale);
    let owner2 = box_scaled_at(&mut scene, [6.0, 1.0, 0.0], [0.6; 3], ry90, scale, 1.0, 0.6);
    // Static anchor: (5,3,0) + R_y90 * ((0.2,-0.3,0.1) * (1,2,1))
    // = (5,3,0) + (0.1,-0.6,-0.2) = (5.1, 2.4, -0.2).
    // Owner anchor in body frame = (0.1, 0.25, 0) * (1,2,1) = (0.1, 0.5, 0);
    // R_y90 * anchor = (0, 0.5, -0.1) -> center = (5.1, 1.9, -0.1).
    let expected_owner2 = [5.1, 1.9, -0.1];
    scene.insert_component(
        owner2,
        weld(
            ObjectId("static_target".into()),
            [0.2, -0.3, 0.1],
            [0.1, 0.25, 0.0],
            Quat::IDENTITY,
        ),
    )?;

    // 3. Scaled/rotated box welded to a scaled+rotated dynamic box (both move
    // until their anchors coincide; relative orientation is preserved).
    let body_target = box_scaled_at(&mut scene, [8.0, 2.0, 0.0], [0.8; 3], ry90, scale, 1.0, 0.6);
    let owner3 = box_scaled_at(&mut scene, [7.0, 1.0, 0.0], [0.6; 3], ry90, scale, 1.0, 0.6);
    scene.insert_component(
        owner3,
        weld(
            ObjectId("body_target".into()),
            [0.2, 0.3, 0.1],
            [0.1, 0.2, 0.0],
            Quat::IDENTITY,
        ),
    )?;

    // 4. Scaled composite root welded to an identity marker at (10, 3, 0):
    // composite anchors live in the authored root frame and scale with the root.
    let composite_marker = plain_target(&mut scene, [10.0, 3.0, 0.0], Quat::IDENTITY);
    let mut local = body_transform_3d([10.0, 1.0, 0.0]);
    local.rotation = ry90;
    local.scale = Vec3::from_array(scale);
    let composite = scene.spawn(None, local).unwrap();
    scene
        .insert_component(
            composite,
            crate::RigidComposite3D {
                parts: vec![crate::CompositePart3D {
                    center: [0.0; 3],
                    size: [0.8; 3],
                    ..Default::default()
                }],
                mass: 2.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    // Root-frame anchor (0.2, 0.25, 0.1) * (1, 2, 1) = (0.2, 0.5, 0.1);
    // target anchor world = (10, 2.5, 0); R_y90 * anchor = (0.1, 0.5, -0.2);
    // root = (9.9, 2.0, 0.2).
    let expected_composite_root = [9.9, 2.0, 0.2];
    scene.insert_component(
        composite,
        weld(
            ObjectId("composite_marker".into()),
            [0.0, -0.5, 0.0],
            [0.2, 0.25, 0.1],
            ry90,
        ),
    )?;

    let resolve = |id: &ObjectId| match id.0.as_str() {
        "marker" => Some(marker),
        "static_target" => Some(static_target),
        "body_target" => Some(body_target),
        "composite_marker" => Some(composite_marker),
        _ => None,
    };
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 12, resolve)?;
    assert!(physics.use_oriented_step());
    for _ in 0..40 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 16)?;
    }
    physics.validate_scene_positions(&scene)?;
    let (owner1_center, _, _) = physics.body_state(owner1).unwrap();
    assert_vec_close(
        owner1_center,
        expected_owner1,
        0.06,
        "scaled box owner center",
    );
    quat_close(
        physics.angular_state(owner1).unwrap().1,
        unit_from_rotation(ry90),
        0.03,
        "scaled box owner orientation",
    );
    let (owner2_center, _, _) = physics.body_state(owner2).unwrap();
    assert_vec_close(
        owner2_center,
        expected_owner2,
        0.06,
        "scaled static-target owner",
    );
    quat_close(
        physics.angular_state(owner2).unwrap().1,
        unit_from_rotation(ry90),
        0.03,
        "scaled static-target orientation",
    );
    let (owner3_center, _, _) = physics.body_state(owner3).unwrap();
    let (_, owner3_orientation) = physics.angular_state(owner3).unwrap();
    let (target_center, _, _) = physics.body_state(body_target).unwrap();
    let (_, target_orientation) = physics.angular_state(body_target).unwrap();
    let owner3_anchor = anchor_world(owner3_center, owner3_orientation, [0.1, 0.4, 0.0]);
    let target_anchor = anchor_world(target_center, target_orientation, [0.2, 0.6, 0.1]);
    assert_vec_close(
        owner3_anchor,
        target_anchor,
        0.08,
        "scaled body-body weld anchors",
    );
    quat_close(
        owner3_orientation,
        unit_from_rotation(ry90),
        0.03,
        "scaled body-body owner orientation",
    );
    quat_close(
        target_orientation,
        unit_from_rotation(ry90),
        0.03,
        "scaled body-body target orientation",
    );
    let (root, _, _) = physics.composite_state(composite).unwrap();
    assert_vec_close(root, expected_composite_root, 0.07, "scaled composite root");
    quat_close(
        physics.angular_state(composite).unwrap().1,
        unit_from_rotation(ry90),
        0.03,
        "scaled composite orientation",
    );
    let identify = |node: NodeId| match node {
        n if n == owner1 => Some(ObjectId("owner1".into())),
        n if n == owner2 => Some(ObjectId("owner2".into())),
        n if n == owner3 => Some(ObjectId("owner3".into())),
        n if n == body_target => Some(ObjectId("target".into())),
        n if n == composite => Some(ObjectId("frame".into())),
        _ => None,
    };
    assert_eq!(
        checkpoint_version(&physics.checkpoint(identify)?),
        8,
        "non-unit-scale oriented joint scene keeps the v8 joint layout"
    );
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn moving_platform_oriented_joint_does_not_degrade_rotated_bystander()
-> Result<(), Box<dyn std::error::Error>> {
    // Regression (P2): a scene oriented only through an unrelated tilted box
    // must not fall back to the legacy link tick on moving-platform ticks. The
    // bystander box would otherwise freeze at its authored rotation and rest
    // at the conservative AABB height (0.6785) instead of falling flat to
    // 0.5; the welded owner keeps following the platform pose.
    let mut scene = SceneGraph::new(5);
    let _floor = static_box_at(
        &mut scene,
        [0.0, -0.5, 0.0],
        [20.0, 1.0, 20.0],
        Quat::IDENTITY,
    );
    let platform = scene
        .spawn(None, body_transform_3d([0.0, 3.0, 0.0]))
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
        [0.0, 2.0, 0.0],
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
            [0.0, 1.0, 0.0],
            Quat::IDENTITY,
        ),
    )?;
    let bystander = box_at(
        &mut scene,
        [4.0, 1.5, 0.0],
        [1.0; 3],
        axis_angle([0.0, 0.0, 1.0], 0.5),
        1.0,
        0.6,
    );
    let resolve = |id: &ObjectId| (id.0 == "platform").then_some(platform);
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 6, resolve)?;
    assert!(physics.use_oriented_step());
    assert!(
        !physics.legacy_safe_for_moving_support(&scene)?,
        "a rotated non-jointed bystander must keep the oriented joint tick"
    );
    let dt = 1.0 / 60.0;
    let still = crate::PlatformMotion::default();
    assert!(!physics.has_moving_support(&scene, Some(&still))?);
    let mut last_dx = 0.0_f32;
    for _ in 0..90 {
        let motion = crate::step_kinematic_bodies(&mut scene, None, dt)?;
        let dx = scene.local(platform)?.translation.x;
        assert!(physics.has_moving_support(&scene, Some(&motion))?);
        assert!(!physics.legacy_safe_for_moving_support(&scene)?);
        physics.step_with_platform(&mut scene, [0.0, -9.81, 0.0], dt, 8, Some(&motion))?;
        last_dx = dx;
    }
    physics.validate_scene_positions(&scene)?;
    // Welded owner follows the platform pose and inherits its velocity through
    // the moving world anchor: the oriented tick is continuous, not a
    // position-only projection.
    let (center, velocity, _) = physics.body_state(owner).unwrap();
    assert!(
        (center[0] - f64::from(last_dx)).abs() < 0.06,
        "welded owner should follow the platform: center={center:?} dx={last_dx}"
    );
    assert!(
        (center[1] - 2.0).abs() < 0.06,
        "welded owner height should be preserved: {center:?}"
    );
    assert!(
        (velocity[0] - 0.6).abs() < 0.15,
        "oriented moving-platform tick must inherit the platform velocity: velocity={velocity:?}"
    );
    // The bystander falls and settles flat on the floor at y ~ 0.5 (not the
    // legacy AABB rest 0.6785 with the authored 0.5 rad rotation frozen).
    let (bystander_center, bystander_velocity, _) = physics.body_state(bystander).unwrap();
    let (_, bystander_orientation) = physics.angular_state(bystander).unwrap();
    let bystander_angle = quat_angle_between(bystander_orientation, [0.0, 0.0, 0.0, 1.0]);
    assert!(
        bystander_center[1] > 0.42 && bystander_center[1] < 0.60,
        "tilted bystander was degraded by a legacy tick: center={bystander_center:?}"
    );
    assert!(
        bystander_center[1] < 0.6,
        "bystander rested at the legacy AABB height 0.6785: {bystander_center:?}"
    );
    assert!(
        bystander_angle < 0.2,
        "bystander orientation stayed frozen at the authored 0.5 rad: angle={bystander_angle}"
    );
    assert!(
        bystander_velocity[1].abs() < 0.1,
        "bystander should be at rest on the floor: velocity={bystander_velocity:?}"
    );
    let identify = |node: NodeId| match node {
        n if n == owner => Some(ObjectId("box".into())),
        n if n == bystander => Some(ObjectId("bystander".into())),
        _ => None,
    };
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 8);
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn moving_platform_legacy_fallback_requires_legacy_safe_state()
-> Result<(), Box<dyn std::error::Error>> {
    // A sticky-oriented but fully legacy-safe joint scene (axis-aligned owner,
    // identity weld/target, no oriented bystanders or statics) keeps the
    // round-22 moving-support legacy fallback, which carries the platform
    // velocity; stationary ticks use oriented joints and hold the weld.
    let mut scene = SceneGraph::new(4);
    let platform = scene
        .spawn(None, body_transform_3d([0.0, 3.0, 0.0]))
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
        [0.0, 2.0, 0.0],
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
            [0.0, 1.0, 0.0],
            Quat::IDENTITY,
        ),
    )?;
    let resolve = |id: &ObjectId| (id.0 == "platform").then_some(platform);
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 4, resolve)?;
    assert!(!physics.use_oriented_step());
    assert!(physics.legacy_safe_for_moving_support(&scene)?);
    let dt = 1.0 / 60.0;
    // Enter sticky oriented joint mode, then reset the angular state so the
    // scene is legacy-safe again while the sticky flag remains set.
    assert!(physics.apply_torque(owner, [0.0, 0.0, 1.0], dt)?);
    assert!(physics.set_angular_velocity(owner, [0.0; 3])?);
    assert!(physics.use_oriented_step());
    assert!(physics.legacy_safe_for_moving_support(&scene)?);
    let motion = crate::step_kinematic_bodies(&mut scene, None, dt)?;
    let dx = scene.local(platform)?.translation.x;
    assert!((dx - 0.6 * dt as f32).abs() < 1e-4, "platform dx={dx}");
    assert!(physics.has_moving_support(&scene, Some(&motion))?);
    let before = physics.body_state(owner).unwrap();
    physics.step_with_platform(&mut scene, [0.0; 3], dt, 8, Some(&motion))?;
    physics.validate_scene_positions(&scene)?;
    let (center, velocity, _) = physics.body_state(owner).unwrap();
    assert!(
        (center[0] - f64::from(dx)).abs() < 0.03,
        "welded owner should follow the platform: center={center:?} dx={dx}"
    );
    assert!(
        (center[1] - before.0[1]).abs() < 0.03,
        "owner height must be preserved: before={before:?} center={center:?}"
    );
    assert!(
        (velocity[0] - 0.6).abs() < 0.15,
        "legacy support fallback should carry the platform velocity: velocity={velocity:?}"
    );
    let identify = |node: NodeId| (node == owner).then(|| ObjectId("box".into()));
    assert_eq!(checkpoint_version(&physics.checkpoint(identify)?), 8);

    // Stop the platform: the next tick has no moving support and runs oriented
    // joints with a fixed anchor, which holds the weld and decelerates the
    // owner (the platform is no longer moving).
    let mut kinematic = *scene
        .component::<crate::KinematicBody>(platform)?
        .ok_or("missing kinematic body")?;
    kinematic.velocity_m_s = [0.0; 3];
    scene.insert_component(platform, kinematic)?;
    let rest_motion = crate::step_kinematic_bodies(&mut scene, None, dt)?;
    assert!(!physics.has_moving_support(&scene, Some(&rest_motion))?);
    let x_before = physics.body_state(owner).unwrap().0[0];
    physics.step_with_platform(&mut scene, [0.0; 3], dt, 8, Some(&rest_motion))?;
    physics.validate_scene_positions(&scene)?;
    let (center, velocity, _) = physics.body_state(owner).unwrap();
    assert!(
        (center[0] - x_before).abs() < 0.08,
        "stationary oriented-joint tick should hold the weld: center={center:?} before_x={x_before}"
    );
    assert!(
        velocity[0].abs() < 0.15,
        "stationary oriented joint tick should decelerate the owner: velocity={velocity:?}"
    );
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn legacy_safe_for_moving_support_rejects_bystanders_and_rotated_targets()
-> Result<(), Box<dyn std::error::Error>> {
    // Build a baseline welded scene: axis-aligned identity owner, axis-aligned
    // floor + kinematic platform anchor, no oriented bystanders.
    let make_scene = |variant: &str| -> Result<
        (SceneGraph, NodeId, NodeId, Scene3dPhysics),
        Box<dyn std::error::Error>,
    > {
        let mut scene = SceneGraph::new(6);
        let _floor = static_box_at(
            &mut scene,
            [0.0, -0.5, 0.0],
            [20.0, 1.0, 20.0],
            Quat::IDENTITY,
        );
        let mut platform_local = body_transform_3d([0.0, 3.0, 0.0]);
        let rotated_platform = matches!(
            variant,
            "rotated-target" | "rotated-platform" | "weld-rotated-target"
        );
        if rotated_platform {
            platform_local.rotation = axis_angle([0.0, 0.0, 1.0], 0.4);
        }
        let platform = scene.spawn(None, platform_local).unwrap();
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
        let target = if variant == "rotated-parent" {
            let mut parent_local = body_transform_3d([0.0, 3.0, 0.0]);
            parent_local.rotation = axis_angle([0.0, 0.0, 1.0], 0.4);
            let parent = scene.spawn(None, parent_local).unwrap();
            scene
                .spawn(Some(parent), body_transform_3d([0.0; 3]))
                .unwrap()
        } else {
            platform
        };
        let owner = box_at(
            &mut scene,
            [0.0, 2.0, 0.0],
            [1.0; 3],
            Quat::IDENTITY,
            1.0,
            0.6,
        );
        let joint = if variant == "weld-rotated-target" {
            // Weld whose authored relative rotation compensates the rotated
            // target, so the constrained world rotation is identity (the joint
            // itself is legacy-compatible); only the target frame rotation
            // makes the legacy fallback unsafe.
            weld(
                ObjectId("target".into()),
                [0.0; 3],
                [0.0, 1.0, 0.0],
                axis_angle([0.0, 0.0, 1.0], -0.4),
            )
        } else if matches!(
            variant,
            "rotated-target" | "rotated-parent" | "rotated-platform"
        ) {
            spring(ObjectId("target".into()), [0.0; 3], [0.0, 1.0, 0.0], 1.0)
        } else {
            weld(
                ObjectId("target".into()),
                [0.0; 3],
                [0.0, 1.0, 0.0],
                Quat::IDENTITY,
            )
        };
        scene.insert_component(owner, joint)?;
        if variant == "spinning-sphere" {
            let sphere = sphere_at(&mut scene, [4.0, 1.5, 0.0], 0.3, 1.0);
            let _ = sphere;
        }
        let resolve = |id: &ObjectId| (id.0 == "target").then_some(target);
        let physics = Scene3dPhysics::build_with_joints(&scene, 8, resolve)?;
        Ok((scene, platform, owner, physics))
    };

    // Baseline: legacy-safe.
    let (scene, _platform, _owner, physics) = make_scene("baseline")?;
    assert!(physics.legacy_safe_for_moving_support(&scene)?);

    // Non-jointed rotated/angular dynamic bystanders disable the fallback.
    for (variant, prepare) in [
        ("bystander-box", 0u8),
        ("bystander-capsule", 0),
        ("bystander-sphere", 1),
        ("spinning-sphere", 2),
    ] {
        let mut scene = SceneGraph::new(8);
        let _floor = static_box_at(
            &mut scene,
            [0.0, -0.5, 0.0],
            [20.0, 1.0, 20.0],
            Quat::IDENTITY,
        );
        let platform = scene
            .spawn(None, body_transform_3d([0.0, 3.0, 0.0]))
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
            [0.0, 2.0, 0.0],
            [1.0; 3],
            Quat::IDENTITY,
            1.0,
            0.6,
        );
        scene.insert_component(
            owner,
            weld(
                ObjectId("target".into()),
                [0.0; 3],
                [0.0, 1.0, 0.0],
                Quat::IDENTITY,
            ),
        )?;
        let bystander = match variant {
            "bystander-box" => box_at(
                &mut scene,
                [4.0, 1.5, 0.0],
                [1.0; 3],
                axis_angle([0.0, 0.0, 1.0], 0.5),
                1.0,
                0.6,
            ),
            "bystander-capsule" => capsule_at(
                &mut scene,
                [4.0, 1.5, 0.0],
                axis_angle([0.0, 1.0, 0.0], 0.5),
                0.25,
                0.5,
                1.0,
                0.6,
            ),
            _ => sphere_at(&mut scene, [4.0, 1.5, 0.0], 0.3, 1.0),
        };
        let resolve = |id: &ObjectId| (id.0 == "target").then_some(platform);
        let mut physics = Scene3dPhysics::build_with_joints(&scene, 8, resolve)?;
        if variant == "spinning-sphere" {
            assert!(physics.apply_torque(bystander, [0.0, 0.0, 4.0], 0.1)?);
        }
        if variant == "bystander-sphere" {
            // An identity, non-spinning sphere is translation-only in both
            // paths and stays legacy-safe.
            assert!(physics.legacy_safe_for_moving_support(&scene)?);
        } else {
            assert!(
                !physics.legacy_safe_for_moving_support(&scene)?,
                "{variant}: oriented bystander must disable the legacy moving-support fallback"
            );
        }
        let _ = prepare;
    }

    // Rotated target frame, rotated parent and rotated kinematic anchor with a
    // legacy-compatible spring joint disable the fallback.
    for variant in ["rotated-target", "rotated-parent", "rotated-platform"] {
        let (scene, _platform, _owner, physics) = make_scene(variant)?;
        assert!(
            !physics.legacy_safe_for_moving_support(&scene)?,
            "{variant}: rotated target/parent/anchor must disable the legacy fallback"
        );
    }

    // End-to-end: a legacy-compatible compensating weld to a rotated kinematic
    // anchor (target frame rotation is the only oriented property) enters
    // sticky oriented mode and on a moving tick follows the platform pose and
    // inherits its velocity through the moving world anchor.
    let (mut scene, platform, owner, mut physics) = make_scene("weld-rotated-target")?;
    assert!(
        !physics.legacy_safe_for_moving_support(&scene)?,
        "rotated target frame must disable the legacy fallback"
    );
    let dt = 1.0 / 60.0;
    // Build is legacy (compensating weld constrained rotation is identity);
    // force sticky oriented mode then reset the angular state.
    assert!(!physics.use_oriented_step());
    assert!(physics.apply_torque(owner, [0.0, 0.0, 1.0], dt)?);
    assert!(physics.set_angular_velocity(owner, [0.0; 3])?);
    assert!(physics.use_oriented_step());
    assert!(!physics.legacy_safe_for_moving_support(&scene)?);
    let motion = crate::step_kinematic_bodies(&mut scene, None, dt)?;
    let dx = scene.local(platform)?.translation.x;
    assert!(physics.has_moving_support(&scene, Some(&motion))?);
    let before = physics.body_state(owner).unwrap();
    physics.step_with_platform(&mut scene, [0.0; 3], dt, 12, Some(&motion))?;
    physics.validate_scene_positions(&scene)?;
    let (center, velocity, _) = physics.body_state(owner).unwrap();
    let (_, orientation) = physics.angular_state(owner).unwrap();
    assert!(
        (center[0] - f64::from(dx)).abs() < 0.05,
        "compensating weld should follow the rotated target anchor: center={center:?} dx={dx}"
    );
    assert!(
        (center[1] - before.0[1]).abs() < 0.08,
        "compensating weld should preserve height: before={before:?} center={center:?}"
    );
    assert!(
        (velocity[0] - 0.6).abs() < 0.15,
        "oriented moving-platform tick must inherit the platform velocity: velocity={velocity:?}"
    );
    assert!(
        quat_angle_between(orientation, [0.0, 0.0, 0.0, 1.0]) < 0.08,
        "compensating weld should keep the owner world-identity: {orientation:?}"
    );
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn rotated_target_free_hinge_runs_oriented_and_matches_static_target()
-> Result<(), Box<dyn std::error::Error>> {
    // A free hinge whose target frame is rotated is not an axis-aligned legacy
    // point-link: the authored target-space axis is rotated into world space
    // (and even a rotation about the axis itself makes the free twist differ
    // from the legacy frozen-rotation fallback). It must enter oriented joint
    // mode (v8), simulate the hinge, and match the same pose authored as a
    // rotated static target; an unconvertible mesh must reject it.
    let build = |target_rot: Quat,
                 static_target: bool,
                 parented: bool,
                 mesh: Option<bool>|
     -> Result<
        (SceneGraph, NodeId, NodeId, Scene3dPhysics),
        Box<dyn std::error::Error>,
    > {
        let mut scene = SceneGraph::new(5);
        if let Some(valid) = mesh {
            let mesh_node = scene
                .spawn(None, body_transform_3d([100.0, 0.0, 0.0]))
                .unwrap();
            let triangles = if valid {
                vec![
                    [[-1.0, 0.0, -1.0], [1.0, 0.0, -1.0], [1.0, 0.0, 1.0]],
                    [[-1.0, 0.0, -1.0], [1.0, 0.0, 1.0], [-1.0, 0.0, 1.0]],
                ]
            } else {
                vec![[[-1.0, 0.0, -1.0], [0.0, 0.0, -1.0], [1.0, 0.0, -1.0]]]
            };
            scene
                .insert_component(mesh_node, crate::TriangleMesh3D { triangles })
                .unwrap();
        }
        let target = if static_target {
            static_box_at(&mut scene, [0.0, 3.0, 0.0], [0.5; 3], target_rot)
        } else if parented {
            let mut parent_local = body_transform_3d([0.0, 3.0, 0.0]);
            parent_local.rotation = target_rot;
            let parent = scene.spawn(None, parent_local).unwrap();
            scene
                .spawn(Some(parent), body_transform_3d([0.0; 3]))
                .unwrap()
        } else {
            plain_target(&mut scene, [0.0, 3.0, 0.0], target_rot)
        };
        let owner = box_at(
            &mut scene,
            [0.0, 2.0, 0.0],
            [1.0; 3],
            Quat::IDENTITY,
            1.0,
            0.6,
        );
        scene.insert_component(
            owner,
            hinge(
                ObjectId("target".into()),
                [0.0; 3],
                [0.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
                -std::f32::consts::PI,
                std::f32::consts::PI,
                0.0,
                0.0,
            ),
        )?;
        let resolve = |id: &ObjectId| (id.0 == "target").then_some(target);
        let physics = Scene3dPhysics::build_with_joints(&scene, 6, resolve)?;
        Ok((scene, target, owner, physics))
    };

    for (label, target_rot) in [
        ("tilted about Z", axis_angle([0.0, 0.0, 1.0], 0.5)),
        (
            "rotated about the hinge axis Y",
            axis_angle([0.0, 1.0, 0.0], 0.5),
        ),
        ("tilted about X", axis_angle([1.0, 0.0, 0.0], 0.4)),
    ] {
        // Marker, rotated parent and rotated static target all reach the same
        // oriented v8 trajectory.
        let (mut marker_scene, _m, marker_owner, mut marker) =
            build(target_rot, false, false, None)?;
        assert!(
            marker.use_oriented_step(),
            "{label}: rotated-target free hinge must enter oriented joint mode"
        );
        let (mut parent_scene, _p, parent_owner, mut parented) =
            build(target_rot, false, true, None)?;
        assert!(parented.use_oriented_step(), "{label}: parented target");
        let (mut static_scene, _s, static_owner, mut static_physics) =
            build(target_rot, true, false, None)?;
        assert!(static_physics.use_oriented_step(), "{label}: static target");
        for _ in 0..90 {
            marker.step(&mut marker_scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
            parented.step(&mut parent_scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
            static_physics.step(&mut static_scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)?;
        }
        marker.validate_scene_positions(&marker_scene)?;
        parented.validate_scene_positions(&parent_scene)?;
        static_physics.validate_scene_positions(&static_scene)?;
        let identify =
            |owner: NodeId| move |node: NodeId| (node == owner).then(|| ObjectId("box".into()));
        let marker_saved = marker.checkpoint(identify(marker_owner))?;
        let parented_saved = parented.checkpoint(identify(parent_owner))?;
        let static_saved = static_physics.checkpoint(identify(static_owner))?;
        assert_eq!(
            checkpoint_version(&marker_saved),
            8,
            "{label}: marker layout"
        );
        assert_eq!(
            marker_saved, parented_saved,
            "{label}: parented target must match marker"
        );
        assert_eq!(
            marker_saved, static_saved,
            "{label}: static target must match marker"
        );
        let (center, _, _) = marker.body_state(marker_owner).unwrap();
        let (_, orientation) = marker.angular_state(marker_owner).unwrap();
        let anchor = anchor_world(center, orientation, [0.0, 1.0, 0.0]);
        assert_vec_close(
            anchor,
            [0.0, 3.0, 0.0],
            0.08,
            &format!("{label}: hinge anchor"),
        );
        // Tilted targets: not the frozen legacy fallback — the owner aligns to
        // the tilted hinge axis/target frame (at least 0.1 rad away from
        // identity). A rotation about the vertical hinge axis leaves the
        // hanging body symmetric under gravity, so it stays at identity while
        // still running the oriented v8 hinge (checked above and against the
        // static target).
        let angle = quat_angle_between(orientation, [0.0, 0.0, 0.0, 1.0]);
        if label != "rotated about the hinge axis Y" {
            assert!(
                angle > 0.1,
                "{label}: rotated-target free hinge must simulate alignment, not freeze: angle={angle}"
            );
        }
    }

    // Identity target + free vertical hinge stays on the legacy v2 layout.
    let (scene, _target, owner, physics) = build(Quat::IDENTITY, false, false, None)?;
    assert!(!physics.use_oriented_step());
    assert_eq!(
        checkpoint_version(&physics.checkpoint(|n| (n == owner).then(|| ObjectId("box".into())))?),
        2
    );
    let _ = scene;

    // Unconvertible mesh: a rotated-target free hinge is an oriented feature
    // and is rejected by preflight and build instead of silently running the
    // frozen legacy point-link.
    for (label, target_rot) in [
        ("tilted about Z", axis_angle([0.0, 0.0, 1.0], 0.5)),
        ("rotated about Y", axis_angle([0.0, 1.0, 0.0], 0.5)),
    ] {
        let mut scene = SceneGraph::new(4);
        let mesh_node = scene
            .spawn(None, body_transform_3d([100.0, 0.0, 0.0]))
            .unwrap();
        scene
            .insert_component(
                mesh_node,
                crate::TriangleMesh3D {
                    triangles: vec![[[-1.0, 0.0, -1.0], [0.0, 0.0, -1.0], [1.0, 0.0, -1.0]]],
                },
            )
            .unwrap();
        let target = plain_target(&mut scene, [0.0, 3.0, 0.0], target_rot);
        let owner = box_at(
            &mut scene,
            [0.0, 2.0, 0.0],
            [1.0; 3],
            Quat::IDENTITY,
            1.0,
            0.6,
        );
        scene.insert_component(
            owner,
            hinge(
                ObjectId("target".into()),
                [0.0; 3],
                [0.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
                -std::f32::consts::PI,
                std::f32::consts::PI,
                0.0,
                0.0,
            ),
        )?;
        let resolve = |id: &ObjectId| (id.0 == "target").then_some(target);
        let preflight = crate::validate_physics_joints(&scene, resolve)
            .expect_err("rotated-target hinge on unconvertible mesh must be rejected");
        assert!(
            preflight.contains("oriented joint features require a convertible triangle mesh"),
            "{label} preflight: {preflight}"
        );
        let error = Scene3dPhysics::build_with_joints(&scene, 4, resolve)
            .expect_err("rotated-target hinge on unconvertible mesh must be rejected");
        assert!(
            error
                .to_string()
                .contains("oriented joint features require a convertible triangle mesh"),
            "{label} build: {error}"
        );
    }
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn moving_platform_oriented_owners_inherit_velocity() -> Result<(), Box<dyn std::error::Error>> {
    let dt = 1.0 / 60.0;
    let speed = 0.6;
    // 1. Oriented hinge: rotated box hanging from a moving pivot.
    {
        let mut scene = SceneGraph::new(4);
        let platform = kinematic_platform(
            &mut scene,
            [0.0, 2.0, 0.0],
            Quat::IDENTITY,
            [speed, 0.0, 0.0],
        );
        // Owner rotated about Z by 0.3 with its local [0,0.5,0] arm pointing at
        // the pivot at the platform centre [0,2,0].
        let rotation = axis_angle([0.0, 0.0, 1.0], 0.3);
        let arm = quat_rotate(
            [
                rotation.x as f64,
                rotation.y as f64,
                rotation.z as f64,
                rotation.w as f64,
            ],
            [0.0, 0.5, 0.0],
        );
        let center = [-arm[0] as f32, 2.0 - arm[1] as f32, 0.0];
        let owner = box_at(&mut scene, center, [1.0; 3], rotation, 1.0, 0.6);
        scene.insert_component(
            owner,
            hinge(
                ObjectId("platform".into()),
                [0.0; 3],
                [0.0, 0.5, 0.0],
                [0.0, 0.0, 1.0],
                -0.6,
                0.6,
                0.0,
                0.0,
            ),
        )?;
        let resolve = |id: &ObjectId| (id.0 == "platform").then_some(platform);
        let mut physics = Scene3dPhysics::build_with_joints(&scene, 6, resolve)?;
        assert!(physics.use_oriented_step());
        assert!(!physics.legacy_safe_for_moving_support(&scene)?);
        let mut last_dx = 0.0_f32;
        for _ in 0..90 {
            let motion = crate::step_kinematic_bodies(&mut scene, None, dt)?;
            assert!(physics.has_moving_support(&scene, Some(&motion))?);
            physics.step_with_platform(&mut scene, [0.0, -9.81, 0.0], dt, 8, Some(&motion))?;
            last_dx = scene.local(platform)?.translation.x;
        }
        physics.validate_scene_positions(&scene)?;
        let (center, velocity, _) = physics.body_state(owner).unwrap();
        let (_, orientation) = physics.angular_state(owner).unwrap();
        let pivot = anchor_world(center, orientation, [0.0, 0.5, 0.0]);
        assert_vec_close(
            pivot,
            [f64::from(last_dx), 2.0, 0.0],
            0.08,
            "rotated hinge pivot tracks moving platform",
        );
        // A free-ish hinge also swings, so the centre-of-mass velocity is the
        // inherited platform velocity plus the hinge's rotational contribution;
        // it must clearly exceed the stationary value and stay bounded.
        assert!(
            velocity[0] > 0.3 && velocity[0] < 1.7,
            "hinged rotated owner inherits platform velocity: {velocity:?}"
        );
        assert!(
            center[0] > 0.3 && center[0] < 1.4,
            "hinged owner follows the platform: {center:?}"
        );
    }
    // 2. Tilted capsule welded to a moving platform: the capsule inherits the
    // platform velocity and its orientation is driven to the target frame.
    {
        let mut scene = SceneGraph::new(4);
        let platform = kinematic_platform(
            &mut scene,
            [0.0, 2.0, 0.0],
            Quat::IDENTITY,
            [speed, 0.0, 0.0],
        );
        let capsule = capsule_at(
            &mut scene,
            [0.0, 1.0, 0.0],
            axis_angle([1.0, 0.0, 0.0], 0.35),
            0.25,
            0.4,
            1.0,
            0.6,
        );
        scene.insert_component(
            capsule,
            weld(
                ObjectId("platform".into()),
                [0.0, -1.0, 0.0],
                [0.0; 3],
                Quat::IDENTITY,
            ),
        )?;
        let resolve = |id: &ObjectId| (id.0 == "platform").then_some(platform);
        let mut physics = Scene3dPhysics::build_with_joints(&scene, 6, resolve)?;
        assert!(physics.use_oriented_step());
        assert!(!physics.legacy_safe_for_moving_support(&scene)?);
        let mut last_dx = 0.0_f32;
        for _ in 0..90 {
            let motion = crate::step_kinematic_bodies(&mut scene, None, dt)?;
            physics.step_with_platform(&mut scene, [0.0, -9.81, 0.0], dt, 8, Some(&motion))?;
            last_dx = scene.local(platform)?.translation.x;
        }
        physics.validate_scene_positions(&scene)?;
        let (center, velocity, _) = physics.capsule_state(capsule).unwrap();
        let (_, orientation) = physics.angular_state(capsule).unwrap();
        assert_vec_close(
            center,
            [f64::from(last_dx), 1.0, 0.0],
            0.08,
            "welded tilted capsule tracks moving platform",
        );
        assert!(
            (velocity[0] - speed).abs() < 0.2,
            "welded tilted capsule inherits platform velocity: {velocity:?}"
        );
        assert!(
            quat_angle_between(orientation, [0.0, 0.0, 0.0, 1.0]) < 0.08,
            "weld drives the tilted capsule to the platform frame: {orientation:?}"
        );
    }
    // 3. Extended composite owner (capsule + rotated box parts) welded to a
    // moving platform.
    {
        let mut scene = SceneGraph::new(4);
        let platform = kinematic_platform(
            &mut scene,
            [0.0, 3.0, 0.0],
            Quat::IDENTITY,
            [speed, 0.0, 0.0],
        );
        let owner = scene
            .spawn(None, body_transform_3d([0.0, 2.0, 0.0]))
            .unwrap();
        scene.insert_component(
            owner,
            crate::RigidComposite3D {
                parts: vec![
                    crate::CompositePart3D {
                        center: [-0.5, 0.0, 0.0],
                        size: [1.0; 3],
                        local_rotation: axis_angle([0.0, 0.0, 1.0], 0.3).to_array(),
                        ..Default::default()
                    },
                    crate::CompositePart3D {
                        center: [0.5, 0.0, 0.0],
                        shape: crate::CompositePartShape3D::Capsule,
                        radius: 0.25,
                        half_height: 0.4,
                        ..Default::default()
                    },
                ],
                mass: 2.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )?;
        scene.insert_component(
            owner,
            weld(
                ObjectId("platform".into()),
                [0.0, -1.0, 0.0],
                [0.0; 3],
                Quat::IDENTITY,
            ),
        )?;
        let resolve = |id: &ObjectId| (id.0 == "platform").then_some(platform);
        let mut physics = Scene3dPhysics::build_with_joints(&scene, 6, resolve)?;
        assert!(physics.composite_parts_extended);
        assert!(!physics.legacy_safe_for_moving_support(&scene)?);
        let mut last_dx = 0.0_f32;
        for _ in 0..90 {
            let motion = crate::step_kinematic_bodies(&mut scene, None, dt)?;
            physics.step_with_platform(&mut scene, [0.0, -9.81, 0.0], dt, 8, Some(&motion))?;
            last_dx = scene.local(platform)?.translation.x;
        }
        physics.validate_scene_positions(&scene)?;
        let (root, velocity, _) = physics.composite_state(owner).unwrap();
        assert_vec_close(
            root,
            [f64::from(last_dx), 2.0, 0.0],
            0.08,
            "welded extended composite tracks moving platform",
        );
        assert!(
            (velocity[0] - speed).abs() < 0.2,
            "welded extended composite inherits platform velocity: {velocity:?}"
        );
    }
    // 4. Oriented spring (rotated box owner) with damping relative to the
    // moving anchor. At rest length with the anchor moving away, damping must
    // already pull the body toward the anchor on the first tick (an absolute
    // velocity damping term would see zero relative speed and only the tiny
    // one-tick extension would act). The body is then dragged along and
    // inherits the anchor velocity.
    {
        let mut scene = SceneGraph::new(4);
        let platform = kinematic_platform(
            &mut scene,
            [0.0, 1.0, 0.0],
            Quat::IDENTITY,
            [speed, 0.0, 0.0],
        );
        let owner = box_at(
            &mut scene,
            [-1.0, 1.0, 0.0],
            [1.0; 3],
            axis_angle([1.0, 0.0, 0.0], 0.25),
            1.0,
            0.6,
        );
        scene.insert_component(
            owner,
            spring(ObjectId("platform".into()), [0.0; 3], [0.0; 3], 1.0),
        )?;
        let resolve = |id: &ObjectId| (id.0 == "platform").then_some(platform);
        let mut physics = Scene3dPhysics::build_with_joints(&scene, 6, resolve)?;
        assert!(physics.use_oriented_step());
        assert!(!physics.legacy_safe_for_moving_support(&scene)?);
        let motion = crate::step_kinematic_bodies(&mut scene, None, dt)?;
        assert!(physics.has_moving_support(&scene, Some(&motion))?);
        physics.step_with_platform(&mut scene, [0.0, 0.0, 0.0], dt, 12, Some(&motion))?;
        let (_, first_velocity, _) = physics.body_state(owner).unwrap();
        assert!(
            first_velocity[0] > 0.04,
            "spring damping must use the relative anchor velocity on the first tick: {first_velocity:?}"
        );
        let mut last_dx = scene.local(platform)?.translation.x;
        for _ in 0..120 {
            let motion = crate::step_kinematic_bodies(&mut scene, None, dt)?;
            physics.step_with_platform(&mut scene, [0.0, 0.0, 0.0], dt, 12, Some(&motion))?;
            last_dx = scene.local(platform)?.translation.x;
        }
        physics.validate_scene_positions(&scene)?;
        let (center, velocity, _) = physics.body_state(owner).unwrap();
        let dx = f64::from(last_dx);
        let distance =
            ((center[0] - dx).powi(2) + (center[1] - 1.0).powi(2) + center[2].powi(2)).sqrt();
        assert!(
            (distance - 1.0).abs() < 0.35,
            "spring-dragged owner stays near the rest length: center={center:?} dx={dx} distance={distance}"
        );
        assert!(
            center[0] > 0.2,
            "spring-dragged owner follows the moving anchor: center={center:?} dx={dx}"
        );
        assert!(
            velocity[0] > 0.15,
            "spring-dragged oriented owner inherits anchor motion: {velocity:?}"
        );
    }
    Ok(())
}

#[test]
fn moving_platform_yaw_inherits_tangential_velocity_and_angular_velocity()
-> Result<(), Box<dyn std::error::Error>> {
    let dt = 1.0 / 60.0;
    let omega = 1.2_f32;
    let mut scene = SceneGraph::new(5);
    let platform = kinematic_platform(&mut scene, [0.0, 1.0, 0.0], Quat::IDENTITY, [0.0; 3]);
    scene.insert_component(
        platform,
        crate::KinematicRotation {
            angular_velocity_y_rad_s: f64::from(omega),
        },
    )?;
    let marker = scene
        .spawn(Some(platform), body_transform_3d([1.0, 0.0, 0.0]))
        .unwrap();
    // Owner centre hangs 0.5 m below the marker anchor; owner frame is welded
    // to the rotating marker frame.
    let owner = box_at(
        &mut scene,
        [1.0, 0.5, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    scene.insert_component(
        owner,
        weld(
            ObjectId("marker".into()),
            [0.0; 3],
            [0.0, 0.5, 0.0],
            Quat::IDENTITY,
        ),
    )?;
    let resolve = |id: &ObjectId| (id.0 == "marker").then_some(marker);
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 6, resolve)?;
    let mut last_theta = 0.0_f32;
    for _ in 0..90 {
        let motion = crate::step_kinematic_bodies(&mut scene, None, dt)?;
        assert!(physics.has_moving_support(&scene, Some(&motion))?);
        // As soon as the platform yaws, the target world frame is non-identity,
        // so the legacy moving-support fallback is rejected and the oriented
        // joint tick runs with a moving world anchor (anchor + frame velocity).
        assert!(
            !physics.legacy_safe_for_moving_support(&scene)?,
            "a rotating target frame must keep the oriented joint tick"
        );
        physics.step_with_platform(&mut scene, [0.0, 0.0, 0.0], dt, 12, Some(&motion))?;
        last_theta = scene
            .local(platform)?
            .rotation
            .to_euler(glam::EulerRot::XYZ)
            .1;
    }
    physics.validate_scene_positions(&scene)?;
    let (center, velocity, _) = physics.body_state(owner).unwrap();
    let (angular, orientation) = physics.angular_state(owner).unwrap();
    let theta = f64::from(omega) * 90.0 * dt;
    let expected_frame = Quat::from_rotation_y((f64::from(omega) * 90.0 * dt) as f32);
    // Target marker starts at [1,1,0] (platform [0,1,0] + local x) and yaws
    // about the platform root's Y axis; the owner arm is [0,-0.5,0] in the
    // rotating frame (Y rotation leaves it unchanged).
    let marker_world = [theta.cos(), 1.0, -theta.sin()];
    let owner_arm = [0.0, -0.5, 0.0];
    let expected_center = [
        marker_world[0] + owner_arm[0],
        marker_world[1] + owner_arm[1],
        marker_world[2] + owner_arm[2],
    ];
    assert_vec_close(center, expected_center, 0.12, "yawed welded owner centre");
    assert!(
        quat_angle_between(orientation, unit_from_rotation(expected_frame)) < 0.1,
        "owner orientation follows the yawed target frame: {orientation:?} vs {expected_frame:?}"
    );
    assert!(
        (angular[1] - f64::from(omega)).abs() < 0.15,
        "owner inherits the platform angular velocity: {angular:?}"
    );
    // v = omega x (center - platform root [0,1,0]) for omega = [0,omega,0].
    let r = [
        expected_center[0],
        expected_center[1] - 1.0,
        expected_center[2],
    ];
    let expected_velocity = [f64::from(omega) * r[2], 0.0, -f64::from(omega) * r[0]];
    assert_vec_close(
        velocity,
        expected_velocity,
        0.25,
        "owner inherits the platform tangential velocity",
    );
    assert!(
        (center[0] - expected_center[0]).abs() < 0.12,
        "owner tracks the rotated marker: center={center:?} theta={last_theta}"
    );
    Ok(())
}

#[test]
fn moving_platform_oriented_joint_scene_is_deterministic() -> Result<(), Box<dyn std::error::Error>>
{
    let dt = 1.0 / 60.0;
    let run = || -> Result<([f64; 3], [f64; 3], [f64; 4], [f64; 3]), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(5);
        let platform =
            kinematic_platform(&mut scene, [0.0, 2.0, 0.0], Quat::IDENTITY, [0.6, 0.0, 0.0]);
        let owner = box_at(
            &mut scene,
            [0.0, 1.0, 0.0],
            [1.0; 3],
            axis_angle([1.0, 0.0, 0.0], 0.3),
            1.0,
            0.6,
        );
        scene.insert_component(
            owner,
            hinge(
                ObjectId("platform".into()),
                [0.0, 0.0, 0.0],
                [0.0, 0.5, 0.0],
                [0.0, 0.0, 1.0],
                -0.23,
                0.23,
                0.8,
                3.0,
            ),
        )?;
        let resolve = |id: &ObjectId| (id.0 == "platform").then_some(platform);
        let mut physics = Scene3dPhysics::build_with_joints(&scene, 6, resolve)?;
        for _ in 0..90 {
            let motion = crate::step_kinematic_bodies(&mut scene, None, dt)?;
            physics.step_with_platform(&mut scene, [0.0, -9.81, 0.0], dt, 8, Some(&motion))?;
        }
        let (center, velocity, _) = physics.body_state(owner).unwrap();
        let (_, orientation) = physics.angular_state(owner).unwrap();
        let (_, _, _) = physics.body_state(owner).unwrap();
        let (angular, _) = physics.angular_state(owner).unwrap();
        Ok((center, velocity, orientation, angular))
    };
    let first = run()?;
    let second = run()?;
    assert_eq!(
        first, second,
        "moving-platform oriented joint scene must be deterministic"
    );
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn oriented_joint_chain_sleeps_wakes_via_commands_and_checkpoints_sleep_bits()
-> Result<(), Box<dyn std::error::Error>> {
    let dt = 1.0 / 60.0;
    let mut scene = SceneGraph::new(8);
    let _floor = static_box_at(
        &mut scene,
        [0.0, -0.5, 0.0],
        [20.0, 1.0, 20.0],
        Quat::IDENTITY,
    );
    let anchor = plain_target(&mut scene, [0.0, 2.25, 0.0], Quat::IDENTITY);
    // A tilted dynamic bystander forces the oriented joint tick from the start
    // and rests on the floor.
    let bystander = box_at(
        &mut scene,
        [4.0, 1.5, 0.0],
        [1.0; 3],
        axis_angle([0.0, 0.0, 1.0], 0.5),
        1.0,
        0.6,
    );
    let chain_a = box_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        [0.5; 3],
        Quat::IDENTITY,
        0.5,
        0.6,
    );
    let chain_b = box_at(
        &mut scene,
        [0.0, 1.5, 0.0],
        [0.5; 3],
        Quat::IDENTITY,
        0.5,
        0.6,
    );
    let chain_c = box_at(
        &mut scene,
        [0.0, 1.0, 0.0],
        [0.5; 3],
        Quat::IDENTITY,
        0.5,
        0.6,
    );
    // A hinged head with two welded bodies below: the head may swing about
    // the fixed pivot while B and C follow its frame.
    scene.insert_component(
        chain_a,
        hinge(
            ObjectId("anchor".into()),
            [0.0; 3],
            [0.0, 0.25, 0.0],
            [0.0, 0.0, 1.0],
            -3.0,
            3.0,
            0.0,
            0.0,
        ),
    )?;
    scene.insert_component(
        chain_b,
        weld(
            ObjectId("chain_a".into()),
            [0.0, -0.25, 0.0],
            [0.0, 0.25, 0.0],
            Quat::IDENTITY,
        ),
    )?;
    scene.insert_component(
        chain_c,
        weld(
            ObjectId("chain_b".into()),
            [0.0, -0.25, 0.0],
            [0.0, 0.25, 0.0],
            Quat::IDENTITY,
        ),
    )?;
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "anchor" => Some(anchor),
        "chain_a" => Some(chain_a),
        "chain_b" => Some(chain_b),
        "chain_c" => Some(chain_c),
        "bystander" => Some(bystander),
        _ => None,
    };
    let identify = |node: NodeId| match node {
        n if n == chain_a => Some(ObjectId("chain_a".into())),
        n if n == chain_b => Some(ObjectId("chain_b".into())),
        n if n == chain_c => Some(ObjectId("chain_c".into())),
        n if n == bystander => Some(ObjectId("bystander".into())),
        _ => None,
    };
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 6, resolve)?;
    assert!(physics.use_oriented_step());
    // The bystander falls onto the floor and sleeps; the hanging chain sleeps
    // immediately and does not drift while the bystander settles.
    for _ in 0..300 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], dt, 12)?;
    }
    physics.validate_scene_positions(&scene)?;
    assert_eq!(physics.is_sleeping(bystander), Some(true));
    for owner in [chain_a, chain_b, chain_c] {
        assert_eq!(
            physics.is_sleeping(owner),
            Some(true),
            "hanging jointed chain body must sleep at rest"
        );
    }
    let states = [chain_a, chain_b, chain_c].map(|owner| {
        (
            physics.body_state(owner).unwrap(),
            physics.angular_state(owner).unwrap(),
        )
    });
    let saved = physics.checkpoint(identify)?;
    let wire = serde_json::to_value(&saved)?;
    assert_eq!(wire["version"], 8);
    for name in ["chain_a", "chain_b", "chain_c"] {
        let record = wire["bodies"]
            .as_array()
            .expect("bodies")
            .iter()
            .find(|record| record["owner"] == name)
            .unwrap_or_else(|| panic!("checkpoint record for {name}"));
        let parts = record["parts"].as_array().expect("parts");
        assert!(
            !parts.is_empty() && parts.iter().all(|part| part["sleeping"] == true),
            "{name} checkpoint must carry sleeping=true in every part: {record}"
        );
        assert!(
            parts.iter().all(
                |part| part["angular_velocity"]
                    .as_array()
                    .is_some_and(|values| values
                        .iter()
                        .all(|value| value.as_f64().is_some_and(|v| v == 0.0)))
            ),
            "{name} sleeping checkpoint must have zero angular velocity"
        );
    }
    // Sleeping bodies do not drift or jitter.
    for _ in 0..20 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], dt, 12)?;
    }
    assert_eq!(physics.checkpoint(identify)?, saved);
    // Restore preserves the sleeping bits and continues bit-exactly.
    let mut restored = Scene3dPhysics::build_with_joints(&scene, 10, resolve)?;
    restored.restore(&saved, resolve)?;
    for owner in [chain_a, chain_b, chain_c] {
        assert_eq!(restored.is_sleeping(owner), Some(true));
    }
    for (owner, (body, angular)) in [chain_a, chain_b, chain_c].into_iter().zip(states) {
        assert_eq!(restored.body_state(owner).unwrap(), body);
        assert_eq!(restored.angular_state(owner).unwrap(), angular);
    }
    for _ in 0..20 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], dt, 12)?;
        restored.step(&mut scene, [0.0, -9.81, 0.0], dt, 12)?;
        assert_eq!(
            physics.checkpoint(identify)?,
            restored.checkpoint(identify)?
        );
    }
    let assert_all_awake = |physics: &Scene3dPhysics, label: &str| {
        for (index, owner) in [chain_a, chain_b, chain_c].into_iter().enumerate() {
            assert_eq!(
                physics.is_sleeping(owner),
                Some(false),
                "{label}: body {index} must wake through the joint island; state={:?}",
                physics.body_state(owner)
            );
        }
    };
    // 1. Impulse on the tail swings the hinged chain.
    restored.restore(&saved, resolve)?;
    restored.apply_impulse(chain_c, [0.4, 0.0, 0.0])?;
    restored.step(&mut scene, [0.0, -9.81, 0.0], dt, 12)?;
    assert_all_awake(&restored, "apply_impulse on tail");
    let tail_after = restored.body_state(chain_c).unwrap();
    assert!(
        tail_after.0 != states[2].0.0,
        "impulse-woken tail must move: before={:?} after={:?}",
        states[2].0,
        tail_after
    );
    // 2. Linear velocity on the middle body wakes and swings the island.
    restored.restore(&saved, resolve)?;
    restored.set_linear_velocity(chain_b, [0.4, 0.0, 0.0])?;
    restored.step(&mut scene, [0.0, -9.81, 0.0], dt, 12)?;
    assert_all_awake(&restored, "set_linear_velocity on middle");
    // 3. Re-orienting the hinged head tilts the chain away from equilibrium.
    restored.restore(&saved, resolve)?;
    let tilted = axis_angle([0.0, 0.0, 1.0], 0.2).to_array().map(f64::from);
    restored.set_orientation(chain_a, tilted)?;
    assert_eq!(restored.is_sleeping(chain_a), Some(false));
    restored.step(&mut scene, [0.0, -9.81, 0.0], dt, 12)?;
    assert_all_awake(&restored, "set_orientation on head");
    let (_, tilted_orientation) = restored.angular_state(chain_a).unwrap();
    assert!(
        physics::oriented_3d::quat_angle_between(
            tilted_orientation,
            unit_from_rotation(Quat::IDENTITY)
        ) > 0.04,
        "orientation command should persist through the hinge: {tilted_orientation:?}"
    );

    // 4. set_angular_velocity on a body hinged at its centre of mass spins it
    // freely about the hinge axis; the body sleeps at rest and stays awake
    // while its spin keeps the hinge unsettled.
    let mut spin_scene = SceneGraph::new(8);
    let _spin_floor = static_box_at(
        &mut spin_scene,
        [0.0, -0.5, 0.0],
        [20.0, 1.0, 20.0],
        Quat::IDENTITY,
    );
    let spin_anchor = plain_target(&mut spin_scene, [0.0, 2.0, 0.0], Quat::IDENTITY);
    let _spin_bystander = box_at(
        &mut spin_scene,
        [4.0, 1.5, 0.0],
        [1.0; 3],
        axis_angle([0.0, 0.0, 1.0], 0.5),
        1.0,
        0.6,
    );
    let spin_body = box_at(
        &mut spin_scene,
        [0.0, 2.0, 0.0],
        [0.5; 3],
        Quat::IDENTITY,
        0.5,
        0.6,
    );
    spin_scene.insert_component(
        spin_body,
        hinge(
            ObjectId("spin_anchor".into()),
            [0.0; 3],
            [0.0; 3],
            [0.0, 0.0, 1.0],
            -4.0,
            4.0,
            0.0,
            0.0,
        ),
    )?;
    let spin_resolve = |id: &ObjectId| match id.0.as_str() {
        "spin_anchor" => Some(spin_anchor),
        "spin_body" => Some(spin_body),
        _ => None,
    };
    let mut spin_physics = Scene3dPhysics::build_with_joints(&spin_scene, 6, spin_resolve)?;
    assert!(spin_physics.use_oriented_step());
    for _ in 0..300 {
        spin_physics.step(&mut spin_scene, [0.0, -9.81, 0.0], dt, 12)?;
    }
    assert_eq!(spin_physics.is_sleeping(spin_body), Some(true));
    spin_physics.set_angular_velocity(spin_body, [0.0, 0.0, 0.6])?;
    assert_eq!(spin_physics.is_sleeping(spin_body), Some(false));
    for _ in 0..3 {
        spin_physics.step(&mut spin_scene, [0.0, -9.81, 0.0], dt, 12)?;
    }
    assert_eq!(
        spin_physics.is_sleeping(spin_body),
        Some(false),
        "freely spinning hinge body must stay awake"
    );
    let (spin_angular, _) = spin_physics.angular_state(spin_body).unwrap();
    assert!(
        (spin_angular[2] - 0.6).abs() < 0.15,
        "angular velocity command should persist about the free hinge axis: {spin_angular:?}"
    );
    spin_physics.validate_scene_positions(&spin_scene)?;

    // 5. set_translation on a spring bob stretches the spring; the body is
    // woken by the command and the static-load probe keeps it awake while the
    // spring is out of equilibrium.
    let mut spring_scene = SceneGraph::new(8);
    let _spring_floor = static_box_at(
        &mut spring_scene,
        [0.0, -0.5, 0.0],
        [20.0, 1.0, 20.0],
        Quat::IDENTITY,
    );
    let spring_anchor = plain_target(&mut spring_scene, [0.0, 3.0, 0.0], Quat::IDENTITY);
    let _spring_bystander = box_at(
        &mut spring_scene,
        [4.0, 1.5, 0.0],
        [1.0; 3],
        axis_angle([0.0, 0.0, 1.0], 0.5),
        1.0,
        0.6,
    );
    let equilibrium_y = 3.0_f32 - 1.0 - 9.81 / 100.0;
    let bob = box_at(
        &mut spring_scene,
        [0.0, equilibrium_y, 0.0],
        [0.5; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    spring_scene.insert_component(
        bob,
        PhysicsJoint {
            target: ObjectId("spring_anchor".into()),
            target_anchor: [0.0; 3],
            local_anchor: [0.0; 3],
            kind: PhysicsJointKind::DistanceSpring {
                rest_length: 1.0,
                stiffness: 100.0,
                damping: 25.0,
            },
        },
    )?;
    let spring_resolve = |id: &ObjectId| match id.0.as_str() {
        "spring_anchor" => Some(spring_anchor),
        "bob" => Some(bob),
        _ => None,
    };
    let mut spring_physics = Scene3dPhysics::build_with_joints(&spring_scene, 6, spring_resolve)?;
    assert!(spring_physics.use_oriented_step());
    for _ in 0..300 {
        spring_physics.step(&mut spring_scene, [0.0, -9.81, 0.0], dt, 12)?;
    }
    assert_eq!(spring_physics.is_sleeping(bob), Some(true));
    let resting = spring_physics.body_state(bob).unwrap().0;
    spring_physics.set_translation(bob, [0.3, 1.8, 0.0])?;
    assert_eq!(spring_physics.is_sleeping(bob), Some(false));
    for _ in 0..3 {
        spring_physics.step(&mut spring_scene, [0.0, -9.81, 0.0], dt, 12)?;
    }
    assert_eq!(
        spring_physics.is_sleeping(bob),
        Some(false),
        "stretched spring bob must stay awake until near equilibrium"
    );
    assert!(
        spring_physics.body_state(bob).unwrap().0 != resting,
        "translated spring bob must move under the spring force"
    );
    spring_physics.validate_scene_positions(&spring_scene)?;
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn oriented_joint_chain_inherits_moving_and_yawing_platform_motion()
-> Result<(), Box<dyn std::error::Error>> {
    let dt = 1.0 / 60.0;
    // 1. Translating platform with a hanging three-body weld chain.
    {
        let speed = 0.6;
        let mut scene = SceneGraph::new(10);
        let _floor = static_box_at(
            &mut scene,
            [0.0, -0.5, 0.0],
            [40.0, 1.0, 40.0],
            Quat::IDENTITY,
        );
        let platform = kinematic_platform(
            &mut scene,
            [0.0, 4.0, 0.0],
            Quat::IDENTITY,
            [speed, 0.0, 0.0],
        );
        // A tilted bystander forces the oriented joint tick from the start.
        let _bystander = box_at(
            &mut scene,
            [8.0, 1.5, 0.0],
            [1.0; 3],
            axis_angle([0.0, 0.0, 1.0], 0.5),
            1.0,
            0.6,
        );
        let chain_a = box_at(
            &mut scene,
            [0.0, 3.0, 0.0],
            [0.5; 3],
            Quat::IDENTITY,
            0.8,
            0.6,
        );
        let chain_b = box_at(
            &mut scene,
            [0.0, 2.0, 0.0],
            [0.5; 3],
            Quat::IDENTITY,
            0.8,
            0.6,
        );
        let chain_c = box_at(
            &mut scene,
            [0.0, 1.0, 0.0],
            [0.5; 3],
            Quat::IDENTITY,
            0.8,
            0.6,
        );
        scene.insert_component(
            chain_a,
            weld(
                ObjectId("platform".into()),
                [0.0, -0.5, 0.0],
                [0.0, 0.5, 0.0],
                Quat::IDENTITY,
            ),
        )?;
        scene.insert_component(
            chain_b,
            weld(
                ObjectId("chain_a".into()),
                [0.0, -0.5, 0.0],
                [0.0, 0.5, 0.0],
                Quat::IDENTITY,
            ),
        )?;
        scene.insert_component(
            chain_c,
            weld(
                ObjectId("chain_b".into()),
                [0.0, -0.5, 0.0],
                [0.0, 0.5, 0.0],
                Quat::IDENTITY,
            ),
        )?;
        let resolve = |id: &ObjectId| match id.0.as_str() {
            "platform" => Some(platform),
            "chain_a" => Some(chain_a),
            "chain_b" => Some(chain_b),
            "chain_c" => Some(chain_c),
            _ => None,
        };
        let mut physics = Scene3dPhysics::build_with_joints(&scene, 8, resolve)?;
        assert!(physics.use_oriented_step());
        assert!(!physics.legacy_safe_for_moving_support(&scene)?);
        for _ in 0..60 {
            let motion = crate::step_kinematic_bodies(&mut scene, None, dt)?;
            assert!(physics.has_moving_support(&scene, Some(&motion))?);
            physics.step_with_platform(&mut scene, [0.0, -9.81, 0.0], dt, 8, Some(&motion))?;
        }
        physics.validate_scene_positions(&scene)?;
        let platform_x = f64::from(scene.local(platform)?.translation.x);
        assert!(
            (platform_x - speed).abs() < 0.1,
            "platform should travel at the scripted speed: {platform_x}"
        );
        for (owner, expected_y) in [(chain_a, 3.0), (chain_b, 2.0), (chain_c, 1.0)] {
            let (center, velocity, _) = physics.body_state(owner).unwrap();
            assert_vec_close(
                center,
                [platform_x, expected_y, 0.0],
                0.12,
                "hanging chain body follows moving platform",
            );
            assert_vec_close(
                velocity,
                [speed, 0.0, 0.0],
                0.2,
                "hanging chain body inherits platform velocity",
            );
            assert_eq!(
                physics.is_sleeping(owner),
                Some(false),
                "chain following a moving platform must stay awake"
            );
        }
    }
    // 2. Yawing platform: the marker frame rotates about the platform root and
    // carries a radial three-body weld chain; all bodies inherit the angular
    // velocity and tangential speed through two dynamic welds.
    {
        let omega = 1.2_f32;
        let mut scene = SceneGraph::new(10);
        let _floor = static_box_at(
            &mut scene,
            [0.0, -0.5, 0.0],
            [40.0, 1.0, 40.0],
            Quat::IDENTITY,
        );
        let platform = kinematic_platform(&mut scene, [0.0, 1.0, 0.0], Quat::IDENTITY, [0.0; 3]);
        scene.insert_component(
            platform,
            crate::KinematicRotation {
                angular_velocity_y_rad_s: f64::from(omega),
            },
        )?;
        let marker = scene
            .spawn(Some(platform), body_transform_3d([1.0, 0.0, 0.0]))
            .unwrap();
        let _bystander = box_at(
            &mut scene,
            [8.0, 1.5, 0.0],
            [1.0; 3],
            axis_angle([0.0, 0.0, 1.0], 0.5),
            1.0,
            0.6,
        );
        let chain_a = box_at(
            &mut scene,
            [1.5, 1.0, 0.0],
            [0.5; 3],
            Quat::IDENTITY,
            0.8,
            0.6,
        );
        let chain_b = box_at(
            &mut scene,
            [2.5, 1.0, 0.0],
            [0.5; 3],
            Quat::IDENTITY,
            0.8,
            0.6,
        );
        let chain_c = box_at(
            &mut scene,
            [3.5, 1.0, 0.0],
            [0.5; 3],
            Quat::IDENTITY,
            0.8,
            0.6,
        );
        scene.insert_component(
            chain_a,
            weld(
                ObjectId("marker".into()),
                [0.0; 3],
                [-0.5, 0.0, 0.0],
                Quat::IDENTITY,
            ),
        )?;
        scene.insert_component(
            chain_b,
            weld(
                ObjectId("chain_a".into()),
                [0.5, 0.0, 0.0],
                [-0.5, 0.0, 0.0],
                Quat::IDENTITY,
            ),
        )?;
        scene.insert_component(
            chain_c,
            weld(
                ObjectId("chain_b".into()),
                [0.5, 0.0, 0.0],
                [-0.5, 0.0, 0.0],
                Quat::IDENTITY,
            ),
        )?;
        let resolve = |id: &ObjectId| match id.0.as_str() {
            "marker" => Some(marker),
            "chain_a" => Some(chain_a),
            "chain_b" => Some(chain_b),
            "chain_c" => Some(chain_c),
            _ => None,
        };
        let mut physics = Scene3dPhysics::build_with_joints(&scene, 8, resolve)?;
        for _ in 0..90 {
            let motion = crate::step_kinematic_bodies(&mut scene, None, dt)?;
            assert!(physics.has_moving_support(&scene, Some(&motion))?);
            assert!(
                !physics.legacy_safe_for_moving_support(&scene)?,
                "a rotating target frame must keep the oriented joint tick"
            );
            physics.step_with_platform(&mut scene, [0.0, 0.0, 0.0], dt, 12, Some(&motion))?;
        }
        physics.validate_scene_positions(&scene)?;
        let omega_f64 = f64::from(omega);
        let theta = omega_f64 * 90.0 * dt;
        let expected_frame = unit_from_rotation(Quat::from_rotation_y(theta as f32));
        for (owner, radius) in [(chain_a, 1.5), (chain_b, 2.5), (chain_c, 3.5)] {
            let (center, velocity, _) = physics.body_state(owner).unwrap();
            let (angular, orientation) = physics.angular_state(owner).unwrap();
            let expected_center = [radius * theta.cos(), 1.0, -radius * theta.sin()];
            assert_vec_close(
                center,
                expected_center,
                0.16,
                "yaw chain body orbits the platform root",
            );
            assert!(
                (angular[1] - omega_f64).abs() < 0.16,
                "yaw chain body inherits angular velocity: {angular:?}"
            );
            let expected_velocity = [
                -radius * omega_f64 * theta.sin(),
                0.0,
                -radius * omega_f64 * theta.cos(),
            ];
            assert_vec_close(
                velocity,
                expected_velocity,
                0.35,
                "yaw chain body inherits tangential velocity",
            );
            assert!(
                quat_angle_between(orientation, expected_frame) < 0.12,
                "yaw chain body follows the rotating target frame: {orientation:?} vs {expected_frame:?}"
            );
            assert_eq!(
                physics.is_sleeping(owner),
                Some(false),
                "yaw chain body must stay awake"
            );
        }
    }
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn oriented_joint_mixed_rigid_spring_islands_sleep_and_checkpoint_bits()
-> Result<(), Box<dyn std::error::Error>> {
    let dt = 1.0 / 60.0;
    // 1. Fixed anchor + welded anchor body + equilibrium spring bob.
    {
        let mut scene = SceneGraph::new(8);
        let _floor = static_box_at(
            &mut scene,
            [0.0, -0.5, 0.0],
            [20.0, 1.0, 20.0],
            Quat::IDENTITY,
        );
        let anchor = plain_target(&mut scene, [0.0, 3.0, 0.0], Quat::IDENTITY);
        let bystander = box_at(
            &mut scene,
            [6.0, 1.5, 0.0],
            [1.0; 3],
            axis_angle([0.0, 0.0, 1.0], 0.5),
            1.0,
            0.6,
        );
        let anchor_body = box_at(
            &mut scene,
            [0.0, 2.5, 0.0],
            [0.5; 3],
            Quat::IDENTITY,
            0.5,
            0.6,
        );
        let bob_y = 2.5_f32 - 1.0 - 9.81 / 100.0;
        let bob = box_at(
            &mut scene,
            [0.0, bob_y, 0.0],
            [0.5; 3],
            Quat::IDENTITY,
            1.0,
            0.6,
        );
        scene.insert_component(
            anchor_body,
            weld(
                ObjectId("mixed_anchor".into()),
                [0.0; 3],
                [0.0, 0.5, 0.0],
                Quat::IDENTITY,
            ),
        )?;
        scene.insert_component(
            bob,
            PhysicsJoint {
                target: ObjectId("mixed_anchor_body".into()),
                target_anchor: [0.0; 3],
                local_anchor: [0.0; 3],
                kind: PhysicsJointKind::DistanceSpring {
                    rest_length: 1.0,
                    stiffness: 100.0,
                    damping: 25.0,
                },
            },
        )?;
        let resolve = |id: &ObjectId| match id.0.as_str() {
            "mixed_anchor" => Some(anchor),
            "mixed_anchor_body" => Some(anchor_body),
            "mixed_bob" => Some(bob),
            "mixed_bystander" => Some(bystander),
            _ => None,
        };
        let identify = |node: NodeId| match node {
            n if n == anchor_body => Some(ObjectId("mixed_anchor_body".into())),
            n if n == bob => Some(ObjectId("mixed_bob".into())),
            n if n == bystander => Some(ObjectId("mixed_bystander".into())),
            _ => None,
        };
        let mut physics = Scene3dPhysics::build_with_joints(&scene, 8, resolve)?;
        assert!(physics.use_oriented_step());
        for _ in 0..300 {
            physics.step(&mut scene, [0.0, -9.81, 0.0], dt, 12)?;
        }
        physics.validate_scene_positions(&scene)?;
        for owner in [anchor_body, bob] {
            assert_eq!(
                physics.is_sleeping(owner),
                Some(true),
                "mixed fixed-anchor + spring island must sleep"
            );
        }
        let saved = physics.checkpoint(identify)?;
        assert_eq!(checkpoint_version(&saved), 8);
        let wire = serde_json::to_value(&saved)?;
        for name in ["mixed_anchor_body", "mixed_bob"] {
            let record = wire["bodies"]
                .as_array()
                .expect("bodies")
                .iter()
                .find(|record| record["owner"] == name)
                .unwrap_or_else(|| panic!("checkpoint record for {name}"));
            assert!(
                record["parts"]
                    .as_array()
                    .expect("parts")
                    .iter()
                    .all(|part| part["sleeping"] == true),
                "{name} v8 checkpoint must carry sleeping=true: {record}"
            );
        }
        let resting = [
            physics.body_state(anchor_body).unwrap(),
            physics.body_state(bob).unwrap(),
        ];
        for _ in 0..20 {
            physics.step(&mut scene, [0.0, -9.81, 0.0], dt, 12)?;
        }
        assert_eq!(
            [
                physics.body_state(anchor_body).unwrap(),
                physics.body_state(bob).unwrap()
            ],
            resting,
            "sleeping mixed anchor+spring island must not drift"
        );
        assert_eq!(physics.checkpoint(identify)?, saved);
        let mut restored = Scene3dPhysics::build_with_joints(&scene, 10, resolve)?;
        restored.restore(&saved, resolve)?;
        for owner in [anchor_body, bob] {
            assert_eq!(restored.is_sleeping(owner), Some(true));
        }
        for _ in 0..20 {
            restored.step(&mut scene, [0.0, -9.81, 0.0], dt, 12)?;
            assert_eq!(
                physics.checkpoint(identify)?,
                restored.checkpoint(identify)?
            );
        }
    }
    // 2. Floor wide box + welded side box above the floor + zero-force spring.
    {
        let mut scene = SceneGraph::new(8);
        let _floor = static_box_at(
            &mut scene,
            [0.0, -0.5, 0.0],
            [20.0, 1.0, 20.0],
            Quat::IDENTITY,
        );
        let spring_point = plain_target(&mut scene, [2.3, 2.0, 0.0], Quat::IDENTITY);
        let bystander = box_at(
            &mut scene,
            [8.0, 1.5, 0.0],
            [1.0; 3],
            axis_angle([0.0, 0.0, 1.0], 0.5),
            1.0,
            0.6,
        );
        let wide = box_at(
            &mut scene,
            [0.0, 0.5, 0.0],
            [4.0, 1.0, 1.0],
            Quat::IDENTITY,
            4.0,
            0.6,
        );
        let side = box_at(
            &mut scene,
            [2.3, 0.8, 0.0],
            [0.6; 3],
            Quat::IDENTITY,
            0.5,
            0.6,
        );
        scene.insert_component(
            side,
            weld(
                ObjectId("mixed_wide".into()),
                [2.0, 0.3, 0.0],
                [-0.3, 0.0, 0.0],
                Quat::IDENTITY,
            ),
        )?;
        // Zero-force spring: rest length equals the initial distance 1.2.
        scene.insert_component(
            side,
            PhysicsJoint {
                target: ObjectId("mixed_spring_point".into()),
                target_anchor: [0.0; 3],
                local_anchor: [0.0; 3],
                kind: PhysicsJointKind::DistanceSpring {
                    rest_length: 1.2,
                    stiffness: 100.0,
                    damping: 5.0,
                },
            },
        )?;
        let resolve = |id: &ObjectId| match id.0.as_str() {
            "mixed_wide" => Some(wide),
            "mixed_side" => Some(side),
            "mixed_spring_point" => Some(spring_point),
            "mixed_bystander_floor" => Some(bystander),
            _ => None,
        };
        let identify = |node: NodeId| match node {
            n if n == wide => Some(ObjectId("mixed_wide".into())),
            n if n == side => Some(ObjectId("mixed_side".into())),
            n if n == bystander => Some(ObjectId("mixed_bystander_floor".into())),
            _ => None,
        };
        let mut physics = Scene3dPhysics::build_with_joints(&scene, 8, resolve)?;
        assert!(physics.use_oriented_step());
        for _ in 0..300 {
            physics.step(&mut scene, [0.0, -9.81, 0.0], dt, 12)?;
        }
        physics.validate_scene_positions(&scene)?;
        for owner in [wide, side] {
            assert_eq!(
                physics.is_sleeping(owner),
                Some(true),
                "floor/weld/zero-force-spring mixed island must sleep"
            );
        }
        let saved = physics.checkpoint(identify)?;
        let wire = serde_json::to_value(&saved)?;
        for name in ["mixed_wide", "mixed_side"] {
            let record = wire["bodies"]
                .as_array()
                .expect("bodies")
                .iter()
                .find(|record| record["owner"] == name)
                .unwrap_or_else(|| panic!("checkpoint record for {name}"));
            assert!(
                record["parts"]
                    .as_array()
                    .expect("parts")
                    .iter()
                    .all(|part| part["sleeping"] == true),
                "{name} v8 checkpoint must carry sleeping=true: {record}"
            );
        }
        let resting = [
            physics.body_state(wide).unwrap(),
            physics.body_state(side).unwrap(),
        ];
        for _ in 0..20 {
            physics.step(&mut scene, [0.0, -9.81, 0.0], dt, 12)?;
        }
        assert_eq!(
            [
                physics.body_state(wide).unwrap(),
                physics.body_state(side).unwrap()
            ],
            resting,
            "sleeping floor/weld/spring island must not drift"
        );
        assert_eq!(physics.checkpoint(identify)?, saved);
    }
    Ok(())
}
