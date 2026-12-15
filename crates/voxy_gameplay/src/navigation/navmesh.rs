//! Scene-authored convex polygon navigation mesh: durable components and runtime planner.
//!
//! Polygon vertices, link midpoints and destinations are authored in world space.
//! Polygon nodes and link endpoints are identified by durable `ObjectId` values;
//! hosts translate those identities to runtime [`NodeId`] handles when building.
use super::SceneNavigationError;
use std::collections::{BTreeMap, BTreeSet};
use voxy_navigation::navmesh::{NavMesh, NavMeshLink, NavPath, NavPolygon};
use voxy_scene::{NodeId, ObjectId, SceneGraph};

/// Shared coordinate bound with the route and character solver (`+-1e6`).
const MAX_COORDINATE: f32 = 1_000_000.0;

/// Authored world-space convex planar navigation polygon on a scene node.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NavPolygonElement {
    /// Convex, coplanar vertices in consistent winding order (3..=16).
    pub vertices: Vec<[f32; 3]>,
}

impl NavPolygonElement {
    /// Validates vertex count, finite coordinate bounds, convexity, planarity and winding.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.vertices.iter().all(|vertex| bounded(*vertex))
            && NavPolygon::new(self.vertices.clone()).is_ok()
    }
}

/// Authored off-mesh link between two scene navigation polygon nodes.
///
/// `from` and `to` are durable `ObjectId`s of nodes carrying [`NavPolygonElement`];
/// hosts resolve them when building [`SceneNavMesh`].
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NavMeshLinkElement {
    pub from: ObjectId,
    pub to: ObjectId,
    pub midpoint: [f32; 3],
    pub cost: f32,
    #[serde(default)]
    pub bidirectional: bool,
}

impl NavMeshLinkElement {
    /// Validates distinct non-empty endpoints, finite coordinate bounds and link cost.
    #[must_use]
    pub fn valid(&self) -> bool {
        !self.from.0.is_empty()
            && !self.to.0.is_empty()
            && self.from != self.to
            && bounded(self.midpoint)
            && self.cost.is_finite()
            && (0.0..=MAX_COORDINATE).contains(&self.cost)
    }
}

/// Authored goal for a `CharacterBody` owner routed over the scene polygon mesh.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NpcNavMeshDestination {
    /// World-space goal inside an active navigation polygon.
    pub goal: [f32; 3],
}

impl NpcNavMeshDestination {
    /// Validates finite coordinates within the solver range.
    #[must_use]
    pub fn valid(&self) -> bool {
        bounded(self.goal)
    }
}

/// Runtime polygon navigation mesh built from the active scene components.
///
/// Active polygons are collected in deterministic scene slot order; inactive
/// nodes are excluded. Active link endpoint identities are resolved through the
/// host-supplied closure, and every endpoint must reference an active polygon
/// node. Building validates all descriptors and links before publishing a mesh.
#[derive(Debug)]
pub struct SceneNavMesh {
    mesh: NavMesh,
    polygon_count: usize,
    link_count: usize,
}

impl SceneNavMesh {
    /// Maximum active convex polygons accepted in one scene mesh.
    ///
    /// This bounds construction, A* scratch and path waypoints below
    /// `NpcRoute::MAX_WAYPOINTS` (at most `MAX_POLYGONS + 1 = 257` points).
    pub const MAX_POLYGONS: usize = 256;
    /// Maximum A* pop expansions per query.
    ///
    /// The portal-midpoint heuristic is not guaranteed admissible for every
    /// polygon layout, so a node can be re-expanded after a cheaper route is
    /// found. Sixteen expansions per polygon bound pathological searches while
    /// remaining well above typical route sizes.
    pub const MAX_EXPANDED: usize = 4096;

