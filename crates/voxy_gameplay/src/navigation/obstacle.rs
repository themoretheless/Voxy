//! Unity-style navigation obstacles that carve walkable space out of grids and
//! polygon navmeshes.
//!
//! A [`NavObstacleElement`] marks a bounded world-space volume as non-traversable
//! for navigation. The obstacle is centred on the owner node's world translation:
//! only the translation column of the composed world matrix is used, so node
//! rotation and scale are ignored and every obstacle stays axis-aligned in world
//! space. Moving the node (or a parent) moves the obstacle; rotating or scaling
//! the node does not change its footprint.
//!
//! Shape semantics (world axes, `+Y` up):
//! - `box { half_extents: [x, y, z] }`: axis-aligned box spanning
//!   `center +- half_extents`.
//! - `cylinder { radius, half_height }`: vertical cylinder around the world `Y`
//!   axis with circular `XZ` footprint `radius` and half-height `half_height`.
//!
//! A sampled grid cell is carved when its centre `XZ` lies inside an active
//! obstacle footprint **and** the obstacle's `Y` interval overlaps the region's
//! `floor_y` search band (inclusive on both ends). This is the same band the
//! grid bootstrap casts rays through, so an obstacle that floats entirely above
//! or below the sampled floor layer does not carve that layer. Because cells are
//! marked before agent-radius inflation, an active [`NavGroupElement`] radius
//! expands obstacle-carved cells like any other blocked cell.
//!
//! A polygon navmesh treats a polygon as blocked when the polygon centroid lies
//! inside an active obstacle volume (full 3D containment: `XZ` footprint plus the
//! obstacle's `Y` interval). Blocked polygons stay addressable but are never
//! traversed, and start/goal points inside an active obstacle volume are
//! rejected regardless of polygon centroids. Grid endpoints are rejected with
//! the same `XZ` footprint plus `floor_y` overlap rule used for cell carving.
//!
//! Valid inactive obstacles are validated but ignored; malformed descriptors on
//! any node are rejected. At most [`MAX_NAV_OBSTACLES`] active obstacle
//! components are accepted per scene; at most [`MAX_NAV_OBSTACLE_EXTENT`] is
//! accepted for any authored half extent, radius or half height.
//!
//! [`NavGroupElement`]: super::NavGroupElement

use super::SceneNavigationError;
use crate::PhysicsError;
use voxy_scene::SceneGraph;

/// Maximum number of active [`NavObstacleElement`] components accepted in one scene.
///
/// Valid descriptors on inactive nodes are still validated but do not consume
/// this budget.
pub const MAX_NAV_OBSTACLES: usize = 32;
/// Maximum accepted obstacle half extent, radius or half height in world units.
pub const MAX_NAV_OBSTACLE_EXTENT: f32 = 1000.0;

/// Authored world-space navigation obstacle that carves walkable geometry.
///
/// The shape is tagged by `shape`:
/// `{"shape":"box","half_extents":[0.5,1.0,0.5]}` or
/// `{"shape":"cylinder","radius":0.75,"half_height":1.0}`.
/// The component's centre follows the owner node's world translation; rotation
/// and scale are ignored (see the module documentation).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case", deny_unknown_fields)]
pub enum NavObstacleElement {
    /// Axis-aligned box centred on the owner's world translation.
    Box {
        /// Half extents on the world `X`, `Y` and `Z` axes.
        half_extents: [f32; 3],
    },
    /// Vertical cylinder centred on the owner's world translation.
    Cylinder {
        /// Circular radius in the world `XZ` plane.
        radius: f32,
        /// Half of the cylinder's world `Y` height.
        half_height: f32,
    },
}

impl NavObstacleElement {
    /// Validates that every authored extent is finite, positive and at most
    /// [`MAX_NAV_OBSTACLE_EXTENT`].
    #[must_use]
    pub fn valid(&self) -> bool {
        let extent =
            |value: f32| value.is_finite() && value > 0.0 && value <= MAX_NAV_OBSTACLE_EXTENT;
        match self {
            Self::Box { half_extents } => half_extents.iter().copied().all(extent),
            Self::Cylinder {
                radius,
                half_height,
            } => extent(*radius) && extent(*half_height),
        }
    }

