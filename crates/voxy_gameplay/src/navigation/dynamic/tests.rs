use super::*;
use crate::navigation::{
    NavAreaElement, NavBoundsElement, NavGroupElement, NavLinkElement, NavMeshLinkElement,
    NavPolygonElement,
};
use crate::{
    BoxCollider, CharacterPhysics, NpcDestination, NpcNavMeshDestination, NpcRoute, player_input,
};
use glam::Vec3;
use std::cell::Cell as TestCell;
use std::error::Error;
use voxy_scene::{ComponentRegistry, SceneDocument, Transform};

type TestResult = Result<(), Box<dyn Error>>;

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
    let mut scene = SceneGraph::new(16);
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
    let owner = scene.spawn(
        None,
        Transform {
            translation: Vec3::new(0.5, 0.1, 0.5),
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
        grid_destination([width, depth], [width as f64 - 0.5, 0.5]),
    )?;
    Ok((scene, owner))
}

fn block(scene: &mut SceneGraph, x: f32, z: f32) -> Result<NodeId, Box<dyn Error>> {
    let node = scene.spawn(
        None,
        Transform {
            translation: Vec3::new(x, 1.0, z),
            ..Default::default()
        },
    )?;
    scene.insert_component(
        node,
        BoxCollider {
            half_extents: [0.5, 1.0, 0.5],
        },
    )?;
    Ok(node)
}

fn refresh(
    runtime: &mut NavigationRuntime,
    scene: &SceneGraph,
) -> Result<NavigationRefresh, NavigationRuntimeError> {
    let mut budget = SupportQueryBudget::new(65_536)?;
    runtime.refresh(scene, |_| None, &mut budget)
}

fn points(route: &NpcRoute) -> Vec<[f64; 3]> {
    route.waypoints.clone()
}

fn avoids_cell(route: &NpcRoute, min_x: f64, max_x: f64, min_z: f64, max_z: f64) -> bool {
    route.waypoints.iter().all(|point| {
        !(point[0] > min_x && point[0] < max_x && point[2] > min_z && point[2] < max_z)
    })
}

fn route_matches(route: &NpcRoute, expected: &[[f64; 3]]) -> bool {
    route.waypoints.len() == expected.len()
        && route
            .waypoints
            .iter()
            .zip(expected)
            .all(|(a, b)| a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 1e-5))
}

#[test]
fn static_obstacles_add_remove_move_and_unchanged_content_stays_put() -> TestResult {
    let (mut scene, owner) = grid_scene(5, 3)?;
    let mut runtime = NavigationRuntime::new();
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.state, NavigationRefreshState::Rebuilt);
    assert_eq!(first.revision, 1);
    assert_eq!(first.recomputed_routes, 1);
    assert_eq!(first.preserved_routes, 0);
    assert_eq!(first.route_count, 1);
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
    assert_eq!(first.apply_to_scene(&mut scene)?, 1);
    assert!(scene.component::<NpcRoute>(owner)?.is_some());

    let unchanged = refresh(&mut runtime, &scene)?;
    assert_eq!(unchanged.state, NavigationRefreshState::Unchanged);
    assert_eq!(unchanged.revision, 1);
    assert!(unchanged.route_updates.is_empty());
    scene.set_local(
        owner,
        Transform {
            translation: Vec3::new(0.6, 0.1, 0.5),
            ..Default::default()
        },
    )?;
    let moved_only = refresh(&mut runtime, &scene)?;
    assert_eq!(moved_only.state, NavigationRefreshState::Unchanged);
    assert_eq!(runtime.revision(), 1);

    let obstacle = block(&mut scene, 2.5, 0.5)?;
    let blocked = refresh(&mut runtime, &scene)?;
    assert_eq!(blocked.state, NavigationRefreshState::Rebuilt);
    assert_eq!(blocked.revision, 2);
    assert_eq!(blocked.recomputed_routes, 1);
    let avoided = runtime.route(owner).expect("blocked route");
    assert_ne!(points(avoided), baseline);
    assert!(avoids_cell(avoided, 2.0, 3.0, 0.0, 1.0));
    assert_eq!(avoided.waypoints.last().copied(), Some([4.5, 0.0, 0.5]));
    assert_eq!(blocked.apply_to_scene(&mut scene)?, 1);

    scene.remove_component::<BoxCollider>(obstacle)?;
    let removed = refresh(&mut runtime, &scene)?;
    assert_eq!(removed.revision, 3);
    assert_eq!(
        points(runtime.route(owner).expect("restored route")),
        baseline
    );

    let moving = block(&mut scene, 3.5, 0.5)?;
    let moved = refresh(&mut runtime, &scene)?;
    assert_eq!(moved.revision, 4);
    let avoided = runtime.route(owner).expect("moved obstacle route");
    assert!(avoids_cell(avoided, 3.0, 4.0, 0.0, 1.0));
    assert_eq!(avoided.waypoints.last().copied(), Some([4.5, 0.0, 0.5]));
    scene.set_local(
        moving,
        Transform {
            translation: Vec3::new(1.5, 1.0, 0.5),
            ..Default::default()
        },
    )?;
    let moved_again = refresh(&mut runtime, &scene)?;
    assert_eq!(moved_again.revision, 5);
    let avoided = runtime.route(owner).expect("relocated obstacle route");
    assert!(avoids_cell(avoided, 1.0, 2.0, 0.0, 1.0));
    assert_eq!(avoided.waypoints.last().copied(), Some([4.5, 0.0, 0.5]));
    assert_eq!(runtime.status().rejected_refreshes, 0);
    Ok(())
}

#[test]
fn route_progress_is_preserved_when_suffix_valid_and_replanned_when_blocked() -> TestResult {
    let (mut scene, owner) = grid_scene(5, 2)?;
    let mut runtime = NavigationRuntime::new();
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.revision, 1);
    let baseline = points(runtime.route(owner).expect("baseline route"));
    first.apply_to_scene(&mut scene)?;
    scene.set_local(
        owner,
        Transform {
            translation: Vec3::new(1.55, 0.1, 0.5),
            ..Default::default()
        },
    )?;

    let behind = block(&mut scene, 0.5, 0.5)?;
    let preserved = refresh(&mut runtime, &scene)?;
    assert_eq!(preserved.state, NavigationRefreshState::Rebuilt);
    assert_eq!(preserved.revision, 2);
    assert_eq!(preserved.preserved_routes, 1);
    assert_eq!(preserved.recomputed_routes, 0);
    assert!(preserved.route_updates.is_empty());
    assert_eq!(
        points(runtime.route(owner).expect("preserved route")),
        baseline
    );
    assert_eq!(runtime.status().preserved_routes, 1);
    let _ = behind;

    let ahead = block(&mut scene, 2.5, 0.5)?;
    let recomputed = refresh(&mut runtime, &scene)?;
    assert_eq!(recomputed.revision, 3);
    assert_eq!(recomputed.preserved_routes, 0);
    assert_eq!(recomputed.recomputed_routes, 1);
    assert_eq!(recomputed.route_updates.len(), 1);
    assert_eq!(recomputed.route_updates[0].owner, owner);
    let route = runtime.route(owner).expect("recomputed route");
    assert_ne!(points(route), baseline);
    assert!(avoids_cell(route, 2.0, 3.0, 0.0, 1.0));
    assert!(route.waypoints[0][0] >= 1.0);
    assert_eq!(route.waypoints.last().copied(), Some([4.5, 0.0, 0.5]));
    assert_eq!(recomputed.apply_to_scene(&mut scene)?, 1);
    assert_eq!(
        points(scene.component::<NpcRoute>(owner)?.expect("scene route")),
        points(route)
    );
    let _ = ahead;
    Ok(())
}

