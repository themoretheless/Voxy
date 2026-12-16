//! Scene-level tests for the oriented static triangle-mesh path: exact mesh
//! contacts for boxes/capsules/spheres/composites, slopes, seams and valleys,
//! CCD, mixed statics, angular API, checkpoint v7, legacy mesh restores,
//! oriented queries, rebinds and joint fallback.
use super::*;
use physics::math::{norm, scale};
use physics::oriented_3d::{ObbBody3D, quat_angle_between, quat_from_axis_angle, quat_rotate};
use physics::oriented_capsule_3d::OrientedCapsuleBody3D;
use physics::oriented_composite_3d::{
    CompositeBodies3D, CompositePart, CompositeStatics3D, CompositeWorldShape,
    OrientedCompositeBody3D, step_oriented_scene_with_mesh_3d_ccd,
};
use physics::oriented_triangle_3d::TriangleMesh3D;
use physics::sphere_3d::SphereBody3D;
use voxy_scene::ObjectId;

fn flat_floor_mesh(scene: &mut SceneGraph, center: [f32; 3], rotation: Quat, half: f32) -> NodeId {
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

fn wall_mesh(scene: &mut SceneGraph, center: [f32; 3], rotation: Quat, half: f32) -> NodeId {
    let mut local = body_transform_3d(center);
    local.rotation = rotation;
    let owner = scene.spawn(None, local).unwrap();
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

fn single_composite(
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
                parts: vec![crate::CompositePart3D {
                    center: [0.0; 3],
                    size: [1.0; 3],
                    ..Default::default()
                }],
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

fn normalized(rotation: Quat) -> [f64; 4] {
    physics::oriented_3d::quat_normalize(rotation.to_array().map(f64::from)).unwrap()
}

fn assert_close(actual: [f64; 3], expected: [f64; 3], tolerance: f64, what: &str) {
    for axis in 0..3 {
        assert!(
            (actual[axis] - expected[axis]).abs() <= tolerance,
            "{what}[{axis}]: actual={actual:?} expected={expected:?}"
        );
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_scene_orients_boxes_capsules_spheres_and_composites_on_floor() {
    let mut scene = SceneGraph::new(6);
    let _floor = flat_floor_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 8.0);
    let box_owner = box_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        [1.0; 3],
        Quat::from_rotation_x(0.5),
        1.0,
        0.6,
    );
    // A flush horizontal capsule dropped a short distance sleeps; a capsule
    // dropped with tilt still rests on its side at radius height (it may keep
    // slowly rolling on its rounded end cap: a rolling-resistance residual).
    let flat_capsule = capsule_at(
        &mut scene,
        [3.0, 0.45, 0.0],
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let tilted_capsule = capsule_at(
        &mut scene,
        [-6.0, 2.0, 0.0],
        Quat::from_rotation_x(0.5),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let ball = sphere_at(&mut scene, [-3.0, 1.5, 0.0], 0.5, 1.0);
    let composite = bar(
        &mut scene,
        [6.0, 2.0, 0.0],
        Quat::from_rotation_x(0.5),
        2.0,
        0.6,
    );
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(physics.use_oriented_step());
    assert!(physics.mesh_available());
    for _ in 0..420 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    // Rotated box falls flat on the mesh floor.
    let (box_center, _, box_sleeping) = physics.body_state(box_owner).unwrap();
    assert!((box_center[1] - 0.5).abs() < 0.06, "box={box_center:?}");
    let (_, box_orientation) = physics.angular_state(box_owner).unwrap();
    assert!(
        quat_angle_between(box_orientation, [0.0, 0.0, 0.0, 1.0]) < 0.08,
        "box orientation={box_orientation:?}"
    );
    assert!(box_sleeping);
    // Flush capsule lies at radius height and sleeps.
    let (flat_center, _, flat_sleeping) = physics.capsule_state(flat_capsule).unwrap();
    assert!(
        (flat_center[1] - 0.3).abs() < 0.06,
        "flat capsule={flat_center:?}"
    );
    assert!(flat_sleeping);
    // Tilted capsule rests on its side at radius height with low residual speed.
    let (tilted_center, tilted_velocity, _) = physics.capsule_state(tilted_capsule).unwrap();
    assert!(
        (tilted_center[1] - 0.3).abs() < 0.08,
        "tilted capsule={tilted_center:?}"
    );
    let (omega, orientation) = physics.angular_state(tilted_capsule).unwrap();
    let axis = quat_rotate(orientation, [0.0, 1.0, 0.0]);
    assert!(axis[1].abs() < 0.1, "tilted capsule axis={axis:?}");
    assert!(
        tilted_velocity.iter().all(|value| value.abs() < 0.05)
            && omega.iter().all(|value| value.abs() < 0.05),
        "tilted capsule residual motion: v={tilted_velocity:?} w={omega:?}"
    );
    // Sphere rests on the mesh floor.
    let (ball_center, _, ball_sleeping) = physics.sphere_state(ball).unwrap();
    assert!((ball_center[1] - 0.5).abs() < 0.06, "ball={ball_center:?}");
    assert!(ball_sleeping);
    // Composite bar settles flat on the mesh floor.
    let (composite_center, _, composite_sleeping) = physics.composite_state(composite).unwrap();
    assert!(
        (composite_center[1] - 0.5).abs() < 0.06,
        "composite={composite_center:?}"
    );
    let (_, composite_orientation) = physics.angular_state(composite).unwrap();
    assert!(
        quat_angle_between(composite_orientation, [0.0, 0.0, 0.0, 1.0]) < 0.08,
        "composite orientation={composite_orientation:?}"
    );
    assert!(composite_sleeping);
    physics.validate_scene_positions(&scene).unwrap();
    // A rebuilt solver reads the published rotations and remains in oriented
    // mesh mode; checkpoint uses v7.
    let rebuilt = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(rebuilt.use_oriented_step());
    rebuilt.validate_scene_positions(&scene).unwrap();
    let identify = |node: NodeId| match node {
        n if n == box_owner => Some(ObjectId("box".into())),
        n if n == composite => Some(ObjectId("frame".into())),
        n if n == flat_capsule => Some(ObjectId("flat".into())),
        n if n == tilted_capsule => Some(ObjectId("tilted".into())),
        n if n == ball => Some(ObjectId("ball".into())),
        _ => None,
    };
    let wire = serde_json::to_value(physics.checkpoint(identify).unwrap()).unwrap();
    assert_eq!(wire["version"], 7);
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_seams_and_valley_contact_rest_and_sleep() {
    // Bodies resting across the diagonal seam of a two-triangle floor.
    let mut scene = SceneGraph::new(4);
    let _floor = flat_floor_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 8.0);
    let seam_capsule = capsule_at(
        &mut scene,
        [0.0, 0.45, 0.0],
        Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let seam_box = box_at(
        &mut scene,
        [3.0, 2.0, -3.0],
        [1.0; 3],
        Quat::from_rotation_z(0.4),
        1.0,
        0.6,
    );
    let seam_composite = bar(
        &mut scene,
        [-3.0, 2.0, 3.0],
        Quat::from_rotation_x(0.4),
        2.0,
        0.6,
    );
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(physics.use_oriented_step());
    for _ in 0..420 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    let (capsule_center, _, capsule_sleeping) = physics.capsule_state(seam_capsule).unwrap();
    assert!(
        (capsule_center[1] - 0.3).abs() < 0.06,
        "capsule={capsule_center:?}"
    );
    assert!(capsule_sleeping, "seam capsule should sleep");
    let (box_center, _, box_sleeping) = physics.body_state(seam_box).unwrap();
    assert!((box_center[1] - 0.5).abs() < 0.06, "box={box_center:?}");
    assert!(box_sleeping, "seam box should sleep");
    let (composite_center, _, composite_sleeping) =
        physics.composite_state(seam_composite).unwrap();
    assert!(
        (composite_center[1] - 0.5).abs() < 0.06,
        "composite={composite_center:?}"
    );
    assert!(composite_sleeping, "seam composite should sleep");
    physics.validate_scene_positions(&scene).unwrap();

    // A V-valley made of two tilted triangle strips: a sphere dropped into the
    // valley rests on the shared bottom edge and sleeps.
    let mut scene = SceneGraph::new(3);
    let valley = scene.spawn(None, body_transform_3d([0.0; 3])).unwrap();
    let left_top = [[-4.0_f32, 2.0, -4.0], [-4.0, 2.0, 4.0]];
    let bottom = [[0.0_f32, 0.0, -4.0], [0.0, 0.0, 4.0]];
    let right_top = [[4.0_f32, 2.0, -4.0], [4.0, 2.0, 4.0]];
    scene
        .insert_component(
            valley,
            crate::TriangleMesh3D {
                triangles: vec![
                    [left_top[0], bottom[0], bottom[1]],
                    [left_top[0], bottom[1], left_top[1]],
                    [bottom[0], right_top[0], right_top[1]],
                    [bottom[0], right_top[1], bottom[1]],
                ],
            },
        )
        .unwrap();
    // A rotated box elsewhere triggers oriented mesh mode; the sphere starts at
    // rest above the valley floor and settles on both slopes.
    let trigger = box_at(
        &mut scene,
        [10.0, 2.0, 0.0],
        [1.0; 3],
        Quat::from_rotation_z(0.3),
        1.0,
        0.6,
    );
    let ball = sphere_at(&mut scene, [0.0, 1.4, 0.0], 0.5, 1.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(physics.use_oriented_step());
    for _ in 0..360 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    let (center, _, sleeping) = physics.sphere_state(ball).unwrap();
    assert!(
        center[0].abs() < 0.12 && center[1] > 0.48 && center[1] < 0.68,
        "valley sphere={center:?}"
    );
    assert!(sleeping, "valley sphere should sleep: {center:?}");
    let _ = trigger;
    physics.validate_scene_positions(&scene).unwrap();
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_scene_mixes_static_boxes_dynamic_stacks_and_sleep() {
    let mut scene = SceneGraph::new(7);
    let _floor = flat_floor_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 8.0);
    // A tilted static box far away enters oriented-mesh mode at build; the
    // low composite bar and box otherwise start axis-aligned.
    let _trigger = static_box_at(
        &mut scene,
        [0.0, 0.0, -20.0],
        [0.5; 3],
        Quat::from_rotation_z(0.2),
    );
    // Composite bar on the mesh floor supporting a box on top.
    let composite = bar(&mut scene, [0.0, 0.55, 0.0], Quat::IDENTITY, 2.0, 0.7);
    let box_owner = box_at(
        &mut scene,
        [0.0, 1.45, 0.0],
        [0.8; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    // Static box platform with a horizontal capsule on top, and a sphere on the
    // mesh floor.
    let _platform = static_box_at(
        &mut scene,
        [6.0, -0.5, 0.0],
        [2.0, 1.0, 2.0],
        Quat::IDENTITY,
    );
    let capsule = capsule_at(
        &mut scene,
        [6.0, 1.4, 0.0],
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let ball = sphere_at(&mut scene, [-4.0, 1.5, 0.0], 0.5, 1.0);
    let mut physics = Scene3dPhysics::build(&scene, 10).unwrap();
    assert!(physics.use_oriented_step());
    for _ in 0..480 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    let (bar_center, _, bar_sleeping) = physics.composite_state(composite).unwrap();
    assert!((bar_center[1] - 0.5).abs() < 0.08, "bar={bar_center:?}");
    assert!(bar_sleeping);
    let (box_center, _, box_sleeping) = physics.body_state(box_owner).unwrap();
    assert!((box_center[1] - 1.4).abs() < 0.1, "box={box_center:?}");
    assert!(box_sleeping);
    let (capsule_center, _, capsule_sleeping) = physics.capsule_state(capsule).unwrap();
    assert!(
        (capsule_center[1] - 0.3).abs() < 0.08,
        "capsule={capsule_center:?}"
    );
    assert!(capsule_sleeping);
    let (ball_center, _, ball_sleeping) = physics.sphere_state(ball).unwrap();
    assert!((ball_center[1] - 0.5).abs() < 0.06, "ball={ball_center:?}");
    assert!(ball_sleeping);
    physics.validate_scene_positions(&scene).unwrap();
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_scene_ccd_blocks_fast_translated_and_spinning_bodies() {
    let mut scene = SceneGraph::new(5);
    let _wall = wall_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 10.0);
    let box_owner = box_at(
        &mut scene,
        [-3.0, 0.0, 0.0],
        [1.0; 3],
        Quat::from_rotation_x(0.3),
        1.0,
        0.0,
    );
    let capsule = capsule_at(
        &mut scene,
        [-3.0, 3.0, 0.0],
        Quat::from_rotation_x(0.4),
        0.3,
        0.5,
        1.0,
        0.0,
    );
    let ball = sphere_at(&mut scene, [-3.0, -3.0, 0.0], 0.5, 1.0);
    let composite = bar(
        &mut scene,
        [-4.0, 6.0, 0.0],
        Quat::from_rotation_x(0.4),
        2.0,
        0.0,
    );
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(physics.use_oriented_step());
    for (owner, velocity, angular) in [
        (box_owner, [300.0, 0.0, 0.0], [0.0, 80.0, 0.0]),
        (capsule, [300.0, 0.0, 0.0], [0.0, 0.0, 60.0]),
        (ball, [300.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
    ] {
        physics.set_linear_velocity(owner, velocity).unwrap();
        if angular != [0.0; 3] {
            physics.set_angular_velocity(owner, angular).unwrap();
        }
    }
    physics
        .set_linear_velocity(composite, [300.0, 0.0, 0.0])
        .unwrap();
    physics
        .set_angular_velocity(composite, [0.0, 120.0, 0.0])
        .unwrap();
    assert!(physics.use_oriented_step());
    physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    let (box_center, _, _) = physics.body_state(box_owner).unwrap();
    assert!(
        box_center[0] < -0.3 && box_center[0] > -5.0,
        "box tunneled through mesh wall: {box_center:?}"
    );
    let (capsule_center, _, _) = physics.capsule_state(capsule).unwrap();
    assert!(
        capsule_center[0] < -0.3 && capsule_center[0] > -5.0,
        "capsule tunneled through mesh wall: {capsule_center:?}"
    );
    let (ball_center, _, _) = physics.sphere_state(ball).unwrap();
    assert!(
        ball_center[0] < -0.2 && ball_center[0] > -5.0,
        "sphere tunneled through mesh wall: {ball_center:?}"
    );
    let (composite_center, _, _) = physics.composite_state(composite).unwrap();
    assert!(
        composite_center[0] < -0.3 && composite_center[0] > -6.0,
        "composite tunneled through mesh wall: {composite_center:?}"
    );
    physics.validate_scene_positions(&scene).unwrap();
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_slope_holds_high_friction_box_and_slides_low_friction_box() {
    let theta = 0.3_f32;
    let (sin, cos) = (f64::from(theta.sin()), f64::from(theta.cos()));
    let rotation = Quat::from_rotation_z(theta);
    let mut scene = SceneGraph::new(3);
    // The mesh floor node is rotated about Z, so its local flat triangles form
    // a slope in world space (y = tan(theta) * x).
    let _floor = flat_floor_mesh(&mut scene, [0.0; 3], rotation, 8.0);
    let normal = [-sin, cos, 0.0];
    let place = |lx: f32, offset: f64| {
        let base = [f64::from(lx) * cos, f64::from(lx) * sin, 0.0];
        [
            base[0] + normal[0] * offset,
            base[1] + normal[1] * offset,
            base[2],
        ]
    };
    let high = box_at(
        &mut scene,
        place(-4.0, 0.515).map(|value| value as f32),
        [1.0; 3],
        rotation,
        1.0,
        0.9,
    );
    let low = box_at(
        &mut scene,
        place(4.0, 0.515).map(|value| value as f32),
        [1.0; 3],
        rotation,
        1.0,
        0.05,
    );
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(physics.use_oriented_step());
    let (start_high, _, _) = physics.body_state(high).unwrap();
    let (start_low, _, _) = physics.body_state(low).unwrap();
    for _ in 0..90 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    let height = |center: [f64; 3]| center[0] * normal[0] + center[1] * normal[1];
    let (high_center, _, high_sleeping) = physics.body_state(high).unwrap();
    assert!(
        (high_center[0] - start_high[0]).abs() < 0.15,
        "high-friction box should hold: start={start_high:?} now={high_center:?}"
    );
    assert!(
        (height(high_center) - 0.5).abs() < 0.08,
        "high-friction box height {high_center:?}"
    );
    assert!(high_sleeping, "high-friction box should sleep on slope");
    let (low_center, _, low_sleeping) = physics.body_state(low).unwrap();
    assert!(
        low_center[0] < start_low[0] - 0.3,
        "low-friction box should slide downhill: start={start_low:?} now={low_center:?}"
    );
    assert!(!low_sleeping, "sliding box must stay awake: {low_center:?}");
    let contact_height = height(low_center);
    assert!(
        contact_height > 0.42 && contact_height < 0.8,
        "sliding box lost contact with slope: {low_center:?} height={contact_height}"
    );
    physics.validate_scene_positions(&scene).unwrap();
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_scene_angular_commands_and_checkpoint_v7() {
    let mut scene = SceneGraph::new(5);
    let _floor = flat_floor_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 8.0);
    let box_owner = box_at(
        &mut scene,
        [0.0, 5.0, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    let capsule = capsule_at(
        &mut scene,
        [2.0, 5.0, 0.0],
        Quat::IDENTITY,
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let composite = bar(&mut scene, [-3.0, 5.0, 0.0], Quat::IDENTITY, 2.0, 0.6);
    let ball = sphere_at(&mut scene, [5.0, 5.0, 0.0], 0.4, 1.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    // No oriented state yet: the valid mesh scene starts on the legacy path and
    // checkpoints with the historical v3 layout (sphere + bodies).
    assert!(physics.mesh_available());
    assert!(!physics.use_oriented_step());
    let identify = |node: NodeId| match node {
        n if n == box_owner => Some(ObjectId("box".into())),
        n if n == capsule => Some(ObjectId("tube".into())),
        n if n == composite => Some(ObjectId("frame".into())),
        n if n == ball => Some(ObjectId("ball".into())),
        _ => None,
    };
    assert_eq!(
        serde_json::to_value(physics.checkpoint(identify).unwrap()).unwrap()["version"],
        3
    );

    // Angular commands enter sticky oriented-mesh mode.
    assert!(
        physics
            .apply_torque(box_owner, [0.0, 0.0, 2.0], 0.2)
            .unwrap()
    );
    assert!(physics.apply_torque(capsule, [1.0, 0.0, 0.0], 0.2).unwrap());
    assert!(
        physics
            .apply_angular_impulse(composite, [0.0, 0.0, 0.5])
            .unwrap()
    );
    assert!(
        physics
            .apply_impulse_at_point(ball, [1.0, 0.0, 0.0], [5.0, 5.0, 1.0])
            .unwrap()
    );
    assert!(physics.use_oriented_step());
    assert!(physics.angular_state(box_owner).unwrap().0[2].abs() > 0.01);
    assert!(physics.angular_state(capsule).unwrap().0[0].abs() > 0.01);
    assert!(physics.angular_state(composite).unwrap().0[2].abs() > 0.01);
    for _ in 0..10 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    }
    physics.validate_scene_positions(&scene).unwrap();
    let saved = physics.checkpoint(identify).unwrap();
    let wire = serde_json::to_value(&saved).unwrap();
    assert_eq!(wire["version"], 7);
    for family in ["bodies", "spheres", "capsules"] {
        for record in wire[family].as_array().unwrap() {
            for part in record["parts"].as_array().unwrap() {
                assert!(
                    part.get("angular_velocity").is_some() && part.get("orientation").is_some(),
                    "{family} must carry angular state in v7"
                );
            }
        }
    }
    let roots = wire["composite_roots"].as_array().unwrap();
    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0]["owner"], "frame");
    assert_eq!(
        roots[0]["root"][0].as_u64().unwrap(),
        physics.composite_state(composite).unwrap().0[0].to_bits()
    );
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "box" => Some(box_owner),
        "tube" => Some(capsule),
        "frame" => Some(composite),
        "ball" => Some(ball),
        _ => None,
    };
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored.restore(&saved, resolve).unwrap();
    assert!(restored.use_oriented_step());
    for owner in [box_owner, capsule, composite] {
        assert_eq!(
            restored.angular_state(owner),
            physics.angular_state(owner),
            "owner {owner:?}"
        );
    }
    assert_eq!(
        restored.composite_state(composite),
        physics.composite_state(composite)
    );
    assert_eq!(restored.sphere_state(ball), physics.sphere_state(ball));
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);
    for _ in 0..20 {
        for solver in [&mut physics, &mut restored] {
            solver.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
        }
        assert_eq!(
            physics.checkpoint(identify).unwrap(),
            restored.checkpoint(identify).unwrap()
        );
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_scene_precise_translation_sync_and_rebind() {
    // Precise f64 root translation of a sphere falling onto the mesh floor is
    // preserved through oriented-mesh publish and checkpoint v7 (a rotated
    // static box triggers oriented-mesh mode without touching the sphere).
    let mut scene = SceneGraph::new(3);
    let _floor = flat_floor_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 8.0);
    let _trigger = static_box_at(
        &mut scene,
        [0.0, 0.0, -20.0],
        [0.5; 3],
        Quat::from_rotation_z(0.2),
    );
    let ball = sphere_at(&mut scene, [0.0; 3], 0.5, 1.0);
    let center = glam::DVec3::new(0.125, 2.0, 0.75);
    scene.set_precise_translation(ball, center).unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(physics.use_oriented_step());
    for _ in 0..120 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    assert!(scene.precise_translation_bits(ball).unwrap().is_some());
    let (ball_center, _, sleeping) = physics.sphere_state(ball).unwrap();
    assert!(sleeping);
    assert!((ball_center[1] - 0.5).abs() < 0.03, "ball={ball_center:?}");
    let positioned = scene.local_translation_f64(ball).unwrap();
    assert_eq!(positioned, glam::DVec3::from_array(ball_center));
    assert_eq!(positioned.x, center.x);
    assert_eq!(positioned.z, center.z);
    physics.validate_scene_positions(&scene).unwrap();
    let identify = |node: NodeId| (node == ball).then(|| ObjectId("ball".into()));
    let resolve = |id: &ObjectId| (id.0 == "ball").then_some(ball);
    let saved = physics.checkpoint(identify).unwrap();
    assert_eq!(serde_json::to_value(&saved).unwrap()["version"], 7);
    let mut restored = Scene3dPhysics::build(&scene, 4).unwrap();
    restored.restore(&saved, resolve).unwrap();
    assert_eq!(restored.sphere_state(ball), physics.sphere_state(ball));
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);
    for _ in 0..20 {
        for solver in [&mut physics, &mut restored] {
            solver
                .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
                .unwrap();
        }
        assert_eq!(
            physics.checkpoint(identify).unwrap(),
            restored.checkpoint(identify).unwrap()
        );
    }
    assert!(scene.precise_translation_bits(ball).unwrap().is_some());
    assert_eq!(
        scene.local_translation_f64(ball).unwrap().to_array(),
        restored.sphere_state(ball).unwrap().0
    );

    // A rotation edit read by sync_from_scene enters oriented-mesh mode from a
    // previously legacy identity mesh scene; rebinding preserves mesh mode and
    // state; editing the rotation back to identity stays sticky and publishes.
    let mut scene = SceneGraph::new(3);
    let _floor = flat_floor_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 8.0);
    let box_owner = box_at(
        &mut scene,
        [0.0, 1.5, 0.0],
        [1.0; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(!physics.use_oriented_step());
    let edit = Quat::from_rotation_z(0.3);
    let mut local = scene.local(box_owner).unwrap();
    local.rotation = edit;
    scene.set_local(box_owner, local).unwrap();
    physics.sync_from_scene(&scene).unwrap();
    assert!(physics.use_oriented_step());
    assert!(
        quat_angle_between(
            physics.angular_state(box_owner).unwrap().1,
            normalized(edit)
        ) < 1e-6
    );
    physics
        .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
        .unwrap();
    physics.validate_scene_positions(&scene).unwrap();
    let identify = |node: NodeId| (node == box_owner).then(|| ObjectId("box".into()));
    assert_eq!(
        serde_json::to_value(physics.checkpoint(identify).unwrap()).unwrap()["version"],
        7
    );

    // Reset the authored rotation back to identity through a scene edit: the
    // reset orientation is published and the scene stays on v7.
    let mut local = scene.local(box_owner).unwrap();
    local.rotation = Quat::IDENTITY;
    scene.set_local(box_owner, local).unwrap();
    physics.sync_from_scene(&scene).unwrap();
    assert!(physics.use_oriented_step());
    physics
        .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
        .unwrap();
    assert!(
        scene
            .local(box_owner)
            .unwrap()
            .rotation
            .angle_between(Quat::IDENTITY)
            .abs()
            < 1e-6
    );
    physics.validate_scene_positions(&scene).unwrap();
    let saved = physics.checkpoint(identify).unwrap();
    assert_eq!(serde_json::to_value(&saved).unwrap()["version"], 7);

    // Rebind: add a static box node; mesh mode and state are carried.
    let (before_center, before_velocity, _) = physics.body_state(box_owner).unwrap();
    let extra = static_box_at(&mut scene, [4.0, 0.5, 0.0], [1.0; 3], Quat::IDENTITY);
    let _ = extra;
    crate::synchronize_rigid_bodies(&scene, None, Some(&mut physics), |_| None).unwrap();
    assert_eq!(physics.static_count(), 1);
    assert!(physics.use_oriented_step());
    let (after_center, after_velocity, _) = physics.body_state(box_owner).unwrap();
    assert_close(after_center, before_center, 1e-9, "rebound center");
    assert_close(after_velocity, before_velocity, 1e-9, "rebound velocity");
    let rebound = physics.checkpoint(identify).unwrap();
    assert_eq!(serde_json::to_value(&rebound).unwrap()["version"], 7);
    let mut restored = Scene3dPhysics::build(&scene, 4).unwrap();
    restored
        .restore(&rebound, |id| (id.0 == "box").then_some(box_owner))
        .unwrap();
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), rebound);
}

#[test]
fn mesh_scene_is_deterministic() {
    let run = || {
        let mut scene = SceneGraph::new(5);
        let _floor = flat_floor_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 8.0);
        let box_owner = box_at(
            &mut scene,
            [0.0, 1.8, 0.0],
            [1.0; 3],
            Quat::from_rotation_x(0.5),
            1.0,
            0.6,
        );
        let capsule = capsule_at(
            &mut scene,
            [3.0, 0.5, 0.0],
            Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
            0.3,
            0.5,
            1.0,
            0.6,
        );
        let composite = bar(
            &mut scene,
            [-3.0, 1.8, 0.0],
            Quat::from_rotation_x(0.4),
            2.0,
            0.6,
        );
        let ball = sphere_at(&mut scene, [6.0, 1.5, 0.0], 0.5, 1.0);
        let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
        assert!(physics.use_oriented_step());
        assert!(
            physics
                .apply_torque(composite, [0.0, 0.0, 1.5], 0.2)
                .unwrap()
        );
        assert!(physics.set_angular_velocity(ball, [0.5, 0.0, 0.0]).unwrap());
        for _ in 0..120 {
            physics
                .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 10)
                .unwrap();
        }
        let identify = |node: NodeId| match node {
            n if n == box_owner => Some(ObjectId("box".into())),
            n if n == capsule => Some(ObjectId("tube".into())),
            n if n == composite => Some(ObjectId("frame".into())),
            n if n == ball => Some(ObjectId("ball".into())),
            _ => None,
        };
        physics.checkpoint(identify).unwrap()
    };
    assert_eq!(run(), run());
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
fn mesh_checkpoint_v7_tamper_is_atomic() {
    let mut scene = SceneGraph::new(5);
    let _floor = flat_floor_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 8.0);
    let box_owner = box_at(
        &mut scene,
        [0.0, 4.0, 0.0],
        [1.0; 3],
        Quat::from_rotation_x(0.3),
        1.0,
        0.6,
    );
    let capsule = capsule_at(
        &mut scene,
        [2.0, 4.0, 0.0],
        Quat::from_rotation_x(0.4),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let composite = bar(
        &mut scene,
        [-3.0, 4.0, 0.0],
        Quat::from_rotation_x(0.4),
        2.0,
        0.6,
    );
    let ball = sphere_at(&mut scene, [5.0, 4.0, 0.0], 0.4, 1.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(physics.use_oriented_step());
    assert!(
        physics
            .apply_torque(box_owner, [0.0, 0.0, 1.0], 0.2)
            .unwrap()
    );
    assert!(
        physics
            .apply_torque(composite, [0.0, 0.0, 1.0], 0.2)
            .unwrap()
    );
    for _ in 0..10 {
        physics
            .step(&mut scene, [0.0, 0.0, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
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
        _ => None,
    };
    let saved = physics.checkpoint(identify).unwrap();
    let wire = serde_json::to_value(&saved).unwrap();
    assert_eq!(wire["version"], 7);
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored.restore(&saved, resolve).unwrap();
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);
    let before = (
        restored.angular_state(box_owner),
        restored.composite_state(composite),
        restored.capsule_state(capsule),
        restored.sphere_state(ball),
    );
    let reject = |restored: &mut Scene3dPhysics, bad: serde_json::Value, what: &str| {
        let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(bad).unwrap();
        assert!(restored.restore(&parsed, resolve).is_err(), "{what}");
    };

    // Missing angular records in any family.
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
    // Missing composite part changes the part count.
    let mut bad = wire.clone();
    wire_record_mut(&mut bad, "bodies", "frame")["parts"]
        .as_array_mut()
        .unwrap()
        .pop();
    reject(&mut restored, bad, "missing composite part");

    // Invalid angular values.
    for (family, owner, key, index, value) in [
        (
            "bodies",
            "frame",
            "angular_velocity",
            0,
            serde_json::json!(f64::NAN.to_bits()),
        ),
        (
            "bodies",
            "frame",
            "orientation",
            0,
            serde_json::json!(2.0_f64.to_bits()),
        ),
        (
            "bodies",
            "frame",
            "orientation",
            3,
            serde_json::json!(0.0_f64.to_bits()),
        ),
        (
            "bodies",
            "box",
            "orientation",
            3,
            serde_json::json!(0.0_f64.to_bits()),
        ),
        (
            "capsules",
            "tube",
            "angular_velocity",
            1,
            serde_json::json!(f64::INFINITY.to_bits()),
        ),
        (
            "spheres",
            "ball",
            "orientation",
            0,
            serde_json::json!(f64::NAN.to_bits()),
        ),
    ] {
        let mut bad = wire.clone();
        wire_record_mut(&mut bad, family, owner)["parts"][0][key][index] = value;
        reject(
            &mut restored,
            bad,
            &format!("invalid {family}/{owner}.{key}"),
        );
    }

    // Inconsistent composite parts.
    let unit = normalized(Quat::from_rotation_x(0.2));
    for key in ["orientation", "angular_velocity", "velocity", "mass"] {
        let mut bad = wire.clone();
        let frame = wire_record_mut(&mut bad, "bodies", "frame");
        match key {
            "orientation" => {
                for axis in 0..4 {
                    frame["parts"][1]["orientation"][axis] =
                        serde_json::json!(unit[axis].to_bits());
                }
            }
            "mass" => frame["parts"][1]["mass"] = serde_json::json!(9.0_f64.to_bits()),
            _ => {
                frame["parts"][1][key][0] = serde_json::json!(1.5_f64.to_bits());
            }
        }
        reject(&mut restored, bad, &format!("inconsistent part {key}"));
    }
    let mut bad = wire.clone();
    wire_record_mut(&mut bad, "bodies", "frame")["parts"][1]["sleeping"] = true.into();
    reject(&mut restored, bad, "inconsistent part sleeping");
    let mut bad = wire.clone();
    wire_record_mut(&mut bad, "bodies", "frame")["parts"][1]["center"][1] =
        serde_json::json!(9.0_f64.to_bits());
    reject(&mut restored, bad, "shifted composite part");

    // Composite root tampering: missing, non-finite, unknown owner, duplicate,
    // root inconsistent with part centres, extra root for a non-composite owner.
    let mut bad = wire.clone();
    bad["composite_roots"].as_array_mut().unwrap().clear();
    reject(&mut restored, bad, "missing composite root");
    let mut bad = wire.clone();
    bad["composite_roots"][0]["root"][1] = serde_json::json!(f64::NAN.to_bits());
    reject(&mut restored, bad, "non-finite composite root");
    let mut bad = wire.clone();
    bad["composite_roots"][0]["owner"] = "ghost".into();
    reject(&mut restored, bad, "unknown composite root owner");
    let mut bad = wire.clone();
    let duplicate = bad["composite_roots"][0].clone();
    bad["composite_roots"]
        .as_array_mut()
        .unwrap()
        .push(duplicate);
    reject(&mut restored, bad, "duplicate composite root");
    let mut bad = wire.clone();
    bad["composite_roots"][0]["root"][0] = serde_json::json!(3.0_f64.to_bits());
    reject(&mut restored, bad, "root inconsistent with parts");
    let mut bad = wire.clone();
    bad["composite_roots"][0]["owner"] = "box".into();
    reject(&mut restored, bad, "missing composite owner root");

    // Version/layout mismatches: v11 future, v10 (extended-composite layout),
    // v9 (joint+mesh layout) and v8 (mesh-free joint layout) on a jointless
    // mesh scene, v6 on a mesh scene,
    // v7 on a mesh-free scene. Layout gating runs before owner resolution, so
    // each case must report its intended reason even when the resolve mapping is
    // stale or empty.
    let mut future = wire.clone();
    future["version"] = 11.into();
    reject(&mut restored, future, "future version");
    let mut future = wire.clone();
    future["version"] = 11.into();
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(future).unwrap();
    let error = restored.restore(&parsed, resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("unsupported rigid body checkpoint version"),
        "v11 future must fail for unsupported version, got: {error}"
    );
    let mut v10 = wire.clone();
    v10["version"] = 10.into();
    reject(
        &mut restored,
        v10,
        "v10 extended-composite layout on box-only mesh scene",
    );
    let mut v9 = wire.clone();
    v9["version"] = 9.into();
    reject(
        &mut restored,
        v9,
        "v9 joint+mesh layout on jointless mesh scene",
    );
    let mut v9 = wire.clone();
    v9["version"] = 9.into();
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(v9).unwrap();
    let error = restored.restore(&parsed, resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("oriented joint mesh checkpoint requires an oriented joint+mesh scene"),
        "v9 on jointless mesh scene must fail for the joint+mesh layout reason, got: {error}"
    );
    let mut v8 = wire.clone();
    v8["version"] = 8.into();
    reject(&mut restored, v8, "v8 joint layout on mesh scene");
    let mut v8 = wire.clone();
    v8["version"] = 8.into();
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(v8).unwrap();
    let error = restored.restore(&parsed, resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("oriented joint checkpoint requires an oriented joint scene"),
        "v8 on mesh scene must fail for the joint layout reason, got: {error}"
    );
    let mut v6 = wire.clone();
    v6["version"] = 6.into();
    reject(&mut restored, v6, "v6 on mesh scene");
    let mut v6 = wire.clone();
    v6["version"] = 6.into();
    let parsed: Scene3dPhysicsCheckpoint = serde_json::from_value(v6).unwrap();
    let error = restored.restore(&parsed, resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("rigid body checkpoint layout mismatch"),
        "v6 on mesh scene must fail for layout mismatch, got: {error}"
    );
    // On its matching mesh scene, v7 passes the layout gate and only then
    // fails owner resolution.
    let error = restored.restore(&saved, |_| None).unwrap_err();
    assert!(
        error.to_string().contains("unresolved physics owner"),
        "v7 on mesh scene must reach owner resolution, got: {error}"
    );
    let mut scene_without_mesh = SceneGraph::new(5);
    let _ground = static_box_at(
        &mut scene_without_mesh,
        [0.0, -0.5, 0.0],
        [20.0, 1.0, 20.0],
        Quat::IDENTITY,
    );
    let no_box = box_at(
        &mut scene_without_mesh,
        [0.0, 4.0, 0.0],
        [1.0; 3],
        Quat::from_rotation_x(0.3),
        1.0,
        0.6,
    );
    let no_capsule = capsule_at(
        &mut scene_without_mesh,
        [2.0, 4.0, 0.0],
        Quat::from_rotation_x(0.4),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let no_composite = bar(
        &mut scene_without_mesh,
        [-3.0, 4.0, 0.0],
        Quat::from_rotation_x(0.4),
        2.0,
        0.6,
    );
    let no_ball = sphere_at(&mut scene_without_mesh, [5.0, 4.0, 0.0], 0.4, 1.0);
    let no_mesh_resolve = |id: &ObjectId| match id.0.as_str() {
        "box" => Some(no_box),
        "tube" => Some(no_capsule),
        "frame" => Some(no_composite),
        "ball" => Some(no_ball),
        _ => None,
    };
    let mut no_mesh = Scene3dPhysics::build(&scene_without_mesh, 8).unwrap();
    assert!(!no_mesh.mesh_available());
    assert_eq!(
        no_mesh.bodies.len()
            + no_mesh.capsules.len()
            + no_mesh.spheres.len()
            + no_mesh.groups.len(),
        physics.bodies.len()
            + physics.capsules.len()
            + physics.spheres.len()
            + physics.groups.len(),
        "the mesh-free scene matches the saved owners"
    );
    let error = no_mesh.restore(&saved, no_mesh_resolve).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("oriented triangle-mesh checkpoint requires an oriented mesh scene"),
        "v7 on mesh-free scene must fail for the mesh layout reason, got: {error}"
    );
    // Even with an empty resolve mapping the layout mismatch wins: ordering is
    // enforced before body_checkpoint::prepare resolves the owners.
    let error = no_mesh.restore(&saved, |_| None).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("oriented triangle-mesh checkpoint requires an oriented mesh scene"),
        "v7 on mesh-free scene must fail layout before owner resolution, got: {error}"
    );

    // Every rejected restore left the solver untouched.
    assert_eq!(
        (
            restored.angular_state(box_owner),
            restored.composite_state(composite),
            restored.capsule_state(capsule),
            restored.sphere_state(ball)
        ),
        before
    );
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);
}

fn add_mesh_node(scene: &mut SceneGraph, valid: bool) -> NodeId {
    let owner = scene
        .spawn(None, body_transform_3d([100.0, 0.0, 0.0]))
        .unwrap();
    let triangles = if valid {
        vec![
            [[-1.0, 0.0, -1.0], [1.0, 0.0, -1.0], [1.0, 0.0, 1.0]],
            [[-1.0, 0.0, -1.0], [1.0, 0.0, 1.0], [-1.0, 0.0, 1.0]],
        ]
    } else {
        // Collinear: cannot form a valid bounded oriented mesh.
        vec![[[-1.0, 0.0, -1.0], [0.0, 0.0, -1.0], [1.0, 0.0, -1.0]]]
    };
    scene
        .insert_component(owner, crate::TriangleMesh3D { triangles })
        .unwrap();
    owner
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_legacy_v1_to_v5_saves_restore_on_legacy_path_and_stay_idempotent() {
    // v5: identity composite + rotated box + tilted capsule. Scene A uses an
    // unconvertible (degenerate) mesh so round-20-style legacy saves can be
    // produced; scene B has the same transforms but a valid mesh. Restoring the
    // legacy wire into B must stay on the legacy path and round-trip unchanged.
    let make_v5 = |valid: bool| {
        let mut scene = SceneGraph::new(5);
        let _ground = static_box_at(
            &mut scene,
            [0.0, -0.5, 0.0],
            [20.0, 1.0, 20.0],
            Quat::IDENTITY,
        );
        let _mesh = add_mesh_node(&mut scene, valid);
        let composite = bar(&mut scene, [0.0, 0.5, 0.0], Quat::IDENTITY, 2.0, 0.6);
        let box_owner = box_at(
            &mut scene,
            [3.0, 2.0, 0.0],
            [1.0; 3],
            Quat::from_rotation_z(0.4),
            1.0,
            0.6,
        );
        let capsule = capsule_at(
            &mut scene,
            [5.0, 2.0, 0.0],
            Quat::from_rotation_x(0.8),
            0.3,
            0.5,
            1.0,
            0.6,
        );
        (scene, composite, box_owner, capsule)
    };
    let identify = |frame: NodeId, box_owner: NodeId, capsule: NodeId| {
        move |node: NodeId| match node {
            n if n == frame => Some(ObjectId("frame".into())),
            n if n == box_owner => Some(ObjectId("box".into())),
            n if n == capsule => Some(ObjectId("tube".into())),
            _ => None,
        }
    };
    let resolve = |frame: NodeId, box_owner: NodeId, capsule: NodeId| {
        move |id: &ObjectId| match id.0.as_str() {
            "frame" => Some(frame),
            "box" => Some(box_owner),
            "tube" => Some(capsule),
            _ => None,
        }
    };
    let (mut scene_a, frame_a, box_a, capsule_a) = make_v5(false);
    let (mut scene_b, frame_b, box_b, capsule_b) = make_v5(true);
    let mut physics_a = Scene3dPhysics::build(&scene_a, 8).unwrap();
    assert!(!physics_a.use_oriented_step());
    let id_a = identify(frame_a, box_a, capsule_a);
    let wire_a = serde_json::to_value(physics_a.checkpoint(id_a).unwrap()).unwrap();
    assert_eq!(wire_a["version"], 5);
    assert!(wire_a.get("composite_roots").is_none());
    let mut physics_b = Scene3dPhysics::build(&scene_b, 8).unwrap();
    let id_b = identify(frame_b, box_b, capsule_b);
    let resolve_b = resolve(frame_b, box_b, capsule_b);
    let wire_b = serde_json::to_value(physics_b.checkpoint(id_b).unwrap()).unwrap();
    assert_eq!(
        wire_b["version"], 7,
        "authored rotation starts oriented mesh mode"
    );
    let legacy: Scene3dPhysicsCheckpoint = serde_json::from_value(wire_a.clone()).unwrap();
    physics_b.restore(&legacy, resolve_b).unwrap();
    assert!(!physics_b.use_oriented_step());
    physics_b.validate_scene_positions(&scene_b).unwrap();
    assert_eq!(physics_b.checkpoint(id_b).unwrap(), legacy);
    // Legacy continuation of the old save is bit-for-bit identical with and
    // without a valid (far-away) mesh: the mesh is not consulted on the legacy
    // path for these bodies.
    for _ in 0..5 {
        physics_a
            .step(&mut scene_a, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
        physics_b
            .step(&mut scene_b, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    assert_eq!(
        physics_a.checkpoint(id_a).unwrap(),
        physics_b.checkpoint(id_b).unwrap()
    );
    assert!(!physics_b.use_oriented_step());
    physics_b.validate_scene_positions(&scene_b).unwrap();
    // An angular command upgrades the restored legacy scene to oriented mesh
    // mode and checkpoint v7.
    assert!(physics_b.apply_torque(box_b, [0.0, 0.0, 1.0], 0.1).unwrap());
    assert!(physics_b.use_oriented_step());
    physics_b
        .step(&mut scene_b, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
        .unwrap();
    physics_b.validate_scene_positions(&scene_b).unwrap();
    assert_eq!(
        serde_json::to_value(physics_b.checkpoint(id_b).unwrap()).unwrap()["version"],
        7
    );

    // v4: identity composite + rotated box only.
    let make_v4 = |valid: bool| {
        let mut scene = SceneGraph::new(4);
        let _ground = static_box_at(
            &mut scene,
            [0.0, -0.5, 0.0],
            [20.0, 1.0, 20.0],
            Quat::IDENTITY,
        );
        let _mesh = add_mesh_node(&mut scene, valid);
        let composite = bar(&mut scene, [0.0, 0.5, 0.0], Quat::IDENTITY, 2.0, 0.6);
        let box_owner = box_at(
            &mut scene,
            [3.0, 2.0, 0.0],
            [1.0; 3],
            Quat::from_rotation_z(0.4),
            1.0,
            0.6,
        );
        (scene, composite, box_owner)
    };
    let (scene_a, frame_a, box_a) = make_v4(false);
    let (scene_b, frame_b, box_b) = make_v4(true);
    let id_a = move |node: NodeId| match node {
        n if n == frame_a => Some(ObjectId("frame".into())),
        n if n == box_a => Some(ObjectId("box".into())),
        _ => None,
    };
    let id_b = move |node: NodeId| match node {
        n if n == frame_b => Some(ObjectId("frame".into())),
        n if n == box_b => Some(ObjectId("box".into())),
        _ => None,
    };
    let resolve_b = move |id: &ObjectId| match id.0.as_str() {
        "frame" => Some(frame_b),
        "box" => Some(box_b),
        _ => None,
    };
    let physics_a = Scene3dPhysics::build(&scene_a, 8).unwrap();
    let wire = serde_json::to_value(physics_a.checkpoint(id_a).unwrap()).unwrap();
    assert_eq!(wire["version"], 4);
    let mut physics_b = Scene3dPhysics::build(&scene_b, 8).unwrap();
    assert_eq!(
        serde_json::to_value(physics_b.checkpoint(id_b).unwrap()).unwrap()["version"],
        7
    );
    physics_b
        .restore(&serde_json::from_value(wire).unwrap(), resolve_b)
        .unwrap();
    assert!(!physics_b.use_oriented_step());
    physics_b.validate_scene_positions(&scene_b).unwrap();
    assert_eq!(
        physics_b.checkpoint(id_b).unwrap(),
        physics_a.checkpoint(id_a).unwrap()
    );

    // v3: identity composite + sphere (no oriented state).
    let make_v3 = |valid: bool| {
        let mut scene = SceneGraph::new(4);
        let _ground = static_box_at(
            &mut scene,
            [0.0, -0.5, 0.0],
            [20.0, 1.0, 20.0],
            Quat::IDENTITY,
        );
        let _mesh = add_mesh_node(&mut scene, valid);
        let composite = bar(&mut scene, [0.0, 0.5, 0.0], Quat::IDENTITY, 2.0, 0.6);
        let ball = sphere_at(&mut scene, [3.0, 2.0, 0.0], 0.4, 1.0);
        (scene, composite, ball)
    };
    let (scene_a, frame_a, ball_a) = make_v3(false);
    let (scene_b, frame_b, ball_b) = make_v3(true);
    let id_a = move |node: NodeId| match node {
        n if n == frame_a => Some(ObjectId("frame".into())),
        n if n == ball_a => Some(ObjectId("ball".into())),
        _ => None,
    };
    let id_b = move |node: NodeId| match node {
        n if n == frame_b => Some(ObjectId("frame".into())),
        n if n == ball_b => Some(ObjectId("ball".into())),
        _ => None,
    };
    let resolve_b = move |id: &ObjectId| match id.0.as_str() {
        "frame" => Some(frame_b),
        "ball" => Some(ball_b),
        _ => None,
    };
    let physics_a = Scene3dPhysics::build(&scene_a, 8).unwrap();
    let wire = serde_json::to_value(physics_a.checkpoint(id_a).unwrap()).unwrap();
    assert_eq!(wire["version"], 3);
    let mut physics_b = Scene3dPhysics::build(&scene_b, 8).unwrap();
    assert!(!physics_b.use_oriented_step());
    assert_eq!(
        serde_json::to_value(physics_b.checkpoint(id_b).unwrap()).unwrap()["version"],
        3
    );
    physics_b
        .restore(&serde_json::from_value(wire).unwrap(), resolve_b)
        .unwrap();
    assert!(!physics_b.use_oriented_step());
    physics_b.validate_scene_positions(&scene_b).unwrap();
    assert_eq!(
        physics_b.checkpoint(id_b).unwrap(),
        physics_a.checkpoint(id_a).unwrap()
    );

    // v2: identity composite only; v1: legacy single-velocity record fan-out.
    let mut scene = SceneGraph::new(3);
    let _ground = static_box_at(
        &mut scene,
        [0.0, -0.5, 0.0],
        [20.0, 1.0, 20.0],
        Quat::IDENTITY,
    );
    let mesh = add_mesh_node(&mut scene, true);
    let composite = bar(&mut scene, [0.0, 0.5, 0.0], Quat::IDENTITY, 2.0, 0.6);
    let id = move |node: NodeId| (node == composite).then(|| ObjectId("frame".into()));
    let resolve = move |id: &ObjectId| (id.0 == "frame").then_some(composite);
    let physics = Scene3dPhysics::build(&scene, 8).unwrap();
    let wire = serde_json::to_value(physics.checkpoint(id).unwrap()).unwrap();
    assert_eq!(wire["version"], 2);
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored
        .restore(&serde_json::from_value(wire).unwrap(), resolve)
        .unwrap();
    assert!(!restored.use_oriented_step());
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(
        restored.checkpoint(id).unwrap(),
        physics.checkpoint(id).unwrap()
    );
    let v1: Scene3dPhysicsCheckpoint = serde_json::from_value(serde_json::json!({
        "version": 1,
        "bodies": [{"owner": "frame", "velocity": [1.0, -2.0, 0.5], "sleeping": true}],
    }))
    .unwrap();
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored.restore(&v1, resolve).unwrap();
    for index in [0, 1] {
        assert_eq!(restored.bodies[index].body.velocity, [1.0, -2.0, 0.5]);
        assert!(restored.bodies[index].body.sleeping);
    }
    assert!(!restored.use_oriented_step());
    restored.validate_scene_positions(&scene).unwrap();
    let _ = mesh;
    let _ = physics;
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_queries_include_triangle_targets_and_owners() {
    use crate::RaycastTarget;
    let mut scene = SceneGraph::new(10);
    let floor_mesh = flat_floor_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 8.0);
    let wall_mesh = wall_mesh(&mut scene, [0.0; 3], Quat::from_rotation_y(0.3), 8.0);
    // Static box, static composite and static capsule in deterministic family
    // order, all within the wide overlap query below.
    let static_box = static_box_at(
        &mut scene,
        [-5.0, 0.5, 0.0],
        [1.0; 3],
        Quat::from_rotation_z(0.2),
    );
    let static_composite = scene
        .spawn(None, body_transform_3d([-7.0, 0.5, 0.0]))
        .unwrap();
    scene
        .insert_component(
            static_composite,
            crate::CompositeCollider3D {
                parts: vec![crate::CompositePart3D {
                    center: [0.0; 3],
                    size: [1.0; 3],
                    ..Default::default()
                }],
            },
        )
        .unwrap();
    let static_capsule = scene
        .spawn(None, body_transform_3d([-9.0, 0.5, 0.0]))
        .unwrap();
    scene
        .insert_component(
            static_capsule,
            StaticCapsule3D {
                radius: 0.3,
                half_height: 0.5,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let box_owner = box_at(
        &mut scene,
        [3.0, 1.5, 0.0],
        [1.0; 3],
        Quat::from_rotation_x(0.4),
        1.0,
        0.6,
    );
    let capsule = capsule_at(
        &mut scene,
        [5.0, 1.0, 0.0],
        Quat::from_rotation_z(0.5),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let composite = single_composite(
        &mut scene,
        [7.0, 1.0, 0.0],
        Quat::from_rotation_z(0.4),
        1.0,
        0.6,
    );
    let ball = sphere_at(&mut scene, [9.0, 1.5, 0.0], 0.5, 1.0);
    let _ = (box_owner, capsule, composite, ball, static_box);
    let physics = Scene3dPhysics::build(&scene, 16).unwrap();
    assert!(physics.use_oriented_step());

    // Ray straight down onto the mesh floor.
    let hit = physics
        .raycast([0.0, 5.0, 0.0], [0.0, -1.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.target, RaycastTarget::Static);
    assert_eq!(hit.owner, Some(floor_mesh));
    assert!((hit.distance - 5.0).abs() < 1e-6, "hit={hit:?}");
    assert!((hit.normal[1] - 1.0).abs() < 1e-6, "hit={hit:?}");

    // Ray along -X through the rotated (Y 0.3) wall mesh plane at the origin.
    let hit = physics
        .raycast([5.0, 0.0, 0.0], [-1.0, 0.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    let (sin, cos) = 0.3_f64.sin_cos();
    assert_eq!(hit.target, RaycastTarget::Static);
    assert_eq!(hit.owner, Some(wall_mesh));
    assert!((hit.distance - 5.0).abs() < 1e-5, "hit={hit:?}");
    assert!(
        (hit.normal[0] - cos).abs() < 1e-5
            && hit.normal[1].abs() < 1e-5
            && (hit.normal[2] + sin).abs() < 1e-5,
        "wall normal={:?}",
        hit.normal
    );

    // Ray down onto the tilted dynamic box: exact OBB top at
    // 1.5 + 0.5/cos(0.4), which differs from the conservative AABB top.
    let hit = physics
        .raycast([3.0, 5.0, 0.0], [0.0, -1.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.owner, Some(box_owner));
    assert_eq!(hit.target, RaycastTarget::Body(box_owner));
    let expected = 5.0 - (1.5 + 0.5 / 0.4_f64.cos());
    assert!(
        (hit.distance - expected).abs() < 1e-5,
        "hit={hit:?} expected={expected}"
    );

    // Wide overlap query: deterministic family/owner order and owner
    // deduplication across the two floor-mesh triangles and the composite parts.
    let expected = vec![
        crate::OverlapHit {
            target: RaycastTarget::Static,
            owner: Some(static_box),
        },
        crate::OverlapHit {
            target: RaycastTarget::Static,
            owner: Some(static_composite),
        },
        crate::OverlapHit {
            target: RaycastTarget::Static,
            owner: Some(static_capsule),
        },
        crate::OverlapHit {
            target: RaycastTarget::Static,
            owner: Some(floor_mesh),
        },
        crate::OverlapHit {
            target: RaycastTarget::Static,
            owner: Some(wall_mesh),
        },
        crate::OverlapHit {
            target: RaycastTarget::Body(composite),
            owner: Some(composite),
        },
        crate::OverlapHit {
            target: RaycastTarget::Capsule(capsule),
            owner: Some(capsule),
        },
    ];
    let hits = physics
        .overlap_box([0.0, 0.2, 0.0], [10.0, 0.3, 10.0], 16)
        .unwrap();
    assert_eq!(hits, expected);
    assert_eq!(
        physics
            .overlap_box([0.0, 0.2, 0.0], [10.0, 0.3, 10.0], 16)
            .unwrap(),
        expected
    );
    // A query sphere near the mesh floor/wall seam reports each triangle owner
    // once.
    let hits = physics.overlap_sphere([0.0, 0.1, 0.0], 0.2, 8).unwrap();
    assert_eq!(
        hits.iter()
            .filter(|hit| hit.owner == Some(floor_mesh))
            .count(),
        1
    );
    assert_eq!(
        hits.iter()
            .filter(|hit| hit.owner == Some(wall_mesh))
            .count(),
        1
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_scene_joint_fallback_with_unconvertible_mesh_stays_legacy_conservative_and_restores() {
    // An unconvertible (degenerate) triangle mesh keeps the scene legacy-only:
    // a rotated box and a tilted capsule stay conservative, an identity
    // composite keeps the compound path, and the DistanceSpring joint runs on
    // the legacy link solver. Queries still use the true oriented geometry.
    let mut scene = SceneGraph::new(7);
    let _ground = static_box_at(
        &mut scene,
        [0.0, -0.5, 0.0],
        [20.0, 1.0, 20.0],
        Quat::IDENTITY,
    );
    let _mesh = add_mesh_node(&mut scene, false);
    let dummy = box_at(
        &mut scene,
        [100.0, 2.0, 0.0],
        [0.5; 3],
        Quat::IDENTITY,
        1.0,
        0.6,
    );
    let anchor = static_box_at(&mut scene, [100.0, 4.0, 0.0], [0.5; 3], Quat::IDENTITY);
    scene
        .insert_component(
            dummy,
            crate::PhysicsJoint {
                target: ObjectId("anchor".into()),
                target_anchor: [0.0; 3],
                local_anchor: [0.0; 3],
                kind: crate::PhysicsJointKind::DistanceSpring {
                    rest_length: 2.0,
                    stiffness: 20.0,
                    damping: 2.0,
                },
            },
        )
        .unwrap();
    let composite = bar(&mut scene, [0.0, 2.0, 0.0], Quat::IDENTITY, 2.0, 0.6);
    let body = box_at(
        &mut scene,
        [3.0, 2.0, 0.0],
        [1.0; 3],
        Quat::from_rotation_z(0.5),
        1.0,
        0.6,
    );
    let capsule = capsule_at(
        &mut scene,
        [6.0, 2.0, 0.0],
        Quat::from_rotation_z(1.0),
        0.3,
        0.5,
        1.0,
        0.6,
    );
    let resolve = |id: &ObjectId| (id.0 == "anchor").then_some(anchor);
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 10, resolve).unwrap();
    assert!(!physics.mesh_available());
    assert!(!physics.use_oriented_step());
    for owner in [body, capsule, composite, dummy] {
        assert!(physics.angular_state(owner).is_none(), "owner {owner:?}");
        assert!(!physics.apply_torque(owner, [0.0, 0.0, 1.0], 0.1).unwrap());
    }
    for _ in 0..120 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let (composite_center, _, composite_sleeping) = physics.composite_state(composite).unwrap();
    assert!(
        (composite_center[1] - 0.5).abs() < 0.06,
        "composite={composite_center:?}"
    );
    assert!(composite_sleeping);
    let (box_center, _, _) = physics.body_state(body).unwrap();
    let box_aabb_half = 0.5 * (0.5_f64.cos() + 0.5_f64.sin());
    assert!(
        (box_center[1] - box_aabb_half).abs() < 0.06,
        "box={box_center:?} half={box_aabb_half}"
    );
    let (capsule_center, _, _) = physics.capsule_state(capsule).unwrap();
    let capsule_rest = 0.5 * 1.0_f64.cos() + 0.3 + 0.5 * 1.0_f64.sin();
    assert!(
        (capsule_center[1] - capsule_rest).abs() < 0.08,
        "capsule={capsule_center:?} expected={capsule_rest}"
    );
    assert_eq!(
        scene.local(body).unwrap().rotation,
        Quat::from_rotation_z(0.5)
    );
    assert_eq!(
        scene.local(capsule).unwrap().rotation,
        Quat::from_rotation_z(1.0)
    );
    physics.validate_scene_positions(&scene).unwrap();
    let identify = |node: NodeId| match node {
        n if n == composite => Some(ObjectId("frame".into())),
        n if n == body => Some(ObjectId("box".into())),
        n if n == capsule => Some(ObjectId("tube".into())),
        n if n == dummy => Some(ObjectId("dummy".into())),
        _ => None,
    };
    let restore_resolve = |id: &ObjectId| match id.0.as_str() {
        "frame" => Some(composite),
        "box" => Some(body),
        "tube" => Some(capsule),
        "dummy" => Some(dummy),
        _ => None,
    };
    let saved = physics.checkpoint(identify).unwrap();
    let wire = serde_json::to_value(&saved).unwrap();
    assert_eq!(wire["version"], 5);
    assert!(wire.get("composite_roots").is_none());
    let mut restored = Scene3dPhysics::build_with_joints(&scene, 10, resolve).unwrap();
    restored.restore(&saved, restore_resolve).unwrap();
    restored.validate_scene_positions(&scene).unwrap();
    assert_eq!(restored.checkpoint(identify).unwrap(), saved);

    // A rotated dynamic composite with a joint now runs the oriented joint+mesh
    // path on a valid triangle mesh (v9); the same scene with an unconvertible
    // mesh stays legacy-only and rejects the rotated composite.
    let make_composite_joint_scene = |valid_mesh: bool| {
        let mut scene = SceneGraph::new(4);
        let _mesh = add_mesh_node(&mut scene, valid_mesh);
        let anchor = static_box_at(&mut scene, [0.0, 0.0, 0.0], [0.5; 3], Quat::IDENTITY);
        let composite = bar(
            &mut scene,
            [0.0, 3.0, 0.0],
            Quat::from_rotation_x(0.4),
            2.0,
            0.6,
        );
        scene
            .insert_component(
                composite,
                crate::PhysicsJoint {
                    target: ObjectId("anchor".into()),
                    target_anchor: [0.0; 3],
                    local_anchor: [0.0; 3],
                    kind: crate::PhysicsJointKind::DistanceSpring {
                        rest_length: 3.0,
                        stiffness: 20.0,
                        damping: 2.0,
                    },
                },
            )
            .unwrap();
        (scene, anchor, composite)
    };
    let (mut scene, anchor, composite) = make_composite_joint_scene(true);
    let resolve = |id: &ObjectId| (id.0 == "anchor").then_some(anchor);
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 4, resolve).unwrap();
    assert!(physics.mesh_available());
    assert!(physics.use_oriented_step());
    for _ in 0..60 {
        physics
            .step(&mut scene, [0.0, 0.0, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    physics.validate_scene_positions(&scene).unwrap();
    let identify = |node: NodeId| (node == composite).then(|| ObjectId("frame".into()));
    assert_eq!(
        serde_json::to_value(physics.checkpoint(identify).unwrap()).unwrap()["version"],
        9
    );
    let (scene_bad, anchor_bad, _composite_bad) = make_composite_joint_scene(false);
    let resolve_bad = |id: &ObjectId| (id.0 == "anchor").then_some(anchor_bad);
    assert!(Scene3dPhysics::build_with_joints(&scene_bad, 4, resolve_bad).is_err());
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_unconvertible_triangles_fall_back_to_legacy_conservative() {
    // A mesh containing a degenerate triangle cannot form the bounded oriented
    // mesh; the scene keeps the legacy mixed path (conservative AABB, angular
    // disabled, legacy checkpoint versions) even though the triangle component
    // is valid for queries/legacy collisions.
    let mut scene = SceneGraph::new(4);
    let _ground = static_box_at(
        &mut scene,
        [0.0, -0.5, 0.0],
        [20.0, 1.0, 20.0],
        Quat::IDENTITY,
    );
    let mesh = scene
        .spawn(None, body_transform_3d([100.0, 0.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            mesh,
            crate::TriangleMesh3D {
                triangles: vec![
                    [[-1.0, 0.0, -1.0], [1.0, 0.0, -1.0], [1.0, 0.0, 1.0]],
                    [[-1.0, 0.0, -1.0], [0.0, 0.0, -1.0], [1.0, 0.0, -1.0]],
                ],
            },
        )
        .unwrap();
    let body = box_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        [1.0; 3],
        Quat::from_rotation_z(0.5),
        1.0,
        0.6,
    );
    let composite = bar(&mut scene, [4.0, 2.0, 0.0], Quat::IDENTITY, 2.0, 0.6);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(!physics.mesh_available());
    assert!(!physics.use_oriented_step());
    assert!(physics.angular_state(body).is_none());
    assert!(physics.angular_state(composite).is_none());
    for _ in 0..120 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let (box_center, _, _) = physics.body_state(body).unwrap();
    let aabb_half = 0.5 * (0.5_f64.cos() + 0.5_f64.sin());
    assert!(
        (box_center[1] - aabb_half).abs() < 0.06,
        "box={box_center:?} half={aabb_half}"
    );
    assert_eq!(
        scene.local(body).unwrap().rotation,
        Quat::from_rotation_z(0.5)
    );
    physics.validate_scene_positions(&scene).unwrap();
    let identify = |node: NodeId| match node {
        n if n == body => Some(ObjectId("box".into())),
        n if n == composite => Some(ObjectId("frame".into())),
        _ => None,
    };
    let wire = serde_json::to_value(physics.checkpoint(identify).unwrap()).unwrap();
    assert_eq!(wire["version"], 4);
    assert!(wire.get("composite_roots").is_none());

    // Out-of-range mesh coordinates (> 1e6) are likewise unconvertible and keep
    // the legacy path.
    let mut scene = SceneGraph::new(3);
    let _ground = static_box_at(
        &mut scene,
        [0.0, -0.5, 0.0],
        [20.0, 1.0, 20.0],
        Quat::IDENTITY,
    );
    let mesh = scene
        .spawn(None, body_transform_3d([2_000_000.0, 0.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            mesh,
            crate::TriangleMesh3D {
                triangles: vec![[[-1.0, 0.0, -1.0], [1.0, 0.0, -1.0], [1.0, 0.0, 1.0]]],
            },
        )
        .unwrap();
    let body = box_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        [1.0; 3],
        Quat::from_rotation_z(0.4),
        1.0,
        0.6,
    );
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(!physics.mesh_available());
    assert!(!physics.use_oriented_step());
    for _ in 0..60 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let (center, _, _) = physics.body_state(body).unwrap();
    let aabb_half = 0.5 * (0.4_f64.cos() + 0.4_f64.sin());
    assert!(
        (center[1] - aabb_half).abs() < 0.06,
        "box={center:?} half={aabb_half}"
    );
    physics.validate_scene_positions(&scene).unwrap();
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_removal_and_readdition_rebind_switches_modes_and_versions() {
    let mut scene = SceneGraph::new(4);
    let mesh = flat_floor_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 8.0);
    let box_owner = box_at(
        &mut scene,
        [0.0, 2.0, 0.0],
        [1.0; 3],
        Quat::from_rotation_x(0.5),
        1.0,
        0.6,
    );
    let composite = bar(
        &mut scene,
        [3.0, 2.0, 0.0],
        Quat::from_rotation_x(0.5),
        2.0,
        0.6,
    );
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(physics.use_oriented_step());
    for _ in 0..10 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let identify = |node: NodeId| match node {
        n if n == box_owner => Some(ObjectId("box".into())),
        n if n == composite => Some(ObjectId("frame".into())),
        _ => None,
    };
    assert_eq!(
        serde_json::to_value(physics.checkpoint(identify).unwrap()).unwrap()["version"],
        7
    );
    let box_state = physics.body_state(box_owner).unwrap();
    let composite_state = physics.composite_state(composite).unwrap();

    // Remove the triangle mesh: rebind switches to the composite-inclusive
    // non-mesh oriented world and checkpoint v6 (oriented composite present).
    scene
        .remove_component::<crate::TriangleMesh3D>(mesh)
        .unwrap();
    crate::synchronize_rigid_bodies(&scene, None, Some(&mut physics), |_| None).unwrap();
    assert!(!physics.mesh_available());
    assert!(physics.use_oriented_step());
    assert_eq!(physics.body_state(box_owner).unwrap(), box_state);
    assert_eq!(physics.composite_state(composite).unwrap(), composite_state);
    assert_eq!(
        serde_json::to_value(physics.checkpoint(identify).unwrap()).unwrap()["version"],
        6
    );
    physics.validate_scene_positions(&scene).unwrap();

    // Re-add a valid mesh: rebind returns to the oriented mesh world and v7,
    // then the bodies continue falling onto the mesh and settle.
    let _mesh = flat_floor_mesh(&mut scene, [0.0; 3], Quat::IDENTITY, 8.0);
    crate::synchronize_rigid_bodies(&scene, None, Some(&mut physics), |_| None).unwrap();
    assert!(physics.mesh_available());
    assert!(physics.use_oriented_step());
    let saved = physics.checkpoint(identify).unwrap();
    assert_eq!(serde_json::to_value(&saved).unwrap()["version"], 7);
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored
        .restore(&saved, |id| match id.0.as_str() {
            "box" => Some(box_owner),
            "frame" => Some(composite),
            _ => None,
        })
        .unwrap();
    restored.validate_scene_positions(&scene).unwrap();
    for _ in 0..420 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 12)
            .unwrap();
    }
    let (box_center, _, _) = physics.body_state(box_owner).unwrap();
    assert!((box_center[1] - 0.5).abs() < 0.06, "box={box_center:?}");
    let (composite_center, _, _) = physics.composite_state(composite).unwrap();
    assert!(
        (composite_center[1] - 0.5).abs() < 0.06,
        "composite={composite_center:?}"
    );
    physics.validate_scene_positions(&scene).unwrap();
}

// ---------------------------------------------------------------------------
// Combined oriented scene + static triangle mesh: randomized invariants
// ---------------------------------------------------------------------------

/// Small deterministic LCG so the randomized combined-path checks are fully
/// reproducible (same seed state on every run/platform).
struct Rand64(u64);

impl Rand64 {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    fn next_f64(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 11) as f64) / ((1u64 << 53) as f64)
    }

    fn range(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next_f64()
    }

    fn unit_vector(&mut self) -> [f64; 3] {
        loop {
            let vector = [
                self.range(-1.0, 1.0),
                self.range(-1.0, 1.0),
                self.range(-1.0, 1.0),
            ];
            let length = norm(vector);
            if (0.2..=1.0).contains(&length) {
                return scale(vector, length.recip());
            }
        }
    }

    fn orientation(&mut self) -> [f64; 4] {
        let axis = self.unit_vector();
        let angle = self.range(-std::f64::consts::PI, std::f64::consts::PI);
        quat_from_axis_angle(axis, angle).expect("valid axis")
    }
}

fn combined_mesh_from(raw: &[[[f64; 3]; 3]]) -> TriangleMesh3D {
    TriangleMesh3D::from_triangles(raw).expect("valid combined test mesh")
}

/// Thin vertical wall at x = 0 spanning y, z in [-half, half].
fn combined_wall_mesh(half: f64) -> TriangleMesh3D {
    combined_mesh_from(&[
        [[0.0, -half, -half], [0.0, half, -half], [0.0, half, half]],
        [[0.0, -half, -half], [0.0, half, half], [0.0, -half, half]],
    ])
}

/// Flat floor at y = 0 spanning x, z in [-half, half].
fn combined_floor_mesh(half: f64) -> TriangleMesh3D {
    combined_mesh_from(&[
        [[-half, 0.0, -half], [half, 0.0, -half], [half, 0.0, half]],
        [[-half, 0.0, -half], [half, 0.0, half], [-half, 0.0, half]],
    ])
}

fn box_world_x_range(body: &ObbBody3D) -> (f64, f64) {
    let aabb = body.aabb();
    (
        aabb.center[0] - aabb.half_extents[0],
        aabb.center[0] + aabb.half_extents[0],
    )
}

fn capsule_world_x_range(body: &OrientedCapsuleBody3D) -> (f64, f64) {
    let (min, max) = body.capsule().aabb();
    (min[0], max[0])
}

fn composite_world_x_range(body: &OrientedCompositeBody3D) -> (f64, f64) {
    body.world_parts()
        .iter()
        .map(|shape| {
            let aabb = shape.aabb();
            (
                aabb.center[0] - aabb.half_extents[0],
                aabb.center[0] + aabb.half_extents[0],
            )
        })
        .fold((f64::INFINITY, f64::NEG_INFINITY), |best, range| {
            (best.0.min(range.0), best.1.max(range.1))
        })
}

fn box_world_bottom(body: &ObbBody3D) -> f64 {
    let aabb = body.aabb();
    aabb.center[1] - aabb.half_extents[1]
}

fn capsule_world_bottom(body: &OrientedCapsuleBody3D) -> f64 {
    body.capsule().aabb().0[1]
}

fn composite_world_bottom(body: &OrientedCompositeBody3D) -> f64 {
    body.world_parts()
        .iter()
        .map(|shape: &CompositeWorldShape| {
            let aabb = shape.aabb();
            aabb.center[1] - aabb.half_extents[1]
        })
        .fold(f64::INFINITY, f64::min)
}

/// Deterministic randomized invariants for the combined oriented-world +
/// static-mesh step (`step_oriented_scene_with_mesh_3d_ccd`):
/// 1. fast translated + spinning boxes, capsules, spheres and composites must
///    not tunnel through a thin mesh wall, and the wall contact must change
///    their motion (an unconstrained tick would carry every body far past it);
/// 2. bodies and composites dropped onto a mesh floor with gravity keep a
///    bounded contact gap (no fall-through/explosion) throughout the run;
/// 3. the whole scenario is bit-for-bit reproducible for a fixed seed.
///
/// This mirrors the standalone triangle-core randomized tests for the combined
/// path; the combined world intentionally differs in documented ways (see the
/// divergence notes on `oriented_composite_3d::step_oriented_scene_with_mesh_3d`):
/// candidate culling uses the composite world's part-extent margin (a superset
/// of the contact band), contact order is pair constraints then part/triangle
/// mesh constraints, and sleep uses the composite support graph +
/// COM-in-contact-hull with the triangle core's slope speed limit rather than
/// the standalone single-body wrench model.
#[test]
#[allow(clippy::too_many_lines)]
fn randomized_combined_mesh_scene_ccd_and_floor_gaps_stay_bounded() {
    let dt = 1.0 / 60.0;

    // Part 1: thin-wall CCD no-tunnel. Each case places one box, one capsule,
    // one sphere and one two-part composite on the +x side with random
    // rotations, spin and a velocity that would cross the wall in one tick.
    let wall = combined_wall_mesh(8.0);
    let statics = CompositeStatics3D {
        composites: &[],
        obbs: &[],
        capsules: &[],
        spheres: &[],
    };
    let mut lcg = Rand64::new(0x5ce3_d210_ccd0);
    for case in 0..16 {
        let box_orientation = lcg.orientation();
        let box_half = [
            lcg.range(0.08, 0.35),
            lcg.range(0.08, 0.35),
            lcg.range(0.08, 0.35),
        ];
        let box_axes = [
            quat_rotate(box_orientation, [1.0, 0.0, 0.0]),
            quat_rotate(box_orientation, [0.0, 1.0, 0.0]),
            quat_rotate(box_orientation, [0.0, 0.0, 1.0]),
        ];
        let box_reach = (0..3)
            .map(|axis| box_axes[axis][0].abs() * box_half[axis])
            .sum::<f64>();
        let box_x = 1.2 + box_reach + lcg.range(0.0, 0.6);
        let mut box_body = ObbBody3D::new_oriented(
            [
                box_x,
                -1.5 + lcg.range(-0.3, 0.3),
                -1.2 + lcg.range(-0.3, 0.3),
            ],
            box_half,
            box_orientation,
            1.0,
            0.0,
            0.3,
        )
        .expect("random box");
        box_body.velocity = [-(box_x + box_reach + 1.5) / dt, 0.0, 0.0];
        box_body.angular_velocity = scale(lcg.unit_vector(), lcg.range(0.0, 60.0));

        let capsule_axis = lcg.unit_vector();
        let capsule_radius = lcg.range(0.08, 0.25);
        let capsule_half_segment = lcg.range(0.1, 0.5);
        let capsule_reach = capsule_half_segment * capsule_axis[0].abs() + capsule_radius;
        let capsule_x = 1.2 + capsule_reach + lcg.range(0.0, 0.6);
        let mut capsule_body = OrientedCapsuleBody3D::new(
            [
                capsule_x,
                1.5 + lcg.range(-0.3, 0.3),
                -1.2 + lcg.range(-0.3, 0.3),
            ],
            capsule_axis,
            capsule_half_segment,
            capsule_radius,
            1.0,
            0.0,
            0.3,
        )
        .expect("random capsule");
        capsule_body.velocity = [-(capsule_x + capsule_reach + 1.5) / dt, 0.0, 0.0];
        capsule_body.angular_velocity = scale(lcg.unit_vector(), lcg.range(0.0, 60.0));

        let sphere_radius = lcg.range(0.08, 0.25);
        let sphere_x = 1.2 + sphere_radius + lcg.range(0.0, 0.6);
        let mut sphere_body = SphereBody3D::new(
            [
                sphere_x,
                -1.5 + lcg.range(-0.3, 0.3),
                1.2 + lcg.range(-0.3, 0.3),
            ],
            sphere_radius,
            1.0,
            0.0,
            0.3,
        )
        .expect("random sphere");
        sphere_body.velocity = [-(sphere_x + sphere_radius + 1.5) / dt, 0.0, 0.0];
        sphere_body.angular_velocity = scale(lcg.unit_vector(), lcg.range(0.0, 60.0));

        let orbit = lcg.range(0.5, 1.5);
        let half_a = [
            lcg.range(0.08, 0.25),
            lcg.range(0.08, 0.25),
            lcg.range(0.08, 0.25),
        ];
        let half_b = [
            lcg.range(0.08, 0.25),
            lcg.range(0.08, 0.25),
            lcg.range(0.08, 0.25),
        ];
        let parts = vec![
            CompositePart::box_at(
                [-orbit, lcg.range(-0.3, 0.3), lcg.range(-0.3, 0.3)],
                half_a,
                1.0,
                0.0,
                0.3,
            )
            .expect("part a"),
            CompositePart::box_at(
                [orbit, lcg.range(-0.3, 0.3), lcg.range(-0.3, 0.3)],
                half_b,
                1.0,
                0.0,
                0.3,
            )
            .expect("part b"),
        ];
        // Conservative reach: orbit lever + part diagonal + yz arm, so the
        // authored composite starts clearly on the +x side of the wall.
        let composite_reach = orbit + 1.1;
        let composite_x = composite_reach + 1.2 + lcg.range(0.0, 0.6);
        let mut composite = OrientedCompositeBody3D::from_parts(
            parts,
            [
                composite_x,
                1.5 + lcg.range(-0.3, 0.3),
                1.2 + lcg.range(-0.3, 0.3),
            ],
            lcg.orientation(),
        )
        .expect("random composite");
        composite.velocity = [-(composite_x + composite_reach + 1.5) / dt, 0.0, 0.0];
        composite.angular_velocity = scale(lcg.unit_vector(), lcg.range(40.0, 140.0));

        // Every body starts on the near (+x) side, with the unconstrained tick
        // ending beyond the wall.
        assert!(
            box_world_x_range(&box_body).0 > 0.2,
            "case {case}: box start"
        );
        assert!(
            capsule_world_x_range(&capsule_body).0 > 0.2,
            "case {case}: capsule start"
        );
        assert!(
            sphere_body.center[0] - sphere_body.radius > 0.2,
            "case {case}: sphere start"
        );
        assert!(
            composite_world_x_range(&composite).0 > 0.2,
            "case {case}: composite start"
        );

        let mut boxes = [box_body];
        let mut capsules = [capsule_body];
        let mut spheres = [sphere_body];
        let mut composites = [composite];
        {
            let mut bodies = CompositeBodies3D {
                composites: &mut composites,
                obbs: &mut boxes,
                capsules: &mut capsules,
                spheres: &mut spheres,
            };
            step_oriented_scene_with_mesh_3d_ccd(&mut bodies, &statics, &wall, [0.0; 3], dt, 12)
                .unwrap_or_else(|error| panic!("case {case}: combined ccd step failed: {error:?}"));
        }
        for (label, range, center_x) in [
            ("box", box_world_x_range(&boxes[0]), boxes[0].center[0]),
            (
                "capsule",
                capsule_world_x_range(&capsules[0]),
                capsules[0].center[0],
            ),
            (
                "sphere",
                (
                    spheres[0].center[0] - spheres[0].radius,
                    spheres[0].center[0] + spheres[0].radius,
                ),
                spheres[0].center[0],
            ),
            (
                "composite",
                composite_world_x_range(&composites[0]),
                composites[0].center[0],
            ),
        ] {
            assert!(
                range.0.is_finite() && range.1.is_finite() && center_x.is_finite(),
                "case {case} ({label}) non-finite state: range={range:?} center_x={center_x}"
            );
            assert!(
                range.0 > -0.12,
                "case {case} ({label}) tunneled through the mesh wall: min_x={} center_x={center_x}",
                range.0
            );
            assert!(
                center_x > 0.0,
                "case {case} ({label}) ended on the far side: center_x={center_x}"
            );
        }
        assert!(
            boxes[0].velocity.iter().all(|value| value.is_finite())
                && capsules[0].velocity.iter().all(|value| value.is_finite())
                && spheres[0].velocity.iter().all(|value| value.is_finite())
                && composites[0].velocity.iter().all(|value| value.is_finite()),
            "case {case}: non-finite velocity"
        );
    }

    // Part 2: mesh-floor contact gap and boundedness with gravity, repeated
    // twice from the same seed to assert bit-for-bit determinism.
    let floor = combined_floor_mesh(12.0);
    let mut runs: Vec<Vec<u64>> = Vec::new();
    for _repeat in 0..2 {
        let mut lcg = Rand64::new(0xf100_900d_9a9e);
        let mut bits = Vec::new();
        for case in 0..8 {
            let mut box_body = ObbBody3D::new_oriented(
                [
                    lcg.range(-1.5, 1.5),
                    lcg.range(0.8, 3.0),
                    lcg.range(-1.5, 1.5),
                ],
                [
                    lcg.range(0.1, 0.35),
                    lcg.range(0.1, 0.35),
                    lcg.range(0.1, 0.35),
                ],
                lcg.orientation(),
                1.0,
                0.0,
                0.5,
            )
            .expect("floor box");
            box_body.velocity = [
                lcg.range(-0.4, 0.4),
                lcg.range(-0.2, 0.2),
                lcg.range(-0.4, 0.4),
            ];
            box_body.angular_velocity = scale(lcg.unit_vector(), lcg.range(0.0, 3.0));
            let mut capsule_body = OrientedCapsuleBody3D::new(
                [
                    lcg.range(-1.5, 1.5),
                    lcg.range(0.8, 3.0),
                    lcg.range(-1.5, 1.5),
                ],
                lcg.unit_vector(),
                lcg.range(0.1, 0.5),
                lcg.range(0.08, 0.25),
                1.0,
                0.0,
                0.5,
            )
            .expect("floor capsule");
            capsule_body.velocity = [
                lcg.range(-0.4, 0.4),
                lcg.range(-0.2, 0.2),
                lcg.range(-0.4, 0.4),
            ];
            capsule_body.angular_velocity = scale(lcg.unit_vector(), lcg.range(0.0, 3.0));
            let mut sphere_body = SphereBody3D::new(
                [
                    lcg.range(-1.5, 1.5),
                    lcg.range(0.8, 3.0),
                    lcg.range(-1.5, 1.5),
                ],
                lcg.range(0.1, 0.35),
                1.0,
                0.0,
                0.5,
            )
            .expect("floor sphere");
            sphere_body.velocity = [
                lcg.range(-0.4, 0.4),
                lcg.range(-0.2, 0.2),
                lcg.range(-0.4, 0.4),
            ];
            sphere_body.angular_velocity = scale(lcg.unit_vector(), lcg.range(0.0, 3.0));
            let orbit = lcg.range(0.3, 1.0);
            let half_a = [
                lcg.range(0.1, 0.3),
                lcg.range(0.1, 0.3),
                lcg.range(0.1, 0.3),
            ];
            let half_b = [
                lcg.range(0.1, 0.3),
                lcg.range(0.1, 0.3),
                lcg.range(0.1, 0.3),
            ];
            let parts = vec![
                CompositePart::box_at(
                    [-orbit, lcg.range(-0.2, 0.2), lcg.range(-0.2, 0.2)],
                    half_a,
                    1.0,
                    0.0,
                    0.5,
                )
                .expect("floor part a"),
                CompositePart::box_at(
                    [orbit, lcg.range(-0.2, 0.2), lcg.range(-0.2, 0.2)],
                    half_b,
                    1.0,
                    0.0,
                    0.5,
                )
                .expect("floor part b"),
            ];
            let mut composite = OrientedCompositeBody3D::from_parts(
                parts,
                [
                    lcg.range(-1.2, 1.2),
                    lcg.range(1.0, 3.0),
                    lcg.range(-1.2, 1.2),
                ],
                lcg.orientation(),
            )
            .expect("floor composite");
            composite.velocity = [
                lcg.range(-0.4, 0.4),
                lcg.range(-0.2, 0.2),
                lcg.range(-0.4, 0.4),
            ];
            composite.angular_velocity = scale(lcg.unit_vector(), lcg.range(0.0, 3.0));

            let mut boxes = [box_body];
            let mut capsules = [capsule_body];
            let mut spheres = [sphere_body];
            let mut composites = [composite];
            for tick in 0..240 {
                {
                    let mut bodies = CompositeBodies3D {
                        composites: &mut composites,
                        obbs: &mut boxes,
                        capsules: &mut capsules,
                        spheres: &mut spheres,
                    };
                    step_oriented_scene_with_mesh_3d_ccd(
                        &mut bodies,
                        &statics,
                        &floor,
                        [0.0, -9.81, 0.0],
                        dt,
                        10,
                    )
                    .unwrap_or_else(|error| {
                        panic!("floor case {case} tick {tick}: combined step failed: {error:?}")
                    });
                }
                let bottoms = [
                    box_world_bottom(&boxes[0]),
                    capsule_world_bottom(&capsules[0]),
                    spheres[0].center[1] - spheres[0].radius,
                    composite_world_bottom(&composites[0]),
                ];
                let min_bottom = bottoms.iter().copied().fold(f64::INFINITY, f64::min);
                assert!(
                    min_bottom > -0.15,
                    "floor case {case} tick {tick}: body passed through the mesh floor: {min_bottom} bottoms={bottoms:?}"
                );
                assert!(
                    bottoms.iter().all(|value| value.is_finite()),
                    "floor case {case} tick {tick}: non-finite bottom"
                );
                for (label, center, velocity, angular) in [
                    (
                        "box",
                        boxes[0].center,
                        boxes[0].velocity,
                        boxes[0].angular_velocity,
                    ),
                    (
                        "capsule",
                        capsules[0].center,
                        capsules[0].velocity,
                        capsules[0].angular_velocity,
                    ),
                    (
                        "sphere",
                        spheres[0].center,
                        spheres[0].velocity,
                        spheres[0].angular_velocity,
                    ),
                    (
                        "composite",
                        composites[0].center,
                        composites[0].velocity,
                        composites[0].angular_velocity,
                    ),
                ] {
                    assert!(
                        center.iter().all(|value| value.is_finite())
                            && center[0].abs() < 20.0
                            && center[2].abs() < 20.0
                            && center[1].abs() < 20.0,
                        "floor case {case} tick {tick} ({label}) escaped bounds: {center:?}"
                    );
                    assert!(
                        velocity.iter().all(|value| value.is_finite())
                            && velocity.iter().all(|value| value.abs() < 30.0),
                        "floor case {case} tick {tick} ({label}) velocity exploded: {velocity:?}"
                    );
                    assert!(
                        angular.iter().all(|value| value.is_finite())
                            && angular.iter().all(|value| value.abs() < 60.0),
                        "floor case {case} tick {tick} ({label}) spin exploded: {angular:?}"
                    );
                }
            }
            // At the end of the run every dynamic shape must be resting on or
            // just above the mesh floor (bounded contact gap, nothing fell
            // through).
            let final_bottoms = [
                box_world_bottom(&boxes[0]),
                capsule_world_bottom(&capsules[0]),
                spheres[0].center[1] - spheres[0].radius,
                composite_world_bottom(&composites[0]),
            ];
            for (label, bottom) in ["box", "capsule", "sphere", "composite"]
                .iter()
                .zip(final_bottoms)
            {
                assert!(
                    bottom > -0.1 && bottom < 0.8,
                    "floor case {case} ({label}) settled with unexpected contact gap: bottom={bottom}"
                );
            }
            for value in final_bottoms {
                bits.push(value.to_bits());
            }
            bits.extend(boxes[0].center.iter().map(|value| value.to_bits()));
            bits.extend(capsules[0].center.iter().map(|value| value.to_bits()));
            bits.extend(spheres[0].center.iter().map(|value| value.to_bits()));
            bits.extend(composites[0].center.iter().map(|value| value.to_bits()));
        }
        runs.push(bits);
    }
    assert_eq!(
        runs[0], runs[1],
        "combined mesh scenario must be deterministic"
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn mesh_joint_oriented_features_run_on_valid_mesh_and_reject_unconvertible_mesh()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::joints::{PhysicsJoint, PhysicsJointKind};

    let make_scene = |valid_mesh: bool,
                      kind: PhysicsJointKind|
     -> Result<
        (SceneGraph, NodeId, NodeId, Scene3dPhysics),
        Box<dyn std::error::Error>,
    > {
        let mut scene = SceneGraph::new(4);
        let _mesh = add_mesh_node(&mut scene, valid_mesh);
        let anchor = static_box_at(&mut scene, [0.0, 3.0, 0.0], [0.5; 3], Quat::IDENTITY);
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
                local_anchor: [0.0, 1.0, 0.0],
                kind,
            },
        )?;
        let resolve = |id: &ObjectId| (id.0 == "anchor").then_some(anchor);
        let physics = Scene3dPhysics::build_with_joints(&scene, 4, resolve)?;
        Ok((scene, anchor, owner, physics))
    };
    let oriented_hinges = [
        (
            "limits",
            PhysicsJointKind::Hinge {
                axis: [0.0, 1.0, 0.0],
                min_angle_rad: -0.5,
                max_angle_rad: 0.5,
                motor_target_velocity: 0.0,
                motor_max_torque: 0.0,
            },
        ),
        (
            "motor",
            PhysicsJointKind::Hinge {
                axis: [0.0, 1.0, 0.0],
                min_angle_rad: -std::f32::consts::PI,
                max_angle_rad: std::f32::consts::PI,
                motor_target_velocity: 2.0,
                motor_max_torque: 2.0,
            },
        ),
        (
            "non-vertical axis",
            PhysicsJointKind::Hinge {
                axis: [0.0, 0.0, 1.0],
                min_angle_rad: -std::f32::consts::PI,
                max_angle_rad: std::f32::consts::PI,
                motor_target_velocity: 0.0,
                motor_max_torque: 0.0,
            },
        ),
    ];

    // Valid mesh + oriented hinge feature: preflight and build accept, the
    // joint+mesh oriented path runs, and checkpoints use the v9 layout.
    let (mut scene, anchor, owner, mut physics) = make_scene(
        true,
        PhysicsJointKind::Hinge {
            axis: [0.0, 0.0, 1.0],
            min_angle_rad: -0.5,
            max_angle_rad: 0.5,
            motor_target_velocity: 2.0,
            motor_max_torque: 2.0,
        },
    )?;
    assert!(physics.use_oriented_step());
    assert!(physics.mesh_available());
    assert!(
        crate::validate_physics_joints(&scene, |id| (id.0 == "anchor").then_some(anchor)).is_ok()
    );
    for _ in 0..60 {
        physics.step(&mut scene, [0.0, 0.0, 0.0], 1.0 / 60.0, 12)?;
    }
    physics.validate_scene_positions(&scene)?;
    let (_, orientation) = physics.angular_state(owner).unwrap();
    let twist = physics::oriented_3d::quat_angle_between(orientation, [0.0, 0.0, 0.0, 1.0]);
    assert!(
        twist > 0.2 && twist <= 0.55,
        "mesh+joint hinge motor/limits must be simulated (not ignored): twist={twist}"
    );
    let identify = |node: NodeId| (node == owner).then(|| ObjectId("box".into()));
    assert_eq!(
        serde_json::to_value(physics.checkpoint(identify)?)?["version"],
        9
    );

    // Unconvertible (degenerate) mesh + oriented hinge feature: rejected by
    // both preflight and build instead of falling back to a point-link that
    // ignores the hinge parameters.
    for (label, kind) in oriented_hinges {
        let mut scene = SceneGraph::new(4);
        let _mesh = add_mesh_node(&mut scene, false);
        let anchor = static_box_at(&mut scene, [0.0, 3.0, 0.0], [0.5; 3], Quat::IDENTITY);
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
                local_anchor: [0.0, 1.0, 0.0],
                kind,
            },
        )?;
        let resolve = |id: &ObjectId| (id.0 == "anchor").then_some(anchor);
        let preflight = crate::validate_physics_joints(&scene, resolve)
            .expect_err("oriented hinge on unconvertible mesh must be rejected");
        assert!(
            preflight.contains("oriented joint features require a convertible triangle mesh"),
            "{label} preflight: {preflight}"
        );
        let error = Scene3dPhysics::build_with_joints(&scene, 4, resolve)
            .expect_err("oriented hinge on unconvertible mesh must be rejected");
        assert!(
            error
                .to_string()
                .contains("oriented joint features require a convertible triangle mesh"),
            "{label} build: {error}"
        );
    }

    // Free vertical-axis hinge without limits or motor on a valid mesh keeps
    // the historical legacy point-link fallback (no oriented state).
    let (mut scene, _anchor, owner, mut physics) = make_scene(
        true,
        PhysicsJointKind::Hinge {
            axis: [0.0, 1.0, 0.0],
            min_angle_rad: -std::f32::consts::PI,
            max_angle_rad: std::f32::consts::PI,
            motor_target_velocity: 0.0,
            motor_max_torque: 0.0,
        },
    )?;
    assert_eq!(physics.joint_count(), 1);
    assert!(!physics.use_oriented_step());
    assert!(physics.mesh_available());
    for _ in 0..30 {
        physics.step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)?;
    }
    let (center, _, _) = physics.body_state(owner).unwrap();
    assert!(
        (center[0]).abs() < 0.05 && (center[1] - 2.0).abs() < 0.05,
        "free vertical hinge fallback should hold the link: {center:?}"
    );
    physics.validate_scene_positions(&scene)?;
    let identify = |node: NodeId| (node == owner).then(|| ObjectId("box".into()));
    let wire = serde_json::to_value(physics.checkpoint(identify)?)?;
    assert_eq!(
        wire["version"], 2,
        "free vertical hinge fallback stays on the legacy layout, not v9"
    );
    assert!(wire.get("composite_roots").is_none());

    // Rotated weld frames on a valid mesh run oriented joints (v9); the same
    // weld on an unconvertible mesh is rejected by preflight and build.
    for valid_mesh in [true, false] {
        let mut scene = SceneGraph::new(4);
        let _mesh = add_mesh_node(&mut scene, valid_mesh);
        let anchor = static_box_at(&mut scene, [0.0, 3.0, 0.0], [0.5; 3], Quat::IDENTITY);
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
                local_anchor: [0.0, 1.0, 0.0],
                kind: PhysicsJointKind::Fixed {
                    relative_rotation: Quat::from_rotation_z(0.2).to_array(),
                },
            },
        )?;
        let resolve = |id: &ObjectId| (id.0 == "anchor").then_some(anchor);
        if valid_mesh {
            crate::validate_physics_joints(&scene, resolve)?;
            let mut physics = Scene3dPhysics::build_with_joints(&scene, 4, resolve)?;
            assert!(physics.use_oriented_step());
            for _ in 0..20 {
                physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 10)?;
            }
            let (_, orientation) = physics.angular_state(owner).unwrap();
            assert!(
                physics::oriented_3d::quat_angle_between(
                    orientation,
                    [0.0, 0.0, 0.09801714, 0.9951847]
                ) < 0.05,
                "mesh+joint weld should rotate the owner to Z 0.2: {orientation:?}"
            );
            physics.validate_scene_positions(&scene)?;
            assert_eq!(
                serde_json::to_value(
                    physics.checkpoint(|n| (n == owner).then(|| ObjectId("box".into())))?
                )?["version"],
                9
            );
        } else {
            assert!(
                crate::validate_physics_joints(&scene, resolve).is_err(),
                "rotated weld on unconvertible mesh must be rejected"
            );
            assert!(Scene3dPhysics::build_with_joints(&scene, 4, resolve).is_err());
        }
    }
    Ok(())
}
