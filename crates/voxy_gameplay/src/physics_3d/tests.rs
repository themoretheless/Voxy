use super::*;
use crate::joints::{PhysicsJoint, PhysicsJointKind};
use voxy_scene::Transform;

fn body() -> RigidBody3D {
    RigidBody3D {
        size: [1.0; 3],
        mass: 1.0,
        restitution: 0.0,
        friction: 0.6,
    }
}

#[test]
fn falling_body_writes_back_to_the_scene_and_sleeps() {
    let mut scene = SceneGraph::new(2);
    let floor = scene
        .spawn(None, body_transform_3d([0.0, -0.5, 0.0]))
        .unwrap();
    scene
        .insert_component(
            floor,
            StaticBody3D {
                size: [10.0, 1.0, 10.0],
                restitution: 0.0,
                friction: 0.8,
            },
        )
        .unwrap();
    let body_node = scene
        .spawn(None, body_transform_3d([0.0, 4.0, 0.0]))
        .unwrap();
    scene.insert_component(body_node, body()).unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    for _ in 0..180 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    assert!((scene.local(body_node).unwrap().translation.y - 0.5).abs() < 0.02);
    let (_, velocity, sleeping) = physics.body_state(body_node).unwrap();
    assert!(velocity[1].abs() < 0.1);
    assert!(sleeping);
}

#[test]
fn checkpoint_restores_velocity_and_sleeping() {
    let mut scene = SceneGraph::new(1);
    let node = scene
        .spawn(None, body_transform_3d([0.0, 4.0, 0.0]))
        .unwrap();
    scene.insert_component(node, body()).unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    physics
        .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 4)
        .unwrap();
    let saved = physics
        .checkpoint(|owner| (owner == node).then(|| ObjectId("faller".into())))
        .unwrap();
    let mut restored = Scene3dPhysics::build(&scene, 8).unwrap();
    restored
        .restore(&saved, |id| {
            (id == &ObjectId("faller".into())).then_some(node)
        })
        .unwrap();
    let (_, saved_velocity, saved_sleeping) = physics.body_state(node).unwrap();
    let (_, restored_velocity, restored_sleeping) = restored.body_state(node).unwrap();
    assert!((saved_velocity[1] - restored_velocity[1]).abs() < 1e-6);
    assert_eq!(saved_sleeping, restored_sleeping);
}

#[test]
fn dynamic_distance_joint_relaxes_toward_rest_length() {
    let mut scene = SceneGraph::new(2);
    let left = scene
        .spawn(None, body_transform_3d([-3.0, 0.0, 0.0]))
        .unwrap();
    let right = scene
        .spawn(None, body_transform_3d([3.0, 0.0, 0.0]))
        .unwrap();
    scene.insert_component(left, body()).unwrap();
    scene.insert_component(right, body()).unwrap();
    scene
        .insert_component(
            left,
            PhysicsJoint {
                target: ObjectId("right".into()),
                target_anchor: [0.0; 3],
                local_anchor: [0.0; 3],
                kind: PhysicsJointKind::DistanceSpring {
                    rest_length: 1.0,
                    stiffness: 20.0,
                    damping: 2.0,
                },
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 8, |id| {
        (id == &ObjectId("right".into())).then_some(right)
    })
    .unwrap();
    assert_eq!(physics.joint_count(), 1);
    for _ in 0..90 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    }
    let a = physics.body_state(left).unwrap().0;
    let b = physics.body_state(right).unwrap().0;
    let distance = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
    assert!((0.5..4.0).contains(&distance), "distance {distance}");
}