#[test]
fn destination_and_region_changes_rebuild_and_invalid_regions_roll_back() -> TestResult {
    let (mut scene, owner) = grid_scene(5, 2)?;
    let mut runtime = NavigationRuntime::new();
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.revision, 1);
    first.apply_to_scene(&mut scene)?;

    scene.insert_component(owner, grid_destination([5, 2], [4.5, 1.5]))?;
    let goal_changed = refresh(&mut runtime, &scene)?;
    assert_eq!(goal_changed.revision, 2);
    assert_eq!(goal_changed.recomputed_routes, 1);
    assert_eq!(
        runtime
            .route(owner)
            .expect("new goal route")
            .waypoints
            .last(),
        Some(&[4.5, 0.0, 1.5])
    );
    goal_changed.apply_to_scene(&mut scene)?;

    scene.insert_component(owner, grid_destination([4, 2], [3.5, 0.5]))?;
    let resized = refresh(&mut runtime, &scene)?;
    assert_eq!(resized.revision, 3);
    assert_eq!(
        runtime
            .route(owner)
            .expect("resized route")
            .waypoints
            .last(),
        Some(&[3.5, 0.0, 0.5])
    );
    resized.apply_to_scene(&mut scene)?;
    let retained_routes = runtime.routes().clone();
    let retained_fingerprint = runtime.fingerprint();
    let retained_revision = runtime.revision();
    let retained_scene_route = scene.component::<NpcRoute>(owner)?.cloned();

    scene.insert_component(owner, grid_destination([4, 2], [4.5, 0.5]))?;
    let mut budget = SupportQueryBudget::new(65_536)?;
    let outside = runtime.refresh(&scene, |_| None, &mut budget);
    assert!(matches!(
        outside,
        Err(NavigationRuntimeError::Scene(SceneNavigationError::Region))
    ));
    assert_eq!(runtime.routes(), &retained_routes);
    assert_eq!(runtime.fingerprint(), retained_fingerprint);
    assert_eq!(runtime.revision(), retained_revision);
    assert_eq!(
        scene.component::<NpcRoute>(owner)?.cloned(),
        retained_scene_route
    );
    assert_eq!(runtime.status().rejected_refreshes, 1);
    assert!(runtime.status().last_error.is_some());

    scene.insert_component(owner, grid_destination([0, 2], [0.5, 0.5]))?;
    assert!(matches!(
        refresh(&mut runtime, &scene),
        Err(NavigationRuntimeError::Physics(PhysicsError::InvalidMotion))
    ));
    assert_eq!(runtime.routes(), &retained_routes);
    assert_eq!(runtime.revision(), retained_revision);
    assert_eq!(runtime.status().rejected_refreshes, 2);
    Ok(())
}

#[test]
fn budget_exhaustion_and_cancellation_preserve_previous_state_atomically() -> TestResult {
    let (mut scene, owner) = grid_scene(4, 2)?;
    let mut runtime = NavigationRuntime::new();
    let first = refresh(&mut runtime, &scene)?;
    first.apply_to_scene(&mut scene)?;
    let baseline = points(runtime.route(owner).expect("baseline route"));
    let retained_fingerprint = runtime.fingerprint();

    block(&mut scene, 1.5, 0.5)?;
    let mut tiny = SupportQueryBudget::new(1)?;
    let exhausted = runtime.refresh(&scene, |_| None, &mut tiny);
    assert!(matches!(
        exhausted,
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::Physics(PhysicsError::SweepBudget)
        ))
    ));
    assert_eq!(tiny.remaining(), 1);
    assert_eq!(runtime.revision(), 1);
    assert_eq!(runtime.fingerprint(), retained_fingerprint);
    assert_eq!(
        points(runtime.route(owner).expect("retained route")),
        baseline
    );
    assert_eq!(runtime.status().rejected_refreshes, 1);
    assert!(runtime.status().last_error.is_some());

    let second = refresh(&mut runtime, &scene)?;
    assert_eq!(second.revision, 2);
    second.apply_to_scene(&mut scene)?;
    let updated = points(runtime.route(owner).expect("updated route"));
    assert_ne!(updated, baseline);

    block(&mut scene, 2.5, 0.5)?;
    let mut budget = SupportQueryBudget::new(65_536)?;
    let cancelled = runtime.refresh_cancellable(&scene, |_| None, &mut budget, || true);
    assert!(matches!(cancelled, Err(NavigationRuntimeError::Cancelled)));
    assert_eq!(runtime.revision(), 2);
    assert_eq!(
        points(runtime.route(owner).expect("retained after cancel")),
        updated
    );
    assert_eq!(runtime.status().rejected_refreshes, 2);

    let calls = TestCell::new(0_usize);
    let mut mid_budget = SupportQueryBudget::new(65_536)?;
    let remaining_before = mid_budget.remaining();
    let mid = runtime.refresh_cancellable(
        &scene,
        |_| None,
        &mut mid_budget,
        || {
            let call = calls.get();
            calls.set(call + 1);
            call >= 3
        },
    );
    assert!(matches!(mid, Err(NavigationRuntimeError::Cancelled)));
    assert_eq!(mid_budget.remaining(), remaining_before);
    assert_eq!(runtime.revision(), 2);
    assert_eq!(
        points(runtime.route(owner).expect("retained after mid cancel")),
        updated
    );
    assert_eq!(runtime.status().rejected_refreshes, 3);

    let final_refresh = refresh(&mut runtime, &scene)?;
    assert_eq!(final_refresh.revision, 3);
    assert_eq!(final_refresh.recomputed_routes, 1);
    assert_eq!(runtime.status().rejected_refreshes, 3);
    assert!(runtime.status().last_error.is_none());
    Ok(())
}

#[test]
fn refresh_results_are_deterministic_for_the_same_scene() -> TestResult {
    let (mut scene, owner) = grid_scene(4, 2)?;
    block(&mut scene, 1.5, 0.5)?;
    let mut first = NavigationRuntime::new();
    let mut second = NavigationRuntime::new();
    let [first_refresh, second_refresh] = {
        let first_refresh = refresh(&mut first, &scene)?;
        let second_refresh = refresh(&mut second, &scene)?;
        [first_refresh, second_refresh]
    };
    assert_eq!(first_refresh, second_refresh);
    assert_eq!(first.fingerprint(), second.fingerprint());
    assert_eq!(first.routes(), second.routes());
    assert_eq!(first.status(), second.status());
    assert_eq!(first.revision(), 1);
    assert_eq!(second.revision(), 1);
    assert!(first_refresh.apply_to_scene(&mut scene)? >= 1);
    let unchanged = refresh(&mut first, &scene)?;
    assert_eq!(unchanged.state, NavigationRefreshState::Unchanged);
    assert_eq!(unchanged.revision, 1);
    assert_eq!(
        points(first.route(owner).expect("route")),
        points(second.route(owner).expect("route"))
    );
    first.invalidate();
    let invalidated = refresh(&mut first, &scene)?;
    assert_eq!(invalidated.state, NavigationRefreshState::Rebuilt);
    assert_eq!(invalidated.revision, 2);
    assert_eq!(invalidated.route_count, 1);
    assert_eq!(
        points(first.route(owner).expect("route")),
        points(second.route(owner).expect("route"))
    );
    Ok(())
}

