use super::super::{
    NavAreaElement, NavObstacleElement, NavPolygonElement, NavigationRefresh,
    NavigationRefreshState, NavigationRuntime, NavigationRuntimeError, NpcDestination,
    NpcNavMeshDestination, NpcRoute, SceneNavigationError, SupportQueryBudget,
};
use crate::{BoxCollider, CharacterBody};
use glam::Vec3;
use std::error::Error;
use voxy_scene::{NodeId, SceneGraph, Transform};

type TestResult = Result<(), Box<dyn Error>>;

fn refresh(
    runtime: &mut NavigationRuntime,
    scene: &SceneGraph,
) -> Result<NavigationRefresh, NavigationRuntimeError> {
    let mut budget = SupportQueryBudget::new(65_536).expect("budget");
    runtime.refresh(scene, |_| None, &mut budget)
}

fn points(route: &NpcRoute) -> Vec<[f64; 3]> {
    route.waypoints().to_vec()
}

fn grid_destination(cells: [usize; 2], goal: [f64; 2]) -> NpcDestination {
    NpcDestination {
        origin: [0.0, 0.0],
        cells,
        cell_size: 1.0,
        floor_y: [-0.1, 0.2],
        max_step_height: 0.02,
        max_slope_tan: 0.6,
        min_clearance: 0.4,
        goal,
        group: None,
        area_filter: None,
        cost_overrides: Default::default(),
    }
}

fn grid_scene(width: usize, depth: usize) -> Result<(SceneGraph, NodeId), Box<dyn Error>> {
    let mut scene = SceneGraph::new(32);
    let floor = scene.spawn(
        None,
        Transform {
            translation: Vec3::new(width as f32 / 2.0, -0.25, depth as f32 / 2.0),
            ..Default::default()
        },
    )?;
    scene.insert_component(
        floor,
        BoxCollider {
            half_extents: [width as f32 / 2.0, 0.25, depth as f32 / 2.0],
        },
    )?;
    let owner = grid_owner(&mut scene, Vec3::new(0.5, 0.1, 0.5))?;
    scene.insert_component(
        owner,
        grid_destination([width, depth], [width as f64 - 0.5, 0.5]),
    )?;
    Ok((scene, owner))
}

fn grid_owner(scene: &mut SceneGraph, translation: Vec3) -> Result<NodeId, Box<dyn Error>> {
    let owner = scene.spawn(
        None,
        Transform {
            translation,
            ..Default::default()
        },
    )?;
    scene.insert_component(
        owner,
        CharacterBody {
            half_extents: [0.1; 3],
            speed: 3.0,
            ..Default::default()
        },
    )?;
    Ok(owner)
}

