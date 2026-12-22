use super::*;
use crate::BoxCollider;
use crate::navigation::NavGroupElement;
use glam::DVec2;
use voxy_scene::Transform;

fn ledge_navigation() -> SceneNavigationSettings {
    SceneNavigationSettings {
        origin: DVec2::ZERO,
        width: 10,
        depth: 5,
        cell_size: 1.0,
        floor_y: [-0.2, 1.8],
        max_step_height: 0.2,
        max_slope_tan: 0.6,
        min_clearance: 0.4,
    }
}

fn spawn_top_floor(scene: &mut SceneGraph, x0: usize, x1: usize, z0: usize, z1: usize, top: f32) {
    let centre = [
        (x0 + x1 + 1) as f32 * 0.5,
        top - 0.25,
        (z0 + z1 + 1) as f32 * 0.5,
    ];
    let half = [(x1 + 1 - x0) as f32 * 0.5, 0.25, (z1 + 1 - z0) as f32 * 0.5];
    let node = scene
        .spawn(
            None,
            Transform {
                translation: glam::Vec3::from_array(centre),
                ..Default::default()
            },
        )
        .expect("spawn floor");
    scene
        .insert_component(node, BoxCollider { half_extents: half })
        .expect("insert collider");
}

fn spawn_group(scene: &mut SceneGraph, group: NavGroupElement) {
    let node = scene.spawn(None, Transform::default()).expect("group node");
    scene.insert_component(node, group).expect("insert group");
}

fn jump_ledge_group(name: &str, ledge: f32, jump: f32) -> NavGroupElement {
    NavGroupElement {
        name: name.into(),
        height: 1.2,
        max_climb_height: 0.2,
        max_slope_degrees: 30.0,
        radius: 0.25,
        ledge_drop_height: ledge,
        max_jump_across_distance: jump,
        ..Default::default()
    }
}

fn bake_for_group(scene: &SceneGraph, group: &str) -> Result<SceneNavMesh, SceneNavigationError> {
    let mut budget = SupportQueryBudget::new(65_536).expect("query budget");
    SceneNavMesh::bake_with_group(
        scene,
        NavMeshBakeSettings::new(ledge_navigation()),
        group,
        SceneNavigationGrid::MAX_CELLS,
        64,
        &mut budget,
    )
}

fn bare_bake(scene: &SceneGraph) -> SceneNavMesh {
    let mut budget = SupportQueryBudget::new(65_536).expect("query budget");
    SceneNavMesh::bake(
        scene,
        NavMeshBakeSettings::new(ledge_navigation()),
        SceneNavigationGrid::MAX_CELLS,
        64,
        &mut budget,
    )
    .expect("ungrouped bake")
}

fn ledge_scene() -> SceneGraph {
    let mut scene = SceneGraph::new(32);
    spawn_top_floor(&mut scene, 1, 4, 1, 3, 1.5);
    spawn_top_floor(&mut scene, 5, 8, 1, 3, 0.0);
    scene
}