fn quad(x0: f32, x1: f32, z0: f32, z1: f32, y: f32) -> NavPolygonElement {
    NavPolygonElement {
        vertices: vec![[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]],
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "covers link add/move/remove plus polygon portal and broken-route transitions"
)]
#[test]
fn navmesh_polygon_and_link_edits_rebuild_and_drop_broken_routes() -> TestResult {
    let mut scene = SceneGraph::new(16);
    let polygon_a = scene.spawn(None, Transform::default())?;
    scene.insert_component(polygon_a, quad(0.0, 1.0, 0.0, 1.0, 0.1))?;
    let polygon_b = scene.spawn(None, Transform::default())?;
    scene.insert_component(polygon_b, quad(2.0, 3.0, 0.0, 1.0, 0.1))?;
    let owner = scene.spawn(
        None,
        Transform {
            translation: Vec3::new(0.5, 0.1, 0.5),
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
            goal: [2.5, 0.1, 0.5],
            area_filter: None,
            cost_overrides: Default::default(),
        },
    )?;
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "polygon-a" => Some(polygon_a),
        "polygon-b" => Some(polygon_b),
        _ => None,
    };
    let mut runtime = NavigationRuntime::new();
    let mut budget = SupportQueryBudget::new(65_536)?;

    let unreachable = runtime.refresh(&scene, resolve, &mut budget)?;
    assert_eq!(unreachable.revision, 1);
    assert_eq!(unreachable.unreachable_routes, 1);
    assert_eq!(unreachable.route_count, 0);
    assert!(runtime.status().has_navmesh);

    let link = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        link,
        NavMeshLinkElement {
            from: ObjectId("polygon-a".into()),
            to: ObjectId("polygon-b".into()),
            midpoint: [1.5, 0.1, 0.5],
            cost: 1.0,
            bidirectional: true,
        },
    )?;
    let linked = runtime.refresh(&scene, resolve, &mut budget)?;
    assert_eq!(linked.revision, 2);
    assert_eq!(linked.route_count, 1);
    assert_eq!(linked.recomputed_routes, 1);
    assert_eq!(linked.route_updates.len(), 1);
    assert_eq!(linked.route_updates[0].owner, owner);
    assert!(route_matches(
        runtime.route(owner).expect("linked route"),
        &[[0.5, 0.1, 0.5], [1.5, 0.1, 0.5], [2.5, 0.1, 0.5]]
    ));
    assert_eq!(linked.apply_to_scene(&mut scene)?, 1);

    scene.insert_component(
        link,
        NavMeshLinkElement {
            from: ObjectId("polygon-a".into()),
            to: ObjectId("polygon-b".into()),
            midpoint: [1.5, 0.1, 0.8],
            cost: 1.0,
            bidirectional: true,
        },
    )?;
    let moved_link = runtime.refresh(&scene, resolve, &mut budget)?;
    assert_eq!(moved_link.revision, 3);
    assert_eq!(moved_link.recomputed_routes, 1);
    let route = runtime.route(owner).expect("moved-link route");
    assert!(route_matches(
        route,
        &[[0.5, 0.1, 0.5], [1.5, 0.1, 0.8], [2.5, 0.1, 0.5]]
    ));
    moved_link.apply_to_scene(&mut scene)?;

    scene.remove_component::<NavMeshLinkElement>(link)?;
    scene.insert_component(polygon_b, quad(1.0, 3.0, 0.0, 1.0, 0.1))?;
    let moved_polygon = runtime.refresh(&scene, resolve, &mut budget)?;
    assert_eq!(moved_polygon.revision, 4);
    assert_eq!(moved_polygon.recomputed_routes, 1);
    assert!(route_matches(
        runtime.route(owner).expect("portal route"),
        &[[0.5, 0.1, 0.5], [1.0, 0.1, 0.5], [2.5, 0.1, 0.5]]
    ));
    moved_polygon.apply_to_scene(&mut scene)?;

    scene.remove_component::<NavPolygonElement>(polygon_b)?;
    let broken = runtime.refresh(&scene, resolve, &mut budget)?;
    assert_eq!(broken.revision, 5);
    assert_eq!(broken.unreachable_routes, 1);
    assert_eq!(broken.removed_routes, 1);
    assert_eq!(broken.route_count, 0);
    assert_eq!(broken.route_updates.len(), 1);
    assert_eq!(broken.route_updates[0].owner, owner);
    assert!(broken.route_updates[0].route.is_none());
    assert_eq!(broken.apply_to_scene(&mut scene)?, 1);
    assert!(scene.component::<NpcRoute>(owner)?.is_none());
    Ok(())
}

fn checkpoint_scene() -> Result<(ComponentRegistry, voxy_scene::LoadedScene), Box<dyn Error>> {
    let mut registry = ComponentRegistry::default();
    crate::register_components(&mut registry)?;
    let document = SceneDocument::from_json(
        r#"{"version":1,"objects":[
          {"id":"body","parent":null,"name":"body","active":true,"translation":[0.5,0.1,0.5],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{
            "game.character.v1":{"half_extents":[0.1,0.1,0.1],"speed":2.0,"gravity":-9.8,"jump_speed":3.0},
            "game.npc-destination.v1":{"origin":[0,0],"cells":[5,1],"cell_size":1.0,"floor_y":[-0.1,0.2],"max_step_height":0.02,"max_slope_tan":0.6,"min_clearance":0.4,"goal":[4.5,0.5]}
          }},
          {"id":"floor","parent":null,"name":"floor","active":true,"translation":[2.5,-0.25,0.5],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{
            "game.box.v1":{"half_extents":[2.5,0.25,0.5]}
          }}
        ]}"#,
    )?;
    let scene = document.load(&registry, 16)?;
    Ok((registry, scene))
}

#[test]
fn from_scene_rejects_stale_adopted_routes_and_refresh_removes_them() -> TestResult {
    let (mut scene, owner) = grid_scene(4, 1)?;
    let mut runtime = NavigationRuntime::new();
    let first = refresh(&mut runtime, &scene)?;
    first.apply_to_scene(&mut scene)?;
    assert!(scene.component::<NpcRoute>(owner)?.is_some());
    let _ = block(&mut scene, 1.5, 0.5)?;
    let mut budget = SupportQueryBudget::new(65_536)?;
    let mut adopted = NavigationRuntime::from_scene(&scene, |_| None, &mut budget)?;
    assert_eq!(adopted.route_count(), 1);
    assert!(adopted.fingerprint().is_none());
    let refresh = adopted.refresh(&scene, |_| None, &mut budget)?;
    assert_eq!(refresh.revision, 1);
    assert_eq!(refresh.unreachable_routes, 1);
    assert_eq!(refresh.removed_routes, 1);
    assert_eq!(refresh.route_updates.len(), 1);
    assert_eq!(refresh.route_updates[0].owner, owner);
    assert!(refresh.route_updates[0].route.is_none());
    assert_eq!(refresh.apply_to_scene(&mut scene)?, 1);
    assert!(scene.component::<NpcRoute>(owner)?.is_none());
    Ok(())
}

