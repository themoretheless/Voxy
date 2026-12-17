use crate::NavigationError;
use crate::navmesh::{NavMesh, NavPolygon};
use crate::query::NavPathStatus;

fn quad(x0: f32, x1: f32, z0: f32, z1: f32) -> NavPolygon {
    NavPolygon {
        vertices: vec![[x0, 0.0, z0], [x1, 0.0, z0], [x1, 0.0, z1], [x0, 0.0, z1]],
    }
}

fn strip() -> NavMesh {
    NavMesh::new(
        vec![
            quad(0.0, 1.0, 0.0, 1.0),
            quad(1.0, 2.0, 0.0, 1.0),
            quad(2.0, 3.0, 0.0, 1.0),
        ],
        8,
    )
    .unwrap()
}

fn waypoints(points: &[[f32; 3]]) -> Vec<[f64; 3]> {
    points.iter().map(|point| point.map(f64::from)).collect()
}

fn pt(point: [f32; 3]) -> [f64; 3] {
    point.map(f64::from)
}

fn close(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|axis| (a[axis] - b[axis]).abs() <= 1e-6)
}

#[test]
fn sample_position_projects_inside_outside_and_above_polygons() {
    let mesh = NavMesh::new(
        vec![
            quad(0.0, 1.0, 0.0, 1.0),
            quad(1.0, 2.0, 0.0, 1.0),
            quad(4.0, 5.0, 0.0, 1.0),
        ],
        8,
    )
    .unwrap();

    let inside = mesh.sample_position([0.25, 0.0, 0.5], 0.0, None).unwrap();
    assert!(close(inside.position, [0.25, 0.0, 0.5]));
    assert_eq!(inside.distance, 0.0);
    assert_eq!(inside.normal, [0.0, 1.0, 0.0]);

    let above = mesh.sample_position([0.25, 0.75, 0.5], 0.75, None).unwrap();
    assert!(close(above.position, [0.25, 0.0, 0.5]));
    assert!((above.distance - 0.75).abs() < 1e-9);
    assert_eq!(above.normal, [0.0, 1.0, 0.0]);
    assert!(
        mesh.sample_position([0.25, 0.75, 0.5], 0.74, None)
            .is_none()
    );

    let outside = mesh.sample_position([2.5, 0.0, 0.5], 0.5, None).unwrap();
    assert!(close(outside.position, [2.0, 0.0, 0.5]));
    assert!((outside.distance - 0.5).abs() < 1e-9);
    assert!(mesh.sample_position([2.5, 0.0, 0.5], 0.49, None).is_none());

    let masked = [true, false, true];
    let masked_hit = mesh
        .sample_position([1.5, 0.0, 0.5], 1.0, Some(&masked))
        .unwrap();
    assert!(close(masked_hit.position, [1.0, 0.0, 0.5]));
    assert!((masked_hit.distance - 0.5).abs() < 1e-9);
    assert!(
        mesh.sample_position([1.5, 0.0, 0.5], 0.49, Some(&masked))
            .is_none()
    );
}

#[test]
fn sample_position_validates_inputs_and_ties_by_lowest_polygon_index() {
    let mesh = NavMesh::new(vec![quad(0.0, 2.0, 0.0, 1.0), quad(2.0, 4.0, 0.0, 1.0)], 4).unwrap();
    // Exactly above the shared boundary: both polygons are equally close and
    // the lower polygon index wins deterministically.
    let tie = mesh.sample_position([2.0, 0.0, 0.5], 0.0, None).unwrap();
    assert!(close(tie.position, [2.0, 0.0, 0.5]));
    assert_eq!(tie.distance, 0.0);
    assert_eq!(
        tie,
        mesh.sample_position([2.0, 0.0, 0.5], 0.0, None).unwrap()
    );

    assert!(
        mesh.sample_position([f32::NAN, 0.0, 0.5], 1.0, None)
            .is_none()
    );
    assert!(mesh.sample_position([0.5, 0.0, 0.5], -1.0, None).is_none());
    assert!(
        mesh.sample_position([0.5, 0.0, 0.5], f32::INFINITY, None)
            .is_none()
    );
    assert!(
        mesh.sample_position([0.5, 0.0, 0.5], 1.0, Some(&[true]))
            .is_none()
    );
}

