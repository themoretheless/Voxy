//! Integration tests for the `NavigationRuntime` auto-bake opt-in.
//!
//! Covers `from_scene_with_bake`, the builder/setter APIs, baked routing in a
//! flat room / corridor / around obstacles, agent radius, authored-geometry
//! ignore rules, fingerprint rebuild triggers, error atomicity, status and a
//! follower gameplay pass over runtime-produced baked routes.

use super::*;
use crate::navigation::{
    NavGroupElement, NavLinkElement, NavMeshBakeElement, NavObstacleElement, NavPolygonElement,
    NavigationFollower, SceneNavigationSettings, prepare_npc_routes_with_resolver,
};
use crate::{CharacterPhysics, player_input};
use glam::{DVec2, Vec3};
use std::error::Error;
use voxy_scene::{ObjectId, Transform};

type TestResult = Result<(), Box<dyn Error>>;

/// Top of every test floor: owners stand at this Y so their translation lies
/// exactly on the baked polygon plane (navmesh endpoints require that).
const FLOOR_TOP: f32 = 0.1;

fn navigation(width: usize, depth: usize) -> SceneNavigationSettings {
    SceneNavigationSettings {
        origin: DVec2::ZERO,
        width,
        depth,
        cell_size: 1.0,
        floor_y: [-0.1, 0.2],
        max_step_height: 0.05,
        max_slope_tan: 0.6,
        min_clearance: 0.4,
    }
}

fn bake_settings(width: usize, depth: usize) -> NavMeshBakeSettings {
    NavMeshBakeSettings::new(navigation(width, depth))
}

fn spawn_box(
    scene: &mut SceneGraph,
    centre: [f32; 3],
    half: [f32; 3],
) -> Result<NodeId, Box<dyn Error>> {
    let node = scene.spawn(
        None,
        Transform {
            translation: Vec3::from_array(centre),
            ..Default::default()
        },
    )?;
    scene.insert_component(node, crate::BoxCollider { half_extents: half })?;
    Ok(node)
}

/// Floor box whose top sits at `FLOOR_TOP`.
fn spawn_floor(
    scene: &mut SceneGraph,
    min_x: f32,
    max_x: f32,
    min_z: f32,
    max_z: f32,
) -> Result<NodeId, Box<dyn Error>> {
    spawn_box(
        scene,
        [
            (min_x + max_x) * 0.5,
            FLOOR_TOP - 0.25,
            (min_z + max_z) * 0.5,
        ],
        [(max_x - min_x) * 0.5, 0.25, (max_z - min_z) * 0.5],
    )
}

/// Spawns a floor covering inclusive cell ranges `x0..=x1`, `z0..=z1`.
fn spawn_floor_cells(
    scene: &mut SceneGraph,
    x0: usize,
    x1: usize,
    z0: usize,
    z1: usize,
    cell_size: f32,
) -> Result<NodeId, Box<dyn Error>> {
    spawn_floor(
        scene,
        x0 as f32 * cell_size,
        (x1 + 1) as f32 * cell_size,
        z0 as f32 * cell_size,
        (z1 + 1) as f32 * cell_size,
    )
}

fn spawn_owner(scene: &mut SceneGraph, translation: [f32; 3]) -> Result<NodeId, Box<dyn Error>> {
    let node = scene.spawn(
        None,
        Transform {
            translation: Vec3::from_array(translation),
            ..Default::default()
        },
    )?;
    scene.insert_component(
        node,
        CharacterBody {
            half_extents: [0.1; 3],
            speed: 3.0,
            ..Default::default()
        },
    )?;
    Ok(node)
}