#[test]
fn dynamic_fixed_joint_coincides_anchors() {
    let mut scene = SceneGraph::new(2);
    let left = scene
        .spawn(None, body_transform_3d([-2.0, 0.0, 0.0]))
        .unwrap();
    let right = scene
        .spawn(None, body_transform_3d([2.0, 0.0, 0.0]))
        .unwrap();
    scene.insert_component(left, body()).unwrap();
    scene.insert_component(right, body()).unwrap();
    scene
        .insert_component(
            left,
            PhysicsJoint {
                target: ObjectId("right".into()),
                target_anchor: [0.0, 0.5, 0.0],
                local_anchor: [0.0, -0.5, 0.0],
                kind: PhysicsJointKind::Fixed {
                    relative_rotation: [0.0, 0.0, 0.0, 1.0],
                },
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build_with_joints(&scene, 8, |id| {
        (id == &ObjectId("right".into())).then_some(right)
    })
    .unwrap();
    physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 4).unwrap();
    let a = physics.body_state(left).unwrap().0;
    let b = physics.body_state(right).unwrap().0;
    // owner anchor (a.y - .5) must coincide with target anchor (b.y + .5)
    let owner_anchor = a[1] - 0.5;
    let target_anchor = b[1] + 0.5;
    assert!((owner_anchor - target_anchor).abs() < 1e-3);
}

#[test]
fn composite_static_parts_support_a_sphere() {
    let mut scene = SceneGraph::new(2);
    let floor = scene
        .spawn(None, body_transform_3d([0.0, 0.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            floor,
            crate::CompositeCollider3D {
                parts: vec![crate::CompositePart3D {
                    center: [0.0, -0.5, 0.0],
                    size: [10.0, 1.0, 10.0],
                    ..Default::default()
                }],
            },
        )
        .unwrap();
    let ball = scene
        .spawn(None, body_transform_3d([0.0, 3.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            ball,
            RigidSphere3D {
                radius: 0.5,
                mass: 1.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert_eq!(physics.static_count(), 1);
    for _ in 0..180 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let (center, velocity, sleeping) = physics.sphere_state(ball).unwrap();
    assert!((center[1] - 0.5).abs() < 0.03, "center={center:?}");
    assert!(velocity[1].abs() < 0.1);
    assert!(sleeping);
}

#[test]
fn scene_sphere_rests_on_a_triangle_mesh() {
    let mut scene = SceneGraph::new(2);
    let mesh = scene.spawn(None, body_transform_3d([0.0; 3])).unwrap();
    scene
        .insert_component(
            mesh,
            crate::TriangleMesh3D {
                triangles: vec![[[-5.0, 0.0, -5.0], [5.0, 0.0, -5.0], [-5.0, 0.0, 5.0]]],
            },
        )
        .unwrap();
    let ball = scene
        .spawn(None, body_transform_3d([-1.0, 3.0, -1.0]))
        .unwrap();
    scene
        .insert_component(
            ball,
            RigidSphere3D {
                radius: 0.5,
                mass: 1.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert_eq!(physics.triangle_count(), 1);
    for _ in 0..180 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let (center, velocity, sleeping) = physics.sphere_state(ball).unwrap();
    assert!((center[1] - 0.5).abs() < 0.03, "center={center:?}");
    assert!(velocity[1].abs() < 0.1);
    assert!(sleeping);
}

#[test]
fn scene_capsule_rests_on_a_triangle_mesh() {
    let mut scene = SceneGraph::new(2);
    let mesh = scene.spawn(None, body_transform_3d([0.0; 3])).unwrap();
    scene
        .insert_component(
            mesh,
            crate::TriangleMesh3D {
                triangles: vec![[[-5.0, 0.0, -5.0], [5.0, 0.0, -5.0], [-5.0, 0.0, 5.0]]],
            },
        )
        .unwrap();
    let capsule = scene
        .spawn(None, body_transform_3d([-1.0, 3.0, -1.0]))
        .unwrap();
    scene
        .insert_component(
            capsule,
            RigidCapsule3D {
                radius: 0.3,
                half_height: 0.5,
                mass: 1.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    for _ in 0..180 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let (center, velocity, sleeping) = physics.capsule_state(capsule).unwrap();
    assert!((center[1] - 0.8).abs() < 0.03, "center={center:?}");
    assert!(velocity[1].abs() < 0.1);
    assert!(sleeping);
}

#[test]
fn scene_box_rests_on_a_triangle_mesh() {
    let mut scene = SceneGraph::new(2);
    let mesh = scene.spawn(None, body_transform_3d([0.0; 3])).unwrap();
    scene
        .insert_component(
            mesh,
            crate::TriangleMesh3D {
                triangles: vec![[[-5.0, 0.0, -5.0], [5.0, 0.0, -5.0], [-5.0, 0.0, 5.0]]],
            },
        )
        .unwrap();
    let body = scene
        .spawn(None, body_transform_3d([-1.0, 3.0, -1.0]))
        .unwrap();
    scene
        .insert_component(
            body,
            RigidBody3D {
                size: [1.0; 3],
                mass: 1.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    for _ in 0..180 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let (center, velocity, sleeping) = physics.body_state(body).unwrap();
    assert!((center[1] - 0.5).abs() < 0.03, "center={center:?}");
    assert!(velocity[1].abs() < 0.1);
    assert!(sleeping);
}

#[test]
fn scene_sphere_rests_on_a_static_box() {
    let mut scene = SceneGraph::new(2);
    let floor = scene
        .spawn(None, body_transform_3d([0.0, -0.5, 0.0]))
        .unwrap();
    scene
        .insert_component(
            floor,
            StaticBody3D {
                size: [10.0, 1.0, 10.0],
                restitution: 0.0,
                friction: 0.8,
            },
        )
        .unwrap();
    let ball = scene
        .spawn(None, body_transform_3d([0.0, 3.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            ball,
            RigidSphere3D {
                radius: 0.5,
                mass: 1.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert_eq!(physics.sphere_count(), 1);
    for _ in 0..180 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let (center, velocity, sleeping) = physics.sphere_state(ball).unwrap();
    assert!((center[1] - 0.5).abs() < 0.03, "center={center:?}");
    assert!(velocity[1].abs() < 0.1);
    assert!(sleeping);
}

#[test]
fn static_capsule_pushes_a_dynamic_box_down() {
    let mut scene = SceneGraph::new(2);
    let static_capsule = scene
        .spawn(None, body_transform_3d([0.0, 1.5, 0.0]))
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
    let box_node = scene
        .spawn(None, body_transform_3d([0.0, 0.8, 0.0]))
        .unwrap();
    scene
        .insert_component(
            box_node,
            RigidBody3D {
                size: [1.0; 3],
                mass: 1.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert_eq!(physics.static_capsule_count(), 1);
    for _ in 0..8 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    }
    let box_center = physics.body_state(box_node).unwrap().0;
    assert!(box_center[1] < 0.4, "box={box_center:?}");
}

#[test]
fn static_capsule_pushes_a_dynamic_sphere_down() {
    let mut scene = SceneGraph::new(2);
    let static_capsule = scene
        .spawn(None, body_transform_3d([0.0, 1.5, 0.0]))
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
    let sphere_node = scene
        .spawn(None, body_transform_3d([0.0, 0.8, 0.0]))
        .unwrap();
    scene
        .insert_component(
            sphere_node,
            RigidSphere3D {
                radius: 0.5,
                mass: 1.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    for _ in 0..8 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    }
    let sphere_center = physics.sphere_state(sphere_node).unwrap().0;
    assert!(sphere_center[1] < 0.4, "sphere={sphere_center:?}");
}

#[test]
fn dynamic_box_and_capsule_push_apart() {
    let mut scene = SceneGraph::new(2);
    let box_node = scene
        .spawn(None, body_transform_3d([-0.6, 0.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            box_node,
            RigidBody3D {
                size: [1.0; 3],
                mass: 1.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    let capsule = scene
        .spawn(None, body_transform_3d([0.1, 0.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            capsule,
            RigidCapsule3D {
                radius: 0.3,
                half_height: 0.5,
                mass: 1.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    for _ in 0..8 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    }
    let box_center = physics.body_state(box_node).unwrap().0;
    let capsule_center = physics.capsule_state(capsule).unwrap().0;
    let separation = (box_center[0] - capsule_center[0]).abs();
    assert!(separation > 0.75, "separation={separation}");
}

#[test]
fn dynamic_composite_falls_as_one_rigid_group_and_sleeps() {
    let mut scene = SceneGraph::new(2);
    let floor = scene
        .spawn(None, body_transform_3d([0.0, -0.5, 0.0]))
        .unwrap();
    scene
        .insert_component(
            floor,
            StaticBody3D {
                size: [10.0, 1.0, 10.0],
                restitution: 0.0,
                friction: 0.8,
            },
        )
        .unwrap();
    let body = scene
        .spawn(None, body_transform_3d([0.0, 3.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            body,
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
                mass: 2.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    for _ in 0..180 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let root = scene.local(body).unwrap().translation;
    assert!((root.y - 0.5).abs() < 0.05, "root={root:?}");
    assert!(root.x.abs() < 0.05, "root={root:?}");
    let (center, velocity, sleeping) = physics.composite_state(body).unwrap();
    assert!((center[1] - 0.5).abs() < 0.05);
    assert!(velocity[1].abs() < 0.1);
    assert!(sleeping);
}

#[test]
fn scene_capsule_rests_on_a_static_box() {
    let mut scene = SceneGraph::new(2);
    let floor = scene
        .spawn(None, body_transform_3d([0.0, -0.5, 0.0]))
        .unwrap();
    scene
        .insert_component(
            floor,
            StaticBody3D {
                size: [10.0, 1.0, 10.0],
                restitution: 0.0,
                friction: 0.8,
            },
        )
        .unwrap();
    let capsule = scene
        .spawn(None, body_transform_3d([0.0, 3.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            capsule,
            RigidCapsule3D {
                radius: 0.3,
                half_height: 0.5,
                mass: 1.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert_eq!(physics.capsule_count(), 1);
    for _ in 0..180 {
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
    }
    let (center, velocity, sleeping) = physics.capsule_state(capsule).unwrap();
    assert!((center[1] - 0.8).abs() < 0.03, "center={center:?}");
    assert!(velocity[1].abs() < 0.1);
    assert!(sleeping);
}

#[test]
fn dynamic_box_and_sphere_push_apart() {
    let mut scene = SceneGraph::new(2);
    let box_node = scene
        .spawn(None, body_transform_3d([-0.5, 0.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            box_node,
            RigidBody3D {
                size: [1.0; 3],
                mass: 1.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    let sphere_node = scene
        .spawn(None, body_transform_3d([0.6, 0.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            sphere_node,
            RigidSphere3D {
                radius: 0.5,
                mass: 1.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    for _ in 0..8 {
        physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
    }
    let box_center = physics.body_state(box_node).unwrap().0;
    let sphere_center = physics.sphere_state(sphere_node).unwrap().0;
    let distance = ((box_center[0] - sphere_center[0]).powi(2)
        + (box_center[1] - sphere_center[1]).powi(2)
        + (box_center[2] - sphere_center[2]).powi(2))
    .sqrt();
    assert!(distance > 0.95, "distance={distance}");
}

#[test]
fn rejects_parented_and_capacity_but_accepts_rotated_box() {
    let mut scene = SceneGraph::new(3);
    let parent = scene.spawn(None, Transform::default()).unwrap();
    let child = scene.spawn(Some(parent), Transform::default()).unwrap();
    scene.insert_component(child, body()).unwrap();
    assert!(Scene3dPhysics::build(&scene, 8).is_err());

    let mut scene = SceneGraph::new(2);
    let root = scene.spawn(None, Transform::default()).unwrap();
    let mut local = body_transform_3d([0.0; 3]);
    local.rotation = Quat::from_rotation_y(0.5);
    scene.set_local(root, local).unwrap();
    scene.insert_component(root, body()).unwrap();
    let physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert_eq!(physics.body_count(), 1);
    let (omega, orientation) = physics.angular_state(root).unwrap();
    assert_eq!(omega, [0.0; 3]);
    assert!(
        (orientation[3] - 0.25_f64.cos()).abs() < 1e-6,
        "{orientation:?}"
    );

    let extra = scene
        .spawn(None, body_transform_3d([2.0, 0.0, 0.0]))
        .unwrap();
    scene.insert_component(extra, body()).unwrap();
    assert!(Scene3dPhysics::build(&scene, 1).is_err());
}

#[test]
fn raycast_returns_closest_dynamic_or_static_target() {
    use crate::RaycastTarget;

    let mut scene = SceneGraph::new(3);
    let floor = scene
        .spawn(None, body_transform_3d([0.0, -0.5, 0.0]))
        .unwrap();
    scene
        .insert_component(
            floor,
            StaticBody3D {
                size: [10.0, 1.0, 10.0],
                restitution: 0.0,
                friction: 0.8,
            },
        )
        .unwrap();
    let ball = scene
        .spawn(None, body_transform_3d([0.0, 2.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            ball,
            RigidSphere3D {
                radius: 0.5,
                mass: 1.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let physics = Scene3dPhysics::build(&scene, 8).unwrap();
    let hit = physics
        .raycast([0.0, 5.0, 0.0], [0.0, -1.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.target, RaycastTarget::Sphere(ball));
    assert!((hit.distance - 2.5).abs() < 1e-6);
    let hit = physics
        .raycast([3.0, 5.0, 3.0], [0.0, -1.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.target, RaycastTarget::Static);
    assert_eq!(hit.owner, Some(floor));
    assert!((hit.distance - 5.0).abs() < 1e-6);
    assert!(physics.raycast([0.0; 3], [0.0; 3], 1.0).is_err());
    assert!(
        physics
            .raycast([0.0, 5.0, 0.0], [0.0, 1.0, 0.0], 100.0)
            .unwrap()
            .is_none()
    );
}

#[test]
fn raycast_returns_owners_for_static_spheres_and_triangles() {
    use crate::RaycastTarget;

    let mut scene = SceneGraph::new(4);
    let sphere_node = scene
        .spawn(None, body_transform_3d([2.0, 1.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            sphere_node,
            StaticSphere3D {
                radius: 0.5,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let mesh = scene.spawn(None, body_transform_3d([0.0; 3])).unwrap();
    scene
        .insert_component(
            mesh,
            crate::TriangleMesh3D {
                triangles: vec![[[-5.0, 0.0, -5.0], [5.0, 0.0, -5.0], [-5.0, 0.0, 5.0]]],
            },
        )
        .unwrap();
    let capsule_node = scene
        .spawn(None, body_transform_3d([3.0, 1.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            capsule_node,
            StaticCapsule3D {
                radius: 0.3,
                half_height: 0.5,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let physics = Scene3dPhysics::build(&scene, 8).unwrap();
    let sphere_hit = physics
        .raycast([2.0, 5.0, 0.0], [0.0, -1.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(sphere_hit.target, RaycastTarget::Static);
    assert_eq!(sphere_hit.owner, Some(sphere_node));
    let capsule_hit = physics
        .raycast([3.0, 5.0, 0.0], [0.0, -1.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(capsule_hit.owner, Some(capsule_node));
    assert!((capsule_hit.distance - 3.2).abs() < 1e-6);
    let triangle_hit = physics
        .raycast([-1.0, 5.0, -1.0], [0.0, -1.0, 0.0], 100.0)
        .unwrap()
        .unwrap();
    assert_eq!(triangle_hit.owner, Some(mesh));
    assert!((triangle_hit.distance - 5.0).abs() < 1e-6);
}

#[test]
fn overlap_sphere_returns_dynamic_and_static_targets() {
    use crate::RaycastTarget;

    let mut scene = SceneGraph::new(3);
    let floor = scene
        .spawn(None, body_transform_3d([0.0, -0.5, 0.0]))
        .unwrap();
    scene
        .insert_component(
            floor,
            StaticBody3D {
                size: [10.0, 1.0, 10.0],
                restitution: 0.0,
                friction: 0.8,
            },
        )
        .unwrap();
    let ball = scene
        .spawn(None, body_transform_3d([0.0, 2.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            ball,
            RigidSphere3D {
                radius: 0.5,
                mass: 1.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let physics = Scene3dPhysics::build(&scene, 8).unwrap();
    let hits = physics.overlap_sphere([0.0, 2.0, 0.0], 0.6, 16).unwrap();
    assert!(
        hits.iter()
            .any(|hit| { hit.target == RaycastTarget::Sphere(ball) && hit.owner == Some(ball) })
    );
    assert!(!hits.iter().any(|hit| hit.owner == Some(floor)));
    let hits = physics.overlap_sphere([0.0, 0.0, 0.0], 0.5, 16).unwrap();
    assert!(
        hits.iter()
            .any(|hit| { hit.target == RaycastTarget::Static && hit.owner == Some(floor) })
    );
    assert!(!hits.iter().any(|hit| hit.owner == Some(ball)));
    assert!(physics.overlap_sphere([0.0; 3], -1.0, 16).is_err());
    assert!(physics.overlap_sphere([0.0; 3], 1.0, 0).is_err());
}

#[test]
fn impulses_and_velocity_wake_dynamic_bodies() {
    let mut scene = SceneGraph::new(3);
    let ball = scene
        .spawn(None, body_transform_3d([0.0, 2.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            ball,
            RigidSphere3D {
                radius: 0.5,
                mass: 2.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert!(physics.set_linear_velocity(ball, [1.0, 0.0, 0.0]).unwrap());
    let (_, velocity, sleeping) = physics.sphere_state(ball).unwrap();
    assert_eq!(velocity, [1.0, 0.0, 0.0]);
    assert!(!sleeping);
    assert!(physics.apply_impulse(ball, [0.0, 4.0, 0.0]).unwrap());
    let (_, velocity, _) = physics.sphere_state(ball).unwrap();
    assert_eq!(velocity, [1.0, 2.0, 0.0]);
    assert!(physics.apply_impulse(ball, [f64::NAN, 0.0, 0.0]).is_err());
    assert!(
        physics
            .set_linear_velocity(ball, [f64::INFINITY, 0.0, 0.0])
            .is_err()
    );
}

#[test]
fn teleporting_a_body_updates_its_center_and_wakes_it() {
    let mut scene = SceneGraph::new(2);
    let box_owner = scene
        .spawn(None, body_transform_3d([0.0, 2.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            box_owner,
            RigidBody3D {
                size: [1.0; 3],
                mass: 1.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(physics.set_translation(box_owner, [3.0, 4.0, 5.0]).unwrap());
    let (center, _, sleeping) = physics.body_state(box_owner).unwrap();
    assert_eq!(center, [3.0, 4.0, 5.0]);
    assert!(!sleeping);
    assert!(physics.set_translation(box_owner, [f64::NAN; 3]).is_err());
}

#[test]
fn sleeping_can_be_forced_on_and_off() {
    let mut scene = SceneGraph::new(2);
    let owner = scene
        .spawn(None, body_transform_3d([0.0, 2.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            owner,
            RigidSphere3D {
                radius: 0.5,
                mass: 1.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(physics.set_sleeping(owner, true));
    assert!(physics.sphere_state(owner).unwrap().2);
    assert!(physics.set_sleeping(owner, false));
    assert!(!physics.sphere_state(owner).unwrap().2);
}

#[test]
fn material_and_mass_can_be_updated_at_runtime() {
    let mut scene = SceneGraph::new(2);
    let owner = scene
        .spawn(None, body_transform_3d([0.0, 2.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            owner,
            RigidBody3D {
                size: [1.0; 3],
                mass: 1.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(physics.set_material(owner, 0.9, 0.7).unwrap());
    assert!(physics.set_mass(owner, 3.0).unwrap());
    let state = physics.body_state(owner).unwrap();
    assert_eq!(state.0, [0.0, 2.0, 0.0]);
    assert!(physics.set_material(owner, -1.0, 0.0).is_err());
    assert!(physics.set_mass(owner, 0.0).is_err());
}
