use super::*;

#[derive(Clone, Copy, Debug)]
enum Shape {
    Box,
    Sphere,
    Capsule,
}
const SHAPES: [Shape; 3] = [Shape::Box, Shape::Sphere, Shape::Capsule];

fn add(scene: &mut SceneGraph, point: [f32; 3], shape: Shape, fixed: bool) -> NodeId {
    let owner = scene.spawn(None, body_transform_3d(point)).unwrap();
    match (shape, fixed) {
        (Shape::Box, false) => {
            scene
                .insert_component(
                    owner,
                    RigidBody3D {
                        size: [1.; 3],
                        mass: 1.,
                        restitution: 1.,
                        friction: 0.,
                    },
                )
                .unwrap();
        }
        (Shape::Sphere, false) => {
            scene
                .insert_component(
                    owner,
                    RigidSphere3D {
                        radius: 0.5,
                        mass: 1.,
                        restitution: 1.,
                        friction: 0.,
                    },
                )
                .unwrap();
        }
        (Shape::Capsule, false) => {
            scene
                .insert_component(
                    owner,
                    RigidCapsule3D {
                        radius: 0.5,
                        half_height: 4.,
                        mass: 1.,
                        restitution: 1.,
                        friction: 0.,
                    },
                )
                .unwrap();
        }
        (Shape::Box, true) => {
            scene
                .insert_component(
                    owner,
                    StaticBody3D {
                        size: [1.; 3],
                        restitution: 1.,
                        friction: 0.,
                    },
                )
                .unwrap();
        }
        (Shape::Sphere, true) => {
            scene
                .insert_component(
                    owner,
                    StaticSphere3D {
                        radius: 0.5,
                        restitution: 1.,
                        friction: 0.,
                    },
                )
                .unwrap();
        }
        (Shape::Capsule, true) => {
            scene
                .insert_component(
                    owner,
                    StaticCapsule3D {
                        radius: 0.5,
                        half_height: 4.,
                        restitution: 1.,
                        friction: 0.,
                    },
                )
                .unwrap();
        }
    }
    owner
}

fn state(physics: &Scene3dPhysics, owner: NodeId) -> ([f64; 3], [f64; 3], bool) {
    physics
        .body_state(owner)
        .or_else(|| physics.sphere_state(owner))
        .or_else(|| physics.capsule_state(owner))
        .unwrap()
}

fn elastic_pair(moving: Shape, other: Shape, fixed: bool, start: f32) {
    let mut scene = SceneGraph::new(2);
    let a = add(&mut scene, [-start, 0., 0.], moving, false);
    let b = add(&mut scene, [0., 0., 0.], other, fixed);
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    assert!(physics.set_linear_velocity(a, [400., 0., 0.]).unwrap());
    if !fixed {
        assert!(physics.set_linear_velocity(b, [-100., 0., 0.]).unwrap());
    }
    let dt = 1. / 60.;
    physics.step(&mut scene, [0.; 3], dt, 8).unwrap();
    let (x, v, _) = state(&physics, a);
    let va = if fixed { -400. } else { -100. };
    let hit = (f64::from(start) - 1.) / if fixed { 400. } else { 500. };
    let xa = -f64::from(start) + 400. * hit + va * (dt - hit);
    assert!(
        (x[0] - xa).abs() < 1e-8 && (v[0] - va).abs() < 1e-8,
        "{moving:?} against {other:?}, fixed={fixed}, start={start} got {x:?} {v:?}, expected {xa} {va}"
    );
    if !fixed {
        let (y, w, sleeping) = state(&physics, b);
        assert!(!sleeping);
        assert!((y[0] - (-100. * hit + 400. * (dt - hit))).abs() < 1e-8);
        assert!((w[0] - 400.).abs() < 1e-8);
    }
}

#[test]
fn mixed_fast_dynamic_shapes_exchange_momentum_and_finish_the_tick() {
    for a in SHAPES {
        for b in SHAPES {
            if std::mem::discriminant(&a) != std::mem::discriminant(&b) {
                elastic_pair(a, b, false, 3.);
            }
        }
    }
}

#[test]
fn fast_box_bounces_off_a_static_sphere() {
    elastic_pair(Shape::Box, Shape::Sphere, true, 3.);
}

#[test]
fn a_touching_box_cannot_tunnel_through_a_static_capsule() {
    elastic_pair(Shape::Box, Shape::Capsule, true, 1.);
}

#[test]
fn side_impact_between_the_capsule_tips() {
    let mut scene = SceneGraph::new(2);
    let a = add(&mut scene, [-3., 1.5, 0.], Shape::Sphere, false);
    add(&mut scene, [0.; 3], Shape::Capsule, true);
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    physics.set_linear_velocity(a, [400., 0., 0.]).unwrap();
    physics.step(&mut scene, [0.; 3], 1. / 60., 8).unwrap();
    let (x, v, _) = state(&physics, a);
    assert!(x[0] < -1. && v[0] == -400., "{x:?} {v:?}");
}

#[test]
fn sphere_misses_outside_the_rounded_corner() {
    let mut scene = SceneGraph::new(2);
    let a = add(&mut scene, [-3., 0.9, 0.9], Shape::Sphere, false);
    add(&mut scene, [0.; 3], Shape::Box, true);
    let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
    physics.set_linear_velocity(a, [360., 0., 0.]).unwrap();
    physics.step(&mut scene, [0.; 3], 1. / 60., 8).unwrap();
    let (x, v, _) = state(&physics, a);
    assert_eq!((x[0], v[0]), (3., 360.));
}

#[test]
fn picking_capsule_side_and_cap_uses_the_continuous_segment() {
    for fixed in [true, false] {
        let mut scene = SceneGraph::new(1);
        let owner = add(&mut scene, [0.; 3], Shape::Capsule, fixed);
        let physics = Scene3dPhysics::build(&scene, 4).unwrap();
        for y in [-3.5, 0.5, 3.25, 4.] {
            let hit = physics
                .raycast([-1., y, 0.], [1., 0., 0.], 1.)
                .unwrap()
                .unwrap();
            assert_eq!(hit.owner, Some(owner));
            assert_eq!(hit.distance, 0.5);
            assert_eq!(hit.normal, [-1., 0., 0.]);
        }
        let cap = physics
            .raycast([0., 6., 0.], [0., -1., 0.], 2.)
            .unwrap()
            .unwrap();
        assert_eq!(cap.distance, 1.5);
        assert_eq!(cap.normal, [0., 1., 0.]);
    }
}
