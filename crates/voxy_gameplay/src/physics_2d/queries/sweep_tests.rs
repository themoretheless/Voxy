use super::*;

const DIAGONAL: f64 = std::f64::consts::FRAC_1_SQRT_2;

fn add_static_box(scene: &mut SceneGraph, center: [f32; 2], size: [f32; 2]) -> NodeId {
    let owner = scene.spawn(None, body_transform_2d(center)).unwrap();
    scene
        .insert_component(
            owner,
            StaticBody2D {
                size,
                restitution: 0.0,
                friction: 0.6,
            },
        )
        .unwrap();
    owner
}

fn add_rigid_box(scene: &mut SceneGraph, center: [f32; 2], size: [f32; 2]) -> NodeId {
    let owner = scene.spawn(None, body_transform_2d(center)).unwrap();
    scene
        .insert_component(
            owner,
            RigidBody2D {
                size,
                mass: 1.0,
                restitution: 0.0,
                friction: 0.5,
            },
        )
        .unwrap();
    owner
}

fn assert_cast(
    hit: Option<Cast2dHit>,
    target: Ray2dTarget,
    owner: NodeId,
    fraction: f64,
    normal: [f64; 2],
    point: [f64; 2],
) -> Cast2dHit {
    let hit = hit.expect("expected a sweep hit");
    assert_eq!(hit.target, target);
    assert_eq!(hit.owner, Some(owner));
    assert!(
        (hit.fraction - fraction).abs() < 1e-9,
        "fraction={} expected={fraction}",
        hit.fraction
    );
    assert!(
        (hit.normal[0].hypot(hit.normal[1]) - 1.0).abs() < 1e-9,
        "normal={:?}",
        hit.normal
    );
    for axis in 0..2 {
        assert!(
            (hit.normal[axis] - normal[axis]).abs() < 1e-9,
            "normal={:?} expected={normal:?}",
            hit.normal
        );
        assert!(
            (hit.point[axis] - point[axis]).abs() < 1e-6,
            "point={:?} expected={point:?}",
            hit.point
        );
    }
    hit
}

#[test]
fn sweep_box_hits_static_and_dynamic_targets() {
    let mut scene = SceneGraph::new(4);
    let static_target = add_static_box(&mut scene, [5.0, 0.0], [2.0; 2]);
    let dynamic_target = add_rigid_box(&mut scene, [20.0, 0.0], [2.0; 2]);
    let physics = Scene2dPhysics::build(&scene, 4).unwrap();

    let hit = assert_cast(
        physics
            .sweep_box([-5.0, 0.0], [1.0; 2], [10.0, 0.0])
            .unwrap(),
        Ray2dTarget::Static,
        static_target,
        0.8,
        [-1.0, 0.0],
        [4.0, 0.0],
    );
    assert_eq!(hit.fraction, 0.8);
    // Approaching diagonally still hits the flat left face of the target.
    assert_cast(
        physics
            .sweep_box([-5.0, -0.5], [1.0; 2], [10.0, 1.0])
            .unwrap(),
        Ray2dTarget::Static,
        static_target,
        0.8,
        [-1.0, 0.0],
        [4.0, 0.3],
    );
    assert_cast(
        physics
            .sweep_box([10.0, 0.0], [1.0; 2], [10.0, 0.0])
            .unwrap(),
        Ray2dTarget::Body(dynamic_target),
        dynamic_target,
        0.8,
        [-1.0, 0.0],
        [19.0, 0.0],
    );
    assert!(
        physics
            .sweep_box([-5.0, 0.0], [1.0; 2], [1.0, 0.0])
            .unwrap()
            .is_none()
    );
    assert!(
        physics
            .sweep_box([100.0, 100.0], [1.0; 2], [1.0, 0.0])
            .unwrap()
            .is_none()
    );
}

