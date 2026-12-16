use super::*;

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

fn static_hit(owner: NodeId) -> Overlap2dHit {
    Overlap2dHit {
        target: Ray2dTarget::Static,
        owner: Some(owner),
    }
}

fn body_hit(owner: NodeId) -> Overlap2dHit {
    Overlap2dHit {
        target: Ray2dTarget::Body(owner),
        owner: Some(owner),
    }
}

#[test]
fn overlap_box_orders_and_caps_static_then_dynamic() {
    let mut scene = SceneGraph::new(8);
    let floor_a = add_static_box(&mut scene, [-20.0, 0.0], [2.0; 2]);
    let floor_b = add_static_box(&mut scene, [0.0, 0.0], [2.0; 2]);
    let body_a = add_rigid_box(&mut scene, [20.0, 0.0], [2.0; 2]);
    let body_b = add_rigid_box(&mut scene, [40.0, 0.0], [2.0; 2]);
    let physics = Scene2dPhysics::build(&scene, 8).unwrap();
    let expected = vec![
        static_hit(floor_a),
        static_hit(floor_b),
        body_hit(body_a),
        body_hit(body_b),
    ];
    let all = physics.overlap_box([10.0, 0.0], [50.0, 5.0], 16).unwrap();
    assert_eq!(all, expected);
    for cap in 1..=expected.len() {
        assert_eq!(
            physics.overlap_box([10.0, 0.0], [50.0, 5.0], cap).unwrap(),
            expected[..cap]
        );
        assert_eq!(
            physics.overlap_circle([10.0, 0.0], 50.0, cap).unwrap(),
            expected[..cap]
        );
    }
    assert_eq!(
        physics.overlap_box([10.0, 0.0], [50.0, 5.0], 4096).unwrap(),
        expected
    );
    assert!(physics.overlap_box([10.0, 0.0], [50.0, 5.0], 4097).is_err());
    assert_eq!(
        physics.overlap_circle([10.0, 0.0], 50.0, 16).unwrap(),
        expected
    );
}