fn spawn_navmesh_owner(
    scene: &mut SceneGraph,
    translation: [f32; 3],
    goal: [f32; 3],
) -> Result<NodeId, Box<dyn Error>> {
    let node = spawn_owner(scene, translation)?;
    scene.insert_component(
        node,
        NpcNavMeshDestination {
            goal,
            area_filter: None,
            cost_overrides: Default::default(),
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

fn route_points(runtime: &NavigationRuntime, owner: NodeId) -> Vec<[f64; 3]> {
    runtime
        .route(owner)
        .expect("runtime route")
        .waypoints
        .clone()
}

/// Baked waypoints use the sampled f32 floor elevation, so compare with a
/// small tolerance instead of raw f64 bit equality.
fn assert_waypoint(actual: Option<&[f64; 3]>, expected: [f64; 3]) {
    let actual = actual.expect("waypoint");
    for axis in 0..3 {
        assert!(
            (actual[axis] - expected[axis]).abs() < 1e-5,
            "axis {axis}: {actual:?} != {expected:?}"
        );
    }
}

#[test]
fn from_scene_with_bake_routes_flat_room_and_reports_baked_status() -> TestResult {
    let mut scene = SceneGraph::new(32);
    spawn_floor(&mut scene, 0.0, 10.0, 0.0, 4.0)?;
    let owner = spawn_navmesh_owner(&mut scene, [1.5, FLOOR_TOP, 1.5], [8.5, FLOOR_TOP, 1.5])?;
    let settings = bake_settings(10, 4);
    let mut budget = SupportQueryBudget::new(65_536)?;
    let mut runtime =
        NavigationRuntime::from_scene_with_bake(&scene, |_| None, &mut budget, settings, None)?;
    assert_eq!(runtime.bake_settings(), Some(settings));
    assert_eq!(runtime.bake_group(), None);
    assert!(runtime.navmesh_is_baked());
    assert!(runtime.status().has_navmesh);
    assert!(runtime.status().navmesh_is_baked);
    let metadata = runtime.bake_metadata().expect("bake metadata");
    assert_eq!(metadata.agent_radius, 0.5);
    assert_eq!(metadata.agent_height, 2.0);
    assert_eq!(metadata.walkable_cells, 40);
    assert_eq!(metadata.polygon_count, 1);
    assert!(runtime.fingerprint().is_none(), "no adopted route yet");
    assert_eq!(runtime.route_count(), 0);

    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.state, NavigationRefreshState::Rebuilt);
    assert_eq!(first.revision, 1);
    assert_eq!(first.recomputed_routes, 1);
    assert_eq!(first.route_count, 1);
    let route = runtime.route(owner).expect("baked route");
    assert_waypoint(route.waypoints.first(), [1.5, f64::from(FLOOR_TOP), 1.5]);
    assert_waypoint(route.waypoints.last(), [8.5, f64::from(FLOOR_TOP), 1.5]);
    assert_eq!(
        route.waypoints.len(),
        2,
        "single baked rectangle routes straight"
    );
    let status = runtime.status();
    assert!(status.has_navmesh && status.navmesh_is_baked);
    assert_eq!(
        status.bake_metadata.as_ref().map(|m| m.walkable_cells),
        Some(40)
    );
    assert!(runtime.fingerprint().is_some());
    let unchanged = refresh(&mut runtime, &scene)?;
    assert_eq!(unchanged.state, NavigationRefreshState::Unchanged);
    assert_eq!(unchanged.revision, 1);
    Ok(())
}

#[test]
fn bake_routes_through_corridor_and_around_static_wall() -> TestResult {
    let mut scene = SceneGraph::new(64);
    spawn_floor_cells(&mut scene, 1, 12, 1, 10, 1.0)?;
    // Wall across the room; only the rows outside z=4..8 stay walkable.
    spawn_box(&mut scene, [6.0, 0.6, 6.0], [1.0, 0.5, 2.0])?;
    let owner = spawn_navmesh_owner(&mut scene, [2.5, FLOOR_TOP, 2.5], [10.5, FLOOR_TOP, 9.5])?;
    let mut runtime = NavigationRuntime::new().with_bake_settings(bake_settings(14, 12));
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.state, NavigationRefreshState::Rebuilt);
    assert_eq!(first.recomputed_routes, 1);
    let route = runtime.route(owner).expect("corridor route");
    assert!(
        route.waypoints.len() > 2,
        "wall forces a detour: {:?}",
        route.waypoints
    );
    assert_waypoint(route.waypoints.first(), [2.5, f64::from(FLOOR_TOP), 2.5]);
    assert_waypoint(route.waypoints.last(), [10.5, f64::from(FLOOR_TOP), 9.5]);
    for point in &route.waypoints {
        assert!(
            !(point[0] > 5.0 && point[0] < 7.0 && point[2] > 4.0 && point[2] < 8.0),
            "route clipped the wall: {point:?}"
        );
    }
    let metadata = runtime.bake_metadata().expect("bake metadata");
    assert!(metadata.polygon_count > 1);
    assert_eq!(metadata.agent_radius, 0.5);
    Ok(())
}

#[test]
fn agent_radius_change_rebuilds_and_can_close_the_gap() -> TestResult {
    // 0.5 m cells: a 2 m gap is enough for a 0.5 m radius but closes for 1.0 m.
    let mut scene = SceneGraph::new(64);
    spawn_floor_cells(&mut scene, 1, 13, 1, 11, 0.5)?;
    spawn_box(&mut scene, [1.75, 0.6, 3.25], [1.25, 0.5, 0.25])?;
    spawn_box(&mut scene, [6.0, 0.6, 3.25], [1.0, 0.5, 0.25])?;
    let owner = spawn_navmesh_owner(&mut scene, [3.75, FLOOR_TOP, 1.75], [3.75, FLOOR_TOP, 4.75])?;
    let mut region = navigation(15, 13);
    region.cell_size = 0.5;
    let narrow = NavMeshBakeSettings::new(region);
    let mut runtime = NavigationRuntime::new().with_bake_settings(narrow);
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.recomputed_routes, 1);
    let narrow_fingerprint = runtime.fingerprint().expect("narrow fingerprint");
    let narrow_cells = runtime
        .bake_metadata()
        .expect("bake metadata")
        .walkable_cells;
    let narrow_route = route_points(&runtime, owner);
    assert!(
        narrow_route
            .iter()
            .any(|point| point[2] >= 3.0 && point[2] <= 4.0 && point[0] > 3.5 && point[0] < 4.5),
        "narrow route must pass through the gap: {narrow_route:?}"
    );

    let wide = NavMeshBakeSettings {
        agent_radius: 1.0,
        ..narrow
    };
    runtime.set_bake_settings(Some(wide));
    let closed = refresh(&mut runtime, &scene)?;
    assert_eq!(closed.state, NavigationRefreshState::Rebuilt);
    assert_eq!(closed.revision, 2);
    assert_eq!(closed.unreachable_routes, 1);
    assert_eq!(closed.removed_routes, 1);
    assert_eq!(closed.route_count, 0);
    assert!(runtime.route(owner).is_none());
    assert_ne!(runtime.fingerprint(), Some(narrow_fingerprint));
    assert_eq!(runtime.bake_metadata().expect("metadata").agent_radius, 1.0);
    assert!(runtime.bake_metadata().expect("metadata").walkable_cells < narrow_cells);

    runtime.set_bake_settings(Some(narrow));
    let reopened = refresh(&mut runtime, &scene)?;
    assert_eq!(reopened.state, NavigationRefreshState::Rebuilt);
    assert_eq!(reopened.revision, 3);
    assert_eq!(reopened.recomputed_routes, 1);
    assert_eq!(runtime.fingerprint(), Some(narrow_fingerprint));
    assert_eq!(route_points(&runtime, owner), narrow_route);
    Ok(())
}

fn authored_mesh_scene() -> Result<(SceneGraph, NodeId, NodeId, NodeId), Box<dyn Error>> {
    let mut scene = SceneGraph::new(32);
    // The baked collider floor only covers x=0..4: x=8.5 is unreachable when
    // baked, but the authored polygons + link below route there in legacy mode.
    spawn_floor(&mut scene, 0.0, 4.0, 0.0, 4.0)?;
    let polygon_a = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        polygon_a,
        NavPolygonElement {
            vertices: vec![
                [0.0, FLOOR_TOP, 0.0],
                [4.0, FLOOR_TOP, 0.0],
                [4.0, FLOOR_TOP, 4.0],
                [0.0, FLOOR_TOP, 4.0],
            ],
        },
    )?;
    let polygon_b = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        polygon_b,
        NavPolygonElement {
            vertices: vec![
                [6.0, FLOOR_TOP, 0.0],
                [10.0, FLOOR_TOP, 0.0],
                [10.0, FLOOR_TOP, 4.0],
                [6.0, FLOOR_TOP, 4.0],
            ],
        },
    )?;
    let link = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        link,
        NavMeshLinkElement {
            from: ObjectId("poly-a".into()),
            to: ObjectId("poly-b".into()),
            midpoint: [5.0, FLOOR_TOP, 2.0],
            cost: 1.0,
            bidirectional: true,
        },
    )?;
    let owner = spawn_navmesh_owner(&mut scene, [1.5, FLOOR_TOP, 1.5], [8.5, FLOOR_TOP, 2.0])?;
    Ok((scene, owner, polygon_a, polygon_b))
}

#[test]
fn authored_polygons_and_links_are_ignored_while_baked() -> TestResult {
    let (mut scene, owner, _polygon_a, polygon_b) = authored_mesh_scene()?;
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "poly-a" => Some(_polygon_a),
        "poly-b" => Some(polygon_b),
        _ => None,
    };
    let mut budget = SupportQueryBudget::new(65_536)?;
    let mut runtime = NavigationRuntime::from_scene_with_bake(
        &scene,
        resolve,
        &mut budget,
        bake_settings(10, 4),
        None,
    )?;
    let first = runtime.refresh(&scene, resolve, &mut budget)?;
    assert_eq!(first.state, NavigationRefreshState::Rebuilt);
    assert_eq!(first.unreachable_routes, 1);
    assert_eq!(first.route_count, 0);
    assert!(runtime.route(owner).is_none(), "baked floor ends at x=4");
    assert!(runtime.navmesh_is_baked());
    let baked_fingerprint = runtime.fingerprint().expect("fingerprint");
    let revision = runtime.revision();
    assert_eq!(revision, 1);

    // Valid edits to authoring-only geometry are invisible to the baked digest.
    scene.insert_component(
        polygon_b,
        NavPolygonElement {
            vertices: vec![
                [5.5, FLOOR_TOP, 0.0],
                [10.0, FLOOR_TOP, 0.0],
                [10.0, FLOOR_TOP, 4.0],
                [5.5, FLOOR_TOP, 4.0],
            ],
        },
    )?;
    let ignored = runtime.refresh(&scene, resolve, &mut budget)?;
    assert_eq!(ignored.state, NavigationRefreshState::Unchanged);
    assert_eq!(runtime.revision(), revision);
    assert_eq!(runtime.fingerprint(), Some(baked_fingerprint));

    // Disabling bake restores the legacy authored mesh and its link route.
    runtime.set_bake_settings(None);
    let legacy = runtime.refresh(&scene, resolve, &mut budget)?;
    assert_eq!(legacy.state, NavigationRefreshState::Rebuilt);
    assert_eq!(legacy.recomputed_routes, 1);
    assert_eq!(legacy.route_count, 1);
    assert!(!runtime.navmesh_is_baked());
    assert!(runtime.bake_metadata().is_none());
    let route = runtime
        .route(owner)
        .expect("legacy route via authored link");
    assert_eq!(
        route.waypoints,
        vec![
            [1.5, f64::from(FLOOR_TOP), 1.5],
            [5.0, f64::from(FLOOR_TOP), 2.0],
            [8.5, f64::from(FLOOR_TOP), 2.0]
        ]
    );
    Ok(())
}