#[expect(
    clippy::too_many_lines,
    reason = "covers obstacle add/move/lift/disable/remove, rejected refresh and unreachable goal in one scene"
)]
#[test]
fn nav_obstacle_add_move_disable_remove_and_unreachable_goal_replan() -> TestResult {
    let (mut scene, owner) = grid_scene(5, 3)?;
    let mut runtime = NavigationRuntime::new();
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.state, NavigationRefreshState::Rebuilt);
    assert_eq!(first.revision, 1);
    assert_eq!(first.recomputed_routes, 1);
    let baseline = points(runtime.route(owner).expect("baseline route"));
    assert_eq!(
        baseline,
        [
            [0.5, 0.0, 0.5],
            [1.5, 0.0, 0.5],
            [2.5, 0.0, 0.5],
            [3.5, 0.0, 0.5],
            [4.5, 0.0, 0.5]
        ]
    );
    let baseline_fingerprint = runtime.fingerprint().expect("fingerprint");

    let obstacle = scene.spawn(
        None,
        Transform {
            translation: Vec3::new(2.5, 0.0, 0.5),
            ..Default::default()
        },
    )?;
    scene.insert_component(
        obstacle,
        NavObstacleElement::Box {
            half_extents: [0.5, 0.5, 0.5],
        },
    )?;
    let added = refresh(&mut runtime, &scene)?;
    assert_eq!(added.state, NavigationRefreshState::Rebuilt);
    assert_eq!(added.revision, 2);
    assert_eq!(added.recomputed_routes, 1);
    assert_ne!(runtime.fingerprint(), Some(baseline_fingerprint));
    let avoided = points(runtime.route(owner).expect("avoiding route"));
    assert!(!avoided.contains(&[2.5, 0.0, 0.5]));
    assert_eq!(avoided.last().copied(), Some([4.5, 0.0, 0.5]));
    let added_fingerprint = runtime.fingerprint();

    // Lifting the obstacle above the floor_y band stops carving cells; the
    // transform change still changes the fingerprint and rebuilds.
    scene.set_local(
        obstacle,
        Transform {
            translation: Vec3::new(2.5, 5.0, 0.5),
            ..Default::default()
        },
    )?;
    let lifted = refresh(&mut runtime, &scene)?;
    assert_eq!(lifted.state, NavigationRefreshState::Rebuilt);
    assert_eq!(lifted.revision, 3);
    assert_ne!(runtime.fingerprint(), added_fingerprint);
    assert_eq!(
        points(runtime.route(owner).expect("lifted route")),
        baseline
    );
    let lifted_fingerprint = runtime.fingerprint();

    scene.set_local(
        obstacle,
        Transform {
            translation: Vec3::new(3.5, 0.0, 0.5),
            ..Default::default()
        },
    )?;
    let moved = refresh(&mut runtime, &scene)?;
    assert_eq!(moved.state, NavigationRefreshState::Rebuilt);
    assert_eq!(moved.revision, 4);
    assert_ne!(runtime.fingerprint(), lifted_fingerprint);
    let relocated = points(runtime.route(owner).expect("relocated route"));
    assert!(!relocated.contains(&[3.5, 0.0, 0.5]));
    assert_eq!(relocated.last().copied(), Some([4.5, 0.0, 0.5]));
    let moved_fingerprint = runtime.fingerprint();

    scene.set_active(obstacle, false)?;
    let disabled = refresh(&mut runtime, &scene)?;
    assert_eq!(disabled.state, NavigationRefreshState::Rebuilt);
    assert_eq!(disabled.revision, 5);
    assert_ne!(runtime.fingerprint(), moved_fingerprint);
    assert_eq!(
        points(runtime.route(owner).expect("disabled route")),
        baseline
    );
    let disabled_fingerprint = runtime.fingerprint();

    scene.set_active(obstacle, true)?;
    let enabled = refresh(&mut runtime, &scene)?;
    assert_eq!(enabled.state, NavigationRefreshState::Rebuilt);
    assert_eq!(enabled.revision, 6);
    assert_ne!(runtime.fingerprint(), disabled_fingerprint);
    let relocated_again = points(runtime.route(owner).expect("enabled route"));
    assert!(!relocated_again.contains(&[3.5, 0.0, 0.5]));

    // A malformed obstacle rejects the refresh atomically: previous state,
    // fingerprint, revision and routes are retained.
    let retained_fingerprint = runtime.fingerprint();
    *scene
        .component_mut::<NavObstacleElement>(obstacle)?
        .expect("obstacle") = NavObstacleElement::Box {
        half_extents: [0.0, 0.5, 0.5],
    };
    let mut budget = SupportQueryBudget::new(65_536)?;
    assert!(matches!(
        runtime.refresh(&scene, |_| None, &mut budget),
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::AuthoredNavObstacle
        ))
    ));
    assert_eq!(runtime.fingerprint(), retained_fingerprint);
    assert_eq!(runtime.revision(), 6);
    assert_eq!(
        points(runtime.route(owner).expect("retained route")),
        relocated_again
    );
    assert_eq!(runtime.status().rejected_refreshes, 1);
    assert!(runtime.status().last_error.is_some());

    *scene
        .component_mut::<NavObstacleElement>(obstacle)?
        .expect("obstacle") = NavObstacleElement::Box {
        half_extents: [0.5, 0.5, 0.5],
    };
    let restored = refresh(&mut runtime, &scene)?;
    // The repaired scene hashes back to the previously published fingerprint,
    // so the retained state is unchanged rather than rebuilt again.
    assert_eq!(restored.state, NavigationRefreshState::Unchanged);
    assert_eq!(restored.revision, 6);
    assert_eq!(
        points(runtime.route(owner).expect("restored route")),
        relocated_again
    );

    scene.remove_component::<NavObstacleElement>(obstacle)?;
    let removed = refresh(&mut runtime, &scene)?;
    assert_eq!(removed.state, NavigationRefreshState::Rebuilt);
    assert_eq!(removed.revision, 7);
    assert_eq!(
        points(runtime.route(owner).expect("removed route")),
        baseline
    );
    assert_eq!(runtime.fingerprint(), Some(baseline_fingerprint));

    // An obstacle covering the goal makes the destination unreachable: the
    // runtime drops the stale route instead of keeping one through the obstacle.
    let goal_blocker = scene.spawn(
        None,
        Transform {
            translation: Vec3::new(4.5, 0.0, 0.5),
            ..Default::default()
        },
    )?;
    scene.insert_component(
        goal_blocker,
        NavObstacleElement::Box {
            half_extents: [0.5, 0.5, 0.5],
        },
    )?;
    let unreachable = refresh(&mut runtime, &scene)?;
    assert_eq!(unreachable.state, NavigationRefreshState::Rebuilt);
    assert_eq!(unreachable.unreachable_routes, 1);
    assert_eq!(unreachable.removed_routes, 1);
    assert!(runtime.route(owner).is_none());
    assert_eq!(unreachable.route_updates.len(), 1);
    assert!(unreachable.route_updates[0].route.is_none());
    let still_unreachable = refresh(&mut runtime, &scene)?;
    assert_eq!(still_unreachable.state, NavigationRefreshState::Unchanged);
    assert!(runtime.route(owner).is_none());

    scene.remove_component::<NavObstacleElement>(goal_blocker)?;
    let back = refresh(&mut runtime, &scene)?;
    assert_eq!(back.state, NavigationRefreshState::Rebuilt);
    assert_eq!(back.recomputed_routes, 1);
    assert_eq!(
        points(runtime.route(owner).expect("restored goal route")),
        baseline
    );
    assert_eq!(runtime.fingerprint(), Some(baseline_fingerprint));
    Ok(())
}