#[test]
fn from_scene_stale_goal_mismatch_at_old_route_end_replans() -> TestResult {
    let (mut scene, owner) = grid_scene(5, 1)?;
    scene.set_local(
        owner,
        Transform {
            translation: Vec3::new(2.5, 0.1, 0.5),
            ..Default::default()
        },
    )?;
    scene.insert_component(owner, NpcRoute::new(vec![[2.5, 0.0, 0.5]])?)?;
    let mut budget = SupportQueryBudget::new(65_536)?;
    let mut runtime = NavigationRuntime::from_scene(&scene, |_| None, &mut budget)?;
    assert_eq!(runtime.route_count(), 1);
    assert!(runtime.fingerprint().is_none());
    let refresh = runtime.refresh(&scene, |_| None, &mut budget)?;
    assert_eq!(refresh.state, NavigationRefreshState::Rebuilt);
    assert_eq!(refresh.preserved_routes, 0);
    assert_eq!(refresh.recomputed_routes, 1);
    assert_eq!(refresh.removed_routes, 0);
    assert_eq!(refresh.route_updates.len(), 1);
    assert_eq!(refresh.route_updates[0].owner, owner);
    assert!(route_matches(
        runtime.route(owner).expect("replanned route"),
        &[[2.5, 0.0, 0.5], [3.5, 0.0, 0.5], [4.5, 0.0, 0.5]]
    ));
    assert_eq!(refresh.apply_to_scene(&mut scene)?, 1);
    assert!(route_matches(
        scene.component::<NpcRoute>(owner)?.expect("scene route"),
        &[[2.5, 0.0, 0.5], [3.5, 0.0, 0.5], [4.5, 0.0, 0.5]]
    ));
    Ok(())
}

#[test]
fn from_scene_unvalidated_route_is_never_preserved_at_old_end() -> TestResult {
    let (mut scene, owner) = grid_scene(5, 1)?;
    scene.set_local(
        owner,
        Transform {
            translation: Vec3::new(4.5, 0.1, 0.5),
            ..Default::default()
        },
    )?;
    scene.insert_component(
        owner,
        NpcRoute::new(vec![
            [0.5, 0.0, 0.5],
            [1.5, 0.0, 0.5],
            [2.5, 0.0, 0.5],
            [3.5, 0.0, 0.5],
            [4.5, 0.0, 0.5],
        ])?,
    )?;
    let _ = block(&mut scene, 4.5, 0.5)?;
    let mut budget = SupportQueryBudget::new(65_536)?;
    let mut runtime = NavigationRuntime::from_scene(&scene, |_| None, &mut budget)?;
    assert_eq!(runtime.route_count(), 1);
    assert!(runtime.fingerprint().is_none());
    let refresh = runtime.refresh(&scene, |_| None, &mut budget)?;
    assert_eq!(refresh.preserved_routes, 0);
    assert_eq!(refresh.unreachable_routes, 1);
    assert_eq!(refresh.removed_routes, 1);
    assert_eq!(refresh.route_updates.len(), 1);
    assert!(refresh.route_updates[0].route.is_none());
    assert_eq!(runtime.route_count(), 0);
    Ok(())
}

#[test]
fn from_scene_owner_outside_region_is_invalid_adoption_not_error() -> TestResult {
    let (mut scene, owner) = grid_scene(5, 1)?;
    scene.set_local(
        owner,
        Transform {
            translation: Vec3::new(5.5, 0.1, 0.5),
            ..Default::default()
        },
    )?;
    scene.insert_component(owner, NpcRoute::new(vec![[4.5, 0.0, 0.5]])?)?;
    let mut budget = SupportQueryBudget::new(65_536)?;
    let mut runtime = NavigationRuntime::from_scene(&scene, |_| None, &mut budget)?;
    assert_eq!(runtime.route_count(), 1);
    assert!(runtime.fingerprint().is_none());
    let refresh = runtime.refresh(&scene, |_| None, &mut budget)?;
    assert_eq!(refresh.state, NavigationRefreshState::Rebuilt);
    assert_eq!(refresh.preserved_routes, 0);
    assert_eq!(refresh.unreachable_routes, 1);
    assert_eq!(refresh.removed_routes, 1);
    assert_eq!(refresh.route_updates.len(), 1);
    assert_eq!(refresh.route_updates[0].owner, owner);
    assert!(refresh.route_updates[0].route.is_none());
    assert_eq!(refresh.apply_to_scene(&mut scene)?, 1);
    assert!(scene.component::<NpcRoute>(owner)?.is_none());
    assert_eq!(runtime.status().rejected_refreshes, 0);
    Ok(())
}

