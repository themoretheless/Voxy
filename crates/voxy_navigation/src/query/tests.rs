use super::*;
use crate::{Cell, HeightfieldNavGrid, NavLink, NavigationError};

fn cell(x: usize, y: usize) -> Cell {
    Cell { x, y }
}

fn flat(width: usize, height: usize) -> HeightfieldNavGrid {
    HeightfieldNavGrid::new(width, height, width * height, 1.0, 0.45, 0.6, 1.8).unwrap()
}

#[test]
fn step_between_mirrors_cardinal_diagonal_and_step_rules() {
    let mut grid = flat(3, 3);
    assert!(grid.step_between(cell(0, 0), cell(1, 0)));
    assert!(grid.step_between(cell(0, 0), cell(0, 1)));
    assert!(grid.step_between(cell(0, 0), cell(1, 1)));
    assert!(grid.step_between(cell(0, 0), cell(0, 0)));
    assert!(!grid.step_between(cell(0, 0), cell(2, 0)));
    assert!(!grid.step_between(cell(3, 0), cell(2, 0)));
    assert!(!grid.step_between(cell(0, 0), cell(3, 0)));

    // Blocking an orthogonal neighbour forbids the diagonal step, exactly as
    // the A* corner rule does.
    grid.set_span(cell(1, 0), 0.0, 3.0, true).unwrap();
    assert!(!grid.step_between(cell(0, 0), cell(1, 1)));
    assert!(!grid.step_between(cell(0, 0), cell(1, 0)));
    assert!(grid.step_between(cell(0, 0), cell(0, 1)));

    let mut climb = flat(2, 1);
    climb.set_span(cell(1, 0), 1.0, 3.0, false).unwrap();
    assert!(climb.step_between(cell(1, 0), cell(1, 0)));
    assert!(!climb.step_between(cell(0, 0), cell(1, 0)));
    climb.set_span(cell(1, 0), 0.3, 3.0, false).unwrap();
    assert!(climb.step_between(cell(0, 0), cell(1, 0)));
    climb.set_span(cell(1, 0), 0.3, 0.5, false).unwrap();
    assert!(!climb.step_between(cell(0, 0), cell(1, 0)));
}

#[test]
fn complete_path_status_matches_find_path_3d_and_reports_expansions() {
    let grid = flat(4, 1);
    let path = grid.find_path_3d(cell(0, 0), cell(3, 0), 8).unwrap();
    let status = grid.path_status(cell(0, 0), cell(3, 0), 8);
    assert_eq!(status.status, NavPathStatus::Complete);
    assert_eq!(status.cells, path.cells);
    assert_eq!(status.expanded, path.expanded);
    assert_eq!(status.expanded, 3);
    assert_eq!(
        status.cells,
        vec![cell(0, 0), cell(1, 0), cell(2, 0), cell(3, 0)]
    );
    assert_eq!(status, grid.path_status(cell(0, 0), cell(3, 0), 8));
}

#[test]
fn budget_and_unreachable_paths_return_deterministic_partial_paths() {
    let grid = flat(4, 1);
    let zero = grid.path_status(cell(0, 0), cell(3, 0), 0);
    assert_eq!(zero.status, NavPathStatus::Partial);
    assert_eq!(zero.cells, vec![cell(0, 0)]);
    assert_eq!(zero.expanded, 0);

    let two = grid.path_status(cell(0, 0), cell(3, 0), 2);
    assert_eq!(two.status, NavPathStatus::Partial);
    assert_eq!(two.cells, vec![cell(0, 0), cell(1, 0), cell(2, 0)]);
    assert_eq!(two.expanded, 2);

    let full = grid.path_status(cell(0, 0), cell(3, 0), 3);
    assert_eq!(full.status, NavPathStatus::Complete);
    assert_eq!(full.expanded, 3);

    let mut walled = flat(4, 1);
    walled.set_span(cell(1, 0), 0.0, 3.0, true).unwrap();
    let unreachable = walled.path_status(cell(0, 0), cell(3, 0), 8);
    assert_eq!(unreachable.status, NavPathStatus::Partial);
    assert_eq!(unreachable.cells, vec![cell(0, 0)]);
    assert_eq!(unreachable.expanded, 1);
    assert_eq!(
        unreachable,
        walled.path_status(cell(0, 0), cell(3, 0), 8),
        "partial outcome is deterministic"
    );
}

