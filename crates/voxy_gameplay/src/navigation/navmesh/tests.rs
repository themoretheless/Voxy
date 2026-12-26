use super::*;
use crate::navigation::{
    NavAreaElement, NavBoundsElement, NpcDestination, NpcRoute, prepare_npc_routes,
    prepare_npc_routes_with_resolver,
};
use crate::{BoxCollider, CharacterBody, PhysicsError, SupportQueryBudget};
use glam::{DVec3, Vec3};
use std::collections::BTreeMap;
use voxy_navigation::NavigationError;
use voxy_scene::{SceneClipboard, SceneDocument, SceneGraph, Transform};

struct Fixture {
    scene: SceneGraph,
    ids: BTreeMap<ObjectId, NodeId>,
}

impl Fixture {
    fn new(capacity: usize) -> Self {
        Self {
            scene: SceneGraph::new(capacity),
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

    fn build(&self) -> Result<SceneNavMesh, SceneNavigationError> {
        SceneNavMesh::build(&self.scene, |id| self.resolve(id))
    }

    fn prepare(
        &self,
        collider_capacity: usize,
    ) -> Result<Vec<(NodeId, NpcRoute)>, SceneNavigationError> {
        let mut budget = SupportQueryBudget::new(1024).unwrap();
        prepare_npc_routes_with_resolver(&self.scene, collider_capacity, &mut budget, |id| {
            self.resolve(id)
        })
    }
}

fn quad(x0: f32, x1: f32, z0: f32, z1: f32, y: f32) -> NavPolygonElement {
    NavPolygonElement {
        vertices: vec![[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]],
    }
}

fn add_polygon(
    fixture: &mut Fixture,
    id: &str,
    x0: f32,
    x1: f32,
    z0: f32,
    z1: f32,
    y: f32,
) -> NodeId {
    let node = fixture.spawn(id, [0.0; 3]);
    fixture
        .scene
        .insert_component(node, quad(x0, x1, z0, z1, y))
        .unwrap();
    node
}

fn add_link(
    fixture: &mut Fixture,
    id: &str,
    from: &str,
    to: &str,
    midpoint: [f32; 3],
    cost: f32,
    bidirectional: bool,
) -> NodeId {
    let node = fixture.spawn(id, [0.0; 3]);
    fixture
        .scene
        .insert_component(
            node,
            NavMeshLinkElement {
                from: ObjectId(from.into()),
                to: ObjectId(to.into()),
                midpoint,
                cost,
                bidirectional,
            },
        )
        .unwrap();
    node
}

fn add_character(fixture: &mut Fixture, id: &str, translation: [f32; 3]) -> NodeId {
    let node = fixture.spawn(id, translation);
    fixture
        .scene
        .insert_component(
            node,
            CharacterBody {
                half_extents: [0.1; 3],
                speed: 3.0,
                ..Default::default()
            },
        )
        .unwrap();
    node
}

fn route_waypoints(route: &NpcRoute) -> Vec<[f64; 3]> {
    let value = serde_json::to_value(route).unwrap();
    serde_json::from_value(value["waypoints"].clone()).unwrap()
}

fn add_bounds(fixture: &mut Fixture, id: &str, min: [f32; 3], max: [f32; 3]) -> NodeId {
    let node = fixture.spawn(id, [0.0; 3]);
    fixture
        .scene
        .insert_component(node, NavBoundsElement { min, max })
        .unwrap();
    node
}

#[test]
fn adjacent_polygons_route_and_prepare_a_character_route() {
    let mut fixture = Fixture::new(8);
    add_polygon(&mut fixture, "polygon-a", 0., 1., 0., 1., 0.);
    add_polygon(&mut fixture, "polygon-b", 1., 2., 0., 1., 0.);
    let mesh = fixture.build().unwrap();
    assert_eq!(mesh.polygon_count(), 2);
    assert_eq!(mesh.link_count(), 0);
    let path = mesh
        .find_path([0.5, 0.0, 0.5], [1.5, 0.0, 0.5], 16)
        .unwrap();
    assert_eq!(path.polygons, vec![0, 1]);
    assert_eq!(
        path.points,
        vec![[0.5, 0.0, 0.5], [1.0, 0.0, 0.5], [1.5, 0.0, 0.5]]
    );
    assert_eq!(
        mesh.waypoints([0.5, 0.0, 0.5], [1.5, 0.0, 0.5], 16)
            .unwrap(),
        vec![[0.5, 0.0, 0.5], [1.0, 0.0, 0.5], [1.5, 0.0, 0.5]]
    );

    let owner = add_character(&mut fixture, "npc", [0.625, 0.0, 0.375]);
    fixture
        .scene
        .insert_component(
            owner,
            NpcNavMeshDestination {
                goal: [1.5, 0.0, 0.5],
                area_filter: None,
                cost_overrides: Default::default(),
            },
        )
        .unwrap();
    let routes = fixture.prepare(8).unwrap();
    let [(route_owner, route)] = routes.as_slice() else {
        panic!("expected one polygon route");
    };
    assert_eq!(*route_owner, owner);
    assert_eq!(route.goal(), DVec3::new(1.5, 0.0, 0.5));
    assert_eq!(
        route_waypoints(route),
        vec![[0.625, 0.0, 0.375], [1.0, 0.0, 0.5], [1.5, 0.0, 0.5]]
    );

    let mut budget = SupportQueryBudget::new(1024).unwrap();
    let compatibility = prepare_npc_routes(&fixture.scene, 8, &mut budget).unwrap();
    assert_eq!(compatibility.len(), 1);
    assert_eq!(compatibility[0].0, owner);
}

#[test]
fn navmesh_links_connect_islands_and_need_a_durable_resolver() {
    let mut fixture = Fixture::new(8);
    add_polygon(&mut fixture, "polygon-a", 0., 1., 0., 1., 0.);
    add_polygon(&mut fixture, "polygon-b", 3., 4., 0., 1., 0.);
    assert_eq!(
        fixture
            .build()
            .unwrap()
            .find_path([0.5, 0., 0.5], [3.5, 0., 0.5], 16),
        Err(NavigationError::Unreachable)
    );
    let link = add_link(
        &mut fixture,
        "bridge",
        "polygon-a",
        "polygon-b",
        [2.0, 0.0, 0.5],
        2.0,
        true,
    );
    let mesh = fixture.build().unwrap();
    assert_eq!(mesh.link_count(), 1);
    let forward = mesh.find_path([0.5, 0., 0.5], [3.5, 0., 0.5], 16).unwrap();
    assert_eq!(forward.polygons, vec![0, 1]);
    assert_eq!(
        forward.points,
        vec![[0.5, 0., 0.5], [2.0, 0., 0.5], [3.5, 0., 0.5]]
    );
    let reverse = mesh.find_path([3.5, 0., 0.5], [0.5, 0., 0.5], 16).unwrap();
    assert_eq!(reverse.polygons, vec![1, 0]);
    assert_eq!(
        reverse.points,
        vec![[3.5, 0., 0.5], [2.0, 0., 0.5], [0.5, 0., 0.5]]
    );

    let owner = add_character(&mut fixture, "npc", [0.5, 0., 0.5]);
    fixture
        .scene
        .insert_component(
            owner,
            NpcNavMeshDestination {
                goal: [3.5, 0., 0.5],
                area_filter: None,
                cost_overrides: Default::default(),
            },
        )
        .unwrap();
    let mut budget = SupportQueryBudget::new(1024).unwrap();
    assert!(matches!(
        prepare_npc_routes(&fixture.scene, 8, &mut budget),
        Err(SceneNavigationError::MissingNavMeshLinkTarget)
    ));
    let routes = fixture.prepare(8).unwrap();
    assert_eq!(routes.len(), 1);
    assert_eq!(
        route_waypoints(&routes[0].1),
        vec![[0.5, 0., 0.5], [2.0, 0., 0.5], [3.5, 0., 0.5]]
    );

    fixture
        .scene
        .insert_component(
            link,
            NavMeshLinkElement {
                from: ObjectId("polygon-a".into()),
                to: ObjectId("polygon-b".into()),
                midpoint: [2.0, 0.0, 0.5],
                cost: 2.0,
                bidirectional: false,
            },
        )
        .unwrap();
    let mesh = fixture.build().unwrap();
    assert!(mesh.find_path([0.5, 0., 0.5], [3.5, 0., 0.5], 16).is_ok());
    assert_eq!(
        mesh.find_path([3.5, 0., 0.5], [0.5, 0., 0.5], 16),
        Err(NavigationError::Unreachable)
    );
}

#[test]
fn invalid_polygons_and_links_are_rejected_without_publication() {
    let mut fixture = Fixture::new(8);
    let polygon_a = add_polygon(&mut fixture, "polygon-a", 0., 1., 0., 1., 0.);
    add_polygon(&mut fixture, "polygon-b", 3., 4., 0., 1., 0.);
    let invalid_polygons = [
        NavPolygonElement {
            vertices: vec![[0., 0., 0.], [1., 0., 0.]],
        },
        NavPolygonElement {
            vertices: vec![[0., 0., 0.], [1., 0., 0.], [0.25, 0., 0.25], [0., 0., 1.]],
        },
        NavPolygonElement {
            vertices: vec![[0., 0., 0.], [1., 0., 0.], [1., 0., 1.], [0., 1., 1.]],
        },
        NavPolygonElement {
            vertices: (0..=voxy_navigation::navmesh::MAX_POLYGON_VERTICES)
                .map(|index| [index as f32, 0., 0.])
                .collect(),
        },
        NavPolygonElement {
            vertices: vec![[0., 0., 0.], [1., 0., 0.], [f32::NAN, 0., 1.]],
        },
        NavPolygonElement {
            vertices: vec![
                [1.0e7, 0., 0.],
                [1.0e7 + 1., 0., 0.],
                [1.0e7 + 1., 0., 1.],
                [1.0e7, 0., 1.],
            ],
        },
    ];
    for polygon in invalid_polygons {
        fixture.scene.insert_component(polygon_a, polygon).unwrap();
        assert!(matches!(
            fixture.build(),
            Err(SceneNavigationError::AuthoredPolygon)
        ));
        assert!(crate::validate_game_descriptors(&fixture.scene, 8).is_err());
    }
    fixture
        .scene
        .insert_component(polygon_a, quad(0., 1., 0., 1., 0.))
        .unwrap();

    let link = fixture.spawn("link", [0.0; 3]);
    let valid = NavMeshLinkElement {
        from: ObjectId("polygon-a".into()),
        to: ObjectId("polygon-b".into()),
        midpoint: [2.0, 0.0, 0.5],
        cost: 2.0,
        bidirectional: true,
    };
    let invalid_links = [
        NavMeshLinkElement {
            from: ObjectId("polygon-a".into()),
            to: ObjectId("polygon-a".into()),
            ..valid.clone()
        },
        NavMeshLinkElement {
            from: ObjectId(String::new()),
            ..valid.clone()
        },
        NavMeshLinkElement {
            midpoint: [f32::NAN, 0.0, 0.5],
            ..valid.clone()
        },
        NavMeshLinkElement {
            cost: -1.0,
            ..valid.clone()
        },
        NavMeshLinkElement {
            cost: f32::INFINITY,
            ..valid.clone()
        },
        NavMeshLinkElement {
            cost: 2_000_000.0,
            ..valid.clone()
        },
    ];
    for invalid in invalid_links {
        fixture.scene.insert_component(link, invalid).unwrap();
        assert!(matches!(
            fixture.build(),
            Err(SceneNavigationError::AuthoredNavMeshLink)
        ));
        assert!(crate::validate_game_descriptors(&fixture.scene, 8).is_err());
    }
    fixture.scene.insert_component(link, valid).unwrap();
    let mesh = fixture.build().unwrap();
    assert_eq!(mesh.polygon_count(), 2);
    assert_eq!(mesh.link_count(), 1);
}

#[test]
fn link_targets_reject_missing_inactive_self_and_duplicate_identities() {
    let mut fixture = Fixture::new(12);
    add_polygon(&mut fixture, "polygon-a", 0., 1., 0., 1., 0.);
    let polygon_b = add_polygon(&mut fixture, "polygon-b", 3., 4., 0., 1., 0.);
    let prop = fixture.spawn("prop", [0.0; 3]);
    let link = add_link(
        &mut fixture,
        "link",
        "polygon-a",
        "ghost",
        [2.0, 0.0, 0.5],
        2.0,
        true,
    );
    assert!(matches!(
        fixture.build(),
        Err(SceneNavigationError::MissingNavMeshLinkTarget)
    ));

    fixture
        .scene
        .insert_component(
            link,
            NavMeshLinkElement {
                from: ObjectId("polygon-a".into()),
                to: ObjectId("prop".into()),
                midpoint: [2.0, 0.0, 0.5],
                cost: 2.0,
                bidirectional: true,
            },
        )
        .unwrap();
    assert!(matches!(
        fixture.build(),
        Err(SceneNavigationError::MissingNavMeshLinkTarget)
    ));
    assert!(
        fixture
            .scene
            .component::<NavPolygonElement>(prop)
            .unwrap()
            .is_none()
    );

    fixture
        .scene
        .insert_component(
            link,
            NavMeshLinkElement {
                from: ObjectId("polygon-a".into()),
                to: ObjectId("polygon-b".into()),
                midpoint: [2.0, 0.0, 0.5],
                cost: 2.0,
                bidirectional: true,
            },
        )
        .unwrap();
    fixture.scene.set_active(polygon_b, false).unwrap();
    assert!(matches!(
        fixture.build(),
        Err(SceneNavigationError::InactiveNavMeshLinkTarget)
    ));
    fixture.scene.set_active(polygon_b, true).unwrap();

    let duplicate = add_link(
        &mut fixture,
        "duplicate",
        "polygon-b",
        "polygon-a",
        [2.0, 0.0, 0.5],
        2.0,
        false,
    );
    assert!(matches!(
        fixture.build(),
        Err(SceneNavigationError::DuplicateNavMeshLink)
    ));
    fixture.scene.set_active(duplicate, false).unwrap();
    assert_eq!(fixture.build().unwrap().link_count(), 1);

    fixture.scene.set_active(duplicate, true).unwrap();
    fixture
        .scene
        .remove_component::<NavMeshLinkElement>(duplicate)
        .unwrap();
    let polygon_a = fixture.resolve(&ObjectId("polygon-a".into())).unwrap();
    assert!(matches!(
        SceneNavMesh::build(&fixture.scene, |_| Some(polygon_a)),
        Err(SceneNavigationError::AuthoredNavMeshLink)
    ));
}

#[test]
fn inactive_polygon_nodes_are_excluded_from_mesh_and_routes() {
    let mut fixture = Fixture::new(8);
    add_polygon(&mut fixture, "polygon-a", 0., 1., 0., 1., 0.);
    let polygon_b = add_polygon(&mut fixture, "polygon-b", 1., 2., 0., 1., 0.);
    fixture.scene.set_active(polygon_b, false).unwrap();
    let mesh = fixture.build().unwrap();
    assert_eq!(mesh.polygon_count(), 1);
    assert_eq!(
        mesh.find_path([0.5, 0., 0.5], [1.5, 0., 0.5], 16),
        Err(NavigationError::BlockedEndpoint)
    );

    let owner = add_character(&mut fixture, "npc", [0.5, 0., 0.5]);
    fixture
        .scene
        .insert_component(
            owner,
            NpcNavMeshDestination {
                goal: [1.5, 0., 0.5],
                area_filter: None,
                cost_overrides: Default::default(),
            },
        )
        .unwrap();
    assert!(matches!(
        fixture.prepare(8),
        Err(SceneNavigationError::Navigation(
            NavigationError::BlockedEndpoint
        ))
    ));
    fixture.scene.set_active(owner, false).unwrap();
    assert!(fixture.prepare(8).unwrap().is_empty());
    let polygon_a = fixture.resolve(&ObjectId("polygon-a".into())).unwrap();
    fixture.scene.set_active(polygon_a, false).unwrap();
    assert!(fixture.prepare(8).unwrap().is_empty());
    assert!(matches!(
        fixture.build(),
        Err(SceneNavigationError::Navigation(NavigationError::Capacity))
    ));
}

#[test]
fn polygon_link_and_expansion_budgets_are_enforced() {
    let mut fixture = Fixture::new(300);
    for index in 0..=SceneNavMesh::MAX_POLYGONS {
        add_polygon(
            &mut fixture,
            &format!("polygon-{index}"),
            index as f32,
            index as f32 + 1.0,
            0.,
            1.,
            0.,
        );
    }
    assert!(matches!(
        fixture.build(),
        Err(SceneNavigationError::Navigation(NavigationError::Capacity))
    ));

    let mut chain = Fixture::new(8);
    for index in 0..3 {
        add_polygon(
            &mut chain,
            &format!("chain-{index}"),
            index as f32,
            index as f32 + 1.,
            0.,
            1.,
            0.,
        );
    }
    let mesh = chain.build().unwrap();
    let start = [0.5, 0., 0.5];
    let goal = [2.5, 0., 0.5];
    assert_eq!(
        mesh.find_path(start, goal, 0),
        Err(NavigationError::BudgetExceeded)
    );
    assert_eq!(
        mesh.find_path(start, goal, 1),
        Err(NavigationError::BudgetExceeded)
    );
    assert!(mesh.find_path(start, goal, 2).is_ok());
    assert!(mesh.find_path(start, goal, usize::MAX).is_ok());

    let mut links = Fixture::new(64);
    for index in 0..10 {
        add_polygon(
            &mut links,
            &format!("p-{index}"),
            index as f32 * 2.0,
            index as f32 * 2.0 + 1.0,
            0.,
            1.,
            0.,
        );
    }
    let mut pairs = Vec::new();
    for from in 0..10 {
        for to in (from + 1)..10 {
            pairs.push((from, to));
        }
    }
    for (index, (from, to)) in pairs.into_iter().take(41).enumerate() {
        add_link(
            &mut links,
            &format!("link-{index}"),
            &format!("p-{from}"),
            &format!("p-{to}"),
            [0.0, 0.0, 0.5],
            1.0,
            true,
        );
    }
    assert!(matches!(
        links.build(),
        Err(SceneNavigationError::Navigation(NavigationError::Capacity))
    ));
}

const NAVMESH_DOCUMENT: &str = r#"{"version":1,"objects":[
  {"id":"poly-a","parent":null,"name":"A","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.nav-polygon.v1":{"vertices":[[0,0,0],[1,0,0],[1,0,1],[0,0,1]]}}},
  {"id":"poly-b","parent":null,"name":"B","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.nav-polygon.v1":{"vertices":[[3,0,0],[4,0,0],[4,0,1],[3,0,1]]}}},
  {"id":"link","parent":null,"name":"Link","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.nav-mesh-link.v1":{"from":"poly-a","to":"poly-b","midpoint":[2,0,0.5],"cost":2.0,"bidirectional":true}}},
  {"id":"npc","parent":null,"name":"NPC","active":true,"translation":[0.5,0,0.5],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.character.v1":{"half_extents":[0.1,0.1,0.1],"speed":3.0,"gravity":-2.4,"jump_speed":0.9},"game.npc-nav-mesh-destination.v1":{"goal":[3.5,0,0.5]}}}
]}"#;