#[test]
fn checkpoint_restore_reconstructs_runtime_and_continues_route_progress() -> TestResult {
    let (registry, mut original) = checkpoint_scene()?;
    let owner_id = ObjectId("body".into());
    let owner = original.resolve(&owner_id).expect("original owner");
    let mut runtime = NavigationRuntime::new();
    let mut budget = SupportQueryBudget::new(65_536)?;
    let initial = runtime.refresh(&original.graph, |id| original.resolve(id), &mut budget)?;
    assert_eq!(initial.revision, 1);
    assert_eq!(initial.apply_to_scene(&mut original.graph)?, 1);
    let baseline = points(runtime.route(owner).expect("initial route"));
    let mut physics = CharacterPhysics::new(&original.graph, 2, 8).with_depenetration(true);
    let mut input = player_input()?;
    for _ in 0..20 {
        physics.fixed_step(&mut original.graph, &mut input, 1.0 / 60.0)?;
    }
    let progressed = original.graph.local(owner)?.translation;
    assert!(
        progressed.x > 0.75,
        "NPC should have progressed from the start"
    );
    let saved = physics.checkpoint(&original.graph, |node| original.identity(node).cloned())?;
    let encoded = saved.to_json(1_000_000)?;
    let decoded = crate::CharacterPhysicsCheckpoint::from_json(&encoded, 1_000_000, 2)?;

    let document = original.capture(&registry)?;
    let mut resumed = document.load(&registry, 16)?;
    let restored_owner = resumed.resolve(&owner_id).expect("restored owner");
    assert!(
        resumed
            .graph
            .component::<NpcRoute>(restored_owner)?
            .is_some()
    );
    let mut restored_runtime =
        NavigationRuntime::from_scene(&resumed.graph, |id| resumed.resolve(id), &mut budget)?;
    assert_eq!(
        points(
            restored_runtime
                .route(restored_owner)
                .expect("adopted route")
        ),
        baseline
    );
    let unchanged =
        restored_runtime.refresh(&resumed.graph, |id| resumed.resolve(id), &mut budget)?;
    assert_eq!(unchanged.state, NavigationRefreshState::Unchanged);
    assert_eq!(unchanged.revision, 0);
    assert!(unchanged.route_updates.is_empty());
    let mut restored_physics = CharacterPhysics::new(&resumed.graph, 2, 8).with_depenetration(true);
    restored_physics.restore_checkpoint(&resumed.graph, &decoded, |id| resumed.resolve(id))?;

    let _ = block(&mut original.graph, 0.5, 0.5)?;
    let _ = block(&mut resumed.graph, 0.5, 0.5)?;
    let original_refresh =
        runtime.refresh(&original.graph, |id| original.resolve(id), &mut budget)?;
    let restored_refresh =
        restored_runtime.refresh(&resumed.graph, |id| resumed.resolve(id), &mut budget)?;
    assert_eq!(original_refresh.preserved_routes, 1);
    assert_eq!(restored_refresh.preserved_routes, 1);
    assert!(original_refresh.route_updates.is_empty());
    assert!(restored_refresh.route_updates.is_empty());
    assert_eq!(original_refresh.apply_to_scene(&mut original.graph)?, 0);
    assert_eq!(restored_refresh.apply_to_scene(&mut resumed.graph)?, 0);
    assert_eq!(
        points(
            restored_runtime
                .route(restored_owner)
                .expect("preserved restored route")
        ),
        baseline
    );
    for _ in 0..20 {
        physics.fixed_step(&mut original.graph, &mut input, 1.0 / 60.0)?;
        restored_physics.fixed_step(&mut resumed.graph, &mut input, 1.0 / 60.0)?;
    }
    let original_position = original.graph.local(owner)?.translation;
    let restored_position = resumed.graph.local(restored_owner)?.translation;
    assert!(
        (original_position - restored_position).length() < 1e-5,
        "restored route progress must match the uninterrupted tick stream"
    );
    assert!(restored_position.x > progressed.x);
    assert_eq!(restored_runtime.revision(), 1);
    assert_eq!(runtime.revision(), 2);
    Ok(())
}

#[test]
fn group_parameter_change_changes_fingerprint_and_replans_dynamic_routes() -> TestResult {
    let mut scene = SceneGraph::new(16);
    let floor = scene.spawn(
        None,
        Transform {
            translation: Vec3::new(1.5, -0.25, 1.0),
            ..Default::default()
        },
    )?;
    scene.insert_component(
        floor,
        BoxCollider {
            half_extents: [1.5, 0.25, 1.0],
        },
    )?;
    let ceiling = scene.spawn(
        None,
        Transform {
            translation: Vec3::new(1.5, 1.0, 0.5),
            ..Default::default()
        },
    )?;
    scene.insert_component(
        ceiling,
        BoxCollider {
            half_extents: [0.5, 0.5, 0.5],
        },
    )?;
    let owner = scene.spawn(
        None,
        Transform {
            translation: Vec3::new(0.5, 0.1, 0.5),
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
    let group_node = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        group_node,
        NavGroupElement {
            name: "low".into(),
            height: 0.4,
            max_climb_height: 0.02,
            max_slope_degrees: 30.0,
            radius: 0.0,
            ..NavGroupElement::default()
        },
    )?;
    let mut destination = grid_destination([3, 2], [2.5, 0.5]);
    destination.group = Some("low".into());
    scene.insert_component(owner, destination)?;

    let mut runtime = NavigationRuntime::new();
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.state, NavigationRefreshState::Rebuilt);
    assert_eq!(first.recomputed_routes, 1);
    let baseline = points(runtime.route(owner).expect("baseline grouped route"));
    assert!(baseline.contains(&[1.5, 0.0, 0.5]));
    let first_fingerprint = runtime.fingerprint().expect("fingerprint");

    scene
        .component_mut::<NavGroupElement>(group_node)?
        .expect("group")
        .height = 1.0;
    let replanned_refresh = refresh(&mut runtime, &scene)?;
    assert_eq!(replanned_refresh.state, NavigationRefreshState::Rebuilt);
    assert_eq!(replanned_refresh.revision, 2);
    assert_eq!(replanned_refresh.recomputed_routes, 1);
    let replanned = points(runtime.route(owner).expect("replanned grouped route"));
    assert_ne!(replanned, baseline);
    assert!(!replanned.contains(&[1.5, 0.0, 0.5]));
    assert_ne!(runtime.fingerprint(), Some(first_fingerprint));

    let mut fresh = NavigationRuntime::new();
    let _ = refresh(&mut fresh, &scene)?;
    assert_eq!(fresh.fingerprint(), runtime.fingerprint());

    scene
        .component_mut::<NavGroupElement>(group_node)?
        .expect("group")
        .height = 0.4;
    let restored_refresh = refresh(&mut runtime, &scene)?;
    assert_eq!(restored_refresh.recomputed_routes, 1);
    assert_eq!(
        points(runtime.route(owner).expect("restored grouped route")),
        baseline
    );
    assert_eq!(restored_refresh.apply_to_scene(&mut scene)?, 1);
    assert_eq!(runtime.fingerprint(), Some(first_fingerprint));
    Ok(())
}

#[test]
fn unknown_group_reference_is_rejected_and_retains_previous_state() -> TestResult {
    let (mut scene, owner) = grid_scene(2, 1)?;
    let mut runtime = NavigationRuntime::new();
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.state, NavigationRefreshState::Rebuilt);
    let fingerprint = runtime.fingerprint();
    let baseline = points(runtime.route(owner).expect("baseline"));
    scene
        .component_mut::<NpcDestination>(owner)?
        .expect("destination")
        .group = Some("ghost".into());
    let mut budget = SupportQueryBudget::new(65_536)?;
    assert!(matches!(
        runtime.refresh(&scene, |_| None, &mut budget),
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::UnknownNavGroup
        ))
    ));
    assert_eq!(runtime.fingerprint(), fingerprint);
    assert_eq!(points(runtime.route(owner).expect("retained")), baseline);
    assert!(matches!(
        NavigationRuntime::from_scene(&scene, |_| None, &mut budget),
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::UnknownNavGroup
        ))
    ));
    Ok(())
}

#[test]
fn destination_group_assignment_changes_fingerprint() -> TestResult {
    let (mut scene, owner) = grid_scene(2, 1)?;
    let mut runtime = NavigationRuntime::new();
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.state, NavigationRefreshState::Rebuilt);
    let ungrouped_fingerprint = runtime.fingerprint();

    let group_node = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        group_node,
        NavGroupElement {
            name: "guard".into(),
            height: 0.4,
            max_climb_height: 0.02,
            max_slope_degrees: 45.0,
            radius: 0.0,
            ..NavGroupElement::default()
        },
    )?;
    let with_group_component = refresh(&mut runtime, &scene)?;
    assert_eq!(with_group_component.state, NavigationRefreshState::Rebuilt);
    let group_component_fingerprint = runtime.fingerprint();
    assert_ne!(group_component_fingerprint, ungrouped_fingerprint);

    scene
        .component_mut::<NpcDestination>(owner)?
        .expect("destination")
        .group = Some("guard".into());
    let assigned = refresh(&mut runtime, &scene)?;
    assert_eq!(assigned.state, NavigationRefreshState::Rebuilt);
    assert_eq!(assigned.revision, 3);
    assert_eq!(assigned.recomputed_routes, 1);
    assert_ne!(runtime.fingerprint(), group_component_fingerprint);
    Ok(())
}