    /// Half of the obstacle's world `Y` extent.
    fn half_height(&self) -> f32 {
        match self {
            Self::Box { half_extents } => half_extents[1],
            Self::Cylinder { half_height, .. } => *half_height,
        }
    }

    /// Whether the obstacle's world `Y` interval contains `y` (inclusive).
    fn contains_y(&self, center: [f32; 3], y: f64) -> bool {
        let half = f64::from(self.half_height());
        let center = f64::from(center[1]);
        y >= center - half && y <= center + half
    }

    /// Whether the obstacle's world `Y` interval overlaps `[bottom, top]` inclusively.
    fn overlaps_y(&self, center: [f32; 3], bottom: f64, top: f64) -> bool {
        let half = f64::from(self.half_height());
        let center = f64::from(center[1]);
        center + half >= bottom && center - half <= top
    }

    /// Whether the world `XZ` point lies inside the obstacle footprint (inclusive).
    fn contains_xz(&self, center: [f32; 3], x: f64, z: f64) -> bool {
        match self {
            Self::Box { half_extents } => {
                let center_x = f64::from(center[0]);
                let center_z = f64::from(center[2]);
                let half_x = f64::from(half_extents[0]);
                let half_z = f64::from(half_extents[2]);
                x >= center_x - half_x
                    && x <= center_x + half_x
                    && z >= center_z - half_z
                    && z <= center_z + half_z
            }
            Self::Cylinder { radius, .. } => {
                let dx = x - f64::from(center[0]);
                let dz = z - f64::from(center[2]);
                let radius = f64::from(*radius);
                dx * dx + dz * dz <= radius * radius
            }
        }
    }

    /// Whether the world-space point lies inside the obstacle volume (inclusive).
    fn contains_point(&self, center: [f32; 3], point: [f32; 3]) -> bool {
        point.iter().all(|value| value.is_finite())
            && self.contains_y(center, f64::from(point[1]))
            && self.contains_xz(center, f64::from(point[0]), f64::from(point[2]))
    }
}

/// Active obstacle resolved to its owner's world translation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ActiveObstacle {
    pub(crate) shape: NavObstacleElement,
    pub(crate) center: [f32; 3],
}

impl ActiveObstacle {
    /// Whether this obstacle carves a grid layer with the given `floor_y` band.
    fn blocks_xz(&self, x: f64, z: f64, floor_y: [f64; 2]) -> bool {
        self.shape.overlaps_y(self.center, floor_y[0], floor_y[1])
            && self.shape.contains_xz(self.center, x, z)
    }

    /// Whether this obstacle contains the world-space point in full 3D.
    fn blocks_point(&self, point: [f32; 3]) -> bool {
        self.shape.contains_point(self.center, point)
    }
}

/// Validates every authored obstacle descriptor, including inactive nodes, and
/// enforces the [`MAX_NAV_OBSTACLES`] active-component budget.
pub(crate) fn validate_descriptors(scene: &SceneGraph) -> Result<(), SceneNavigationError> {
    let mut active = 0_usize;
    for (node, obstacle) in scene.components::<NavObstacleElement>() {
        if !obstacle.valid() {
            return Err(SceneNavigationError::AuthoredNavObstacle);
        }
        if scene
            .active_in_hierarchy(node)
            .map_err(PhysicsError::from)?
        {
            active = active.saturating_add(1);
            if active > MAX_NAV_OBSTACLES {
                return Err(SceneNavigationError::AuthoredNavObstacle);
            }
        }
    }
    Ok(())
}

/// Returns active obstacles with their owner's world translation in node order.
///
/// The owner's composed world translation is used; rotation and scale are
/// ignored by the shape containment rules. A non-finite or out-of-range world
/// translation is treated as a malformed descriptor.
pub(crate) fn active_sorted(
    scene: &SceneGraph,
) -> Result<Vec<ActiveObstacle>, SceneNavigationError> {
    validate_descriptors(scene)?;
    let mut active = Vec::new();
    for (node, obstacle) in scene.components::<NavObstacleElement>() {
        if !scene
            .active_in_hierarchy(node)
            .map_err(PhysicsError::from)?
        {
            continue;
        }
        let matrix = scene.world_matrix(node).map_err(PhysicsError::from)?;
        let center = matrix.w_axis.truncate().to_array();
        if center
            .iter()
            .any(|value| !value.is_finite() || value.abs() > 1_000_000.0)
        {
            return Err(SceneNavigationError::AuthoredNavObstacle);
        }
        active.push((
            node,
            ActiveObstacle {
                shape: *obstacle,
                center,
            },
        ));
    }
    active.sort_by_key(|(node, _)| *node);
    Ok(active.into_iter().map(|(_, obstacle)| obstacle).collect())
}

