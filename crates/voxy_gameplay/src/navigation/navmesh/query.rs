//! Unity NavMesh-style read-only spatial queries for [`SceneNavMesh`].
//!
//! The polygon geometry queries use the same allow-list mask as pathfinding:
//! polygons whose centroid lies inside an active navigation obstacle and
//! polygons excluded by an `area_filter` are unmasked. Default (`_filtered`-less)
//! queries allow every active, obstacle-unblocked polygon. Bounds only clip the
//! built geometry: geometric queries may start/end outside active bounds, while
//! `path_status` rejects out-of-bounds and obstacle-blocked endpoints exactly
//! like `find_path`. Off-mesh links never affect `sample_position`, `raycast`
//! or `find_closest_edge`; `path_status` uses them exactly like `find_path`.
use super::SceneNavMesh;
use voxy_navigation::navmesh::NavMesh;
use voxy_navigation::query::{
    NavClosestEdge, NavPathQuery, NavPathStatus, NavRaycastHit, NavSample,
};

fn invalid_path_query() -> NavPathQuery {
    NavPathQuery {
        status: NavPathStatus::Invalid,
        waypoints: Vec::new(),
        expanded: 0,
    }
}

impl SceneNavMesh {
    /// Nearest point on an active, unmasked polygon within `max_distance`
    /// (3D Euclidean), plus the polygon's upward-oriented surface normal.
    ///
    /// All default-allowed polygons (active, not obstacle-blocked) are tested:
    /// the polygon plane projection is used when it lies inside the convex
    /// outline, otherwise the closest boundary point. The smallest 3D distance
    /// wins; ties keep the lowest active-polygon index. `normal` is the
    /// polygon's winding normal flipped to point upward when its Y component is
    /// negative, so horizontal floors report `[0, 1, 0]`. Non-finite input or a
    /// negative/non-finite `max_distance` returns `None`. Obstacle volumes only
    /// mask whole polygons (centroid rule, same as `find_path`); points inside
    /// an obstacle volume of an otherwise allowed polygon are not filtered by
    /// this geometric query.
    #[must_use]
    pub fn sample_position(&self, point: [f32; 3], max_distance: f32) -> Option<NavSample> {
        self.sample_position_filtered(point, max_distance, None)
    }

    /// [`Self::sample_position`] restricted to an area allow-list with the
    /// same semantics as [`Self::find_path_filtered`]: `None`/empty allows all
    /// polygons, otherwise only polygons assigned to a listed active area are
    /// eligible (default-area and other-area polygons are unmasked).
    #[must_use]
    pub fn sample_position_filtered(
        &self,
        point: [f32; 3],
        max_distance: f32,
        area_filter: Option<&[String]>,
    ) -> Option<NavSample> {
        let allowed = self.allowed_mask(area_filter);
        self.mesh
            .sample_position(point, max_distance, Some(&allowed))
    }

    /// Projects `point` vertically onto the baked mesh surface.
    ///
    /// Shared baked-endpoint snap contract for runtime route planning and
    /// baked `NavLinkElement` endpoint resolution. The X/Z position must stay
    /// over an allowed walkable polygon (at most `1e-3` world units of
    /// horizontal drift after the vertical projection); only the sampled floor
    /// elevation is substituted. The search is bounded by one effective agent
    /// height ([`super::NavMeshBakeMetadata::agent_height`]); authored meshes
    /// have no bake metadata and always return `None`.
    ///
    /// The second sample at the found elevation removes the horizontal drift
    /// [`Self::sample_position_filtered`] can have on tilted ramp polygons.
    #[must_use]
    pub(crate) fn snap_baked_endpoint(
        &self,
        point: [f32; 3],
        area_filter: Option<&[String]>,
    ) -> Option<[f32; 3]> {
        let max_distance = self.bake_metadata()?.agent_height;
        let allowed = self.allowed_mask(area_filter);
        snap_baked_point(&self.mesh, point, max_distance, Some(&allowed))
    }

    /// Straight walkability raycast across the allowed polygon corridor.
    ///
    /// Each allowed polygon contributes the segment parameter interval that
    /// lies on its plane (within `1e-3` world units) and inside its convex
    /// outline; the union of those intervals must cover the whole segment
    /// (gaps up to `1e-3` world units, including a start just outside
    /// coverage, are treated as continuous shared-edge tolerance). The first
    /// uncovered parameter is the obstruction: `point` is on the query segment,
    /// `distance` is its 3D distance from `from`, and `normal` is the outward
    /// edge normal of the polygon whose coverage ends there (the upward surface
    /// normal when the segment leaves the polygon plane instead of crossing an
    /// edge). A start farther than the tolerance from allowed coverage is
    /// obstructed at `from` with zero normal and zero distance; a fully covered
    /// segment returns `hit = false`, `point = to`, zero normal and the full
    /// segment length.
    ///
    /// The test is geometric coverage by allowed polygons, not a portal-graph
    /// walk: shared-edge neighbours and overlapping coverage both count as
    /// continuous, while off-mesh links are ignored. Non-finite endpoints are
    /// reported as obstructed at `from` (or the origin when `from` is
    /// non-finite).
    #[must_use]
    pub fn raycast(&self, from: [f32; 3], to: [f32; 3]) -> NavRaycastHit {
        self.raycast_filtered(from, to, None)
    }

    /// [`Self::raycast`] restricted to an area allow-list with the same
    /// semantics as [`Self::find_path_filtered`]. Polygons excluded by the
    /// filter (and obstacle-blocked polygons) do not cover the segment, so
    /// their boundary is reported as the obstruction.
    #[must_use]
    pub fn raycast_filtered(
        &self,
        from: [f32; 3],
        to: [f32; 3],
        area_filter: Option<&[String]>,
    ) -> NavRaycastHit {
        let allowed = self.allowed_mask(area_filter);
        self.mesh.raycast(from, to, Some(&allowed))
    }

