use super::*;
use crate::navigation::{
    NavAreaElement, NavBoundsElement, NavGroupElement, NavMeshLinkElement, NavObstacleElement,
    NavPathStatus, NavPolygonElement, NavigationFollower, NavigationRefreshState,
    NavigationRuntime, NpcRoute, SceneNavMesh, SceneNavigationError, SceneNavigationGrid,
    SceneNavigationSettings, step_navigation_followers,
};
use crate::{BoxCollider, CharacterBody, CharacterPhysics, SupportQueryBudget, player_input};
use glam::{DVec2, Quat, Vec3};
use voxy_navigation::NavigationError;
use voxy_navigation::navmesh::NavBounds;
use voxy_scene::{NodeId, ObjectId, SceneGraph, Transform};

const FLOOR_Y: [f64; 2] = [-0.1, 0.2];

fn navigation(width: usize, depth: usize) -> SceneNavigationSettings {
    SceneNavigationSettings {
        origin: DVec2::ZERO,
        width,
        depth,
        cell_size: 1.0,
        floor_y: FLOOR_Y,
        max_step_height: 0.05,
        max_slope_tan: 0.6,
        min_clearance: 0.4,
    }
}

fn settings(width: usize, depth: usize) -> NavMeshBakeSettings {
    NavMeshBakeSettings::new(navigation(width, depth))
}

fn bake(
    scene: &SceneGraph,
    settings: NavMeshBakeSettings,
) -> Result<SceneNavMesh, SceneNavigationError> {
    let mut budget = SupportQueryBudget::new(65_536).expect("query budget");
    SceneNavMesh::bake(
        scene,
        settings,
        SceneNavigationGrid::MAX_CELLS,
        64,
        &mut budget,
    )
}

fn bake_with_group(
    scene: &SceneGraph,
    settings: NavMeshBakeSettings,
    group: &str,
) -> Result<SceneNavMesh, SceneNavigationError> {
    let mut budget = SupportQueryBudget::new(65_536).expect("query budget");
    SceneNavMesh::bake_with_group(
        scene,
        settings,
        group,
        SceneNavigationGrid::MAX_CELLS,
        64,
        &mut budget,
    )
}

fn spawn_box(scene: &mut SceneGraph, centre: [f32; 3], half: [f32; 3]) -> NodeId {
    let node = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::from_array(centre),
                ..Default::default()
            },
        )
        .expect("spawn box");
    scene
        .insert_component(node, BoxCollider { half_extents: half })
        .expect("insert box");
    node
}

/// Spawns an axis-aligned floor box spanning `[min_x, max_x] x [min_z, max_z]`
/// whose top face sits at `top`.
fn spawn_floor(
    scene: &mut SceneGraph,
    min_x: f32,
    min_z: f32,
    max_x: f32,
    max_z: f32,
    top: f32,
) -> NodeId {
    spawn_box(
        scene,
        [(min_x + max_x) * 0.5, top - 0.25, (min_z + max_z) * 0.5],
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
    top: f32,
    cell_size: f32,
) -> NodeId {
    spawn_floor(
        scene,
        x0 as f32 * cell_size,
        z0 as f32 * cell_size,
        (x1 + 1) as f32 * cell_size,
        (z1 + 1) as f32 * cell_size,
        top,
    )
}

fn spawn_component<T: Send + Sync + 'static>(scene: &mut SceneGraph, component: T) -> NodeId {
    let node = scene.spawn(None, Transform::default()).expect("spawn node");
    scene
        .insert_component(node, component)
        .expect("insert component");
    node
}

fn spawn_character(scene: &mut SceneGraph, translation: [f32; 3]) -> NodeId {
    let node = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::from_array(translation),
                ..Default::default()
            },
        )
        .expect("spawn character");
    scene
        .insert_component(
            node,
            CharacterBody {
                half_extents: [0.1; 3],
                speed: 3.0,
                ..Default::default()
            },
        )
        .expect("insert character body");
    node
}

fn world(cell_x: f32, cell_z: f32, y: f32, cell_size: f32) -> [f32; 3] {
    [(cell_x + 0.5) * cell_size, y, (cell_z + 0.5) * cell_size]
}

fn assert_point(actual: [f32; 3], expected: [f32; 3]) {
    for axis in 0..3 {
        assert!(
            (actual[axis] - expected[axis]).abs() < 1e-4,
            "axis {axis}: {actual:?} != {expected:?}"
        );
    }
}

/// One flat square room eroded by the conservative 1-cell agent radius.
fn flat_room_scene() -> SceneGraph {
    let mut scene = SceneGraph::new(32);
    spawn_floor_cells(&mut scene, 1, 7, 1, 5, 0.0, 1.0);
    scene
}