#[test]
fn geometry_change_rebakes_updates_route_and_preserves_a_valid_suffix() -> TestResult {
    let mut scene = SceneGraph::new(64);
    spawn_floor(&mut scene, 0.0, 12.0, 0.0, 6.0)?;
    let owner = spawn_navmesh_owner(&mut scene, [1.5, FLOOR_TOP, 2.5], [10.5, FLOOR_TOP, 2.5])?;
    let mut runtime = NavigationRuntime::new().with_bake_settings(bake_settings(12, 6));
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.recomputed_routes, 1);
    let direct = route_points(&runtime, owner);
    assert_eq!(direct.len(), 2, "flat room routes straight: {direct:?}");

    // An authored navigation obstacle blocks the direct row; the mesh re-bakes
    // and the route is recomputed around it.
    let obstacle = scene.spawn(
        None,
        Transform {
            translation: Vec3::new(6.0, 0.6, 2.5),
            ..Default::default()
        },
    )?;
    scene.insert_component(
        obstacle,
        NavObstacleElement::Box {
            half_extents: [0.8, 1.0, 1.2],
        },
    )?;
    let blocked = refresh(&mut runtime, &scene)?;
    assert_eq!(blocked.state, NavigationRefreshState::Rebuilt);
    assert_eq!(blocked.recomputed_routes, 1);
    assert_eq!(blocked.preserved_routes, 0);
    let detour = route_points(&runtime, owner);
    assert_ne!(detour, direct);
    assert!(detour.len() > 2);
    assert_eq!(detour.first(), direct.first());
    assert_eq!(detour.last(), direct.last());
    for point in &detour {
        assert!(
            !(point[0] > 5.0 && point[0] < 7.0 && point[2] > 1.0 && point[2] < 4.0),
            "detour clipped the obstacle: {point:?}"
        );
    }
    let detour_fingerprint = runtime.fingerprint().expect("fingerprint");
    assert_eq!(blocked.revision, 2);

    // Moving the obstacle far outside the sampled room changes the fingerprint
    // (re-bake happens), restores the direct route and recomputes it.
    scene.set_local(
        obstacle,
        Transform {
            translation: Vec3::new(50.0, 0.6, 50.0),
            ..Default::default()
        },
    )?;
    let cleared = refresh(&mut runtime, &scene)?;
    assert_eq!(cleared.state, NavigationRefreshState::Rebuilt);
    assert_eq!(cleared.recomputed_routes, 1);
    assert_eq!(route_points(&runtime, owner), direct);
    assert_ne!(runtime.fingerprint(), Some(detour_fingerprint));

    // Adding an irrelevant static collider outside the sampled region also
    // re-bakes (new fingerprint) but the valid route suffix is kept.
    let before_irrelevant = runtime.fingerprint();
    spawn_box(&mut scene, [40.0, 0.6, 40.0], [0.5, 0.5, 0.5])?;
    let kept = refresh(&mut runtime, &scene)?;
    assert_eq!(kept.state, NavigationRefreshState::Rebuilt);
    assert_eq!(kept.preserved_routes, 1);
    assert_eq!(kept.recomputed_routes, 0);
    assert!(kept.route_updates.is_empty());
    assert_ne!(runtime.fingerprint(), before_irrelevant);
    assert_eq!(route_points(&runtime, owner), direct);
    Ok(())
}

#[test]
fn bake_settings_changes_are_part_of_the_fingerprint() -> TestResult {
    let mut scene = SceneGraph::new(64);
    spawn_floor(&mut scene, 0.0, 12.0, 0.0, 6.0)?;
    let owner = spawn_navmesh_owner(&mut scene, [1.5, FLOOR_TOP, 2.5], [10.5, FLOOR_TOP, 2.5])?;
    let base = bake_settings(12, 6);
    let mut runtime = NavigationRuntime::new().with_bake_settings(base);
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.recomputed_routes, 1);
    let mut previous = runtime.fingerprint().expect("fingerprint");

    let mut mutations: Vec<(&str, NavMeshBakeSettings)> = Vec::new();
    let mut next = base;
    next.agent_radius = 0.6;
    mutations.push(("agent_radius", next));
    next.agent_height = 1.5;
    mutations.push(("agent_height", next));
    next.max_polygons = 100;
    mutations.push(("max_polygons", next));
    next.navigation.width = 13;
    mutations.push(("navigation.width", next));
    next.navigation.depth = 7;
    mutations.push(("navigation.depth", next));
    next.navigation.origin = DVec2::new(0.25, 0.0);
    mutations.push(("navigation.origin", next));
    next.navigation.floor_y = [-0.1, 0.25];
    mutations.push(("navigation.floor_y", next));
    next.navigation.max_step_height = 0.2;
    mutations.push(("navigation.max_step_height", next));
    next.navigation.max_slope_tan = 0.8;
    mutations.push(("navigation.max_slope_tan", next));
    next.navigation.min_clearance = 0.5;
    mutations.push(("navigation.min_clearance", next));
    next.navigation.cell_size = 0.5;
    mutations.push(("navigation.cell_size", next));
    for (field, changed) in mutations {
        runtime.set_bake_settings(Some(changed));
        let rebuilt = refresh(&mut runtime, &scene)?;
        assert_eq!(
            rebuilt.state,
            NavigationRefreshState::Rebuilt,
            "{field} must trigger a rebuild"
        );
        let fingerprint = runtime.fingerprint().expect("fingerprint");
        assert_ne!(fingerprint, previous, "{field} must change the fingerprint");
        previous = fingerprint;
        assert_eq!(runtime.bake_settings(), Some(changed));
    }

    let revision = runtime.revision();
    runtime.invalidate();
    let invalidated = refresh(&mut runtime, &scene)?;
    assert_eq!(invalidated.state, NavigationRefreshState::Rebuilt);
    assert_eq!(invalidated.revision, revision + 1);
    // Invalidation forces the rebuild but the content digest is unchanged.
    assert_eq!(runtime.fingerprint(), Some(previous));
    // The recomputed digest is deterministic for the same scene.
    let recomputed = runtime.fingerprint();
    let second = refresh(&mut runtime, &scene)?;
    assert_eq!(second.state, NavigationRefreshState::Unchanged);
    assert_eq!(runtime.fingerprint(), recomputed);
    // A grid route still coexists with the baked navmesh route.
    assert!(runtime.route(owner).is_some() || runtime.status().unreachable_routes > 0);
    Ok(())
}