#[test]
fn raycast_across_shared_edges_reports_clear_or_first_obstruction() {
    let mesh = strip();
    let clear = mesh.raycast([0.5, 0.0, 0.5], [2.5, 0.0, 0.5], None);
    assert!(!clear.hit);
    assert!(close(clear.point, [2.5, 0.0, 0.5]));
    assert_eq!(clear.normal, [0.0; 3]);
    assert!((clear.distance - 2.0).abs() < 1e-9);

    let across_gap = mesh.raycast([0.5, 0.0, 0.5], [3.5, 0.0, 0.5], None);
    assert!(across_gap.hit);
    assert!(close(across_gap.point, [3.0, 0.0, 0.5]));
    assert_eq!(across_gap.normal, [1.0, 0.0, 0.0]);
    assert!((across_gap.distance - 2.5).abs() < 1e-9);

    let across_z = mesh.raycast([0.5, 0.0, 0.5], [0.5, 0.0, 2.5], None);
    assert!(across_z.hit);
    assert!(close(across_z.point, [0.5, 0.0, 1.0]));
    assert_eq!(across_z.normal, [0.0, 0.0, 1.0]);
    assert!((across_z.distance - 0.5).abs() < 1e-9);

    let masked = [true, false, true];
    let filtered = mesh.raycast([0.5, 0.0, 0.5], [1.5, 0.0, 0.5], Some(&masked));
    assert!(filtered.hit);
    assert!(close(filtered.point, [1.0, 0.0, 0.5]));
    assert_eq!(filtered.normal, [1.0, 0.0, 0.0]);
    assert!((filtered.distance - 0.5).abs() < 1e-9);

    let zero_length = mesh.raycast([0.5, 0.0, 0.5], [0.5, 0.0, 0.5], None);
    assert!(!zero_length.hit);
    assert_eq!(zero_length.distance, 0.0);
    assert_eq!(zero_length.point, [0.5, 0.0, 0.5]);
}

#[test]
fn raycast_obstructs_off_mesh_starts_and_leaving_the_surface() {
    let mesh = strip();
    let off_mesh = mesh.raycast([3.5, 0.0, 0.5], [3.6, 0.0, 0.5], None);
    assert!(off_mesh.hit);
    assert!(close(off_mesh.point, [3.5, 0.0, 0.5]));
    assert_eq!(off_mesh.normal, [0.0; 3]);
    assert_eq!(off_mesh.distance, 0.0);

    let from_above = mesh.raycast([0.5, 0.5, 0.5], [0.5, 0.0, 0.5], None);
    assert!(from_above.hit);
    assert!(close(from_above.point, [0.5, 0.5, 0.5]));
    assert!((from_above.distance).abs() < 1e-9);

    let invalid = mesh.raycast([f32::NAN, 0.0, 0.0], [0.5, 0.0, 0.5], None);
    assert!(invalid.hit);
    assert_eq!(invalid.distance, 0.0);
    assert_eq!(invalid.normal, [0.0; 3]);
}