#[test]
fn sweep_circle_hits_static_and_dynamic_targets() {
    let mut scene = SceneGraph::new(4);
    let static_target = add_static_box(&mut scene, [5.0, 0.0], [2.0; 2]);
    let dynamic_target = add_rigid_box(&mut scene, [20.0, 0.0], [2.0; 2]);
    let physics = Scene2dPhysics::build(&scene, 4).unwrap();

    assert_cast(
        physics.sweep_circle([-5.0, 0.0], 0.5, [10.0, 0.0]).unwrap(),
        Ray2dTarget::Static,
        static_target,
        0.85,
        [-1.0, 0.0],
        [4.0, 0.0],
    );
    assert_cast(
        physics.sweep_circle([10.0, 0.0], 0.5, [10.0, 0.0]).unwrap(),
        Ray2dTarget::Body(dynamic_target),
        dynamic_target,
        0.85,
        [-1.0, 0.0],
        [19.0, 0.0],
    );
    assert!(
        physics
            .sweep_circle([-5.0, 0.0], 0.5, [1.0, 0.0])
            .unwrap()
            .is_none()
    );
    assert!(
        physics
            .sweep_circle([100.0, 100.0], 1.0, [1.0, 0.0])
            .unwrap()
            .is_none()
    );
}

#[test]
fn sweep_initial_overlap_and_start_touching_hit_at_zero() {
    let mut scene = SceneGraph::new(4);
    let target = add_static_box(&mut scene, [0.0; 2], [2.0; 2]);
    let physics = Scene2dPhysics::build(&scene, 4).unwrap();

    // Face contact moving away still reports an immediate hit.
    let hit = assert_cast(
        physics.sweep_box([2.0, 0.0], [1.0; 2], [3.0, 0.0]).unwrap(),
        Ray2dTarget::Static,
        target,
        0.0,
        [1.0, 0.0],
        [1.0, 0.0],
    );
    assert_eq!(hit.fraction, 0.0);
    assert_cast(
        physics
            .sweep_box([2.0, 0.0], [1.0; 2], [-3.0, 0.0])
            .unwrap(),
        Ray2dTarget::Static,
        target,
        0.0,
        [1.0, 0.0],
        [1.0, 0.0],
    );
    // Corner contact uses the radial target-corner normal.
    assert_cast(
        physics.sweep_box([2.0, 2.0], [1.0; 2], [1.0, 1.0]).unwrap(),
        Ray2dTarget::Static,
        target,
        0.0,
        [DIAGONAL, DIAGONAL],
        [1.0, 1.0],
    );
    // Circle face and corner contacts.
    assert_cast(
        physics.sweep_circle([1.5, 0.0], 0.5, [3.0, 0.0]).unwrap(),
        Ray2dTarget::Static,
        target,
        0.0,
        [1.0, 0.0],
        [1.0, 0.0],
    );
    assert_cast(
        physics
            .sweep_circle(
                [1.0 + 0.5 * DIAGONAL, 1.0 + 0.5 * DIAGONAL],
                0.5,
                [1.0, 0.0],
            )
            .unwrap(),
        Ray2dTarget::Static,
        target,
        0.0,
        [DIAGONAL, DIAGONAL],
        [1.0, 1.0],
    );
    // Deep interior overlap picks the minimum-penetration axis (+x tie).
    assert_cast(
        physics.sweep_box([0.0; 2], [0.25; 2], [2.0, 0.0]).unwrap(),
        Ray2dTarget::Static,
        target,
        0.0,
        [1.0, 0.0],
        [0.0; 2],
    );
    assert_cast(
        physics.sweep_circle([0.0; 2], 0.25, [2.0, 0.0]).unwrap(),
        Ray2dTarget::Static,
        target,
        0.0,
        [1.0, 0.0],
        [0.0; 2],
    );
}

#[test]
fn sweep_zero_displacement_is_a_stationary_probe() {
    let mut scene = SceneGraph::new(4);
    let target = add_static_box(&mut scene, [0.0; 2], [2.0; 2]);
    let physics = Scene2dPhysics::build(&scene, 4).unwrap();
    assert_eq!(
        physics
            .overlap_box([0.0; 2], [0.25; 2], 8)
            .unwrap()
            .first()
            .copied(),
        Some(Overlap2dHit {
            target: Ray2dTarget::Static,
            owner: Some(target),
        })
    );
    assert_cast(
        physics.sweep_box([0.0; 2], [0.25; 2], [0.0; 2]).unwrap(),
        Ray2dTarget::Static,
        target,
        0.0,
        [1.0, 0.0],
        [0.0; 2],
    );
    assert_cast(
        physics.sweep_circle([0.0; 2], 0.25, [0.0; 2]).unwrap(),
        Ray2dTarget::Static,
        target,
        0.0,
        [1.0, 0.0],
        [0.0; 2],
    );
    assert!(
        physics
            .sweep_box([-10.0, 0.0], [1.0; 2], [0.0; 2])
            .unwrap()
            .is_none()
    );
    assert!(
        physics
            .sweep_circle([-10.0, 0.0], 0.5, [0.0; 2])
            .unwrap()
            .is_none()
    );
}