#[test]
fn flat_bounded_room_bakes_one_rectangle_and_routes_across() {
    let scene = flat_room_scene();
    let mesh = bake(&scene, settings(9, 7)).expect("bake");
    assert!(mesh.is_baked());
    assert_eq!(mesh.link_count(), 0);
    assert_eq!(mesh.polygon_count(), 1);
    assert_eq!(mesh.bounds(), None);
    let metadata = mesh.bake_metadata().expect("bake metadata");
    assert_eq!(metadata.walkable_cells, 15);
    assert_eq!(metadata.rectangles, 1);
    assert_eq!(metadata.risers, 0);
    assert_eq!(metadata.polygon_count, 1);
    assert_eq!(metadata.agent_radius, 0.5);
    assert_eq!(metadata.agent_height, 2.0);
    assert_eq!(metadata.voxel_size(), 1.0);
    assert_eq!(metadata.agent_group, None);
    assert_eq!(metadata.max_polygons, SceneNavMesh::MAX_POLYGONS);
    assert_eq!(mesh.polygon_area(0), None);
    assert_eq!(mesh.polygon_cost(0), 1.0);

    let start = world(2.0, 2.0, 0.0, 1.0);
    let goal = world(6.0, 4.0, 0.0, 1.0);
    let path = mesh
        .find_path(start, goal, SceneNavMesh::MAX_EXPANDED)
        .unwrap();
    assert_eq!(path.polygons, vec![0]);
    assert_eq!(path.points, vec![start, goal]);
    let waypoints = mesh.waypoints(start, goal, 16).unwrap();
    assert_eq!(waypoints.len(), 2);
    assert_eq!(waypoints[0], start.map(f64::from));
    assert_eq!(waypoints[1], goal.map(f64::from));
}

#[test]
fn area_labels_costs_and_filters_match_the_sampled_grid() {
    let mut scene = SceneGraph::new(32);
    spawn_floor_cells(&mut scene, 0, 7, 0, 3, 0.0, 1.0);
    spawn_component(
        &mut scene,
        NavAreaElement {
            name: "slow".into(),
            cost: 4.0,
            min: [4.0, -1.0, 0.0],
            max: [8.0, 2.0, 4.0],
        },
    );
    let mesh = bake(&scene, settings(8, 4)).expect("bake");
    assert_eq!(mesh.polygon_count(), 2);
    assert_eq!(mesh.polygon_area(0), None);
    assert_eq!(mesh.polygon_area(1), Some("slow"));
    assert_eq!(mesh.polygon_cost(0), 1.0);
    assert_eq!(mesh.polygon_cost(1), 4.0);

    let start = world(0.0, 0.0, 0.0, 1.0);
    let goal = world(7.0, 0.0, 0.0, 1.0);
    let path = mesh.find_path(start, goal, 32).unwrap();
    assert_eq!(path.polygons, vec![0, 1]);
    assert_eq!(path.points.len(), 3);
    assert_point(path.points[1], [4.0, 0.0, 2.0]);

    let slow_only = vec!["slow".to_owned()];
    let slow_start = world(4.0, 0.0, 0.0, 1.0);
    let slow_goal = world(7.0, 0.0, 0.0, 1.0);
    let filtered = mesh
        .find_path_filtered(slow_start, slow_goal, 32, Some(&slow_only))
        .unwrap();
    assert_eq!(filtered.polygons, vec![1]);
    assert!(matches!(
        mesh.find_path_filtered(start, goal, 32, Some(&slow_only)),
        Err(NavigationError::BlockedEndpoint)
    ));
    let filtered_waypoints = mesh
        .waypoints_filtered(slow_start, slow_goal, 32, Some(&slow_only))
        .unwrap();
    assert_eq!(filtered_waypoints.len(), 2);

    let mut overrides = BTreeMap::new();
    overrides.insert("slow".to_owned(), 0.5_f32);
    let overridden = mesh
        .find_path_with_overrides(start, goal, 32, None, &overrides)
        .unwrap();
    assert_eq!(overridden.polygons, vec![0, 1]);
    let mut invalid = BTreeMap::new();
    invalid.insert("slow".to_owned(), 0.0_f32);
    assert!(matches!(
        mesh.find_path_with_overrides(start, goal, 32, None, &invalid),
        Err(NavigationError::InvalidCell)
    ));
}

#[test]
fn area_costs_pick_the_cheaper_route_around_a_wall() {
    let mut scene = SceneGraph::new(64);
    spawn_floor_cells(&mut scene, 0, 9, 0, 9, 0.0, 1.0);
    // A wall from z=2 to z=7 leaves the row z=0 (upper) and rows z=8,9 (lower).
    spawn_box(&mut scene, [5.0, 0.5, 4.5], [1.0, 0.5, 2.5]);
    spawn_component(
        &mut scene,
        NavAreaElement {
            name: "upper".into(),
            cost: 20.0,
            min: [0.0, -1.0, 0.0],
            max: [10.0, 2.0, 5.0],
        },
    );
    spawn_component(
        &mut scene,
        NavAreaElement {
            name: "lower".into(),
            cost: 1.0,
            min: [0.0, -1.0, 7.0],
            max: [10.0, 2.0, 10.0],
        },
    );
    let mesh = bake(&scene, settings(10, 10)).expect("bake");
    assert!(mesh.polygon_count() > 4);
    let start = [0.5, 0.0, 4.5];
    let goal = [9.5, 0.0, 4.5];
    let path = mesh
        .find_path(start, goal, SceneNavMesh::MAX_EXPANDED)
        .unwrap();
    assert!(
        path.points.iter().skip(1).all(|point| point[2] >= 4.5),
        "default costs should detour through the lower corridor: {:?}",
        path.points
    );
    assert!(path.polygons.len() > 1);

    let mut overrides = BTreeMap::new();
    overrides.insert("upper".to_owned(), 0.05_f32);
    overrides.insert("lower".to_owned(), 20.0_f32);
    let path = mesh
        .find_path_with_overrides(start, goal, SceneNavMesh::MAX_EXPANDED, None, &overrides)
        .unwrap();
    assert!(
        path.points.iter().any(|point| point[2] < 2.0),
        "overridden costs should detour through the upper corridor: {:?}",
        path.points
    );
}

