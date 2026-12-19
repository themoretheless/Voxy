//! Baked-mesh world-space [`NavLinkElement`] (off-mesh link) tests.

use super::*;
use crate::navigation::{
    NavAreaElement, NavGroupElement, NavLinkElement, NavMeshLinkElement, SceneNavMesh,
    SceneNavigationError, SceneNavigationGrid, SceneNavigationSettings,
};
use crate::{BoxCollider, SupportQueryBudget};
use glam::{DVec2, Vec3};
use voxy_navigation::NavigationError;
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
    let min_x = x0 as f32 * cell_size;
    let max_x = (x1 + 1) as f32 * cell_size;
    let min_z = z0 as f32 * cell_size;
    let max_z = (z1 + 1) as f32 * cell_size;
    spawn_box(
        scene,
        [(min_x + max_x) * 0.5, top - 0.25, (min_z + max_z) * 0.5],
        [(max_x - min_x) * 0.5, 0.25, (max_z - min_z) * 0.5],
    )
}

fn spawn_component<T: Send + Sync + 'static>(scene: &mut SceneGraph, component: T) -> NodeId {
    let node = scene.spawn(None, Transform::default()).expect("spawn node");
    scene
        .insert_component(node, component)
        .expect("insert component");
    node
}

fn link(from: [f32; 3], to: [f32; 3], cost: f32, bidirectional: bool) -> NavLinkElement {
    NavLinkElement {
        from,
        to,
        cost,
        bidirectional,
        ..NavLinkElement::default()
    }
}

fn add_link(
    scene: &mut SceneGraph,
    from: [f32; 3],
    to: [f32; 3],
    cost: f32,
    bidirectional: bool,
) -> NodeId {
    spawn_component(scene, link(from, to, cost, bidirectional))
}

fn assert_point(actual: [f32; 3], expected: [f32; 3]) {
    for axis in 0..3 {
        assert!(
            (actual[axis] - expected[axis]).abs() < 1e-4,
            "axis {axis}: {actual:?} != {expected:?}"
        );
    }
}

/// Two one-cell walkable islands at x=2.5 and x=7.5 (z=2.5), two cells apart.
fn island_scene() -> SceneGraph {
    let mut scene = SceneGraph::new(64);
    spawn_floor_cells(&mut scene, 1, 3, 1, 3, 0.0, 1.0);
    spawn_floor_cells(&mut scene, 6, 8, 1, 3, 0.0, 1.0);
    scene
}

fn island_endpoints() -> ([f32; 3], [f32; 3]) {
    ([2.5, 0.0, 2.5], [7.5, 0.0, 2.5])
}

/// A third one-cell island at (7.5, 6.5), used for two-hop link routes.
fn three_island_scene() -> SceneGraph {
    let mut scene = island_scene();
    spawn_floor_cells(&mut scene, 6, 8, 5, 7, 0.0, 1.0);
    scene
}

fn all_area(cost: f32) -> NavAreaElement {
    NavAreaElement {
        name: "all".into(),
        cost,
        min: [-1.0, -1.0, -1.0],
        max: [12.0, 5.0, 12.0],
    }
}

#[test]
fn baked_link_bridges_disconnected_islands_with_midpoint_waypoint() {
    let mut scene = island_scene();
    let (from, to) = island_endpoints();
    let before = bake(&scene, settings(10, 5)).expect("bake without links");
    assert_eq!(before.polygon_count(), 2);
    assert_eq!(before.link_count(), 0);
    assert_eq!(before.bake_metadata().unwrap().link_count, 0);
    assert_eq!(
        before.find_path(from, to, 32),
        Err(NavigationError::Unreachable)
    );

    add_link(&mut scene, from, to, 2.0, true);
    // Authored ObjectId-based navmesh links stay ignored by the bake even when
    // their targets do not resolve.
    spawn_component(
        &mut scene,
        NavMeshLinkElement {
            from: ObjectId("missing-from".into()),
            to: ObjectId("missing-to".into()),
            midpoint: [5.0, 0.0, 2.5],
            cost: 1.0,
            bidirectional: true,
        },
    );
    let mesh = bake(&scene, settings(10, 5)).expect("bake with link");
    assert_eq!(mesh.link_count(), 1);
    assert_eq!(mesh.bake_metadata().unwrap().link_count, 1);
    assert_ne!(
        before.bake_metadata().unwrap().fingerprint,
        mesh.bake_metadata().unwrap().fingerprint
    );

    let path = mesh.find_path(from, to, 32).expect("linked forward path");
    assert_eq!(path.polygons.len(), 2);
    assert_eq!(path.points.len(), 3);
    assert_point(path.points[0], from);
    assert_point(path.points[1], [5.0, 0.0, 2.5]);
    assert_point(path.points[2], to);

    let reverse = mesh.find_path(to, from, 32).expect("linked reverse path");
    assert_eq!(reverse.polygons.len(), 2);
    assert_eq!(reverse.points.len(), 3);
    assert_point(reverse.points[1], [5.0, 0.0, 2.5]);

    // The link is part of the spatial graph only; the straight raycast stays
    // obstructed by the gap and the mesh still reports two polygons.
    assert!(mesh.raycast(from, to).hit);
    assert_eq!(mesh.polygon_count(), 2);
}

