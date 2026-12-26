use super::super::{
    NavAreaElement, NavObstacleElement, NpcNavMeshDestination, SceneNavigationError,
    prepare_npc_routes,
};
use super::SceneNavMesh;
use crate::navigation::NavPolygonElement;
use crate::{CharacterBody, SupportQueryBudget};
use glam::Vec3;
use std::collections::BTreeMap;
use voxy_navigation::NavigationError;
use voxy_scene::{NodeId, SceneGraph, Transform};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn two_row(scene: &mut SceneGraph) -> TestResult {
    for (x0, x1, z0, z1) in [
        (0.0, 1.0, 0.0, 1.0),
        (1.0, 2.0, 0.0, 1.0),
        (2.0, 3.0, 0.0, 1.0),
        (0.0, 1.0, 1.0, 2.0),
        (1.0, 2.0, 1.0, 2.0),
        (2.0, 3.0, 1.0, 2.0),
    ] {
        let node = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            node,
            NavPolygonElement {
                vertices: vec![[x0, 0.0, z0], [x1, 0.0, z0], [x1, 0.0, z1], [x0, 0.0, z1]],
            },
        )?;
    }
    Ok(())
}

fn add_obstacle(
    scene: &mut SceneGraph,
    shape: NavObstacleElement,
    translation: Vec3,
) -> Result<NodeId, Box<dyn std::error::Error>> {
    let node = scene.spawn(
        None,
        Transform {
            translation,
            ..Default::default()
        },
    )?;
    scene.insert_component(node, shape)?;
    Ok(node)
}