#[test]
fn agent_radius_keeps_clearance_through_a_narrow_gap() {
    // 0.5 m cells: a 2-cell gap is enough for a 1-cell (0.5 m) radius but not
    // for the 2-cell (1.0 m) radius.
    let mut scene = SceneGraph::new(64);
    spawn_floor_cells(&mut scene, 1, 13, 1, 11, 0.0, 0.5);
    // Wall row at cell z=6 with a four-cell (2 m) gap between the walls.
    spawn_box(&mut scene, [1.75, 0.5, 3.25], [1.25, 0.5, 0.25]);
    spawn_box(&mut scene, [6.0, 0.5, 3.25], [1.0, 0.5, 0.25]);

    let mut region = navigation(15, 13);
    region.cell_size = 0.5;
    region.max_step_height = 0.05;
    let mut narrow = NavMeshBakeSettings::new(region);
    narrow.agent_radius = 0.5;
    let small = bake(&scene, narrow).expect("small-radius bake");
    assert_eq!(small.bake_metadata().unwrap().agent_radius, 0.5);
    let start = [3.75, 0.0, 1.75];
    let goal = [3.75, 0.0, 4.75];
    let path = small
        .find_path(start, goal, SceneNavMesh::MAX_EXPANDED)
        .unwrap();
    assert!(path.polygons.len() > 1);
    assert!(
        path.points
            .iter()
            .any(|point| point[2] >= 3.0 && point[2] <= 4.0 && point[0] > 3.5 && point[0] < 4.5),
        "route must pass through the gap: {:?}",
        path.points
    );

    let mut wide = narrow;
    wide.agent_radius = 1.0;
    let large = bake(&scene, wide).expect("large-radius bake");
    assert_eq!(large.bake_metadata().unwrap().agent_radius, 1.0);
    assert!(
        large.bake_metadata().unwrap().walkable_cells
            < small.bake_metadata().unwrap().walkable_cells
    );
    assert_eq!(
        large.find_path(start, goal, SceneNavMesh::MAX_EXPANDED),
        Err(NavigationError::Unreachable)
    );
}

#[test]
fn bounds_clip_the_baked_region_and_reject_outside_endpoints() {
    let mut scene = SceneGraph::new(32);
    spawn_floor_cells(&mut scene, 0, 7, 0, 7, 0.0, 1.0);
    let bounds = NavBounds {
        min: [1.0, -1.0, 1.0],
        max: [7.0, 2.0, 7.0],
    };
    spawn_component(
        &mut scene,
        NavBoundsElement {
            min: bounds.min,
            max: bounds.max,
        },
    );
    let mesh = bake(&scene, settings(8, 8)).expect("bake");
    assert_eq!(mesh.bounds(), Some(bounds));
    assert_eq!(mesh.polygon_count(), 1);
    assert_eq!(mesh.bake_metadata().unwrap().walkable_cells, 36);
    assert!(mesh.find_path([1.5, 0.0, 1.5], [6.5, 0.0, 6.5], 16).is_ok());
    assert_eq!(
        mesh.find_path([0.5, 0.0, 0.5], [3.5, 0.0, 3.5], 16),
        Err(NavigationError::BlockedEndpoint)
    );
    assert_eq!(
        mesh.find_path([3.5, 0.0, 3.5], [3.5, 0.0, 7.5], 16),
        Err(NavigationError::BlockedEndpoint)
    );
    assert!(mesh.sample_position([0.5, 0.0, 0.5], 0.1).is_none());
    assert!(mesh.sample_position([1.5, 0.0, 1.5], 0.1).is_some());
}

#[test]
fn obstacles_carve_baked_cells_and_block_endpoints() {
    let mut scene = SceneGraph::new(32);
    spawn_floor_cells(&mut scene, 0, 8, 0, 6, 0.0, 1.0);
    let obstacle = spawn_component(
        &mut scene,
        NavObstacleElement::Box {
            half_extents: [1.0, 1.0, 1.0],
        },
    );
    scene
        .set_local(
            obstacle,
            Transform {
                translation: Vec3::new(4.5, 0.5, 3.5),
                ..Default::default()
            },
        )
        .unwrap();
    let mesh = bake(&scene, settings(9, 7)).expect("bake");
    let metadata = mesh.bake_metadata().unwrap();
    assert!(metadata.walkable_cells < 63);
    assert!(mesh.polygon_count() > 1);
    let start = [0.5, 0.0, 0.5];
    let goal = [8.5, 0.0, 6.5];
    let path = mesh
        .find_path(start, goal, SceneNavMesh::MAX_EXPANDED)
        .unwrap();
    assert!(path.polygons.len() > 1);
    for point in &path.points {
        assert!(
            !(point[0] > 3.5 && point[0] < 5.5 && point[2] > 2.5 && point[2] < 4.5),
            "route clipped the obstacle: {point:?}"
        );
    }
    assert_eq!(
        mesh.find_path([4.5, 0.5, 3.5], goal, 16),
        Err(NavigationError::BlockedEndpoint)
    );
}