#[test]
fn bake_group_profile_is_used_and_group_changes_rebuild() -> TestResult {
    let mut scene = SceneGraph::new(64);
    spawn_floor(&mut scene, 0.0, 12.0, 0.0, 6.0)?;
    let guard = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        guard,
        NavGroupElement {
            name: "guard".into(),
            height: 1.8,
            max_climb_height: 0.3,
            max_slope_degrees: 45.0,
            radius: 0.4,
            ..NavGroupElement::default()
        },
    )?;
    let _owner = spawn_navmesh_owner(&mut scene, [1.5, FLOOR_TOP, 2.5], [10.5, FLOOR_TOP, 2.5])?;
    let settings = bake_settings(12, 6);
    let mut runtime = NavigationRuntime::new().with_bake_settings(settings);
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.recomputed_routes, 1);
    let plain_fingerprint = runtime.fingerprint().expect("fingerprint");
    assert_eq!(runtime.bake_group(), None);
    assert_eq!(runtime.bake_metadata().expect("metadata").agent_group, None);

    runtime.set_bake_group(Some("guard".into()));
    let grouped = refresh(&mut runtime, &scene)?;
    assert_eq!(grouped.state, NavigationRefreshState::Rebuilt);
    assert_eq!(runtime.bake_group(), Some("guard"));
    let metadata = runtime.bake_metadata().expect("grouped metadata");
    assert_eq!(metadata.agent_group.as_deref(), Some("guard"));
    assert_eq!(metadata.agent_radius, 0.4);
    assert_eq!(metadata.agent_height, 1.8);
    assert_eq!(metadata.navigation.max_step_height, 0.3);
    assert_ne!(runtime.fingerprint(), Some(plain_fingerprint));
    let grouped_fingerprint = runtime.fingerprint();
    let grouped_revision = runtime.revision();

    runtime.set_bake_group(Some("missing".into()));
    let missing = refresh(&mut runtime, &scene);
    assert!(matches!(
        missing,
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::UnknownNavGroup
        ))
    ));
    assert_eq!(runtime.revision(), grouped_revision);
    assert_eq!(runtime.fingerprint(), grouped_fingerprint);
    assert_eq!(
        runtime
            .bake_metadata()
            .expect("metadata")
            .agent_group
            .as_deref(),
        Some("guard")
    );
    assert!(runtime.status().last_error.is_some());

    runtime.set_bake_group(Some("guard".into()));
    let restored = refresh(&mut runtime, &scene)?;
    assert_eq!(restored.state, NavigationRefreshState::Unchanged);

    // `from_scene_with_bake(..., Some(group))` uses the same group path.
    let mut budget = SupportQueryBudget::new(65_536)?;
    let adopted = NavigationRuntime::from_scene_with_bake(
        &scene,
        |_| None,
        &mut budget,
        settings,
        Some("guard".into()),
    )?;
    assert_eq!(adopted.bake_group(), Some("guard"));
    assert_eq!(adopted.bake_metadata().expect("metadata").agent_radius, 0.4);
    assert_eq!(adopted.bake_settings(), Some(settings));
    let with_none = NavigationRuntime::new().with_bake_from_group(settings, None);
    assert_eq!(with_none.bake_settings(), Some(settings));
    assert_eq!(with_none.bake_group(), None);
    let auto = NavigationRuntime::new().with_auto_bake(Some(settings));
    assert_eq!(auto.bake_settings(), Some(settings));
    Ok(())
}

#[expect(
    clippy::too_many_lines,
    reason = "one test walks every atomic bake failure mode against the same published state"
)]
#[test]
fn bake_errors_preserve_previous_state_atomically() -> TestResult {
    let mut scene = SceneGraph::new(64);
    spawn_floor(&mut scene, 0.0, 12.0, 0.0, 6.0)?;
    let owner = spawn_navmesh_owner(&mut scene, [1.5, FLOOR_TOP, 2.5], [10.5, FLOOR_TOP, 2.5])?;
    let settings = bake_settings(12, 6);
    let mut runtime = NavigationRuntime::new().with_bake_settings(settings);
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.recomputed_routes, 1);
    let baseline = route_points(&runtime, owner);
    let fingerprint = runtime.fingerprint().expect("fingerprint");
    let revision = runtime.revision();
    assert_eq!(revision, 1);

    // Invalid agent profile.
    let mut invalid = settings;
    invalid.agent_radius = 0.01;
    runtime.set_bake_settings(Some(invalid));
    let mut budget = SupportQueryBudget::new(65_536)?;
    let remaining = budget.remaining();
    assert!(matches!(
        runtime.refresh(&scene, |_| None, &mut budget),
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::InvalidNavMeshBake
        ))
    ));
    assert_eq!(budget.remaining(), remaining);
    assert_eq!(runtime.revision(), revision);
    assert_eq!(runtime.fingerprint(), Some(fingerprint));
    assert_eq!(route_points(&runtime, owner), baseline);
    assert_eq!(runtime.status().rejected_refreshes, 1);
    assert!(runtime.status().last_error.is_some());
    assert_eq!(
        runtime.status().last_state,
        Some(NavigationRefreshState::Rebuilt)
    );
    runtime.set_bake_settings(Some(settings));
    let restored = refresh(&mut runtime, &scene)?;
    assert_eq!(restored.state, NavigationRefreshState::Unchanged);
    assert!(runtime.status().last_error.is_none());

    // Empty (region contains no floor).
    let mut empty = settings;
    empty.navigation.origin = DVec2::new(100.0, 100.0);
    runtime.set_bake_settings(Some(empty));
    assert!(matches!(
        refresh(&mut runtime, &scene),
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::EmptyNavMeshBake
        ))
    ));
    assert_eq!(runtime.revision(), revision);
    assert_eq!(runtime.fingerprint(), Some(fingerprint));
    assert_eq!(route_points(&runtime, owner), baseline);
    runtime.set_bake_settings(Some(settings));
    assert_eq!(
        refresh(&mut runtime, &scene)?.state,
        NavigationRefreshState::Unchanged
    );

    // Floor exists but every cell is carved by a navigation obstacle.
    let blocker = scene.spawn(
        None,
        Transform {
            translation: Vec3::new(6.0, 0.6, 3.0),
            ..Default::default()
        },
    )?;
    scene.insert_component(
        blocker,
        NavObstacleElement::Box {
            half_extents: [20.0, 1.0, 20.0],
        },
    )?;
    assert!(matches!(
        refresh(&mut runtime, &scene),
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::EmptyNavMeshBake
        ))
    ));
    assert_eq!(runtime.revision(), revision);
    assert_eq!(runtime.fingerprint(), Some(fingerprint));
    assert_eq!(route_points(&runtime, owner), baseline);
    scene.remove_component::<NavObstacleElement>(blocker)?;
    assert_eq!(
        refresh(&mut runtime, &scene)?.state,
        NavigationRefreshState::Unchanged
    );

    // Query budget exhaustion (fresh budget stays untouched on failure). A
    // changed setting forces staging instead of the unchanged fast path.
    let mut varied = settings;
    varied.max_polygons = 100;
    runtime.set_bake_settings(Some(varied));
    let mut tiny = SupportQueryBudget::new(1)?;
    let tiny_result = runtime.refresh(&scene, |_| None, &mut tiny);
    assert!(
        matches!(
            tiny_result,
            Err(NavigationRuntimeError::Scene(
                SceneNavigationError::Physics(PhysicsError::SweepBudget)
            ))
        ),
        "unexpected tiny-budget result: {tiny_result:?}"
    );
    assert_eq!(tiny.remaining(), 1);
    assert_eq!(runtime.revision(), revision);
    assert_eq!(runtime.fingerprint(), Some(fingerprint));
    assert_eq!(route_points(&runtime, owner), baseline);
    runtime.set_bake_settings(Some(settings));
    assert_eq!(
        refresh(&mut runtime, &scene)?.state,
        NavigationRefreshState::Unchanged
    );

    // Polygon budget: a wall splits the room into two rectangles.
    let wall = scene.spawn(
        None,
        Transform {
            translation: Vec3::new(6.0, 0.6, 3.0),
            ..Default::default()
        },
    )?;
    scene.insert_component(
        wall,
        NavObstacleElement::Box {
            half_extents: [6.0, 1.0, 0.5],
        },
    )?;
    let mut cramped = settings;
    cramped.max_polygons = 1;
    runtime.set_bake_settings(Some(cramped));
    assert!(matches!(
        refresh(&mut runtime, &scene),
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::NavMeshBakeCapacity
        ))
    ));
    assert_eq!(runtime.revision(), revision);
    assert_eq!(runtime.fingerprint(), Some(fingerprint));
    assert_eq!(route_points(&runtime, owner), baseline);
    Ok(())
}