#[test]
fn find_closest_edge_returns_outward_normal_and_respects_the_mask() {
    let mesh = strip();
    let left = mesh.find_closest_edge([0.2, 0.0, 0.5], 1.0, None).unwrap();
    assert!(close(left.point, [0.0, 0.0, 0.5]));
    assert_eq!(left.normal, [-1.0, 0.0, 0.0]);
    assert!((left.distance - 0.2).abs() < 1e-6);

    let centre = mesh.find_closest_edge([1.5, 0.0, 0.5], 1.0, None).unwrap();
    assert!(close(centre.point, [1.5, 0.0, 0.0]));
    assert_eq!(centre.normal, [0.0, 0.0, -1.0]);
    assert!((centre.distance - 0.5).abs() < 1e-9);
    assert!(
        mesh.find_closest_edge([1.5, 0.0, 0.5], 0.49, None)
            .is_none()
    );

    let right = mesh.find_closest_edge([3.5, 0.0, 0.5], 0.5, None).unwrap();
    assert!(close(right.point, [3.0, 0.0, 0.5]));
    assert_eq!(right.normal, [1.0, 0.0, 0.0]);
    assert!((right.distance - 0.5).abs() < 1e-9);

    let masked = [true, false, true];
    let filtered = mesh
        .find_closest_edge([1.2, 0.0, 0.5], 1.0, Some(&masked))
        .unwrap();
    assert!(close(filtered.point, [1.0, 0.0, 0.5]));
    assert_eq!(filtered.normal, [1.0, 0.0, 0.0]);
    assert!((filtered.distance - 0.2).abs() < 1e-6);

    assert!(
        mesh.find_closest_edge([f32::NAN, 0.0, 0.5], 1.0, None)
            .is_none()
    );
    assert!(
        mesh.find_closest_edge([0.5, 0.0, 0.5], -1.0, None)
            .is_none()
    );
}

#[test]
fn complete_path_status_matches_find_path_and_reports_expansions() {
    let mesh = strip();
    let start = [0.5, 0.0, 0.5];
    let goal = [2.5, 0.0, 0.5];
    let path = mesh.find_path(start, goal, 64).unwrap();
    let status = mesh.path_status(start, goal, 64);
    assert_eq!(status.status, NavPathStatus::Complete);
    assert_eq!(status.waypoints, waypoints(&path.points));
    assert_eq!(status.expanded, 2);
    assert_eq!(status, mesh.path_status(start, goal, 64));

    let same = mesh.path_status(start, start, 0);
    assert_eq!(same.status, NavPathStatus::Complete);
    assert_eq!(same.waypoints, vec![[0.5, 0.0, 0.5], [0.5, 0.0, 0.5]]);
    assert_eq!(same.expanded, 0);
}

#[test]
fn budget_exhaustion_and_unreachable_goals_return_partial_paths() {
    let mesh = strip();
    let start = [0.5, 0.0, 0.5];
    let goal = [2.5, 0.0, 0.5];

    let zero = mesh.path_status(start, goal, 0);
    assert_eq!(zero.status, NavPathStatus::Partial);
    assert_eq!(zero.expanded, 0);
    assert_eq!(zero.waypoints.len(), 2);
    assert_eq!(zero.waypoints[0], pt(start));
    assert!(close(zero.waypoints[1], [1.0, 0.0, 0.5]));

    let one = mesh.path_status(start, goal, 1);
    assert_eq!(one.status, NavPathStatus::Partial);
    assert_eq!(one.expanded, 1);
    assert_eq!(one.waypoints.len(), 3);
    assert_eq!(one.waypoints[0], pt(start));
    assert!(close(one.waypoints[1], [1.0, 0.0, 0.5]));
    assert!(close(one.waypoints[2], [2.0, 0.0, 0.5]));

    let two = mesh.path_status(start, goal, 2);
    assert_eq!(two.status, NavPathStatus::Complete);
    assert_eq!(two.expanded, 2);

    let disconnected =
        NavMesh::new(vec![quad(0.0, 1.0, 0.0, 1.0), quad(4.0, 5.0, 0.0, 1.0)], 4).unwrap();
    let partial = disconnected.path_status([0.5, 0.0, 0.5], [4.5, 0.0, 0.5], 64);
    assert_eq!(partial.status, NavPathStatus::Partial);
    assert_eq!(partial.expanded, 1);
    assert_eq!(partial.waypoints.len(), 2);
    assert_eq!(partial.waypoints[0], [0.5, 0.0, 0.5]);
    assert!(close(partial.waypoints[1], [1.0, 0.0, 0.5]));
}