#[test]
fn sweep_box_tolerance_band_is_pinned() {
    let mut scene = SceneGraph::new(4);
    let target = add_static_box(&mut scene, [0.0; 2], [2.0; 2]);
    let physics = Scene2dPhysics::build(&scene, 4).unwrap();
    // Exact contact at the end and at the midpoint keeps exact fractions.
    let hit = assert_cast(
        physics
            .sweep_box([-5.0, 0.0], [1.0; 2], [3.0, 0.0])
            .unwrap(),
        Ray2dTarget::Static,
        target,
        1.0,
        [-1.0, 0.0],
        [-1.0, 0.0],
    );
    assert_eq!(hit.fraction, 1.0);
    let hit = assert_cast(
        physics
            .sweep_box([-5.0, 0.0], [1.0; 2], [6.0, 0.0])
            .unwrap(),
        Ray2dTarget::Static,
        target,
        0.5,
        [-1.0, 0.0],
        [-1.0, 0.0],
    );
    assert_eq!(hit.fraction, 0.5);
    // A sub-tolerance shortfall still counts; an above-band gap misses.
    assert_cast(
        physics
            .sweep_box([-5.0, 0.0], [1.0; 2], [3.0 - 5.0e-15, 0.0])
            .unwrap(),
        Ray2dTarget::Static,
        target,
        1.0,
        [-1.0, 0.0],
        [-1.0, 0.0],
    );
    assert!(
        physics
            .sweep_box([-5.0, 0.0], [1.0; 2], [3.0 - 1.0e-12, 0.0])
            .unwrap()
            .is_none()
    );
    // Initial contact within the band is immediate; above-band is clear.
    assert_cast(
        physics
            .sweep_box([-2.0 - 5.0e-15, 0.0], [1.0; 2], [0.0; 2])
            .unwrap(),
        Ray2dTarget::Static,
        target,
        0.0,
        [-1.0, 0.0],
        [-1.0, 0.0],
    );
    assert!(
        physics
            .sweep_box([-2.0 - 1.0e-12, 0.0], [1.0; 2], [0.0; 2])
            .unwrap()
            .is_none()
    );
}

#[test]
fn sweep_circle_tolerance_band_is_pinned() {
    let mut scene = SceneGraph::new(4);
    let target = add_static_box(&mut scene, [0.0; 2], [2.0; 2]);
    let physics = Scene2dPhysics::build(&scene, 4).unwrap();
    let hit = assert_cast(
        physics.sweep_circle([-5.0, 0.0], 0.5, [3.5, 0.0]).unwrap(),
        Ray2dTarget::Static,
        target,
        1.0,
        [-1.0, 0.0],
        [-1.0, 0.0],
    );
    assert_eq!(hit.fraction, 1.0);
    assert_cast(
        physics
            .sweep_circle([-5.0, 0.0], 0.5, [3.5 - 5.0e-15, 0.0])
            .unwrap(),
        Ray2dTarget::Static,
        target,
        1.0,
        [-1.0, 0.0],
        [-1.0, 0.0],
    );
    assert!(
        physics
            .sweep_circle([-5.0, 0.0], 0.5, [3.5 - 1.0e-12, 0.0])
            .unwrap()
            .is_none()
    );
    assert_cast(
        physics
            .sweep_circle([-1.5 - 5.0e-15, 0.0], 0.5, [0.0; 2])
            .unwrap(),
        Ray2dTarget::Static,
        target,
        0.0,
        [-1.0, 0.0],
        [-1.0, 0.0],
    );
    assert!(
        physics
            .sweep_circle([-1.5 - 1.0e-12, 0.0], 0.5, [0.0; 2])
            .unwrap()
            .is_none()
    );
}