#[test]
fn baked_navmesh_and_grid_destinations_coexist_with_separate_sources() -> TestResult {
    let mut scene = SceneGraph::new(64);
    spawn_floor(&mut scene, 0.0, 12.0, 0.0, 6.0)?;
    let grid_owner = spawn_owner(&mut scene, [1.5, FLOOR_TOP, 1.5])?;
    scene.insert_component(
        grid_owner,
        NpcDestination {
            origin: [0.0, 0.0],
            cells: [12, 6],
            cell_size: 1.0,
            floor_y: [-0.1, 0.2],
            max_step_height: 0.05,
            max_slope_tan: 0.6,
            min_clearance: 0.4,
            goal: [10.5, 2.5],
            group: None,
            area_filter: None,
            cost_overrides: Default::default(),
        },
    )?;
    let mesh_owner =
        spawn_navmesh_owner(&mut scene, [1.5, FLOOR_TOP, 4.5], [10.5, FLOOR_TOP, 4.5])?;
    let mut runtime = NavigationRuntime::new().with_bake_settings(bake_settings(12, 6));
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.route_count, 2);
    assert_eq!(first.recomputed_routes, 2);
    assert!(runtime.route(grid_owner).is_some());
    assert!(runtime.route(mesh_owner).is_some());
    let status = runtime.status();
    assert_eq!(status.grid_count, 1);
    assert!(status.has_navmesh && status.navmesh_is_baked);

    let grid_route = route_points(&runtime, grid_owner);
    let mesh_route = route_points(&runtime, mesh_owner);
    let grid_end = grid_route.last().expect("grid route end");
    assert!((grid_end[0] - 10.5).abs() < 1e-9);
    assert!((grid_end[1] - f64::from(FLOOR_TOP)).abs() < 1e-5);
    assert!((grid_end[2] - 2.5).abs() < 1e-9);
    assert_waypoint(mesh_route.last(), [10.5, f64::from(FLOOR_TOP), 4.5]);

    // Only the navmesh destination changed: its source identity differs from
    // the grid source, so only that route is recomputed.
    scene.insert_component(
        mesh_owner,
        NpcNavMeshDestination {
            goal: [10.5, FLOOR_TOP, 5.5],
            area_filter: None,
            cost_overrides: Default::default(),
        },
    )?;
    let changed = refresh(&mut runtime, &scene)?;
    assert_eq!(changed.recomputed_routes, 1);
    assert_eq!(changed.preserved_routes, 1);
    assert_eq!(route_points(&runtime, grid_owner), grid_route);
    assert_ne!(route_points(&runtime, mesh_owner), mesh_route);
    assert_waypoint(
        route_points(&runtime, mesh_owner).last(),
        [10.5, f64::from(FLOOR_TOP), 5.5],
    );
    Ok(())
}

#[test]
fn baked_runtime_route_drives_follower_across_obstacle_replan() -> TestResult {
    let mut scene = SceneGraph::new(64);
    spawn_floor_cells(&mut scene, 0, 11, 0, 5, 1.0)?;
    let owner = spawn_navmesh_owner(
        &mut scene,
        [1.5, FLOOR_TOP + 0.1, 2.5],
        [10.5, FLOOR_TOP, 2.5],
    )?;
    let mut runtime = NavigationRuntime::new().with_bake_settings(bake_settings(12, 6));
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.recomputed_routes, 1);
    assert_eq!(first.apply_to_scene(&mut scene)?, 1);
    let route = runtime.route(owner).expect("initial baked route").clone();
    let mut follower = NavigationFollower::from_route(&scene, owner, &route)?;
    let mut physics = CharacterPhysics::new(&scene, 1, 8);
    let mut input = player_input()?;
    let dt = 1.0 / 60.0;
    let tick = |physics: &mut CharacterPhysics,
                scene: &mut SceneGraph,
                input: &mut _,
                follower: &mut NavigationFollower|
     -> Result<(), Box<dyn Error>> {
        // Same staged flow editor Play uses: followers own the tick's motion,
        // so the scene `NpcRoute` component does not also steer the body.
        physics.begin_navigation_followers(scene, dt, std::slice::from_mut(follower))?;
        physics.fixed_step_with_rigid_motion(scene, input, dt, &[])?;
        physics.commit_navigation_followers(dt, std::slice::from_mut(follower))?;
        Ok(())
    };
    for _ in 0..20 {
        tick(&mut physics, &mut scene, &mut input, &mut follower)?;
    }
    assert!(!follower.is_finished());
    let progressed = scene.local(owner)?.translation.x;
    assert!(progressed > 2.0, "follower did not advance: x={progressed}");

    let obstacle = scene.spawn(
        None,
        Transform {
            translation: Vec3::new(6.5, 0.6, 2.5),
            ..Default::default()
        },
    )?;
    scene.insert_component(
        obstacle,
        NavObstacleElement::Box {
            half_extents: [0.8, 1.0, 1.5],
        },
    )?;
    let replanned = refresh(&mut runtime, &scene)?;
    assert_eq!(replanned.state, NavigationRefreshState::Rebuilt);
    assert_eq!(
        replanned.recomputed_routes,
        1,
        "replanned={replanned:?} old={route:?} now={:?} pos={:?}",
        runtime.route(owner),
        scene.local(owner)?.translation
    );
    assert_eq!(replanned.preserved_routes, 0);
    let updated = runtime.route(owner).expect("updated baked route").clone();
    assert_ne!(updated.waypoints, route.waypoints);
    assert_eq!(replanned.apply_to_scene(&mut scene)?, 1);
    physics.synchronize(&scene)?;
    follower.rebind_route(&scene, &updated)?;

    let mut finished = false;
    for _ in 0..900 {
        tick(&mut physics, &mut scene, &mut input, &mut follower)?;
        if follower.is_finished() {
            finished = true;
            break;
        }
    }
    assert!(
        finished,
        "follower did not finish the baked route: cursor={} len={} pos={:?} route={:?}",
        follower.cursor(),
        updated.waypoints.len(),
        scene.local(owner)?.translation,
        updated.waypoints
    );
    let position = scene.local(owner)?.translation;
    assert!((position.x - 10.5).abs() < 0.2, "x={}", position.x);
    assert!((position.z - 2.5).abs() < 0.2, "z={}", position.z);
    Ok(())
}