#[test]
fn blocked_or_out_of_range_endpoints_are_invalid() {
    let mut grid = flat(4, 1);
    grid.set_span(cell(1, 0), 0.0, 3.0, true).unwrap();
    let blocked_goal = grid.path_status(cell(0, 0), cell(1, 0), 8);
    assert_eq!(blocked_goal.status, NavPathStatus::Invalid);
    assert!(blocked_goal.cells.is_empty());
    assert_eq!(blocked_goal.expanded, 0);
    let blocked_start = grid.path_status(cell(1, 0), cell(3, 0), 8);
    assert_eq!(blocked_start.status, NavPathStatus::Invalid);
    let out_of_range = grid.path_status(cell(0, 0), cell(4, 0), 8);
    assert_eq!(out_of_range.status, NavPathStatus::Invalid);
    assert_eq!(
        grid.path_status(cell(4, 0), cell(0, 0), 8).status,
        NavPathStatus::Invalid
    );

    let mut low = flat(3, 1);
    low.set_span(cell(1, 0), 0.0, 0.5, false).unwrap();
    assert_eq!(
        low.path_status(cell(0, 0), cell(1, 0), 8).status,
        NavPathStatus::Invalid
    );
    assert_eq!(low.walkable_elevation(cell(1, 0)).unwrap(), None);
}

#[test]
fn same_cell_is_complete_with_zero_budget() {
    let grid = flat(3, 2);
    let status = grid.path_status(cell(2, 1), cell(2, 1), 0);
    assert_eq!(status.status, NavPathStatus::Complete);
    assert_eq!(status.cells, vec![cell(2, 1)]);
    assert_eq!(status.expanded, 0);
}

#[test]
fn off_mesh_links_and_cost_multipliers_match_find_path_3d() {
    let mut linked = flat(4, 1);
    linked.set_span(cell(1, 0), 0.0, 3.0, true).unwrap();
    linked.set_span(cell(2, 0), 0.0, 3.0, true).unwrap();
    linked
        .add_link(NavLink::new(cell(0, 0), cell(3, 0), 2.0, true).unwrap())
        .unwrap();
    let path = linked.find_path_3d(cell(0, 0), cell(3, 0), 8).unwrap();
    let status = linked.path_status(cell(0, 0), cell(3, 0), 8);
    assert_eq!(status.status, NavPathStatus::Complete);
    assert_eq!(status.cells, path.cells);
    assert_eq!(status.cells, vec![cell(0, 0), cell(3, 0)]);
    assert_eq!(status.expanded, path.expanded);

    let mut weighted = flat(3, 2);
    weighted.set_cost_multiplier(cell(1, 0), 50.0).unwrap();
    let path = weighted.find_path_3d(cell(0, 0), cell(2, 0), 64).unwrap();
    let status = weighted.path_status(cell(0, 0), cell(2, 0), 64);
    assert_eq!(status.status, NavPathStatus::Complete);
    assert_eq!(status.cells, path.cells);
    assert_eq!(status.expanded, path.expanded);
    assert!(!path.cells.contains(&cell(1, 0)));
}

#[test]
fn complete_status_matches_find_path_3d_across_small_maps() {
    let mut grid = flat(4, 3);
    grid.set_span(cell(1, 0), 0.0, 3.0, true).unwrap();
    grid.set_span(cell(2, 1), 0.0, 3.0, true).unwrap();
    grid.set_cost_multiplier(cell(1, 2), 20.0).unwrap();
    for sy in 0..3 {
        for sx in 0..4 {
            for gy in 0..3 {
                for gx in 0..4 {
                    let start = cell(sx, sy);
                    let goal = cell(gx, gy);
                    let status = grid.path_status(start, goal, 100);
                    match grid.find_path_3d(start, goal, 100) {
                        Ok(path) => {
                            assert_eq!(status.status, NavPathStatus::Complete);
                            assert_eq!(status.cells, path.cells);
                            assert_eq!(status.expanded, path.expanded);
                        }
                        Err(NavigationError::BlockedEndpoint | NavigationError::InvalidCell) => {
                            assert_eq!(status.status, NavPathStatus::Invalid);
                            assert!(status.cells.is_empty());
                        }
                        Err(NavigationError::Unreachable | NavigationError::BudgetExceeded) => {
                            assert_eq!(status.status, NavPathStatus::Partial);
                            assert_eq!(status.cells.first(), Some(&start));
                        }
                        Err(error) => panic!("unexpected find_path_3d error: {error:?}"),
                    }
                }
            }
        }
    }
}
