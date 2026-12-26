//! Authored opt-in for auto-baked polygon navigation (`game.nav-mesh-bake.v1`).
//!
//! One active [`NavMeshBakeElement`] in a scene replaces the authored
//! [`NavPolygonElement`](super::NavPolygonElement)/[`NavMeshLinkElement`](super::NavMeshLinkElement)
//! polygon mesh with the round-40 [`SceneNavMesh::bake`] result: the sampled
//! walkable heightfield (static colliders, active bounds, areas, obstacles,
//! agent radius/height and polygon budget) produces the polygon mesh used for
//! [`NpcNavMeshDestination`](super::NpcNavMeshDestination) routes. Active
//! world-space [`NavLinkElement`](super::super::NavLinkElement) links are
//! resolved against the baked polygons as off-mesh links (endpoint snap,
//! midpoint, cost, direction and group rules match the bake module); authored
//! `NavMeshLinkElement` links stay ignored. Hosts use
//! [`NavMeshBakeElement::active`] to decide between
//! [`NavigationRuntime::from_scene_with_bake`](super::super::NavigationRuntime::from_scene_with_bake)
//! and the unchanged legacy [`NavigationRuntime::from_scene`](super::super::NavigationRuntime::from_scene).
//!
//! The component is scene-scoped: at most one active element is allowed per
//! [`SceneGraph`]. Inactive elements are ignored for routing (no bake), exactly
//! like other navigation descriptors, but their fields are still validated.
//! Field validity, the single-active policy and the optional active
//! [`NavGroupElement`](super::super::NavGroupElement) reference are checked by
//! [`validate_navigation_metadata`](crate::navigation::validate_navigation_metadata),
//! so authoring preflight and runtime creation reject the same descriptors.
//!
//! `agent_group` resolves through [`SceneNavMesh::bake_with_group`], so the
//! active group's agent profile (height, climb, slope, radius, ledge/jump/region
//! limits) overrides the matching `agent_radius`/`agent_height` and navigation
//! fields, exactly like the round-40 runtime builder. The region, floor band and
//! `max_polygons` budget still come from this element. World-space
//! [`NavLinkElement`](super::super::NavLinkElement) links whose `agent_group`
//! matches the resolved group (or is absent) are applied to the baked mesh;
//! other group-gated links are skipped.
use super::super::{
    NavGroupElement, SceneNavigationError, SceneNavigationGrid, SceneNavigationSettings, group,
};
use super::{NavMeshBakeSettings, SceneNavMesh};
use crate::{PhysicsError, SupportQueryBudget};
use voxy_scene::SceneGraph;

fn default_agent_radius() -> f32 {
    NavMeshBakeSettings::DEFAULT_AGENT_RADIUS
}

fn default_agent_height() -> f32 {
    NavMeshBakeSettings::DEFAULT_AGENT_HEIGHT
}

fn default_max_polygons() -> usize {
    SceneNavMesh::MAX_POLYGONS
}

/// Authored scene-level opt-in for auto-baked polygon navigation.
///
/// A scene with one active `NavMeshBakeElement` bakes its polygon navmesh from
/// static colliders on Play/standalone start, checkpoint restore and every
/// runtime refresh of that scene. With no active element (or an inactive one)
/// hosts keep the exact legacy authored-polygon/grid routing.
///
/// `navigation` is the sampled region, floor band and legacy step/slope/
/// clearance profile; `agent_radius` (0.05..=10 m, default 0.5) and
/// `agent_height` (0.5..=10 m, default 2.0, applied as sampled headroom) are the
/// Unity `NavMeshBuildSettings`-like agent profile; `max_polygons` (1..=256,
/// default 256) bounds the published polygon count. `agent_group` optionally
/// names an active [`NavGroupElement`] whose profile overrides the agent fields
/// and matching navigation settings (see the module docs).
///
/// Field values and the group reference are validated even on inactive nodes; a
/// second active element fails with
/// [`SceneNavigationError::ConflictingNavMeshBake`].
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NavMeshBakeElement {
    /// Sampled region, floor band and legacy step/slope/clearance settings.
    pub navigation: SceneNavigationSettings,
    /// Agent radius in metres, `0.05..=10.0` (default `0.5`).
    #[serde(default = "default_agent_radius")]
    pub agent_radius: f32,
    /// Agent height in metres, `0.5..=10.0` (default `2.0`), applied as
    /// sampled headroom.
    #[serde(default = "default_agent_height")]
    pub agent_height: f32,
    /// Maximum baked polygon count, `1..=256` (default `256`).
    #[serde(default = "default_max_polygons")]
    pub max_polygons: usize,
    /// Optional active [`NavGroupElement`] name whose agent profile overrides
    /// the matching navigation/agent fields during the bake.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_group: Option<String>,
}