fn add_owner(
    scene: &mut SceneGraph,
    translation: [f32; 3],
) -> Result<NodeId, Box<dyn std::error::Error>> {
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

fn add_area(
    scene: &mut SceneGraph,
    name: &str,
    cost: f32,
    min: [f32; 3],
    max: [f32; 3],
) -> Result<NodeId, Box<dyn std::error::Error>> {
    let node = scene.spawn(None, Transform::default())?;
    scene.insert_component(
        node,
        NavAreaElement {
            name: name.into(),
            cost,
            min,
            max,
        },
    )?;
    Ok(node)
}

fn route_waypoints(
    route: &super::super::NpcRoute,
) -> Result<Vec<[f64; 3]>, Box<dyn std::error::Error>> {
    let value = serde_json::to_value(route)?;
    Ok(serde_json::from_value(value["waypoints"].clone())?)
}

#[expect(
    clippy::too_many_lines,
    reason = "covers box/cylinder centroid carving, point endpoints, inactive and malformed obstacles"
)]
#[test]
fn navmesh_obstacles_carve_centroid_polygons_and_reject_blocked_endpoints() -> TestResult {
    let mut scene = SceneGraph::new(32);
    two_row(&mut scene)?;
    let direct = SceneNavMesh::build(&scene, |_| None)?;
    assert_eq!(
        direct
            .find_path([0.5, 0.0, 0.5], [2.5, 0.0, 0.5], 64)?
            .polygons,
        vec![0, 1, 2]
    );

    let obstacle = add_obstacle(
        &mut scene,
        NavObstacleElement::Box {
            half_extents: [0.3, 1.0, 0.3],
        },
        Vec3::new(1.5, 0.0, 0.5),
    )?;
    let carved = SceneNavMesh::build(&scene, |_| None)?;
    // Blocked polygons remain addressable; only their traversal is removed.
    assert_eq!(carved.polygon_count(), 6);
    let detour = carved.find_path([0.5, 0.0, 0.5], [2.5, 0.0, 0.5], 64)?;
    assert_eq!(detour.polygons, vec![0, 3, 4, 5, 2]);
    assert!(!detour.polygons.contains(&1));
    assert_eq!(
        carved.find_path([0.5, 0.0, 0.5], [1.5, 0.0, 0.5], 64),
        Err(NavigationError::BlockedEndpoint)
    );
    assert_eq!(
        carved.find_path([1.5, 0.0, 0.5], [2.5, 0.0, 0.5], 64),
        Err(NavigationError::BlockedEndpoint)
    );
    assert_eq!(
        carved.find_path_filtered([0.5, 0.0, 0.5], [1.5, 0.0, 0.5], 64, None),
        Err(NavigationError::BlockedEndpoint)
    );

    // A destination whose goal is inside the blocked polygon is rejected.
    let owner = add_owner(&mut scene, [0.5, 0.0, 0.5])?;
    let destination = NpcNavMeshDestination {
        goal: [1.5, 0.0, 0.5],
        area_filter: None,
        cost_overrides: BTreeMap::new(),
    };
    scene.insert_component(owner, destination.clone())?;
    assert!(matches!(
        prepare_npc_routes(&scene, 8, &mut SupportQueryBudget::new(1024)?),
        Err(SceneNavigationError::Navigation(
            NavigationError::BlockedEndpoint
        ))
    ));

    // A small obstacle whose footprint misses the polygon centroid leaves the
    // polygon walkable but still rejects a start/goal point inside it.
    scene.set_local(
        obstacle,
        Transform {
            translation: Vec3::new(1.2, 0.0, 0.5),
            ..Default::default()
        },
    )?;
    *scene
        .component_mut::<NavObstacleElement>(obstacle)?
        .expect("obstacle") = NavObstacleElement::Box {
        half_extents: [0.05, 1.0, 0.05],
    };
    let point_mesh = SceneNavMesh::build(&scene, |_| None)?;
    assert_eq!(
        point_mesh
            .find_path([0.5, 0.0, 0.5], [2.5, 0.0, 0.5], 64)?
            .polygons,
        vec![0, 1, 2]
    );
    scene.insert_component(
        owner,
        NpcNavMeshDestination {
            goal: [1.2, 0.0, 0.5],
            area_filter: None,
            cost_overrides: BTreeMap::new(),
        },
    )?;
    assert_eq!(
        point_mesh.find_path([0.5, 0.0, 0.5], [1.2, 0.0, 0.5], 64),
        Err(NavigationError::BlockedEndpoint)
    );
    assert!(matches!(
        prepare_npc_routes(&scene, 8, &mut SupportQueryBudget::new(1024)?),
        Err(SceneNavigationError::Navigation(
            NavigationError::BlockedEndpoint
        ))
    ));
    scene.insert_component(owner, destination.clone())?;
    scene.set_local(
        owner,
        Transform {
            translation: Vec3::new(1.2, 0.0, 0.5),
            ..Default::default()
        },
    )?;
    assert_eq!(
        point_mesh.find_path([1.2, 0.0, 0.5], [2.5, 0.0, 0.5], 64),
        Err(NavigationError::BlockedEndpoint)
    );
    assert!(matches!(
        prepare_npc_routes(&scene, 8, &mut SupportQueryBudget::new(1024)?),
        Err(SceneNavigationError::Navigation(
            NavigationError::BlockedEndpoint
        ))
    ));
    scene.set_local(
        owner,
        Transform {
            translation: Vec3::new(0.5, 0.0, 0.5),
            ..Default::default()
        },
    )?;

    // Cylinder carving uses the same centroid containment.
    *scene
        .component_mut::<NavObstacleElement>(obstacle)?
        .expect("obstacle") = NavObstacleElement::Cylinder {
        radius: 0.6,
        half_height: 1.0,
    };
    scene.set_local(
        obstacle,
        Transform {
            translation: Vec3::new(1.5, 0.0, 0.5),
            ..Default::default()
        },
    )?;
    let cylinder = SceneNavMesh::build(&scene, |_| None)?;
    assert_eq!(
        cylinder
            .find_path([0.5, 0.0, 0.5], [2.5, 0.0, 0.5], 64)?
            .polygons,
        vec![0, 3, 4, 5, 2]
    );

    // An obstacle floating above the polygon layer does not block it.
    scene.set_local(
        obstacle,
        Transform {
            translation: Vec3::new(1.5, 5.0, 0.5),
            ..Default::default()
        },
    )?;
    let floating = SceneNavMesh::build(&scene, |_| None)?;
    assert_eq!(
        floating
            .find_path([0.5, 0.0, 0.5], [2.5, 0.0, 0.5], 64)?
            .polygons,
        vec![0, 1, 2]
    );
    scene.set_local(
        obstacle,
        Transform {
            translation: Vec3::new(1.5, 0.0, 0.5),
            ..Default::default()
        },
    )?;

    // Inactive obstacles are ignored; malformed inactive ones are rejected.
    scene.set_active(obstacle, false)?;
    let inactive = SceneNavMesh::build(&scene, |_| None)?;
    assert_eq!(
        inactive
            .find_path([0.5, 0.0, 0.5], [2.5, 0.0, 0.5], 64)?
            .polygons,
        vec![0, 1, 2]
    );
    *scene
        .component_mut::<NavObstacleElement>(obstacle)?
        .expect("obstacle") = NavObstacleElement::Cylinder {
        radius: 0.0,
        half_height: 1.0,
    };
    assert!(matches!(
        SceneNavMesh::build(&scene, |_| None),
        Err(SceneNavigationError::AuthoredNavObstacle)
    ));
    assert!(matches!(
        prepare_npc_routes(&scene, 8, &mut SupportQueryBudget::new(1024)?),
        Err(SceneNavigationError::AuthoredNavObstacle)
    ));
    Ok(())
}