#[test]
fn sweep_diagonal_and_graze_normals_are_pinned() {
    let mut scene = SceneGraph::new(8);
    let origin_target = add_static_box(&mut scene, [0.0; 2], [2.0; 2]);
    let physics = Scene2dPhysics::build(&scene, 8).unwrap();
    // Box diagonal corner contact: target corner (-1,-1) at t = 0.75.
    let hit = assert_cast(
        physics
            .sweep_box([-5.0, -5.0], [1.0; 2], [4.0, 4.0])
            .unwrap(),
        Ray2dTarget::Static,
        origin_target,
        0.75,
        [-DIAGONAL, -DIAGONAL],
        [-1.0, -1.0],
    );
    assert_eq!(hit.fraction, 0.75);
    // Circle diagonal corner contact: radius 1 touches (-1,-1).
    let fraction = (4.0 - DIAGONAL) / 5.0;
    assert_cast(
        physics.sweep_circle([-5.0, -5.0], 1.0, [5.0, 5.0]).unwrap(),
        Ray2dTarget::Static,
        origin_target,
        fraction,
        [-DIAGONAL, -DIAGONAL],
        [-1.0, -1.0],
    );
    // Above-band corner graze misses; sub-tolerance corner graze hits.
    assert!(
        physics
            .sweep_box([-5.0, 2.0 + 1.0e-12], [1.0; 2], [10.0, 0.0])
            .unwrap()
            .is_none()
    );
    assert_cast(
        physics
            .sweep_box([-5.0, 2.0 + 5.0e-15], [1.0; 2], [10.0, 0.0])
            .unwrap(),
        Ray2dTarget::Static,
        origin_target,
        0.3,
        [-DIAGONAL, DIAGONAL],
        [-1.0, 1.0],
    );

    let mut corner_scene = SceneGraph::new(4);
    let corner_target = add_static_box(&mut corner_scene, [1.0, 1.0], [2.0; 2]);
    let corner_physics = Scene2dPhysics::build(&corner_scene, 4).unwrap();
    // Box grazes the corner (2,2) of the second target at t = 0.5.
    let hit = assert_cast(
        corner_physics
            .sweep_box([4.0, 2.0], [1.0; 2], [-2.0, 2.0])
            .unwrap(),
        Ray2dTarget::Static,
        corner_target,
        0.5,
        [DIAGONAL, DIAGONAL],
        [2.0, 2.0],
    );
    assert_eq!(hit.fraction, 0.5);
    // Circle grazes the same corner (2,2) while approaching along -x.
    assert_cast(
        corner_physics
            .sweep_circle([3.5, 2.0], 1.0, [-2.0, 0.0])
            .unwrap(),
        Ray2dTarget::Static,
        corner_target,
        0.25,
        [1.0, 0.0],
        [2.0, 2.0],
    );
}

#[test]
fn sweep_ordering_and_tie_breaks_are_deterministic() {
    // Nearest target wins even though statics are visited first.
    let mut scene = SceneGraph::new(4);
    let _far_static = add_static_box(&mut scene, [10.0, 0.0], [2.0; 2]);
    let near_dynamic = add_rigid_box(&mut scene, [2.0, 0.0], [2.0; 2]);
    let physics = Scene2dPhysics::build(&scene, 4).unwrap();
    let horizon = physics
        .sweep_box([-5.0, 0.0], [1.0; 2], [20.0, 0.0])
        .unwrap();
    assert_cast(
        horizon,
        Ray2dTarget::Body(near_dynamic),
        near_dynamic,
        0.25,
        [-1.0, 0.0],
        [1.0, 0.0],
    );
    assert_cast(
        physics.sweep_circle([-5.0, 0.0], 0.5, [20.0, 0.0]).unwrap(),
        Ray2dTarget::Body(near_dynamic),
        near_dynamic,
        0.275,
        [-1.0, 0.0],
        [1.0, 0.0],
    );

    // Equal fractions tie-break statics first, then build/storage order.
    let mut tie_scene = SceneGraph::new(8);
    let _dynamic_first = add_rigid_box(&mut tie_scene, [5.0, 0.0], [2.0; 2]);
    let static_first = add_static_box(&mut tie_scene, [5.0, 0.0], [2.0; 2]);
    let _static_second = add_static_box(&mut tie_scene, [5.0, 0.0], [2.0; 2]);
    let _dynamic_second = add_rigid_box(&mut tie_scene, [5.0, 0.0], [2.0; 2]);
    let tie_physics = Scene2dPhysics::build(&tie_scene, 8).unwrap();
    assert_cast(
        tie_physics
            .sweep_box([-5.0, 0.0], [1.0; 2], [10.0, 0.0])
            .unwrap(),
        Ray2dTarget::Static,
        static_first,
        0.8,
        [-1.0, 0.0],
        [4.0, 0.0],
    );
    assert_cast(
        tie_physics
            .sweep_circle([-5.0, 0.0], 0.5, [10.0, 0.0])
            .unwrap(),
        Ray2dTarget::Static,
        static_first,
        0.85,
        [-1.0, 0.0],
        [4.0, 0.0],
    );
    assert_cast(
        tie_physics
            .sweep_box([5.0, 0.0], [1.0; 2], [0.0; 2])
            .unwrap(),
        Ray2dTarget::Static,
        static_first,
        0.0,
        [1.0, 0.0],
        [5.0, 0.0],
    );
}