#[test]
fn durable_link_references_load_remap_on_copy_and_prepare_standalone() {
    let mut registry = voxy_scene::ComponentRegistry::default();
    crate::register_components(&mut registry).unwrap();
    let doc = SceneDocument::from_json(NAVMESH_DOCUMENT).unwrap();
    let mut loaded = doc.load(&registry, 8).unwrap();
    let mesh = SceneNavMesh::build(&loaded.graph, |id| loaded.resolve(id)).unwrap();
    assert_eq!(mesh.polygon_count(), 2);
    assert_eq!(mesh.link_count(), 1);
    assert_eq!(
        mesh.find_path([0.5, 0., 0.5], [3.5, 0., 0.5], 16)
            .unwrap()
            .polygons,
        vec![0, 1]
    );
    crate::validate_and_prepare_routes(&mut loaded).unwrap();
    let npc = loaded.resolve(&ObjectId("npc".into())).unwrap();
    let route = loaded
        .graph
        .component::<NpcRoute>(npc)
        .unwrap()
        .expect("standalone route installed");
    assert_eq!(route.goal(), DVec3::new(3.5, 0., 0.5));
    let captured = loaded.capture(&registry).unwrap();
    let link = captured
        .objects
        .iter()
        .find(|object| object.id == ObjectId("link".into()))
        .unwrap();
    assert_eq!(link.components["game.nav-mesh-link.v1"]["from"], "poly-a");
    assert_eq!(link.components["game.nav-mesh-link.v1"]["to"], "poly-b");

    let broken = NAVMESH_DOCUMENT.replace("\"to\":\"poly-b\"", "\"to\":\"ghost\"");
    let error = SceneDocument::from_json(&broken)
        .unwrap()
        .load(&registry, 8)
        .unwrap_err();
    assert!(error.to_string().contains("ghost"), "{error}");

    let clipboard = SceneClipboard::capture(
        &doc,
        &[
            ObjectId("poly-a".into()),
            ObjectId("poly-b".into()),
            ObjectId("link".into()),
        ],
    )
    .unwrap();
    let mut next_id = 0;
    let pasted = clipboard
        .paste(
            &SceneDocument {
                version: 1,
                objects: Vec::new(),
            },
            &registry,
            16,
            [10.0, 0.0, 0.0],
            &mut next_id,
        )
        .unwrap();
    assert_eq!(pasted.new_ids.len(), 3);
    let new_link = pasted
        .document
        .objects
        .iter()
        .find(|object| object.components.contains_key("game.nav-mesh-link.v1"))
        .unwrap();
    let remapped: NavMeshLinkElement =
        serde_json::from_value(new_link.components["game.nav-mesh-link.v1"].clone()).unwrap();
    let new_polygon_ids: Vec<_> = pasted
        .document
        .objects
        .iter()
        .filter(|object| object.components.contains_key("game.nav-polygon.v1"))
        .map(|object| object.id.clone())
        .collect();
    assert_eq!(new_polygon_ids.len(), 2);
    assert!(new_polygon_ids.contains(&remapped.from));
    assert!(new_polygon_ids.contains(&remapped.to));
    assert_ne!(remapped.from, ObjectId("poly-a".into()));
    assert_ne!(remapped.to, ObjectId("poly-b".into()));
    let remapped_loaded = pasted.document.load(&registry, 16).unwrap();
    let remapped_mesh =
        SceneNavMesh::build(&remapped_loaded.graph, |id| remapped_loaded.resolve(id)).unwrap();
    assert_eq!(remapped_mesh.polygon_count(), 2);
    assert_eq!(remapped_mesh.link_count(), 1);
    assert!(
        remapped_mesh
            .find_path([0.5, 0., 0.5], [3.5, 0., 0.5], 16)
            .is_ok()
    );
}

