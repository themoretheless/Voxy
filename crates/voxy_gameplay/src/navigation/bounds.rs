//! Stride-style navigation bounding boxes.
//!
//! A [`NavBoundsElement`] authors a world-space axis-aligned box on a scene node.
//! Active bounds constrain polygon navmesh geometry (convex clipping), polygon
//! queries/destinations/links and sampled heightfield cell/endpoint footprints.
//! Inactive bounds are validated but ignored. At most one active bounds component
//! is allowed per scene; multiple active bounds are rejected as conflicting.
use super::SceneNavigationError;
use crate::PhysicsError;
use voxy_navigation::navmesh::{MAX_BOUNDS_COORDINATE, NavBounds};
use voxy_scene::SceneGraph;

/// Scene-authored world-space axis-aligned navigation bounds.
///
/// `min` and `max` are authored directly in world space (the owner node's
/// transform is not applied, matching the other navigation descriptors). Both
/// corners must be finite and within `+-1e6`; every axis must satisfy
/// `min < max`. Only bounds on effectively active nodes constrain navigation.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NavBoundsElement {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl NavBoundsElement {
    /// Validates finite bounded corners with `min < max` on every axis.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.nav_bounds().is_some()
    }

    /// Returns the shared navigation bounds representation when valid.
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

    /// Inclusive world-space point containment (false for invalid bounds).
    #[must_use]
    pub fn contains(&self, point: [f32; 3]) -> bool {
        self.nav_bounds()
            .is_some_and(|bounds| bounds.contains(point))
    }

    /// Inclusive X/Z containment for heightfield grid cells and route endpoints.
    #[must_use]
    pub fn contains_xz(&self, x: f64, z: f64) -> bool {
        self.nav_bounds()
            .is_some_and(|bounds| bounds.contains_xz(x, z))
    }

    /// Clips a convex planar polygon to these bounds, returning `None` when the
    /// intersection is degenerate/empty or the clipped result exceeds polygon
    /// vertex capacity. Invalid bounds return `None`.
    #[must_use]
    pub fn clip_polygon(&self, vertices: &[[f32; 3]]) -> Option<Vec<[f32; 3]>> {
        self.nav_bounds()
            .and_then(|bounds| bounds.clip_polygon(vertices).ok().flatten())
    }
}

/// Validates every authored bounds descriptor (including inactive nodes) and
/// enforces the at-most-one-active-bounds policy.
pub(crate) fn validate_descriptors(scene: &SceneGraph) -> Result<(), SceneNavigationError> {
    let mut active = 0_usize;
    for (node, bounds) in scene.components::<NavBoundsElement>() {
        if !bounds.valid() {
            return Err(SceneNavigationError::AuthoredNavBounds);
        }
        if scene
            .active_in_hierarchy(node)
            .map_err(PhysicsError::from)?
        {
            active = active.saturating_add(1);
            if active > 1 {
                return Err(SceneNavigationError::ConflictingNavBounds);
            }
        }
    }
    Ok(())
}

/// Returns the single active world-space bounds, validating the whole scene first.
pub(crate) fn active(scene: &SceneGraph) -> Result<Option<NavBounds>, SceneNavigationError> {
    validate_descriptors(scene)?;
    for (node, bounds) in scene.components::<NavBoundsElement>() {
        if scene
            .active_in_hierarchy(node)
            .map_err(PhysicsError::from)?
        {
            return bounds
                .nav_bounds()
                .map(Some)
                .ok_or(SceneNavigationError::AuthoredNavBounds);
        }
    }
    Ok(None)
}

/// Clips polygon vertices to active bounds, mapping geometry failures to
/// [`SceneNavigationError::ClippedNavMeshPolygon`].
pub(crate) fn clip_polygon(
    vertices: &[[f32; 3]],
    bounds: &NavBounds,
) -> Result<Option<Vec<[f32; 3]>>, SceneNavigationError> {
    bounds
        .clip_polygon(vertices)
        .map_err(|_| SceneNavigationError::ClippedNavMeshPolygon)
}
