use super::*;
use crate::{OverlapHit, RaycastTarget};

fn add_static_box(scene: &mut SceneGraph, center: [f32; 3], size: [f32; 3]) -> NodeId {
    let owner = scene.spawn(None, body_transform_3d(center)).unwrap();
    scene
        .insert_component(
            owner,
            StaticBody3D {
                size,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    owner
}

fn add_static_sphere(scene: &mut SceneGraph, center: [f32; 3], radius: f32) -> NodeId {
    let owner = scene.spawn(None, body_transform_3d(center)).unwrap();
    scene
        .insert_component(
            owner,
            StaticSphere3D {
                radius,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    owner
}

fn add_static_capsule(
    scene: &mut SceneGraph,
    center: [f32; 3],
    radius: f32,
    half_height: f32,
) -> NodeId {
    let owner = scene.spawn(None, body_transform_3d(center)).unwrap();
    scene
        .insert_component(
            owner,
            StaticCapsule3D {
                radius,
                half_height,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    owner
}

fn add_triangle_mesh(
    scene: &mut SceneGraph,
    center: [f32; 3],
    triangles: Vec<[[f32; 3]; 3]>,
) -> NodeId {
    let owner = scene.spawn(None, body_transform_3d(center)).unwrap();
    scene
        .insert_component(owner, TriangleMesh3D { triangles })
        .unwrap();
    owner
}

fn add_rotated_triangle_mesh(
    scene: &mut SceneGraph,
    center: [f32; 3],
    rotation: Quat,
    triangles: Vec<[[f32; 3]; 3]>,
) -> NodeId {
    let owner = scene.spawn(None, body_transform_3d(center)).unwrap();
    let mut local = scene.local(owner).unwrap();
    local.rotation = rotation;
    scene.set_local(owner, local).unwrap();
    scene
        .insert_component(owner, TriangleMesh3D { triangles })
        .unwrap();
    owner
}

fn add_rigid_box(scene: &mut SceneGraph, center: [f32; 3], size: [f32; 3]) -> NodeId {
    let owner = scene.spawn(None, body_transform_3d(center)).unwrap();
    scene
        .insert_component(
            owner,
            RigidBody3D {
                size,
                mass: 1.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    owner
}

fn add_rigid_sphere(scene: &mut SceneGraph, center: [f32; 3], radius: f32) -> NodeId {
    let owner = scene.spawn(None, body_transform_3d(center)).unwrap();
    scene
        .insert_component(
            owner,
            RigidSphere3D {
                radius,
                mass: 1.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    owner
}

fn add_rigid_capsule(
    scene: &mut SceneGraph,
    center: [f32; 3],
    radius: f32,
    half_height: f32,
) -> NodeId {
    let owner = scene.spawn(None, body_transform_3d(center)).unwrap();
    scene
        .insert_component(
            owner,
            RigidCapsule3D {
                radius,
                half_height,
                mass: 1.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    owner
}

fn static_hit(owner: NodeId) -> OverlapHit {
    OverlapHit {
        target: RaycastTarget::Static,
        owner: Some(owner),
    }
}

fn body_hit(owner: NodeId) -> OverlapHit {
    OverlapHit {
        target: RaycastTarget::Body(owner),
        owner: Some(owner),
    }
}

fn sphere_hit(owner: NodeId) -> OverlapHit {
    OverlapHit {
        target: RaycastTarget::Sphere(owner),
        owner: Some(owner),
    }
}

fn capsule_hit(owner: NodeId) -> OverlapHit {
    OverlapHit {
        target: RaycastTarget::Capsule(owner),
        owner: Some(owner),
    }
}

#[test]
fn overlap_queries_cover_every_shape_family_in_family_order() {
    let mut scene = SceneGraph::new(16);
    let static_box = add_static_box(&mut scene, [-6.0, 0.0, 0.0], [1.0; 3]);
    let static_sphere = add_static_sphere(&mut scene, [-4.0, 0.0, 0.0], 0.5);
    let static_capsule = add_static_capsule(&mut scene, [-2.0, 0.0, 0.0], 0.5, 1.0);
    let mesh = add_triangle_mesh(
        &mut scene,
        [0.0, 0.0, 0.0],
        vec![
            [[-0.5, 0.0, -0.5], [0.5, 0.0, -0.5], [0.0, 0.0, 0.5]],
            [[-0.5, 0.0, 0.5], [0.5, 0.0, 0.5], [0.0, 0.0, -0.5]],
        ],
    );
    let dynamic_box = add_rigid_box(&mut scene, [4.0, 0.0, 0.0], [1.0; 3]);
    let dynamic_sphere = add_rigid_sphere(&mut scene, [6.0, 0.0, 0.0], 0.5);
    let dynamic_capsule = add_rigid_capsule(&mut scene, [8.0, 0.0, 0.0], 0.5, 1.0);
    let physics = Scene3dPhysics::build(&scene, 16).unwrap();
    let expected = vec![
        static_hit(static_box),
        static_hit(static_sphere),
        static_hit(static_capsule),
        static_hit(mesh),
        body_hit(dynamic_box),
        sphere_hit(dynamic_sphere),
        capsule_hit(dynamic_capsule),
    ];
    assert_eq!(
        physics
            .overlap_box([1.0, 0.0, 0.0], [8.0, 2.0, 2.0], 16)
            .unwrap(),
        expected
    );
    assert_eq!(
        physics
            .overlap_capsule([1.0, 0.0, 0.0], 2.0, 12.0, 16)
            .unwrap(),
        expected
    );
    assert_eq!(
        physics.overlap_sphere([1.0, 0.0, 0.0], 12.0, 16).unwrap(),
        expected
    );
    assert!(
        physics
            .overlap_box([5.0, 0.0, 0.0], [0.25; 3], 16)
            .unwrap()
            .is_empty()
    );
    assert!(
        physics
            .overlap_capsule([5.0, 0.0, 0.0], 0.25, 0.25, 16)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn overlap_box_handles_boxes_with_contact_containment_and_separation() {
    let mut scene = SceneGraph::new(8);
    let static_box = add_static_box(&mut scene, [0.0; 3], [2.0; 3]);
    let dynamic_box = add_rigid_box(&mut scene, [10.0, 0.0, 0.0], [2.0; 3]);
    let physics = Scene3dPhysics::build(&scene, 8).unwrap();
    let expected_static = vec![static_hit(static_box)];
    assert_eq!(
        physics.overlap_box([2.0, 0.0, 0.0], [1.0; 3], 8).unwrap(),
        expected_static
    );
    assert!(
        physics
            .overlap_box([2.000_001, 0.0, 0.0], [1.0; 3], 8)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_box([2.0, 2.0, 0.0], [1.0; 3], 8).unwrap(),
        expected_static
    );
    assert!(
        physics
            .overlap_box([2.000_001, 2.0, 0.0], [1.0; 3], 8)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_box([0.0; 3], [0.25; 3], 8).unwrap(),
        expected_static
    );
    assert_eq!(
        physics.overlap_box([0.0; 3], [3.0; 3], 8).unwrap(),
        expected_static
    );
    let expected_dynamic = vec![body_hit(dynamic_box)];
    assert_eq!(
        physics.overlap_box([12.0, 0.0, 0.0], [1.0; 3], 8).unwrap(),
        expected_dynamic
    );
    assert!(
        physics
            .overlap_box([12.000_001, 0.0, 0.0], [1.0; 3], 8)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_box([10.0, 0.0, 0.0], [0.25; 3], 8).unwrap(),
        expected_dynamic
    );
    assert_eq!(
        physics.overlap_box([10.0, 0.0, 0.0], [3.0; 3], 8).unwrap(),
        expected_dynamic
    );
    assert!(
        physics
            .overlap_box([-50.0, 0.0, 0.0], [1.0; 3], 8)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn overlap_box_handles_spheres_with_contact_containment_and_separation() {
    let mut scene = SceneGraph::new(8);
    let static_sphere = add_static_sphere(&mut scene, [0.0; 3], 0.5);
    let dynamic_sphere = add_rigid_sphere(&mut scene, [10.0, 0.0, 0.0], 0.5);
    let physics = Scene3dPhysics::build(&scene, 8).unwrap();
    let expected_static = vec![static_hit(static_sphere)];
    assert_eq!(
        physics.overlap_box([1.5, 0.0, 0.0], [1.0; 3], 8).unwrap(),
        expected_static
    );
    assert_eq!(
        physics.overlap_box([0.0, 1.5, 0.0], [1.0; 3], 8).unwrap(),
        expected_static
    );
    assert!(
        physics
            .overlap_box([1.500_001, 0.0, 0.0], [1.0; 3], 8)
            .unwrap()
            .is_empty()
    );
    assert!(
        physics
            .overlap_box([0.0, 1.500_001, 0.0], [1.0; 3], 8)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_box([0.0; 3], [0.25; 3], 8).unwrap(),
        expected_static
    );
    assert_eq!(
        physics.overlap_box([0.0; 3], [2.0; 3], 8).unwrap(),
        expected_static
    );
    let expected_dynamic = vec![sphere_hit(dynamic_sphere)];
    assert_eq!(
        physics.overlap_box([11.5, 0.0, 0.0], [1.0; 3], 8).unwrap(),
        expected_dynamic
    );
    assert!(
        physics
            .overlap_box([11.500_001, 0.0, 0.0], [1.0; 3], 8)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_box([10.0, 0.0, 0.0], [1.0; 3], 8).unwrap(),
        expected_dynamic
    );
    assert!(
        physics
            .overlap_box([50.0, 0.0, 0.0], [1.0; 3], 8)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn overlap_box_handles_capsules_with_contact_containment_and_separation() {
    let mut scene = SceneGraph::new(8);
    let static_capsule = add_static_capsule(&mut scene, [0.0; 3], 0.5, 1.0);
    let dynamic_capsule = add_rigid_capsule(&mut scene, [10.0, 0.0, 0.0], 0.5, 1.0);
    let physics = Scene3dPhysics::build(&scene, 8).unwrap();
    let expected_static = vec![static_hit(static_capsule)];
    assert_eq!(
        physics.overlap_box([1.5, 0.0, 0.0], [1.0; 3], 8).unwrap(),
        expected_static
    );
    assert_eq!(
        physics.overlap_box([0.0, 2.5, 0.0], [1.0; 3], 8).unwrap(),
        expected_static
    );
    assert!(
        physics
            .overlap_box([1.500_001, 0.0, 0.0], [1.0; 3], 8)
            .unwrap()
            .is_empty()
    );
    assert!(
        physics
            .overlap_box([0.0, 2.500_001, 0.0], [1.0; 3], 8)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_box([0.0; 3], [1.0, 2.0, 1.0], 8).unwrap(),
        expected_static
    );
    assert_eq!(
        physics.overlap_box([0.0; 3], [0.2; 3], 8).unwrap(),
        expected_static
    );
    assert_eq!(
        physics.overlap_box([0.0, 0.5, 0.0], [0.2; 3], 8).unwrap(),
        expected_static
    );
    let expected_dynamic = vec![capsule_hit(dynamic_capsule)];
    assert_eq!(
        physics.overlap_box([11.5, 0.0, 0.0], [1.0; 3], 8).unwrap(),
        expected_dynamic
    );
    assert!(
        physics
            .overlap_box([11.500_001, 0.0, 0.0], [1.0; 3], 8)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_box([10.0, 0.0, 0.0], [1.0; 3], 8).unwrap(),
        expected_dynamic
    );
    assert!(
        physics
            .overlap_box([50.0, 0.0, 0.0], [1.0; 3], 8)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn overlap_box_handles_triangle_face_vertex_edge_crossing_and_containment() {
    let mut scene = SceneGraph::new(16);
    let face = add_triangle_mesh(
        &mut scene,
        [0.0, 0.0, 0.0],
        vec![[[1.0, -4.0, -4.0], [1.0, 4.0, -4.0], [1.0, 0.0, 4.0]]],
    );
    let vertex = add_triangle_mesh(
        &mut scene,
        [10.0, 0.0, 0.0],
        vec![[[2.0, 1.0, 0.0], [3.0, 2.0, 1.0], [3.0, 0.0, -1.0]]],
    );
    let edge = add_triangle_mesh(
        &mut scene,
        [20.0, 0.0, 0.0],
        vec![[[2.0, 1.0, -2.0], [2.0, 1.0, 2.0], [2.5, 1.5, 0.0]]],
    );
    let crossing = add_triangle_mesh(
        &mut scene,
        [30.0, 0.0, 0.0],
        vec![[[-2.0, 0.0, -2.0], [2.0, 0.0, -2.0], [2.0, 0.0, 2.0]]],
    );
    let inside = add_triangle_mesh(
        &mut scene,
        [40.0, 0.0, 0.0],
        vec![[[-0.2, 0.0, -0.2], [0.2, 0.0, -0.2], [0.0, 0.1, 0.2]]],
    );
    let physics = Scene3dPhysics::build(&scene, 16).unwrap();

    assert_eq!(
        physics.overlap_box([0.0; 3], [1.0; 3], 16).unwrap(),
        vec![static_hit(face)]
    );
    assert!(
        physics
            .overlap_box([-0.000_001, 0.0, 0.0], [1.0; 3], 16)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_box([11.0, 0.0, 0.0], [1.0; 3], 16).unwrap(),
        vec![static_hit(vertex)]
    );
    assert!(
        physics
            .overlap_box([10.999_999, 0.0, 0.0], [1.0; 3], 16)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_box([21.0, 0.0, 0.0], [1.0; 3], 16).unwrap(),
        vec![static_hit(edge)]
    );
    assert!(
        physics
            .overlap_box([20.999_999, 0.0, 0.0], [1.0; 3], 16)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_box([30.0, 0.2, 0.0], [0.2; 3], 16).unwrap(),
        vec![static_hit(crossing)]
    );
    assert!(
        physics
            .overlap_box([30.0, 0.200_001, 0.0], [0.2; 3], 16)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_box([40.0, 0.0, 0.0], [0.5; 3], 16).unwrap(),
        vec![static_hit(inside)]
    );
    assert!(
        physics
            .overlap_box([35.0, 0.0, 0.0], [0.5; 3], 16)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn overlap_box_handles_degenerate_triangles() {
    let mut scene = SceneGraph::new(8);
    let point = add_triangle_mesh(
        &mut scene,
        [0.0, 0.0, 0.0],
        vec![[[0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]]],
    );
    let segment = add_triangle_mesh(
        &mut scene,
        [10.0, 0.0, 0.0],
        vec![[[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 0.0]]],
    );
    let physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert_eq!(
        physics.overlap_box([0.5, 0.0, 0.0], [0.5; 3], 8).unwrap(),
        vec![static_hit(point)]
    );
    assert!(
        physics
            .overlap_box([0.500_001, 0.0, 0.0], [0.5; 3], 8)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_box([10.0, 0.5, 0.0], [0.5; 3], 8).unwrap(),
        vec![static_hit(segment)]
    );
    assert!(
        physics
            .overlap_box([10.0, 0.500_001, 0.0], [0.5; 3], 8)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_box([11.5, 0.0, 0.0], [0.5; 3], 8).unwrap(),
        vec![static_hit(segment)]
    );
    assert!(
        physics
            .overlap_box([11.500_001, 0.0, 0.0], [0.5; 3], 8)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn overlap_capsule_handles_boxes_with_contact_containment_and_separation() {
    let mut scene = SceneGraph::new(8);
    let static_box = add_static_box(&mut scene, [0.0; 3], [2.0; 3]);
    let dynamic_box = add_rigid_box(&mut scene, [10.0, 0.0, 0.0], [2.0; 3]);
    let physics = Scene3dPhysics::build(&scene, 8).unwrap();
    let expected_static = vec![static_hit(static_box)];
    assert_eq!(
        physics
            .overlap_capsule([2.0, 0.0, 0.0], 2.0, 1.0, 8)
            .unwrap(),
        expected_static
    );
    assert_eq!(
        physics
            .overlap_capsule([0.0, 2.0, 0.0], 0.5, 0.5, 8)
            .unwrap(),
        expected_static
    );
    assert!(
        physics
            .overlap_capsule([2.000_001, 0.0, 0.0], 2.0, 1.0, 8)
            .unwrap()
            .is_empty()
    );
    assert!(
        physics
            .overlap_capsule([0.0, 2.000_001, 0.0], 0.5, 0.5, 8)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_capsule([0.0; 3], 3.0, 3.0, 8).unwrap(),
        expected_static
    );
    assert_eq!(
        physics.overlap_capsule([0.0; 3], 5.0, 0.1, 8).unwrap(),
        expected_static
    );
    assert_eq!(
        physics.overlap_capsule([0.0; 3], 0.2, 0.2, 8).unwrap(),
        expected_static
    );
    let expected_dynamic = vec![body_hit(dynamic_box)];
    assert_eq!(
        physics
            .overlap_capsule([12.0, 0.0, 0.0], 0.5, 1.0, 8)
            .unwrap(),
        expected_dynamic
    );
    assert!(
        physics
            .overlap_capsule([12.000_001, 0.0, 0.0], 0.5, 1.0, 8)
            .unwrap()
            .is_empty()
    );
    assert!(
        physics
            .overlap_capsule([100.0, 0.0, 0.0], 0.5, 0.5, 8)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn overlap_capsule_handles_spheres_with_contact_containment_and_caps() {
    let mut scene = SceneGraph::new(8);
    let sphere = add_static_sphere(&mut scene, [0.0; 3], 0.5);
    let dynamic_sphere = add_rigid_sphere(&mut scene, [10.0, 0.0, 0.0], 0.5);
    let physics = Scene3dPhysics::build(&scene, 8).unwrap();
    let expected_static = vec![static_hit(sphere)];
    assert_eq!(
        physics
            .overlap_capsule([1.0, 0.0, 0.0], 2.0, 0.5, 8)
            .unwrap(),
        expected_static
    );
    assert!(
        physics
            .overlap_capsule([1.000_001, 0.0, 0.0], 2.0, 0.5, 8)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_capsule([0.0; 3], 2.0, 0.5, 8).unwrap(),
        expected_static
    );
    assert_eq!(
        physics.overlap_capsule([0.0; 3], 0.2, 0.2, 8).unwrap(),
        expected_static
    );
    let expected_dynamic = vec![sphere_hit(dynamic_sphere)];
    assert_eq!(
        physics
            .overlap_capsule([11.0, 0.0, 0.0], 2.0, 0.5, 8)
            .unwrap(),
        expected_dynamic
    );
    assert!(
        physics
            .overlap_capsule([11.000_001, 0.0, 0.0], 2.0, 0.5, 8)
            .unwrap()
            .is_empty()
    );
    assert!(
        physics
            .overlap_capsule([100.0, 0.0, 0.0], 1.0, 0.5, 8)
            .unwrap()
            .is_empty()
    );

    let mut cap_scene = SceneGraph::new(4);
    let cap_sphere = add_static_sphere(&mut cap_scene, [0.0, 3.0, 0.0], 0.5);
    let cap_physics = Scene3dPhysics::build(&cap_scene, 4).unwrap();
    assert_eq!(
        cap_physics.overlap_capsule([0.0; 3], 2.0, 0.5, 4).unwrap(),
        vec![static_hit(cap_sphere)]
    );
    assert!(
        cap_physics
            .overlap_capsule([0.0, -0.000_001, 0.0], 2.0, 0.5, 4)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn overlap_capsule_handles_capsules_with_contact_containment_and_separation() {
    let mut scene = SceneGraph::new(8);
    let static_capsule = add_static_capsule(&mut scene, [0.0; 3], 0.5, 1.0);
    let dynamic_capsule = add_rigid_capsule(&mut scene, [10.0, 0.0, 0.0], 0.5, 1.0);
    let physics = Scene3dPhysics::build(&scene, 8).unwrap();
    let expected_static = vec![static_hit(static_capsule)];
    assert_eq!(
        physics
            .overlap_capsule([1.0, 0.0, 0.0], 1.0, 0.5, 8)
            .unwrap(),
        expected_static
    );
    assert_eq!(
        physics
            .overlap_capsule([0.0, 3.0, 0.0], 1.0, 0.5, 8)
            .unwrap(),
        expected_static
    );
    assert!(
        physics
            .overlap_capsule([1.000_001, 0.0, 0.0], 1.0, 0.5, 8)
            .unwrap()
            .is_empty()
    );
    assert!(
        physics
            .overlap_capsule([0.0, 3.000_001, 0.0], 1.0, 0.5, 8)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_capsule([0.0; 3], 2.0, 2.0, 8).unwrap(),
        expected_static
    );
    assert_eq!(
        physics.overlap_capsule([0.0; 3], 0.2, 0.2, 8).unwrap(),
        expected_static
    );
    let expected_dynamic = vec![capsule_hit(dynamic_capsule)];
    assert_eq!(
        physics
            .overlap_capsule([11.0, 0.0, 0.0], 1.0, 0.5, 8)
            .unwrap(),
        expected_dynamic
    );
    assert!(
        physics
            .overlap_capsule([11.000_001, 0.0, 0.0], 1.0, 0.5, 8)
            .unwrap()
            .is_empty()
    );
    assert!(
        physics
            .overlap_capsule([100.0, 0.0, 0.0], 1.0, 0.5, 8)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn overlap_capsule_handles_triangles_with_contact_crossing_and_vertex_contact() {
    let mut scene = SceneGraph::new(8);
    let floor = add_triangle_mesh(
        &mut scene,
        [0.0, 0.0, 0.0],
        vec![[[-2.0, 0.0, -2.0], [2.0, 0.0, -2.0], [2.0, 0.0, 2.0]]],
    );
    let wall = add_triangle_mesh(
        &mut scene,
        [10.0, 0.0, 0.0],
        vec![[[0.0, -3.0, -2.0], [0.0, 3.0, -2.0], [0.0, 0.0, 2.0]]],
    );
    let vertex = add_triangle_mesh(
        &mut scene,
        [20.0, 0.0, 0.0],
        vec![[[0.5, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, -1.0]]],
    );
    let physics = Scene3dPhysics::build(&scene, 8).unwrap();

    assert_eq!(
        physics
            .overlap_capsule([0.0, 1.5, 0.0], 1.0, 0.5, 8)
            .unwrap(),
        vec![static_hit(floor)]
    );
    assert!(
        physics
            .overlap_capsule([0.0, 1.500_001, 0.0], 1.0, 0.5, 8)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_capsule([0.0; 3], 2.0, 0.2, 8).unwrap(),
        vec![static_hit(floor)]
    );
    assert_eq!(
        physics
            .overlap_capsule([10.2, 0.0, 0.0], 1.0, 0.2, 8)
            .unwrap(),
        vec![static_hit(wall)]
    );
    assert_eq!(
        physics
            .overlap_capsule([10.0, 0.0, 0.0], 1.0, 0.2, 8)
            .unwrap(),
        vec![static_hit(wall)]
    );
    assert!(
        physics
            .overlap_capsule([10.200_001, 0.0, 0.0], 1.0, 0.2, 8)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics
            .overlap_capsule([21.0, 0.0, 0.0], 1.0, 0.5, 8)
            .unwrap(),
        vec![static_hit(vertex)]
    );
    assert!(
        physics
            .overlap_capsule([21.000_001, 0.0, 0.0], 1.0, 0.5, 8)
            .unwrap()
            .is_empty()
    );
    assert!(
        physics
            .overlap_capsule([100.0, 0.0, 0.0], 1.0, 0.5, 8)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn overlap_queries_use_world_space_rotated_triangles() {
    let mut scene = SceneGraph::new(4);
    let mesh = add_rotated_triangle_mesh(
        &mut scene,
        [2.0, 0.0, 0.0],
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        vec![[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]],
    );
    let physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert_eq!(
        physics.overlap_box([2.0, 0.5, -0.5], [0.1; 3], 4).unwrap(),
        vec![static_hit(mesh)]
    );
    assert!(
        physics
            .overlap_box([2.5, 0.5, 0.0], [0.1; 3], 4)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics
            .overlap_capsule([2.0, 0.5, -0.5], 0.2, 0.2, 4)
            .unwrap(),
        vec![static_hit(mesh)]
    );
    assert!(
        physics
            .overlap_capsule([2.5, 0.5, 0.0], 0.2, 0.2, 4)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_sphere([2.0, 0.5, -0.5], 0.2, 4).unwrap(),
        vec![static_hit(mesh)]
    );
}

#[test]
fn overlap_queries_bound_results_and_deduplicate_owners() {
    let mut scene = SceneGraph::new(16);
    let first = add_static_box(&mut scene, [-10.0, 0.0, 0.0], [2.0; 3]);
    let second = add_static_box(&mut scene, [-8.0, 0.0, 0.0], [2.0; 3]);
    let composite = scene
        .spawn(None, body_transform_3d([0.0, 0.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            composite,
            CompositeCollider3D {
                parts: vec![
                    CompositePart3D {
                        center: [0.0; 3],
                        size: [2.0; 3],
                        ..Default::default()
                    },
                    CompositePart3D {
                        center: [0.5, 0.0, 0.0],
                        size: [2.0; 3],
                        ..Default::default()
                    },
                ],
            },
        )
        .unwrap();
    let rigid = scene
        .spawn(None, body_transform_3d([10.0, 0.0, 0.0]))
        .unwrap();
    scene
        .insert_component(
            rigid,
            RigidComposite3D {
                parts: vec![
                    CompositePart3D {
                        center: [0.0; 3],
                        size: [2.0; 3],
                        ..Default::default()
                    },
                    CompositePart3D {
                        center: [0.5, 0.0, 0.0],
                        size: [2.0; 3],
                        ..Default::default()
                    },
                ],
                mass: 2.0,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    let mesh = add_triangle_mesh(
        &mut scene,
        [20.0, 0.0, 0.0],
        vec![
            [[-0.5, 0.0, -0.5], [0.5, 0.0, -0.5], [0.0, 0.0, 0.5]],
            [[-0.5, 0.0, 0.5], [0.5, 0.0, 0.5], [0.0, 0.0, -0.5]],
            [[-0.5, 0.0, 0.0], [0.5, 0.0, 0.0], [0.0, 0.0, 0.5]],
        ],
    );
    let dynamic_sphere = add_rigid_sphere(&mut scene, [30.0, 0.0, 0.0], 1.0);
    let physics = Scene3dPhysics::build(&scene, 16).unwrap();
    let expected = vec![
        static_hit(first),
        static_hit(second),
        static_hit(composite),
        static_hit(mesh),
        body_hit(rigid),
        sphere_hit(dynamic_sphere),
    ];
    let all = physics.overlap_box([0.0; 3], [35.0, 2.0, 2.0], 16).unwrap();
    assert_eq!(all, expected);
    for cap in 1..=expected.len() {
        assert_eq!(
            physics
                .overlap_box([0.0; 3], [35.0, 2.0, 2.0], cap)
                .unwrap(),
            expected[..cap]
        );
    }
    assert_eq!(
        physics
            .overlap_box([0.0; 3], [35.0, 2.0, 2.0], 4096)
            .unwrap(),
        expected
    );
    assert!(
        physics
            .overlap_box([0.0; 3], [35.0, 2.0, 2.0], 4097)
            .is_err()
    );
    assert_eq!(
        physics.overlap_capsule([0.0; 3], 2.0, 36.0, 16).unwrap(),
        expected
    );
    assert_eq!(
        physics.overlap_capsule([0.0; 3], 2.0, 36.0, 3).unwrap(),
        expected[..3]
    );
}

#[test]
fn overlap_queries_reject_invalid_input_and_leave_state_unchanged() {
    let empty = SceneGraph::new(1);
    let empty_physics = Scene3dPhysics::build(&empty, 8).unwrap();
    assert!(
        empty_physics
            .overlap_box([0.0; 3], [1.0; 3], 1)
            .unwrap()
            .is_empty()
    );
    assert!(
        empty_physics
            .overlap_capsule([0.0; 3], 1.0, 1.0, 1)
            .unwrap()
            .is_empty()
    );
    assert!(
        empty_physics
            .overlap_box([0.0; 3], [1.0; 3], 4096)
            .unwrap()
            .is_empty()
    );
    assert!(
        empty_physics
            .overlap_capsule([0.0; 3], 0.0, 1.0, 4096)
            .unwrap()
            .is_empty()
    );

    let mut scene = SceneGraph::new(8);
    let box_node = add_rigid_box(&mut scene, [0.0; 3], [2.0; 3]);
    let sphere_node = add_rigid_sphere(&mut scene, [4.0, 0.0, 0.0], 0.5);
    let capsule_node = add_rigid_capsule(&mut scene, [8.0, 0.0, 0.0], 0.5, 1.0);
    let physics = Scene3dPhysics::build(&scene, 8).unwrap();
    let before = (
        physics.body_state(box_node),
        physics.sphere_state(sphere_node),
        physics.capsule_state(capsule_node),
    );
    for center in [
        [f64::NAN, 0.0, 0.0],
        [0.0, f64::INFINITY, 0.0],
        [0.0, 0.0, f64::NEG_INFINITY],
    ] {
        assert!(physics.overlap_box(center, [1.0; 3], 8).is_err());
        assert!(physics.overlap_capsule(center, 1.0, 1.0, 8).is_err());
    }
    for half_extents in [
        [0.0, 1.0, 1.0],
        [-1.0, 1.0, 1.0],
        [1.0, f64::NAN, 1.0],
        [1.0, f64::INFINITY, 1.0],
        [f64::NEG_INFINITY, 1.0, 1.0],
    ] {
        assert!(physics.overlap_box([0.0; 3], half_extents, 8).is_err());
    }
    for half_height in [-1.0, -0.000_001, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(
            physics
                .overlap_capsule([0.0; 3], half_height, 1.0, 8)
                .is_err()
        );
    }
    for radius in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(physics.overlap_capsule([0.0; 3], 1.0, radius, 8).is_err());
    }
    for max_results in [0, 4097, usize::MAX] {
        assert!(
            physics
                .overlap_box([0.0; 3], [1.0; 3], max_results)
                .is_err()
        );
        assert!(
            physics
                .overlap_capsule([0.0; 3], 1.0, 1.0, max_results)
                .is_err()
        );
    }
    assert_eq!(
        (
            physics.body_state(box_node),
            physics.sphere_state(sphere_node),
            physics.capsule_state(capsule_node),
        ),
        before
    );
    assert_eq!(
        physics.overlap_box([0.0; 3], [0.5; 3], 8).unwrap(),
        vec![body_hit(box_node)]
    );
}

#[test]
fn overlap_queries_reject_out_of_range_input_without_state_change() {
    let mut scene = SceneGraph::new(8);
    let box_node = add_rigid_box(&mut scene, [0.0; 3], [2.0; 3]);
    let sphere_node = add_rigid_sphere(&mut scene, [4.0, 0.0, 0.0], 0.5);
    let capsule_node = add_rigid_capsule(&mut scene, [8.0, 0.0, 0.0], 0.5, 1.0);
    let physics = Scene3dPhysics::build(&scene, 8).unwrap();
    let before = (
        physics.body_state(box_node),
        physics.sphere_state(sphere_node),
        physics.capsule_state(capsule_node),
    );
    for center in [
        [1e6 + 0.001, 0.0, 0.0],
        [-1e7, 0.0, 0.0],
        [1e308, 0.0, 0.0],
        [f64::MAX, 0.0, 0.0],
    ] {
        assert!(physics.overlap_box(center, [1.0; 3], 8).is_err());
        assert!(physics.overlap_capsule(center, 1.0, 1.0, 8).is_err());
        assert!(physics.overlap_sphere(center, 1.0, 8).is_err());
    }
    assert!(
        physics
            .overlap_box([0.0; 3], [1e6 + 0.001, 1.0, 1.0], 8)
            .is_err()
    );
    assert!(
        physics
            .overlap_capsule([0.0; 3], 1e6 + 0.001, 1.0, 8)
            .is_err()
    );
    assert!(
        physics
            .overlap_capsule([0.0; 3], 1.0, 1e6 + 0.001, 8)
            .is_err()
    );
    assert!(physics.overlap_sphere([0.0; 3], 1e6 + 0.001, 8).is_err());
    assert_eq!(
        (
            physics.body_state(box_node),
            physics.sphere_state(sphere_node),
            physics.capsule_state(capsule_node),
        ),
        before
    );
    assert_eq!(
        physics.overlap_box([0.0; 3], [0.5; 3], 8).unwrap(),
        vec![body_hit(box_node)]
    );
}

#[test]
fn overlap_capsule_with_zero_half_height_matches_sphere_query() {
    let mut scene = SceneGraph::new(8);
    add_static_box(&mut scene, [0.0; 3], [2.0; 3]);
    add_static_sphere(&mut scene, [1.5, 0.0, 0.0], 0.5);
    add_rigid_capsule(&mut scene, [3.0, 0.0, 0.0], 0.5, 1.0);
    add_triangle_mesh(
        &mut scene,
        [5.0, 0.0, 0.0],
        vec![[[-0.5, 0.0, -0.5], [0.5, 0.0, -0.5], [0.0, 0.0, 0.5]]],
    );
    let physics = Scene3dPhysics::build(&scene, 8).unwrap();
    for center in [
        [0.0; 3],
        [1.0, 0.0, 0.0],
        [1.5, 0.0, 0.0],
        [3.0, 0.0, 0.0],
        [5.0, 0.5, 0.0],
        [20.0, 0.0, 0.0],
    ] {
        assert_eq!(
            physics.overlap_capsule(center, 0.0, 0.5, 16).unwrap(),
            physics.overlap_sphere(center, 0.5, 16).unwrap(),
            "center={center:?}"
        );
    }
}

#[test]
fn overlap_queries_follow_accepted_solver_state() {
    let mut scene = SceneGraph::new(8);
    let box_node = add_rigid_box(&mut scene, [0.0; 3], [2.0; 3]);
    let sphere_node = add_rigid_sphere(&mut scene, [6.0, 0.0, 0.0], 0.5);
    let capsule_node = add_rigid_capsule(&mut scene, [12.0, 0.0, 0.0], 0.5, 1.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    assert_eq!(
        physics.overlap_box([0.0; 3], [0.5; 3], 8).unwrap(),
        vec![body_hit(box_node)]
    );
    assert_eq!(
        physics.overlap_capsule([0.0; 3], 0.5, 0.5, 8).unwrap(),
        vec![body_hit(box_node)]
    );

    assert!(physics.set_translation(box_node, [20.0, 0.0, 0.0]).unwrap());
    assert!(
        physics
            .overlap_box([0.0; 3], [0.5; 3], 8)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_box([20.0, 0.0, 0.0], [0.5; 3], 8).unwrap(),
        vec![body_hit(box_node)]
    );
    assert_eq!(
        physics
            .overlap_capsule([20.0, 0.0, 0.0], 0.5, 0.5, 8)
            .unwrap(),
        vec![body_hit(box_node)]
    );

    assert!(
        physics
            .set_translation(sphere_node, [30.0, 0.0, 0.0])
            .unwrap()
    );
    assert!(
        physics
            .set_translation(capsule_node, [40.0, 0.0, 0.0])
            .unwrap()
    );
    assert_eq!(
        physics
            .overlap_capsule([30.0, 0.0, 0.0], 0.5, 0.2, 8)
            .unwrap(),
        vec![sphere_hit(sphere_node)]
    );
    assert_eq!(
        physics
            .overlap_capsule([40.0, 0.0, 0.0], 0.5, 0.2, 8)
            .unwrap(),
        vec![capsule_hit(capsule_node)]
    );
    assert_eq!(
        physics.overlap_box([30.0, 0.0, 0.0], [0.5; 3], 8).unwrap(),
        vec![sphere_hit(sphere_node)]
    );
    assert_eq!(
        physics.overlap_box([40.0, 0.0, 0.0], [0.5; 3], 8).unwrap(),
        vec![capsule_hit(capsule_node)]
    );

    assert!(
        physics
            .set_linear_velocity(sphere_node, [1.0, 0.0, 0.0])
            .unwrap()
    );
    physics.step(&mut scene, [0.0; 3], 1.0, 4).unwrap();
    let (moved, _, _) = physics.sphere_state(sphere_node).unwrap();
    assert!((moved[0] - 31.0).abs() < 1e-6, "moved={moved:?}");
    assert_eq!(
        physics
            .overlap_capsule([moved[0], 0.0, 0.0], 0.5, 0.2, 8)
            .unwrap(),
        vec![sphere_hit(sphere_node)]
    );
    assert!(
        physics
            .overlap_capsule([30.0, 0.0, 0.0], 0.5, 0.2, 8)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn overlap_queries_accept_exact_bound_with_finite_tolerance() {
    let empty = SceneGraph::new(1);
    let empty_physics = Scene3dPhysics::build(&empty, 8).unwrap();
    let bound = 1e6_f64;
    // The exact bound is accepted in every input field.
    assert!(
        empty_physics
            .overlap_box([bound, -bound, bound], [bound; 3], 4096)
            .unwrap()
            .is_empty()
    );
    assert!(
        empty_physics
            .overlap_capsule([bound, -bound, bound], bound, bound, 4096)
            .unwrap()
            .is_empty()
    );
    assert!(
        empty_physics
            .overlap_sphere([bound, -bound, bound], bound, 4096)
            .unwrap()
            .is_empty()
    );

    let mut scene = SceneGraph::new(4);
    let target = add_static_box(&mut scene, [0.0; 3], [2.0; 3]);
    let physics = Scene3dPhysics::build(&scene, 4).unwrap();
    // At the bound a small query still misses the far origin target: the
    // relative tolerance is finite (~1.4e-8), not infinite.
    assert!(
        physics
            .overlap_box([bound, 0.0, 0.0], [1.0; 3], 8)
            .unwrap()
            .is_empty()
    );
    assert!(
        physics
            .overlap_capsule([bound, 0.0, 0.0], 0.0, 1.0, 8)
            .unwrap()
            .is_empty()
    );
    assert!(
        physics
            .overlap_sphere([bound, 0.0, 0.0], 1.0, 8)
            .unwrap()
            .is_empty()
    );
    // A boundary query whose shape actually reaches the target still hits.
    assert_eq!(
        physics
            .overlap_box([bound, 0.0, 0.0], [bound, 1.0, 1.0], 8)
            .unwrap(),
        vec![static_hit(target)]
    );
    assert_eq!(
        physics
            .overlap_capsule([bound, 0.0, 0.0], 0.0, bound, 8)
            .unwrap(),
        vec![static_hit(target)]
    );
    assert_eq!(
        physics.overlap_sphere([bound, 0.0, 0.0], bound, 8).unwrap(),
        vec![static_hit(target)]
    );
}

#[test]
fn overlap_queries_reject_values_above_bound() {
    let empty = SceneGraph::new(1);
    let physics = Scene3dPhysics::build(&empty, 8).unwrap();
    let above = 1_000_000.000_001_f64;
    for axis in 0..3 {
        let mut center = [0.0; 3];
        for value in [above, -above, 1e7, 1e300, 1e308, f64::MAX, f64::MIN] {
            center[axis] = value;
            assert!(physics.overlap_box(center, [1.0; 3], 8).is_err());
            assert!(physics.overlap_capsule(center, 1.0, 1.0, 8).is_err());
            assert!(physics.overlap_sphere(center, 1.0, 8).is_err());
        }
        let mut half_extents = [1.0; 3];
        for value in [above, 1e308, f64::MAX] {
            half_extents[axis] = value;
            assert!(physics.overlap_box([0.0; 3], half_extents, 8).is_err());
        }
    }
    for value in [above, 1e308, f64::MAX] {
        assert!(physics.overlap_capsule([0.0; 3], value, 1.0, 8).is_err());
        assert!(physics.overlap_capsule([0.0; 3], 1.0, value, 8).is_err());
        assert!(physics.overlap_sphere([0.0; 3], value, 8).is_err());
    }

    // With an origin target, the former overflow reproducer is rejected
    // instead of producing a false positive through an infinite tolerance.
    let mut scene = SceneGraph::new(4);
    let _target = add_static_box(&mut scene, [0.0; 3], [2.0; 3]);
    let physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(
        physics
            .overlap_box([1e308, 0.0, 0.0], [1e308, 0.0, 0.0], 8)
            .is_err()
    );
    assert!(
        physics
            .overlap_capsule([1e308, 0.0, 0.0], 1e308, 1e308, 8)
            .is_err()
    );
    assert!(physics.overlap_sphere([1e308, 0.0, 0.0], 1e308, 8).is_err());
}

#[test]
fn overlap_queries_do_not_false_positive_for_extreme_target_coordinates() {
    let mut scene = SceneGraph::new(8);
    let box_node = add_rigid_box(&mut scene, [0.0; 3], [2.0; 3]);
    let sphere_node = add_rigid_sphere(&mut scene, [0.0; 3], 0.5);
    let capsule_node = add_rigid_capsule(&mut scene, [0.0; 3], 0.5, 1.0);
    let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
    for coordinate in [1e300_f64, f64::MAX, f64::MIN] {
        for node in [box_node, sphere_node, capsule_node] {
            assert!(
                physics
                    .set_translation(node, [coordinate, 0.0, 0.0])
                    .unwrap()
            );
        }
        assert!(
            physics
                .overlap_box([0.0; 3], [1.0; 3], 8)
                .unwrap()
                .is_empty()
        );
        assert!(
            physics
                .overlap_capsule([0.0; 3], 1.0, 1.0, 8)
                .unwrap()
                .is_empty()
        );
        assert!(physics.overlap_sphere([0.0; 3], 1.0, 8).unwrap().is_empty());
        assert!(
            physics
                .overlap_box([-1e6, 0.0, 0.0], [1.0; 3], 8)
                .unwrap()
                .is_empty()
        );
    }
}

#[test]
fn overlap_tolerance_band_is_pinned_for_all_query_shapes() {
    let mut scene = SceneGraph::new(8);
    let box_target = add_static_box(&mut scene, [0.0; 3], [2.0; 3]);
    let _sphere_target = add_static_sphere(&mut scene, [0.0; 3], 0.5);
    let _capsule_target = add_static_capsule(&mut scene, [0.0; 3], 0.5, 1.0);
    let physics = Scene3dPhysics::build(&scene, 8).unwrap();
    let expected = vec![static_hit(box_target)];
    let sub_gap = 5.0e-15_f64;
    let above_gap = 1.0e-12_f64;
    // Box query against the box target: exact touch and sub-tolerance gap hit.
    for center in [2.0, 2.0 + sub_gap] {
        assert_eq!(
            physics
                .overlap_box([center, 0.0, 0.0], [1.0; 3], 8)
                .unwrap(),
            expected,
            "center={center:?}"
        );
    }
    assert!(
        physics
            .overlap_box([2.0 + above_gap, 0.0, 0.0], [1.0; 3], 8)
            .unwrap()
            .is_empty()
    );
    // Capsule query touches the box at x = 1 with half_height 0.5, radius 1.
    for center in [2.0, 2.0 + sub_gap] {
        assert_eq!(
            physics
                .overlap_capsule([center, 0.0, 0.0], 0.5, 1.0, 8)
                .unwrap(),
            expected,
            "center={center:?}"
        );
    }
    assert!(
        physics
            .overlap_capsule([2.0 + above_gap, 0.0, 0.0], 0.5, 1.0, 8)
            .unwrap()
            .is_empty()
    );
    // Sphere query pins the shared behaviour on the changed overlap_sphere.
    for center in [2.0, 2.0 + sub_gap] {
        assert_eq!(
            physics.overlap_sphere([center, 0.0, 0.0], 1.0, 8).unwrap(),
            expected,
            "center={center:?}"
        );
    }
    assert!(
        physics
            .overlap_sphere([2.0 + above_gap, 0.0, 0.0], 1.0, 8)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn overlap_tolerance_band_is_pinned_for_sphere_targets() {
    let sub_gap = 5.0e-15_f64;
    let above_gap = 1.0e-12_f64;
    let mut scene = SceneGraph::new(4);
    let target = add_static_sphere(&mut scene, [0.0; 3], 0.5);
    let physics = Scene3dPhysics::build(&scene, 4).unwrap();
    let expected = vec![static_hit(target)];
    // Box query touches when its nearest face is at x = 0.5.
    for center in [1.5, 1.5 + sub_gap] {
        assert_eq!(
            physics
                .overlap_box([center, 0.0, 0.0], [1.0; 3], 4)
                .unwrap(),
            expected,
            "box center={center:?}"
        );
    }
    assert!(
        physics
            .overlap_box([1.5 + above_gap, 0.0, 0.0], [1.0; 3], 4)
            .unwrap()
            .is_empty()
    );
    // Capsule query touches when its segment is 1.0 from the sphere centre.
    for center in [1.0, 1.0 + sub_gap] {
        assert_eq!(
            physics
                .overlap_capsule([center, 0.0, 0.0], 2.0, 0.5, 4)
                .unwrap(),
            expected,
            "capsule center={center:?}"
        );
    }
    assert!(
        physics
            .overlap_capsule([1.0 + above_gap, 0.0, 0.0], 2.0, 0.5, 4)
            .unwrap()
            .is_empty()
    );
    // Sphere query touches at centre distance 1.0.
    for center in [1.0, 1.0 + sub_gap] {
        assert_eq!(
            physics.overlap_sphere([center, 0.0, 0.0], 0.5, 4).unwrap(),
            expected,
            "sphere center={center:?}"
        );
    }
    assert!(
        physics
            .overlap_sphere([1.0 + above_gap, 0.0, 0.0], 0.5, 4)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn overlap_tolerance_band_is_pinned_for_capsule_targets() {
    let sub_gap = 5.0e-15_f64;
    let above_gap = 1.0e-12_f64;
    let mut scene = SceneGraph::new(4);
    let target = add_static_capsule(&mut scene, [0.0; 3], 0.5, 1.0);
    let physics = Scene3dPhysics::build(&scene, 4).unwrap();
    let expected = vec![static_hit(target)];
    // Box query touches the capsule side at x = 0.5.
    for center in [1.5, 1.5 + sub_gap] {
        assert_eq!(
            physics
                .overlap_box([center, 0.0, 0.0], [1.0; 3], 4)
                .unwrap(),
            expected,
            "box center={center:?}"
        );
    }
    assert!(
        physics
            .overlap_box([1.5 + above_gap, 0.0, 0.0], [1.0; 3], 4)
            .unwrap()
            .is_empty()
    );
    // Capsule query touches the capsule side at centre distance 1.0.
    for center in [1.0, 1.0 + sub_gap] {
        assert_eq!(
            physics
                .overlap_capsule([center, 0.0, 0.0], 1.0, 0.5, 4)
                .unwrap(),
            expected,
            "capsule center={center:?}"
        );
    }
    assert!(
        physics
            .overlap_capsule([1.0 + above_gap, 0.0, 0.0], 1.0, 0.5, 4)
            .unwrap()
            .is_empty()
    );
    // Sphere query touches the capsule side at centre distance 1.5.
    for center in [1.5, 1.5 + sub_gap] {
        assert_eq!(
            physics.overlap_sphere([center, 0.0, 0.0], 1.0, 4).unwrap(),
            expected,
            "sphere center={center:?}"
        );
    }
    assert!(
        physics
            .overlap_sphere([1.5 + above_gap, 0.0, 0.0], 1.0, 4)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn overlap_tolerance_band_is_pinned_for_triangle_targets() {
    let sub_gap = 5.0e-15_f64;
    let above_gap = 1.0e-12_f64;
    let mut scene = SceneGraph::new(4);
    let target = add_triangle_mesh(
        &mut scene,
        [0.0; 3],
        vec![[[-2.0, 0.0, -2.0], [2.0, 0.0, -2.0], [2.0, 0.0, 2.0]]],
    );
    let physics = Scene3dPhysics::build(&scene, 4).unwrap();
    let expected = vec![static_hit(target)];
    // Box face touches the triangle plane at y = 0.
    for center in [1.0, 1.0 + sub_gap] {
        assert_eq!(
            physics
                .overlap_box([0.0, center, 0.0], [1.0; 3], 4)
                .unwrap(),
            expected,
            "box center={center:?}"
        );
    }
    assert!(
        physics
            .overlap_box([0.0, 1.0 + above_gap, 0.0], [1.0; 3], 4)
            .unwrap()
            .is_empty()
    );
    // Capsule cap touches the triangle plane at y = 0.
    for center in [1.5, 1.5 + sub_gap] {
        assert_eq!(
            physics
                .overlap_capsule([0.0, center, 0.0], 1.0, 0.5, 4)
                .unwrap(),
            expected,
            "capsule center={center:?}"
        );
    }
    assert!(
        physics
            .overlap_capsule([0.0, 1.5 + above_gap, 0.0], 1.0, 0.5, 4)
            .unwrap()
            .is_empty()
    );
    // Sphere touches the triangle plane at y = 0.
    for center in [1.0, 1.0 + sub_gap] {
        assert_eq!(
            physics.overlap_sphere([0.0, center, 0.0], 1.0, 4).unwrap(),
            expected,
            "sphere center={center:?}"
        );
    }
    assert!(
        physics
            .overlap_sphere([0.0, 1.0 + above_gap, 0.0], 1.0, 4)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn overlap_tolerance_does_not_absorb_f32_quantization_residual() {
    let mut scene = SceneGraph::new(4);
    // f32(-0.3) = -0.30000001192092896 in f64, so the stored box ends at
    // 0.699999988079071 instead of the decimal 0.7.
    let target = add_static_box(&mut scene, [-0.3, 0.0, 0.0], [2.0; 3]);
    let physics = Scene3dPhysics::build(&scene, 4).unwrap();
    let target_center = f64::from(-0.3_f32);
    assert!((target_center + 0.3).abs() > 1.0e-8);
    // A query at decimal 0.7 + 1.0 leaves an f32 quantization gap of about
    // 1.19e-8, far above the f64-relative band (~3.8e-14): a miss.
    assert!(
        physics
            .overlap_box([1.7, 0.0, 0.0], [1.0; 3], 4)
            .unwrap()
            .is_empty()
    );
    // Aligning the query with the stored f32 centre restores the touch.
    assert_eq!(
        physics
            .overlap_box([target_center + 2.0, 0.0, 0.0], [1.0; 3], 4)
            .unwrap(),
        vec![static_hit(target)]
    );
}