#[test]
fn walls_and_boxes_carve_a_corridor_route() {
    let mut scene = SceneGraph::new(64);
    spawn_floor_cells(&mut scene, 1, 12, 1, 10, 0.0, 1.0);
    // A wall in the middle of the room: only rows z=2 and z=9 remain walkable.
    spawn_box(&mut scene, [6.0, 0.5, 6.0], [1.0, 0.5, 2.0]);
    let mesh = bake(&scene, settings(14, 12)).expect("bake");
    assert!(mesh.polygon_count() > 1);
    let start = [2.5, 0.0, 2.5];
    let goal = [10.5, 0.0, 9.5];
    let path = mesh
        .find_path(start, goal, SceneNavMesh::MAX_EXPANDED)
        .unwrap();
    assert!(path.polygons.len() > 2);
    assert!(path.points.len() > 2);
    for point in &path.points {
        assert!(
            !(point[0] > 5.0 && point[0] < 7.0 && point[2] > 4.0 && point[2] < 8.0),
            "route clipped the wall: {point:?}"
        );
    }
}

#[test]
fn raised_floor_samples_its_own_elevation() {
    let mut scene = SceneGraph::new(16);
    spawn_floor_cells(&mut scene, 1, 6, 1, 4, 0.25, 1.0);
    let mut region = navigation(8, 6);
    region.floor_y = [0.15, 0.45];
    let mut raised = settings(8, 6);
    raised.navigation = region;
    let mesh = bake(&scene, raised).expect("bake");
    let metadata = mesh.bake_metadata().unwrap();
    assert_eq!(metadata.walkable_cells, 8);
    assert_eq!(mesh.polygon_count(), 1);
    let start = [2.5, 0.25, 2.5];
    let goal = [5.5, 0.25, 3.5];
    let path = mesh.find_path(start, goal, 16).unwrap();
    assert_eq!(path.points, vec![start, goal]);
}

/// Two floors at y=0 and y=0.3 across a one-cell row corridor: only the row
/// z=2 survives the 1-cell radius inflation.
fn step_scene() -> SceneGraph {
    let mut scene = SceneGraph::new(32);
    spawn_floor_cells(&mut scene, 1, 5, 1, 3, 0.0, 1.0);
    spawn_floor_cells(&mut scene, 6, 8, 1, 3, 0.3, 1.0);
    scene
}

fn step_navigation() -> SceneNavigationSettings {
    let mut navigation = navigation(10, 5);
    navigation.floor_y = [-0.1, 0.5];
    navigation.max_step_height = 0.1;
    navigation
}

fn climber_group() -> NavGroupElement {
    NavGroupElement {
        name: "climber".into(),
        height: 2.0,
        max_climb_height: 0.4,
        max_slope_degrees: 45.0,
        radius: 0.5,
        ..Default::default()
    }
}

#[test]
fn steps_are_risers_only_when_the_grid_allows_the_climb() {
    let scene = step_scene();
    let mut step_settings = NavMeshBakeSettings::new(step_navigation());
    // Default 0.1 m climb cannot cross the 0.3 m step.
    let blocked = bake(&scene, step_settings).expect("bake without climb");
    assert_eq!(blocked.polygon_count(), 2);
    assert_eq!(blocked.bake_metadata().unwrap().risers, 0);
    assert_eq!(
        blocked.find_path([2.5, 0.0, 2.5], [7.5, 0.3, 2.5], 32),
        Err(NavigationError::Unreachable)
    );
    // Raising max_step_height turns the same edge into a riser portal.
    step_settings.navigation.max_step_height = 0.4;
    let mesh = bake(&scene, step_settings).expect("bake with climb");
    let metadata = mesh.bake_metadata().unwrap();
    assert_eq!(metadata.rectangles, 2);
    assert_eq!(metadata.risers, 1);
    assert_eq!(metadata.polygon_count, 3);
    let path = mesh
        .find_path([2.5, 0.0, 2.5], [7.5, 0.3, 2.5], 32)
        .unwrap();
    assert_eq!(path.polygons, vec![0, 2, 1]);
    assert_eq!(path.points.len(), 4);
    assert_point(path.points[0], [2.5, 0.0, 2.5]);
    assert_point(path.points[1], [6.0, 0.0, 2.5]);
    assert_point(path.points[2], [6.0, 0.3, 2.5]);
    assert_point(path.points[3], [7.5, 0.3, 2.5]);
    let status = mesh.path_status([2.5, 0.0, 2.5], [7.5, 0.3, 2.5], 32);
    assert_eq!(status.status, NavPathStatus::Complete);
    assert_eq!(
        status.waypoints,
        path.points
            .iter()
            .map(|point| point.map(f64::from))
            .collect::<Vec<_>>()
    );
}

#[test]
fn bake_with_group_applies_the_group_climb_and_radius() {
    let mut scene = step_scene();
    spawn_component(&mut scene, climber_group());
    let mesh = bake_with_group(
        &scene,
        NavMeshBakeSettings::new(step_navigation()),
        "climber",
    )
    .expect("grouped bake");
    let metadata = mesh.bake_metadata().unwrap();
    assert_eq!(metadata.agent_group.as_deref(), Some("climber"));
    assert_eq!(metadata.agent_radius, 0.5);
    assert_eq!(metadata.agent_height, 2.0);
    assert_eq!(metadata.navigation.max_step_height, 0.4);
    assert_eq!(metadata.risers, 1);
    assert_eq!(mesh.polygon_count(), 3);
    assert!(mesh.find_path([2.5, 0.0, 2.5], [7.5, 0.3, 2.5], 32).is_ok());

    // An unknown group is rejected even though the ungrouped bake would work.
    assert!(matches!(
        bake_with_group(
            &scene,
            NavMeshBakeSettings::new(step_navigation()),
            "missing"
        ),
        Err(SceneNavigationError::UnknownNavGroup)
    ));
}