#[test]
fn filtered_path_status_partial_and_invalid_semantics() {
    let mesh = strip();
    let start = [0.5, 0.0, 0.5];
    let goal = [2.5, 0.0, 0.5];
    let costs = [1.0_f32; 3];
    let skip_middle = [true, false, true];
    let partial = mesh.path_status_with_costs(start, goal, 64, &costs, Some(&skip_middle));
    assert_eq!(partial.status, NavPathStatus::Partial);
    assert_eq!(partial.expanded, 1);
    assert_eq!(partial.waypoints.len(), 2);
    assert_eq!(partial.waypoints[0], pt(start));
    assert!(close(partial.waypoints[1], [1.0, 0.0, 0.5]));

    let goal_excluded = [true, true, false];
    let invalid = mesh.path_status_with_costs(start, goal, 64, &costs, Some(&goal_excluded));
    assert_eq!(invalid.status, NavPathStatus::Invalid);
    assert!(invalid.waypoints.is_empty());
    assert_eq!(invalid.expanded, 0);

    assert_eq!(
        mesh.path_status_with_costs(start, goal, 64, &[1.0; 2], None)
            .status,
        NavPathStatus::Invalid
    );
    assert_eq!(
        mesh.path_status_with_costs(start, goal, 64, &[1.0, 0.0, 1.0], None)
            .status,
        NavPathStatus::Invalid
    );
    assert_eq!(
        mesh.path_status([3.5, 0.0, 0.5], goal, 64).status,
        NavPathStatus::Invalid
    );
    assert_eq!(
        mesh.path_status(start, [f32::NAN, 0.0, 0.5], 64).status,
        NavPathStatus::Invalid
    );

    // Unit costs with an all-true mask reproduce the default query exactly.
    let all_true = [true, true, true];
    assert_eq!(
        mesh.path_status_with_costs(start, goal, 64, &costs, Some(&all_true)),
        mesh.path_status(start, goal, 64)
    );
}

fn square_mesh() -> NavMesh {
    NavMesh::new(
        vec![
            quad(0.0, 1.0, 0.0, 1.0),
            quad(1.0, 2.0, 0.0, 1.0),
            quad(0.0, 1.0, 1.0, 2.0),
            quad(1.0, 2.0, 1.0, 2.0),
        ],
        8,
    )
    .unwrap()
}

#[test]
fn complete_status_matches_find_path_across_a_small_square_mesh() {
    let mesh = square_mesh();
    let centres = [
        [0.5, 0.0, 0.5],
        [1.5, 0.0, 0.5],
        [0.5, 0.0, 1.5],
        [1.5, 0.0, 1.5],
    ];
    let costs = [1.0_f32; 4];
    let masks: [Option<[bool; 4]>; 3] = [
        None,
        Some([true, false, true, true]),
        Some([true, false, false, true]),
    ];
    for start in centres {
        for goal in centres {
            for mask in masks {
                let status = mesh.path_status_with_costs(
                    start,
                    goal,
                    64,
                    &costs,
                    mask.as_ref().map(<[bool; 4]>::as_slice),
                );
                match mesh.find_path_with_costs(
                    start,
                    goal,
                    64,
                    &costs,
                    mask.as_ref().map(<[bool; 4]>::as_slice),
                ) {
                    Ok(path) => {
                        assert_eq!(status.status, NavPathStatus::Complete);
                        assert_eq!(status.waypoints, waypoints(&path.points));
                    }
                    Err(NavigationError::BlockedEndpoint | NavigationError::InvalidCell) => {
                        assert_eq!(status.status, NavPathStatus::Invalid);
                        assert!(status.waypoints.is_empty());
                    }
                    Err(NavigationError::Unreachable | NavigationError::BudgetExceeded) => {
                        assert_eq!(status.status, NavPathStatus::Partial);
                        assert_eq!(status.waypoints.first(), Some(&pt(start)));
                    }
                    Err(error) => panic!("unexpected find_path_with_costs error: {error:?}"),
                }
            }
        }
    }
}