    /// Builds and atomically publishes the mesh from active scene polygons.
    ///
    /// Links are also bounded by the core `NavMesh` capacity of four per active
    /// polygon; exceeding the polygon, link or geometry budget publishes nothing.
    /// # Errors
    /// Rejects invalid descriptors, missing/inactive/duplicate link targets,
    /// malformed polygons and capacity exhaustion.
    pub fn build(
        scene: &SceneGraph,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
    ) -> Result<Self, SceneNavigationError> {
        validate_descriptors(scene)?;
        let mut polygon_index = BTreeMap::new();
        let mut polygons = Vec::new();
        for (node, polygon) in scene.active_components::<NavPolygonElement>() {
            polygon_index.insert(node, polygons.len());
            polygons.push(NavPolygon {
                vertices: polygon.vertices.clone(),
            });
        }
        let mut seen_pairs = BTreeSet::new();
        let mut resolved_links = Vec::new();
        for (_, link) in scene.active_components::<NavMeshLinkElement>() {
            let from = resolve(&link.from).ok_or(SceneNavigationError::MissingNavMeshLinkTarget)?;
            let to = resolve(&link.to).ok_or(SceneNavigationError::MissingNavMeshLinkTarget)?;
            let from = polygon_index
                .get(&from)
                .copied()
                .ok_or_else(|| unresolved_target(scene, from))?;
            let to = polygon_index
                .get(&to)
                .copied()
                .ok_or_else(|| unresolved_target(scene, to))?;
            if from == to {
                return Err(SceneNavigationError::AuthoredNavMeshLink);
            }
            if !seen_pairs.insert((from.min(to), from.max(to))) {
                return Err(SceneNavigationError::DuplicateNavMeshLink);
            }
            resolved_links.push((from, to, link));
        }
        let mut mesh = NavMesh::new(polygons, Self::MAX_POLYGONS)?;
        for (from, to, link) in resolved_links {
            mesh.add_link(NavMeshLink {
                from,
                to,
                midpoint: link.midpoint,
                cost: link.cost,
                bidirectional: link.bidirectional,
            })?;
        }
        Ok(Self {
            polygon_count: mesh.polygon_count(),
            link_count: mesh.link_count(),
            mesh,
        })
    }

    /// Number of active polygons in the published mesh.
    #[must_use]
    pub fn polygon_count(&self) -> usize {
        self.polygon_count
    }

    /// Number of resolved explicit links in the published mesh.
    #[must_use]
    pub fn link_count(&self) -> usize {
        self.link_count
    }

    /// Finds a path of world-space waypoints between two mesh points.
    ///
    /// `max_expanded` is capped at [`Self::MAX_EXPANDED`]. Returned points are
    /// the requested endpoints plus each crossed portal or link midpoint.
    /// # Errors
    /// Rejects nonfinite/outside endpoints, unreachable goals and budget exhaustion.
    pub fn find_path(
        &self,
        start: [f32; 3],
        goal: [f32; 3],
        max_expanded: usize,
    ) -> Result<NavPath, voxy_navigation::NavigationError> {
        self.mesh
            .find_path(start, goal, max_expanded.min(Self::MAX_EXPANDED))
    }

    /// Finds world-space waypoints including both endpoints.
    /// # Errors
    /// Same as [`Self::find_path`].
    pub fn waypoints(
        &self,
        start: [f32; 3],
        goal: [f32; 3],
        max_expanded: usize,
    ) -> Result<Vec<[f64; 3]>, voxy_navigation::NavigationError> {
        Ok(self
            .find_path(start, goal, max_expanded)?
            .points
            .into_iter()
            .map(|point| point.map(f64::from))
            .collect())
    }
}

/// Validates every authored navmesh descriptor, including inactive nodes.
pub(super) fn validate_descriptors(scene: &SceneGraph) -> Result<(), SceneNavigationError> {
    if scene
        .components::<NavPolygonElement>()
        .any(|(_, polygon)| !polygon.valid())
    {
        return Err(SceneNavigationError::AuthoredPolygon);
    }
    if scene
        .components::<NavMeshLinkElement>()
        .any(|(_, link)| !link.valid())
    {
        return Err(SceneNavigationError::AuthoredNavMeshLink);
    }
    if scene
        .components::<NpcNavMeshDestination>()
        .any(|(_, destination)| !destination.valid())
    {
        return Err(SceneNavigationError::AuthoredNavMeshDestination);
    }
    if scene
        .components::<NpcNavMeshDestination>()
        .any(|(owner, _)| {
            scene
                .component::<super::NpcDestination>(owner)
                .ok()
                .flatten()
                .is_some()
        })
    {
        return Err(SceneNavigationError::ConflictingNavigationDestinations);
    }
    Ok(())
}

fn unresolved_target(scene: &SceneGraph, node: NodeId) -> SceneNavigationError {
    if scene
        .component::<NavPolygonElement>(node)
        .ok()
        .flatten()
        .is_some()
    {
        SceneNavigationError::InactiveNavMeshLinkTarget
    } else {
        SceneNavigationError::MissingNavMeshLinkTarget
    }
}

fn bounded(point: [f32; 3]) -> bool {
    point
        .iter()
        .all(|value| value.is_finite() && value.abs() <= MAX_COORDINATE)
}

#[cfg(test)]
mod tests;