#[test]
fn empty_and_nonwalkable_scenes_are_rejected() {
    let empty = SceneGraph::new(8);
    assert!(matches!(
        bake(&empty, settings(4, 4)),
        Err(SceneNavigationError::EmptyNavMeshBake)
    ));

    // A floor entirely below the sampled band casts no walkable ray.
    let mut scene = SceneGraph::new(16);
    spawn_floor_cells(&mut scene, 0, 3, 0, 3, -5.0, 1.0);
    assert!(matches!(
        bake(&scene, settings(4, 4)),
        Err(SceneNavigationError::EmptyNavMeshBake)
    ));

    // A region whose cells are all eroded by the agent radius is empty too.
    let mut scene = SceneGraph::new(16);
    spawn_floor_cells(&mut scene, 1, 2, 1, 2, 0.0, 1.0);
    assert!(matches!(
        bake(&scene, settings(5, 5)),
        Err(SceneNavigationError::EmptyNavMeshBake)
    ));
}

#[test]
fn max_polygons_budget_and_invalid_settings_are_enforced() {
    let mut scene = SceneGraph::new(32);
    spawn_floor_cells(&mut scene, 0, 7, 0, 3, 0.0, 1.0);
    spawn_component(
        &mut scene,
        NavAreaElement {
            name: "slow".into(),
            cost: 4.0,
            min: [4.0, -1.0, 0.0],
            max: [8.0, 2.0, 4.0],
        },
    );
    let mut tight = settings(8, 4);
    tight.max_polygons = 1;
    assert!(matches!(
        bake(&scene, tight),
        Err(SceneNavigationError::NavMeshBakeCapacity)
    ));
    tight.max_polygons = 2;
    assert_eq!(
        bake(&scene, tight)
            .expect("bake with exact budget")
            .polygon_count(),
        2
    );

    for mut invalid in [settings(8, 4), settings(0, 4), settings(8, 4)] {
        invalid.max_polygons = 0;
        assert!(matches!(
            bake(&scene, invalid),
            Err(SceneNavigationError::InvalidNavMeshBake)
        ));
    }
    let mut too_many = settings(8, 4);
    too_many.max_polygons = SceneNavMesh::MAX_POLYGONS + 1;
    assert!(matches!(
        bake(&scene, too_many),
        Err(SceneNavigationError::InvalidNavMeshBake)
    ));
    let mut small_radius = settings(8, 4);
    small_radius.agent_radius = 0.01;
    assert!(matches!(
        bake(&scene, small_radius),
        Err(SceneNavigationError::InvalidNavMeshBake)
    ));
    let mut tiny_height = settings(8, 4);
    tiny_height.agent_height = 0.1;
    assert!(matches!(
        bake(&scene, tiny_height),
        Err(SceneNavigationError::InvalidNavMeshBake)
    ));

    // A too-small cell budget is reported as the grid's Capacity error.
    let mut budget = SupportQueryBudget::new(65_536).expect("query budget");
    assert!(matches!(
        SceneNavMesh::bake(&scene, settings(8, 4), 4, 64, &mut budget),
        Err(SceneNavigationError::Navigation(NavigationError::Capacity))
    ));
}

#[test]
fn bake_is_deterministic_and_the_fingerprint_is_stable() {
    let scene = step_scene();
    let mut step_settings = NavMeshBakeSettings::new(step_navigation());
    step_settings.navigation.max_step_height = 0.4;
    let first = bake(&scene, step_settings).expect("first bake");
    let second = bake(&scene, step_settings).expect("second bake");
    assert_eq!(first.bake_metadata(), second.bake_metadata());
    assert_eq!(first.polygon_count(), second.polygon_count());
    assert_eq!(
        first.bake_metadata().unwrap().fingerprint,
        second.bake_metadata().unwrap().fingerprint
    );
    let start = [2.5, 0.0, 2.5];
    let goal = [7.5, 0.3, 2.5];
    assert_eq!(
        first.waypoints(start, goal, 32).unwrap(),
        second.waypoints(start, goal, 32).unwrap()
    );

    let mut changed = step_settings;
    changed.agent_radius = 0.75;
    let third = bake(&scene, changed).expect("changed bake");
    assert_ne!(
        first.bake_metadata().unwrap().fingerprint,
        third.bake_metadata().unwrap().fingerprint
    );
}

#[test]
fn bake_ignores_authored_polygons_and_links() {
    let mut scene = flat_room_scene();
    // Authored geometry is valid but deliberately unrelated to the colliders.
    spawn_component(
        &mut scene,
        NavPolygonElement {
            vertices: vec![
                [50.0, 0.0, 50.0],
                [51.0, 0.0, 50.0],
                [51.0, 0.0, 51.0],
                [50.0, 0.0, 51.0],
            ],
        },
    );
    spawn_component(
        &mut scene,
        NavMeshLinkElement {
            from: ObjectId("from".into()),
            to: ObjectId("to".into()),
            midpoint: [50.5, 0.0, 50.5],
            cost: 1.0,
            bidirectional: true,
        },
    );
    let mesh = bake(&scene, settings(9, 7)).expect("bake");
    assert_eq!(mesh.polygon_count(), 1);
    assert_eq!(mesh.link_count(), 0);
    assert!(mesh.is_baked());
    let path = mesh
        .find_path([2.5, 0.0, 2.5], [6.5, 0.0, 4.5], 32)
        .unwrap();
    assert_eq!(path.polygons, vec![0]);
}

