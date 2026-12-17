use super::*;
use crate::navigation::{NavAreaElement, NavObstacleElement, NavPolygonElement, SceneNavMesh};
use glam::Vec3;
use std::collections::BTreeMap;
use voxy_scene::{NodeId, ObjectId, SceneGraph, Transform};

struct Fixture {
    scene: SceneGraph,
    ids: BTreeMap<ObjectId, NodeId>,
}

impl Fixture {
    fn new() -> Self {
        Self {
            scene: SceneGraph::new(64),
            ids: BTreeMap::new(),
        }
    }

    fn spawn(&mut self, id: &str, translation: [f32; 3]) -> NodeId {
        let node = self
            .scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::from_array(translation),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(self.ids.insert(ObjectId(id.into()), node).is_none());
        node
    }

    fn resolve(&self, id: &ObjectId) -> Option<NodeId> {
        self.ids.get(id).copied()
    }

    fn build(&self) -> SceneNavMesh {
        SceneNavMesh::build(&self.scene, |id| self.resolve(id)).unwrap()
    }
}

fn add_polygon(fixture: &mut Fixture, id: &str, x0: f32, x1: f32, z0: f32, z1: f32) -> NodeId {
    let node = fixture.spawn(id, [0.0; 3]);
    fixture
        .scene
        .insert_component(
            node,
            NavPolygonElement {
                vertices: vec![[x0, 0.0, z0], [x1, 0.0, z0], [x1, 0.0, z1], [x0, 0.0, z1]],
            },
        )
        .unwrap();
    node
}

fn add_area(fixture: &mut Fixture, id: &str, name: &str, min: [f32; 3], max: [f32; 3]) -> NodeId {
    let node = fixture.spawn(id, [0.0; 3]);
    fixture
        .scene
        .insert_component(
            node,
            NavAreaElement {
                name: name.to_string(),
                cost: 1.0,
                min,
                max,
            },
        )
        .unwrap();
    node
}

fn strip() -> Fixture {
    let mut fixture = Fixture::new();
    add_polygon(&mut fixture, "left", 0.0, 1.0, 0.0, 1.0);
    add_polygon(&mut fixture, "middle", 1.0, 2.0, 0.0, 1.0);
    add_polygon(&mut fixture, "right", 2.0, 3.0, 0.0, 1.0);
    fixture
}

fn with_three_areas(mut fixture: Fixture) -> Fixture {
    add_area(
        &mut fixture,
        "area-left",
        "left",
        [0.0, -1.0, 0.0],
        [1.0, 1.0, 1.0],
    );
    add_area(
        &mut fixture,
        "area-middle",
        "middle",
        [1.0, -1.0, 0.0],
        [2.0, 1.0, 1.0],
    );
    add_area(
        &mut fixture,
        "area-right",
        "right",
        [2.0, -1.0, 0.0],
        [3.0, 1.0, 1.0],
    );
    fixture
}

