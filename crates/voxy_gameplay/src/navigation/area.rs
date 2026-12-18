//! Unity-style named navigation area costs and destination allow-list filters.
//!
//! A [`NavAreaElement`] authors a positive traversal cost multiplier on a
//! world-space axis-aligned box. Corners use the same semantics as
//! [`NavBoundsElement`](super::NavBoundsElement): world space, owner node
//! transform ignored, finite and bounded (`+-1e6`) with `min < max` on every
//! axis. Only active nodes take effect; descriptors on inactive nodes are still
//! validated. At most [`MAX_NAV_AREAS`] areas are accepted per scene and names
//! are unique and validated with the [`NavGroupElement`] name rules.
//!
//! Overlapping active areas resolve deterministically to the containing area
//! with the smallest box volume; ties break by lowest cost and then by the
//! lexicographically smallest name. Geometry outside every active area belongs
//! to the implicit default area with cost `1.0`.
//!
//! A destination `area_filter` is an allow-list of active area names. `None` or
//! an empty list allows every area (legacy behavior). A non-empty filter allows
//! only geometry assigned to one of the listed active areas: geometry in another
//! area and unassigned default geometry are blocked. Every listed name must
//! resolve to an active area; duplicate or malformed names are rejected.
//!
//! Sampled grid cells resolve by their centre X/Z footprint (matching
//! [`NavBounds`] heightfield semantics); polygon navmeshes resolve by their
//! polygon centroid in full 3D.
use super::SceneNavigationError;
use super::group::NavGroupElement;
use crate::PhysicsError;
use std::collections::{BTreeMap, BTreeSet};
use voxy_navigation::navmesh::{MAX_BOUNDS_COORDINATE, NavBounds};
use voxy_scene::SceneGraph;

/// Maximum number of [`NavAreaElement`] components accepted in one scene.
pub const MAX_NAV_AREAS: usize = 32;
/// Cost multiplier of geometry outside every active area and of omitted `cost`.
pub const DEFAULT_NAV_AREA_COST: f32 = 1.0;
/// Inclusive minimum authored area cost multiplier.
pub const MIN_NAV_AREA_COST: f32 = 0.1;
/// Inclusive maximum authored area cost multiplier.
pub const MAX_NAV_AREA_COST: f32 = 100.0;

fn default_cost() -> f32 {
    DEFAULT_NAV_AREA_COST
}

/// Scene-authored world-space navigation area with a traversal cost multiplier.
///
/// `min` and `max` are authored directly in world space (the owner node's
/// transform is not applied, matching the other navigation descriptors).
/// Names are unique across all areas in the scene, limited to 1..=64 ASCII
/// characters from letters, digits, `_`, `-` and `.` (the
/// [`NavGroupElement::valid_name`] rules).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NavAreaElement {
    /// Unique validated area name referenced by destination `area_filter` lists.
    pub name: String,
    /// Traversal cost multiplier, finite and within
    /// `MIN_NAV_AREA_COST..=MAX_NAV_AREA_COST`; defaults to `1.0`.
    #[serde(default = "default_cost")]
    pub cost: f32,
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl NavAreaElement {
    /// Returns whether `name` follows the shared navigation descriptor name rules.
    #[must_use]
    pub fn valid_name(name: &str) -> bool {
        NavGroupElement::valid_name(name)
    }

    /// Returns the shared navigation bounds representation when the box is valid.
    pub(crate) fn nav_bounds(&self) -> Option<NavBounds> {
        let bounded = |point: [f32; 3]| {
            point
                .iter()
                .all(|value| value.is_finite() && value.abs() <= MAX_BOUNDS_COORDINATE)
        };
        (bounded(self.min)
            && bounded(self.max)
            && (0..3).all(|axis| self.min[axis] < self.max[axis]))
        .then_some(NavBounds {
            min: self.min,
            max: self.max,
        })
    }

    /// Validates the name, finite bounded cost range and world-space box.
    #[must_use]
    pub fn valid(&self) -> bool {
        Self::valid_name(&self.name)
            && self.cost.is_finite()
            && (MIN_NAV_AREA_COST..=MAX_NAV_AREA_COST).contains(&self.cost)
            && self.nav_bounds().is_some()
    }
}