    /// Nearest boundary edge of the allowed polygon region within
    /// `max_distance` (3D Euclidean), with its outward unit edge normal.
    ///
    /// An edge is a boundary when no other allowed polygon shares it; edges
    /// shared with a filtered-out or obstacle-blocked polygon and outer mesh
    /// edges count. All boundary edges are tested; the closest point on the
    /// edge wins and ties keep the lowest active-polygon index then lowest edge
    /// index in winding order. `normal` points away from the polygon interior
    /// (horizontal for horizontal floors) and `distance` is the 3D distance
    /// from `point`. The query point may be inside, outside or on a polygon;
    /// non-finite input or a negative/non-finite `max_distance` returns `None`.
    #[must_use]
    pub fn find_closest_edge(&self, point: [f32; 3], max_distance: f32) -> Option<NavClosestEdge> {
        self.find_closest_edge_filtered(point, max_distance, None)
    }

    /// [`Self::find_closest_edge`] restricted to an area allow-list with the
    /// same semantics as [`Self::find_path_filtered`]. Edges shared with a
    /// polygon excluded by the filter become boundary edges.
    #[must_use]
    pub fn find_closest_edge_filtered(
        &self,
        point: [f32; 3],
        max_distance: f32,
        area_filter: Option<&[String]>,
    ) -> Option<NavClosestEdge> {
        let allowed = self.allowed_mask(area_filter);
        self.mesh
            .find_closest_edge(point, max_distance, Some(&allowed))
    }

    /// Bounded path status with deterministic partial paths over the polygon
    /// portal graph, using the active area costs like [`Self::find_path`].
    ///
    /// * `Complete`: a full route was found within the budget; waypoints are
    ///   `start`, every crossed portal/link midpoint and `goal`, identical to
    ///   [`Self::find_path`] for the same input. `expanded` counts popped
    ///   non-goal polygons.
    /// * `Partial`: the start is valid but the goal was not reached (area
    ///   filter gap, obstacle-blocked polygon, disconnected mesh or budget
    ///   exhausted). Waypoints end at the closest point of the reachable
    ///   polygon nearest the goal (3D point-to-polygon distance; ties prefer
    ///   lower path cost then lower polygon index). With a zero budget the path
    ///   ends at the closest point on the start polygon and `expanded == 0`.
    /// * `Invalid`: non-finite endpoint, endpoint outside active bounds or
    ///   inside an active obstacle volume, endpoint outside every allowed
    ///   polygon, or an excluded start/goal polygon. Waypoints are empty.
    ///
    /// `max_expanded` is capped at [`Self::MAX_EXPANDED`] (`4096`). Obstacle
    /// endpoint rejection, bounds rejection and the obstacle/area allow-list
    /// mask follow [`Self::find_path`] exactly. Off-mesh links are relaxed as
    /// in `find_path`; a partial endpoint is always a point on a polygon.
    #[must_use]
    pub fn path_status(
        &self,
        start: [f32; 3],
        goal: [f32; 3],
        max_expanded: usize,
    ) -> NavPathQuery {
        self.path_status_filtered(start, goal, max_expanded, None)
    }

    /// [`Self::path_status`] restricted to an area allow-list with the same
    /// semantics as [`Self::find_path_filtered`].
    #[must_use]
    pub fn path_status_filtered(
        &self,
        start: [f32; 3],
        goal: [f32; 3],
        max_expanded: usize,
        area_filter: Option<&[String]>,
    ) -> NavPathQuery {
        let finite = |point: [f32; 3]| point.iter().all(|value| value.is_finite());
        if !finite(start)
            || !finite(goal)
            || self
                .bounds
                .is_some_and(|bounds| !bounds.contains(start) || !bounds.contains(goal))
            || super::super::obstacle::blocks_point(&self.obstacles, start)
            || super::super::obstacle::blocks_point(&self.obstacles, goal)
        {
            return invalid_path_query();
        }
        let allowed = self.allowed_mask(area_filter);
        self.mesh.path_status_with_costs(
            start,
            goal,
            max_expanded.min(Self::MAX_EXPANDED),
            &self.polygon_costs,
            Some(&allowed),
        )
    }
}

/// Shared two-sample vertical snap used by baked route endpoints and links.
///
/// The point's X/Z must stay over a polygon in `allowed` (at most `1e-3`
/// world units of horizontal drift after the floor projection); only the
/// sampled floor elevation is substituted. The search is bounded by
/// `max_distance` (one effective agent height). The second sample at the
/// found elevation removes the horizontal drift `sample_position` can have on
/// tilted ramp polygons.
pub(crate) fn snap_baked_point(
    mesh: &NavMesh,
    point: [f32; 3],
    max_distance: f32,
    allowed: Option<&[bool]>,
) -> Option<[f32; 3]> {
    if !point.iter().all(|value| value.is_finite()) || !max_distance.is_finite() {
        return None;
    }
    let first = mesh.sample_position(point, max_distance, allowed)?;
    let second = mesh.sample_position(
        [point[0], first.position[1] as f32, point[2]],
        max_distance,
        allowed,
    )?;
    let horizontal = (second.position[0] - f64::from(point[0])).abs() <= 1e-3
        && (second.position[2] - f64::from(point[2])).abs() <= 1e-3;
    horizontal.then_some([point[0], second.position[1] as f32, point[2]])
}

#[cfg(test)]
mod tests;