#[test]
fn default_runtime_and_auto_bake_none_keep_legacy_authored_routing() -> TestResult {
    let (scene, owner, _polygon_a, _polygon_b) = authored_mesh_scene()?;
    let resolve = |id: &ObjectId| match id.0.as_str() {
        "poly-a" => Some(_polygon_a),
        "poly-b" => Some(_polygon_b),
        _ => None,
    };
    let mut legacy = NavigationRuntime::new();
    assert_eq!(legacy.bake_settings(), None);
    assert_eq!(legacy.bake_group(), None);
    assert!(!legacy.navmesh_is_baked());
    assert!(legacy.bake_metadata().is_none());
    let mut budget = SupportQueryBudget::new(65_536)?;
    let first = legacy.refresh(&scene, resolve, &mut budget)?;
    assert_eq!(first.recomputed_routes, 1);
    assert!(legacy.status().has_navmesh);
    assert!(!legacy.status().navmesh_is_baked);
    assert!(legacy.status().bake_metadata.is_none());
    let route = legacy.route(owner).expect("legacy route").waypoints.clone();
    assert_eq!(route.len(), 3, "legacy uses the authored link midpoint");

    let mut disabled = NavigationRuntime::new().with_auto_bake(None);
    let again = refresh_with_resolve(&mut disabled, &scene, resolve)?;
    assert_eq!(again.state, NavigationRefreshState::Rebuilt);
    assert_eq!(disabled.routes(), legacy.routes());
    assert!(!disabled.navmesh_is_baked());

    // `with_auto_bake(Some(settings))` opts in; the authored mesh is ignored,
    // so the goal beyond the baked floor becomes unreachable.
    let mut opted_in = NavigationRuntime::new().with_auto_bake(Some(bake_settings(10, 4)));
    assert_eq!(opted_in.bake_settings(), Some(bake_settings(10, 4)));
    let baked = refresh_with_resolve(&mut opted_in, &scene, resolve)?;
    assert_eq!(baked.state, NavigationRefreshState::Rebuilt);
    assert!(opted_in.navmesh_is_baked());
    assert_eq!(baked.route_count, 0);
    assert_eq!(baked.unreachable_routes, 1);
    Ok(())
}

#[test]
fn from_scene_with_bake_adopts_a_matching_baked_route() -> TestResult {
    let mut scene = SceneGraph::new(32);
    spawn_floor(&mut scene, 0.0, 10.0, 0.0, 4.0)?;
    // Body-centred Y: the route endpoint is snapped down to the sampled floor.
    let owner = spawn_navmesh_owner(
        &mut scene,
        [1.5, FLOOR_TOP + 0.1, 1.5],
        [8.5, FLOOR_TOP + 0.1, 1.5],
    )?;
    let settings = bake_settings(10, 4);
    let mut runtime = NavigationRuntime::new().with_bake_settings(settings);
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.recomputed_routes, 1);
    assert_eq!(first.apply_to_scene(&mut scene)?, 1);
    let generated = runtime.route(owner).expect("generated route").clone();
    assert_waypoint(
        generated.waypoints.first(),
        [1.5, f64::from(FLOOR_TOP), 1.5],
    );
    assert_waypoint(generated.waypoints.last(), [8.5, f64::from(FLOOR_TOP), 1.5]);

    let mut budget = SupportQueryBudget::new(65_536)?;
    let mut adopted =
        NavigationRuntime::from_scene_with_bake(&scene, |_| None, &mut budget, settings, None)?;
    assert_eq!(adopted.route_count(), 1);
    assert_eq!(adopted.routes(), runtime.routes());
    assert!(
        adopted.fingerprint().is_some(),
        "matching baked route is complete"
    );
    assert!(adopted.navmesh_is_baked());
    assert_eq!(adopted.revision(), 0);
    let unchanged = refresh(&mut adopted, &scene)?;
    assert_eq!(unchanged.state, NavigationRefreshState::Unchanged);
    assert_eq!(unchanged.revision, 0);
    assert_eq!(adopted.routes(), runtime.routes());
    Ok(())
}

#[test]
fn from_scene_with_bake_errors_leave_the_caller_budget_unchanged() -> TestResult {
    let mut scene = SceneGraph::new(32);
    spawn_floor(&mut scene, 0.0, 10.0, 0.0, 4.0)?;
    spawn_navmesh_owner(&mut scene, [1.5, FLOOR_TOP, 1.5], [8.5, FLOOR_TOP, 1.5])?;
    let settings = bake_settings(10, 4);
    let mut budget = SupportQueryBudget::new(65_536)?;
    let mut invalid = settings;
    invalid.agent_radius = 0.0;
    assert!(matches!(
        NavigationRuntime::from_scene_with_bake(&scene, |_| None, &mut budget, invalid, None),
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::InvalidNavMeshBake
        ))
    ));
    assert_eq!(budget.remaining(), 65_536);
    assert!(matches!(
        NavigationRuntime::from_scene_with_bake(
            &scene,
            |_| None,
            &mut budget,
            settings,
            Some("missing".into())
        ),
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::UnknownNavGroup
        ))
    ));
    assert_eq!(budget.remaining(), 65_536);
    let mut tiny = SupportQueryBudget::new(1)?;
    assert!(matches!(
        NavigationRuntime::from_scene_with_bake(&scene, |_| None, &mut tiny, settings, None),
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::Physics(PhysicsError::SweepBudget)
        ))
    ));
    assert_eq!(tiny.remaining(), 1);
    Ok(())
}