#[test]
fn overlap_box_handles_contact_containment_and_separation() {
    let mut scene = SceneGraph::new(8);
    let floor_a = add_static_box(&mut scene, [-20.0, 0.0], [2.0; 2]);
    let floor_b = add_static_box(&mut scene, [0.0, 0.0], [2.0; 2]);
    let body_a = add_rigid_box(&mut scene, [20.0, 0.0], [2.0; 2]);
    let body_b = add_rigid_box(&mut scene, [40.0, 0.0], [2.0; 2]);
    let _ = (floor_a, body_b);
    let physics = Scene2dPhysics::build(&scene, 8).unwrap();
    let expected_floor = vec![static_hit(floor_b)];
    assert_eq!(
        physics.overlap_box([2.0, 0.0], [1.0; 2], 8).unwrap(),
        expected_floor
    );
    assert!(
        physics
            .overlap_box([2.000_001, 0.0], [1.0; 2], 8)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_box([2.0, 2.0], [1.0; 2], 8).unwrap(),
        expected_floor
    );
    assert!(
        physics
            .overlap_box([2.000_001, 2.0], [1.0; 2], 8)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_box([0.0; 2], [0.25; 2], 8).unwrap(),
        expected_floor
    );
    assert_eq!(
        physics.overlap_box([0.0; 2], [3.0; 2], 8).unwrap(),
        expected_floor
    );
    let expected_body = vec![body_hit(body_a)];
    assert_eq!(
        physics.overlap_box([22.0, 0.0], [1.0; 2], 8).unwrap(),
        expected_body
    );
    assert!(
        physics
            .overlap_box([22.000_001, 0.0], [1.0; 2], 8)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_box([20.0, 0.0], [0.25; 2], 8).unwrap(),
        expected_body
    );
    assert_eq!(
        physics.overlap_box([20.0, 0.0], [3.0; 2], 8).unwrap(),
        expected_body
    );
    assert!(
        physics
            .overlap_box([100.0, 0.0], [1.0; 2], 8)
            .unwrap()
            .is_empty()
    );
    assert!(
        physics
            .overlap_box([-100.0, 0.0], [1.0; 2], 8)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn overlap_tolerance_band_is_pinned_for_box_and_circle_queries() {
    let mut scene = SceneGraph::new(4);
    let target = add_static_box(&mut scene, [0.0; 2], [2.0; 2]);
    let physics = Scene2dPhysics::build(&scene, 4).unwrap();
    let expected = vec![static_hit(target)];
    let sub_gap = 5.0e-15_f64;
    let above_gap = 1.0e-12_f64;
    for center in [2.0, 2.0 + sub_gap] {
        assert_eq!(
            physics.overlap_box([center, 0.0], [1.0; 2], 4).unwrap(),
            expected,
            "box center={center:?}"
        );
        assert_eq!(
            physics.overlap_circle([center, 0.0], 1.0, 4).unwrap(),
            expected,
            "circle center={center:?}"
        );
    }
    assert!(
        physics
            .overlap_box([2.0 + above_gap, 0.0], [1.0; 2], 4)
            .unwrap()
            .is_empty()
    );
    assert!(
        physics
            .overlap_circle([2.0 + above_gap, 0.0], 1.0, 4)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_box([0.0; 2], [0.25; 2], 4).unwrap(),
        expected
    );
    assert_eq!(
        physics.overlap_box([0.0; 2], [3.0; 2], 4).unwrap(),
        expected
    );
    assert_eq!(physics.overlap_circle([0.0; 2], 0.25, 4).unwrap(), expected);
    assert_eq!(physics.overlap_circle([0.0; 2], 3.0, 4).unwrap(), expected);
    assert!(
        physics
            .overlap_box([50.0, 0.0], [1.0; 2], 4)
            .unwrap()
            .is_empty()
    );
    assert!(
        physics
            .overlap_circle([50.0, 0.0], 1.0, 4)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn overlap_circle_keeps_simple_regression_and_dynamic_targets() {
    let mut scene = SceneGraph::new(4);
    let floor = add_static_box(&mut scene, [0.0, -0.5], [10.0, 1.0]);
    let body = add_rigid_box(&mut scene, [0.0, 2.0], [1.0, 1.0]);
    let physics = Scene2dPhysics::build(&scene, 4).unwrap();
    assert_eq!(
        physics.overlap_circle([0.0, 0.0], 0.5, 16).unwrap(),
        vec![static_hit(floor)]
    );
    assert!(
        physics
            .overlap_circle([0.0, 4.0], 0.5, 16)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_circle([0.0, 3.0], 0.5, 16).unwrap(),
        vec![body_hit(body)]
    );
    assert!(
        physics
            .overlap_circle([0.0, 3.000_001], 0.5, 16)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn overlap_queries_accept_exact_bound_with_finite_tolerance() {
    let empty = SceneGraph::new(1);
    let empty_physics = Scene2dPhysics::build(&empty, 8).unwrap();
    let bound = 1e6_f64;
    assert!(
        empty_physics
            .overlap_box([bound, -bound], [bound; 2], 4096)
            .unwrap()
            .is_empty()
    );
    assert!(
        empty_physics
            .overlap_circle([bound, -bound], bound, 4096)
            .unwrap()
            .is_empty()
    );
    let mut scene = SceneGraph::new(4);
    let target = add_static_box(&mut scene, [0.0; 2], [2.0; 2]);
    let physics = Scene2dPhysics::build(&scene, 4).unwrap();
    // Far small queries at the bound: finite tolerance (~1.4e-8), not inf.
    assert!(
        physics
            .overlap_box([bound, 0.0], [1.0; 2], 8)
            .unwrap()
            .is_empty()
    );
    assert!(
        physics
            .overlap_circle([bound, 0.0], 1.0, 8)
            .unwrap()
            .is_empty()
    );
    // Boundary queries whose shapes reach the target still hit.
    assert_eq!(
        physics.overlap_box([bound, 0.0], [bound, 1.0], 8).unwrap(),
        vec![static_hit(target)]
    );
    assert_eq!(
        physics.overlap_circle([bound, 0.0], bound, 8).unwrap(),
        vec![static_hit(target)]
    );
}

#[test]
fn overlap_queries_reject_invalid_and_out_of_range_input() {
    let empty = SceneGraph::new(1);
    let physics = Scene2dPhysics::build(&empty, 8).unwrap();
    let above = 1_000_000.000_001_f64;
    for center in [
        [f64::NAN, 0.0],
        [0.0, f64::INFINITY],
        [0.0, f64::NEG_INFINITY],
    ] {
        assert!(physics.overlap_box(center, [1.0; 2], 8).is_err());
        assert!(physics.overlap_circle(center, 1.0, 8).is_err());
    }
    for half_extents in [
        [0.0, 1.0],
        [-1.0, 1.0],
        [1.0, f64::NAN],
        [1.0, f64::INFINITY],
        [f64::NEG_INFINITY, 1.0],
    ] {
        assert!(physics.overlap_box([0.0; 2], half_extents, 8).is_err());
    }
    for radius in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(physics.overlap_circle([0.0; 2], radius, 8).is_err());
    }
    for max_results in [0, 4097, usize::MAX] {
        assert!(
            physics
                .overlap_box([0.0; 2], [1.0; 2], max_results)
                .is_err()
        );
        assert!(physics.overlap_circle([0.0; 2], 1.0, max_results).is_err());
    }
    for axis in 0..2 {
        let mut center = [0.0; 2];
        for value in [above, -above, 1e7, 1e300, 1e308, f64::MAX, f64::MIN] {
            center[axis] = value;
            assert!(physics.overlap_box(center, [1.0; 2], 8).is_err());
            assert!(physics.overlap_circle(center, 1.0, 8).is_err());
        }
        let mut half_extents = [1.0; 2];
        for value in [above, 1e308, f64::MAX] {
            half_extents[axis] = value;
            assert!(physics.overlap_box([0.0; 2], half_extents, 8).is_err());
        }
    }
    for value in [above, 1e308, f64::MAX] {
        assert!(physics.overlap_circle([0.0; 2], value, 8).is_err());
    }
    // Reproducer: a centre and half extent near 1e308 used to overflow
    // the tolerance scale to infinity and hit an origin target.
    let mut scene = SceneGraph::new(4);
    let _target = add_static_box(&mut scene, [0.0; 2], [2.0; 2]);
    let physics = Scene2dPhysics::build(&scene, 4).unwrap();
    assert!(physics.overlap_box([1e308, 0.0], [1e308, 1.0], 8).is_err());
    assert!(physics.overlap_circle([1e308, 0.0], 1e308, 8).is_err());
}

#[test]
fn overlap_queries_reject_invalid_input_without_state_change() {
    let mut scene = SceneGraph::new(4);
    let body = add_rigid_box(&mut scene, [0.0; 2], [2.0; 2]);
    let physics = Scene2dPhysics::build(&scene, 4).unwrap();
    let before = physics.body_state(body);
    assert!(physics.overlap_box([f64::NAN, 0.0], [1.0; 2], 8).is_err());
    assert!(physics.overlap_box([0.0; 2], [1e7, 1.0], 8).is_err());
    assert!(physics.overlap_circle([0.0; 2], 1e7, 8).is_err());
    assert!(physics.overlap_box([0.0; 2], [1.0; 2], 0).is_err());
    assert_eq!(physics.body_state(body), before);
    assert_eq!(
        physics.overlap_box([0.0; 2], [0.5; 2], 8).unwrap(),
        vec![body_hit(body)]
    );
}

#[test]
fn overlap_queries_follow_accepted_solver_state() {
    let mut scene = SceneGraph::new(4);
    let body = add_rigid_box(&mut scene, [0.0; 2], [2.0; 2]);
    let mut physics = Scene2dPhysics::build(&scene, 4).unwrap();
    assert_eq!(
        physics.overlap_box([0.0; 2], [0.5; 2], 8).unwrap(),
        vec![body_hit(body)]
    );
    assert_eq!(
        physics.overlap_circle([0.0; 2], 0.5, 8).unwrap(),
        vec![body_hit(body)]
    );
    assert!(physics.set_translation(body, [20.0, 0.0]).unwrap());
    assert!(
        physics
            .overlap_box([0.0; 2], [0.5; 2], 8)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        physics.overlap_box([20.0, 0.0], [0.5; 2], 8).unwrap(),
        vec![body_hit(body)]
    );
    assert_eq!(
        physics.overlap_circle([20.0, 0.0], 0.5, 8).unwrap(),
        vec![body_hit(body)]
    );
    assert!(physics.set_linear_velocity(body, [2.0, 0.0]).unwrap());
    physics.step(&mut scene, [0.0; 2], 1.0, 4).unwrap();
    let (moved, _) = physics.body_state(body).unwrap();
    assert!((moved[0] - 22.0).abs() < 1e-6, "moved={moved:?}");
    assert_eq!(
        physics.overlap_box([moved[0], 0.0], [0.5; 2], 8).unwrap(),
        vec![body_hit(body)]
    );
    assert_eq!(
        physics.overlap_circle([moved[0], 0.0], 0.5, 8).unwrap(),
        vec![body_hit(body)]
    );
    assert!(
        physics
            .overlap_box([20.0, 0.0], [0.5; 2], 8)
            .unwrap()
            .is_empty()
    );
    assert!(
        physics
            .overlap_circle([20.0, 0.0], 0.5, 8)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn overlap_queries_do_not_false_positive_for_extreme_target_coordinates() {
    let mut scene = SceneGraph::new(4);
    let body = add_rigid_box(&mut scene, [0.0; 2], [2.0; 2]);
    let mut physics = Scene2dPhysics::build(&scene, 4).unwrap();
    for coordinate in [1e300_f64, f64::MAX, f64::MIN] {
        assert!(physics.set_translation(body, [coordinate, 0.0]).unwrap());
        assert!(
            physics
                .overlap_box([0.0; 2], [1.0; 2], 8)
                .unwrap()
                .is_empty()
        );
        assert!(physics.overlap_circle([0.0; 2], 1.0, 8).unwrap().is_empty());
        assert!(
            physics
                .overlap_box([-1e6, 0.0], [1.0; 2], 8)
                .unwrap()
                .is_empty()
        );
        assert!(
            physics
                .overlap_circle([-1e6, 0.0], 1.0, 8)
                .unwrap()
                .is_empty()
        );
    }
}

#[test]
fn overlap_helpers_stay_finite_and_dedupe_hits() {
    assert!(pair_tolerance(f64::MAX, f64::MAX).is_finite());
    assert!(pair_tolerance(f64::INFINITY, f64::NEG_INFINITY).is_finite());
    assert!(pair_tolerance(f64::NAN, f64::MAX).is_finite());
    assert!(box_scale([f64::MAX; 2], [f64::MAX; 2]).is_finite());
    assert!(circle_scale([f64::MAX; 2], f64::MAX).is_finite());
    assert_eq!(
        aabb_aabb_distance_2d([0.0; 2], [1.0; 2], [f64::MAX, 0.0], [1.0, 1.0]),
        f64::INFINITY
    );
    assert_eq!(
        aabb_aabb_distance_2d([f64::NAN, 0.0], [1.0; 2], [0.0; 2], [1.0; 2]),
        f64::INFINITY
    );
    assert_eq!(
        circle_aabb_distance_2d([f64::NAN, 0.0], [0.0; 2], [1.0; 2]),
        f64::INFINITY
    );
    let mut scene = SceneGraph::new(2);
    let first = scene.spawn(None, body_transform_2d([0.0; 2])).unwrap();
    let second = scene.spawn(None, body_transform_2d([1.0; 2])).unwrap();
    let mut hits = Vec::new();
    push_overlap_2d(&mut hits, 2, Ray2dTarget::Static, Some(first), true);
    push_overlap_2d(&mut hits, 2, Ray2dTarget::Static, Some(first), true);
    assert_eq!(hits, vec![static_hit(first)]);
    push_overlap_2d(&mut hits, 2, Ray2dTarget::Body(first), Some(first), true);
    push_overlap_2d(&mut hits, 2, Ray2dTarget::Body(first), Some(first), true);
    assert_eq!(hits, vec![static_hit(first), body_hit(first)]);
    // The cap is already reached: a third unique hit is not appended.
    push_overlap_2d(&mut hits, 2, Ray2dTarget::Static, Some(second), true);
    assert_eq!(hits, vec![static_hit(first), body_hit(first)]);
    assert_eq!(hits.len(), 2);
}