#[test]
fn navmesh_cost_overrides_pick_destination_polygon_cost_and_respect_filters() -> TestResult {
    let mut scene = SceneGraph::new(32);
    two_row(&mut scene)?;
    let _expensive = add_area(
        &mut scene,
        "expensive",
        50.0,
        [1.0, -1.0, 0.0],
        [2.0, 1.0, 1.0],
    )?;
    let _safe = add_area(&mut scene, "safe", 1.0, [0.0, -1.0, 0.0], [3.0, 1.0, 2.0])?;
    let mesh = SceneNavMesh::build(&scene, |_| None)?;
    assert_eq!(mesh.polygon_area(1), Some("expensive"));
    assert_eq!(mesh.polygon_cost(1), 50.0);
    let detour = mesh.find_path([0.5, 0.0, 0.5], [2.5, 0.0, 0.5], 64)?;
    assert_eq!(detour.polygons, vec![0, 3, 4, 5, 2]);

    let mut overrides = BTreeMap::new();
    overrides.insert("expensive".to_string(), 0.1);
    let cheap =
        mesh.find_path_with_overrides([0.5, 0.0, 0.5], [2.5, 0.0, 0.5], 64, None, &overrides)?;
    assert_eq!(cheap.polygons, vec![0, 1, 2]);
    assert_eq!(mesh.polygon_cost(1), 50.0, "overrides are query-local");
    assert_eq!(
        mesh.find_path_with_overrides(
            [0.5, 0.0, 0.5],
            [2.5, 0.0, 0.5],
            64,
            None,
            &BTreeMap::new()
        )?,
        detour
    );

    let safe_only = vec!["safe".to_string()];
    assert_eq!(
        mesh.find_path_with_overrides(
            [0.5, 0.0, 0.5],
            [2.5, 0.0, 0.5],
            64,
            Some(&safe_only),
            &overrides
        )?
        .polygons,
        vec![0, 3, 4, 5, 2],
        "area_filter still blocks the cheap overriding area"
    );
    let both = vec!["safe".to_string(), "expensive".to_string()];
    assert_eq!(
        mesh.find_path_with_overrides(
            [0.5, 0.0, 0.5],
            [2.5, 0.0, 0.5],
            64,
            Some(&both),
            &overrides
        )?
        .polygons,
        vec![0, 1, 2]
    );

    let owner = add_owner(&mut scene, [0.5, 0.0, 0.5])?;
    let mut destination = NpcNavMeshDestination {
        goal: [2.5, 0.0, 0.5],
        area_filter: None,
        cost_overrides: overrides.clone(),
    };
    scene.insert_component(owner, destination.clone())?;
    let routes = prepare_npc_routes(&scene, 8, &mut SupportQueryBudget::new(1024)?)?;
    let cheap_waypoints = route_waypoints(&routes[0].1)?;
    assert_eq!(
        cheap_waypoints,
        mesh.waypoints_with_overrides([0.5, 0.0, 0.5], [2.5, 0.0, 0.5], 64, None, &overrides)?
    );
    assert!(cheap_waypoints.contains(&[1.0, 0.0, 0.5]));

    destination.cost_overrides.clear();
    scene.insert_component(owner, destination.clone())?;
    let routes = prepare_npc_routes(&scene, 8, &mut SupportQueryBudget::new(1024)?)?;
    let detour_waypoints = route_waypoints(&routes[0].1)?;
    assert_eq!(
        detour_waypoints,
        mesh.waypoints([0.5, 0.0, 0.5], [2.5, 0.0, 0.5], 64)?
    );
    assert!(!detour_waypoints.contains(&[1.0, 0.0, 0.5]));
    Ok(())
}

