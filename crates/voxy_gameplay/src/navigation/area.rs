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
use std::collections::BTreeSet;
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
        let mut active = BTreeSet::new();
        for (node, area) in scene.components::<NavAreaElement>() {
            if scene
                .active_in_hierarchy(node)
                .map_err(PhysicsError::from)?
            {
                active.insert(area.name.as_str());
            }
        }
        let mut allowed = BTreeSet::new();
        for name in names {
            if !NavAreaElement::valid_name(name) || !allowed.insert(name.clone()) {
                return Err(SceneNavigationError::AuthoredNavAreaFilter);
            }
            if !active.contains(name.as_str()) {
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
}
