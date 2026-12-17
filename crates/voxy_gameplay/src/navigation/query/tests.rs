use super::*;
use crate::navigation::{SceneNavigationGrid, SceneNavigationSettings};
use crate::{BoxCollider, SupportQueryBudget};
use glam::{DVec2, DVec3, Vec3};
use voxy_navigation::{Cell, NavLink};
use voxy_scene::{SceneGraph, Transform};

fn spawn_box(scene: &mut SceneGraph, center: Vec3, half_extents: [f32; 3]) {
    let node = scene
        .spawn(
            None,
            Transform {
                translation: center,
                ..Default::default()
            },
        )
        .unwrap();
    scene
        .insert_component(node, BoxCollider { half_extents })
        .unwrap();
}

fn settings(width: usize, depth: usize) -> SceneNavigationSettings {
    SceneNavigationSettings {
        origin: DVec2::ZERO,
        width,
        depth,
        cell_size: 1.0,
        floor_y: [-0.1, 0.2],
        max_step_height: 0.02,
        max_slope_tan: 0.6,
        min_clearance: 0.4,
    }
}

fn flat_grid(width: usize, depth: usize, blockers: &[(usize, usize)]) -> SceneNavigationGrid {
    let mut scene = SceneGraph::new(64);
    spawn_box(
        &mut scene,
        Vec3::new(width as f32 / 2.0, -0.25, depth as f32 / 2.0),
        [width as f32 / 2.0, 0.25, depth as f32 / 2.0],
    );
    for &(x, z) in blockers {
        spawn_box(
            &mut scene,
            Vec3::new(x as f32 + 0.5, 1.0, z as f32 + 0.5),
            [0.5, 1.0, 0.5],
        );
    }
    SceneNavigationGrid::build(
        &scene,
        settings(width, depth),
        width * depth,
        64,
        &mut SupportQueryBudget::new(4096).unwrap(),
    )
    .unwrap()
}

fn cell(x: usize, y: usize) -> Cell {
    Cell { x, y }
}

fn centre(x: usize, z: usize, y: f64) -> DVec3 {
    DVec3::new(x as f64 + 0.5, y, z as f64 + 0.5)
}

#[test]
fn sample_position_snaps_to_the_nearest_walkable_cell_centre() {
    let grid = flat_grid(3, 1, &[(1, 0)]);
    assert_eq!(
        grid.walkable_elevations().unwrap(),
        vec![Some(0.0), None, Some(0.0)]
    );
    let on_cell = grid.sample_position(centre(0, 0, 0.0), 0.0).unwrap();
    assert_eq!(on_cell.position, [0.5, 0.0, 0.5]);
    assert_eq!(on_cell.distance, 0.0);
    assert_eq!(on_cell.normal, [0.0, 1.0, 0.0]);

    // Blocked centre: both neighbours are exactly 1.0 away; the row-major
    // first cell (x = 0) wins deterministically.
    let tie = grid.sample_position(centre(1, 0, 0.0), 1.0).unwrap();
    assert_eq!(tie.position, [0.5, 0.0, 0.5]);
    assert!((tie.distance - 1.0).abs() < 1e-9);
    assert!(grid.sample_position(centre(1, 0, 0.0), 0.99).is_none());
    assert_eq!(tie, grid.sample_position(centre(1, 0, 0.0), 1.0).unwrap());

    let nearer = grid
        .sample_position(DVec3::new(1.25, 0.0, 0.5), 0.75)
        .unwrap();
    assert_eq!(nearer.position, [0.5, 0.0, 0.5]);
    assert!((nearer.distance - 0.75).abs() < 1e-9);

    // The sampled floor elevation participates in the 3D distance.
    let above = grid.sample_position(centre(2, 0, 0.5), 0.5).unwrap();
    assert_eq!(above.position, [2.5, 0.0, 0.5]);
    assert!((above.distance - 0.5).abs() < 1e-9);
    assert!(grid.sample_position(centre(2, 0, 0.5), 0.49).is_none());

    assert!(
        grid.sample_position(DVec3::new(f64::NAN, 0.0, 0.5), 1.0)
            .is_none()
    );
    assert!(grid.sample_position(centre(0, 0, 0.0), -1.0).is_none());
    assert!(
        grid.sample_position(centre(0, 0, 0.0), f64::INFINITY)
            .is_none()
    );
}