#[expect(
    clippy::too_many_lines,
    reason = "covers per-query override replan, rejected refreshes, cache separation and clear-to-baseline"
)]
#[test]
fn grid_cost_override_change_replans_the_overridden_query_only() -> TestResult {
    let (mut scene, owner) = grid_scene(5, 3)?;
    let other = grid_owner(&mut scene, Vec3::new(0.5, 0.1, 0.5))?;
    let destination = scene
        .component::<NpcDestination>(owner)?
        .expect("destination")
        .clone();
    scene.insert_component(other, destination)?;
    let mud = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        mud,
        NavAreaElement {
            name: "mud".into(),
            cost: 50.0,
            min: [2.0, -1.0, 0.0],
            max: [3.0, 1.0, 1.0],
        },
    )?;

    let mut runtime = NavigationRuntime::new();
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.state, NavigationRefreshState::Rebuilt);
    assert_eq!(first.route_count, 2);
    let baseline_owner = points(runtime.route(owner).expect("owner baseline"));
    let baseline_other = points(runtime.route(other).expect("other baseline"));
    assert!(!baseline_owner.contains(&[2.5, 0.0, 0.5]));
    assert_eq!(baseline_owner, baseline_other);
    let baseline_fingerprint = runtime.fingerprint().expect("fingerprint");

    scene
        .component_mut::<NpcDestination>(owner)?
        .expect("destination")
        .cost_overrides
        .insert("mud".into(), 0.1);
    let overridden = refresh(&mut runtime, &scene)?;
    assert_eq!(overridden.state, NavigationRefreshState::Rebuilt);
    assert_eq!(overridden.revision, 2);
    assert_eq!(overridden.recomputed_routes, 1);
    assert_eq!(overridden.preserved_routes, 1);
    assert_ne!(runtime.fingerprint(), Some(baseline_fingerprint));
    let cheap_owner = points(runtime.route(owner).expect("owner cheap"));
    assert!(cheap_owner.contains(&[2.5, 0.0, 0.5]));
    assert_eq!(
        points(runtime.route(other).expect("other still avoids")),
        baseline_other
    );
    let overridden_fingerprint = runtime.fingerprint();

    // Unknown override area name: rejected refresh retains prior state.
    scene
        .component_mut::<NpcDestination>(owner)?
        .expect("destination")
        .cost_overrides
        .insert("ghost".into(), 0.5);
    let mut budget = SupportQueryBudget::new(65_536)?;
    assert!(matches!(
        runtime.refresh(&scene, |_| None, &mut budget),
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::UnknownNavArea
        ))
    ));
    assert_eq!(runtime.fingerprint(), overridden_fingerprint);
    assert_eq!(runtime.revision(), 2);
    assert_eq!(
        points(runtime.route(owner).expect("owner retained")),
        cheap_owner
    );
    assert_eq!(runtime.status().rejected_refreshes, 1);

    // Out-of-range multiplier: rejected refresh retains prior state.
    {
        let overrides = &mut scene
            .component_mut::<NpcDestination>(owner)?
            .expect("destination")
            .cost_overrides;
        overrides.remove("ghost");
        overrides.insert("mud".into(), 0.0);
    }
    let mut budget = SupportQueryBudget::new(65_536)?;
    assert!(matches!(
        runtime.refresh(&scene, |_| None, &mut budget),
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::AuthoredNavCostOverride
        ))
    ));
    assert_eq!(runtime.fingerprint(), overridden_fingerprint);
    assert_eq!(
        points(runtime.route(owner).expect("owner retained")),
        cheap_owner
    );
    assert_eq!(runtime.status().rejected_refreshes, 2);

    // Clearing overrides returns both queries to the authored state (and the
    // first fingerprint, because the scene content is again identical).
    scene
        .component_mut::<NpcDestination>(owner)?
        .expect("destination")
        .cost_overrides
        .clear();
    let cleared = refresh(&mut runtime, &scene)?;
    assert_eq!(cleared.state, NavigationRefreshState::Rebuilt);
    assert_eq!(cleared.revision, 3);
    assert_eq!(cleared.recomputed_routes, 1);
    assert_eq!(
        points(runtime.route(owner).expect("owner cleared")),
        baseline_owner
    );
    assert_eq!(
        points(runtime.route(other).expect("other cleared")),
        baseline_other
    );
    assert_eq!(runtime.fingerprint(), Some(baseline_fingerprint));
    Ok(())
}