#[test]
fn baked_link_one_way_only_routes_from_to() {
    let mut scene = island_scene();
    let (from, to) = island_endpoints();
    add_link(&mut scene, from, to, 2.0, false);
    let mesh = bake(&scene, settings(10, 5)).expect("bake");
    assert_eq!(mesh.link_count(), 1);
    let forward = mesh.find_path(from, to, 32).expect("forward link");
    assert_eq!(forward.points.len(), 3);
    assert_point(forward.points[1], [5.0, 0.0, 2.5]);
    assert_eq!(
        mesh.find_path(to, from, 32),
        Err(NavigationError::Unreachable)
    );
}

#[test]
fn baked_link_cost_selects_direct_or_two_hop_route() {
    let mut scene = three_island_scene();
    spawn_component(&mut scene, all_area(2.0));
    let a = [2.5, 0.0, 2.5];
    let b = [7.5, 0.0, 2.5];
    let c = [7.5, 0.0, 6.5];
    let direct = add_link(&mut scene, a, b, 5.0, true);
    add_link(&mut scene, a, c, 1.0, true);
    add_link(&mut scene, c, b, 1.0, true);

    // All polygons cost 2.0, which forces the costed (Dijkstra) search: the
    // direct link costs 5*2=10 while the two-hop route costs 1*2+1*2=4.
    let mesh = bake(&scene, settings(10, 10)).expect("bake expensive direct");
    assert_eq!(mesh.polygon_cost(0), 2.0);
    let detour = mesh.find_path(a, b, 32).expect("detour route");
    assert_eq!(
        detour.polygons.len(),
        3,
        "route goes through the third island"
    );
    assert_eq!(detour.points.len(), 4, "both link midpoints are waypoints");
    assert_point(detour.points[0], a);
    assert_point(detour.points[1], [5.0, 0.0, 4.5]);
    assert_point(detour.points[2], [7.5, 0.0, 4.5]);
    assert_point(detour.points[3], b);

    scene
        .component_mut::<NavLinkElement>(direct)
        .expect("link component")
        .expect("link")
        .cost = 1.0;
    let mesh = bake(&scene, settings(10, 10)).expect("bake cheap direct");
    let direct_path = mesh.find_path(a, b, 32).expect("direct route");
    assert_eq!(direct_path.polygons.len(), 2);
    assert_eq!(direct_path.points.len(), 3);
    assert_point(direct_path.points[0], a);
    assert_point(direct_path.points[1], [5.0, 0.0, 2.5]);
    assert_point(direct_path.points[2], b);
}

#[test]
fn baked_link_area_multiplier_scales_cost_like_the_grid() {
    let mut scene = three_island_scene();
    // Cover every polygon with a non-default cost so the costed search runs;
    // the far-away area has no polygon centroid but supplies link `area` cost.
    spawn_component(&mut scene, all_area(1.5));
    spawn_component(
        &mut scene,
        NavAreaElement {
            name: "discount".into(),
            cost: 0.1,
            min: [100.0, 100.0, 100.0],
            max: [101.0, 101.0, 101.0],
        },
    );
    let a = [2.5, 0.0, 2.5];
    let b = [7.5, 0.0, 2.5];
    let c = [7.5, 0.0, 6.5];
    let direct = add_link(&mut scene, a, b, 10.0, true);
    add_link(&mut scene, a, c, 2.0, true);
    add_link(&mut scene, c, b, 2.0, true);

    // 10*1.5=15 direct vs 2*1.5+2*1.5=6 via the middle island.
    let mesh = bake(&scene, settings(10, 10)).expect("bake without area cost");
    let detour = mesh.find_path(a, b, 32).expect("detour route");
    assert_eq!(detour.polygons.len(), 3);

    // `area` multiplies the authored 10.0 by 0.1 -> 1.0 (the 1.0 cost floor).
    scene
        .component_mut::<NavLinkElement>(direct)
        .expect("link component")
        .expect("link")
        .area = Some("discount".into());
    let mesh = bake(&scene, settings(10, 10)).expect("bake with area cost");
    let direct_path = mesh.find_path(a, b, 32).expect("direct route");
    assert_eq!(direct_path.polygons.len(), 2);
    assert_point(direct_path.points[1], [5.0, 0.0, 2.5]);
}

