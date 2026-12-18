//! Authored world-space navigation links and their validation.

use super::{NavAreaElement, NavGroupElement, SceneNavigationError, area, group};
use voxy_scene::SceneGraph;

/// Inclusive minimum authored grid-link width in metres (legacy point link).
pub const MIN_NAV_LINK_WIDTH: f32 = 0.0;
/// Inclusive maximum authored grid-link width in metres.
pub const MAX_NAV_LINK_WIDTH: f32 = 100.0;

#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_zero_link_width(value: &f32) -> bool {
    *value == 0.0
}

/// Authored world-space off-mesh connection. Endpoints are resolved to grid
/// cells when a navigation grid is built; the component owns no runtime state.
///
/// `width` is validated Unity `NavMeshLink.width` parity metadata in metres
/// (`0..=100`, default 0 = legacy point link). Sampled grid links connect exact
/// endpoint cell pairs and there is no link-proximity acceptance in routing, so
/// `width` does not change endpoint resolution or traversal.
///
/// `area` optionally names an active [`NavAreaElement`]. When set, the link's
/// authored `cost` is multiplied by that area's effective cost multiplier (its
/// authored `cost`, or the destination query's `cost_overrides` entry for the
/// area) and clamped to the 1.0 minimum link-cost floor required by the A*
/// heuristic. Without `area`, traversal cost is exactly `cost`. `area` only
/// changes link cost: a destination `area_filter` still gates grid cells and
/// does not filter links by this name.
///
/// `agent_group` optionally names an active [`NavGroupElement`]. The link is
/// applied only when the using destination resolves to a group of that name;
/// group-less contexts (for example `SceneNavigationGrid::add_authored_links`)
/// skip it. Both references are validated against active descriptors by
/// [`validate_navigation_metadata`].
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NavLinkElement {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub cost: f32,
    #[serde(default)]
    pub bidirectional: bool,
    /// Link width in metres, `0..=100` (default 0 = legacy point link).
    /// Validated and fingerprinted metadata; sampled grid links are exact
    /// cell-to-cell connections and do not use width for proximity acceptance.
    #[serde(default, skip_serializing_if = "is_zero_link_width")]
    pub width: f32,
    /// Optional active [`NavAreaElement`] name whose cost multiplies link cost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    /// Optional active [`NavGroupElement`] name gating link use by group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_group: Option<String>,
}

impl Default for NavLinkElement {
    /// Valid neutral link from `[0, 0, 0]` to `[1, 0, 0]` with cost 1 and all
    /// optional fields at their legacy defaults.
    fn default() -> Self {
        Self {
            from: [0.0; 3],
            to: [1.0, 0.0, 0.0],
            cost: 1.0,
            bidirectional: false,
            width: 0.0,
            area: None,
            agent_group: None,
        }
    }
}

impl NavLinkElement {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.from.iter().all(|value| value.is_finite())
            && self.to.iter().all(|value| value.is_finite())
            && self.from != self.to
            && self.cost.is_finite()
            && self.cost >= 1.0
            && self.cost <= 1_000_000.0
            && self.width.is_finite()
            && (MIN_NAV_LINK_WIDTH..=MAX_NAV_LINK_WIDTH).contains(&self.width)
            && self.area.as_deref().is_none_or(NavAreaElement::valid_name)
            && self
                .agent_group
                .as_deref()
                .is_none_or(NavGroupElement::valid_name)
    }
}

pub(super) fn validate_grid_link_descriptors(
    scene: &SceneGraph,
) -> Result<(), SceneNavigationError> {
    let mut area_refs = Vec::new();
    let mut group_refs = Vec::new();
    for (_, link) in scene.components::<NavLinkElement>() {
        if !link.valid() {
            return Err(SceneNavigationError::AuthoredLink);
        }
        if let Some(name) = &link.area {
            area_refs.push(name.as_str());
        }
        if let Some(name) = &link.agent_group {
            group_refs.push(name.as_str());
        }
    }
    if !area_refs.is_empty() {
        let active = area::active_names(scene)?;
        for name in area_refs {
            if !active.contains(name) {
                return Err(SceneNavigationError::UnknownNavArea);
            }
        }
    }
    for name in group_refs {
        let _ = group::resolve(scene, name)?;
    }
    Ok(())
}