#[test]
fn authored_build_stays_unbaked_and_unchanged() {
    let mut scene = flat_room_scene();
    spawn_component(
        &mut scene,
        NavPolygonElement {
            vertices: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 0.0, 1.0],
                [0.0, 0.0, 1.0],
            ],
        },
    );
    let authored = SceneNavMesh::build(&scene, |_| None).expect("authored build");
    assert!(!authored.is_baked());
    assert!(authored.bake_metadata().is_none());
    assert_eq!(authored.polygon_count(), 1);
    let baked = bake(&scene, settings(9, 7)).expect("bake");
    assert!(baked.is_baked());
    assert_eq!(baked.polygon_count(), 1);
}

fn slope_scene() -> SceneGraph {
    let mut scene = SceneGraph::new(16);
    let theta = 0.2_f32.atan();
    let node = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::new(4.0, 1.0, 2.5),
                rotation: Quat::from_rotation_z(theta),
                ..Default::default()
            },
        )
        .expect("spawn ramp");
    scene
        .insert_component(
            node,
            BoxCollider {
                half_extents: [4.0, 0.25, 2.5],
            },
        )
        .expect("insert ramp collider");
    scene
}

#[test]
fn sloped_floor_bakes_a_single_planar_ramp_polygon() {
    let scene = slope_scene();
    let mut region = navigation(8, 5);
    region.floor_y = [0.1, 2.5];
    // A 0.2 m rise per 1 m cell needs a 0.2 m climb allowance (step and slope).
    region.max_step_height = 0.25;
    let mut ramp_settings = settings(8, 5);
    ramp_settings.navigation = region;
    let mesh = bake(&scene, ramp_settings).expect("bake ramp");
    let metadata = mesh.bake_metadata().unwrap();
    assert!(metadata.walkable_cells > 20);
    assert_eq!(
        metadata.polygon_count, 1,
        "a ramp should merge into one quad"
    );
    assert_eq!(metadata.risers, 0);
    let low = mesh
        .sample_position([0.5, 1.5, 0.5], 10.0)
        .expect("low sample");
    let high = mesh
        .sample_position([7.5, 1.5, 4.5], 10.0)
        .expect("high sample");
    assert!(low.position[1] < high.position[1]);
    assert!(
        high.position[1] - low.position[1] > 1.0,
        "low={} high={}",
        low.position[1],
        high.position[1]
    );
    // The fitted surface normal tilts toward -X (upward-oriented winding).
    assert!(low.normal[0] < -0.1, "normal={:?}", low.normal);
    assert!(low.normal[1] > 0.95, "normal={:?}", low.normal);
    assert!(low.normal[2].abs() < 1e-3, "normal={:?}", low.normal);
    let start = low.position.map(|value| value as f32);
    let goal = high.position.map(|value| value as f32);
    let path = mesh.find_path(start, goal, 16).unwrap();
    assert_eq!(path.polygons, vec![0]);
    assert_eq!(path.points, vec![start, goal]);

    // Below the per-cell climb allowance the same ramp cannot be crossed: the
    // bake reflects the grid's step/slope transition rule and does not merge
    // cells the grid considers disconnected.
    let mut strict = ramp_settings;
    strict.navigation.max_step_height = 0.05;
    let steep = bake(&scene, strict).expect("bake steep ramp");
    assert!(steep.polygon_count() > 1);
    assert_eq!(steep.bake_metadata().unwrap().risers, 0);
    let low_cell = steep
        .sample_position([3.5, 1.5, 2.5], 10.0)
        .expect("strict low sample")
        .position
        .map(|value| value as f32);
    let high_cell = steep
        .sample_position([4.5, 1.5, 2.5], 10.0)
        .expect("strict high sample")
        .position
        .map(|value| value as f32);
    assert_eq!(
        steep.find_path(low_cell, high_cell, 16),
        Err(NavigationError::Unreachable)
    );
}

#[test]
fn baked_route_drives_a_navigation_follower() {
    let mut scene = SceneGraph::new(32);
    spawn_floor_cells(&mut scene, 0, 9, 0, 3, 0.0, 1.0);
    let mesh = bake(&scene, settings(10, 4)).expect("bake");
    assert_eq!(mesh.polygon_count(), 1);
    let character = spawn_character(&mut scene, [1.5, 0.1, 2.5]);
    let mut follower = NavigationFollower::from_route(
        &scene,
        character,
        &NpcRoute::new(
            mesh.waypoints([1.5, 0.0, 2.5], [8.5, 0.0, 2.5], 32)
                .unwrap(),
        )
        .expect("route"),
    )
    .expect("follower");
    let mut physics = CharacterPhysics::new(&scene, 1, 8);
    let mut input = player_input().expect("input");
    for _ in 0..400 {
        step_navigation_followers(
            &mut physics,
            &mut scene,
            &mut input,
            1.0 / 60.0,
            std::slice::from_mut(&mut follower),
        )
        .expect("step");
        if follower.is_finished() {
            break;
        }
    }
    assert!(follower.is_finished());
    let position = scene.local(character).expect("local").translation;
    assert!((position.x - 8.5).abs() < 0.1, "x={}", position.x);
    assert!((position.z - 2.5).abs() < 0.1, "z={}", position.z);
}