/// Whether any active obstacle blocks a grid point at world `XZ` against the
/// destination's `floor_y` band. Used to reject start/goal points inside an
/// obstacle even when the point's cell centre lies outside the footprint.
pub(crate) fn blocks_xz(obstacles: &[ActiveObstacle], x: f64, z: f64, floor_y: [f64; 2]) -> bool {
    obstacles
        .iter()
        .any(|obstacle| obstacle.blocks_xz(x, z, floor_y))
}

/// Whether any active obstacle contains the world-space point in full 3D.
/// Used by the polygon navmesh for polygon centroids and query endpoints.
pub(crate) fn blocks_point(obstacles: &[ActiveObstacle], point: [f32; 3]) -> bool {
    obstacles
        .iter()
        .any(|obstacle| obstacle.blocks_point(point))
}

#[cfg(test)]
mod tests {
    use super::super::{
        NpcDestination, NpcRoute, SceneNavigationError, prepare_npc_routes,
        validate_navigation_metadata,
    };
    use super::*;
    use crate::{BoxCollider, CharacterBody, SupportQueryBudget};
    use glam::{DVec3, Quat, Vec3};
    use std::error::Error;
    use voxy_navigation::NavigationError;
    use voxy_scene::{NodeId, SceneGraph, Transform};

    type TestResult = Result<(), Box<dyn Error>>;