fn add_polygon(scene: &mut SceneGraph, x0: f32, x1: f32, z0: f32, z1: f32) -> TestResult {
    let node = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        node,
        NavPolygonElement {
            vertices: vec![[x0, 0.0, z0], [x1, 0.0, z0], [x1, 0.0, z1], [x0, 0.0, z1]],
        },
    )?;
    Ok(())
}

#[expect(
    clippy::too_many_lines,
    reason = "covers polygon cost override and obstacle replan, inactive obstacle and rejected refresh"
)]
#[test]
fn navmesh_obstacle_and_cost_override_changes_replan_and_fingerprint() -> TestResult {
    let mut scene = SceneGraph::new(32);
    for (x0, x1, z0, z1) in [
        (0.0, 1.0, 0.0, 1.0),
        (1.0, 2.0, 0.0, 1.0),
        (2.0, 3.0, 0.0, 1.0),
        (0.0, 1.0, 1.0, 2.0),
        (1.0, 2.0, 1.0, 2.0),
        (2.0, 3.0, 1.0, 2.0),
    ] {
        add_polygon(&mut scene, x0, x1, z0, z1)?;
    }
    let owner = scene.spawn(
        None,
        Transform {
            translation: Vec3::new(0.5, 0.0, 0.5),
            ..Default::default()
        },
    )?;
    scene.insert_component(
        owner,
        CharacterBody {
            half_extents: [0.1; 3],
            speed: 3.0,
            ..Default::default()
        },
    )?;
    scene.insert_component(
        owner,
        NpcNavMeshDestination {
            goal: [2.5, 0.0, 0.5],
            area_filter: None,
            cost_overrides: Default::default(),
        },
    )?;
    let mut runtime = NavigationRuntime::new();
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.state, NavigationRefreshState::Rebuilt);
    assert_eq!(first.recomputed_routes, 1);
    let direct = points(runtime.route(owner).expect("direct route"));
    assert_eq!(
        direct,
        [
            [0.5, 0.0, 0.5],
            [1.0, 0.0, 0.5],
            [2.0, 0.0, 0.5],
            [2.5, 0.0, 0.5]
        ]
    );
    let direct_fingerprint = runtime.fingerprint().expect("fingerprint");

    let expensive = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        expensive,
        NavAreaElement {
            name: "expensive".into(),
            cost: 50.0,
            min: [1.0, -1.0, 0.0],
            max: [2.0, 1.0, 1.0],
        },
    )?;
    let costed = refresh(&mut runtime, &scene)?;
    assert_eq!(costed.state, NavigationRefreshState::Rebuilt);
    assert_eq!(costed.recomputed_routes, 1);
    assert_ne!(runtime.fingerprint(), Some(direct_fingerprint));
    let detour = points(runtime.route(owner).expect("costed detour"));
    assert_eq!(detour.len(), 6);
    assert!(!detour.contains(&[1.0, 0.0, 0.5]));
    let costed_fingerprint = runtime.fingerprint();

    scene
        .component_mut::<NpcNavMeshDestination>(owner)?
        .expect("destination")
        .cost_overrides
        .insert("expensive".into(), 0.1);
    let overridden = refresh(&mut runtime, &scene)?;
    assert_eq!(overridden.state, NavigationRefreshState::Rebuilt);
    assert_eq!(overridden.recomputed_routes, 1);
    assert_ne!(runtime.fingerprint(), costed_fingerprint);
    assert_eq!(points(runtime.route(owner).expect("cheap route")), direct);
    let overridden_fingerprint = runtime.fingerprint();

    let obstacle = scene.spawn(
        None,
        Transform {
            translation: Vec3::new(1.5, 0.0, 0.5),
            ..Default::default()
        },
    )?;
    scene.insert_component(
        obstacle,
        NavObstacleElement::Box {
            half_extents: [0.3, 1.0, 0.3],
        },
    )?;
    let carved = refresh(&mut runtime, &scene)?;
    assert_eq!(carved.state, NavigationRefreshState::Rebuilt);
    assert_eq!(carved.recomputed_routes, 1);
    assert_ne!(runtime.fingerprint(), overridden_fingerprint);
    let carved_route = points(runtime.route(owner).expect("carved route"));
    assert_eq!(carved_route.len(), 6);
    assert!(!carved_route.contains(&[1.0, 0.0, 0.5]));
    let carved_fingerprint = runtime.fingerprint();

    scene.set_active(obstacle, false)?;
    let cleared_obstacle = refresh(&mut runtime, &scene)?;
    assert_eq!(cleared_obstacle.state, NavigationRefreshState::Rebuilt);
    assert_eq!(cleared_obstacle.recomputed_routes, 1);
    assert_ne!(runtime.fingerprint(), carved_fingerprint);
    assert_eq!(
        points(runtime.route(owner).expect("restored route")),
        direct
    );

    // Malformed inactive obstacle retains the last valid state.
    *scene
        .component_mut::<NavObstacleElement>(obstacle)?
        .expect("obstacle") = NavObstacleElement::Cylinder {
        radius: 0.0,
        half_height: 1.0,
    };
    let retained_fingerprint = runtime.fingerprint();
    let retained = points(runtime.route(owner).expect("retained route"));
    let mut budget = SupportQueryBudget::new(65_536)?;
    assert!(matches!(
        runtime.refresh(&scene, |_| None, &mut budget),
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::AuthoredNavObstacle
        ))
    ));
    assert_eq!(runtime.fingerprint(), retained_fingerprint);
    assert_eq!(
        points(runtime.route(owner).expect("retained route")),
        retained
    );
    assert_eq!(runtime.status().rejected_refreshes, 1);
    Ok(())
}