/// Active area in deterministic selection order (smallest volume, lowest cost, name).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ActiveArea {
    pub(crate) name: String,
    pub(crate) cost: f32,
    pub(crate) bounds: NavBounds,
}

/// Validates every authored area descriptor, including inactive nodes.
///
/// Rejects malformed boxes/costs/names, duplicate names and scenes with more
/// than [`MAX_NAV_AREAS`] area components.
pub(crate) fn validate_descriptors(scene: &SceneGraph) -> Result<(), SceneNavigationError> {
    let mut names = BTreeSet::new();
    let mut count = 0_usize;
    for (_, area) in scene.components::<NavAreaElement>() {
        count = count.saturating_add(1);
        if count > MAX_NAV_AREAS || !area.valid() || !names.insert(area.name.as_str()) {
            return Err(SceneNavigationError::AuthoredNavArea);
        }
    }
    Ok(())
}

/// Returns active areas validated and sorted by deterministic specificity order.
pub(crate) fn active_sorted(scene: &SceneGraph) -> Result<Vec<ActiveArea>, SceneNavigationError> {
    validate_descriptors(scene)?;
    let mut areas = Vec::new();
    for (node, area) in scene.components::<NavAreaElement>() {
        if !scene
            .active_in_hierarchy(node)
            .map_err(PhysicsError::from)?
        {
            continue;
        }
        let Some(bounds) = area.nav_bounds() else {
            return Err(SceneNavigationError::AuthoredNavArea);
        };
        areas.push(ActiveArea {
            name: area.name.clone(),
            cost: area.cost,
            bounds,
        });
    }
    areas.sort_by(|a, b| {
        volume(&a.bounds)
            .total_cmp(&volume(&b.bounds))
            .then_with(|| a.cost.total_cmp(&b.cost))
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(areas)
}

fn volume(bounds: &NavBounds) -> f64 {
    (0..3)
        .map(|axis| f64::from(bounds.max[axis]) - f64::from(bounds.min[axis]))
        .product::<f64>()
}

/// First (most specific) active area containing `point` in world space.
pub(crate) fn containing(areas: &[ActiveArea], point: [f32; 3]) -> Option<&ActiveArea> {
    areas.iter().find(|area| area.bounds.contains(point))
}

/// First (most specific) active area containing the X/Z point (grid cell centre).
pub(crate) fn containing_xz(areas: &[ActiveArea], x: f64, z: f64) -> Option<&ActiveArea> {
    areas.iter().find(|area| area.bounds.contains_xz(x, z))
}

/// Normalized destination area allow-list. An empty set allows every area.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct AreaFilter {
    allowed: BTreeSet<String>,
}

impl AreaFilter {
    /// Validates `filter` names against the scene's active areas and normalizes it.
    ///
    /// `None` and an empty list return the unrestricted filter. Malformed,
    /// duplicate or over-limit names fail with
    /// [`SceneNavigationError::AuthoredNavAreaFilter`]; valid names that do not
    /// resolve to an active area fail with [`SceneNavigationError::UnknownNavArea`].
    pub(crate) fn resolve(
        scene: &SceneGraph,
        filter: Option<&[String]>,
    ) -> Result<Self, SceneNavigationError> {
        validate_descriptors(scene)?;
        let Some(names) = filter else {
            return Ok(Self::default());
        };
        if names.is_empty() {
            return Ok(Self::default());
        }
        if names.len() > MAX_NAV_AREAS {
            return Err(SceneNavigationError::AuthoredNavAreaFilter);
        }
        let active = active_names(scene)?;
        let mut allowed = BTreeSet::new();
        for name in names {
            if !NavAreaElement::valid_name(name) || !allowed.insert(name.clone()) {
                return Err(SceneNavigationError::AuthoredNavAreaFilter);
            }
            if !active.contains(name) {
                return Err(SceneNavigationError::UnknownNavArea);
            }
        }
        Ok(Self { allowed })
    }

    /// Whether this filter is the legacy allow-all filter.
    pub(crate) fn is_unrestricted(&self) -> bool {
        self.allowed.is_empty()
    }

    /// Whether geometry assigned to `area` (`None` = implicit default area) is allowed.
    pub(crate) fn allows(&self, area: Option<&str>) -> bool {
        self.allowed.is_empty() || area.is_some_and(|name| self.allowed.contains(name))
    }
}

pub(crate) fn active_names(scene: &SceneGraph) -> Result<BTreeSet<String>, SceneNavigationError> {
    let mut active = BTreeSet::new();
    for (node, area) in scene.components::<NavAreaElement>() {
        if scene
            .active_in_hierarchy(node)
            .map_err(PhysicsError::from)?
        {
            active.insert(area.name.clone());
        }
    }
    Ok(active)
}

/// Validates per-query area cost overrides against the scene's active areas.
///
/// An absent or empty map is the legacy "authored costs only" query. Otherwise
/// every key must follow the shared area name rules, every value must be finite
/// and within `MIN_NAV_AREA_COST..=MAX_NAV_AREA_COST`, and every key must name
/// an active [`NavAreaElement`]. Unknown or inactive names are rejected with
/// [`SceneNavigationError::UnknownNavArea`]; malformed names or values are
/// rejected with [`SceneNavigationError::AuthoredNavCostOverride`].
pub(crate) fn validate_cost_overrides(
    scene: &SceneGraph,
    overrides: &BTreeMap<String, f32>,
) -> Result<(), SceneNavigationError> {
    if overrides.is_empty() {
        return Ok(());
    }
    validate_descriptors(scene)?;
    let active = active_names(scene)?;
    for (name, cost) in overrides {
        if !NavAreaElement::valid_name(name)
            || !cost.is_finite()
            || !(MIN_NAV_AREA_COST..=MAX_NAV_AREA_COST).contains(cost)
        {
            return Err(SceneNavigationError::AuthoredNavCostOverride);
        }
        if !active.contains(name) {
            return Err(SceneNavigationError::UnknownNavArea);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_scene::Transform;

    fn add_area(
        scene: &mut SceneGraph,
        name: &str,
        cost: f32,
        min: [f32; 3],
        max: [f32; 3],
    ) -> voxy_scene::NodeId {
        let node = scene.spawn(None, Transform::default()).unwrap();
        scene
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

    #[test]
    fn area_descriptor_validates_names_costs_bounds_and_serde_default() {
        let valid = NavAreaElement {
            name: "road-01.a_B".into(),
            cost: DEFAULT_NAV_AREA_COST,
            min: [0.0; 3],
            max: [2.0, 3.0, 4.0],
        };
        assert!(valid.valid());
        let bounds = valid.nav_bounds().expect("valid bounds");
        assert!(bounds.contains([1.0, 2.0, 3.0]));
        assert!(bounds.contains_xz(2.0, 4.0));
        assert!(!bounds.contains_xz(-1.0, 1.0));
        let legacy: NavAreaElement = serde_json::from_value(serde_json::json!({
            "name": "road",
            "min": [0, 0, 0],
            "max": [1, 1, 1]
        }))
        .unwrap();
        assert_eq!(legacy.cost, DEFAULT_NAV_AREA_COST);
        assert_eq!(serde_json::to_value(&legacy).unwrap()["cost"], 1.0);
        assert!(
            serde_json::from_value::<NavAreaElement>(serde_json::json!({
                "name": "road",
                "min": [0, 0, 0],
                "max": [1, 1, 1],
                "unknown": 1
            }))
            .is_err()
        );
        for invalid in [
            NavAreaElement {
                name: String::new(),
                ..valid.clone()
            },
            NavAreaElement {
                name: "bad name".into(),
                ..valid.clone()
            },
            NavAreaElement {
                name: "road".into(),
                cost: 0.0,
                ..valid.clone()
            },
            NavAreaElement {
                name: "road".into(),
                cost: MIN_NAV_AREA_COST - 0.01,
                ..valid.clone()
            },
            NavAreaElement {
                name: "road".into(),
                cost: MAX_NAV_AREA_COST + 0.01,
                ..valid.clone()
            },
            NavAreaElement {
                name: "road".into(),
                cost: f32::NAN,
                ..valid.clone()
            },
            NavAreaElement {
                name: "road".into(),
                min: [0.0, 2.0, 0.0],
                max: [2.0, 2.0, 4.0],
                ..valid.clone()
            },
            NavAreaElement {
                name: "road".into(),
                min: [0.0, 0.0, 0.0],
                max: [2_000_000.0, 3.0, 4.0],
                ..valid.clone()
            },
        ] {
            assert!(!invalid.valid(), "{invalid:?}");
        }
    }

    #[test]
    fn descriptors_reject_duplicates_limits_and_malformed_inactive_areas() {
        let mut scene = SceneGraph::new(64);
        add_area(&mut scene, "road", 1.0, [0.0; 3], [1.0; 3]);
        let duplicate = add_area(&mut scene, "road", 1.0, [2.0; 3], [3.0; 3]);
        assert!(matches!(
            validate_descriptors(&scene),
            Err(SceneNavigationError::AuthoredNavArea)
        ));
        scene.remove_component::<NavAreaElement>(duplicate).unwrap();
        assert!(validate_descriptors(&scene).is_ok());

        let inactive = add_area(&mut scene, "old", 40.0, [4.0; 3], [5.0; 3]);
        scene.set_active(inactive, false).unwrap();
        assert!(validate_descriptors(&scene).is_ok());
        let active = active_sorted(&scene).unwrap();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].name, "road");
        scene
            .component_mut::<NavAreaElement>(inactive)
            .unwrap()
            .unwrap()
            .cost = 0.0;
        assert!(matches!(
            validate_descriptors(&scene),
            Err(SceneNavigationError::AuthoredNavArea)
        ));
        scene
            .component_mut::<NavAreaElement>(inactive)
            .unwrap()
            .unwrap()
            .cost = 1.0;
        assert!(validate_descriptors(&scene).is_ok());

        let mut crowded = SceneGraph::new(64);
        for index in 0..=MAX_NAV_AREAS {
            add_area(
                &mut crowded,
                &format!("area-{index}"),
                1.0,
                [0.0; 3],
                [1.0; 3],
            );
        }
        assert!(matches!(
            validate_descriptors(&crowded),
            Err(SceneNavigationError::AuthoredNavArea)
        ));
    }

    #[test]
    fn overlap_selection_uses_smallest_volume_then_lowest_cost_then_name() {
        let mut scene = SceneGraph::new(32);
        add_area(&mut scene, "large", 0.5, [0.0; 3], [10.0; 3]);
        add_area(&mut scene, "small", 50.0, [4.0; 3], [6.0; 3]);
        add_area(&mut scene, "tie-z", 0.5, [20.0, 0.0, 0.0], [21.0, 1.0, 1.0]);
        add_area(&mut scene, "tie-a", 0.5, [20.0, 0.0, 0.0], [21.0, 1.0, 1.0]);
        add_area(&mut scene, "cheap", 0.2, [30.0, 0.0, 0.0], [31.0, 1.0, 1.0]);
        add_area(&mut scene, "dear", 2.0, [30.0, 0.0, 0.0], [31.0, 1.0, 1.0]);
        let inactive = add_area(&mut scene, "ghost", 0.1, [4.5, 4.5, 4.5], [5.5, 5.5, 5.5]);
        scene.set_active(inactive, false).unwrap();
        let areas = active_sorted(&scene).unwrap();
        assert_eq!(containing(&areas, [5.0, 5.0, 5.0]).unwrap().name, "small");
        assert_eq!(containing(&areas, [2.0, 2.0, 2.0]).unwrap().name, "large");
        assert_eq!(containing(&areas, [20.5, 0.5, 0.5]).unwrap().name, "tie-a");
        assert_eq!(containing(&areas, [30.5, 0.5, 0.5]).unwrap().name, "cheap");
        assert!(containing(&areas, [50.0, 0.0, 0.0]).is_none());
        assert_eq!(containing_xz(&areas, 5.0, 5.0).unwrap().name, "small");
    }

    #[test]
    fn filters_allow_all_when_absent_or_empty_and_reject_unknown_or_inactive_names() {
        let mut scene = SceneGraph::new(16);
        add_area(&mut scene, "road", 1.0, [0.0; 3], [2.0; 3]);
        let hidden = add_area(&mut scene, "hidden", 1.0, [4.0; 3], [5.0; 3]);
        scene.set_active(hidden, false).unwrap();

        for filter in [None, Some(Vec::new())] {
            let resolved = AreaFilter::resolve(&scene, filter.as_deref()).unwrap();
            assert!(resolved.is_unrestricted());
            assert!(resolved.allows(None));
            assert!(resolved.allows(Some("road")));
            assert!(resolved.allows(Some("anything")));
        }

        let road = vec!["road".to_string()];
        let resolved = AreaFilter::resolve(&scene, Some(&road)).unwrap();
        assert!(!resolved.is_unrestricted());
        assert!(resolved.allows(Some("road")));
        assert!(!resolved.allows(Some("hidden")));
        assert!(!resolved.allows(None));

        let ghost = vec!["ghost".to_string()];
        assert!(matches!(
            AreaFilter::resolve(&scene, Some(&ghost)),
            Err(SceneNavigationError::UnknownNavArea)
        ));
        let hidden_names = vec!["hidden".to_string()];
        assert!(matches!(
            AreaFilter::resolve(&scene, Some(&hidden_names)),
            Err(SceneNavigationError::UnknownNavArea)
        ));
        let bad_name = vec!["bad name".to_string()];
        assert!(matches!(
            AreaFilter::resolve(&scene, Some(&bad_name)),
            Err(SceneNavigationError::AuthoredNavAreaFilter)
        ));
        let duplicate = vec!["road".to_string(), "road".to_string()];
        assert!(matches!(
            AreaFilter::resolve(&scene, Some(&duplicate)),
            Err(SceneNavigationError::AuthoredNavAreaFilter)
        ));
    }

    #[test]
    fn cost_override_validation_rejects_unknown_inactive_malformed_and_out_of_range_entries() {
        use std::collections::BTreeMap;

        let mut scene = SceneGraph::new(32);
        add_area(&mut scene, "road", 1.0, [0.0; 3], [1.0; 3]);
        let hidden = add_area(&mut scene, "hidden", 1.0, [2.0; 3], [3.0; 3]);
        scene.set_active(hidden, false).unwrap();

        let mut overrides = BTreeMap::new();
        assert!(validate_cost_overrides(&scene, &overrides).is_ok());
        for valid in [MIN_NAV_AREA_COST, 1.0, MAX_NAV_AREA_COST] {
            overrides.insert("road".into(), valid);
            assert!(validate_cost_overrides(&scene, &overrides).is_ok());
        }
        for invalid in [
            0.0,
            MIN_NAV_AREA_COST - 0.01,
            MAX_NAV_AREA_COST + 0.01,
            f32::NAN,
            f32::INFINITY,
        ] {
            let mut bad = BTreeMap::new();
            bad.insert("road".to_string(), invalid);
            assert!(
                matches!(
                    validate_cost_overrides(&scene, &bad),
                    Err(SceneNavigationError::AuthoredNavCostOverride)
                ),
                "invalid override {invalid} must be rejected"
            );
        }

        let mut unknown = BTreeMap::new();
        unknown.insert("ghost".to_string(), 0.5);
        assert!(matches!(
            validate_cost_overrides(&scene, &unknown),
            Err(SceneNavigationError::UnknownNavArea)
        ));
        let mut inactive = BTreeMap::new();
        inactive.insert("hidden".to_string(), 0.5);
        assert!(matches!(
            validate_cost_overrides(&scene, &inactive),
            Err(SceneNavigationError::UnknownNavArea)
        ));
        let mut malformed_name = BTreeMap::new();
        malformed_name.insert("bad name".to_string(), 0.5);
        assert!(matches!(
            validate_cost_overrides(&scene, &malformed_name),
            Err(SceneNavigationError::AuthoredNavCostOverride)
        ));
        assert!(validate_cost_overrides(&scene, &BTreeMap::new()).is_ok());
    }

    fn override_route_waypoints(
        route: &super::super::NpcRoute,
    ) -> Result<Vec<[f64; 3]>, Box<dyn std::error::Error>> {
        let value = serde_json::to_value(route)?;
        Ok(serde_json::from_value(value["waypoints"].clone())?)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "covers per-query grid costs, cache separation, filters and validation in one scene"
    )]
    #[test]
    fn cost_overrides_apply_per_query_to_grid_cells_and_keep_filters()
    -> Result<(), Box<dyn std::error::Error>> {
        use super::super::{
            NpcDestination, NpcNavMeshDestination, prepare_npc_routes, validate_navigation_metadata,
        };
        use crate::{BoxCollider, CharacterBody, SupportQueryBudget};
        use glam::Vec3;
        use std::collections::BTreeMap;

        let mut scene = SceneGraph::new(32);
        let floor = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(2.5, -0.25, 1.5),
                ..Default::default()
            },
        )?;
        scene.insert_component(
            floor,
            BoxCollider {
                half_extents: [2.5, 0.25, 1.5],
            },
        )?;
        let owner = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(0.5, 0.1, 0.5),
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
        let _mud = add_area(&mut scene, "mud", 50.0, [2.0, -1.0, 0.0], [3.0, 1.0, 1.0]);
        let destination = NpcDestination {
            origin: [0.0, 0.0],
            cells: [5, 3],
            cell_size: 1.0,
            floor_y: [-0.1, 0.2],
            max_step_height: 0.02,
            max_slope_tan: 0.6,
            min_clearance: 0.4,
            goal: [4.5, 0.5],
            group: None,
            area_filter: None,
            cost_overrides: BTreeMap::new(),
        };
        scene.insert_component(owner, destination.clone())?;

        let expensive = prepare_npc_routes(&scene, 16, &mut SupportQueryBudget::new(4096)?)?;
        let expensive = override_route_waypoints(&expensive[0].1)?;
        assert!(
            !expensive
                .iter()
                .any(|point| point[0] == 2.5 && point[2] == 0.5)
        );

        let mut overridden = destination.clone();
        overridden.cost_overrides.insert("mud".into(), 0.1);
        scene.insert_component(owner, overridden.clone())?;
        let cheap =
            overridden.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(4096)?)?;
        let cheap: Vec<[f64; 3]> = cheap.into_iter().map(|point| point.to_array()).collect();
        assert!(cheap.contains(&[2.5, 0.0, 0.5]), "{cheap:?}");
        let prepared = prepare_npc_routes(&scene, 16, &mut SupportQueryBudget::new(4096)?)?;
        assert_eq!(override_route_waypoints(&prepared[0].1)?, cheap);
        let samples =
            overridden.sample_grid_cells(&scene, 16, &mut SupportQueryBudget::new(4096)?)?;
        assert!(samples.iter().all(Option::is_some));

        // Two owners with identical grid settings but different override maps
        // must not share one cached grid: each query keeps its own costs.
        let other = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(0.5, 0.1, 0.5),
                ..Default::default()
            },
        )?;
        scene.insert_component(
            other,
            CharacterBody {
                half_extents: [0.1; 3],
                speed: 3.0,
                ..Default::default()
            },
        )?;
        scene.insert_component(other, destination.clone())?;
        let both = prepare_npc_routes(&scene, 16, &mut SupportQueryBudget::new(8192)?)?;
        let by_owner: BTreeMap<_, _> = both.into_iter().collect();
        assert_eq!(override_route_waypoints(&by_owner[&owner])?, cheap);
        assert_eq!(override_route_waypoints(&by_owner[&other])?, expensive);
        scene.remove_component::<NpcDestination>(other)?;

        // area_filter still blocks an area whose cost override would be cheap.
        let _safe = add_area(&mut scene, "safe", 1.0, [0.0, -1.0, 0.0], [5.0, 1.0, 3.0]);
        let mut filtered = overridden.clone();
        filtered.area_filter = Some(vec!["safe".into()]);
        scene.insert_component(owner, filtered.clone())?;
        let blocked =
            filtered.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(4096)?)?;
        let blocked: Vec<[f64; 3]> = blocked.into_iter().map(|point| point.to_array()).collect();
        assert!(
            !blocked
                .iter()
                .any(|point| point[0] == 2.5 && point[2] == 0.5),
            "{blocked:?}"
        );

        // Malformed and unknown overrides are rejected by metadata validation and
        // planning, while the active area itself remains valid.
        let mut unknown = overridden.clone();
        unknown.cost_overrides.clear();
        unknown.cost_overrides.insert("ghost".into(), 0.5);
        scene.insert_component(owner, unknown.clone())?;
        assert!(matches!(
            validate_navigation_metadata(&scene),
            Err(SceneNavigationError::UnknownNavArea)
        ));
        assert!(matches!(
            unknown.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(4096)?),
            Err(SceneNavigationError::UnknownNavArea)
        ));

        let mut bad_cost = overridden.clone();
        bad_cost.cost_overrides.insert("mud".into(), 0.0);
        scene.insert_component(owner, bad_cost.clone())?;
        assert!(matches!(
            validate_navigation_metadata(&scene),
            Err(SceneNavigationError::AuthoredNavCostOverride)
        ));
        assert!(matches!(
            bad_cost.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(4096)?),
            Err(SceneNavigationError::AuthoredNavCostOverride)
        ));

        let hidden = add_area(&mut scene, "hidden", 1.0, [2.0, -1.0, 0.0], [3.0, 1.0, 1.0]);
        scene.set_active(hidden, false)?;
        let mut inactive_override = overridden.clone();
        inactive_override
            .cost_overrides
            .insert("hidden".into(), 0.5);
        scene.insert_component(owner, inactive_override.clone())?;
        assert!(matches!(
            inactive_override.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(4096)?),
            Err(SceneNavigationError::UnknownNavArea)
        ));

        // Serde: overrides round-trip sorted; absent/empty stays omitted for both
        // destination component kinds.
        scene.insert_component(owner, overridden.clone())?;
        let encoded = serde_json::to_value(&overridden)?;
        let encoded_mud = encoded["cost_overrides"]["mud"]
            .as_f64()
            .expect("numeric override");
        assert!((encoded_mud - 0.1).abs() < 1e-6, "{encoded_mud}");
        let decoded: NpcDestination = serde_json::from_value(encoded)?;
        assert_eq!(decoded.cost_overrides, overridden.cost_overrides);

        let legacy_mesh: NpcNavMeshDestination =
            serde_json::from_value(serde_json::json!({ "goal": [1.0, 0.0, 1.0] }))?;
        assert!(legacy_mesh.cost_overrides.is_empty());
        assert!(
            serde_json::to_value(&legacy_mesh)?
                .get("cost_overrides")
                .is_none()
        );
        let overridden_mesh: NpcNavMeshDestination = serde_json::from_value(serde_json::json!({
            "goal": [1.0, 0.0, 1.0],
            "cost_overrides": { "mud": 0.25 }
        }))?;
        assert_eq!(overridden_mesh.cost_overrides.get("mud"), Some(&0.25));
        assert_eq!(
            serde_json::to_value(&overridden_mesh)?["cost_overrides"]["mud"],
            0.25
        );
        Ok(())
    }
}