#[test]
fn baked_link_cost_selects_route_with_default_polygon_costs() {
    let mut scene = three_island_scene();
    let a = [2.5, 0.0, 2.5];
    let b = [7.5, 0.0, 2.5];
    let c = [7.5, 0.0, 6.5];
    let direct = add_link(&mut scene, a, b, 5.0, true);
    add_link(&mut scene, a, c, 1.0, true);
    add_link(&mut scene, c, b, 1.0, true);

    let mesh = bake(&scene, settings(10, 10)).expect("bake expensive direct");
    let detour = mesh.find_path(a, b, 32).expect("detour route");
    assert_eq!(detour.polygons.len(), 3);
    assert_point(detour.points[1], [5.0, 0.0, 4.5]);

    scene
        .component_mut::<NavLinkElement>(direct)
        .expect("link component")
        .expect("link")
        .cost = 1.0;
    let mesh = bake(&scene, settings(10, 10)).expect("bake cheap direct");
    let direct_path = mesh.find_path(a, b, 32).expect("direct route");
    assert_eq!(direct_path.polygons.len(), 2);
    assert_point(direct_path.points[1], [5.0, 0.0, 2.5]);
}

#[test]
fn baked_link_endpoints_snap_and_unwalkable_endpoints_are_rejected() {
    // 1.5 m above the sampled floor is within the 2.0 m agent-height snap and
    // the midpoint uses the snapped floor elevation, not the authored Y.
    let mut scene = island_scene();
    spawn_component(
        &mut scene,
        link([2.5, 1.5, 2.5], [7.5, 0.0, 2.5], 2.0, true),
    );
    let mesh = bake(&scene, settings(10, 5)).expect("elevated endpoint snaps");
    assert_eq!(mesh.link_count(), 1);
    let path = mesh
        .find_path([2.5, 0.0, 2.5], [7.5, 0.0, 2.5], 32)
        .unwrap();
    assert_eq!(path.points.len(), 3);
    assert_point(path.points[1], [5.0, 0.0, 2.5]);

    for (from, to, label) in [
        ([5.0, 0.0, 2.5], [7.5, 0.0, 2.5], "gap endpoint"),
        ([2.5, 2.5, 2.5], [7.5, 0.0, 2.5], "above agent height"),
        ([2.5, 0.0, 2.5], [20.0, 0.0, 2.5], "outside region"),
    ] {
        let mut scene = island_scene();
        spawn_component(&mut scene, link(from, to, 2.0, true));
        assert!(
            matches!(
                bake(&scene, settings(10, 5)),
                Err(SceneNavigationError::BakedNavLinkEndpoint)
            ),
            "{label} must be rejected"
        );
    }
}

#[test]
fn baked_links_reject_same_polygon_duplicate_pairs_and_inactive_links() {
    let mut scene = island_scene();
    spawn_component(
        &mut scene,
        link([2.5, 0.0, 2.5], [2.6, 0.0, 2.5], 2.0, true),
    );
    assert!(matches!(
        bake(&scene, settings(10, 5)),
        Err(SceneNavigationError::AuthoredLink)
    ));

    // Duplicate unordered polygon pairs are rejected in either direction.
    let mut scene = island_scene();
    add_link(&mut scene, [2.5, 0.0, 2.5], [7.5, 0.0, 2.5], 2.0, true);
    add_link(&mut scene, [7.5, 0.0, 2.5], [2.5, 0.0, 2.5], 3.0, true);
    assert!(matches!(
        bake(&scene, settings(10, 5)),
        Err(SceneNavigationError::DuplicateNavMeshLink)
    ));

    // Inactive link nodes never resolve or apply.
    let mut scene = island_scene();
    let inactive = add_link(&mut scene, [2.5, 0.0, 2.5], [7.5, 0.0, 2.5], 2.0, true);
    scene.set_active(inactive, false).expect("deactivate link");
    let mesh = bake(&scene, settings(10, 5)).expect("bake with inactive link");
    assert_eq!(mesh.link_count(), 0);
    assert_eq!(
        mesh.find_path([2.5, 0.0, 2.5], [7.5, 0.0, 2.5], 32),
        Err(NavigationError::Unreachable)
    );
}