#[test]
fn sample_position_uses_the_sampled_floor_elevation() {
    let mut scene = SceneGraph::new(32);
    spawn_box(&mut scene, Vec3::new(0.5, -0.25, 0.5), [0.5, 0.25, 0.5]);
    spawn_box(&mut scene, Vec3::new(1.5, -0.15, 0.5), [0.5, 0.25, 0.5]);
    let mut stepped = settings(2, 1);
    stepped.max_step_height = 0.45;
    let grid = SceneNavigationGrid::build(
        &scene,
        stepped,
        2,
        16,
        &mut SupportQueryBudget::new(512).unwrap(),
    )
    .unwrap();
    let elevations = grid.walkable_elevations().unwrap();
    assert_eq!(elevations[0], Some(0.0));
    assert!((elevations[1].unwrap() - 0.1).abs() < 1e-6);
    let raised = grid
        .sample_position(DVec3::new(1.5, 0.3, 0.5), 0.25)
        .unwrap();
    assert!((raised.position[0] - 1.5).abs() < 1e-9);
    assert!((raised.position[1] - 0.1).abs() < 1e-6);
    assert!((raised.position[2] - 0.5).abs() < 1e-9);
    assert!((raised.distance - 0.2).abs() < 1e-5);
    let flat = grid
        .sample_position(DVec3::new(0.5, 0.0, 0.5), 0.0)
        .unwrap();
    assert_eq!(flat.position, [0.5, 0.0, 0.5]);
    assert_eq!(flat.distance, 0.0);
}

#[test]
fn raycast_reports_blocked_cells_off_grid_and_walkable_segments() {
    let grid = flat_grid(3, 1, &[(1, 0)]);
    let blocked = grid.raycast(centre(0, 0, 0.0), centre(2, 0, 0.0));
    assert!(blocked.hit);
    assert_eq!(blocked.point, [1.0, 0.0, 0.5]);
    assert_eq!(blocked.normal, [-1.0, 0.0, 0.0]);
    assert!((blocked.distance - 0.5).abs() < 1e-9);

    let reverse = grid.raycast(centre(2, 0, 0.0), centre(0, 0, 0.0));
    assert!(reverse.hit);
    assert_eq!(reverse.point, [2.0, 0.0, 0.5]);
    assert_eq!(reverse.normal, [1.0, 0.0, 0.0]);
    assert!((reverse.distance - 0.5).abs() < 1e-9);

    let clear = grid.raycast(DVec3::new(0.2, 0.0, 0.5), DVec3::new(0.8, 0.0, 0.5));
    assert!(!clear.hit);
    assert_eq!(clear.point, [0.8, 0.0, 0.5]);
    assert_eq!(clear.normal, [0.0; 3]);
    assert!((clear.distance - 0.6).abs() < 1e-9);

    let off_grid = grid.raycast(centre(2, 0, 0.0), DVec3::new(3.5, 0.0, 0.5));
    assert!(off_grid.hit);
    assert_eq!(off_grid.point, [3.0, 0.0, 0.5]);
    assert_eq!(off_grid.normal, [-1.0, 0.0, 0.0]);
    assert!((off_grid.distance - 0.5).abs() < 1e-9);

    let off_grid_start = grid.raycast(DVec3::new(3.5, 0.0, 0.5), centre(2, 0, 0.0));
    assert!(off_grid_start.hit);
    assert_eq!(off_grid_start.point, [3.5, 0.0, 0.5]);
    assert_eq!(off_grid_start.normal, [0.0; 3]);
    assert_eq!(off_grid_start.distance, 0.0);

    let blocked_start = grid.raycast(centre(1, 0, 0.0), centre(2, 0, 0.0));
    assert!(blocked_start.hit);
    assert_eq!(blocked_start.point, [1.5, 0.0, 0.5]);
    assert_eq!(blocked_start.distance, 0.0);

    let invalid = grid.raycast(DVec3::new(f64::NAN, 0.0, 0.0), centre(0, 0, 0.0));
    assert!(invalid.hit);
    assert_eq!(invalid.point, [0.0; 3]);
    assert_eq!(invalid.distance, 0.0);
    assert_eq!(invalid.normal, [0.0; 3]);
}