#[expect(
    clippy::too_many_lines,
    reason = "one test covers dispatch, explicit parity, legacy exactness, conflicts and group override"
)]
#[test]
fn from_scene_with_active_bake_dispatches_on_component_and_legacy_stays_exact() -> TestResult {
    let mut scene = SceneGraph::new(32);
    spawn_floor(&mut scene, 0.0, 10.0, 0.0, 4.0)?;
    let owner = spawn_navmesh_owner(
        &mut scene,
        [1.5, FLOOR_TOP + 0.1, 1.5],
        [8.5, FLOOR_TOP + 0.1, 1.5],
    )?;
    let settings = bake_settings(10, 4);
    let bake_node = scene.spawn(None, Transform::default())?;
    scene.insert_component(bake_node, NavMeshBakeElement::new(navigation(10, 4)))?;

    let mut budget = SupportQueryBudget::new(65_536)?;
    let mut auto = NavigationRuntime::from_scene_with_active_bake(&scene, |_| None, &mut budget)?;
    assert!(auto.navmesh_is_baked());
    assert!(auto.status().navmesh_is_baked);
    assert!(auto.bake_metadata().is_some());
    assert_eq!(auto.bake_settings(), Some(settings));
    // No route component was authored yet, so adoption stages the destination
    // and the first refresh plans the baked route.
    assert_eq!(auto.route_count(), 0);
    let generated = refresh(&mut auto, &scene)?;
    assert_eq!(generated.recomputed_routes, 1);
    assert_eq!(auto.route_count(), 1);
    let route = auto.route(owner).expect("baked route").waypoints.clone();
    assert_waypoint(route.first(), [1.5, f64::from(FLOOR_TOP), 1.5]);
    assert_waypoint(route.last(), [8.5, f64::from(FLOOR_TOP), 1.5]);

    // Explicit from_scene_with_bake with the same settings matches the dispatch.
    let mut explicit =
        NavigationRuntime::from_scene_with_bake(&scene, |_| None, &mut budget, settings, None)?;
    let explicit_refresh = refresh(&mut explicit, &scene)?;
    assert_eq!(explicit_refresh.recomputed_routes, 1);
    assert_eq!(explicit.routes(), auto.routes());
    assert_eq!(explicit.bake_metadata(), auto.bake_metadata());

    // No active component: dispatch is exactly the legacy from_scene path.
    let mut legacy_scene = SceneGraph::new(32);
    spawn_floor(&mut legacy_scene, 0.0, 10.0, 0.0, 4.0)?;
    let grid_owner = spawn_owner(&mut legacy_scene, [1.5, FLOOR_TOP, 1.5])?;
    legacy_scene.insert_component(
        grid_owner,
        NpcDestination {
            origin: [0.0, 0.0],
            cells: [10, 4],
            cell_size: 1.0,
            floor_y: [-0.1, 0.2],
            max_step_height: 0.05,
            max_slope_tan: 0.6,
            min_clearance: 0.4,
            goal: [8.5, 1.5],
            group: None,
            area_filter: None,
            cost_overrides: BTreeMap::new(),
        },
    )?;
    let mut legacy = NavigationRuntime::from_scene(&legacy_scene, |_| None, &mut budget)?;
    let mut auto_legacy =
        NavigationRuntime::from_scene_with_active_bake(&legacy_scene, |_| None, &mut budget)?;
    let legacy_refresh = refresh(&mut legacy, &legacy_scene)?;
    let auto_refresh = refresh(&mut auto_legacy, &legacy_scene)?;
    assert_eq!(legacy_refresh.recomputed_routes, 1);
    assert_eq!(auto_refresh, legacy_refresh);
    assert!(!auto_legacy.navmesh_is_baked());
    assert_eq!(auto_legacy.bake_settings(), None);
    assert_eq!(auto_legacy.routes(), legacy.routes());
    assert_eq!(auto_legacy.fingerprint(), legacy.fingerprint());
    assert_eq!(auto_legacy.revision(), legacy.revision());

    // An inactive element never bakes; the dispatch still equals legacy from_scene.
    let inactive = legacy_scene.spawn(None, Transform::default())?;
    legacy_scene.insert_component(inactive, NavMeshBakeElement::new(navigation(10, 4)))?;
    legacy_scene.set_active(inactive, false)?;
    let mut inactive_runtime =
        NavigationRuntime::from_scene_with_active_bake(&legacy_scene, |_| None, &mut budget)?;
    let inactive_refresh = refresh(&mut inactive_runtime, &legacy_scene)?;
    assert_eq!(inactive_refresh, legacy_refresh);
    assert!(!inactive_runtime.navmesh_is_baked());
    assert_eq!(inactive_runtime.bake_settings(), None);
    assert_eq!(inactive_runtime.routes(), legacy.routes());

    // Multiple active elements reject before publication and leave the budget alone.
    let second = scene.spawn(None, Transform::default())?;
    scene.insert_component(second, NavMeshBakeElement::new(navigation(10, 4)))?;
    let before = budget.remaining();
    assert!(matches!(
        NavigationRuntime::from_scene_with_active_bake(&scene, |_| None, &mut budget),
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::ConflictingNavMeshBake
        ))
    ));
    assert_eq!(budget.remaining(), before);
    scene.remove_component::<NavMeshBakeElement>(second)?;

    let mut invalid = NavMeshBakeElement::new(navigation(10, 4));
    invalid.agent_radius = 0.0;
    scene.insert_component(bake_node, invalid)?;
    assert!(matches!(
        NavigationRuntime::from_scene_with_active_bake(&scene, |_| None, &mut budget),
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::AuthoredNavMeshBake
        ))
    ));

    let mut grouped = NavMeshBakeElement::new(navigation(10, 4));
    grouped.agent_group = Some("crowd".into());
    scene.insert_component(bake_node, grouped)?;
    assert!(matches!(
        NavigationRuntime::from_scene_with_active_bake(&scene, |_| None, &mut budget),
        Err(NavigationRuntimeError::Scene(
            SceneNavigationError::UnknownNavGroup
        ))
    ));
    let group_node = scene.spawn(None, Transform::default())?;
    let group = NavGroupElement {
        name: "crowd".into(),
        ..Default::default()
    };
    scene.insert_component(group_node, group)?;
    let auto_grouped =
        NavigationRuntime::from_scene_with_active_bake(&scene, |_| None, &mut budget)?;
    assert_eq!(auto_grouped.bake_group(), Some("crowd"));
    assert_eq!(
        auto_grouped
            .bake_metadata()
            .and_then(|metadata| metadata.agent_group.as_deref()),
        Some("crowd")
    );
    assert!(auto_grouped.navmesh_is_baked());
    Ok(())
}

#[test]
fn prepare_npc_routes_uses_active_bake_and_ignores_authored_polygons() -> TestResult {
    let mut scene = SceneGraph::new(32);
    spawn_floor(&mut scene, 0.0, 10.0, 0.0, 4.0)?;
    let owner = spawn_navmesh_owner(
        &mut scene,
        [1.5, FLOOR_TOP + 0.1, 1.5],
        [8.5, FLOOR_TOP + 0.1, 1.5],
    )?;
    // Authored polygon covers only the start cell, so the authored mesh cannot
    // reach the goal.
    let polygon = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        polygon,
        NavPolygonElement {
            vertices: vec![
                [0.0, FLOOR_TOP, 0.0],
                [1.0, FLOOR_TOP, 0.0],
                [1.0, FLOOR_TOP, 1.0],
                [0.0, FLOOR_TOP, 1.0],
            ],
        },
    )?;
    let mut budget = SupportQueryBudget::new(65_536)?;
    assert!(
        prepare_npc_routes_with_resolver(&scene, 128, &mut budget, |_| None).is_err(),
        "authored polygon cannot reach the goal"
    );

    let bake_node = scene.spawn(None, Transform::default())?;
    scene.insert_component(bake_node, NavMeshBakeElement::new(navigation(10, 4)))?;
    let mut budget = SupportQueryBudget::new(65_536)?;
    let routes = prepare_npc_routes_with_resolver(&scene, 128, &mut budget, |_| None)?;
    assert_eq!(routes.len(), 1);
    let (route_owner, route) = &routes[0];
    assert_eq!(*route_owner, owner);
    assert!(route.waypoints.len() >= 2);
    assert_waypoint(route.waypoints.first(), [1.5, f64::from(FLOOR_TOP), 1.5]);
    assert_waypoint(route.waypoints.last(), [8.5, f64::from(FLOOR_TOP), 1.5]);

    // A prepared route installed in the scene is adopted unchanged by the
    // runtime, exactly like the host Play startup flow.
    scene.insert_component(owner, route.clone())?;
    let mut budget = SupportQueryBudget::new(65_536)?;
    let mut runtime =
        NavigationRuntime::from_scene_with_active_bake(&scene, |_| None, &mut budget)?;
    assert_eq!(runtime.route(owner), Some(route));
    assert!(runtime.navmesh_is_baked());
    assert_eq!(runtime.revision(), 0);
    let unchanged = refresh(&mut runtime, &scene)?;
    assert_eq!(unchanged.state, NavigationRefreshState::Unchanged);

    // With only bake settings and no navmesh destination, route preparation
    // does not bake and never reports an empty-bake error.
    let mut empty = SceneGraph::new(8);
    let node = empty.spawn(None, Transform::default())?;
    empty.insert_component(node, NavMeshBakeElement::new(navigation(4, 4)))?;
    let mut budget = SupportQueryBudget::new(65_536)?;
    assert!(prepare_npc_routes_with_resolver(&empty, 128, &mut budget, |_| None)?.is_empty());
    Ok(())
}