fn synthetic_cells(width: usize, depth: usize, heights: &[Option<f32>]) -> Vec<CellSample> {
    assert_eq!(heights.len(), width * depth);
    heights
        .iter()
        .map(|height| CellSample {
            walkable: height.is_some(),
            elevation: height.unwrap_or(0.0),
            area: None,
        })
        .collect()
}

/// Asserts that every positive-length boundary overlap between two rectangles
/// is a full shared edge of both (no T-junction survives conforming).
fn assert_no_t_junctions(rects: &[Rect]) {
    let edges = edge_map(rects);
    for (index, rect) in rects.iter().enumerate() {
        for (other_index, other) in rects.iter().enumerate() {
            if index == other_index {
                continue;
            }
            if (rect.z1 == other.z0 || rect.z0 == other.z1)
                && rect.x0.max(other.x0) < rect.x1.min(other.x1)
            {
                let z = if rect.z1 == other.z0 {
                    rect.z1
                } else {
                    rect.z0
                };
                let key = EdgeKey::new((rect.x0, z), (rect.x1, z));
                assert_eq!(
                    edges.get(&key).map_or(0, Vec::len),
                    2,
                    "horizontal T-junction at {key:?} for rect {rect:?}"
                );
            }
            if (rect.x1 == other.x0 || rect.x0 == other.x1)
                && rect.z0.max(other.z0) < rect.z1.min(other.z1)
            {
                let x = if rect.x1 == other.x0 {
                    rect.x1
                } else {
                    rect.x0
                };
                let key = EdgeKey::new((x, rect.z0), (x, rect.z1));
                assert_eq!(
                    edges.get(&key).map_or(0, Vec::len),
                    2,
                    "vertical T-junction at {key:?} for rect {rect:?}"
                );
            }
        }
    }
}

#[test]
fn t_junctions_are_split_until_shared_boundaries_are_full_edges() {
    // A comb: full-width rows alternate with a left-two-column shelf.
    let width = 5;
    let depth = 4;
    let mut heights = vec![None; width * depth];
    for z in 0..depth {
        for x in 0..width {
            if z % 2 == 0 || x < 2 {
                heights[z * width + x] = Some(0.0);
            }
        }
    }
    let cells = synthetic_cells(width, depth, &heights);
    let settings = navigation(width, depth);
    let geometry = GridGeometry {
        cells: &cells,
        width,
        depth,
        origin_x: 0.0,
        origin_z: 0.0,
        cell_size: 1.0,
        settings,
        ledge_drop_height: 0.0,
    };
    let mut rects = geometry.decompose();
    assert_eq!(rects.len(), 4, "one greedy rectangle per row run");
    conform_rects(&geometry, &mut rects, 64).expect("conform");
    assert_eq!(rects.len(), 6, "long shelves split at the shelf ends");
    assert_no_t_junctions(&rects);
    let edges = edge_map(&rects);
    for (key, entries) in &edges {
        assert!(
            entries.len() <= 2,
            "edge {key:?} shared by three rectangles"
        );
        if entries.len() == 2 {
            let mask = geometry.boundary_mask(*key);
            assert!(mask.iter().all(|connected| *connected));
        }
    }
}

#[test]
fn mixed_step_boundaries_are_split_until_uniform() {
    // Row 0 is flat at y=0; row 1 rises 0.125 per cell (dyadic, so the f32
    // differences are exact). With a 0.125 m step limit only the first cell
    // pair is connected, so the shared boundary is mixed.
    let width = 6;
    let depth = 2;
    let mut heights = vec![Some(0.0); width * depth];
    for x in 0..width {
        heights[width + x] = Some(0.125 * (x + 1) as f32);
    }
    let cells = synthetic_cells(width, depth, &heights);
    let mut settings = navigation(width, depth);
    settings.max_step_height = 0.125;
    let geometry = GridGeometry {
        cells: &cells,
        width,
        depth,
        origin_x: 0.0,
        origin_z: 0.0,
        cell_size: 1.0,
        settings,
        ledge_drop_height: 0.0,
    };
    let mut rects = geometry.decompose();
    assert_eq!(rects.len(), 2);
    assert_eq!(
        geometry.boundary_mask(EdgeKey::new((0, 1), (6, 1))),
        vec![true, false, false, false, false, false]
    );
    conform_rects(&geometry, &mut rects, 64).expect("conform");
    assert_eq!(
        rects.len(),
        4,
        "both sides split at the connectivity transition"
    );
    assert_no_t_junctions(&rects);
    let mut connected = Vec::new();
    for (key, entries) in edge_map(&rects) {
        if entries.len() != 2 {
            continue;
        }
        let mask = geometry.boundary_mask(key);
        assert!(
            mask.iter().all(|connected| *connected) || mask.iter().all(|connected| !*connected),
            "boundary {key:?} is still mixed: {mask:?}"
        );
        if mask.iter().all(|connected| *connected) {
            connected.push(key);
        }
    }
    let horizontal: Vec<EdgeKey> = connected
        .into_iter()
        .filter(|key| key.a.1 == key.b.1)
        .collect();
    assert_eq!(horizontal, vec![EdgeKey::new((0, 1), (1, 1))]);
}

#[test]
fn disconnected_walkable_islands_bake_independent_polygons() {
    let mut scene = SceneGraph::new(32);
    spawn_floor_cells(&mut scene, 1, 3, 1, 3, 0.0, 1.0);
    spawn_floor_cells(&mut scene, 6, 8, 1, 3, 0.0, 1.0);
    let mesh = bake(&scene, settings(10, 5)).expect("bake");
    assert_eq!(mesh.bake_metadata().unwrap().walkable_cells, 2);
    assert_eq!(mesh.polygon_count(), 2);
    assert_eq!(
        mesh.find_path([2.5, 0.0, 2.5], [7.5, 0.0, 2.5], 32),
        Err(NavigationError::Unreachable)
    );
}