    fn spawn_obstacle(
        scene: &mut SceneGraph,
        shape: NavObstacleElement,
        translation: Vec3,
    ) -> Result<NodeId, Box<dyn Error>> {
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

    fn flat_floor(scene: &mut SceneGraph, width: usize, depth: usize) -> TestResult {
        let floor = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(width as f32 / 2.0, -0.25, depth as f32 / 2.0),
                ..Default::default()
            },
        )?;
        scene.insert_component(
            floor,
            BoxCollider {
                half_extents: [width as f32 / 2.0, 0.25, depth as f32 / 2.0],
            },
        )?;
        Ok(())
    }

    fn grid_owner(scene: &mut SceneGraph, translation: Vec3) -> Result<NodeId, Box<dyn Error>> {
        let owner = scene.spawn(
            None,
            Transform {
                translation,
                ..Default::default()
            },
        )?;
        scene.insert_component(
            owner,
            CharacterBody {
                half_extents: [0.1; 3],
                speed: 3.0,
                ..Default::default()
            },
        )?;
        Ok(owner)
    }

    fn grid_destination(goal: [f64; 2]) -> NpcDestination {
        NpcDestination {
            origin: [0.0, 0.0],
            cells: [5, 3],
            cell_size: 1.0,
            floor_y: [-0.1, 0.2],
            max_step_height: 0.02,
            max_slope_tan: 0.6,
            min_clearance: 0.4,
            goal,
            group: None,
            area_filter: None,
            cost_overrides: Default::default(),
        }
    }

    fn points(route: &[DVec3]) -> Vec<[f64; 3]> {
        route.iter().map(DVec3::to_array).collect()
    }

    #[test]
    fn obstacle_serde_validation_covers_box_cylinder_and_rejects_malformed() {
        let boxed: NavObstacleElement = serde_json::from_value(serde_json::json!({
            "shape": "box",
            "half_extents": [0.5, 1.0, 0.25]
        }))
        .expect("box obstacle");
        assert_eq!(
            boxed,
            NavObstacleElement::Box {
                half_extents: [0.5, 1.0, 0.25]
            }
        );
        assert!(boxed.valid());
        let encoded = serde_json::to_value(boxed).expect("box serializes");
        assert_eq!(encoded["shape"], "box");
        assert_eq!(encoded["half_extents"], serde_json::json!([0.5, 1.0, 0.25]));

        let cylinder: NavObstacleElement = serde_json::from_value(serde_json::json!({
            "shape": "cylinder",
            "radius": 0.75,
            "half_height": 1.5
        }))
        .expect("cylinder obstacle");
        assert_eq!(
            cylinder,
            NavObstacleElement::Cylinder {
                radius: 0.75,
                half_height: 1.5
            }
        );
        assert!(cylinder.valid());
        assert_eq!(
            serde_json::to_value(cylinder).expect("cylinder serializes")["shape"],
            "cylinder"
        );

        assert!(
            !NavObstacleElement::Box {
                half_extents: [0.0, 1.0, 1.0]
            }
            .valid()
        );
        assert!(
            !NavObstacleElement::Box {
                half_extents: [-1.0, 1.0, 1.0]
            }
            .valid()
        );
        assert!(
            !NavObstacleElement::Box {
                half_extents: [MAX_NAV_OBSTACLE_EXTENT + 0.01, 1.0, 1.0]
            }
            .valid()
        );
        assert!(
            !NavObstacleElement::Box {
                half_extents: [f32::NAN, 1.0, 1.0]
            }
            .valid()
        );
        assert!(
            !NavObstacleElement::Box {
                half_extents: [f32::INFINITY, 1.0, 1.0]
            }
            .valid()
        );
        assert!(
            !NavObstacleElement::Cylinder {
                radius: 0.0,
                half_height: 1.0
            }
            .valid()
        );
        assert!(
            !NavObstacleElement::Cylinder {
                radius: 1.0,
                half_height: MAX_NAV_OBSTACLE_EXTENT + 0.01
            }
            .valid()
        );

        let zero_extent: NavObstacleElement = serde_json::from_value(serde_json::json!({
            "shape": "box",
            "half_extents": [0.0, 1.0, 1.0]
        }))
        .expect("structurally valid but semantically invalid box");
        assert!(!zero_extent.valid());

        for malformed in [
            serde_json::json!({"shape": "capsule", "radius": 1.0, "half_height": 1.0}),
            serde_json::json!({"shape": "box", "half_extents": [1.0, 1.0, 1.0], "radius": 1.0}),
            serde_json::json!({"shape": "box"}),
            serde_json::json!({"shape": "box", "half_extents": [1.0, 1.0]}),
            serde_json::json!({"half_extents": [1.0, 1.0, 1.0]}),
            serde_json::json!({"shape": "cylinder", "radius": 1.0}),
        ] {
            assert!(
                serde_json::from_value::<NavObstacleElement>(malformed.clone()).is_err(),
                "malformed obstacle accepted: {malformed}"
            );
        }
    }

    #[test]
    fn active_obstacles_follow_world_translation_and_ignore_rotation_scale() {
        let mut scene = SceneGraph::new(16);
        let parent = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(4.0, 0.0, 0.0),
                    ..Default::default()
                },
            )
            .unwrap();
        let child = scene
            .spawn(
                Some(parent),
                Transform {
                    translation: Vec3::new(1.0, 1.0, 3.0),
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                child,
                NavObstacleElement::Box {
                    half_extents: [1.0, 2.0, 0.5],
                },
            )
            .unwrap();
        let active = active_sorted(&scene).unwrap();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].center, [5.0, 1.0, 3.0]);

        // Inclusive boundaries: world box is X 4..6, Y -1..3, Z 2.5..3.5.
        assert!(blocks_xz(&active, 4.0, 2.5, [-1.0, 5.0]));
        assert!(blocks_xz(&active, 6.0, 3.5, [3.0, 4.0]));
        assert!(!blocks_xz(&active, 6.01, 3.5, [-1.0, 5.0]));
        assert!(!blocks_xz(&active, 5.0, 3.0, [3.01, 5.0]));
        assert!(blocks_point(&active, [5.0, 3.0, 3.0]));
        assert!(blocks_point(&active, [4.0, -1.0, 2.5]));
        assert!(!blocks_point(&active, [5.0, 3.01, 3.0]));
        assert!(!blocks_point(&active, [f32::NAN, 1.0, 3.0]));

        // Rotation and scale on the obstacle node are ignored: only the world
        // translation (from parent + local translation) positions the shape.
        scene
            .set_local(
                child,
                Transform {
                    translation: Vec3::new(1.0, 1.0, 3.0),
                    rotation: Quat::from_rotation_y(0.75),
                    scale: Vec3::new(3.0, 2.0, 0.5),
                },
            )
            .unwrap();
        assert_eq!(active_sorted(&scene).unwrap(), active);

        // Moving the parent moves the obstacle's world translation.
        scene
            .set_local(
                parent,
                Transform {
                    translation: Vec3::new(0.0, 0.0, 0.0),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(active_sorted(&scene).unwrap()[0].center, [1.0, 1.0, 3.0]);

        // Cylinder footprint: radius 1.0 around XZ (2.0, 2.0), Y -1..1.
        let mut scene = SceneGraph::new(8);
        let node = spawn_obstacle(
            &mut scene,
            NavObstacleElement::Cylinder {
                radius: 1.0,
                half_height: 1.0,
            },
            Vec3::new(2.0, 0.0, 2.0),
        )
        .unwrap();
        let active = active_sorted(&scene).unwrap();
        assert!(blocks_xz(&active, 3.0, 2.0, [-0.5, 0.5]));
        assert!(blocks_xz(&active, 1.0, 2.0, [-0.5, 0.5]));
        assert!(!blocks_xz(&active, 2.0 + 0.71, 2.0 + 0.71, [-0.5, 0.5]));
        assert!(blocks_point(&active, [2.0, 0.0, 3.0]));
        assert!(!blocks_point(&active, [2.0, 2.0, 2.0]));
        scene.set_active(node, false).unwrap();
        assert!(active_sorted(&scene).unwrap().is_empty());
    }

    #[test]
    fn only_active_obstacles_are_collected_and_active_limit_is_enforced() {
        let mut scene = SceneGraph::new(64);
        let mut nodes = Vec::new();
        for index in 0..MAX_NAV_OBSTACLES {
            nodes.push(
                spawn_obstacle(
                    &mut scene,
                    NavObstacleElement::Box {
                        half_extents: [0.5; 3],
                    },
                    Vec3::new(index as f32, 0.0, 0.0),
                )
                .unwrap(),
            );
        }
        assert!(validate_descriptors(&scene).is_ok());
        assert_eq!(active_sorted(&scene).unwrap().len(), MAX_NAV_OBSTACLES);

        let extra = spawn_obstacle(
            &mut scene,
            NavObstacleElement::Box {
                half_extents: [0.5; 3],
            },
            Vec3::new(100.0, 0.0, 0.0),
        )
        .unwrap();
        assert!(matches!(
            validate_descriptors(&scene),
            Err(SceneNavigationError::AuthoredNavObstacle)
        ));
        scene.set_active(extra, false).unwrap();
        assert!(validate_descriptors(&scene).is_ok());
        assert_eq!(active_sorted(&scene).unwrap().len(), MAX_NAV_OBSTACLES);

        // Valid inactive descriptors are ignored, but malformed inactive ones
        // are still rejected everywhere metadata is validated.
        *scene
            .component_mut::<NavObstacleElement>(extra)
            .unwrap()
            .unwrap() = NavObstacleElement::Cylinder {
            radius: 0.0,
            half_height: 1.0,
        };
        assert!(matches!(
            validate_descriptors(&scene),
            Err(SceneNavigationError::AuthoredNavObstacle)
        ));
        assert!(matches!(
            validate_navigation_metadata(&scene),
            Err(SceneNavigationError::AuthoredNavObstacle)
        ));
    }

    #[expect(
        clippy::too_many_lines,
        reason = "covers box/cylinder grid carving, Y band, endpoint containment, inactive and malformed obstacles"
    )]
    #[test]
    fn grid_obstacles_carve_box_and_cylinder_cells_and_reject_blocked_endpoints() -> TestResult {
        let mut scene = SceneGraph::new(32);
        flat_floor(&mut scene, 5, 3)?;
        let owner = grid_owner(&mut scene, Vec3::new(0.5, 0.1, 0.5))?;
        let destination = grid_destination([4.5, 0.5]);
        scene.insert_component(owner, destination.clone())?;
        let direct =
            destination.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(4096)?)?;
        assert_eq!(
            points(&direct),
            [
                [0.5, 0.0, 0.5],
                [1.5, 0.0, 0.5],
                [2.5, 0.0, 0.5],
                [3.5, 0.0, 0.5],
                [4.5, 0.0, 0.5]
            ]
        );
        let baseline_samples =
            destination.sample_grid_cells(&scene, 16, &mut SupportQueryBudget::new(4096)?)?;
        assert!(baseline_samples.iter().all(Option::is_some));

        let obstacle = spawn_obstacle(
            &mut scene,
            NavObstacleElement::Box {
                half_extents: [0.5, 0.5, 0.5],
            },
            Vec3::new(2.5, 0.0, 0.5),
        )?;
        let carved =
            destination.sample_grid_cells(&scene, 16, &mut SupportQueryBudget::new(4096)?)?;
        assert!(carved[2].is_none(), "box centre cell must be blocked");
        assert_eq!(carved.iter().filter(|cell| cell.is_none()).count(), 1);
        let detour =
            destination.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(4096)?)?;
        let detour_points = points(&detour);
        assert!(!detour_points.contains(&[2.5, 0.0, 0.5]));
        assert_eq!(detour_points.last().copied(), Some([4.5, 0.0, 0.5]));
        assert_eq!(
            route_waypoints(
                &prepare_npc_routes(&scene, 16, &mut SupportQueryBudget::new(4096)?)?[0].1
            )?,
            detour_points
        );

        // An obstacle entirely above the sampled floor layer does not carve it.
        scene.set_local(
            obstacle,
            Transform {
                translation: Vec3::new(2.5, 5.0, 0.5),
                ..Default::default()
            },
        )?;
        let floating =
            destination.sample_grid_cells(&scene, 16, &mut SupportQueryBudget::new(4096)?)?;
        assert!(floating.iter().all(Option::is_some));
        assert_eq!(
            points(&destination.plan_route(
                &scene,
                owner,
                16,
                &mut SupportQueryBudget::new(4096)?
            )?),
            points(&direct)
        );
        scene.set_local(
            obstacle,
            Transform {
                translation: Vec3::new(2.5, 0.0, 0.5),
                ..Default::default()
            },
        )?;

        // Goal inside the obstacle is rejected even though its cell is blocked.
        let mut inside_goal = destination.clone();
        inside_goal.goal = [2.5, 0.5];
        assert!(matches!(
            inside_goal.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(4096)?),
            Err(SceneNavigationError::Navigation(
                NavigationError::BlockedEndpoint
            ))
        ));
        scene.insert_component(owner, inside_goal.clone())?;
        assert!(matches!(
            prepare_npc_routes(&scene, 16, &mut SupportQueryBudget::new(4096)?),
            Err(SceneNavigationError::Navigation(
                NavigationError::BlockedEndpoint
            ))
        ));
        scene.insert_component(owner, destination.clone())?;

        // Start inside the obstacle is rejected.
        scene.set_local(
            owner,
            Transform {
                translation: Vec3::new(2.5, 0.1, 0.5),
                ..Default::default()
            },
        )?;
        assert!(matches!(
            destination.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(4096)?),
            Err(SceneNavigationError::Navigation(
                NavigationError::BlockedEndpoint
            ))
        ));
        scene.set_local(
            owner,
            Transform {
                translation: Vec3::new(0.5, 0.1, 0.5),
                ..Default::default()
            },
        )?;

        // A small obstacle inside one cell does not block its centre; point
        // containment still rejects a goal (and start) inside the footprint.
        *scene
            .component_mut::<NavObstacleElement>(obstacle)?
            .expect("obstacle") = NavObstacleElement::Box {
            half_extents: [0.1, 0.5, 0.1],
        };
        scene.set_local(
            obstacle,
            Transform {
                translation: Vec3::new(2.2, 0.0, 0.5),
                ..Default::default()
            },
        )?;
        let uncarved =
            destination.sample_grid_cells(&scene, 16, &mut SupportQueryBudget::new(4096)?)?;
        assert!(uncarved.iter().all(Option::is_some));
        let mut point_goal = destination.clone();
        point_goal.goal = [2.2, 0.5];
        assert!(matches!(
            point_goal.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(4096)?),
            Err(SceneNavigationError::Navigation(
                NavigationError::BlockedEndpoint
            ))
        ));
        scene.set_local(
            owner,
            Transform {
                translation: Vec3::new(2.2, 0.1, 0.5),
                ..Default::default()
            },
        )?;
        assert!(matches!(
            destination.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(4096)?),
            Err(SceneNavigationError::Navigation(
                NavigationError::BlockedEndpoint
            ))
        ));
        scene.set_local(
            owner,
            Transform {
                translation: Vec3::new(0.5, 0.1, 0.5),
                ..Default::default()
            },
        )?;

        // Cylinder: radius 1.06 around (2.5, 0.5) carves cells (1,0), (2,0),
        // (3,0) and (2,1) on this 5x3 grid (cell centres at x.5, z.5).
        *scene
            .component_mut::<NavObstacleElement>(obstacle)?
            .expect("obstacle") = NavObstacleElement::Cylinder {
            radius: 1.06,
            half_height: 0.5,
        };
        scene.set_local(
            obstacle,
            Transform {
                translation: Vec3::new(2.5, 0.0, 0.5),
                ..Default::default()
            },
        )?;
        let cylinder =
            destination.sample_grid_cells(&scene, 16, &mut SupportQueryBudget::new(4096)?)?;
        for blocked in [1_usize, 2, 3, 7] {
            assert!(
                cylinder[blocked].is_none(),
                "cell {blocked} should be carved"
            );
        }
        for (index, cell) in cylinder.iter().enumerate() {
            assert_eq!(
                cell.is_none(),
                [1, 2, 3, 7].contains(&index),
                "unexpected cylinder carve at cell {index}"
            );
        }
        let around =
            destination.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(4096)?)?;
        assert_eq!(around.last().map(DVec3::to_array), Some([4.5, 0.0, 0.5]));
        assert!(
            !around
                .iter()
                .any(|point| matches!(point.to_array(), [x, _, z] if x == 2.5 && z == 0.5))
        );

        // Inactive obstacles are ignored (cells and endpoint checks).
        scene.set_active(obstacle, false)?;
        let inactive =
            destination.sample_grid_cells(&scene, 16, &mut SupportQueryBudget::new(4096)?)?;
        assert!(inactive.iter().all(Option::is_some));
        assert_eq!(
            points(&destination.plan_route(
                &scene,
                owner,
                16,
                &mut SupportQueryBudget::new(4096)?
            )?),
            points(&direct)
        );

        // Malformed inactive descriptors are still rejected.
        *scene
            .component_mut::<NavObstacleElement>(obstacle)?
            .expect("obstacle") = NavObstacleElement::Cylinder {
            radius: 0.0,
            half_height: 1.0,
        };
        assert!(matches!(
            validate_navigation_metadata(&scene),
            Err(SceneNavigationError::AuthoredNavObstacle)
        ));
        assert!(matches!(
            destination.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(4096)?),
            Err(SceneNavigationError::AuthoredNavObstacle)
        ));
        Ok(())
    }

    fn route_waypoints(route: &NpcRoute) -> Result<Vec<[f64; 3]>, Box<dyn Error>> {
        let value = serde_json::to_value(route)?;
        Ok(serde_json::from_value(value["waypoints"].clone())?)
    }

    #[test]
    fn legacy_grid_without_obstacles_and_empty_override_map_is_serde_identical() -> TestResult {
        let legacy = serde_json::json!({
            "origin": [0.0, 0.0],
            "cells": [5, 3],
            "cell_size": 1.0,
            "floor_y": [-0.1, 0.2],
            "max_step_height": 0.02,
            "max_slope_tan": 0.6,
            "min_clearance": 0.4,
            "goal": [4.5, 0.5]
        });
        let destination: NpcDestination = serde_json::from_value(legacy.clone())?;
        assert!(destination.cost_overrides.is_empty());
        let encoded = serde_json::to_value(&destination)?;
        assert!(encoded.get("cost_overrides").is_none());
        assert_eq!(
            encoded["cells"], legacy["cells"],
            "legacy destination fields must serialize unchanged"
        );
        let with_empty = serde_json::json!({
            "origin": [0.0, 0.0],
            "cells": [5, 3],
            "cell_size": 1.0,
            "floor_y": [-0.1, 0.2],
            "max_step_height": 0.02,
            "max_slope_tan": 0.6,
            "min_clearance": 0.4,
            "goal": [4.5, 0.5],
            "cost_overrides": {}
        });
        let destination: NpcDestination = serde_json::from_value(with_empty)?;
        assert!(destination.cost_overrides.is_empty());
        assert!(
            serde_json::to_value(&destination)?
                .get("cost_overrides")
                .is_none()
        );
        Ok(())
    }
}