#[test]
fn navmesh_cost_overrides_reject_unknown_inactive_and_out_of_range_names() -> TestResult {
    let mut scene = SceneGraph::new(32);
    two_row(&mut scene)?;
    let _expensive = add_area(
        &mut scene,
        "expensive",
        50.0,
        [1.0, -1.0, 0.0],
        [2.0, 1.0, 1.0],
    )?;
    let hidden = add_area(&mut scene, "hidden", 1.0, [1.0, -1.0, 0.0], [2.0, 1.0, 1.0])?;
    scene.set_active(hidden, false)?;
    let owner = add_owner(&mut scene, [0.5, 0.0, 0.5])?;
    let mut destination = NpcNavMeshDestination {
        goal: [2.5, 0.0, 0.5],
        area_filter: None,
        cost_overrides: BTreeMap::new(),
    };
    destination.cost_overrides.insert("ghost".to_string(), 0.5);
    scene.insert_component(owner, destination.clone())?;
    assert!(matches!(
        SceneNavMesh::build(&scene, |_| None),
        Err(SceneNavigationError::UnknownNavArea)
    ));
    assert!(matches!(
        prepare_npc_routes(&scene, 8, &mut SupportQueryBudget::new(1024)?),
        Err(SceneNavigationError::UnknownNavArea)
    ));

    destination.cost_overrides.clear();
    destination.cost_overrides.insert("hidden".to_string(), 0.5);
    scene.insert_component(owner, destination.clone())?;
    assert!(matches!(
        SceneNavMesh::build(&scene, |_| None),
        Err(SceneNavigationError::UnknownNavArea)
    ));

    for invalid in [0.0, 0.05, 100.01, f32::NAN, f32::INFINITY] {
        destination.cost_overrides.clear();
        destination
            .cost_overrides
            .insert("expensive".to_string(), invalid);
        scene.insert_component(owner, destination.clone())?;
        assert!(
            matches!(
                SceneNavMesh::build(&scene, |_| None),
                Err(SceneNavigationError::AuthoredNavCostOverride)
            ),
            "invalid override {invalid} must be rejected"
        );
    }

    destination.cost_overrides.clear();
    destination
        .cost_overrides
        .insert("bad name".to_string(), 0.5);
    scene.insert_component(owner, destination.clone())?;
    assert!(matches!(
        SceneNavMesh::build(&scene, |_| None),
        Err(SceneNavigationError::AuthoredNavCostOverride)
    ));

    // Valid boundary multipliers are accepted: the low bound makes the area
    // cheaper and the high bound keeps it expensive.
    for (valid, expected) in [(0.1_f32, vec![0, 1, 2]), (100.0_f32, vec![0, 3, 4, 5, 2])] {
        destination.cost_overrides.clear();
        destination
            .cost_overrides
            .insert("expensive".to_string(), valid);
        scene.insert_component(owner, destination.clone())?;
        let mesh = SceneNavMesh::build(&scene, |_| None)?;
        assert_eq!(
            mesh.find_path_with_overrides(
                [0.5, 0.0, 0.5],
                [2.5, 0.0, 0.5],
                64,
                None,
                &destination.cost_overrides
            )?
            .polygons,
            expected
        );
    }
    Ok(())
}