fn refresh_with_resolve(
    runtime: &mut NavigationRuntime,
    scene: &SceneGraph,
    resolve: impl Fn(&ObjectId) -> Option<NodeId>,
) -> Result<NavigationRefresh, NavigationRuntimeError> {
    let mut budget = SupportQueryBudget::new(65_536)?;
    runtime.refresh(scene, resolve, &mut budget)
}

/// Two one-cell walkable islands at x=2.5 and x=7.5 (z=2.5), two cells apart.
fn island_scene() -> Result<SceneGraph, Box<dyn Error>> {
    let mut scene = SceneGraph::new(64);
    spawn_floor_cells(&mut scene, 1, 3, 1, 3, 1.0)?;
    spawn_floor_cells(&mut scene, 6, 8, 1, 3, 1.0)?;
    Ok(scene)
}

fn spawn_active_bake(
    scene: &mut SceneGraph,
    width: usize,
    depth: usize,
) -> Result<NodeId, Box<dyn Error>> {
    let node = scene.spawn(None, Transform::default())?;
    scene.insert_component(node, NavMeshBakeElement::new(navigation(width, depth)))?;
    Ok(node)
}

fn island_link(from: [f32; 3], to: [f32; 3], cost: f32, bidirectional: bool) -> NavLinkElement {
    NavLinkElement {
        from,
        to,
        cost,
        bidirectional,
        ..NavLinkElement::default()
    }
}

#[test]
fn baked_link_bridges_islands_and_link_edits_rebuild_runtime() -> TestResult {
    let mut scene = island_scene()?;
    spawn_active_bake(&mut scene, 10, 5)?;
    let owner = spawn_navmesh_owner(&mut scene, [2.5, FLOOR_TOP, 2.5], [7.5, FLOOR_TOP, 2.5])?;
    let mut budget = SupportQueryBudget::new(65_536)?;
    let mut runtime =
        NavigationRuntime::from_scene_with_active_bake(&scene, |_| None, &mut budget)?;
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.state, NavigationRefreshState::Rebuilt);
    assert_eq!(first.unreachable_routes, 1);
    assert!(runtime.route(owner).is_none(), "islands start disconnected");
    assert!(runtime.navmesh_is_baked());
    let metadata = runtime.bake_metadata().expect("bake metadata");
    assert_eq!(metadata.polygon_count, 2);
    assert_eq!(metadata.link_count, 0);
    let before_link = runtime.fingerprint().expect("fingerprint");

    let link = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        link,
        island_link([2.5, FLOOR_TOP, 2.5], [7.5, FLOOR_TOP, 2.5], 2.0, true),
    )?;
    let linked = refresh(&mut runtime, &scene)?;
    assert_eq!(linked.state, NavigationRefreshState::Rebuilt);
    assert_eq!(linked.recomputed_routes, 1);
    assert_eq!(runtime.bake_metadata().unwrap().link_count, 1);
    let linked_fingerprint = runtime.fingerprint().expect("fingerprint");
    assert_ne!(linked_fingerprint, before_link);
    let route = route_points(&runtime, owner);
    assert_eq!(route.len(), 3);
    assert_waypoint(route.first(), [2.5, f64::from(FLOOR_TOP), 2.5]);
    assert_waypoint(route.get(1), [5.0, f64::from(FLOOR_TOP), 2.5]);
    assert_waypoint(route.last(), [7.5, f64::from(FLOOR_TOP), 2.5]);

    // Changing the link cost is part of the runtime fingerprint: it rebuilds
    // even though the scene token was already observed. The route geometry is
    // unchanged, so its valid suffix is preserved.
    scene
        .component_mut::<NavLinkElement>(link)?
        .expect("link component")
        .cost = 3.0;
    let recosted = refresh(&mut runtime, &scene)?;
    assert_eq!(recosted.state, NavigationRefreshState::Rebuilt);
    assert_eq!(recosted.revision, linked.revision + 1);
    assert_ne!(runtime.fingerprint(), Some(linked_fingerprint));
    assert_eq!(route_points(&runtime, owner), route);

    // Deactivating the link removes the bridge and the no-longer-routable
    // destination route on the next rebuild.
    scene.set_active(link, false)?;
    let unlinked = refresh(&mut runtime, &scene)?;
    assert_eq!(unlinked.state, NavigationRefreshState::Rebuilt);
    assert_eq!(unlinked.removed_routes, 1);
    assert_eq!(unlinked.unreachable_routes, 1);
    assert!(runtime.route(owner).is_none());
    assert_eq!(runtime.bake_metadata().unwrap().link_count, 0);
    Ok(())
}

#[test]
fn baked_link_endpoint_error_preserves_previous_runtime_state() -> TestResult {
    let mut scene = island_scene()?;
    spawn_active_bake(&mut scene, 10, 5)?;
    let owner = spawn_navmesh_owner(&mut scene, [2.5, FLOOR_TOP, 2.5], [7.5, FLOOR_TOP, 2.5])?;
    let link = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        link,
        island_link([2.5, FLOOR_TOP, 2.5], [7.5, FLOOR_TOP, 2.5], 2.0, true),
    )?;
    let mut budget = SupportQueryBudget::new(65_536)?;
    let mut runtime =
        NavigationRuntime::from_scene_with_active_bake(&scene, |_| None, &mut budget)?;
    let first = refresh(&mut runtime, &scene)?;
    assert_eq!(first.recomputed_routes, 1);
    let baseline = route_points(&runtime, owner);
    let fingerprint = runtime.fingerprint().expect("fingerprint");
    let revision = runtime.revision();
    let rejected = runtime.status().rejected_refreshes;

    // Move the endpoint into the gap between the islands: it is no longer on a
    // walkable polygon, so staging fails before anything is published.
    scene
        .component_mut::<NavLinkElement>(link)?
        .expect("link component")
        .from = [5.0, FLOOR_TOP, 2.5];
    let mut budget = SupportQueryBudget::new(65_536)?;
    let remaining = budget.remaining();
    let result = runtime.refresh(&scene, |_| None, &mut budget);
    assert!(
        matches!(
            result,
            Err(NavigationRuntimeError::Scene(
                SceneNavigationError::BakedNavLinkEndpoint
            ))
        ),
        "unexpected invalid-link refresh result: {result:?}"
    );
    assert_eq!(budget.remaining(), remaining);
    assert_eq!(runtime.revision(), revision);
    assert_eq!(runtime.fingerprint(), Some(fingerprint));
    assert_eq!(route_points(&runtime, owner), baseline);
    assert_eq!(runtime.status().rejected_refreshes, rejected + 1);
    assert!(
        runtime
            .status()
            .last_error
            .as_deref()
            .is_some_and(|error| error.contains("baked navigation link endpoint"))
    );
    assert_eq!(
        runtime.status().last_state,
        Some(NavigationRefreshState::Rebuilt)
    );

    // Restoring the valid endpoint restores the prior content fingerprint, so
    // the next refresh is an Unchanged no-op and the published route survives.
    scene
        .component_mut::<NavLinkElement>(link)?
        .expect("link component")
        .from = [2.5, FLOOR_TOP, 2.5];
    let restored = refresh(&mut runtime, &scene)?;
    assert_eq!(restored.state, NavigationRefreshState::Unchanged);
    assert_eq!(route_points(&runtime, owner), baseline);
    assert!(runtime.status().last_error.is_none());
    Ok(())
}