#[test]
fn ledge_drop_adds_one_way_portals_only_within_limit() {
    let top_start = [2.5, 1.5, 2.5];
    let bottom_goal = [6.5, 0.0, 2.5];

    // Without group limits (0.0) a 1.5 m drop is unreachable on the polygon graph.
    let legacy = bare_bake(&ledge_scene());
    assert_eq!(
        legacy.find_path(top_start, bottom_goal, 64),
        Err(NavigationError::Unreachable)
    );

    // An insufficient 1.0 m drop limit still rejects the 1.5 m drop.
    let mut small_scene = ledge_scene();
    spawn_group(&mut small_scene, jump_ledge_group("small", 1.0, 0.0));
    let small = bake_for_group(&small_scene, "small").expect("small ledge bake");
    assert_eq!(
        small.find_path(top_start, bottom_goal, 64),
        Err(NavigationError::Unreachable)
    );
    assert_eq!(small.link_count(), 0);

    // A 2.0 m drop limit admits the one-way descent only.
    let mut drop_scene = ledge_scene();
    spawn_group(&mut drop_scene, jump_ledge_group("drop", 2.0, 0.0));
    let mesh = bake_for_group(&drop_scene, "drop").expect("ledge bake");
    assert_eq!(mesh.link_count(), 0);
    assert_eq!(mesh.bake_metadata().unwrap().link_count, 0);
    assert_eq!(mesh.bake_metadata().unwrap().risers, 0);
    let down = mesh
        .find_path(top_start, bottom_goal, 64)
        .expect("downhill ledge drop must be routable");
    assert!(down.polygons.len() >= 2);
    assert_ne!(down.polygons.first(), down.polygons.last());
    for point in &down.points {
        assert!(
            mesh.sample_position(*point, 0.01).is_some(),
            "route waypoint {point:?} must lie on the baked mesh"
        );
    }
    assert_eq!(
        mesh.find_path(bottom_goal, top_start, 64),
        Err(NavigationError::Unreachable),
        "ledge drop must stay one-way without a climbable return"
    );

    let again = bake_for_group(&drop_scene, "drop").expect("repeat bake");
    assert_eq!(
        mesh.bake_metadata().unwrap().fingerprint,
        again.bake_metadata().unwrap().fingerprint
    );
    assert_eq!(again.find_path(top_start, bottom_goal, 64), Ok(down));
}

#[test]
fn max_jump_across_bridges_gap_up_to_horizontal_limit() {
    // Cell radius erosion removes one border cell per side at cell_size = 1.0.
    // Floors over cells x=1..=3 and x=6..=8 (z=1..=3) therefore bake into single
    // 1x1 m polygons on cell x=2 (centre 2.5) and cell x=7 (centre 7.5), whose
    // centres are exactly 5.0 m apart horizontally.
    let build = |left_end: usize, right_start: usize, right_end: usize, jump: f32| {
        let mut scene = SceneGraph::new(32);
        spawn_top_floor(&mut scene, 1, left_end, 1, 3, 0.0);
        spawn_top_floor(&mut scene, right_start, right_end, 1, 3, 0.0);
        spawn_group(&mut scene, jump_ledge_group("jumper", 0.0, jump));
        let settings = SceneNavigationSettings {
            width: 12,
            ..ledge_navigation()
        };
        let mut budget = SupportQueryBudget::new(65_536).expect("query budget");
        SceneNavMesh::bake_with_group(
            &scene,
            NavMeshBakeSettings::new(settings),
            "jumper",
            SceneNavigationGrid::MAX_CELLS,
            64,
            &mut budget,
        )
        .expect("jump bake")
    };
    let start = [2.5, 0.0, 2.5];
    let goal = [7.5, 0.0, 2.5];
    assert_eq!(
        build(3, 6, 8, 0.0).find_path(start, goal, 64),
        Err(NavigationError::Unreachable)
    );
    assert_eq!(
        build(3, 6, 8, 4.0).find_path(start, goal, 64),
        Err(NavigationError::Unreachable)
    );
    let mesh = build(3, 6, 8, 5.0);
    assert_eq!(mesh.polygon_count(), 2);
    assert_eq!(mesh.link_count(), 0);
    assert_eq!(mesh.bake_metadata().unwrap().link_count, 0);
    let forward = mesh.find_path(start, goal, 64).expect("jump across gap");
    assert_eq!(forward.polygons.len(), 2);
    assert_eq!(forward.points.len(), 3);
    for point in &forward.points {
        assert!(
            mesh.sample_position(*point, 0.01).is_some(),
            "jump waypoint on mesh: {point:?}"
        );
    }
    assert!(
        forward.points[1][0] >= 7.0,
        "jump waypoint on target side: {:?}",
        forward.points[1]
    );
    assert!(
        mesh.find_path(goal, start, 64).is_ok(),
        "flat jump is symmetric"
    );

    // Wider gap (walkable centres 2.5 and 9.5 -> 7.0 m) exceeds the 5.0 m limit.
    assert_eq!(
        build(3, 8, 10, 5.0).find_path(start, [9.5, 0.0, 2.5], 64),
        Err(NavigationError::Unreachable)
    );
}
