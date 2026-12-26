//! Scene-authored convex polygon navigation mesh: durable components and runtime planner.
//!
//! Polygon vertices, link midpoints and destinations are authored in world space.
//! Polygon nodes and link endpoints are identified by durable `ObjectId` values;
//! hosts translate those identities to runtime [`NodeId`] handles when building.
//! The same polygon graph can also be auto-baked from the sampled walkable grid
//! by [`SceneNavMesh::bake`]; see the `bake` submodule for its geometry rules
//! and limitations. Baking also resolves active world-space
//! [`NavLinkElement`](super::NavLinkElement) links against the baked polygons
//! as off-mesh connections; authored [`NavMeshLinkElement`] links remain
//! authored-mesh only and are ignored by the bake.
use super::area;
use super::{SceneNavigationError, bounds};
use std::collections::{BTreeMap, BTreeSet};
use voxy_navigation::navmesh::{NavBounds, NavMesh, NavMeshLink, NavPath, NavPolygon};
use voxy_scene::{NodeId, ObjectId, SceneGraph};

mod bake;
pub(super) mod bake_element;
pub use bake::{NavMeshBakeMetadata, NavMeshBakeSettings};
pub use bake_element::NavMeshBakeElement;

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
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NpcNavMeshDestination {
    /// World-space goal inside an active navigation polygon.
    pub goal: [f32; 3],
    /// Optional allow-list of active [`NavAreaElement`](super::NavAreaElement)
    /// names. Absent/empty allows every area (legacy behavior); a non-empty
    /// list allows only polygons assigned to a listed area and rejects a goal
    /// inside an excluded polygon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area_filter: Option<Vec<String>>,
    /// Optional per-query overrides for active
    /// [`NavAreaElement`](super::NavAreaElement) cost multipliers keyed by area
    /// name. Values are finite and within `MIN_NAV_AREA_COST..=MAX_NAV_AREA_COST`;
    /// every key must name an active area. Absent or empty keeps the authored
    /// area costs and is omitted from serialization (legacy encoding).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cost_overrides: BTreeMap<String, f32>,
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
///
/// When the scene has an active [`NavBoundsElement`](super::NavBoundsElement),
/// active convex polygons are clipped to its world-space AABB (polygons outside
/// or degenerate after clipping are omitted), links must reference kept polygons
/// and have midpoints inside bounds, active navmesh destinations must be inside
/// bounds, and queries reject endpoints outside bounds.
///
/// Each active polygon is assigned to the most specific active
/// [`NavAreaElement`](super::NavAreaElement) whose box contains its centroid
/// (smallest volume, then lowest cost, then name); unassigned polygons use the
/// default area cost `1.0`. Path cost multiplies every shared-edge portal and
/// off-mesh link traversal by the destination polygon's area cost; a link's
/// midpoint is only a waypoint and does not determine area assignment.
#[derive(Debug)]
pub struct SceneNavMesh {
    mesh: NavMesh,
    polygon_count: usize,
    link_count: usize,
    bounds: Option<NavBounds>,
    polygon_areas: Vec<Option<String>>,
    polygon_costs: Vec<f32>,
    polygon_blocked: Vec<bool>,
    obstacles: Vec<super::obstacle::ActiveObstacle>,
    bake: Option<NavMeshBakeMetadata>,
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
        let active_bounds = bounds::active(scene)?;
        let active_areas = area::active_sorted(scene)?;
        let active_obstacles = super::obstacle::active_sorted(scene)?;
        if let Some(active) = &active_bounds {
            for (_, destination) in scene.active_components::<NpcNavMeshDestination>() {
                if !active.contains(destination.goal) {
                    return Err(SceneNavigationError::OutOfBoundsNavDestination);
                }
            }
        }
        let mut polygon_index = BTreeMap::new();
        let mut clipped_out = BTreeSet::new();
        let mut polygons = Vec::new();
        let mut polygon_areas = Vec::new();
        let mut polygon_costs = Vec::new();
        let mut polygon_blocked = Vec::new();
        for (node, polygon) in scene.active_components::<NavPolygonElement>() {
            let vertices = if let Some(active) = &active_bounds {
                match bounds::clip_polygon(&polygon.vertices, active)? {
                    Some(vertices) => vertices,
                    None => {
                        clipped_out.insert(node);
                        continue;
                    }
                }
            } else {
                polygon.vertices.clone()
            };
            polygon_index.insert(node, polygons.len());
            let centroid = polygon_centroid(&vertices);
            let assigned = area::containing(&active_areas, centroid);
            polygon_areas.push(assigned.map(|area| area.name.clone()));
            polygon_costs.push(assigned.map_or(1.0, |area| area.cost));
            polygon_blocked.push(super::obstacle::blocks_point(&active_obstacles, centroid));
            polygons.push(NavPolygon { vertices });
        }
        let mut seen_pairs = BTreeSet::new();
        let mut resolved_links = Vec::new();
        for (_, link) in scene.active_components::<NavMeshLinkElement>() {
            let from = resolve(&link.from).ok_or(SceneNavigationError::MissingNavMeshLinkTarget)?;
            let to = resolve(&link.to).ok_or(SceneNavigationError::MissingNavMeshLinkTarget)?;
            let resolve_polygon = |node: NodeId| {
                polygon_index.get(&node).copied().ok_or_else(|| {
                    if clipped_out.contains(&node) {
                        SceneNavigationError::OutOfBoundsNavMeshLinkTarget
                    } else {
                        unresolved_target(scene, node)
                    }
                })
            };
            let from = resolve_polygon(from)?;
            let to = resolve_polygon(to)?;
            if from == to {
                return Err(SceneNavigationError::AuthoredNavMeshLink);
            }
            if !seen_pairs.insert((from.min(to), from.max(to))) {
                return Err(SceneNavigationError::DuplicateNavMeshLink);
            }
            if active_bounds
                .as_ref()
                .is_some_and(|active| !active.contains(link.midpoint))
            {
                return Err(SceneNavigationError::OutOfBoundsNavMeshLinkMidpoint);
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
        for (_, destination) in scene.active_components::<NpcNavMeshDestination>() {
            let filter = area::AreaFilter::resolve(scene, destination.area_filter.as_deref())?;
            if let Some(index) = mesh.polygon_at(destination.goal)
                && !filter.allows(polygon_areas[index].as_deref())
            {
                return Err(SceneNavigationError::ExcludedNavDestination);
            }
        }
        Ok(Self {
            polygon_count: mesh.polygon_count(),
            link_count: mesh.link_count(),
            mesh,
            bounds: active_bounds,
            polygon_areas,
            polygon_costs,
            polygon_blocked,
            obstacles: active_obstacles,
            bake: None,
        })
    }

    /// Number of active polygons in the published mesh.
    #[must_use]
    pub fn polygon_count(&self) -> usize {
        self.polygon_count
    }

    /// World-space vertices of published polygon `index`, if in range.
    ///
    /// The order matches [`Self::polygon_area`] and [`Self::polygon_cost`], and
    /// the vertices are the final (bounds-clipped or baked) polygon geometry
    /// stored in the core navmesh. Intended for debug overlays and inspection.
    #[must_use]
    pub fn polygon_vertices(&self, index: usize) -> Option<&[[f32; 3]]> {
        self.mesh.polygon_vertices(index)
    }

    /// Number of resolved explicit links in the published mesh.
    #[must_use]
    pub fn link_count(&self) -> usize {
        self.link_count
    }

    /// Whether this mesh was produced by [`Self::bake`] from sampled walkable
    /// cells instead of authored polygon components.
    #[must_use]
    pub fn is_baked(&self) -> bool {
        self.bake.is_some()
    }

    /// Resolved settings and geometry summary of an auto-baked mesh, or `None`
    /// for an authored mesh built by [`Self::build`].
    #[must_use]
    pub fn bake_metadata(&self) -> Option<&NavMeshBakeMetadata> {
        self.bake.as_ref()
    }

    /// Active world-space bounds constraining this mesh, if authored.
    #[must_use]
    pub fn bounds(&self) -> Option<NavBounds> {
        self.bounds
    }

    /// Active area name assigned to polygon `index` in active-polygon order;
    /// `None` for the default area or an out-of-range index.
    #[must_use]
    pub fn polygon_area(&self, index: usize) -> Option<&str> {
        self.polygon_areas.get(index).and_then(Option::as_deref)
    }

    /// Area cost multiplier assigned to polygon `index` (`1.0` for the default
    /// area or an out-of-range index).
    #[must_use]
    pub fn polygon_cost(&self, index: usize) -> f32 {
        self.polygon_costs.get(index).copied().unwrap_or(1.0)
    }

    /// Finds a path of world-space waypoints between two mesh points.
    ///
    /// `max_expanded` is capped at [`Self::MAX_EXPANDED`]. Returned points are
    /// the requested endpoints plus each crossed portal or link midpoint.
    /// Polygons whose centroid lies in an active
    /// [`NavObstacleElement`](super::NavObstacleElement) volume are never
    /// traversed, and start/goal points inside an active obstacle volume are
    /// rejected with [`voxy_navigation::NavigationError::BlockedEndpoint`].
    /// # Errors
    /// Rejects nonfinite/outside endpoints, unreachable goals and budget exhaustion.
    pub fn find_path(
        &self,
        start: [f32; 3],
        goal: [f32; 3],
        max_expanded: usize,
    ) -> Result<NavPath, voxy_navigation::NavigationError> {
        self.query_path(start, goal, max_expanded, None, &self.polygon_costs)
    }

    /// Finds a path restricted to the destination's area allow-list.
    ///
    /// `area_filter` follows the destination semantics: `None`/empty allows all
    /// polygons, otherwise only polygons assigned to a listed area are
    /// traversable. Costs are the same active-area multipliers as
    /// [`Self::find_path`]. An excluded start or goal polygon is rejected with
    /// [`voxy_navigation::NavigationError::BlockedEndpoint`].
    /// # Errors
    /// Same as [`Self::find_path`].
    pub fn find_path_filtered(
        &self,
        start: [f32; 3],
        goal: [f32; 3],
        max_expanded: usize,
        area_filter: Option<&[String]>,
    ) -> Result<NavPath, voxy_navigation::NavigationError> {
        self.query_path(start, goal, max_expanded, area_filter, &self.polygon_costs)
    }

    /// Finds a path restricted to an area allow-list with per-query area cost
    /// overrides.
    ///
    /// `cost_overrides` maps area names to finite positive multipliers that
    /// replace the authored area cost for this query only. A shared-edge
    /// portal or off-mesh link is multiplied by the destination polygon's
    /// effective cost (override when present, authored cost otherwise). Names
    /// that no polygon is assigned to are ignored here; scene-level authoring
    /// validation rejects unknown or inactive area names. Any non-default cost
    /// or exclusion uses the core costed search (Dijkstra ordering), whose zero
    /// heuristic remains admissible; legacy queries with every cost `1.0` and
    /// no exclusions are bit-identical to [`Self::find_path`].
    /// # Errors
    /// Rejects nonfinite/outside/obstacle-blocked endpoints, invalid override
    /// multipliers, unreachable goals and budget exhaustion.
    pub fn find_path_with_overrides(
        &self,
        start: [f32; 3],
        goal: [f32; 3],
        max_expanded: usize,
        area_filter: Option<&[String]>,
        cost_overrides: &BTreeMap<String, f32>,
    ) -> Result<NavPath, voxy_navigation::NavigationError> {
        let costs = self.query_costs(cost_overrides)?;
        self.query_path(start, goal, max_expanded, area_filter, &costs)
    }

    fn query_costs(
        &self,
        cost_overrides: &BTreeMap<String, f32>,
    ) -> Result<Vec<f32>, voxy_navigation::NavigationError> {
        if cost_overrides.is_empty() {
            return Ok(self.polygon_costs.clone());
        }
        let mut costs = self.polygon_costs.clone();
        for (index, area) in self.polygon_areas.iter().enumerate() {
            if let Some(name) = area.as_deref()
                && let Some(cost) = cost_overrides.get(name)
            {
                if !cost.is_finite() || *cost <= 0.0 {
                    return Err(voxy_navigation::NavigationError::InvalidCell);
                }
                costs[index] = *cost;
            }
        }
        Ok(costs)
    }

    fn query_path(
        &self,
        start: [f32; 3],
        goal: [f32; 3],
        max_expanded: usize,
        area_filter: Option<&[String]>,
        costs: &[f32],
    ) -> Result<NavPath, voxy_navigation::NavigationError> {
        let allowed = self.allowed_mask(area_filter);
        let finite = |point: [f32; 3]| point.iter().all(|value| value.is_finite());
        if finite(start)
            && finite(goal)
            && (self
                .bounds
                .is_some_and(|bounds| !bounds.contains(start) || !bounds.contains(goal))
                || super::obstacle::blocks_point(&self.obstacles, start)
                || super::obstacle::blocks_point(&self.obstacles, goal))
        {
            return Err(voxy_navigation::NavigationError::BlockedEndpoint);
        }
        self.mesh.find_path_with_costs(
            start,
            goal,
            max_expanded.min(Self::MAX_EXPANDED),
            costs,
            Some(&allowed),
        )
    }

    fn allowed_mask(&self, area_filter: Option<&[String]>) -> Vec<bool> {
        let names: Option<BTreeSet<&str>> = match area_filter {
            Some(names) if !names.is_empty() => Some(names.iter().map(String::as_str).collect()),
            _ => None,
        };
        self.polygon_areas
            .iter()
            .enumerate()
            .map(|(index, area)| {
                !self.polygon_blocked[index]
                    && names.as_ref().is_none_or(|names| {
                        area.as_deref().is_some_and(|name| names.contains(name))
                    })
            })
            .collect()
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

    /// Finds world-space waypoints including both endpoints, restricted to an
    /// optional area allow-list (see [`Self::find_path_filtered`]).
    /// # Errors
    /// Same as [`Self::find_path`].
    pub fn waypoints_filtered(
        &self,
        start: [f32; 3],
        goal: [f32; 3],
        max_expanded: usize,
        area_filter: Option<&[String]>,
    ) -> Result<Vec<[f64; 3]>, voxy_navigation::NavigationError> {
        Ok(self
            .find_path_filtered(start, goal, max_expanded, area_filter)?
            .points
            .into_iter()
            .map(|point| point.map(f64::from))
            .collect())
    }

    /// Finds world-space waypoints including both endpoints, restricted to an
    /// optional area allow-list and per-query area cost overrides (see
    /// [`Self::find_path_with_overrides`]).
    /// # Errors
    /// Same as [`Self::find_path_with_overrides`].
    pub fn waypoints_with_overrides(
        &self,
        start: [f32; 3],
        goal: [f32; 3],
        max_expanded: usize,
        area_filter: Option<&[String]>,
        cost_overrides: &BTreeMap<String, f32>,
    ) -> Result<Vec<[f64; 3]>, voxy_navigation::NavigationError> {
        Ok(self
            .find_path_with_overrides(start, goal, max_expanded, area_filter, cost_overrides)?
            .points
            .into_iter()
            .map(|point| point.map(f64::from))
            .collect())
    }
}

/// Validates every authored navmesh descriptor, including inactive nodes.
pub(super) fn validate_descriptors(scene: &SceneGraph) -> Result<(), SceneNavigationError> {
    super::validate_navigation_metadata(scene)?;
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

fn polygon_centroid(vertices: &[[f32; 3]]) -> [f32; 3] {
    let mut sum = [0.0_f64; 3];
    for vertex in vertices {
        for (axis, value) in vertex.iter().enumerate() {
            sum[axis] += f64::from(*value);
        }
    }
    let count = vertices.len() as f64;
    [0_usize, 1, 2].map(|axis| (sum[axis] / count) as f32)
}

#[cfg(test)]
mod obstacle_tests;
mod query;
#[cfg(test)]
mod tests;