#[test]
fn navmesh_bounds_edit_changes_fingerprint_and_rejects_out_of_bounds_destination() -> TestResult {
    let mut scene = SceneGraph::new(16);
    let polygon_a = scene.spawn(None, Transform::default())?;
    scene.insert_component(polygon_a, quad(0.0, 1.0, 0.0, 1.0, 0.0))?;
    let polygon_b = scene.spawn(None, Transform::default())?;
    scene.insert_component(polygon_b, quad(1.0, 2.0, 0.0, 1.0, 0.0))?;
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
            goal: [1.5, 0.0, 0.5],
            area_filter: None,
            cost_overrides: Default::default(),
        },
    )?;
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "polygon-a" => Some(polygon_a),
        "polygon-b" => Some(polygon_b),
        _ => None,
    };
    let mut runtime = NavigationRuntime::new();
    let mut budget = SupportQueryBudget::new(65_536)?;
    let baseline = runtime.refresh(&scene, resolve, &mut budget)?;
    assert_eq!(baseline.recomputed_routes, 1);
    let first_fingerprint = runtime.fingerprint().expect("fingerprint");
    let first_route = points(runtime.route(owner).expect("baseline route"));

    let bounds = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        bounds,
        NavBoundsElement {
            min: [0.0, -1.0, 0.0],
            max: [1.5, 1.0, 1.0],
        },
    )?;
    let bounded = runtime.refresh(&scene, resolve, &mut budget)?;
    assert_eq!(bounded.state, NavigationRefreshState::Rebuilt);
    assert_ne!(runtime.fingerprint(), Some(first_fingerprint));
    assert_eq!(
        points(runtime.route(owner).expect("bounded route")),
        first_route
    );
    let bounded_fingerprint = runtime.fingerprint();

    scene
        .component_mut::<NavBoundsElement>(bounds)?
        .expect("bounds")
        .max[0] = 1.2;
    assert!(matches!(
        runtime.refresh(&scene, resolve, &mut budget),
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::OutOfBoundsNavDestination
        ))
    ));
    assert_eq!(runtime.fingerprint(), bounded_fingerprint);
    assert_eq!(
        points(runtime.route(owner).expect("retained route")),
        first_route
    );
    Ok(())
}

#[test]
fn grid_area_cost_change_changes_fingerprint_and_replans_detour() -> TestResult {
    let (mut scene, owner) = grid_scene(5, 3)?;
    let area = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        area,
        NavAreaElement {
            name: "mud".into(),
            cost: 1.0,
            min: [2.0, -1.0, 0.0],
            max: [3.0, 1.0, 1.0],
        },
    )?;
    let mut runtime = NavigationRuntime::new();
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.state, NavigationRefreshState::Rebuilt);
    assert_eq!(first.recomputed_routes, 1);
    let baseline = points(runtime.route(owner).expect("baseline route"));
    assert!(baseline.contains(&[2.5, 0.0, 0.5]));
    let first_fingerprint = runtime.fingerprint().expect("fingerprint");

    scene
        .component_mut::<NavAreaElement>(area)?
        .expect("area")
        .cost = 50.0;
    let replanned = refresh(&mut runtime, &scene)?;
    assert_eq!(replanned.state, NavigationRefreshState::Rebuilt);
    assert_eq!(replanned.revision, 2);
    assert_eq!(replanned.recomputed_routes, 1);
    assert_ne!(runtime.fingerprint(), Some(first_fingerprint));
    let updated = points(runtime.route(owner).expect("replanned route"));
    assert_ne!(updated, baseline);
    assert!(
        !updated
            .iter()
            .any(|point| point[0] == 2.5 && point[2] == 0.5)
    );
    assert_eq!(updated.last().copied(), Some([4.5, 0.0, 0.5]));
    let updated_fingerprint = runtime.fingerprint();

    scene
        .component_mut::<NavAreaElement>(area)?
        .expect("area")
        .cost = 0.0;
    let mut budget = SupportQueryBudget::new(65_536)?;
    assert!(matches!(
        runtime.refresh(&scene, |_| None, &mut budget),
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::AuthoredNavArea
        ))
    ));
    assert_eq!(runtime.fingerprint(), updated_fingerprint);
    assert_eq!(runtime.revision(), 2);
    assert_eq!(
        points(runtime.route(owner).expect("retained route")),
        updated
    );
    assert_eq!(runtime.status().rejected_refreshes, 1);
    assert!(runtime.status().last_error.is_some());
    Ok(())
}

#[test]
fn grid_area_filter_change_changes_fingerprint_and_unknown_filter_keeps_state() -> TestResult {
    let (mut scene, owner) = grid_scene(5, 3)?;
    let safe = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        safe,
        NavAreaElement {
            name: "safe".into(),
            cost: 1.0,
            min: [0.0, -1.0, 0.0],
            max: [5.0, 1.0, 3.0],
        },
    )?;
    let hazard = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        hazard,
        NavAreaElement {
            name: "hazard".into(),
            cost: 1.0,
            min: [2.0, -1.0, 0.0],
            max: [3.0, 1.0, 1.0],
        },
    )?;
    let mut runtime = NavigationRuntime::new();
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.state, NavigationRefreshState::Rebuilt);
    let direct = points(runtime.route(owner).expect("direct route"));
    assert!(direct.contains(&[2.5, 0.0, 0.5]));
    let first_fingerprint = runtime.fingerprint().expect("fingerprint");

    scene
        .component_mut::<NpcDestination>(owner)?
        .expect("destination")
        .area_filter = Some(vec!["safe".into()]);
    let filtered = refresh(&mut runtime, &scene)?;
    assert_eq!(filtered.state, NavigationRefreshState::Rebuilt);
    assert_eq!(filtered.revision, 2);
    assert_eq!(filtered.recomputed_routes, 1);
    assert_ne!(runtime.fingerprint(), Some(first_fingerprint));
    let detoured = points(runtime.route(owner).expect("filtered route"));
    assert!(
        !detoured
            .iter()
            .any(|point| point[0] == 2.5 && point[2] == 0.5)
    );
    let retained_fingerprint = runtime.fingerprint();

    scene
        .component_mut::<NpcDestination>(owner)?
        .expect("destination")
        .area_filter = Some(vec!["ghost".into()]);
    let mut budget = SupportQueryBudget::new(65_536)?;
    assert!(matches!(
        runtime.refresh(&scene, |_| None, &mut budget),
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::UnknownNavArea
        ))
    ));
    assert_eq!(runtime.fingerprint(), retained_fingerprint);
    assert_eq!(runtime.revision(), 2);
    assert_eq!(
        points(runtime.route(owner).expect("retained route")),
        detoured
    );
    assert_eq!(runtime.status().rejected_refreshes, 1);
    Ok(())
}