#[test]
fn prepare_routes_enforces_owner_contracts_conflicts_and_grid_compatibility() {
    let mut fixture = Fixture::new(8);
    add_polygon(&mut fixture, "polygon-a", 0., 1., 0., 1., 0.);
    let owner = fixture.spawn("npc", [0.5, 0.0, 0.5]);
    fixture
        .scene
        .insert_component(
            owner,
            NpcNavMeshDestination {
                goal: [0.5, 0.0, 0.5],
                area_filter: None,
                cost_overrides: Default::default(),
            },
        )
        .unwrap();
    assert!(matches!(
        fixture.prepare(8),
        Err(SceneNavigationError::Physics(PhysicsError::InvalidMotion))
    ));
    fixture
        .scene
        .insert_component(
            owner,
            CharacterBody {
                half_extents: [0.1; 3],
                speed: 3.0,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(fixture.prepare(8).unwrap().len(), 1);
    fixture
        .scene
        .insert_component(owner, NpcRoute::new(vec![[0.5, 0.0, 0.5]]).unwrap())
        .unwrap();
    assert!(matches!(
        fixture.prepare(8),
        Err(SceneNavigationError::Physics(PhysicsError::InvalidMotion))
    ));
    fixture.scene.remove_component::<NpcRoute>(owner).unwrap();

    let grid_destination = NpcDestination {
        origin: [-1.0, -1.0],
        cells: [4, 4],
        cell_size: 0.5,
        floor_y: [-0.1, 0.2],
        max_step_height: 0.3,
        max_slope_tan: 1.0,
        min_clearance: 0.4,
        goal: [0.25, 0.25],
        group: None,
        area_filter: None,
        cost_overrides: Default::default(),
    };
    fixture
        .scene
        .insert_component(owner, grid_destination)
        .unwrap();
    assert!(matches!(
        fixture.prepare(8),
        Err(SceneNavigationError::ConflictingNavigationDestinations)
    ));
    fixture
        .scene
        .remove_component::<NpcNavMeshDestination>(owner)
        .unwrap();

    let floor = fixture.spawn("floor", [0.5, -0.25, 0.5]);
    fixture
        .scene
        .insert_component(
            floor,
            BoxCollider {
                half_extents: [0.5, 0.25, 0.5],
            },
        )
        .unwrap();
    let mut budget = SupportQueryBudget::new(1024).unwrap();
    let routes = prepare_npc_routes(&fixture.scene, 8, &mut budget).unwrap();
    assert_eq!(routes.len(), 1);
    assert_eq!(routes[0].0, owner);
    assert_eq!(routes[0].1.goal(), DVec3::new(0.25, 0.0, 0.25));
}

#[test]
fn bounds_clip_polygons_preserve_portals_and_constrain_queries() {
    let mut fixture = Fixture::new(16);
    add_polygon(&mut fixture, "polygon-a", 0.0, 1.0, 0.0, 1.0, 0.0);
    add_polygon(&mut fixture, "polygon-b", 1.0, 2.0, 0.0, 1.0, 0.0);
    add_polygon(&mut fixture, "polygon-outside", 5.0, 6.0, 0.0, 1.0, 0.0);
    add_bounds(
        &mut fixture,
        "bounds",
        [0.25, -0.5, 0.25],
        [1.75, 0.5, 0.75],
    );
    let mesh = fixture.build().unwrap();
    assert_eq!(mesh.polygon_count(), 2);
    assert_eq!(
        mesh.bounds().map(|bounds| (bounds.min, bounds.max)),
        Some(([0.25, -0.5, 0.25], [1.75, 0.5, 0.75]))
    );
    let path = mesh
        .find_path([0.5, 0.0, 0.5], [1.5, 0.0, 0.5], 16)
        .unwrap();
    assert_eq!(path.polygons, vec![0, 1]);
    assert_eq!(
        path.points,
        vec![[0.5, 0.0, 0.5], [1.0, 0.0, 0.5], [1.5, 0.0, 0.5]]
    );
    for point in &path.points {
        assert!(mesh.bounds().unwrap().contains(*point));
    }
    // Boundary endpoints are inside the bounds.
    assert!(
        mesh.find_path([0.25, 0.0, 0.25], [1.75, 0.0, 0.75], 16)
            .is_ok()
    );
    // Points inside the clipped-away parts of the authored polygons are rejected.
    assert_eq!(
        mesh.find_path([0.9, 0.0, 0.5], [1.5, 0.0, 0.9], 16),
        Err(NavigationError::BlockedEndpoint)
    );
    assert_eq!(
        mesh.find_path([0.2, 0.0, 0.5], [1.5, 0.0, 0.5], 16),
        Err(NavigationError::BlockedEndpoint)
    );
    assert_eq!(
        mesh.find_path([0.5, 1.0, 0.5], [1.5, 0.0, 0.5], 16),
        Err(NavigationError::BlockedEndpoint)
    );
}

#[test]
fn bounds_include_boundary_geometry_and_empty_active_geometry_is_rejected() {
    let mut boundary = Fixture::new(8);
    add_polygon(&mut boundary, "polygon", 0.0, 1.0, 0.0, 1.0, 0.0);
    add_bounds(&mut boundary, "bounds", [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
    let mesh = boundary.build().unwrap();
    assert_eq!(mesh.polygon_count(), 1);
    assert_eq!(
        mesh.find_path([0.0, 0.0, 0.0], [1.0, 0.0, 1.0], 8)
            .unwrap()
            .points,
        vec![[0.0, 0.0, 0.0], [1.0, 0.0, 1.0]]
    );

    let mut outside_only = Fixture::new(8);
    add_polygon(&mut outside_only, "polygon", 2.0, 3.0, 0.0, 1.0, 0.0);
    add_bounds(
        &mut outside_only,
        "bounds",
        [0.0, -1.0, 0.0],
        [1.0, 1.0, 1.0],
    );
    assert!(matches!(
        outside_only.build(),
        Err(SceneNavigationError::Navigation(NavigationError::Capacity))
    ));
}

#[expect(
    clippy::too_many_lines,
    reason = "covers link bounds errors, destination bounds errors, inactive and conflicting bounds"
)]
#[test]
fn bounds_validate_links_destinations_inactive_and_conflicts() {
    let mut fixture = Fixture::new(16);
    add_polygon(&mut fixture, "polygon-a", 0.0, 1.0, 0.0, 1.0, 0.0);
    add_polygon(&mut fixture, "polygon-b", 2.0, 3.0, 0.0, 1.0, 0.0);
    add_link(
        &mut fixture,
        "link",
        "polygon-a",
        "polygon-b",
        [1.5, 0.0, 0.5],
        2.0,
        true,
    );
    let bounds = add_bounds(&mut fixture, "bounds", [0.0, -1.0, 0.0], [1.5, 1.0, 1.0]);
    assert!(matches!(
        fixture.build(),
        Err(SceneNavigationError::OutOfBoundsNavMeshLinkTarget)
    ));

    fixture
        .scene
        .insert_component(
            bounds,
            NavBoundsElement {
                min: [0.0, -1.0, 0.0],
                max: [3.0, 1.0, 1.0],
            },
        )
        .unwrap();
    assert_eq!(fixture.build().unwrap().polygon_count(), 2);
    fixture
        .scene
        .insert_component(
            bounds,
            NavBoundsElement {
                min: [0.0, -1.0, 0.0],
                max: [3.0, 1.0, 0.4],
            },
        )
        .unwrap();
    assert!(matches!(
        fixture.build(),
        Err(SceneNavigationError::OutOfBoundsNavMeshLinkMidpoint)
    ));

    fixture
        .scene
        .insert_component(
            bounds,
            NavBoundsElement {
                min: [0.0, -1.0, 0.0],
                max: [3.0, 1.0, 1.0],
            },
        )
        .unwrap();
    let owner = add_character(&mut fixture, "npc", [0.5, 0.0, 0.5]);
    fixture
        .scene
        .insert_component(
            owner,
            NpcNavMeshDestination {
                goal: [2.5, 0.0, 0.5],
                area_filter: None,
                cost_overrides: Default::default(),
            },
        )
        .unwrap();
    assert_eq!(fixture.prepare(8).unwrap().len(), 1);
    fixture
        .scene
        .component_mut::<NpcNavMeshDestination>(owner)
        .unwrap()
        .expect("destination")
        .goal = [3.5, 0.0, 0.5];
    assert!(matches!(
        fixture.build(),
        Err(SceneNavigationError::OutOfBoundsNavDestination)
    ));

    // Inactive valid bounds are ignored; malformed inactive bounds are rejected.
    fixture
        .scene
        .component_mut::<NpcNavMeshDestination>(owner)
        .unwrap()
        .expect("destination")
        .goal = [2.5, 0.0, 0.5];
    fixture.scene.set_active(bounds, false).unwrap();
    let unbounded = fixture.build().unwrap();
    assert_eq!(unbounded.bounds(), None);
    assert_eq!(
        unbounded
            .find_path([0.5, 0.0, 0.5], [2.5, 0.0, 0.5], 16)
            .unwrap()
            .points,
        vec![[0.5, 0.0, 0.5], [1.5, 0.0, 0.5], [2.5, 0.0, 0.5]]
    );
    fixture
        .scene
        .insert_component(
            bounds,
            NavBoundsElement {
                min: [0.0, 0.0, 0.0],
                max: [0.0, 1.0, 1.0],
            },
        )
        .unwrap();
    assert!(matches!(
        fixture.build(),
        Err(SceneNavigationError::AuthoredNavBounds)
    ));
    for (min, max) in [
        ([f32::NAN, 0.0, 0.0], [1.0, 1.0, 1.0]),
        ([0.0, 0.0, 1.0], [1.0, 1.0, 0.0]),
        ([-2.0e6, 0.0, 0.0], [1.0, 1.0, 1.0]),
    ] {
        fixture
            .scene
            .insert_component(bounds, NavBoundsElement { min, max })
            .unwrap();
        assert!(matches!(
            fixture.build(),
            Err(SceneNavigationError::AuthoredNavBounds)
        ));
    }
    fixture
        .scene
        .insert_component(
            bounds,
            NavBoundsElement {
                min: [0.0, -1.0, 0.0],
                max: [3.0, 1.0, 1.0],
            },
        )
        .unwrap();
    fixture.scene.set_active(bounds, true).unwrap();
    let second = add_bounds(
        &mut fixture,
        "bounds-2",
        [-1.0, -1.0, -1.0],
        [4.0, 1.0, 2.0],
    );
    assert!(matches!(
        fixture.build(),
        Err(SceneNavigationError::ConflictingNavBounds)
    ));
    fixture.scene.set_active(second, false).unwrap();
    let extra_inactive = add_bounds(
        &mut fixture,
        "bounds-3",
        [-2.0, -2.0, -2.0],
        [5.0, 2.0, 3.0],
    );
    fixture.scene.set_active(extra_inactive, false).unwrap();
    let allowed = fixture.build();
    assert!(allowed.is_ok(), "{:?}", allowed.err());
    fixture.scene.set_active(extra_inactive, true).unwrap();
    assert!(matches!(
        fixture.build(),
        Err(SceneNavigationError::ConflictingNavBounds)
    ));
}

fn add_area(
    fixture: &mut Fixture,
    id: &str,
    name: &str,
    cost: f32,
    min: [f32; 3],
    max: [f32; 3],
) -> NodeId {
    let node = fixture.spawn(id, [0.0; 3]);
    fixture
        .scene
        .insert_component(
            node,
            NavAreaElement {
                name: name.into(),
                cost,
                min,
                max,
            },
        )
        .unwrap();
    node
}

fn two_row_fixture() -> Fixture {
    let mut fixture = Fixture::new(32);
    for (id, x0, x1, z0, z1) in [
        ("a", 0.0, 1.0, 0.0, 1.0),
        ("b", 1.0, 2.0, 0.0, 1.0),
        ("c", 2.0, 3.0, 0.0, 1.0),
        ("d", 0.0, 1.0, 1.0, 2.0),
        ("e", 1.0, 2.0, 1.0, 2.0),
        ("f", 2.0, 3.0, 1.0, 2.0),
    ] {
        add_polygon(&mut fixture, id, x0, x1, z0, z1, 0.0);
    }
    fixture
}

#[test]
fn polygon_area_assignment_uses_smallest_centroid_volume_and_area_cost_picks_cheaper_detour()
-> Result<(), Box<dyn std::error::Error>> {
    let mut fixture = two_row_fixture();
    let plain = fixture.build()?;
    assert_eq!(
        plain
            .find_path([0.5, 0.0, 0.5], [2.5, 0.0, 0.5], 64)?
            .polygons,
        vec![0, 1, 2]
    );

    let expensive = add_area(
        &mut fixture,
        "expensive",
        "expensive",
        50.0,
        [1.0, -1.0, 0.0],
        [2.0, 1.0, 1.0],
    );
    let ceiling = add_area(
        &mut fixture,
        "ceiling",
        "ceiling",
        99.0,
        [1.0, 10.0, 0.0],
        [2.0, 12.0, 1.0],
    );
    let inactive = add_area(
        &mut fixture,
        "inactive",
        "inactive",
        0.5,
        [1.0, -1.0, 0.0],
        [2.0, 1.0, 1.0],
    );
    fixture.scene.set_active(inactive, false)?;
    let all = add_area(
        &mut fixture,
        "all",
        "all",
        0.3,
        [0.0, -1.0, 0.0],
        [3.0, 1.0, 2.0],
    );
    let _ = (ceiling, expensive);

    let mesh = fixture.build()?;
    assert_eq!(mesh.polygon_area(0), Some("all"));
    assert_eq!(mesh.polygon_area(1), Some("expensive"));
    assert_eq!(mesh.polygon_area(2), Some("all"));
    assert_eq!(mesh.polygon_cost(0), 0.3);
    assert_eq!(mesh.polygon_cost(1), 50.0);
    assert_eq!(mesh.polygon_cost(5), 0.3);
    assert_eq!(mesh.polygon_cost(99), 1.0);
    assert_eq!(mesh.polygon_area(99), None);

    let path = mesh.find_path([0.5, 0.0, 0.5], [2.5, 0.0, 0.5], 64)?;
    assert_eq!(path.polygons, vec![0, 3, 4, 5, 2]);
    assert_eq!(path.points.len(), 6);

    fixture.scene.set_active(all, false)?;
    let mesh = fixture.build()?;
    assert_eq!(mesh.polygon_area(0), None);
    assert_eq!(mesh.polygon_cost(0), 1.0);
    assert_eq!(mesh.polygon_area(1), Some("expensive"));
    let owner = add_character(&mut fixture, "npc", [0.625, 0.0, 0.375]);
    fixture
        .scene
        .insert_component(
            owner,
            NpcNavMeshDestination {
                goal: [2.5, 0.0, 0.5],
                area_filter: None,
                cost_overrides: Default::default(),
            },
        )
        .unwrap();
    let routes = fixture.prepare(64)?;
    let expected = mesh.waypoints([0.625, 0.0, 0.375], [2.5, 0.0, 0.5], 64)?;
    assert_eq!(route_waypoints(&routes[0].1), expected);
    assert!(
        !route_waypoints(&routes[0].1)
            .iter()
            .any(|point| point[0] == 1.5 && point[2] == 0.5)
    );
    Ok(())
}

#[expect(
    clippy::too_many_lines,
    reason = "covers filtered paths, endpoint blocking, excluded goals and unknown/inactive names"
)]
#[test]
fn polygon_area_filter_blocks_excluded_area_and_rejects_excluded_goal()
-> Result<(), Box<dyn std::error::Error>> {
    let mut fixture = two_row_fixture();
    add_area(
        &mut fixture,
        "safe",
        "safe",
        1.0,
        [0.0, -1.0, 0.0],
        [3.0, 1.0, 2.0],
    );
    add_area(
        &mut fixture,
        "hazard",
        "hazard",
        1.0,
        [1.0, -1.0, 0.0],
        [2.0, 1.0, 1.0],
    );
    let mesh = fixture.build()?;
    assert_eq!(mesh.polygon_area(1), Some("hazard"));

    let unfiltered = mesh.find_path([0.5, 0.0, 0.5], [2.5, 0.0, 0.5], 64)?;
    assert_eq!(unfiltered.polygons, vec![0, 1, 2]);
    let filter = vec!["safe".to_string()];
    let filtered = mesh.find_path_filtered([0.5, 0.0, 0.5], [2.5, 0.0, 0.5], 64, Some(&filter))?;
    assert_eq!(filtered.polygons, vec![0, 3, 4, 5, 2]);
    let empty: Vec<String> = Vec::new();
    assert_eq!(
        mesh.find_path_filtered([0.5, 0.0, 0.5], [2.5, 0.0, 0.5], 64, Some(&empty))?,
        unfiltered
    );
    assert_eq!(
        mesh.find_path_filtered([0.5, 0.0, 0.5], [2.5, 0.0, 0.5], 64, None)?,
        unfiltered
    );
    assert_eq!(
        mesh.find_path_filtered([1.5, 0.0, 0.5], [2.5, 0.0, 0.5], 64, Some(&filter)),
        Err(NavigationError::BlockedEndpoint)
    );
    assert_eq!(
        mesh.find_path_filtered([0.5, 0.0, 0.5], [1.5, 0.0, 0.5], 64, Some(&filter)),
        Err(NavigationError::BlockedEndpoint)
    );
    let both = vec!["safe".to_string(), "hazard".to_string()];
    assert_eq!(
        mesh.find_path_filtered([0.5, 0.0, 0.5], [2.5, 0.0, 0.5], 64, Some(&both))?
            .polygons,
        vec![0, 1, 2]
    );

    let owner = add_character(&mut fixture, "npc", [0.625, 0.0, 0.375]);
    fixture
        .scene
        .insert_component(
            owner,
            NpcNavMeshDestination {
                goal: [2.5, 0.0, 0.5],
                area_filter: Some(filter.clone()),
                cost_overrides: Default::default(),
            },
        )
        .unwrap();
    let routes = fixture.prepare(64)?;
    assert_eq!(
        route_waypoints(&routes[0].1),
        mesh.waypoints_filtered([0.625, 0.0, 0.375], [2.5, 0.0, 0.5], 64, Some(&filter),)?
    );

    fixture
        .scene
        .insert_component(
            owner,
            NpcNavMeshDestination {
                goal: [1.5, 0.0, 0.5],
                area_filter: Some(filter.clone()),
                cost_overrides: Default::default(),
            },
        )
        .unwrap();
    assert!(matches!(
        fixture.build(),
        Err(SceneNavigationError::ExcludedNavDestination)
    ));
    assert!(matches!(
        fixture.prepare(64),
        Err(SceneNavigationError::ExcludedNavDestination)
    ));

    fixture
        .scene
        .insert_component(
            owner,
            NpcNavMeshDestination {
                goal: [2.5, 0.0, 0.5],
                area_filter: Some(vec!["ghost".into()]),
                cost_overrides: Default::default(),
            },
        )
        .unwrap();
    assert!(matches!(
        fixture.build(),
        Err(SceneNavigationError::UnknownNavArea)
    ));

    let hidden = add_area(
        &mut fixture,
        "hidden-area",
        "hidden",
        1.0,
        [0.0, -1.0, 0.0],
        [3.0, 1.0, 2.0],
    );
    fixture.scene.set_active(hidden, false)?;
    fixture
        .scene
        .insert_component(
            owner,
            NpcNavMeshDestination {
                goal: [2.5, 0.0, 0.5],
                area_filter: Some(vec!["hidden".into()]),
                cost_overrides: Default::default(),
            },
        )
        .unwrap();
    assert!(matches!(
        fixture.build(),
        Err(SceneNavigationError::UnknownNavArea)
    ));
    Ok(())
}