#[test]
fn raycast_requires_legal_steps_and_refuses_blocked_corners() {
    let corner_blocked = flat_grid(3, 3, &[(1, 0)]);
    let corner = corner_blocked.raycast(centre(0, 0, 0.0), centre(2, 2, 0.0));
    assert!(corner.hit);
    assert_eq!(corner.point, [1.0, 0.0, 1.0]);
    assert_eq!(corner.normal, [-1.0, 0.0, 0.0]);

    // Both orthogonal neighbours stay walkable but the diagonal cell is
    // blocked: the exact corner is still refused.
    let diagonal_blocked = flat_grid(3, 3, &[(1, 1)]);
    let diagonal = diagonal_blocked.raycast(centre(0, 0, 0.0), centre(2, 2, 0.0));
    assert!(diagonal.hit);
    assert_eq!(diagonal.point, [1.0, 0.0, 1.0]);
    assert!((diagonal.normal[0] + std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-9);
    assert!((diagonal.normal[2] + std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-9);

    let open = flat_grid(3, 3, &[]);
    let diagonal = open.raycast(centre(0, 0, 0.0), centre(2, 2, 0.0));
    assert!(!diagonal.hit);
    assert_eq!(diagonal.point, [2.5, 0.0, 2.5]);

    // A cliff (step-height violation) is an obstruction even though both
    // cells are individually standable.
    let mut scene = SceneGraph::new(32);
    spawn_box(&mut scene, Vec3::new(0.5, -0.25, 0.5), [0.5, 0.25, 0.5]);
    spawn_box(&mut scene, Vec3::new(1.5, 0.5, 0.5), [0.5, 0.5, 0.5]);
    let mut cliff_settings = settings(2, 1);
    cliff_settings.floor_y = [-0.1, 1.2];
    cliff_settings.max_step_height = 0.45;
    let cliff = SceneNavigationGrid::build(
        &scene,
        cliff_settings,
        2,
        16,
        &mut SupportQueryBudget::new(512).unwrap(),
    )
    .unwrap();
    assert_eq!(
        cliff.walkable_elevations().unwrap(),
        vec![Some(0.0), Some(1.0)]
    );
    let step = cliff.raycast(centre(0, 0, 0.0), centre(1, 0, 0.0));
    assert!(step.hit);
    assert_eq!(step.point, [1.0, 0.0, 0.5]);
    assert_eq!(step.normal, [-1.0, 0.0, 0.0]);
    assert!((step.distance - 0.5).abs() < 1e-9);
}

#[test]
fn find_closest_edge_returns_walkable_boundary_points_and_outward_normals() {
    let grid = flat_grid(3, 1, &[(1, 0)]);
    let near_blocker = grid
        .find_closest_edge(DVec3::new(0.9, 0.0, 0.5), 0.5)
        .unwrap();
    assert_eq!(near_blocker.point, [1.0, 0.0, 0.5]);
    assert_eq!(near_blocker.normal, [1.0, 0.0, 0.0]);
    assert!((near_blocker.distance - 0.1).abs() < 1e-9);

    let near_neighbour = grid
        .find_closest_edge(DVec3::new(1.25, 0.0, 0.5), 0.5)
        .unwrap();
    assert_eq!(near_neighbour.point, [1.0, 0.0, 0.5]);
    assert_eq!(near_neighbour.normal, [1.0, 0.0, 0.0]);
    assert!((near_neighbour.distance - 0.25).abs() < 1e-9);

    // Exactly between the two walkable cells: both boundaries are 0.5 away;
    // the row-major first boundary (cell 0's right side) wins.
    let tie = grid.find_closest_edge(centre(1, 0, 0.0), 0.5).unwrap();
    assert_eq!(tie.point, [1.0, 0.0, 0.5]);
    assert_eq!(tie.normal, [1.0, 0.0, 0.0]);
    assert!((tie.distance - 0.5).abs() < 1e-9);

    let outer = grid
        .find_closest_edge(DVec3::new(2.9, 0.0, 0.5), 0.5)
        .unwrap();
    assert_eq!(outer.point, [3.0, 0.0, 0.5]);
    assert_eq!(outer.normal, [1.0, 0.0, 0.0]);
    assert!((outer.distance - 0.1).abs() < 1e-9);

    let raised = grid
        .find_closest_edge(DVec3::new(0.5, 0.5, 0.5), 0.75)
        .unwrap();
    assert_eq!(raised.point, [0.0, 0.0, 0.5]);
    assert_eq!(raised.normal, [-1.0, 0.0, 0.0]);
    assert!((raised.distance - 0.5_f64.hypot(0.5)).abs() < 1e-9);
    assert!(
        grid.find_closest_edge(DVec3::new(0.5, 0.5, 0.5), 0.7)
            .is_none()
    );

    assert!(
        grid.find_closest_edge(DVec3::new(f64::NAN, 0.0, 0.5), 1.0)
            .is_none()
    );
    assert!(
        grid.find_closest_edge(DVec3::new(0.5, 0.0, 0.5), -1.0)
            .is_none()
    );
}

#[test]
fn find_closest_edge_treats_a_cliff_edge_as_a_boundary() {
    let mut scene = SceneGraph::new(32);
    spawn_box(&mut scene, Vec3::new(0.5, -0.25, 0.5), [0.5, 0.25, 0.5]);
    spawn_box(&mut scene, Vec3::new(1.5, 0.5, 0.5), [0.5, 0.5, 0.5]);
    let mut cliff_settings = settings(2, 1);
    cliff_settings.floor_y = [-0.1, 1.2];
    cliff_settings.max_step_height = 0.45;
    let cliff = SceneNavigationGrid::build(
        &scene,
        cliff_settings,
        2,
        16,
        &mut SupportQueryBudget::new(512).unwrap(),
    )
    .unwrap();
    let edge = cliff
        .find_closest_edge(DVec3::new(0.9, 0.0, 0.5), 0.5)
        .unwrap();
    assert_eq!(edge.point, [1.0, 0.0, 0.5]);
    assert_eq!(edge.normal, [1.0, 0.0, 0.0]);
    assert!((edge.distance - 0.1).abs() < 1e-9);
}

#[test]
fn path_status_complete_matches_waypoints_and_budget_returns_partial() {
    let grid = flat_grid(4, 1, &[]);
    let start = centre(0, 0, 0.0);
    let goal = centre(3, 0, 0.0);
    let expected = grid.waypoints(cell(0, 0), cell(3, 0), 8).unwrap();
    let complete = grid.path_status(start, goal, 8);
    assert_eq!(complete.status, NavPathStatus::Complete);
    assert_eq!(
        complete.waypoints,
        expected.iter().map(DVec3::to_array).collect::<Vec<_>>()
    );
    assert_eq!(complete.expanded, 3);
    assert_eq!(complete, grid.path_status(start, goal, 8));
    assert_eq!(complete, grid.path_status_cells(cell(0, 0), cell(3, 0), 8));

    let zero = grid.path_status(start, goal, 0);
    assert_eq!(zero.status, NavPathStatus::Partial);
    assert_eq!(zero.waypoints, vec![[0.5, 0.0, 0.5]]);
    assert_eq!(zero.expanded, 0);

    let budget_two = grid.path_status(start, goal, 2);
    assert_eq!(budget_two.status, NavPathStatus::Partial);
    assert_eq!(budget_two.expanded, 2);
    assert_eq!(
        budget_two.waypoints,
        vec![[0.5, 0.0, 0.5], [1.5, 0.0, 0.5], [2.5, 0.0, 0.5]]
    );

    let same = grid.path_status(start, start, 0);
    assert_eq!(same.status, NavPathStatus::Complete);
    // Mirrors `waypoints(cell, cell) -> [cell centre]` for the grid.
    assert_eq!(same.waypoints, vec![[0.5, 0.0, 0.5]]);
    assert_eq!(same.expanded, 0);
}

#[test]
fn path_status_unreachable_blocked_and_out_of_range_semantics() {
    let grid = flat_grid(4, 1, &[(1, 0)]);
    let start = centre(0, 0, 0.0);
    let goal = centre(3, 0, 0.0);
    let partial = grid.path_status(start, goal, 8);
    assert_eq!(partial.status, NavPathStatus::Partial);
    assert_eq!(partial.waypoints, vec![[0.5, 0.0, 0.5]]);
    assert_eq!(partial.expanded, 1);

    let blocked_goal = grid.path_status(start, centre(1, 0, 0.0), 8);
    assert_eq!(blocked_goal.status, NavPathStatus::Invalid);
    assert!(blocked_goal.waypoints.is_empty());
    assert_eq!(blocked_goal.expanded, 0);

    assert_eq!(
        grid.path_status(centre(1, 0, 0.0), goal, 8).status,
        NavPathStatus::Invalid
    );
    assert_eq!(
        grid.path_status(start, DVec3::new(4.5, 0.0, 0.5), 8).status,
        NavPathStatus::Invalid
    );
    assert_eq!(
        grid.path_status(DVec3::new(f64::NAN, 0.0, 0.5), goal, 8)
            .status,
        NavPathStatus::Invalid
    );

    // An explicit off-mesh link is honoured by path status exactly like by
    // waypoints, while the geometric raycast still sees the blocked cell.
    let mut linked = flat_grid(4, 1, &[(1, 0)]);
    linked
        .add_off_mesh_link(NavLink::new(cell(0, 0), cell(3, 0), 2.0, true).unwrap())
        .unwrap();
    let expected = linked.waypoints(cell(0, 0), cell(3, 0), 8).unwrap();
    let with_link = linked.path_status(start, goal, 8);
    assert_eq!(with_link.status, NavPathStatus::Complete);
    assert_eq!(
        with_link.waypoints,
        expected.iter().map(DVec3::to_array).collect::<Vec<_>>()
    );
    assert_eq!(with_link.waypoints, vec![[0.5, 0.0, 0.5], [3.5, 0.0, 0.5]]);
    assert_eq!(with_link.expanded, 1);
    assert!(linked.raycast(start, goal).hit);
}