#[test]
fn sweep_queries_follow_accepted_solver_state() {
    let mut scene = SceneGraph::new(4);
    let body = add_rigid_box(&mut scene, [0.0; 2], [2.0; 2]);
    let mut physics = Scene2dPhysics::build(&scene, 4).unwrap();
    assert_cast(
        physics
            .sweep_box([-5.0, 0.0], [1.0; 2], [10.0, 0.0])
            .unwrap(),
        Ray2dTarget::Body(body),
        body,
        0.3,
        [-1.0, 0.0],
        [-1.0, 0.0],
    );
    assert!(physics.set_translation(body, [20.0, 0.0]).unwrap());
    assert!(
        physics
            .sweep_box([-5.0, 0.0], [1.0; 2], [10.0, 0.0])
            .unwrap()
            .is_none()
    );
    assert_cast(
        physics
            .sweep_box([10.0, 0.0], [1.0; 2], [10.0, 0.0])
            .unwrap(),
        Ray2dTarget::Body(body),
        body,
        0.8,
        [-1.0, 0.0],
        [19.0, 0.0],
    );
    assert_cast(
        physics.sweep_circle([10.0, 0.0], 0.5, [10.0, 0.0]).unwrap(),
        Ray2dTarget::Body(body),
        body,
        0.85,
        [-1.0, 0.0],
        [19.0, 0.0],
    );
    assert!(physics.set_linear_velocity(body, [2.0, 0.0]).unwrap());
    physics.step(&mut scene, [0.0; 2], 1.0, 4).unwrap();
    let (moved, _) = physics.body_state(body).unwrap();
    assert!((moved[0] - 22.0).abs() < 1e-6, "moved={moved:?}");
    assert_cast(
        physics
            .sweep_box([10.0, 0.0], [1.0; 2], [12.0, 0.0])
            .unwrap(),
        Ray2dTarget::Body(body),
        body,
        10.0 / 12.0,
        [-1.0, 0.0],
        [21.0, 0.0],
    );
    assert_cast(
        physics.sweep_circle([10.0, 0.0], 0.5, [12.0, 0.0]).unwrap(),
        Ray2dTarget::Body(body),
        body,
        10.5 / 12.0,
        [-1.0, 0.0],
        [21.0, 0.0],
    );
    assert!(
        physics
            .sweep_box([10.0, 0.0], [1.0; 2], [9.0, 0.0])
            .unwrap()
            .is_none()
    );
}