impl NavMeshBakeElement {
    /// Schema name of the component codec.
    pub const SCHEMA: &'static str = "game.nav-mesh-bake.v1";

    /// Builds an element for `navigation` with the default agent profile
    /// (0.5 m radius, 2 m height, full [`SceneNavMesh::MAX_POLYGONS`] budget)
    /// and no group.
    #[must_use]
    pub fn new(navigation: SceneNavigationSettings) -> Self {
        let settings = NavMeshBakeSettings::new(navigation);
        Self {
            navigation: settings.navigation,
            agent_radius: settings.agent_radius,
            agent_height: settings.agent_height,
            max_polygons: settings.max_polygons,
            agent_group: None,
        }
    }

    /// Returns the round-40 bake settings carried by this element.
    #[must_use]
    pub fn settings(&self) -> NavMeshBakeSettings {
        NavMeshBakeSettings {
            navigation: self.navigation,
            agent_radius: self.agent_radius,
            agent_height: self.agent_height,
            max_polygons: self.max_polygons,
        }
    }

    /// Returns whether the region, agent profile, polygon budget and optional
    /// group name are structurally valid.
    ///
    /// Group *existence* is resolved against the scene by [`Self::active`].
    #[must_use]
    pub fn valid(&self) -> bool {
        self.settings().valid()
            && self
                .agent_group
                .as_deref()
                .is_none_or(NavGroupElement::valid_name)
    }

    /// Returns the single active bake element of `scene`, if any.
    ///
    /// Validates all bake descriptors, the optional group reference and the
    /// single-active policy first; an inactive element yields `Ok(None)` (no
    /// bake) after validation.
    ///
    /// # Errors
    /// Rejects invalid fields, more than one active element and optional
    /// `agent_group` names that do not resolve to an active [`NavGroupElement`].
    pub fn active(scene: &SceneGraph) -> Result<Option<Self>, SceneNavigationError> {
        validate_descriptors(scene)?;
        Ok(scene
            .active_components::<Self>()
            .next()
            .map(|(_, element)| element.clone()))
    }

    /// Builds the auto-baked polygon navmesh for this element.
    ///
    /// Uses the runtime's bounded cell/collider capacity (`SceneNavigationGrid::MAX_CELLS`)
    /// and the caller-supplied query budget; a group override is resolved by
    /// [`SceneNavMesh::bake_with_group`]. Hosts and editor overlays use this
    /// same entry point that runtime staging uses.
    /// # Errors
    /// Same as [`SceneNavMesh::bake`] / [`SceneNavMesh::bake_with_group`],
    /// plus [`SceneNavigationError::UnknownNavGroup`] for a missing group.
    pub fn bake_mesh(
        &self,
        scene: &SceneGraph,
        collider_capacity: usize,
        budget: &mut SupportQueryBudget,
    ) -> Result<SceneNavMesh, SceneNavigationError> {
        let settings = self.settings();
        match self.agent_group.as_deref() {
            Some(group) => SceneNavMesh::bake_with_group(
                scene,
                settings,
                group,
                SceneNavigationGrid::MAX_CELLS,
                collider_capacity,
                budget,
            ),
            None => SceneNavMesh::bake(
                scene,
                settings,
                SceneNavigationGrid::MAX_CELLS,
                collider_capacity,
                budget,
            ),
        }
    }
}