#[test]
fn baked_link_capacity_is_four_links_per_polygon() {
    let mut scene = SceneGraph::new(128);
    for start in [1_usize, 6, 11, 16, 21, 26] {
        spawn_floor_cells(&mut scene, start, start + 2, 1, 3, 0.0, 1.0);
    }
    let hub = [2.5, 0.0, 2.5];
    for centre in [
        [7.5, 0.0, 2.5],
        [12.5, 0.0, 2.5],
        [17.5, 0.0, 2.5],
        [22.5, 0.0, 2.5],
    ] {
        add_link(&mut scene, hub, centre, 2.0, true);
    }
    let four = bake(&scene, settings(32, 5)).expect("four links fit");
    assert_eq!(four.link_count(), 4);
    assert_eq!(four.bake_metadata().unwrap().link_count, 4);
    assert_eq!(four.polygon_count(), 6);
    assert!(four.find_path(hub, [22.5, 0.0, 2.5], 32).is_ok());

    add_link(&mut scene, hub, [27.5, 0.0, 2.5], 2.0, true);
    assert!(matches!(
        bake(&scene, settings(32, 5)),
        Err(SceneNavigationError::BakedNavLinkCapacity)
    ));
}

#[test]
fn bake_with_group_applies_only_matching_group_gated_links() {
    let mut scene = island_scene();
    for name in ["jumpers", "walkers"] {
        spawn_component(
            &mut scene,
            NavGroupElement {
                name: name.into(),
                ..Default::default()
            },
        );
    }
    spawn_component(
        &mut scene,
        NavLinkElement {
            agent_group: Some("jumpers".into()),
            ..link([2.5, 0.0, 2.5], [7.5, 0.0, 2.5], 2.0, true)
        },
    );
    // Same polygon pair, gated to another group. It must be skipped before
    // duplicate/first-match validation so either group sees exactly one link.
    spawn_component(
        &mut scene,
        NavLinkElement {
            agent_group: Some("walkers".into()),
            ..link([2.5, 0.0, 2.5], [7.5, 0.0, 2.5], 3.0, true)
        },
    );

    let plain = bake(&scene, settings(10, 5)).expect("group-less bake");
    assert_eq!(plain.link_count(), 0);
    assert_eq!(
        plain.find_path([2.5, 0.0, 2.5], [7.5, 0.0, 2.5], 32),
        Err(NavigationError::Unreachable)
    );

    let grouped = bake_with_group(&scene, settings(10, 5), "jumpers").expect("grouped bake");
    assert_eq!(grouped.link_count(), 1);
    assert_eq!(grouped.bake_metadata().unwrap().link_count, 1);
    assert_eq!(
        grouped.bake_metadata().unwrap().agent_group.as_deref(),
        Some("jumpers")
    );
    let path = grouped
        .find_path([2.5, 0.0, 2.5], [7.5, 0.0, 2.5], 32)
        .expect("grouped link route");
    assert_eq!(path.points.len(), 3);
    assert_point(path.points[1], [5.0, 0.0, 2.5]);

    let walkers = bake_with_group(&scene, settings(10, 5), "walkers").expect("walkers bake");
    assert_eq!(walkers.link_count(), 1);
    assert_eq!(
        walkers.bake_metadata().unwrap().agent_group.as_deref(),
        Some("walkers")
    );
    assert_eq!(
        walkers
            .find_path([2.5, 0.0, 2.5], [7.5, 0.0, 2.5], 32)
            .expect("walkers link route")
            .points
            .len(),
        3
    );
}

#[test]
fn baked_link_fingerprint_tracks_resolved_link_authoring() {
    let mut scene = island_scene();
    let base = bake(&scene, settings(10, 5)).unwrap();
    let base_fingerprint = base.bake_metadata().unwrap().fingerprint;
    let (from, to) = island_endpoints();

    add_link(&mut scene, from, to, 2.0, true);
    let linked = bake(&scene, settings(10, 5)).unwrap();
    let linked_fingerprint = linked.bake_metadata().unwrap().fingerprint;
    assert_ne!(linked_fingerprint, base_fingerprint);
    assert_eq!(
        linked.bake_metadata(),
        bake(&scene, settings(10, 5)).unwrap().bake_metadata(),
        "link fingerprint must be deterministic"
    );

    let mut cheaper = island_scene();
    add_link(&mut cheaper, from, to, 1.0, true);
    assert_ne!(
        bake(&cheaper, settings(10, 5))
            .unwrap()
            .bake_metadata()
            .unwrap()
            .fingerprint,
        linked_fingerprint
    );

    let mut one_way = island_scene();
    add_link(&mut one_way, from, to, 2.0, false);
    assert_ne!(
        bake(&one_way, settings(10, 5))
            .unwrap()
            .bake_metadata()
            .unwrap()
            .fingerprint,
        linked_fingerprint
    );
}