fn names(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

fn f64_points(points: &[[f32; 3]]) -> Vec<[f64; 3]> {
    points.iter().map(|point| point.map(f64::from)).collect()
}

fn pt(point: [f32; 3]) -> [f64; 3] {
    point.map(f64::from)
}

#[test]
fn sample_position_projects_and_returns_upward_normals() {
    let mesh = strip().build();
    let inside = mesh.sample_position([0.25, 0.0, 0.5], 0.0).unwrap();
    assert_eq!(inside.position, [0.25, 0.0, 0.5]);
    assert_eq!(inside.distance, 0.0);
    assert_eq!(inside.normal, [0.0, 1.0, 0.0]);

    let above = mesh.sample_position([0.25, 0.75, 0.5], 0.75).unwrap();
    assert_eq!(above.position, [0.25, 0.0, 0.5]);
    assert!((above.distance - 0.75).abs() < 1e-9);
    assert!(mesh.sample_position([0.25, 0.75, 0.5], 0.7).is_none());

    let outside = mesh.sample_position([3.5, 0.0, 0.5], 0.5).unwrap();
    assert_eq!(outside.position, [3.0, 0.0, 0.5]);
    assert!((outside.distance - 0.5).abs() < 1e-9);
    assert!(mesh.sample_position([3.5, 0.0, 0.5], 0.49).is_none());

    assert!(mesh.sample_position([f32::NAN, 0.0, 0.5], 1.0).is_none());
    assert!(mesh.sample_position([0.5, 0.0, 0.5], -1.0).is_none());
}

#[test]
fn sample_position_filtered_uses_the_area_allowlist() {
    let mesh = with_three_areas(strip()).build();
    let filtered = mesh
        .sample_position_filtered([1.5, 0.0, 0.5], 1.0, Some(&names(&["left", "right"])))
        .unwrap();
    // The middle polygon is excluded; the equal-distance left/right boundary
    // tie keeps the lowest polygon index (left -> x = 1).
    assert_eq!(filtered.position, [1.0, 0.0, 0.5]);
    assert!((filtered.distance - 0.5).abs() < 1e-9);
    assert!(
        mesh.sample_position_filtered([1.5, 0.0, 0.5], 0.4, Some(&names(&["left", "right"])))
            .is_none()
    );
    // Empty filter allows every polygon again.
    assert_eq!(
        mesh.sample_position_filtered([1.5, 0.0, 0.5], 1.0, Some(&[])),
        mesh.sample_position([1.5, 0.0, 0.5], 1.0)
    );
}

#[test]
fn raycast_crosses_shared_edges_and_hits_filtered_or_outer_boundaries() {
    let mesh = with_three_areas(strip()).build();
    let clear = mesh.raycast([0.5, 0.0, 0.5], [2.5, 0.0, 0.5]);
    assert!(!clear.hit);
    assert_eq!(clear.point, [2.5, 0.0, 0.5]);
    assert_eq!(clear.normal, [0.0; 3]);
    assert!((clear.distance - 2.0).abs() < 1e-9);

    let outer = mesh.raycast([0.5, 0.0, 0.5], [3.5, 0.0, 0.5]);
    assert!(outer.hit);
    assert_eq!(outer.point, [3.0, 0.0, 0.5]);
    assert_eq!(outer.normal, [1.0, 0.0, 0.0]);
    assert!((outer.distance - 2.5).abs() < 1e-9);

    let off_mesh = mesh.raycast([3.5, 0.0, 0.5], [3.6, 0.0, 0.5]);
    assert!(off_mesh.hit);
    assert_eq!(off_mesh.point, [3.5, 0.0, 0.5]);
    assert_eq!(off_mesh.normal, [0.0; 3]);
    assert_eq!(off_mesh.distance, 0.0);

    let filtered = mesh.raycast_filtered(
        [0.5, 0.0, 0.5],
        [1.5, 0.0, 0.5],
        Some(&names(&["left", "right"])),
    );
    assert!(filtered.hit);
    assert_eq!(filtered.point, [1.0, 0.0, 0.5]);
    assert_eq!(filtered.normal, [1.0, 0.0, 0.0]);
    assert!((filtered.distance - 0.5).abs() < 1e-9);

    let starts_outside =
        mesh.raycast_filtered([0.5, 0.0, 0.5], [1.5, 0.0, 0.5], Some(&names(&["middle"])));
    assert!(starts_outside.hit);
    assert_eq!(starts_outside.point, [0.5, 0.0, 0.5]);
    assert_eq!(starts_outside.distance, 0.0);
}

#[test]
fn find_closest_edge_reports_boundary_points_and_filter_edges() {
    let mesh = with_three_areas(strip()).build();
    let left = mesh.find_closest_edge([0.2, 0.0, 0.5], 1.0).unwrap();
    assert_eq!(left.point, [0.0, 0.0, 0.5]);
    assert_eq!(left.normal, [-1.0, 0.0, 0.0]);
    assert!((left.distance - 0.2).abs() < 1e-6);

    let middle = mesh.find_closest_edge([1.5, 0.0, 0.5], 1.0).unwrap();
    assert_eq!(middle.point, [1.5, 0.0, 0.0]);
    assert_eq!(middle.normal, [0.0, 0.0, -1.0]);
    assert!((middle.distance - 0.5).abs() < 1e-9);
    assert!(mesh.find_closest_edge([1.5, 0.0, 0.5], 0.49).is_none());

    let outside = mesh.find_closest_edge([3.5, 0.0, 0.5], 0.5).unwrap();
    assert_eq!(outside.point, [3.0, 0.0, 0.5]);
    assert_eq!(outside.normal, [1.0, 0.0, 0.0]);
    assert!((outside.distance - 0.5).abs() < 1e-9);

    let filtered = mesh
        .find_closest_edge_filtered([1.2, 0.0, 0.5], 1.0, Some(&names(&["left", "right"])))
        .unwrap();
    assert_eq!(filtered.point, [1.0, 0.0, 0.5]);
    assert_eq!(filtered.normal, [1.0, 0.0, 0.0]);
    assert!((filtered.distance - 0.2).abs() < 1e-6);

    assert!(mesh.find_closest_edge([f32::NAN, 0.0, 0.5], 1.0).is_none());
    assert!(mesh.find_closest_edge([0.5, 0.0, 0.5], -1.0).is_none());
}

#[test]
fn complete_path_status_matches_find_path_and_reports_expansions() {
    let mesh = strip().build();
    let start = [0.5, 0.0, 0.5];
    let goal = [2.5, 0.0, 0.5];
    let path = mesh.find_path(start, goal, 64).unwrap();
    let status = mesh.path_status(start, goal, 64);
    assert_eq!(status.status, NavPathStatus::Complete);
    assert_eq!(status.waypoints, f64_points(&path.points));
    assert_eq!(status.expanded, 2);
    assert_eq!(status, mesh.path_status(start, goal, 64));

    let same = mesh.path_status(start, [0.25, 0.0, 0.5], 0);
    assert_eq!(same.status, NavPathStatus::Complete);
    assert_eq!(same.waypoints, vec![[0.5, 0.0, 0.5], [0.25, 0.0, 0.5]]);
    assert_eq!(same.expanded, 0);
}

#[test]
fn budget_and_unreachable_paths_return_partial_paths() {
    let mesh = strip().build();
    let start = [0.5, 0.0, 0.5];
    let goal = [2.5, 0.0, 0.5];

    let zero = mesh.path_status(start, goal, 0);
    assert_eq!(zero.status, NavPathStatus::Partial);
    assert_eq!(zero.expanded, 0);
    assert_eq!(zero.waypoints, vec![pt(start), [1.0, 0.0, 0.5]]);

    let one = mesh.path_status(start, goal, 1);
    assert_eq!(one.status, NavPathStatus::Partial);
    assert_eq!(one.expanded, 1);
    assert_eq!(
        one.waypoints,
        vec![pt(start), [1.0, 0.0, 0.5], [2.0, 0.0, 0.5]]
    );

    let two = mesh.path_status(start, goal, 2);
    assert_eq!(two.status, NavPathStatus::Complete);
    assert_eq!(two.expanded, 2);

    let mut disconnected = Fixture::new();
    add_polygon(&mut disconnected, "left", 0.0, 1.0, 0.0, 1.0);
    add_polygon(&mut disconnected, "far", 4.0, 5.0, 0.0, 1.0);
    let disconnected = disconnected.build();
    let partial = disconnected.path_status(start, [4.5, 0.0, 0.5], 64);
    assert_eq!(partial.status, NavPathStatus::Partial);
    assert_eq!(partial.expanded, 1);
    assert_eq!(partial.waypoints, vec![pt(start), [1.0, 0.0, 0.5]]);
}

#[test]
fn filtered_path_status_is_partial_or_invalid() {
    let mesh = with_three_areas(strip()).build();
    let start = [0.5, 0.0, 0.5];
    let goal = [2.5, 0.0, 0.5];

    let partial = mesh.path_status_filtered(start, goal, 64, Some(&names(&["left", "right"])));
    assert_eq!(partial.status, NavPathStatus::Partial);
    assert_eq!(partial.expanded, 1);
    assert_eq!(partial.waypoints, vec![pt(start), [1.0, 0.0, 0.5]]);

    let start_excluded = mesh.path_status_filtered(start, goal, 64, Some(&names(&["middle"])));
    assert_eq!(start_excluded.status, NavPathStatus::Invalid);
    assert!(start_excluded.waypoints.is_empty());
    assert_eq!(start_excluded.expanded, 0);

    let goal_excluded = mesh.path_status_filtered(start, goal, 64, Some(&names(&["left"])));
    assert_eq!(goal_excluded.status, NavPathStatus::Invalid);

    assert_eq!(
        mesh.path_status([3.5, 0.0, 0.5], goal, 64).status,
        NavPathStatus::Invalid
    );
    assert_eq!(
        mesh.path_status(start, [f32::NAN, 0.0, 0.5], 64).status,
        NavPathStatus::Invalid
    );
}

#[test]
fn obstacle_blocked_polygons_and_endpoints_are_respected() {
    let mut fixture = strip();
    let obstacle = fixture.spawn("obstacle", [1.5, 0.5, 0.5]);
    fixture
        .scene
        .insert_component(
            obstacle,
            NavObstacleElement::Box {
                half_extents: [0.5, 1.0, 0.5],
            },
        )
        .unwrap();
    let mesh = fixture.build();
    let start = [0.5, 0.0, 0.5];
    let goal = [2.5, 0.0, 0.5];

    // The middle polygon's centroid is inside the obstacle volume, so the
    // default allowed mask excludes it for every query.
    let ray = mesh.raycast(start, goal);
    assert!(ray.hit);
    assert_eq!(ray.point, [1.0, 0.0, 0.5]);
    assert_eq!(ray.normal, [1.0, 0.0, 0.0]);
    let edge = mesh.find_closest_edge([1.5, 0.0, 0.5], 1.0).unwrap();
    assert_eq!(edge.point, [1.0, 0.0, 0.5]);
    assert_eq!(edge.normal, [1.0, 0.0, 0.0]);
    assert!(mesh.sample_position([1.5, 0.0, 0.5], 0.4).is_none());
    let sampled = mesh.sample_position([1.5, 0.0, 0.5], 0.5).unwrap();
    assert_eq!(sampled.position, [1.0, 0.0, 0.5]);
    assert_eq!(sampled.distance, 0.5);

    let partial = mesh.path_status(start, goal, 64);
    assert_eq!(partial.status, NavPathStatus::Partial);
    assert_eq!(partial.waypoints, vec![pt(start), [1.0, 0.0, 0.5]]);
    assert_eq!(partial.expanded, 1);

    // Endpoints inside an active obstacle volume are invalid even when their
    // polygon centroid is outside it (here the start is inside the obstacle).
    assert_eq!(
        mesh.path_status([1.5, 0.0, 0.5], goal, 64).status,
        NavPathStatus::Invalid
    );
    assert_eq!(
        mesh.path_status(start, [1.5, 0.0, 0.5], 64).status,
        NavPathStatus::Invalid
    );
}