/// Validates every bake descriptor in `scene` (active or inactive) and
/// enforces the single-active-element policy.
///
/// # Errors
/// Rejects invalid fields ([`SceneNavigationError::AuthoredNavMeshBake`]),
/// more than one active element
/// ([`SceneNavigationError::ConflictingNavMeshBake`]) and optional
/// `agent_group` names that do not resolve to an active
/// [`NavGroupElement`] ([`SceneNavigationError::UnknownNavGroup`]).
pub(crate) fn validate_descriptors(scene: &SceneGraph) -> Result<(), SceneNavigationError> {
    let mut active_count = 0_usize;
    let mut group_refs = Vec::new();
    for (node, element) in scene.components::<NavMeshBakeElement>() {
        if !element.valid() {
            return Err(SceneNavigationError::AuthoredNavMeshBake);
        }
        if let Some(name) = &element.agent_group {
            group_refs.push(name.as_str());
        }
        if scene
            .active_in_hierarchy(node)
            .map_err(PhysicsError::from)?
        {
            active_count += 1;
        }
    }
    if active_count > 1 {
        return Err(SceneNavigationError::ConflictingNavMeshBake);
    }
    for name in group_refs {
        let _ = group::resolve(scene, name)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::navigation::{NavAreaElement, NavGroupElement};
    use glam::DVec2;
    use serde_json::json;
    use voxy_scene::Transform;

    fn navigation() -> SceneNavigationSettings {
        SceneNavigationSettings {
            origin: DVec2::new(-2.0, -2.0),
            width: 8,
            depth: 8,
            cell_size: 0.5,
            floor_y: [-0.5, 1.0],
            max_step_height: 0.3,
            max_slope_tan: 1.0,
            min_clearance: 0.4,
        }
    }

    fn element_value() -> serde_json::Value {
        json!({
            "navigation": {
                "origin": [-2.0, -2.0],
                "width": 8,
                "depth": 8,
                "cell_size": 0.5,
                "floor_y": [-0.5, 1.0],
                "max_step_height": 0.3,
                "max_slope_tan": 1.0,
                "min_clearance": 0.4
            }
        })
    }

    fn spawn(scene: &mut SceneGraph) -> voxy_scene::NodeId {
        scene.spawn(None, Transform::default()).unwrap()
    }

    #[test]
    fn defaults_serde_and_sample_roundtrip() {
        let element: NavMeshBakeElement = serde_json::from_value(element_value()).unwrap();
        assert_eq!(element.agent_radius, 0.5);
        assert_eq!(element.agent_height, 2.0);
        assert_eq!(element.max_polygons, SceneNavMesh::MAX_POLYGONS);
        assert_eq!(element.agent_group, None);
        assert!(element.valid());
        assert_eq!(element.settings(), NavMeshBakeSettings::new(navigation()));

        let encoded = serde_json::to_value(&element).unwrap();
        assert_eq!(encoded["agent_radius"], 0.5);
        assert_eq!(encoded["agent_height"], 2.0);
        assert_eq!(encoded["max_polygons"], 256);
        assert!(encoded.get("agent_group").is_none());
        assert_eq!(encoded["navigation"]["origin"], json!([-2.0, -2.0]));
        let decoded: NavMeshBakeElement = serde_json::from_value(encoded).unwrap();
        assert_eq!(decoded, element);

        let explicit: NavMeshBakeElement = serde_json::from_value(json!({
            "navigation": {
                "origin": [0.0, 0.0], "width": 4, "depth": 4, "cell_size": 1.0,
                "floor_y": [-0.1, 0.2], "max_step_height": 0.05,
                "max_slope_tan": 0.6, "min_clearance": 0.4
            },
            "agent_radius": 1.25,
            "agent_height": 3.5,
            "max_polygons": 8,
            "agent_group": "crowd"
        }))
        .unwrap();
        assert_eq!(explicit.agent_radius, 1.25);
        assert_eq!(explicit.agent_height, 3.5);
        assert_eq!(explicit.max_polygons, 8);
        assert_eq!(explicit.agent_group.as_deref(), Some("crowd"));
        assert!(explicit.valid());
    }

    #[test]
    fn unknown_fields_missing_navigation_and_bad_types_are_rejected() {
        let mut unknown = element_value();
        unknown["agent_radious"] = json!(0.5);
        assert!(serde_json::from_value::<NavMeshBakeElement>(unknown).is_err());

        let mut unknown_nav = element_value();
        unknown_nav["navigation"]["extra"] = json!(1.0);
        assert!(serde_json::from_value::<NavMeshBakeElement>(unknown_nav).is_err());

        assert!(
            serde_json::from_value::<NavMeshBakeElement>(json!({ "agent_radius": 0.5 })).is_err()
        );
        let mut negative = element_value();
        negative["max_polygons"] = json!(-1);
        assert!(serde_json::from_value::<NavMeshBakeElement>(negative).is_err());
    }

    #[test]
    fn validation_bounds_follow_navmesh_bake_settings() {
        let base = NavMeshBakeElement::new(navigation());
        assert!(base.valid());

        let mut edge_low = base.clone();
        edge_low.agent_radius = NavMeshBakeSettings::MIN_AGENT_RADIUS;
        edge_low.agent_height = NavMeshBakeSettings::MIN_AGENT_HEIGHT;
        edge_low.max_polygons = 1;
        assert!(edge_low.valid());
        let mut edge_high = base.clone();
        edge_high.agent_radius = NavMeshBakeSettings::MAX_AGENT_RADIUS;
        edge_high.agent_height = NavMeshBakeSettings::MAX_AGENT_HEIGHT;
        edge_high.max_polygons = SceneNavMesh::MAX_POLYGONS;
        assert!(edge_high.valid());

        for (label, mutate) in [
            (
                "radius low",
                (|e: &mut NavMeshBakeElement| e.agent_radius = 0.049) as fn(&mut _),
            ),
            ("radius high", |e| e.agent_radius = 10.01),
            ("radius nan", |e| e.agent_radius = f32::NAN),
            ("height low", |e| e.agent_height = 0.49),
            ("height high", |e| e.agent_height = 10.01),
            ("height inf", |e| e.agent_height = f32::INFINITY),
            ("polygons zero", |e| e.max_polygons = 0),
            ("polygons high", |e| e.max_polygons = 257),
            ("width zero", |e| e.navigation.width = 0),
            ("depth zero", |e| e.navigation.depth = 0),
            ("cell zero", |e| e.navigation.cell_size = 0.0),
            ("cell nan", |e| e.navigation.cell_size = f32::NAN),
            ("inverted floor", |e| e.navigation.floor_y = [1.0, 1.0]),
            ("origin nan", |e| {
                e.navigation.origin = DVec2::new(f64::NAN, 0.0);
            }),
            ("negative step", |e| e.navigation.max_step_height = -0.1),
            ("zero slope", |e| e.navigation.max_slope_tan = 0.0),
            ("negative clearance", |e| e.navigation.min_clearance = -0.1),
            ("bad group name", |e| {
                e.agent_group = Some("bad name".into());
            }),
            ("empty group name", |e| e.agent_group = Some(String::new())),
        ] {
            let mut candidate = base.clone();
            mutate(&mut candidate);
            assert!(!candidate.valid(), "{label} must be rejected");
        }
        assert_eq!(
            SceneNavigationError::AuthoredNavMeshBake.to_string(),
            "invalid game.nav-mesh-bake.v1 descriptor"
        );
    }

    #[test]
    fn active_requires_at_most_one_enabled_element() {
        let mut scene = SceneGraph::new(8);
        assert_eq!(NavMeshBakeElement::active(&scene).unwrap(), None);

        let first = spawn(&mut scene);
        scene
            .insert_component(first, NavMeshBakeElement::new(navigation()))
            .unwrap();
        let active = NavMeshBakeElement::active(&scene).unwrap().unwrap();
        assert_eq!(active, NavMeshBakeElement::new(navigation()));

        let second = spawn(&mut scene);
        scene
            .insert_component(second, NavMeshBakeElement::new(navigation()))
            .unwrap();
        assert!(matches!(
            NavMeshBakeElement::active(&scene),
            Err(SceneNavigationError::ConflictingNavMeshBake)
        ));

        scene.set_active(second, false).unwrap();
        assert!(NavMeshBakeElement::active(&scene).unwrap().is_some());

        scene.set_active(first, false).unwrap();
        assert_eq!(NavMeshBakeElement::active(&scene).unwrap(), None);
        assert!(validate_descriptors(&scene).is_ok());
    }

    #[test]
    fn inactive_elements_are_still_validated_but_never_bake() {
        let mut scene = SceneGraph::new(8);
        let node = spawn(&mut scene);
        let mut element = NavMeshBakeElement::new(navigation());
        element.agent_radius = 100.0;
        scene.insert_component(node, element).unwrap();
        scene.set_active(node, false).unwrap();
        assert!(matches!(
            NavMeshBakeElement::active(&scene),
            Err(SceneNavigationError::AuthoredNavMeshBake)
        ));
        assert!(validate_descriptors(&scene).is_err());

        let mut scene = SceneGraph::new(8);
        let node = spawn(&mut scene);
        scene
            .insert_component(node, NavMeshBakeElement::new(navigation()))
            .unwrap();
        scene.set_active(node, false).unwrap();
        assert_eq!(NavMeshBakeElement::active(&scene).unwrap(), None);
    }

    #[test]
    fn agent_group_must_resolve_to_an_active_nav_group() {
        let mut scene = SceneGraph::new(8);
        let bake_node = spawn(&mut scene);
        let mut element = NavMeshBakeElement::new(navigation());
        element.agent_group = Some("crowd".into());
        scene.insert_component(bake_node, element).unwrap();
        assert!(matches!(
            NavMeshBakeElement::active(&scene),
            Err(SceneNavigationError::UnknownNavGroup)
        ));

        let group_node = spawn(&mut scene);
        let group = NavGroupElement {
            name: "crowd".into(),
            ..Default::default()
        };
        scene.insert_component(group_node, group).unwrap();
        let active = NavMeshBakeElement::active(&scene).unwrap().unwrap();
        assert_eq!(active.agent_group.as_deref(), Some("crowd"));
        assert!(validate_descriptors(&scene).is_ok());

        scene.set_active(group_node, false).unwrap();
        assert!(matches!(
            NavMeshBakeElement::active(&scene),
            Err(SceneNavigationError::UnknownNavGroup)
        ));

        // An unrelated component must not satisfy the reference.
        let mut area_scene = SceneGraph::new(8);
        let bake = spawn(&mut area_scene);
        area_scene
            .insert_component(
                bake,
                NavMeshBakeElement {
                    agent_group: Some("crowd".into()),
                    ..NavMeshBakeElement::new(navigation())
                },
            )
            .unwrap();
        let area = spawn(&mut area_scene);
        area_scene
            .insert_component(
                area,
                NavAreaElement {
                    name: "crowd".into(),
                    cost: 1.0,
                    min: [-1.0; 3],
                    max: [1.0; 3],
                },
            )
            .unwrap();
        assert!(matches!(
            NavMeshBakeElement::active(&area_scene),
            Err(SceneNavigationError::UnknownNavGroup)
        ));
    }

    #[test]
    fn navigation_metadata_validation_reports_bake_conflicts() {
        let mut scene = SceneGraph::new(8);
        for _ in 0..2 {
            let node = spawn(&mut scene);
            scene
                .insert_component(node, NavMeshBakeElement::new(navigation()))
                .unwrap();
        }
        assert!(matches!(
            crate::navigation::validate_navigation_metadata(&scene),
            Err(SceneNavigationError::ConflictingNavMeshBake)
        ));
        assert_eq!(
            SceneNavigationError::ConflictingNavMeshBake.to_string(),
            "conflicting game.nav-mesh-bake.v1 descriptors"
        );
    }
}