#[expect(
    clippy::too_many_lines,
    reason = "covers polygon area costs, filter switches and rejected excluded goals in one scene"
)]
#[test]
fn navmesh_area_cost_and_filter_changes_replan_and_reject_excluded_goal() -> TestResult {
    let mut scene = SceneGraph::new(32);
    for (x0, x1, z0, z1) in [
        (0.0, 1.0, 0.0, 1.0),
        (1.0, 2.0, 0.0, 1.0),
        (2.0, 3.0, 0.0, 1.0),
        (0.0, 1.0, 1.0, 2.0),
        (1.0, 2.0, 1.0, 2.0),
        (2.0, 3.0, 1.0, 2.0),
    ] {
        let polygon = scene.spawn(None, Transform::default())?;
        scene.insert_component(polygon, quad(x0, x1, z0, z1, 0.0))?;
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
    let hazard = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        hazard,
        NavAreaElement {
            name: "hazard".into(),
            cost: 1.0,
            min: [1.0, -1.0, 0.0],
            max: [2.0, 1.0, 1.0],
        },
    )?;
    let mut runtime = NavigationRuntime::new();
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.state, NavigationRefreshState::Rebuilt);
    assert_eq!(first.recomputed_routes, 1);
    let direct = points(runtime.route(owner).expect("direct route"));
    assert_eq!(direct.len(), 4);
    let first_fingerprint = runtime.fingerprint().expect("fingerprint");

    scene
        .component_mut::<NavAreaElement>(hazard)?
        .expect("area")
        .cost = 50.0;
    let replanned = refresh(&mut runtime, &scene)?;
    assert_eq!(replanned.state, NavigationRefreshState::Rebuilt);
    assert_eq!(replanned.revision, 2);
    assert_eq!(replanned.recomputed_routes, 1);
    assert_ne!(runtime.fingerprint(), Some(first_fingerprint));
    let detour = points(runtime.route(owner).expect("detour route"));
    assert_eq!(detour.len(), 6);
    assert!(detour.contains(&[0.5, 0.0, 1.0]));
    assert!(!detour.contains(&[1.5, 0.0, 0.5]));
    let detour_fingerprint = runtime.fingerprint();

    let safe = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        safe,
        NavAreaElement {
            name: "safe".into(),
            cost: 1.0,
            min: [0.0, -1.0, 0.0],
            max: [3.0, 1.0, 2.0],
        },
    )?;
    scene
        .component_mut::<NpcNavMeshDestination>(owner)?
        .expect("destination")
        .area_filter = Some(vec!["safe".into()]);
    let filtered = refresh(&mut runtime, &scene)?;
    assert_eq!(filtered.state, NavigationRefreshState::Rebuilt);
    assert_eq!(filtered.revision, 3);
    assert_eq!(filtered.recomputed_routes, 1);
    assert_ne!(runtime.fingerprint(), detour_fingerprint);
    let filtered_route = points(runtime.route(owner).expect("filtered route"));
    assert_eq!(filtered_route.len(), 6);
    assert!(!filtered_route.contains(&[1.5, 0.0, 0.5]));
    let filtered_fingerprint = runtime.fingerprint();

    scene
        .component_mut::<NpcNavMeshDestination>(owner)?
        .expect("destination")
        .area_filter = Some(vec!["ghost".into()]);
    let mut budget = SupportQueryBudget::new(65_536)?;
    assert!(matches!(
        runtime.refresh(&scene, |_| None, &mut budget),
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::UnknownNavArea
        ))
    ));
    assert_eq!(runtime.fingerprint(), filtered_fingerprint);
    assert_eq!(
        points(runtime.route(owner).expect("retained route")),
        filtered_route
    );

    scene
        .component_mut::<NpcNavMeshDestination>(owner)?
        .expect("destination")
        .goal = [1.5, 0.0, 0.5];
    scene
        .component_mut::<NpcNavMeshDestination>(owner)?
        .expect("destination")
        .area_filter = Some(vec!["safe".into()]);
    assert!(matches!(
        runtime.refresh(&scene, |_| None, &mut budget),
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::ExcludedNavDestination
        ))
    ));
    assert_eq!(runtime.fingerprint(), filtered_fingerprint);
    assert_eq!(
        points(runtime.route(owner).expect("retained route")),
        filtered_route
    );
    Ok(())
}

#[test]
fn agent_movement_parameters_do_not_change_fingerprint_or_replan() -> TestResult {
    let (mut scene, owner) = grid_scene(4, 1)?;
    scene.insert_component(owner, crate::navigation::NavAgentElement::default())?;
    let mut runtime = NavigationRuntime::new();
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.state, NavigationRefreshState::Rebuilt);
    let fingerprint = runtime.fingerprint().expect("fingerprint");
    let route = points(runtime.route(owner).expect("route"));
    let revision = runtime.revision();

    let agent = scene
        .component_mut::<crate::navigation::NavAgentElement>(owner)?
        .expect("agent");
    agent.speed = 12.0;
    agent.acceleration = 32.0;
    agent.angular_speed = 720.0;
    agent.stopping_distance = 2.5;
    agent.avoidance_priority = 3;
    agent.avoidance_radius = 1.5;
    agent.avoidance_mode = crate::navigation::NavAvoidanceMode::VelocityObstacle;
    agent.avoidance_time_horizon = 7.5;
    agent.avoidance_strength = 0.35;
    agent.neighbor_distance = 12.0;
    let second = refresh(&mut runtime, &scene)?;
    assert_eq!(second.state, NavigationRefreshState::Unchanged);
    assert_eq!(runtime.fingerprint(), Some(fingerprint));
    assert_eq!(runtime.revision(), revision);
    assert_eq!(points(runtime.route(owner).expect("route")), route);
    Ok(())
}

#[test]
fn auto_repath_false_freezes_route_and_cursor_until_reenabled() -> TestResult {
    let (mut scene, owner) = grid_scene(5, 3)?;
    scene.insert_component(
        owner,
        crate::navigation::NavAgentElement {
            auto_repath: false,
            ..Default::default()
        },
    )?;
    let mut runtime = NavigationRuntime::new();
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.state, NavigationRefreshState::Rebuilt);
    assert_eq!(first.recomputed_routes, 1, "initial route is still created");
    let baseline = points(runtime.route(owner).expect("initial route"));
    assert_eq!(first.apply_to_scene(&mut scene)?, 1);
    let baseline_fingerprint = runtime.fingerprint().expect("fingerprint");

    let obstacle = block(&mut scene, 2.5, 0.5)?;
    let blocked = refresh(&mut runtime, &scene)?;
    assert_eq!(blocked.state, NavigationRefreshState::Rebuilt);
    assert_eq!(blocked.revision, 2);
    assert_ne!(runtime.fingerprint(), Some(baseline_fingerprint));
    assert_eq!(blocked.frozen_routes, 1);
    assert_eq!(blocked.preserved_routes, 1);
    assert_eq!(blocked.recomputed_routes, 0);
    assert_eq!(blocked.unreachable_routes, 0);
    assert!(blocked.route_updates.is_empty());
    assert_eq!(
        points(runtime.route(owner).expect("frozen route")),
        baseline
    );
    assert_eq!(blocked.apply_to_scene(&mut scene)?, 0);

    scene.set_local(
        obstacle,
        Transform {
            translation: Vec3::new(1.5, 1.0, 0.5),
            ..Default::default()
        },
    )?;
    let moved = refresh(&mut runtime, &scene)?;
    assert_eq!(moved.revision, 3);
    assert_eq!(moved.frozen_routes, 1);
    assert_eq!(moved.recomputed_routes, 0);
    assert_eq!(
        points(runtime.route(owner).expect("still frozen route")),
        baseline
    );
    assert_eq!(runtime.status().frozen_routes, 1);

    scene
        .component_mut::<crate::navigation::NavAgentElement>(owner)?
        .expect("agent")
        .auto_repath = true;
    let enabled = refresh(&mut runtime, &scene)?;
    assert_eq!(enabled.state, NavigationRefreshState::Rebuilt);
    assert_eq!(enabled.revision, 4);
    assert_eq!(enabled.frozen_routes, 0);
    assert_eq!(enabled.recomputed_routes, 1);
    assert_eq!(enabled.route_updates.len(), 1);
    assert_ne!(
        points(runtime.route(owner).expect("replanned route")),
        baseline
    );
    assert_eq!(runtime.status().frozen_routes, 0);
    Ok(())
}

