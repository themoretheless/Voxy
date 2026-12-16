//! Stride-style named navigation agent groups.
//!
//! A [`NavGroupElement`] is a scene-authored agent profile. An
//! [`NpcDestination`](super::NpcDestination) that names an active group has its
//! movement parameters overridden by that group when planning, sampling and
//! fingerprinting routes. Legacy destinations without a group keep their inline
//! fields unchanged.
use super::SceneNavigationError;
use crate::PhysicsError;
use std::collections::BTreeSet;
use voxy_scene::SceneGraph;

/// Maximum number of [`NavGroupElement`] components accepted in one scene.
pub const MAX_NAV_GROUPS: usize = 16;
/// Maximum byte length of a navigation group name.
pub const MAX_NAV_GROUP_NAME_LEN: usize = 64;
/// Inclusive minimum agent height / headroom (`min_clearance`) in metres.
pub const MIN_NAV_GROUP_HEIGHT: f32 = 0.05;
/// Inclusive maximum agent height / headroom (`min_clearance`) in metres.
pub const MAX_NAV_GROUP_HEIGHT: f32 = 100.0;
/// Inclusive maximum climb height (`max_step_height`) in metres.
pub const MAX_NAV_GROUP_CLIMB_HEIGHT: f32 = 100.0;
/// Exclusive lower bound for the maximum walkable slope in degrees.
pub const MIN_NAV_GROUP_SLOPE_DEGREES: f32 = 0.0;
/// Inclusive upper bound for the maximum walkable slope in degrees.
pub const MAX_NAV_GROUP_SLOPE_DEGREES: f32 = 89.0;
/// Inclusive maximum agent radius in metres.
pub const MAX_NAV_GROUP_RADIUS: f32 = 100.0;

/// Scene-authored navigation agent profile.
///
/// Maps to Voxy's sampled heightfield settings:
///
/// - `height` -> `min_clearance` (overhead headroom)
/// - `max_climb_height` -> `max_step_height`
/// - `max_slope_degrees` -> `max_slope_tan = tan(degrees)`
/// - `radius` -> sampled-grid obstacle inflation radius (`ceil(radius / cell_size)`
///   cells, conservative on the cell lattice)
///
/// Names are unique across all groups in the scene (active or inactive), limited
/// to 1..=64 ASCII characters from letters, digits, `_`, `-` and `.`, and a scene
/// may contain at most [`MAX_NAV_GROUPS`] group components.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NavGroupElement {
    /// Unique validated group name referenced by [`NpcDestination::group`](super::NpcDestination::group).
    pub name: String,
    /// Agent height/headroom in metres, mapped to `min_clearance`.
    pub height: f32,
    /// Maximum step/climb height in metres, mapped to `max_step_height`.
    pub max_climb_height: f32,
    /// Maximum walkable slope in degrees, mapped to `max_slope_tan = tan(degrees)`.
    pub max_slope_degrees: f32,
    /// Agent radius in metres, conservatively applied by inflating blocked grid cells.
    pub radius: f32,
}

impl NavGroupElement {
    /// Returns whether `name` is a non-empty, bounded, canonical group name.
    ///
    /// Accepted names contain only ASCII letters, digits, `_`, `-` and `.`, have
    /// no leading/trailing whitespace and are at most [`MAX_NAV_GROUP_NAME_LEN`] bytes.
    #[must_use]
    pub fn valid_name(name: &str) -> bool {
        !name.is_empty()
            && name.len() <= MAX_NAV_GROUP_NAME_LEN
            && name.chars().all(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.')
            })
    }

    /// Returns `tan(max_slope_degrees)` in radians for the sampled grid.
    #[must_use]
    pub fn max_slope_tan(&self) -> f32 {
        self.max_slope_degrees.to_radians().tan()
    }

    /// Validates the name, finite bounded ranges and the derived slope tangent.
    #[must_use]
    pub fn valid(&self) -> bool {
        let slope_tan = self.max_slope_tan();
        Self::valid_name(&self.name)
            && self.height.is_finite()
            && (MIN_NAV_GROUP_HEIGHT..=MAX_NAV_GROUP_HEIGHT).contains(&self.height)
            && self.max_climb_height.is_finite()
            && (0.0..=self.height.min(MAX_NAV_GROUP_CLIMB_HEIGHT)).contains(&self.max_climb_height)
            && self.max_slope_degrees.is_finite()
            && self.max_slope_degrees > MIN_NAV_GROUP_SLOPE_DEGREES
            && self.max_slope_degrees <= MAX_NAV_GROUP_SLOPE_DEGREES
            && slope_tan.is_finite()
            && slope_tan > 0.0
            && self.radius.is_finite()
            && (0.0..=MAX_NAV_GROUP_RADIUS).contains(&self.radius)
    }
}

/// Validates every authored group descriptor, including inactive nodes.
///
/// Rejects malformed descriptors, nonfinite/out-of-range fields, invalid or
/// duplicate names and scenes with more than [`MAX_NAV_GROUPS`] components.
pub(crate) fn validate_descriptors(scene: &SceneGraph) -> Result<(), SceneNavigationError> {
    let mut names = BTreeSet::new();
    let mut count = 0_usize;
    for (_, group) in scene.components::<NavGroupElement>() {
        count = count.saturating_add(1);
        if count > MAX_NAV_GROUPS || !group.valid() || !names.insert(group.name.as_str()) {
            return Err(SceneNavigationError::AuthoredNavGroup);
        }
    }
    Ok(())
}

/// Resolves an active group by name after validating every group descriptor.
///
/// Missing, malformed, duplicated or inactive group targets are rejected as
/// [`SceneNavigationError::UnknownNavGroup`]; invalid scene descriptors fail
/// first with [`SceneNavigationError::AuthoredNavGroup`].
pub(crate) fn resolve(
    scene: &SceneGraph,
    name: &str,
) -> Result<NavGroupElement, SceneNavigationError> {
    validate_descriptors(scene)?;
    if !NavGroupElement::valid_name(name) {
        return Err(SceneNavigationError::UnknownNavGroup);
    }
    for (node, group) in scene.components::<NavGroupElement>() {
        if group.name == name {
            let active = scene
                .active_in_hierarchy(node)
                .map_err(PhysicsError::from)?;
            return if active {
                Ok(group.clone())
            } else {
                Err(SceneNavigationError::UnknownNavGroup)
            };
        }
    }
    Err(SceneNavigationError::UnknownNavGroup)
}