#[test]
fn baking_is_read_only_and_leaves_the_navigation_fingerprint_stable() {
    let scene = flat_room_scene();
    let mut budget = SupportQueryBudget::new(65_536).expect("budget");
    let mut runtime =
        NavigationRuntime::from_scene(&scene, |_| None, &mut budget).expect("runtime");
    let before = runtime.fingerprint().expect("fingerprint");
    let mesh = bake(&scene, settings(9, 7)).expect("bake");
    assert!(mesh.is_baked());
    assert_eq!(runtime.fingerprint(), Some(before));
    let mut refresh_budget = SupportQueryBudget::new(65_536).expect("budget");
    let refresh = runtime
        .refresh(&scene, |_| None, &mut refresh_budget)
        .expect("refresh");
    assert_eq!(refresh.state, NavigationRefreshState::Unchanged);
    assert_eq!(runtime.fingerprint(), Some(before));
}

fn next_random(state: &mut u64) -> u64 {
    let mut value = *state;
    value ^= value << 13;
    value ^= value >> 7;
    value ^= value << 17;
    *state = value;
    value
}

/// Randomized small heightfields: the polygon portal graph must connect
/// exactly the cell pairs the grid's 4-neighbour step/slope graph connects.
#[expect(
    clippy::too_many_lines,
    reason = "one self-contained randomized property oracle for grid connectivity"
)]
#[test]
fn random_heightfields_preserve_grid_connectivity() {
    const WIDTH: usize = 5;
    const DEPTH: usize = 4;
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut completed = 0_usize;
    let mut skipped_crossing = 0_usize;
    for _case in 0..160 {
        let mut heights = vec![None; WIDTH * DEPTH];
        for slot in &mut heights {
            if next_random(&mut state) % 100 < 62 {
                *slot = Some((next_random(&mut state) % 4) as f32 * 0.1);
            }
        }
        let cells = synthetic_cells(WIDTH, DEPTH, &heights);
        let mut settings = navigation(WIDTH, DEPTH);
        settings.max_step_height = 0.15;
        let geometry = GridGeometry {
            cells: &cells,
            width: WIDTH,
            depth: DEPTH,
            origin_x: 0.0,
            origin_z: 0.0,
            cell_size: 1.0,
            settings,
            ledge_drop_height: 0.0,
        };
        let mut rects = geometry.decompose();
        if rects.is_empty() {
            continue;
        }
        conform_rects(&geometry, &mut rects, 256).expect("conform");
        assert_no_t_junctions(&rects);
        let Ok(baked) = build_polygons(&geometry, &rects, 256) else {
            skipped_crossing += 1;
            continue;
        };
        let mesh = NavMesh::new(baked.polygons.clone(), 256).expect("baked polygons validate");
        // Grid 4-neighbour connectivity (both-direction step rule).
        let mut component = [usize::MAX; WIDTH * DEPTH];
        let mut count = 0_usize;
        for start in 0..WIDTH * DEPTH {
            if heights[start].is_none() || component[start] != usize::MAX {
                continue;
            }
            let mut stack = vec![start];
            component[start] = count;
            while let Some(index) = stack.pop() {
                let x = index % WIDTH;
                let z = index / WIDTH;
                let mut push = |nx: usize, nz: usize| {
                    let next = nz * WIDTH + nx;
                    if heights[next].is_some()
                        && component[next] == usize::MAX
                        && geometry.edge_connected(x, z, nx, nz)
                    {
                        component[next] = count;
                        stack.push(next);
                    }
                };
                if x > 0 {
                    push(x - 1, z);
                }
                if x + 1 < WIDTH {
                    push(x + 1, z);
                }
                if z > 0 {
                    push(x, z - 1);
                }
                if z + 1 < DEPTH {
                    push(x, z + 1);
                }
            }
            count += 1;
        }
        // Cell-centre points sit within plane tolerance of their rectangle.
        let mut points = vec![[0.0_f32; 3]; WIDTH * DEPTH];
        let walkable: Vec<usize> = (0..WIDTH * DEPTH)
            .filter(|index| heights[*index].is_some())
            .collect();
        for &index in &walkable {
            let x = index % WIDTH;
            let z = index / WIDTH;
            let elevation = heights[index].expect("walkable");
            points[index] = [x as f32 + 0.5, elevation, z as f32 + 0.5];
            assert!(
                mesh.polygon_at(points[index]).is_some(),
                "cell ({x},{z}) at {elevation} lies in no baked polygon"
            );
        }
        for (position, &first) in walkable.iter().enumerate() {
            for &second in &walkable[position + 1..] {
                let expected = component[first] == component[second];
                let actual = mesh
                    .find_path(points[first], points[second], SceneNavMesh::MAX_EXPANDED)
                    .is_ok();
                assert_eq!(
                    actual, expected,
                    "case {_case}: cells {first} and {second} disagree: heights={heights:?} rects={rects:?}"
                );
            }
        }
        completed += 1;
    }
    assert!(
        completed > 50,
        "only {completed} random heightfields completed"
    );
    assert!(
        skipped_crossing < completed,
        "too many crossing-profile skips: {skipped_crossing}"
    );
}