#[test]
fn from_scene_adopts_destination_matching_frozen_route_after_obstacle_change() -> TestResult {
    let (mut scene, owner) = grid_scene(5, 3)?;
    scene.insert_component(
        owner,
        crate::navigation::NavAgentElement {
            auto_repath: false,
            ..Default::default()
        },
    )?;
    let mut runtime = NavigationRuntime::new();
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.apply_to_scene(&mut scene)?, 1);
    let baseline = points(runtime.route(owner).expect("baseline route"));
    let _ = block(&mut scene, 2.5, 0.5)?;

    let mut budget = SupportQueryBudget::new(65_536)?;
    let mut adopted = NavigationRuntime::from_scene(&scene, |_| None, &mut budget)?;
    assert_eq!(adopted.route_count(), 1);
    assert!(
        adopted.fingerprint().is_some(),
        "a frozen destination-matching adoption is complete"
    );
    assert_eq!(
        points(adopted.route(owner).expect("adopted route")),
        baseline
    );
    let unchanged = adopted.refresh(&scene, |_| None, &mut budget)?;
    assert_eq!(unchanged.state, NavigationRefreshState::Unchanged);
    assert_eq!(points(adopted.route(owner).expect("kept route")), baseline);

    scene
        .component_mut::<crate::navigation::NavAgentElement>(owner)?
        .expect("agent")
        .auto_repath = true;
    let mut ungated = NavigationRuntime::from_scene(&scene, |_| None, &mut budget)?;
    assert!(ungated.fingerprint().is_none());
    let replanned = ungated.refresh(&scene, |_| None, &mut budget)?;
    assert_eq!(replanned.recomputed_routes, 1);
    assert_ne!(
        points(ungated.route(owner).expect("replanned route")),
        baseline
    );
    Ok(())
}

#[test]
fn auto_repath_false_still_replans_an_explicit_destination_change() -> TestResult {
    let (mut scene, owner) = grid_scene(5, 3)?;
    scene.insert_component(
        owner,
        crate::navigation::NavAgentElement {
            auto_repath: false,
            ..Default::default()
        },
    )?;
    let mut runtime = NavigationRuntime::new();
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.apply_to_scene(&mut scene)?, 1);
    let baseline = points(runtime.route(owner).expect("baseline route"));
    let _ = block(&mut scene, 2.5, 0.5)?;
    let frozen = refresh(&mut runtime, &scene)?;
    assert_eq!(frozen.frozen_routes, 1);
    assert_eq!(
        points(runtime.route(owner).expect("frozen route")),
        baseline
    );

    scene
        .component_mut::<NpcDestination>(owner)?
        .expect("destination")
        .goal = [4.5, 2.5];
    let changed = refresh(&mut runtime, &scene)?;
    assert_eq!(changed.state, NavigationRefreshState::Rebuilt);
    assert_eq!(changed.frozen_routes, 0);
    assert_eq!(changed.recomputed_routes, 1);
    assert_eq!(
        runtime
            .route(owner)
            .expect("replanned route")
            .waypoints
            .last(),
        Some(&[4.5, 0.0, 2.5])
    );
    assert_ne!(
        points(runtime.route(owner).expect("replanned route")),
        baseline
    );
    Ok(())
}

#[test]
fn group_build_settings_and_link_fields_change_fingerprint() -> TestResult {
    let (mut scene, owner) = grid_scene(3, 1)?;
    let group_node = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        group_node,
        NavGroupElement {
            name: "guard".into(),
            height: 0.4,
            max_climb_height: 0.02,
            max_slope_degrees: 45.0,
            radius: 0.0,
            ..NavGroupElement::default()
        },
    )?;
    let area_node = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        area_node,
        NavAreaElement {
            name: "road".into(),
            cost: 1.0,
            min: [10.0, -1.0, 10.0],
            max: [11.0, 1.0, 11.0],
        },
    )?;
    let link = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        link,
        NavLinkElement {
            from: [0.5, 0.0, 0.5],
            to: [2.5, 0.0, 0.5],
            cost: 2.0,
            bidirectional: true,
            ..NavLinkElement::default()
        },
    )?;
    scene
        .component_mut::<NpcDestination>(owner)?
        .expect("destination")
        .group = Some("guard".into());
    let mut runtime = NavigationRuntime::new();
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.state, NavigationRefreshState::Rebuilt);
    let mut fingerprint = runtime.fingerprint().expect("fingerprint");

    for index in 0..9 {
        {
            let group = scene
                .component_mut::<NavGroupElement>(group_node)?
                .expect("group");
            match index {
                0 => group.ledge_drop_height = 0.5,
                1 => group.max_jump_across_distance = 2.0,
                2 => group.min_region_area = 0.5,
                3 => group.override_voxel_size = true,
                4 => group.voxel_size = 0.25,
                5 => group.override_tile_size = true,
                6 => group.tile_size = 128,
                7 => group.max_job_workers = 4,
                _ => group.build_height_mesh = true,
            }
        }
        let _ = refresh(&mut runtime, &scene)?;
        let next = runtime.fingerprint().expect("fingerprint");
        assert_ne!(
            next, fingerprint,
            "group build-setting index {index} must change the fingerprint"
        );
        fingerprint = next;
    }
    for (index, field) in ["width", "area", "agent_group"].into_iter().enumerate() {
        {
            let link = scene.component_mut::<NavLinkElement>(link)?.expect("link");
            match index {
                0 => link.width = 1.0,
                1 => link.area = Some("road".into()),
                _ => link.agent_group = Some("guard".into()),
            }
        }
        let _ = refresh(&mut runtime, &scene)?;
        let next = runtime.fingerprint().expect("fingerprint");
        assert_ne!(
            next, fingerprint,
            "link field {field} must change the fingerprint"
        );
        fingerprint = next;
    }
    Ok(())
}