fn assert_rejected_sweeps(physics: &Scene2dPhysics) {
    let above = 1_000_000.000_001_f64;
    for center in [
        [f64::NAN, 0.0],
        [0.0, f64::INFINITY],
        [0.0, f64::NEG_INFINITY],
    ] {
        assert!(physics.sweep_box(center, [1.0; 2], [1.0, 0.0]).is_err());
        assert!(physics.sweep_circle(center, 1.0, [1.0, 0.0]).is_err());
    }
    for half_extents in [
        [0.0, 1.0],
        [-1.0, 1.0],
        [1.0, f64::NAN],
        [1.0, f64::INFINITY],
        [f64::NEG_INFINITY, 1.0],
    ] {
        assert!(
            physics
                .sweep_box([0.0; 2], half_extents, [1.0, 0.0])
                .is_err()
        );
    }
    for radius in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(physics.sweep_circle([0.0; 2], radius, [1.0, 0.0]).is_err());
    }
    for axis in 0..2 {
        let mut center = [0.0; 2];
        for value in [above, -above, 1e7, 1e300, 1e308, f64::MAX, f64::MIN] {
            center[axis] = value;
            assert!(physics.sweep_box(center, [1.0; 2], [1.0, 0.0]).is_err());
            assert!(physics.sweep_circle(center, 1.0, [1.0, 0.0]).is_err());
        }
        let mut half_extents = [1.0; 2];
        for value in [above, 1e308, f64::MAX] {
            half_extents[axis] = value;
            assert!(
                physics
                    .sweep_box([0.0; 2], half_extents, [1.0, 0.0])
                    .is_err()
            );
        }
        let mut displacement = [1.0, 0.0];
        for value in [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            above,
            -above,
            1e7,
            1e300,
            1e308,
            f64::MAX,
            f64::MIN,
        ] {
            displacement[axis] = value;
            assert!(physics.sweep_box([0.0; 2], [1.0; 2], displacement).is_err());
            assert!(physics.sweep_circle([0.0; 2], 1.0, displacement).is_err());
        }
    }
    for value in [above, 1e308, f64::MAX] {
        assert!(physics.sweep_circle([0.0; 2], value, [1.0, 0.0]).is_err());
    }
}

#[test]
fn sweep_validation_bounds_and_state() {
    let empty = SceneGraph::new(1);
    let empty_physics = Scene2dPhysics::build(&empty, 8).unwrap();
    assert_rejected_sweeps(&empty_physics);
    let bound = 1e6_f64;
    // Exact bound accepted in every field; zero displacement is allowed.
    assert!(
        empty_physics
            .sweep_box([bound, -bound], [bound; 2], [bound, -bound])
            .unwrap()
            .is_none()
    );
    assert!(
        empty_physics
            .sweep_circle([bound, -bound], bound, [bound, -bound])
            .unwrap()
            .is_none()
    );
    assert!(
        empty_physics
            .sweep_box([0.0; 2], [1.0; 2], [0.0; 2])
            .unwrap()
            .is_none()
    );
    assert!(
        empty_physics
            .sweep_circle([0.0; 2], 1.0, [0.0; 2])
            .unwrap()
            .is_none()
    );

    let mut scene = SceneGraph::new(8);
    let target = add_static_box(&mut scene, [0.0; 2], [2.0; 2]);
    let body = add_rigid_box(&mut scene, [0.0; 2], [2.0; 2]);
    let physics = Scene2dPhysics::build(&scene, 8).unwrap();
    // Far small sweeps at the bound miss: tolerance is finite, not inf.
    assert!(
        physics
            .sweep_box([bound, 0.0], [1.0; 2], [-1.0, 0.0])
            .unwrap()
            .is_none()
    );
    assert!(
        physics
            .sweep_circle([bound, 0.0], 0.5, [-1.0, 0.0])
            .unwrap()
            .is_none()
    );
    // A boundary sweep that reaches the origin target still hits.
    assert_cast(
        physics
            .sweep_box([bound, 0.0], [1.0; 2], [-bound, 0.0])
            .unwrap(),
        Ray2dTarget::Static,
        target,
        0.999_998,
        [1.0, 0.0],
        [1.0, 0.0],
    );
    assert_cast(
        physics
            .sweep_circle([bound, 0.0], 0.5, [-bound, 0.0])
            .unwrap(),
        Ray2dTarget::Static,
        target,
        0.999_998_5,
        [1.0, 0.0],
        [1.0, 0.0],
    );

    let before = physics.body_state(body);
    assert!(
        physics
            .sweep_box([0.0; 2], [1.0; 2], [f64::NAN, 0.0])
            .is_err()
    );
    assert!(physics.sweep_box([1e7, 0.0], [1.0; 2], [1.0, 0.0]).is_err());
    assert!(physics.sweep_circle([0.0; 2], 1e7, [1.0, 0.0]).is_err());
    assert_eq!(physics.body_state(body), before);
}

#[test]
fn sweep_extreme_targets_do_not_false_positive() {
    let mut extreme_scene = SceneGraph::new(4);
    let extreme_body = add_rigid_box(&mut extreme_scene, [0.0; 2], [2.0; 2]);
    let mut extreme_physics = Scene2dPhysics::build(&extreme_scene, 4).unwrap();
    for coordinate in [1e300_f64, f64::MAX, f64::MIN] {
        assert!(
            extreme_physics
                .set_translation(extreme_body, [coordinate, 0.0])
                .unwrap()
        );
        assert!(
            extreme_physics
                .sweep_box([0.0; 2], [1.0; 2], [1.0, 0.0])
                .unwrap()
                .is_none()
        );
        assert!(
            extreme_physics
                .sweep_circle([0.0; 2], 1.0, [1.0, 0.0])
                .unwrap()
                .is_none()
        );
    }
}

#[test]
fn sweep_tie_band_and_overlap_raycast_regression() {
    let mut scene = SceneGraph::new(4);
    let owner = scene.spawn(None, body_transform_2d([0.0; 2])).unwrap();
    let mut best = None;
    let base = Cast2dHit {
        target: Ray2dTarget::Static,
        owner: Some(owner),
        fraction: 0.5,
        normal: [1.0, 0.0],
        point: [0.0; 2],
    };
    consider_sweep_hit(&mut best, base);
    // Inside the tie band the earlier target is kept.
    consider_sweep_hit(
        &mut best,
        Cast2dHit {
            fraction: 0.5 + 5.0e-15,
            target: Ray2dTarget::Body(owner),
            ..base
        },
    );
    assert_eq!(best.unwrap().target, Ray2dTarget::Static);
    // A clear improvement replaces the earlier target.
    consider_sweep_hit(
        &mut best,
        Cast2dHit {
            fraction: 0.5 - 1.0e-6,
            target: Ray2dTarget::Body(owner),
            ..base
        },
    );
    assert_eq!(best.unwrap().target, Ray2dTarget::Body(owner));
    assert!((best.unwrap().fraction - (0.5 - 1.0e-6)).abs() < 1e-12);

    let mut regression_scene = SceneGraph::new(4);
    let _floor = add_static_box(&mut regression_scene, [0.0, -0.5], [10.0, 1.0]);
    let body = add_rigid_box(&mut regression_scene, [0.0, 2.0], [1.0, 1.0]);
    let physics = Scene2dPhysics::build(&regression_scene, 4).unwrap();
    let overlap_box = physics.overlap_box([0.0; 2], [0.5; 2], 8).unwrap();
    let overlap_circle = physics.overlap_circle([0.0; 2], 0.5, 8).unwrap();
    let ray = physics.raycast([0.0, 5.0], [0.0, -1.0], 100.0).unwrap();
    let state = physics.body_state(body);
    assert!(
        physics
            .sweep_box([0.0, 5.0], [1.0; 2], [0.0, -10.0])
            .unwrap()
            .is_some()
    );
    assert!(
        physics
            .sweep_circle([0.0, 5.0], 0.5, [0.0, -10.0])
            .unwrap()
            .is_some()
    );
    assert!(
        physics
            .sweep_box([100.0, 100.0], [1.0; 2], [1.0, 0.0])
            .unwrap()
            .is_none()
    );
    assert!(
        physics
            .sweep_box([f64::NAN, 0.0], [1.0; 2], [1.0, 0.0])
            .is_err()
    );
    assert_eq!(
        physics.overlap_box([0.0; 2], [0.5; 2], 8).unwrap(),
        overlap_box
    );
    assert_eq!(
        physics.overlap_circle([0.0; 2], 0.5, 8).unwrap(),
        overlap_circle
    );
    assert_eq!(
        physics.raycast([0.0, 5.0], [0.0, -1.0], 100.0).unwrap(),
        ray
    );
    assert_eq!(physics.body_state(body), state);
}
