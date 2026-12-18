//! Sample a bounded single-floor navigation region from the scene's static collision geometry.
use crate::{
    BoxCollider, CharacterBody, KinematicBody, PhysicsError, RayQuery, SceneQueries,
    SupportQueryBudget,
};
use glam::{DVec2, DVec3};
use std::collections::{BTreeMap, HashSet};
use voxy_navigation::navmesh::NavBounds;
use voxy_navigation::{Cell, HeightfieldNavGrid, NavLink, NavigationError};
use voxy_scene::{NodeId, ObjectId, SceneGraph, SceneId};

mod agent;
mod area;
mod bounds;
mod dynamic;
mod follower_state;
pub(crate) mod follower_step;
mod group;
mod navmesh;
mod obstacle;
mod query;
mod velocity_avoidance;
#[allow(
    unused_imports,
    reason = "re-exported by voxy_gameplay for authoring and MCP schemas"
)]
pub use agent::{
    MAX_NAV_AGENT_ACCELERATION, MAX_NAV_AGENT_ANGULAR_SPEED, MAX_NAV_AGENT_AVOIDANCE_PRIORITY,
    MAX_NAV_AGENT_AVOIDANCE_RADIUS, MAX_NAV_AGENT_SPEED, MAX_NAV_AGENT_STOPPING_DISTANCE,
    MAX_NAV_AGENTS, MIN_NAV_AGENT_AVOIDANCE_RADIUS, MIN_NAV_AGENT_SPEED, NavAgentElement,
};
#[allow(
    unused_imports,
    reason = "re-exported by voxy_gameplay for authoring and MCP schemas"
)]
pub use area::{
    DEFAULT_NAV_AREA_COST, MAX_NAV_AREA_COST, MAX_NAV_AREAS, MIN_NAV_AREA_COST, NavAreaElement,
};
pub use bounds::NavBoundsElement;
pub use dynamic::{
    MAX_DYNAMIC_ROUTES, NavigationFingerprint, NavigationRefresh, NavigationRefreshState,
    NavigationRouteUpdate, NavigationRuntime, NavigationRuntimeError, NavigationRuntimeStatus,
};
pub use follower_step::step_navigation_followers;
#[allow(
    unused_imports,
    reason = "re-exported through voxy_gameplay for navigation descriptor constants"
)]
pub use group::{
    DEFAULT_NAV_GROUP_TILE_SIZE, DEFAULT_NAV_GROUP_VOXEL_SIZE, MAX_NAV_GROUP_CLIMB_HEIGHT,
    MAX_NAV_GROUP_HEIGHT, MAX_NAV_GROUP_JOB_WORKERS, MAX_NAV_GROUP_LEDGE_DROP_HEIGHT,
    MAX_NAV_GROUP_MAX_JUMP_ACROSS_DISTANCE, MAX_NAV_GROUP_NAME_LEN, MAX_NAV_GROUP_RADIUS,
    MAX_NAV_GROUP_REGION_AREA, MAX_NAV_GROUP_SLOPE_DEGREES, MAX_NAV_GROUP_TILE_SIZE,
    MAX_NAV_GROUP_VOXEL_SIZE, MAX_NAV_GROUPS, MIN_NAV_GROUP_HEIGHT,
    MIN_NAV_GROUP_LEDGE_DROP_HEIGHT, MIN_NAV_GROUP_MAX_JUMP_ACROSS_DISTANCE,
    MIN_NAV_GROUP_REGION_AREA, MIN_NAV_GROUP_SLOPE_DEGREES, MIN_NAV_GROUP_TILE_SIZE,
    MIN_NAV_GROUP_VOXEL_SIZE, NavGroupElement,
};
pub use navmesh::{NavMeshLinkElement, NavPolygonElement, NpcNavMeshDestination, SceneNavMesh};
pub use obstacle::{MAX_NAV_OBSTACLE_EXTENT, MAX_NAV_OBSTACLES, NavObstacleElement};
#[allow(
    unused_imports,
    reason = "re-exported by voxy_gameplay for authoring and MCP schemas"
)]
pub use velocity_avoidance::{
    DEFAULT_NAV_AGENT_AVOIDANCE_STRENGTH, DEFAULT_NAV_AGENT_AVOIDANCE_TIME_HORIZON,
    DEFAULT_NAV_AGENT_NEIGHBOR_DISTANCE, MAX_NAV_AGENT_AVOIDANCE_STRENGTH,
    MAX_NAV_AGENT_AVOIDANCE_TIME_HORIZON, MAX_NAV_AGENT_NEIGHBOR_DISTANCE,
    MIN_NAV_AGENT_AVOIDANCE_STRENGTH, MIN_NAV_AGENT_AVOIDANCE_TIME_HORIZON,
    MIN_NAV_AGENT_NEIGHBOR_DISTANCE, NavAvoidanceMode,
};
#[allow(
    unused_imports,
    reason = "re-exported by voxy_gameplay for navigation spatial query results"
)]
pub use voxy_navigation::query::{
    GridPathQuery, MAX_NAV_QUERY_EXPANSIONS, NavClosestEdge, NavPathQuery, NavPathStatus,
    NavRaycastHit, NavSample,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneNavigationSettings {
    /// Lower X/Z corner of the sampled rectangle.
    pub origin: DVec2,
    pub width: usize,
    pub depth: usize,
    pub cell_size: f32,
    /// Search for upward-facing floor surfaces between these world Y coordinates.
    pub floor_y: [f64; 2],
    pub max_step_height: f32,
    pub max_slope_tan: f32,
    pub min_clearance: f32,
}

/// Effective sampled-grid settings after resolving an optional navigation group.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ResolvedGridSettings {
    pub(crate) settings: SceneNavigationSettings,
    pub(crate) agent_radius: f32,
    pub(crate) area_filter: area::AreaFilter,
    pub(crate) cost_overrides: BTreeMap<String, f32>,
    /// Active group name resolved from `NpcDestination::group`, if any. Used
    /// both as a grid-cache key and to gate `NavLinkElement::agent_group`.
    pub(crate) agent_group: Option<String>,
    pub(crate) ledge_drop_height: f32,
    pub(crate) max_jump_across_distance: f32,
    pub(crate) min_region_area: f32,
}

fn agent_radius_cells(
    agent_radius: f32,
    settings: SceneNavigationSettings,
) -> Result<usize, SceneNavigationError> {
    if !agent_radius.is_finite() || agent_radius < 0.0 || !settings.cell_size.is_finite() {
        return Err(SceneNavigationError::Region);
    }
    if agent_radius == 0.0 {
        return Ok(0);
    }
    let cells = (f64::from(agent_radius) / f64::from(settings.cell_size)).ceil();
    if !cells.is_finite() || cells > settings.width.max(settings.depth) as f64 {
        return Err(SceneNavigationError::Region);
    }
    Ok(cells as usize)
}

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

fn validate_grid_link_descriptors(scene: &SceneGraph) -> Result<(), SceneNavigationError> {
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

/// Validates scene-wide navigation metadata: [`NavGroupElement`] descriptors,
/// [`NavAreaElement`] descriptors, [`NavBoundsElement`] descriptors,
/// [`NavObstacleElement`] descriptors, [`NavAgentElement`] descriptors, the
/// single-active-bounds policy and every `NpcDestination::group`, destination
/// `area_filter` and per-query `cost_overrides` reference.
///
/// Navigation planning and dynamic refresh call this implicitly. Authoring
/// validators can call it directly to reject malformed groups/bounds/obstacles
/// even when a scene contains no polygon navmesh components. Descriptors are
/// validated on inactive nodes too; group references and cost override names
/// must resolve to active groups/areas. `NavLinkElement::area` and
/// `NavLinkElement::agent_group` must likewise name active areas/groups.
/// An effectively active
/// [`NavAgentElement`] must share its owner with a `CharacterBody` and an
/// `NpcDestination`, and at most [`MAX_NAV_AGENTS`] active agents are allowed.
/// # Errors
/// Rejects invalid/duplicate/over-limit groups, areas or active obstacles,
/// invalid or conflicting bounds, unknown or inactive group/area references,
/// malformed filters and invalid cost overrides, malformed agent descriptors,
/// over-limit active agents and active agents without a same-owner
/// `CharacterBody` + `NpcDestination`.
pub fn validate_navigation_metadata(scene: &SceneGraph) -> Result<(), SceneNavigationError> {
    area::validate_descriptors(scene)?;
    group::validate_descriptors(scene)?;
    bounds::validate_descriptors(scene)?;
    obstacle::validate_descriptors(scene)?;
    agent::validate_descriptors(scene)?;
    for (_, destination) in scene.components::<NpcDestination>() {
        if let Some(name) = &destination.group {
            let _ = group::resolve(scene, name)?;
        }
        let _ = area::AreaFilter::resolve(scene, destination.area_filter.as_deref())?;
        area::validate_cost_overrides(scene, &destination.cost_overrides)?;
    }
    for (_, destination) in scene.components::<NpcNavMeshDestination>() {
        let _ = area::AreaFilter::resolve(scene, destination.area_filter.as_deref())?;
        area::validate_cost_overrides(scene, &destination.cost_overrides)?;
    }
    validate_grid_link_descriptors(scene)?;
    Ok(())
}

fn link_pair(width: usize, from: Cell, to: Cell) -> (usize, usize) {
    let from = from.y * width + from.x;
    let to = to.y * width + to.x;
    (from.min(to), from.max(to))
}

#[derive(Debug, thiserror::Error)]
pub enum SceneNavigationError {
    #[error("invalid scene navigation region")]
    Region,
    #[error("invalid authored navigation link")]
    AuthoredLink,
    #[error("invalid authored navigation polygon")]
    AuthoredPolygon,
    #[error("invalid authored navigation mesh link")]
    AuthoredNavMeshLink,
    #[error("duplicate authored navigation mesh link")]
    DuplicateNavMeshLink,
    #[error("missing navigation mesh link target")]
    MissingNavMeshLinkTarget,
    #[error("inactive navigation mesh link target")]
    InactiveNavMeshLinkTarget,
    #[error("invalid authored navigation mesh destination")]
    AuthoredNavMeshDestination,
    #[error("invalid game.nav-group.v1 descriptor")]
    AuthoredNavGroup,
    #[error("unknown navigation group")]
    UnknownNavGroup,
    #[error("invalid game.nav-bounds.v1 descriptor")]
    AuthoredNavBounds,
    #[error("conflicting game.nav-bounds.v1 descriptors")]
    ConflictingNavBounds,
    #[error("invalid game.nav-area.v1 descriptor")]
    AuthoredNavArea,
    #[error("invalid navigation area filter")]
    AuthoredNavAreaFilter,
    #[error("unknown navigation area")]
    UnknownNavArea,
    #[error("invalid navigation cost override")]
    AuthoredNavCostOverride,
    #[error("invalid game.nav-obstacle.v1 descriptor")]
    AuthoredNavObstacle,
    #[error("invalid game.nav-agent.v1 descriptor")]
    AuthoredNavAgent,
    #[error("game.nav-agent.v1 requires CharacterBody and NpcDestination on the same active owner")]
    NavAgentOwner,
    #[error("navigation destination is inside an excluded navigation area")]
    ExcludedNavDestination,
    #[error("navigation polygon clipped by active bounds has unsupported geometry")]
    ClippedNavMeshPolygon,
    #[error("navigation mesh link target is outside active navigation bounds")]
    OutOfBoundsNavMeshLinkTarget,
    #[error("navigation mesh link midpoint is outside active navigation bounds")]
    OutOfBoundsNavMeshLinkMidpoint,
    #[error("navigation mesh destination is outside active navigation bounds")]
    OutOfBoundsNavDestination,
    #[error("conflicting authored NPC destinations")]
    ConflictingNavigationDestinations,
    #[error(transparent)]
    Navigation(#[from] NavigationError),
    #[error(transparent)]
    Physics(#[from] PhysicsError),
}

#[derive(Debug)]
pub struct SceneNavigationGrid {
    scene: SceneId,
    settings: SceneNavigationSettings,
    agent_radius: f32,
    agent_group: Option<String>,
    ledge_drop_height: f32,
    max_jump_across_distance: f32,
    min_region_area: f32,
    area_filter: area::AreaFilter,
    cost_overrides: BTreeMap<String, f32>,
    obstacles: Vec<obstacle::ActiveObstacle>,
    grid: HeightfieldNavGrid,
    link_pairs: HashSet<(usize, usize)>,
}

impl SceneNavigationGrid {
    /// Maximum sampled cells / waypoints for one bounded route region.
    pub const MAX_CELLS: usize = NpcRoute::MAX_WAYPOINTS;
    /// Maximum authored grid [`NavLinkElement`] connections applied to one grid.
    ///
    /// Kept below the 1024-cell/route ceiling so authored links stay a bounded
    /// slice of grid pathfinding and match the editor overlay's grid-link drawing
    /// cap. [`Self::add_authored_links`] clamps any caller-supplied capacity to
    /// this bound.
    pub const MAX_AUTHORED_LINKS: usize = 256;

    /// Samples the floor at each cell centre, then checks headroom against static boxes.
    /// Call again after changing geometry. The returned grid owns no scene objects.
    ///
    /// Active [`NavBoundsElement`] bounds constrain the sampled footprint in X/Z:
    /// cells whose centre lies outside the active bounds are baked blocked. Active
    /// [`NavObstacleElement`] descriptors carve every cell whose centre `XZ` lies
    /// inside their footprint and whose `Y` interval overlaps this region's
    /// `floor_y` band (before agent-radius inflation). Legacy scenes without
    /// active bounds or obstacles are unaffected. This entry point uses no agent
    /// radius; grouped destinations build with their resolved group radius internally.
    /// # Errors
    /// Rejects invalid bounds, malformed/conflicting navigation bounds, malformed
    /// obstacles and insufficient query/cell budgets before publishing a grid.
    pub fn build(
        scene: &SceneGraph,
        settings: SceneNavigationSettings,
        max_cells: usize,
        collider_capacity: usize,
        budget: &mut SupportQueryBudget,
    ) -> Result<Self, SceneNavigationError> {
        Self::build_configured(
            scene,
            ResolvedGridSettings {
                settings,
                agent_radius: 0.0,
                area_filter: area::AreaFilter::default(),
                cost_overrides: BTreeMap::new(),
                agent_group: None,
                ledge_drop_height: 0.0,
                max_jump_across_distance: 0.0,
                min_region_area: 0.0,
            },
            max_cells,
            collider_capacity,
            budget,
        )
    }

    #[expect(
        clippy::too_many_lines,
        reason = "grid sampling, bounds clipping and radius inflation share one staged candidate"
    )]
    fn build_configured(
        scene: &SceneGraph,
        resolved: ResolvedGridSettings,
        max_cells: usize,
        collider_capacity: usize,
        budget: &mut SupportQueryBudget,
    ) -> Result<Self, SceneNavigationError> {
        let settings = resolved.settings;
        if !resolved.agent_radius.is_finite() || resolved.agent_radius < 0.0 {
            return Err(SceneNavigationError::Region);
        }
        if !resolved.ledge_drop_height.is_finite()
            || !(MIN_NAV_GROUP_LEDGE_DROP_HEIGHT..=MAX_NAV_GROUP_LEDGE_DROP_HEIGHT)
                .contains(&resolved.ledge_drop_height)
            || !resolved.max_jump_across_distance.is_finite()
            || !(MIN_NAV_GROUP_MAX_JUMP_ACROSS_DISTANCE..=MAX_NAV_GROUP_MAX_JUMP_ACROSS_DISTANCE)
                .contains(&resolved.max_jump_across_distance)
            || !resolved.min_region_area.is_finite()
            || !(MIN_NAV_GROUP_REGION_AREA..=MAX_NAV_GROUP_REGION_AREA)
                .contains(&resolved.min_region_area)
        {
            return Err(SceneNavigationError::Region);
        }
        let active_bounds = bounds::active(scene)?;
        let active_areas = area::active_sorted(scene)?;
        let active_obstacles = obstacle::active_sorted(scene)?;
        let [bottom, top] = settings.floor_y;
        let scan_height = top - bottom;
        let far = settings.origin
            + DVec2::new(settings.width as f64, settings.depth as f64)
                * f64::from(settings.cell_size);
        if !settings.origin.is_finite()
            || !far.is_finite()
            || !bottom.is_finite()
            || !top.is_finite()
            || !scan_height.is_finite()
            || scan_height <= 0.
            || bottom.abs() > f64::from(f32::MAX)
            || top.abs() > f64::from(f32::MAX)
        {
            return Err(SceneNavigationError::Region);
        }
        let count = settings
            .width
            .checked_mul(settings.depth)
            .ok_or(SceneNavigationError::Region)?;
        let mut staged = *budget;
        staged.charge_work(count)?;
        let mut grid = HeightfieldNavGrid::new(
            settings.width,
            settings.depth,
            max_cells,
            settings.cell_size,
            settings.max_step_height,
            settings.max_slope_tan,
            settings.min_clearance,
        )?;
        grid.set_connectivity_limits(
            resolved.ledge_drop_height,
            resolved.max_jump_across_distance,
        )
        .map_err(|_| SceneNavigationError::Region)?;
        let radius_cells = agent_radius_cells(resolved.agent_radius, settings)?;
        let mut candidate = Self {
            scene: scene.identity(),
            settings,
            agent_radius: resolved.agent_radius,
            agent_group: resolved.agent_group.clone(),
            ledge_drop_height: resolved.ledge_drop_height,
            max_jump_across_distance: resolved.max_jump_across_distance,
            min_region_area: resolved.min_region_area,
            area_filter: resolved.area_filter.clone(),
            cost_overrides: resolved.cost_overrides.clone(),
            obstacles: active_obstacles.clone(),
            grid,
            link_pairs: HashSet::new(),
        };
        let queries = SceneQueries::from_scene(scene, collider_capacity)?;
        let static_box = |owner| is_static_box(scene, owner);
        let slope = f64::from(settings.max_slope_tan);
        let min_normal_y = 1. / (1. + slope * slope).sqrt();
        for z in 0..settings.depth {
            for x in 0..settings.width {
                let cell = Cell { x, y: z };
                let xz = candidate.center(cell);
                if active_bounds
                    .as_ref()
                    .is_some_and(|active| !active.contains_xz(xz.x, xz.y))
                {
                    // Provisional spans stay unblocked until after radius
                    // inflation so bounds edges do not count as obstacles.
                    candidate.grid.set_span(cell, 0., 0., false)?;
                    continue;
                }
                let floor = queries.cast_ray(
                    RayQuery {
                        origin: DVec3::new(xz.x, top, xz.y),
                        direction: DVec3::NEG_Y,
                        max_distance: scan_height,
                        solid: true,
                    },
                    &mut staged,
                    static_box,
                )?;
                let Some(floor) =
                    floor.filter(|hit| hit.normal.is_some_and(|n| n.y >= min_normal_y))
                else {
                    candidate.grid.set_span(cell, 0., 0., true)?;
                    continue;
                };
                let ceiling = queries.cast_ray(
                    RayQuery {
                        origin: floor.position,
                        direction: DVec3::Y,
                        max_distance: f64::from(settings.min_clearance),
                        solid: true,
                    },
                    &mut staged,
                    |owner| owner != floor.owner && static_box(owner),
                )?;
                let clearance = ceiling.map_or(f64::INFINITY, |hit| hit.distance);
                candidate.grid.set_span(
                    cell,
                    floor.position.y as f32,
                    clearance as f32,
                    clearance < f64::from(settings.min_clearance),
                )?;
                if obstacle::blocks_xz(&active_obstacles, xz.x, xz.y, settings.floor_y) {
                    candidate.grid.set_blocked(cell, true)?;
                }
            }
        }
        if radius_cells > 0 {
            candidate
                .grid
                .inflate_obstacles(radius_cells)
                .map_err(|_| SceneNavigationError::Region)?;
        }
        if let Some(active) = &active_bounds {
            for z in 0..settings.depth {
                for x in 0..settings.width {
                    let cell = Cell { x, y: z };
                    let xz = candidate.center(cell);
                    if !active.contains_xz(xz.x, xz.y) {
                        candidate.grid.set_span(cell, 0., 0., true)?;
                    }
                }
            }
        }
        if !active_areas.is_empty() || !resolved.area_filter.is_unrestricted() {
            for z in 0..settings.depth {
                for x in 0..settings.width {
                    let cell = Cell { x, y: z };
                    let xz = candidate.center(cell);
                    let area = area::containing_xz(&active_areas, xz.x, xz.y);
                    if let Some(area) = area {
                        let cost = resolved
                            .cost_overrides
                            .get(&area.name)
                            .copied()
                            .unwrap_or(area.cost);
                        candidate.grid.set_cost_multiplier(cell, cost)?;
                    }
                    if !resolved
                        .area_filter
                        .allows(area.map(|area| area.name.as_str()))
                    {
                        candidate.grid.set_blocked(cell, true)?;
                    }
                }
            }
        }
        if resolved.min_region_area > 0.0 {
            prune_small_walkable_regions(
                &mut candidate.grid,
                settings.width,
                settings.depth,
                settings.cell_size,
                resolved.min_region_area,
            )?;
        }
        *budget = staged;
        Ok(candidate)
    }

    fn matches(&self, resolved: &ResolvedGridSettings) -> bool {
        self.settings == resolved.settings
            && self.agent_radius == resolved.agent_radius
            && self.agent_group == resolved.agent_group
            && self.area_filter == resolved.area_filter
            && self.cost_overrides == resolved.cost_overrides
            && self.ledge_drop_height == resolved.ledge_drop_height
            && self.max_jump_across_distance == resolved.max_jump_across_distance
            && self.min_region_area == resolved.min_region_area
    }

    /// Whether an active [`NavObstacleElement`] blocks the world `XZ` point for
    /// this grid's `floor_y` band. Matches the cell-carving rule: an obstacle
    /// whose world `Y` interval overlaps `floor_y` and whose footprint contains
    /// the point. Used to reject start/goal endpoints inside an obstacle even
    /// when the endpoint's cell centre lies outside the footprint.
    #[must_use]
    pub fn obstacle_blocks_xz(&self, x: f64, z: f64) -> bool {
        obstacle::blocks_xz(&self.obstacles, x, z, self.settings.floor_y)
    }

    /// Adds an off-mesh connection to the baked heightfield.
    ///
    /// The cell pair is recorded so later authored-link application rejects
    /// duplicates against directly added links.
    /// # Errors
    /// Rejects links outside the grid, invalid costs or capacity exhaustion.
    pub fn add_off_mesh_link(&mut self, link: NavLink) -> Result<(), SceneNavigationError> {
        self.grid.add_link(link)?;
        self.link_pairs
            .insert(link_pair(self.settings.width, link.from, link.to));
        Ok(())
    }

    /// Resolves every authored [`NavLinkElement`] in the scene to grid cells and
    /// adds it as an off-mesh connection. Descriptor validity is checked across
    /// the whole scene; only links on active nodes are resolved and applied.
    /// Links carrying `agent_group` are skipped in this group-less context; use
    /// [`Self::add_authored_links_for_group`] to apply links for a destination
    /// resolving to that group.
    ///
    /// Duplicate cell pairs (in either direction, including pairs already added
    /// to this grid by an earlier call or [`Self::add_off_mesh_link`]) and links
    /// whose endpoints fall in the same cell are rejected. The effective capacity
    /// is `capacity.min(Self::MAX_AUTHORED_LINKS)` and is also bounded by the grid
    /// cell/link capacity. No partial link set is published on failure. Applying
    /// the same active link set twice therefore fails with
    /// [`SceneNavigationError::AuthoredLink`] instead of duplicating links.
    ///
    /// A link with `area` gets effective cost `link.cost * area_cost`, clamped
    /// to the 1.0 minimum link cost, where `area_cost` is the area's authored
    /// cost or this grid's per-query `cost_overrides` entry.
    /// # Errors
    /// Rejects invalid descriptors, endpoints outside the grid, same-cell or
    /// duplicate links and capacity exhaustion with
    /// [`SceneNavigationError::AuthoredLink`]; unknown or inactive
    /// `area`/`agent_group` references return
    /// [`SceneNavigationError::UnknownNavArea`]/[`SceneNavigationError::UnknownNavGroup`].
    pub fn add_authored_links(
        &mut self,
        scene: &SceneGraph,
        capacity: usize,
    ) -> Result<usize, SceneNavigationError> {
        self.add_authored_links_for_group(scene, capacity, None)
    }

    /// Resolves authored [`NavLinkElement`] links for the given destination
    /// `agent_group` (`None` for group-less planning). Links whose
    /// `agent_group` is set are applied only when it equals `agent_group`;
    /// other group-gated links are skipped before endpoint, duplicate and
    /// capacity checks. Links without `agent_group` apply to every context.
    ///
    /// All descriptors and `area`/`agent_group` references are validated
    /// scene-wide (including inactive link nodes); unknown or inactive
    /// references fail before any link is published. See
    /// [`Self::add_authored_links`] for the remaining duplicate, capacity,
    /// `area` cost and failure semantics.
    /// # Errors
    /// Rejects invalid descriptors, endpoints outside the grid, same-cell or
    /// duplicate links and capacity exhaustion with
    /// [`SceneNavigationError::AuthoredLink`]; unknown or inactive
    /// `area`/`agent_group` references return
    /// [`SceneNavigationError::UnknownNavArea`]/[`SceneNavigationError::UnknownNavGroup`].
    pub fn add_authored_links_for_group(
        &mut self,
        scene: &SceneGraph,
        capacity: usize,
        agent_group: Option<&str>,
    ) -> Result<usize, SceneNavigationError> {
        validate_grid_link_descriptors(scene)?;
        let capacity = capacity.min(Self::MAX_AUTHORED_LINKS);
        let width = self.settings.width;
        let max_links = width
            .checked_mul(self.settings.depth)
            .ok_or(SceneNavigationError::AuthoredLink)?;
        let has_area_refs = scene
            .active_components::<NavLinkElement>()
            .any(|(_, link)| link.area.is_some());
        let active_areas = if has_area_refs {
            area::active_sorted(scene)?
        } else {
            Vec::new()
        };
        let mut links = Vec::new();
        let mut pairs = Vec::new();
        let mut seen_pairs = self.link_pairs.clone();
        for (_, link) in scene.active_components::<NavLinkElement>() {
            if link
                .agent_group
                .as_deref()
                .is_some_and(|required| Some(required) != agent_group)
            {
                continue;
            }
            let from = self
                .cell_at_world(link.from)
                .ok_or(SceneNavigationError::AuthoredLink)?;
            let to = self
                .cell_at_world(link.to)
                .ok_or(SceneNavigationError::AuthoredLink)?;
            if from == to {
                return Err(SceneNavigationError::AuthoredLink);
            }
            let pair = link_pair(width, from, to);
            if !seen_pairs.insert(pair) {
                return Err(SceneNavigationError::AuthoredLink);
            }
            let cost = if let Some(area_name) = &link.area {
                let area = active_areas
                    .iter()
                    .find(|area| area.name == *area_name)
                    .ok_or(SceneNavigationError::UnknownNavArea)?;
                let multiplier = self
                    .cost_overrides
                    .get(area_name)
                    .copied()
                    .unwrap_or(area.cost);
                (link.cost * multiplier).max(1.0)
            } else {
                link.cost
            };
            let link = NavLink::new(from, to, cost, link.bidirectional)
                .map_err(|_| SceneNavigationError::AuthoredLink)?;
            links.push(link);
            pairs.push(pair);
            if links.len() > capacity {
                return Err(SceneNavigationError::AuthoredLink);
            }
        }
        if self.grid.link_count().saturating_add(links.len()) > max_links {
            return Err(SceneNavigationError::AuthoredLink);
        }
        for link in &links {
            self.grid
                .add_link(*link)
                .map_err(|_| SceneNavigationError::AuthoredLink)?;
        }
        self.link_pairs.extend(pairs);
        Ok(links.len())
    }

    /// Number of explicit off-mesh links currently baked into this grid,
    /// including directly added links and applied authored links.
    #[must_use]
    pub fn link_count(&self) -> usize {
        self.grid.link_count()
    }

    /// Returns the sampled standable floor elevation for every grid cell in
    /// row-major (`z` outer, `x` inner) order, or `None` for a blocked/open cell.
    /// Authored off-mesh links do not change sampled walkability.
    /// With [`NavGroupElement::min_region_area`] above zero, cells blocked by
    /// 4-neighbour region pruning are reported as `None` like other blocked cells.
    /// # Errors
    /// Rejects invalid heightfield cell/elevation state.
    pub fn walkable_elevations(&self) -> Result<Vec<Option<f32>>, SceneNavigationError> {
        let count = self
            .settings
            .width
            .checked_mul(self.settings.depth)
            .ok_or(SceneNavigationError::Region)?;
        let mut elevations = Vec::with_capacity(count);
        for z in 0..self.settings.depth {
            for x in 0..self.settings.width {
                elevations.push(self.grid.walkable_elevation(Cell { x, y: z })?);
            }
        }
        Ok(elevations)
    }

    fn cell_at_world(&self, point: [f32; 3]) -> Option<Cell> {
        let local = DVec2::new(
            (f64::from(point[0]) - self.settings.origin.x) / f64::from(self.settings.cell_size),
            (f64::from(point[2]) - self.settings.origin.y) / f64::from(self.settings.cell_size),
        );
        if local.x < 0.0
            || local.y < 0.0
            || local.x >= self.settings.width as f64
            || local.y >= self.settings.depth as f64
        {
            return None;
        }
        Some(Cell {
            x: local.x.floor() as usize,
            y: local.y.floor() as usize,
        })
    }

    /// Inflates blocked cells by an agent radius in cell units. Call after build
    /// and before planning; repeated calls expand the blocked region further.
    /// # Errors
    /// Rejects a radius larger than the grid.
    pub fn inflate_agent_radius(
        &mut self,
        radius_cells: usize,
    ) -> Result<(), SceneNavigationError> {
        self.grid.inflate_obstacles(radius_cells)?;
        Ok(())
    }

    fn center(&self, cell: Cell) -> DVec2 {
        self.settings.origin
            + DVec2::new(cell.x as f64 + 0.5, cell.y as f64 + 0.5)
                * f64::from(self.settings.cell_size)
    }

    /// Returns world-space floor waypoints for the grid path, including both endpoints.
    /// # Errors
    /// Rejects invalid/blocked endpoints, unreachable goals or search budget exhaustion.
    pub fn waypoints(
        &self,
        start: Cell,
        goal: Cell,
        max_expanded: usize,
    ) -> Result<Vec<DVec3>, NavigationError> {
        self.grid
            .find_path_3d(start, goal, max_expanded)?
            .cells
            .into_iter()
            .map(|cell| {
                let xz = self.center(cell);
                let y = self
                    .grid
                    .walkable_elevation(cell)?
                    .ok_or(NavigationError::BlockedEndpoint)?;
                Ok(DVec3::new(xz.x, f64::from(y), xz.y))
            })
            .collect()
    }
}

/// Blocks whole 4-neighbour (edge-adjacent) walkable connected components
/// whose sampled area `cells * cell_size²` is strictly below `min_region_area`.
///
/// Walkability is evaluated from the finished heightfield (after clearance,
/// obstacle inflation, bounds and area filters), so all blocking inputs are
/// known. Diagonal-only cell contact does not join two components. Components
/// containing the start or goal are pruned like any other; `min_region_area`
/// `0.0` skips this pass and preserves legacy grids exactly.
fn prune_small_walkable_regions(
    grid: &mut HeightfieldNavGrid,
    width: usize,
    depth: usize,
    cell_size: f32,
    min_region_area: f32,
) -> Result<(), SceneNavigationError> {
    if min_region_area <= 0.0 {
        return Ok(());
    }
    let count = width
        .checked_mul(depth)
        .ok_or(SceneNavigationError::Region)?;
    let mut visited = vec![false; count];
    let mut stack = Vec::new();
    let mut component = Vec::new();
    let minimum_area = f64::from(min_region_area);
    let cell_area = f64::from(cell_size) * f64::from(cell_size);
    for z in 0..depth {
        for x in 0..width {
            let index = z * width + x;
            if visited[index] {
                continue;
            }
            visited[index] = true;
            let start = Cell { x, y: z };
            if grid.walkable_elevation(start)?.is_none() {
                continue;
            }
            component.clear();
            stack.clear();
            stack.push(start);
            while let Some(cell) = stack.pop() {
                component.push(cell);
                let neighbours = [
                    (cell.x > 0).then(|| Cell {
                        x: cell.x - 1,
                        y: cell.y,
                    }),
                    (cell.x + 1 < width).then(|| Cell {
                        x: cell.x + 1,
                        y: cell.y,
                    }),
                    (cell.y > 0).then(|| Cell {
                        x: cell.x,
                        y: cell.y - 1,
                    }),
                    (cell.y + 1 < depth).then(|| Cell {
                        x: cell.x,
                        y: cell.y + 1,
                    }),
                ];
                for next in neighbours.into_iter().flatten() {
                    let next_index = next.y * width + next.x;
                    if visited[next_index] {
                        continue;
                    }
                    visited[next_index] = true;
                    if grid.walkable_elevation(next)?.is_some() {
                        stack.push(next);
                    }
                }
            }
            if component.len() as f64 * cell_area < minimum_area {
                for cell in &component {
                    grid.set_blocked(*cell, true)?;
                }
            }
        }
    }
    Ok(())
}

/// A scene-authored goal within a single navigation layer.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NpcDestination {
    /// Lower X/Z corner of the region.
    pub origin: [f64; 2],
    /// Number of cells along X and Z.
    pub cells: [usize; 2],
    pub cell_size: f32,
    pub floor_y: [f64; 2],
    pub max_step_height: f32,
    pub max_slope_tan: f32,
    pub min_clearance: f32,
    /// World X/Z within the destination cell. The route ends at its centre.
    pub goal: [f64; 2],
    /// Optional active [`NavGroupElement`] name whose agent parameters override
    /// `max_step_height`, `max_slope_tan` (from degrees), `min_clearance`
    /// (from height), the sampled-grid agent radius and the grid build settings
    /// `ledge_drop_height`, `max_jump_across_distance` and `min_region_area`.
    /// The resolved name also gates [`NavLinkElement::agent_group`] links.
    /// Inline movement fields remain required, serialized and validated for
    /// legacy compatibility.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Optional allow-list of active [`NavAreaElement`] names. Absent/empty
    /// allows every area (legacy behavior); a non-empty list allows only grid
    /// cells assigned to a listed area and blocks all others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area_filter: Option<Vec<String>>,
    /// Optional per-query overrides for active [`NavAreaElement`] cost
    /// multipliers keyed by area name. Values are finite and within
    /// `MIN_NAV_AREA_COST..=MAX_NAV_AREA_COST`; every key must name an active
    /// area (unknown/inactive names are rejected). Absent or empty keeps the
    /// authored area costs and is omitted from serialization (legacy encoding).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cost_overrides: BTreeMap<String, f32>,
}

impl NpcDestination {
    pub(crate) fn validate(&self) -> Result<(), PhysicsError> {
        let [min_y, max_y] = self.floor_y;
        let [width, depth] = self.cells;
        if width == 0
            || depth == 0
            || width
                .checked_mul(depth)
                .is_none_or(|count| count > NpcRoute::MAX_WAYPOINTS)
            || self
                .origin
                .iter()
                .chain(&self.goal)
                .chain(&self.floor_y)
                .any(|value| !value.is_finite() || value.abs() > 1e6)
            || max_y <= min_y
            || !self.cell_size.is_finite()
            || self.cell_size <= 0.
            || !self.max_step_height.is_finite()
            || self.max_step_height < 0.
            || !self.max_slope_tan.is_finite()
            || self.max_slope_tan <= 0.
            || !self.min_clearance.is_finite()
            || self.min_clearance <= 0.
        {
            return Err(PhysicsError::InvalidMotion);
        }
        Ok(())
    }

    fn inline_settings(&self) -> SceneNavigationSettings {
        SceneNavigationSettings {
            origin: DVec2::from_array(self.origin),
            width: self.cells[0],
            depth: self.cells[1],
            cell_size: self.cell_size,
            floor_y: self.floor_y,
            max_step_height: self.max_step_height,
            max_slope_tan: self.max_slope_tan,
            min_clearance: self.min_clearance,
        }
    }

    /// Resolves effective sampled-grid settings, applying the active group
    /// override when `group` is set. Validates inline fields, scene-wide group
    /// descriptors and the group reference.
    pub(crate) fn resolved_settings(
        &self,
        scene: &SceneGraph,
    ) -> Result<ResolvedGridSettings, SceneNavigationError> {
        self.validate()?;
        let mut resolved = ResolvedGridSettings {
            settings: self.inline_settings(),
            agent_radius: 0.0,
            area_filter: area::AreaFilter::default(),
            cost_overrides: BTreeMap::new(),
            agent_group: None,
            ledge_drop_height: 0.0,
            max_jump_across_distance: 0.0,
            min_region_area: 0.0,
        };
        if let Some(name) = &self.group {
            let group = group::resolve(scene, name)?;
            resolved.settings.max_step_height = group.max_climb_height;
            resolved.settings.max_slope_tan = group.max_slope_tan();
            resolved.settings.min_clearance = group.height;
            resolved.agent_radius = group.radius;
            resolved.agent_group = Some(name.clone());
            resolved.ledge_drop_height = group.ledge_drop_height;
            resolved.max_jump_across_distance = group.max_jump_across_distance;
            resolved.min_region_area = group.min_region_area;
        }
        resolved.area_filter = area::AreaFilter::resolve(scene, self.area_filter.as_deref())?;
        area::validate_cost_overrides(scene, &self.cost_overrides)?;
        resolved.cost_overrides = self.cost_overrides.clone();
        if !resolved.settings.max_slope_tan.is_finite()
            || resolved.settings.max_slope_tan <= 0.0
            || !resolved.agent_radius.is_finite()
            || resolved.agent_radius < 0.0
        {
            return Err(SceneNavigationError::AuthoredNavGroup);
        }
        Ok(resolved)
    }

    fn cell(&self, position: DVec2) -> Result<Cell, SceneNavigationError> {
        let offset = (position - DVec2::from_array(self.origin)) / f64::from(self.cell_size);
        let [x, z] = offset.to_array();
        if !offset.is_finite()
            || x < 0.
            || z < 0.
            || x >= self.cells[0] as f64
            || z >= self.cells[1] as f64
        {
            return Err(SceneNavigationError::Region);
        }
        Ok(Cell {
            x: x as usize,
            y: z as usize,
        })
    }

    fn bounded_cell(
        &self,
        position: DVec2,
        bounds: Option<&NavBounds>,
    ) -> Result<Cell, SceneNavigationError> {
        if bounds.is_some_and(|bounds| !bounds.contains_xz(position.x, position.y)) {
            return Err(SceneNavigationError::Region);
        }
        self.cell(position)
    }

    /// Plans the bounded world-space heightfield route for `owner` through this
    /// destination, using the same grid snapshot, cell conversion and search
    /// budgets as route preparation. Editor previews use this to match Play.
    ///
    /// Admission mirrors route preparation's grid branch: scene-wide navmesh
    /// descriptor/conflict validation, an active owner with [`CharacterBody`], no
    /// pre-existing [`NpcRoute`], no conflicting [`NpcNavMeshDestination`],
    /// destination validation and grid/scene-physics validation. Active authored
    /// grid [`NavLinkElement`] links are applied once to the built grid via
    /// [`SceneNavigationGrid::add_authored_links_for_group`] for this
    /// destination's resolved group with the shared bounded capacity (links
    /// with a non-matching `agent_group` are skipped); invalid, out-of-grid,
    /// duplicate, same-cell and over-capacity links fail with
    /// [`SceneNavigationError::AuthoredLink`]. Active navmesh link
    /// resolution and non-navigation gameplay preflight need host context
    /// (resolver/liquid runtime); the editor overlay runs
    /// `validate_authoring_game_descriptors`, `validate_authoring_navmesh` and
    /// `CharacterPhysics::validate` before calling this.
    /// # Errors
    /// Rejects invalid/conflicting descriptors, inactive, missing or foreign
    /// owners, missing `CharacterBody`, pre-existing routes, blocked or
    /// unreachable endpoints, invalid/duplicate/over-capacity authored grid links
    /// and exhausted query/search budgets.
    pub fn plan_route(
        &self,
        scene: &SceneGraph,
        owner: NodeId,
        collider_capacity: usize,
        budget: &mut SupportQueryBudget,
    ) -> Result<Vec<DVec3>, SceneNavigationError> {
        navmesh::validate_descriptors(scene)?;
        agent::validate_descriptors(scene)?;
        if !scene
            .active_in_hierarchy(owner)
            .map_err(PhysicsError::from)?
        {
            return Err(PhysicsError::InvalidMotion.into());
        }
        if scene
            .component::<NpcNavMeshDestination>(owner)
            .map_err(PhysicsError::from)?
            .is_some()
        {
            return Err(SceneNavigationError::ConflictingNavigationDestinations);
        }
        if scene
            .component::<NpcRoute>(owner)
            .map_err(PhysicsError::from)?
            .is_some()
            || scene
                .component::<CharacterBody>(owner)
                .map_err(PhysicsError::from)?
                .is_none()
        {
            return Err(PhysicsError::InvalidMotion.into());
        }
        self.validate()?;
        let resolved = self.resolved_settings(scene)?;
        let active_bounds = bounds::active(scene)?;
        let position = crate::character_world::translation(scene, owner)?.as_dvec3();
        let start =
            self.bounded_cell(DVec2::new(position.x, position.z), active_bounds.as_ref())?;
        let goal = self.bounded_cell(DVec2::from_array(self.goal), active_bounds.as_ref())?;
        let grid = build_linked_grid(scene, resolved, collider_capacity, budget)?;
        if grid.obstacle_blocks_xz(position.x, position.z)
            || grid.obstacle_blocks_xz(self.goal[0], self.goal[1])
        {
            return Err(SceneNavigationError::Navigation(
                NavigationError::BlockedEndpoint,
            ));
        }
        Ok(grid.waypoints(start, goal, NpcRoute::MAX_WAYPOINTS)?)
    }

    /// Samples this bounded heightfield region and returns row-major (`z` outer,
    /// `x` inner) walkable floor elevations: `Some(y)` for a standable cell and
    /// `None` for a blocked/open cell. Uses the same region settings, cell cap,
    /// collider capacity handling and query-budget semantics as route preparation
    /// without planning a route. Authored grid links do not change cell
    /// walkability; [`Self::plan_route`] and [`prepare_npc_routes_with_resolver`]
    /// apply them for routing.
    /// # Errors
    /// Rejects invalid descriptors, over-capacity regions and exhausted query or
    /// collider budgets without changing the scene.
    pub fn sample_grid_cells(
        &self,
        scene: &SceneGraph,
        collider_capacity: usize,
        budget: &mut SupportQueryBudget,
    ) -> Result<Vec<Option<f32>>, SceneNavigationError> {
        self.validate()?;
        validate_navigation_metadata(scene)?;
        let resolved = self.resolved_settings(scene)?;
        let grid = SceneNavigationGrid::build_configured(
            scene,
            resolved,
            SceneNavigationGrid::MAX_CELLS,
            collider_capacity,
            budget,
        )?;
        grid.walkable_elevations()
    }
}

/// Plans routes for active destinations without changing the scene. The caller
/// installs the returned components on the detached runtime scene before ticking.
///
/// This compatibility entry point resolves no durable navmesh link identities;
/// scenes with authored navmesh links must use
/// [`prepare_npc_routes_with_resolver`]. Grid-only and link-free polygon scenes
/// work identically through either entry point; active authored grid
/// [`NavLinkElement`] connections are applied to cached grids and need no resolver.
/// # Errors
/// Rejects conflicting authored routes, unresolved navmesh links, unreachable
/// goals, invalid/duplicate/over-capacity authored grid links and exhausted budgets.
pub fn prepare_npc_routes(
    scene: &SceneGraph,
    collider_capacity: usize,
    budget: &mut SupportQueryBudget,
) -> Result<Vec<(NodeId, NpcRoute)>, SceneNavigationError> {
    prepare_npc_routes_with_resolver(scene, collider_capacity, budget, |_| None)
}

fn cached_grid<'a>(
    grids: &'a mut Vec<SceneNavigationGrid>,
    scene: &SceneGraph,
    resolved: &ResolvedGridSettings,
    collider_capacity: usize,
    budget: &mut SupportQueryBudget,
) -> Result<&'a SceneNavigationGrid, SceneNavigationError> {
    if let Some(index) = grids.iter().position(|grid| grid.matches(resolved)) {
        return Ok(&grids[index]);
    }
    grids.push(build_linked_grid(
        scene,
        resolved.clone(),
        collider_capacity,
        budget,
    )?);
    Ok(grids.last().expect("new navigation grid"))
}

fn build_linked_grid(
    scene: &SceneGraph,
    resolved: ResolvedGridSettings,
    collider_capacity: usize,
    budget: &mut SupportQueryBudget,
) -> Result<SceneNavigationGrid, SceneNavigationError> {
    let agent_group = resolved.agent_group.clone();
    let mut grid = SceneNavigationGrid::build_configured(
        scene,
        resolved,
        SceneNavigationGrid::MAX_CELLS,
        collider_capacity,
        budget,
    )?;
    grid.add_authored_links_for_group(
        scene,
        SceneNavigationGrid::MAX_AUTHORED_LINKS,
        agent_group.as_deref(),
    )?;
    Ok(grid)
}

/// Plans routes for active grid and polygon navmesh destinations without changing
/// the scene, resolving durable navmesh link endpoint identities through `resolve`.
///
/// Heightfield [`NpcDestination`] grids are cached per settings and active
/// authored [`NavLinkElement`] links are applied once per cached grid with the
/// bounded [`SceneNavigationGrid::MAX_AUTHORED_LINKS`] capacity; invalid,
/// out-of-grid, same-cell, duplicate and over-capacity links fail with
/// [`SceneNavigationError::AuthoredLink`]. Owners of [`NpcNavMeshDestination`]
/// must have a [`CharacterBody`], must not already carry an authored [`NpcRoute`]
/// and must not also carry [`NpcDestination`]. Polygon routes start at the
/// owner's current world translation.
/// # Errors
/// Rejects conflicting authored routes, unresolved or inactive navmesh links,
/// invalid descriptors, invalid/duplicate/over-capacity authored grid links,
/// unreachable goals and exhausted budgets.
pub fn prepare_npc_routes_with_resolver(
    scene: &SceneGraph,
    collider_capacity: usize,
    budget: &mut SupportQueryBudget,
    resolve: impl Fn(&ObjectId) -> Option<NodeId>,
) -> Result<Vec<(NodeId, NpcRoute)>, SceneNavigationError> {
    navmesh::validate_descriptors(scene)?;
    agent::validate_descriptors(scene)?;
    let active_bounds = bounds::active(scene)?;
    let mesh = if scene
        .active_components::<NavPolygonElement>()
        .next()
        .is_some()
        || scene
            .active_components::<NavMeshLinkElement>()
            .next()
            .is_some()
        || scene
            .active_components::<NpcNavMeshDestination>()
            .next()
            .is_some()
    {
        Some(SceneNavMesh::build(scene, &resolve)?)
    } else {
        None
    };
    let mut staged = *budget;
    let mut routes = Vec::new();
    let mut grids: Vec<SceneNavigationGrid> = Vec::new();
    for (owner, destination) in scene.active_components::<NpcDestination>() {
        destination.validate()?;
        let resolved = destination.resolved_settings(scene)?;
        if scene
            .component::<NpcRoute>(owner)
            .map_err(PhysicsError::from)?
            .is_some()
            || scene
                .component::<CharacterBody>(owner)
                .map_err(PhysicsError::from)?
                .is_none()
        {
            return Err(PhysicsError::InvalidMotion.into());
        }
        let position = crate::character_world::translation(scene, owner)?.as_dvec3();
        let start =
            destination.bounded_cell(DVec2::new(position.x, position.z), active_bounds.as_ref())?;
        let goal = destination
            .bounded_cell(DVec2::from_array(destination.goal), active_bounds.as_ref())?;
        let grid = cached_grid(&mut grids, scene, &resolved, collider_capacity, &mut staged)?;
        if grid.obstacle_blocks_xz(position.x, position.z)
            || grid.obstacle_blocks_xz(destination.goal[0], destination.goal[1])
        {
            return Err(SceneNavigationError::Navigation(
                NavigationError::BlockedEndpoint,
            ));
        }
        let waypoints = grid.waypoints(start, goal, NpcRoute::MAX_WAYPOINTS)?;
        routes.push((
            owner,
            NpcRoute::new(
                waypoints
                    .into_iter()
                    .map(|point| point.to_array())
                    .collect(),
            )?,
        ));
    }
    if let Some(mesh) = &mesh {
        for (owner, destination) in scene.active_components::<NpcNavMeshDestination>() {
            if scene
                .component::<NpcRoute>(owner)
                .map_err(PhysicsError::from)?
                .is_some()
                || scene
                    .component::<CharacterBody>(owner)
                    .map_err(PhysicsError::from)?
                    .is_none()
            {
                return Err(PhysicsError::InvalidMotion.into());
            }
            let position = crate::character_world::translation(scene, owner)?;
            let waypoints = mesh.waypoints_with_overrides(
                position.to_array(),
                destination.goal,
                SceneNavMesh::MAX_EXPANDED,
                destination.area_filter.as_deref(),
                &destination.cost_overrides,
            )?;
            routes.push((owner, NpcRoute::new(waypoints)?));
        }
    }
    *budget = staged;
    Ok(routes)
}

/// Authored world-space route for the ordinary character tick.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "NpcRouteWire")]
pub struct NpcRoute {
    waypoints: Vec<[f64; 3]>,
    #[serde(skip)]
    signature: [u8; 32],
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct NpcRouteWire {
    waypoints: Vec<[f64; 3]>,
}

impl TryFrom<NpcRouteWire> for NpcRoute {
    type Error = PhysicsError;

    fn try_from(value: NpcRouteWire) -> Result<Self, Self::Error> {
        Self::new(value.waypoints)
    }
}

fn waypoint_signature(values: impl IntoIterator<Item = f64>) -> [u8; 32] {
    let mut hash = blake3::Hasher::new();
    for value in values {
        hash.update(&value.to_bits().to_le_bytes());
    }
    *hash.finalize().as_bytes()
}

impl NpcRoute {
    /// Maximum waypoint count of one validated route (also the dynamic route
    /// and navigation follower cursor bound).
    pub const MAX_WAYPOINTS: usize = 1024;
    const ARRIVAL_TOLERANCE: f64 = 1e-5;

    /// # Errors
    /// Rejects empty, oversized or nonfinite routes and coordinates outside the solver bounds.
    pub fn new(waypoints: Vec<[f64; 3]>) -> Result<Self, PhysicsError> {
        if waypoints.is_empty() || waypoints.len() > Self::MAX_WAYPOINTS {
            return Err(PhysicsError::InvalidMotion);
        }
        if waypoints
            .iter()
            .flatten()
            .any(|value| !value.is_finite() || value.abs() > 1e6)
        {
            return Err(PhysicsError::InvalidMotion);
        }
        Ok(Self {
            signature: waypoint_signature(waypoints.iter().flat_map(|point| *point)),
            waypoints,
        })
    }

    /// The final world-space waypoint of this validated route.
    #[must_use]
    pub fn goal(&self) -> DVec3 {
        DVec3::from_array(*self.waypoints.last().expect("nonempty route"))
    }

    /// World-space waypoints of this validated route, including both endpoints.
    #[must_use]
    pub fn waypoints(&self) -> &[[f64; 3]] {
        &self.waypoints
    }

    pub(crate) fn completed(&self, cursor: RouteCursor) -> bool {
        cursor.signature == self.signature && cursor.next == self.waypoints.len()
    }

    pub(crate) fn advance(&self, cursor: &mut RouteCursor, position: DVec3) {
        while self.waypoints.get(cursor.next).is_some_and(|target| {
            planar_delta(DVec3::from_array(*target), position).length_squared()
                <= Self::ARRIVAL_TOLERANCE * Self::ARRIVAL_TOLERANCE
        }) {
            cursor.next += 1;
        }
    }

    pub(crate) fn steering(
        &self,
        previous: Option<RouteCursor>,
        position: DVec3,
        max_speed: f64,
        dt: f64,
    ) -> Result<(RouteCursor, [f64; 2]), PhysicsError> {
        let signature = self.signature;
        let mut cursor = previous
            .filter(|cursor| cursor.signature == signature)
            .unwrap_or(RouteCursor { signature, next: 0 });
        if cursor.next > self.waypoints.len() {
            return Err(PhysicsError::InvalidMotion);
        }
        self.advance(&mut cursor, position);
        let speed = self
            .waypoints
            .get(cursor.next)
            .map_or(DVec3::ZERO, |target| {
                (planar_delta(DVec3::from_array(*target), position) / dt)
                    .clamp_length_max(max_speed)
            });
        Ok((cursor, [speed.x, speed.z]))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RouteCursor {
    pub(crate) signature: [u8; 32],
    pub(crate) next: usize,
}

fn is_static_box(scene: &SceneGraph, owner: NodeId) -> bool {
    scene
        .component::<BoxCollider>(owner)
        .is_ok_and(|body| body.is_some())
        && scene
            .component::<CharacterBody>(owner)
            .is_ok_and(|body| body.is_none())
        && scene
            .component::<KinematicBody>(owner)
            .is_ok_and(|body| body.is_none())
        && scene
            .component::<crate::LiquidBody>(owner)
            .is_ok_and(|body| body.is_none())
}

/// Runtime cursor over an immutable route. Collision rejection cannot advance it.
///
/// The optional `agent` field is the per-follower movement state used when the
/// owner carries an active [`NavAgentElement`]. It is `None` for legacy
/// followers and is reset to zero when a follower is constructed or when the
/// component is removed.
#[derive(Debug)]
pub struct NavigationFollower {
    scene: SceneId,
    owner: NodeId,
    waypoints: Vec<DVec3>,
    next: usize,
    tolerance: f64,
    agent: Option<agent::FollowerAgentState>,
    /// Hash of `waypoints`, identical to the adopted [`NpcRoute`] signature so
    /// the legacy completion cursor written on commit validates safely.
    signature: [u8; 32],
}

impl SceneNavigationGrid {
    /// Plans a route for an active character in the supplied scene.
    /// # Errors
    /// Rejects invalid character ownership, path endpoints, an invalid
    /// [`NavAgentElement`] on the owner and search budget exhaustion.
    pub fn follower(
        &self,
        scene: &SceneGraph,
        owner: NodeId,
        start: Cell,
        goal: Cell,
        max_expanded: usize,
    ) -> Result<NavigationFollower, SceneNavigationError> {
        if self.scene != scene.identity()
            || scene
                .component::<CharacterBody>(owner)
                .map_err(PhysicsError::from)?
                .is_none()
            || !scene
                .active_in_hierarchy(owner)
                .map_err(PhysicsError::from)?
        {
            return Err(PhysicsError::InvalidMotion.into());
        }
        if let Some(agent) = scene
            .component::<NavAgentElement>(owner)
            .map_err(PhysicsError::from)?
            && !agent.valid()
        {
            return Err(PhysicsError::InvalidMotion.into());
        }
        let waypoints = self.waypoints(start, goal, max_expanded)?;
        let signature = waypoint_signature(waypoints.iter().flat_map(glam::DVec3::to_array));
        Ok(NavigationFollower {
            scene: scene.identity(),
            owner,
            waypoints,
            next: 0,
            tolerance: f64::from(self.settings.cell_size) * 1e-5,
            agent: None,
            signature,
        })
    }
}

impl NavigationFollower {
    /// Builds a follower from an already-published route for `owner`.
    ///
    /// Hosts that plan routes through [`NavigationRuntime`] (for example the
    /// editor Play loop) adopt followers with this constructor and then step
    /// them with [`step_navigation_followers`]. The initial waypoint cursor is
    /// inferred from the owner's world translation, so an adopted, restored or
    /// partly traversed route continues instead of restarting at its first
    /// waypoint. The per-agent acceleration state starts at rest.
    ///
    /// # Errors
    /// Rejects inactive owners, owners without a [`CharacterBody`], malformed
    /// [`NavAgentElement`] descriptors and foreign scenes.
    pub fn from_route(
        scene: &SceneGraph,
        owner: NodeId,
        route: &NpcRoute,
    ) -> Result<Self, SceneNavigationError> {
        if !scene
            .active_in_hierarchy(owner)
            .map_err(PhysicsError::from)?
            || scene
                .component::<CharacterBody>(owner)
                .map_err(PhysicsError::from)?
                .is_none()
        {
            return Err(PhysicsError::InvalidMotion.into());
        }
        if let Some(agent) = scene
            .component::<NavAgentElement>(owner)
            .map_err(PhysicsError::from)?
            && !agent.valid()
        {
            return Err(SceneNavigationError::AuthoredNavAgent);
        }
        let position = crate::character_world::translation(scene, owner)?.as_dvec3();
        let waypoints: Vec<DVec3> = route
            .waypoints()
            .iter()
            .copied()
            .map(DVec3::from_array)
            .collect();
        let next =
            dynamic::remaining_waypoint_index(route.waypoints(), position).min(waypoints.len());
        Ok(Self {
            scene: scene.identity(),
            owner,
            waypoints,
            next,
            tolerance: NpcRoute::ARRIVAL_TOLERANCE,
            agent: None,
            signature: route.signature,
        })
    }

    /// Rebinds this follower to a route for the same owner after a dynamic
    /// refresh replaced or replanned its waypoints.
    ///
    /// Returns `true` when the waypoint sequence is unchanged and the cursor and
    /// per-agent speed state were kept. Otherwise the cursor is inferred from
    /// the owner's current world position (so a route planned from the current
    /// position is not walked backwards) and the acceleration state is kept so
    /// an in-flight agent does not stop and restart on every replan.
    ///
    /// # Errors
    /// Rejects foreign scenes and missing owner translations.
    pub fn rebind_route(
        &mut self,
        scene: &SceneGraph,
        route: &NpcRoute,
    ) -> Result<bool, SceneNavigationError> {
        if self.scene != scene.identity() {
            return Err(PhysicsError::InvalidMotion.into());
        }
        let unchanged = self.waypoints.len() == route.waypoints().len()
            && self
                .waypoints
                .iter()
                .zip(route.waypoints())
                .all(|(current, target)| current.to_array() == *target);
        if unchanged {
            return Ok(true);
        }
        let position = crate::character_world::translation(scene, self.owner)?.as_dvec3();
        self.waypoints = route
            .waypoints()
            .iter()
            .copied()
            .map(DVec3::from_array)
            .collect();
        self.signature = route.signature;
        self.next = dynamic::remaining_waypoint_index(route.waypoints(), position)
            .min(self.waypoints.len());
        Ok(false)
    }

    /// Owner node this follower steers.
    #[must_use]
    pub fn owner(&self) -> NodeId {
        self.owner
    }

    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.next == self.waypoints.len()
    }

    /// Current acceleration-ramped speed state in m/s for an agent follower.
    ///
    /// Zero for legacy followers (which move directly at `CharacterBody::speed`)
    /// and for finished agents. The value is the planned scalar speed state;
    /// collision-limited and velocity-avoidance-limited motion can be slower
    /// (see [`NavigationFollower::current_velocity`]).
    #[must_use]
    pub fn current_speed(&self) -> f64 {
        self.agent.map_or(0.0, |state| state.speed)
    }

    /// Planar world velocity (m/s) accepted over the last tick for an agent
    /// follower, including local avoidance and collision-limited motion.
    ///
    /// Zero for legacy followers and finished agents.
    #[must_use]
    pub fn current_velocity(&self) -> [f64; 2] {
        self.agent.map_or([0.0; 2], |state| state.velocity)
    }

    fn cursor_at(&self, mut next: usize, position: DVec3) -> usize {
        while self.waypoints.get(next).is_some_and(|target| {
            planar_delta(*target, position).length_squared() <= self.tolerance * self.tolerance
        }) {
            next += 1;
        }
        next
    }
}

fn planar_delta(target: DVec3, position: DVec3) -> DVec3 {
    DVec3::new(target.x - position.x, 0., target.z - position.z)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CharacterPhysics;
    use glam::Vec3;
    use voxy_scene::Transform;

    fn spawn_test_collider(
        scene: &mut SceneGraph,
        translation: Vec3,
        half_extents: [f32; 3],
    ) -> Result<NodeId, Box<dyn std::error::Error>> {
        let node = scene.spawn(
            None,
            Transform {
                translation,
                ..Default::default()
            },
        )?;
        scene.insert_component(node, BoxCollider { half_extents })?;
        Ok(node)
    }

    fn grid_route_owner(
        scene: &mut SceneGraph,
        translation: Vec3,
    ) -> Result<NodeId, Box<dyn std::error::Error>> {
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
                speed: 3.,
                ..Default::default()
            },
        )?;
        Ok(owner)
    }

    fn grid_destination(cells: [usize; 2], goal: [f64; 2]) -> NpcDestination {
        NpcDestination {
            origin: [0.; 2],
            cells,
            cell_size: 1.,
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

    fn route_points(points: &[[f64; 3]]) -> Vec<DVec3> {
        points.iter().copied().map(DVec3::from_array).collect()
    }

    fn route_waypoints(route: &NpcRoute) -> Result<Vec<[f64; 3]>, Box<dyn std::error::Error>> {
        Ok(serde_json::from_value(
            serde_json::to_value(route)?["waypoints"].clone(),
        )?)
    }

    fn walled_grid_scene() -> Result<(SceneGraph, NodeId), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(16);
        spawn_test_collider(&mut scene, Vec3::new(1.5, -0.25, 0.5), [1.5, 0.25, 0.5])?;
        spawn_test_collider(&mut scene, Vec3::new(1.5, 1.0, 0.5), [0.5, 1.0, 0.5])?;
        let owner = grid_route_owner(&mut scene, Vec3::new(0.5, 0.1, 0.5))?;
        Ok((scene, owner))
    }

    #[test]
    fn authored_links_connect_isolated_floor_islands() -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(8);
        for translation in [Vec3::new(0.5, -0.25, 0.5), Vec3::new(2.5, -0.25, 0.5)] {
            spawn_test_collider(&mut scene, translation, [0.5, 0.25, 0.5])?;
        }
        let link = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            link,
            NavLinkElement {
                from: [0.5, 0.0, 0.5],
                to: [2.5, 0.0, 0.5],
                cost: 2.0,
                bidirectional: true,
                ..NavLinkElement::default()
            },
        )?;
        let settings = SceneNavigationSettings {
            origin: DVec2::ZERO,
            width: 3,
            depth: 1,
            cell_size: 1.,
            floor_y: [-0.1, 0.2],
            max_step_height: 0.02,
            max_slope_tan: 0.6,
            min_clearance: 0.4,
        };
        let mut grid =
            SceneNavigationGrid::build(&scene, settings, 9, 8, &mut SupportQueryBudget::new(128)?)?;
        assert!(
            grid.waypoints(Cell { x: 0, y: 0 }, Cell { x: 2, y: 0 }, 9)
                .is_err()
        );
        assert_eq!(grid.add_authored_links(&scene, 4)?, 1);
        assert!(
            grid.waypoints(Cell { x: 0, y: 0 }, Cell { x: 2, y: 0 }, 9)
                .is_ok()
        );
        scene
            .component_mut::<NavLinkElement>(link)?
            .expect("link component")
            .cost = 0.5;
        scene.insert_component(
            link,
            NavLinkElement {
                from: [9.0, 0.0, 9.0],
                to: [2.5, 0.0, 0.5],
                cost: 2.0,
                bidirectional: true,
                ..NavLinkElement::default()
            },
        )?;
        assert!(matches!(
            grid.add_authored_links(&scene, 4),
            Err(SceneNavigationError::AuthoredLink)
        ));
        Ok(())
    }

    #[test]
    fn scene_path_routes_a_swept_character_around_a_wall_and_low_ceiling()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(8);
        for (translation, half_extents) in [
            (Vec3::new(1.5, -0.25, 1.5), [1.5, 0.25, 1.5]),
            (Vec3::new(1.5, 0.6, 0.5), [0.4, 0.6, 0.4]),
            (Vec3::new(1.5, 0.55, 1.5), [0.4, 0.3, 0.4]),
        ] {
            spawn_test_collider(&mut scene, translation, half_extents)?;
        }
        let player = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(0.5, 0.21, 0.5),
                ..Default::default()
            },
        )?;
        scene.insert_component(
            player,
            CharacterBody {
                half_extents: [0.2; 3],
                ..Default::default()
            },
        )?;
        let settings = SceneNavigationSettings {
            origin: DVec2::ZERO,
            width: 3,
            depth: 3,
            cell_size: 1.,
            floor_y: [-0.1, 0.2],
            max_step_height: 0.02,
            max_slope_tan: 0.6,
            min_clearance: 0.4,
        };
        let mut short_budget = SupportQueryBudget::new(10)?;
        assert!(matches!(
            SceneNavigationGrid::build(&scene, settings, 9, 8, &mut short_budget),
            Err(SceneNavigationError::Physics(PhysicsError::SweepBudget))
        ));
        assert_eq!(short_budget.remaining(), 10);
        let grid =
            SceneNavigationGrid::build(&scene, settings, 9, 8, &mut SupportQueryBudget::new(128)?)?;
        let path = grid.waypoints(Cell { x: 0, y: 0 }, Cell { x: 2, y: 0 }, 9)?;
        assert_eq!(path.len(), 7);
        assert!(path.contains(&DVec3::new(1.5, 0., 2.5)));
        assert!(matches!(
            grid.waypoints(Cell { x: 0, y: 0 }, Cell { x: 1, y: 1 }, 9),
            Err(NavigationError::BlockedEndpoint)
        ));

        let mut physics = CharacterPhysics::new(&scene, 1, 8);
        let mut input = crate::player_input()?;
        let mut followers =
            [grid.follower(&scene, player, Cell { x: 0, y: 0 }, Cell { x: 2, y: 0 }, 9)?];
        let blocker = spawn_test_collider(&mut scene, Vec3::new(0.5, 0.6, 1.), [0.4, 0.6, 0.1])?;
        for _ in 0..120 {
            step_navigation_followers(
                &mut physics,
                &mut scene,
                &mut input,
                1. / 60.,
                &mut followers,
            )?;
        }
        assert!(!followers[0].is_finished());
        assert_eq!(followers[0].next, 1);
        assert!(scene.local(player)?.translation.z < 0.71);
        assert!(
            step_navigation_followers(
                &mut physics,
                &mut scene,
                &mut input,
                f64::NAN,
                &mut followers
            )
            .is_err()
        );
        assert_eq!(followers[0].next, 1);

        scene.remove_component::<BoxCollider>(blocker)?;
        for _ in 0..610 {
            step_navigation_followers(
                &mut physics,
                &mut scene,
                &mut input,
                1. / 60.,
                &mut followers,
            )?;
        }
        assert!(followers[0].is_finished());
        let position = scene.local(player)?.translation;
        assert!((position.x - 2.5).abs() < 1e-4);
        assert!((position.z - 0.5).abs() < 1e-4);
        Ok(())
    }

    #[test]
    fn follower_from_route_infers_progress_and_rebinds_replanned_waypoints()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(8);
        let owner = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(0.5, 0.1, 0.5),
                ..Default::default()
            },
        )?;
        let route = NpcRoute::new(vec![[0.5, 0.0, 0.5], [1.5, 0.0, 0.5], [2.5, 0.0, 0.5]])?;
        assert!(matches!(
            NavigationFollower::from_route(&scene, owner, &route),
            Err(SceneNavigationError::Physics(PhysicsError::InvalidMotion))
        ));
        scene.insert_component(
            owner,
            CharacterBody {
                half_extents: [0.1; 3],
                speed: 3.,
                ..Default::default()
            },
        )?;
        let follower = NavigationFollower::from_route(&scene, owner, &route)?;
        assert_eq!(follower.owner(), owner);
        assert_eq!(follower.next, 1, "the start waypoint is already reached");
        assert!(!follower.is_finished());
        scene.set_local(
            owner,
            Transform {
                translation: Vec3::new(1.9, 0.1, 0.5),
                ..Default::default()
            },
        )?;
        let mut follower = NavigationFollower::from_route(&scene, owner, &route)?;
        assert_eq!(follower.next, 2, "adoption infers progress from position");
        let foreign = SceneGraph::new(8);
        assert!(matches!(
            follower.rebind_route(&foreign, &route),
            Err(SceneNavigationError::Physics(PhysicsError::InvalidMotion))
        ));
        assert!(follower.rebind_route(&scene, &route)?);
        assert_eq!(follower.next, 2);
        let replanned = NpcRoute::new(vec![[1.9, 0.0, 0.5], [1.9, 0.0, 1.5], [2.5, 0.0, 1.5]])?;
        assert!(!follower.rebind_route(&scene, &replanned)?);
        assert_eq!(follower.next, 1);
        let invalid_owner = scene.spawn(None, Transform::default())?;
        scene.insert_component(invalid_owner, CharacterBody::default())?;
        scene.insert_component(
            invalid_owner,
            NavAgentElement {
                speed: 0.0,
                ..Default::default()
            },
        )?;
        assert!(matches!(
            NavigationFollower::from_route(&scene, invalid_owner, &route),
            Err(SceneNavigationError::AuthoredNavAgent)
        ));
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "covers parity, owner admission rejections, conflict, invalid descriptors and blocked goals"
    )]
    #[test]
    fn destination_plan_route_matches_grid_preparation_and_rejects_blocked_goals()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(8);
        spawn_test_collider(&mut scene, Vec3::new(1., -0.25, 0.5), [1., 0.25, 0.5])?;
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
                speed: 3.,
                ..Default::default()
            },
        )?;
        let destination = NpcDestination {
            origin: [0.; 2],
            cells: [2, 1],
            cell_size: 1.,
            floor_y: [-0.1, 0.2],
            max_step_height: 0.02,
            max_slope_tan: 0.6,
            min_clearance: 0.4,
            goal: [1.5, 0.5],
            group: None,
            area_filter: None,
            cost_overrides: Default::default(),
        };
        let mut budget = SupportQueryBudget::new(128)?;
        let waypoints = destination.plan_route(&scene, owner, 8, &mut budget)?;
        assert_eq!(
            waypoints,
            vec![DVec3::new(0.5, 0., 0.5), DVec3::new(1.5, 0., 0.5)]
        );
        scene.insert_component(owner, destination.clone())?;
        let mut prepare_budget = SupportQueryBudget::new(128)?;
        let routes = prepare_npc_routes(&scene, 8, &mut prepare_budget)?;
        assert_eq!(routes.len(), 1);
        assert_eq!(routes[0].0, owner);
        let wired: Vec<[f64; 3]> =
            serde_json::from_value(serde_json::to_value(&routes[0].1)?["waypoints"].clone())?;
        assert_eq!(
            wired,
            waypoints.iter().map(DVec3::to_array).collect::<Vec<_>>()
        );

        let bodyless = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(0.5, 0.1, 0.5),
                ..Default::default()
            },
        )?;
        assert!(matches!(
            destination.plan_route(&scene, bodyless, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::Physics(PhysicsError::InvalidMotion))
        ));
        let routed_owner = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(0.5, 0.1, 0.5),
                ..Default::default()
            },
        )?;
        scene.insert_component(
            routed_owner,
            CharacterBody {
                half_extents: [0.1; 3],
                speed: 3.,
                ..Default::default()
            },
        )?;
        scene.insert_component(routed_owner, NpcRoute::new(vec![[0.5, 0., 0.5]])?)?;
        assert!(matches!(
            destination.plan_route(&scene, routed_owner, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::Physics(PhysicsError::InvalidMotion))
        ));
        scene.insert_component(
            owner,
            NpcNavMeshDestination {
                goal: [0.5, 0.1, 0.5],
                area_filter: None,
                cost_overrides: Default::default(),
            },
        )?;
        assert!(matches!(
            destination.plan_route(&scene, owner, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::ConflictingNavigationDestinations)
        ));
        scene.remove_component::<NpcNavMeshDestination>(owner)?;
        let mut invalid = destination.clone();
        invalid.cells = [0, 1];
        assert!(matches!(
            invalid.plan_route(&scene, owner, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::Physics(PhysicsError::InvalidMotion))
        ));
        let bad_polygon = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            bad_polygon,
            NavPolygonElement {
                vertices: vec![[0., 0., 0.], [1., 0., 0.], [0.25, 0., 0.25], [0., 0., 1.]],
            },
        )?;
        assert!(matches!(
            destination.plan_route(&scene, owner, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::AuthoredPolygon)
        ));

        let mut blocked = SceneGraph::new(8);
        spawn_test_collider(&mut blocked, Vec3::new(0.5, -0.25, 0.5), [0.5, 0.25, 0.5])?;
        let blocked_owner = blocked.spawn(
            None,
            Transform {
                translation: Vec3::new(0.5, 0.1, 0.5),
                ..Default::default()
            },
        )?;
        blocked.insert_component(
            blocked_owner,
            CharacterBody {
                half_extents: [0.1; 3],
                speed: 3.,
                ..Default::default()
            },
        )?;
        assert!(matches!(
            destination.plan_route(
                &blocked,
                blocked_owner,
                8,
                &mut SupportQueryBudget::new(128)?
            ),
            Err(SceneNavigationError::Navigation(
                NavigationError::BlockedEndpoint
            ))
        ));
        Ok(())
    }

    #[test]
    fn authored_grid_links_cross_blocked_walls_and_match_route_preparation()
    -> Result<(), Box<dyn std::error::Error>> {
        let (mut scene, owner) = walled_grid_scene()?;
        let destination = grid_destination([3, 1], [2.5, 0.5]);
        scene.insert_component(owner, destination.clone())?;
        let token = scene.change_token();
        assert!(matches!(
            destination.plan_route(&scene, owner, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::Navigation(
                NavigationError::Unreachable
            ))
        ));
        assert!(matches!(
            prepare_npc_routes(&scene, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::Navigation(
                NavigationError::Unreachable
            ))
        ));
        assert_eq!(scene.change_token(), token);

        let link = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            link,
            NavLinkElement {
                from: [0.5, 0.0, 0.5],
                to: [2.5, 0.0, 0.5],
                cost: 2.0,
                bidirectional: true,
                ..NavLinkElement::default()
            },
        )?;
        scene.set_active(link, false)?;
        assert!(matches!(
            prepare_npc_routes(&scene, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::Navigation(
                NavigationError::Unreachable
            ))
        ));
        scene.set_active(link, true)?;
        let waypoints =
            destination.plan_route(&scene, owner, 8, &mut SupportQueryBudget::new(128)?)?;
        assert_eq!(waypoints, route_points(&[[0.5, 0.0, 0.5], [2.5, 0.0, 0.5]]));
        let mut budget = SupportQueryBudget::new(128)?;
        let plain = prepare_npc_routes(&scene, 8, &mut budget)?;
        let mut budget = SupportQueryBudget::new(128)?;
        let resolved = prepare_npc_routes_with_resolver(&scene, 8, &mut budget, |_| None)?;
        assert_eq!(plain, resolved);
        assert_eq!(plain.len(), 1);
        assert_eq!(plain[0].0, owner);
        assert_eq!(
            route_waypoints(&plain[0].1)?,
            waypoints.iter().map(DVec3::to_array).collect::<Vec<_>>()
        );
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "covers link direction, cached grid reuse, reapply rejection and link counts"
    )]
    #[test]
    fn authored_grid_links_respect_direction_and_are_applied_once_per_cached_grid()
    -> Result<(), Box<dyn std::error::Error>> {
        let (mut scene, owner) = walled_grid_scene()?;
        let forward = grid_destination([3, 1], [2.5, 0.5]);
        scene.insert_component(owner, forward.clone())?;
        let link = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            link,
            NavLinkElement {
                from: [0.5, 0.0, 0.5],
                to: [2.5, 0.0, 0.5],
                cost: 2.0,
                bidirectional: false,
                ..NavLinkElement::default()
            },
        )?;
        assert!(
            forward
                .plan_route(&scene, owner, 8, &mut SupportQueryBudget::new(128)?)
                .is_ok()
        );
        assert_eq!(
            prepare_npc_routes(&scene, 8, &mut SupportQueryBudget::new(128)?)?.len(),
            1
        );

        let reverse = grid_destination([3, 1], [0.5, 0.5]);
        scene.set_local(
            owner,
            Transform {
                translation: Vec3::new(2.5, 0.1, 0.5),
                ..Default::default()
            },
        )?;
        scene.insert_component(owner, reverse.clone())?;
        assert!(matches!(
            reverse.plan_route(&scene, owner, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::Navigation(
                NavigationError::Unreachable
            ))
        ));
        assert!(matches!(
            prepare_npc_routes(&scene, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::Navigation(
                NavigationError::Unreachable
            ))
        ));
        scene.insert_component(
            link,
            NavLinkElement {
                from: [0.5, 0.0, 0.5],
                to: [2.5, 0.0, 0.5],
                cost: 2.0,
                bidirectional: true,
                ..NavLinkElement::default()
            },
        )?;
        assert_eq!(
            reverse.plan_route(&scene, owner, 8, &mut SupportQueryBudget::new(128)?)?,
            route_points(&[[2.5, 0.0, 0.5], [0.5, 0.0, 0.5]])
        );

        let second = grid_route_owner(&mut scene, Vec3::new(0.5, 0.1, 0.5))?;
        scene.insert_component(second, forward)?;
        let mut budget = SupportQueryBudget::new(128)?;
        let routes = prepare_npc_routes(&scene, 8, &mut budget)?;
        assert_eq!(routes.len(), 2);
        let reverse_route = routes
            .iter()
            .find(|(id, _)| *id == owner)
            .expect("reverse route");
        let forward_route = routes
            .iter()
            .find(|(id, _)| *id == second)
            .expect("forward route");
        assert_eq!(
            route_waypoints(&reverse_route.1)?,
            [[2.5, 0.0, 0.5], [0.5, 0.0, 0.5]]
        );
        assert_eq!(
            route_waypoints(&forward_route.1)?,
            [[0.5, 0.0, 0.5], [2.5, 0.0, 0.5]]
        );

        let settings = SceneNavigationSettings {
            origin: DVec2::ZERO,
            width: 3,
            depth: 1,
            cell_size: 1.0,
            floor_y: [-0.1, 0.2],
            max_step_height: 0.02,
            max_slope_tan: 0.6,
            min_clearance: 0.4,
        };
        let mut cached = Vec::new();
        let mut budget = SupportQueryBudget::new(128)?;
        let resolved = ResolvedGridSettings {
            settings,
            agent_radius: 0.0,
            area_filter: Default::default(),
            cost_overrides: Default::default(),
            agent_group: None,
            ledge_drop_height: 0.0,
            max_jump_across_distance: 0.0,
            min_region_area: 0.0,
        };
        let first = cached_grid(&mut cached, &scene, &resolved, 8, &mut budget)?;
        assert_eq!(first.link_count(), 1);
        let second = cached_grid(&mut cached, &scene, &resolved, 8, &mut budget)?;
        assert_eq!(second.link_count(), 1);
        assert_eq!(cached.len(), 1);
        assert!(matches!(
            cached[0].add_authored_links(&scene, SceneNavigationGrid::MAX_AUTHORED_LINKS),
            Err(SceneNavigationError::AuthoredLink)
        ));
        assert_eq!(cached[0].link_count(), 1);
        Ok(())
    }

    #[test]
    fn authored_grid_link_cost_selects_between_link_and_walked_route()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(16);
        spawn_test_collider(&mut scene, Vec3::new(1.5, -0.25, 0.5), [1.5, 0.25, 0.5])?;
        let owner = grid_route_owner(&mut scene, Vec3::new(0.5, 0.1, 0.5))?;
        let destination = grid_destination([3, 1], [2.5, 0.5]);
        scene.insert_component(owner, destination.clone())?;
        let link = scene.spawn(None, Transform::default())?;
        let mut budget = SupportQueryBudget::new(128)?;
        let walked = prepare_npc_routes(&scene, 8, &mut budget)?;
        assert_eq!(
            route_waypoints(&walked[0].1)?,
            [[0.5, 0.0, 0.5], [1.5, 0.0, 0.5], [2.5, 0.0, 0.5]]
        );

        scene.insert_component(
            link,
            NavLinkElement {
                from: [0.5, 0.0, 0.5],
                to: [2.5, 0.0, 0.5],
                cost: 1.0,
                bidirectional: true,
                ..NavLinkElement::default()
            },
        )?;
        assert_eq!(
            destination.plan_route(&scene, owner, 8, &mut SupportQueryBudget::new(128)?)?,
            route_points(&[[0.5, 0.0, 0.5], [2.5, 0.0, 0.5]])
        );
        let mut budget = SupportQueryBudget::new(128)?;
        let linked = prepare_npc_routes(&scene, 8, &mut budget)?;
        assert_eq!(
            route_waypoints(&linked[0].1)?,
            [[0.5, 0.0, 0.5], [2.5, 0.0, 0.5]]
        );

        scene.insert_component(
            link,
            NavLinkElement {
                from: [0.5, 0.0, 0.5],
                to: [2.5, 0.0, 0.5],
                cost: 3.0,
                bidirectional: true,
                ..NavLinkElement::default()
            },
        )?;
        assert_eq!(
            destination.plan_route(&scene, owner, 8, &mut SupportQueryBudget::new(128)?)?,
            route_points(&[[0.5, 0.0, 0.5], [1.5, 0.0, 0.5], [2.5, 0.0, 0.5]])
        );
        let mut budget = SupportQueryBudget::new(128)?;
        let detour = prepare_npc_routes(&scene, 8, &mut budget)?;
        assert_eq!(
            route_waypoints(&detour[0].1)?,
            [[0.5, 0.0, 0.5], [1.5, 0.0, 0.5], [2.5, 0.0, 0.5]]
        );
        Ok(())
    }

    #[test]
    fn grid_route_preparation_rejects_invalid_authored_links()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(16);
        spawn_test_collider(&mut scene, Vec3::new(1.5, -0.25, 0.5), [1.5, 0.25, 0.5])?;
        let owner = grid_route_owner(&mut scene, Vec3::new(0.5, 0.1, 0.5))?;
        let destination = grid_destination([3, 1], [2.5, 0.5]);
        scene.insert_component(owner, destination.clone())?;
        let link = scene.spawn(None, Transform::default())?;
        let valid = NavLinkElement {
            from: [0.5, 0.0, 0.5],
            to: [2.5, 0.0, 0.5],
            cost: 2.0,
            bidirectional: true,
            ..NavLinkElement::default()
        };
        for invalid in [
            NavLinkElement {
                cost: 0.5,
                ..valid.clone()
            },
            NavLinkElement {
                from: [0.5, 0.0, 0.5],
                to: [0.5, 0.0, 0.5],
                ..valid.clone()
            },
            NavLinkElement {
                from: [f32::NAN, 0.0, 0.0],
                ..valid.clone()
            },
            NavLinkElement {
                from: [0.1, 0.0, 0.1],
                to: [0.9, 0.0, 0.9],
                ..valid.clone()
            },
            NavLinkElement {
                from: [9.0, 0.0, 0.5],
                ..valid.clone()
            },
        ] {
            scene.insert_component(link, invalid)?;
            let token = scene.change_token();
            assert!(matches!(
                destination.plan_route(&scene, owner, 8, &mut SupportQueryBudget::new(128)?),
                Err(SceneNavigationError::AuthoredLink)
            ));
            assert!(matches!(
                prepare_npc_routes(&scene, 8, &mut SupportQueryBudget::new(128)?),
                Err(SceneNavigationError::AuthoredLink)
            ));
            assert_eq!(scene.change_token(), token);
        }
        let duplicate = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            link,
            NavLinkElement {
                bidirectional: false,
                ..valid.clone()
            },
        )?;
        scene.insert_component(
            duplicate,
            NavLinkElement {
                from: valid.to,
                to: valid.from,
                bidirectional: false,
                ..valid.clone()
            },
        )?;
        assert!(matches!(
            destination.plan_route(&scene, owner, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::AuthoredLink)
        ));
        assert!(matches!(
            prepare_npc_routes(&scene, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::AuthoredLink)
        ));
        scene.remove_component::<NavLinkElement>(duplicate)?;
        assert!(
            destination
                .plan_route(&scene, owner, 8, &mut SupportQueryBudget::new(128)?)
                .is_ok()
        );
        Ok(())
    }

    #[test]
    fn grid_route_preparation_rejects_over_capacity_authored_links()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(300);
        spawn_test_collider(&mut scene, Vec3::new(10.0, -0.25, 10.0), [10.0, 0.25, 10.0])?;
        let owner = grid_route_owner(&mut scene, Vec3::new(0.5, 0.1, 0.5))?;
        let destination = grid_destination([20, 20], [0.5, 0.5]);
        scene.insert_component(owner, destination.clone())?;
        let center = |cell: usize| [(cell % 20) as f32 + 0.5, 0.0, (cell / 20) as f32 + 0.5];
        for index in 0..=SceneNavigationGrid::MAX_AUTHORED_LINKS {
            let (from, to) = if index < SceneNavigationGrid::MAX_AUTHORED_LINKS {
                (index, (index + 1) % SceneNavigationGrid::MAX_AUTHORED_LINKS)
            } else {
                (0, 2)
            };
            let node = scene.spawn(None, Transform::default())?;
            scene.insert_component(
                node,
                NavLinkElement {
                    from: center(from),
                    to: center(to),
                    cost: 1.0,
                    bidirectional: true,
                    ..NavLinkElement::default()
                },
            )?;
        }
        let token = scene.change_token();
        assert!(matches!(
            destination.plan_route(&scene, owner, 8, &mut SupportQueryBudget::new(65_536)?),
            Err(SceneNavigationError::AuthoredLink)
        ));
        assert!(matches!(
            prepare_npc_routes(&scene, 8, &mut SupportQueryBudget::new(65_536)?),
            Err(SceneNavigationError::AuthoredLink)
        ));
        assert_eq!(scene.change_token(), token);
        let settings = SceneNavigationSettings {
            origin: DVec2::ZERO,
            width: 20,
            depth: 20,
            cell_size: 1.0,
            floor_y: [-0.1, 0.2],
            max_step_height: 0.02,
            max_slope_tan: 0.6,
            min_clearance: 0.4,
        };
        let mut grid = SceneNavigationGrid::build(
            &scene,
            settings,
            NpcRoute::MAX_WAYPOINTS,
            8,
            &mut SupportQueryBudget::new(65_536)?,
        )?;
        assert!(matches!(
            grid.add_authored_links(&scene, usize::MAX),
            Err(SceneNavigationError::AuthoredLink)
        ));
        Ok(())
    }

    #[test]
    fn add_authored_links_rejects_duplicates_and_enforces_capacity()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(8);
        for translation in [Vec3::new(0.5, -0.25, 0.5), Vec3::new(2.5, -0.25, 0.5)] {
            spawn_test_collider(&mut scene, translation, [0.5, 0.25, 0.5])?;
        }
        let link_a = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            link_a,
            NavLinkElement {
                from: [0.5, 0.0, 0.5],
                to: [2.5, 0.0, 0.5],
                cost: 2.0,
                bidirectional: true,
                ..NavLinkElement::default()
            },
        )?;
        let link_b = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            link_b,
            NavLinkElement {
                from: [2.5, 0.0, 0.5],
                to: [0.5, 0.0, 0.5],
                cost: 2.0,
                bidirectional: false,
                ..NavLinkElement::default()
            },
        )?;
        let settings = SceneNavigationSettings {
            origin: DVec2::ZERO,
            width: 3,
            depth: 1,
            cell_size: 1.,
            floor_y: [-0.1, 0.2],
            max_step_height: 0.02,
            max_slope_tan: 0.6,
            min_clearance: 0.4,
        };
        let mut grid =
            SceneNavigationGrid::build(&scene, settings, 9, 8, &mut SupportQueryBudget::new(128)?)?;
        assert!(matches!(
            grid.add_authored_links(&scene, 4),
            Err(SceneNavigationError::AuthoredLink)
        ));
        assert!(
            grid.waypoints(Cell { x: 0, y: 0 }, Cell { x: 2, y: 0 }, 9)
                .is_err()
        );
        scene.insert_component(
            link_b,
            NavLinkElement {
                from: [0.5, 0.0, 0.5],
                to: [1.5, 0.0, 0.5],
                cost: 2.0,
                bidirectional: false,
                ..NavLinkElement::default()
            },
        )?;
        assert!(matches!(
            grid.add_authored_links(&scene, 1),
            Err(SceneNavigationError::AuthoredLink)
        ));
        assert!(
            grid.waypoints(Cell { x: 0, y: 0 }, Cell { x: 2, y: 0 }, 9)
                .is_err()
        );
        assert_eq!(grid.add_authored_links(&scene, 2)?, 2);
        assert_eq!(grid.link_count(), 2);
        assert!(matches!(
            grid.add_authored_links(&scene, 2),
            Err(SceneNavigationError::AuthoredLink)
        ));
        assert_eq!(grid.link_count(), 2);
        assert!(
            grid.waypoints(Cell { x: 0, y: 0 }, Cell { x: 2, y: 0 }, 9)
                .is_ok()
        );
        Ok(())
    }

    #[test]
    fn add_authored_links_rejects_reapply_and_manual_link_pairs()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(8);
        for translation in [Vec3::new(0.5, -0.25, 0.5), Vec3::new(2.5, -0.25, 0.5)] {
            spawn_test_collider(&mut scene, translation, [0.5, 0.25, 0.5])?;
        }
        let link = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            link,
            NavLinkElement {
                from: [0.5, 0.0, 0.5],
                to: [2.5, 0.0, 0.5],
                cost: 2.0,
                bidirectional: true,
                ..NavLinkElement::default()
            },
        )?;
        let settings = SceneNavigationSettings {
            origin: DVec2::ZERO,
            width: 3,
            depth: 1,
            cell_size: 1.0,
            floor_y: [-0.1, 0.2],
            max_step_height: 0.02,
            max_slope_tan: 0.6,
            min_clearance: 0.4,
        };
        let mut manual =
            SceneNavigationGrid::build(&scene, settings, 9, 8, &mut SupportQueryBudget::new(128)?)?;
        manual.add_off_mesh_link(NavLink::new(
            Cell { x: 0, y: 0 },
            Cell { x: 2, y: 0 },
            2.0,
            true,
        )?)?;
        assert_eq!(manual.link_count(), 1);
        assert!(matches!(
            manual.add_authored_links(&scene, 4),
            Err(SceneNavigationError::AuthoredLink)
        ));
        assert_eq!(manual.link_count(), 1);

        let mut grid =
            SceneNavigationGrid::build(&scene, settings, 9, 8, &mut SupportQueryBudget::new(128)?)?;
        assert_eq!(grid.add_authored_links(&scene, 4)?, 1);
        assert_eq!(grid.link_count(), 1);
        assert!(matches!(
            grid.add_authored_links(&scene, 4),
            Err(SceneNavigationError::AuthoredLink)
        ));
        assert_eq!(grid.link_count(), 1);
        assert!(
            grid.waypoints(Cell { x: 0, y: 0 }, Cell { x: 2, y: 0 }, 9)
                .is_ok()
        );
        Ok(())
    }

    #[test]
    fn sample_grid_cells_reports_walkability_and_bounded_budgets()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(8);
        spawn_test_collider(&mut scene, Vec3::new(1.0, -0.25, 1.0), [1.0, 0.25, 1.0])?;
        spawn_test_collider(&mut scene, Vec3::new(1.5, 1.0, 0.5), [0.5, 1.0, 0.5])?;
        let destination = grid_destination([2, 2], [0.5, 1.5]);
        let mut budget = SupportQueryBudget::new(128)?;
        let samples = destination.sample_grid_cells(&scene, 8, &mut budget)?;
        assert_eq!(samples.len(), 4);
        assert!(samples[0].is_some_and(|elevation| elevation.abs() < 1e-5));
        assert!(samples[1].is_none());
        assert!(samples[2].is_some());
        assert!(samples[3].is_some());
        assert!(matches!(
            destination.sample_grid_cells(&scene, 1, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::Physics(PhysicsError::Capacity))
        ));
        assert!(matches!(
            destination.sample_grid_cells(&scene, 8, &mut SupportQueryBudget::new(3)?),
            Err(SceneNavigationError::Physics(PhysicsError::SweepBudget))
        ));
        let mut invalid = destination.clone();
        invalid.cells = [0, 1];
        assert!(matches!(
            invalid.sample_grid_cells(&scene, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::Physics(PhysicsError::InvalidMotion))
        ));
        invalid = destination.clone();
        invalid.cells = [33, 32];
        assert!(matches!(
            invalid.sample_grid_cells(&scene, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::Physics(PhysicsError::InvalidMotion))
        ));
        let outside = grid_destination([2, 2], [5.0, 0.5]);
        let mut budget = SupportQueryBudget::new(128)?;
        assert_eq!(outside.sample_grid_cells(&scene, 8, &mut budget)?.len(), 4);
        Ok(())
    }

    fn spawn_group(
        scene: &mut SceneGraph,
        group: NavGroupElement,
    ) -> Result<NodeId, Box<dyn std::error::Error>> {
        let node = scene.spawn(None, Transform::default())?;
        scene.insert_component(node, group)?;
        Ok(node)
    }

    fn group(
        name: &str,
        height: f32,
        max_climb_height: f32,
        max_slope_degrees: f32,
        radius: f32,
    ) -> NavGroupElement {
        NavGroupElement {
            name: name.into(),
            height,
            max_climb_height,
            max_slope_degrees,
            radius,
            ..NavGroupElement::default()
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "covers group validation, duplicate/limit rejection, legacy roundtrip and mapping"
    )]
    #[test]
    fn nav_group_validation_metadata_and_legacy_destination_roundtrip()
    -> Result<(), Box<dyn std::error::Error>> {
        let valid = group("guard", 1.8, 0.35, 45.0, 0.4);
        assert!(valid.valid());
        assert!((valid.max_slope_tan() - 1.0).abs() < 1e-5);
        let json = serde_json::to_value(&valid)?;
        assert_eq!(json["name"], "guard");
        assert_eq!(json["max_slope_degrees"], 45.0);
        assert_eq!(serde_json::from_value::<NavGroupElement>(json)?, valid);
        assert!(NavGroupElement::valid_name("guard-01.a_B"));
        for name in ["", "bad name", "bad/name", &"a".repeat(65)] {
            assert!(!NavGroupElement::valid_name(name), "name {name:?}");
        }
        let invalid_groups = vec![
            NavGroupElement {
                name: String::new(),
                ..valid.clone()
            },
            NavGroupElement {
                height: f32::NAN,
                ..valid.clone()
            },
            NavGroupElement {
                height: 0.0,
                ..valid.clone()
            },
            NavGroupElement {
                height: MAX_NAV_GROUP_HEIGHT + 1.0,
                ..valid.clone()
            },
            NavGroupElement {
                max_climb_height: -0.1,
                ..valid.clone()
            },
            NavGroupElement {
                max_climb_height: valid.height + 0.1,
                ..valid.clone()
            },
            NavGroupElement {
                max_slope_degrees: 0.0,
                ..valid.clone()
            },
            NavGroupElement {
                max_slope_degrees: 90.0,
                ..valid.clone()
            },
            NavGroupElement {
                max_slope_degrees: f32::INFINITY,
                ..valid.clone()
            },
            NavGroupElement {
                radius: -0.1,
                ..valid.clone()
            },
            NavGroupElement {
                radius: MAX_NAV_GROUP_RADIUS + 1.0,
                ..valid.clone()
            },
        ];
        for invalid in invalid_groups {
            assert!(!invalid.valid(), "{invalid:?}");
        }

        let mut duplicate = SceneGraph::new(8);
        spawn_group(&mut duplicate, group("dup", 1.8, 0.3, 45.0, 0.4))?;
        spawn_group(&mut duplicate, group("dup", 1.8, 0.3, 45.0, 0.4))?;
        assert!(matches!(
            validate_navigation_metadata(&duplicate),
            Err(SceneNavigationError::AuthoredNavGroup)
        ));
        let mut many = SceneGraph::new(32);
        for index in 0..=MAX_NAV_GROUPS {
            spawn_group(
                &mut many,
                group(&format!("group-{index}"), 1.8, 0.3, 45.0, 0.4),
            )?;
        }
        assert!(matches!(
            validate_navigation_metadata(&many),
            Err(SceneNavigationError::AuthoredNavGroup)
        ));

        let legacy_json = serde_json::json!({
            "origin": [0.0, 0.0],
            "cells": [2, 1],
            "cell_size": 1.0,
            "floor_y": [-0.1, 0.2],
            "max_step_height": 0.02,
            "max_slope_tan": 0.6,
            "min_clearance": 0.4,
            "goal": [1.5, 0.5]
        });
        let legacy: NpcDestination = serde_json::from_value(legacy_json.clone())?;
        assert_eq!(legacy.group, None);
        let legacy_serialized = serde_json::to_value(&legacy)?;
        assert!(!legacy_serialized.as_object().unwrap().contains_key("group"));
        assert_eq!(
            serde_json::from_value::<NpcDestination>(legacy_serialized)?,
            legacy
        );
        let mut grouped = legacy.clone();
        grouped.group = Some("guard".into());
        let grouped_json = serde_json::to_value(&grouped)?;
        assert_eq!(grouped_json["group"], "guard");
        assert_eq!(
            serde_json::from_value::<NpcDestination>(grouped_json)?,
            grouped
        );

        let mut map_scene = SceneGraph::new(8);
        spawn_group(&mut map_scene, valid.clone())?;
        let mut destination = grid_destination([2, 1], [1.5, 0.5]);
        destination.group = Some("guard".into());
        let resolved = destination.resolved_settings(&map_scene)?;
        assert_eq!(resolved.settings.max_step_height, 0.35);
        assert_eq!(resolved.settings.min_clearance, 1.8);
        assert!((resolved.settings.max_slope_tan - 45.0_f32.to_radians().tan()).abs() < 1e-6);
        assert_eq!(resolved.agent_radius, 0.4);

        destination.group = Some("ghost".into());
        assert!(matches!(
            destination.resolved_settings(&map_scene),
            Err(SceneNavigationError::UnknownNavGroup)
        ));
        let inactive = spawn_group(&mut map_scene, group("inactive", 1.8, 0.3, 45.0, 0.4))?;
        map_scene.set_active(inactive, false)?;
        destination.group = Some("inactive".into());
        assert!(matches!(
            destination.resolved_settings(&map_scene),
            Err(SceneNavigationError::UnknownNavGroup)
        ));
        let destination_node = map_scene.spawn(None, Transform::default())?;
        map_scene.insert_component(destination_node, destination.clone())?;
        assert!(matches!(
            validate_navigation_metadata(&map_scene),
            Err(SceneNavigationError::UnknownNavGroup)
        ));
        Ok(())
    }

    #[test]
    fn unknown_group_and_invalid_group_descriptors_are_rejected_for_grid_routes()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(16);
        spawn_test_collider(&mut scene, Vec3::new(1.5, -0.25, 0.5), [1.5, 0.25, 0.5])?;
        let owner = grid_route_owner(&mut scene, Vec3::new(0.5, 0.1, 0.5))?;
        let mut destination = grid_destination([3, 1], [2.5, 0.5]);
        destination.group = Some("ghost".into());
        assert!(matches!(
            destination.plan_route(&scene, owner, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::UnknownNavGroup)
        ));
        scene.insert_component(owner, destination.clone())?;
        assert!(matches!(
            prepare_npc_routes(&scene, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::UnknownNavGroup)
        ));
        assert!(matches!(
            destination.sample_grid_cells(&scene, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::UnknownNavGroup)
        ));

        let invalid_group = spawn_group(
            &mut scene,
            NavGroupElement {
                height: f32::NAN,
                ..group("broken", 1.8, 0.3, 45.0, 0.4)
            },
        )?;
        destination.group = None;
        scene.insert_component(owner, destination.clone())?;
        assert!(matches!(
            destination.plan_route(&scene, owner, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::AuthoredNavGroup)
        ));
        assert!(matches!(
            prepare_npc_routes(&scene, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::AuthoredNavGroup)
        ));
        assert!(matches!(
            destination.sample_grid_cells(&scene, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::AuthoredNavGroup)
        ));
        scene.set_active(invalid_group, false)?;
        assert!(matches!(
            prepare_npc_routes(&scene, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::AuthoredNavGroup)
        ));
        Ok(())
    }

    #[test]
    fn nav_group_height_overrides_clearance_for_planning_sampling_and_preparation()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(16);
        spawn_test_collider(&mut scene, Vec3::new(1.5, -0.25, 1.5), [1.5, 0.25, 1.5])?;
        spawn_test_collider(&mut scene, Vec3::new(1.5, 1.0, 0.5), [0.5, 0.5, 0.5])?;
        let owner = grid_route_owner(&mut scene, Vec3::new(0.5, 0.1, 0.5))?;
        let group_node = spawn_group(&mut scene, group("low", 0.4, 0.02, 30.0, 0.0))?;
        let destination = grid_destination([3, 2], [2.5, 0.5]);
        let inline =
            destination.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(1024)?)?;
        assert_eq!(
            inline,
            route_points(&[[0.5, 0.0, 0.5], [1.5, 0.0, 0.5], [2.5, 0.0, 0.5]])
        );
        scene
            .component_mut::<NavGroupElement>(group_node)?
            .expect("group")
            .height = 1.0;
        let mut grouped = destination.clone();
        grouped.group = Some("low".into());
        scene.insert_component(owner, grouped.clone())?;
        let waypoints =
            grouped.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(1024)?)?;
        assert!(!waypoints.contains(&DVec3::new(1.5, 0.0, 0.5)));
        assert!(waypoints.len() > inline.len());
        let prepared = prepare_npc_routes(&scene, 16, &mut SupportQueryBudget::new(1024)?)?;
        assert_eq!(prepared.len(), 1);
        assert_eq!(
            route_waypoints(&prepared[0].1)?,
            waypoints.iter().map(DVec3::to_array).collect::<Vec<_>>()
        );
        let samples = grouped.sample_grid_cells(&scene, 16, &mut SupportQueryBudget::new(1024)?)?;
        assert_eq!(samples.len(), 6);
        assert!(samples[1].is_none());
        assert!(samples[0].is_some());
        assert!(samples[3].is_some());

        scene
            .component_mut::<NavGroupElement>(group_node)?
            .expect("group")
            .height = 0.4;
        let restored =
            grouped.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(1024)?)?;
        assert_eq!(restored, inline);
        let inline_samples =
            destination.sample_grid_cells(&scene, 16, &mut SupportQueryBudget::new(1024)?)?;
        assert!(inline_samples.iter().all(Option::is_some));
        Ok(())
    }

    #[test]
    fn nav_group_climb_and_slope_override_grid_movement() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut scene = SceneGraph::new(8);
        spawn_test_collider(&mut scene, Vec3::new(0.5, -0.25, 0.5), [0.5, 0.25, 0.5])?;
        spawn_test_collider(&mut scene, Vec3::new(1.5, 0.05, 0.5), [0.5, 0.25, 0.5])?;
        let owner = grid_route_owner(&mut scene, Vec3::new(0.5, 0.1, 0.5))?;
        let group_node = spawn_group(&mut scene, group("climber", 0.4, 0.4, 45.0, 0.0))?;
        let destination = NpcDestination {
            origin: [0.0, 0.0],
            cells: [2, 1],
            cell_size: 1.0,
            floor_y: [-0.1, 0.5],
            max_step_height: 0.1,
            max_slope_tan: 0.6,
            min_clearance: 0.4,
            goal: [1.5, 0.5],
            group: Some("climber".into()),
            area_filter: None,
            cost_overrides: Default::default(),
        };
        let route = destination.plan_route(&scene, owner, 8, &mut SupportQueryBudget::new(256)?)?;
        assert_eq!(route.len(), 2);
        assert_eq!(route[0], DVec3::new(0.5, 0.0, 0.5));
        assert!((route[1] - DVec3::new(1.5, 0.3, 0.5)).length() < 1e-5);
        scene
            .component_mut::<NavGroupElement>(group_node)?
            .expect("group")
            .max_climb_height = 0.2;
        assert!(matches!(
            destination.plan_route(&scene, owner, 8, &mut SupportQueryBudget::new(256)?),
            Err(SceneNavigationError::Navigation(
                NavigationError::Unreachable
            ))
        ));
        scene
            .component_mut::<NavGroupElement>(group_node)?
            .expect("group")
            .max_climb_height = 0.4;
        scene
            .component_mut::<NavGroupElement>(group_node)?
            .expect("group")
            .max_slope_degrees = 10.0;
        assert!(matches!(
            destination.plan_route(&scene, owner, 8, &mut SupportQueryBudget::new(256)?),
            Err(SceneNavigationError::Navigation(
                NavigationError::Unreachable
            ))
        ));
        Ok(())
    }

    #[test]
    fn nav_group_radius_inflates_blocked_grid_cells() -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(40);
        for z in 0..5 {
            for x in 0..5 {
                if (x, z) == (2, 2) {
                    continue;
                }
                spawn_test_collider(
                    &mut scene,
                    Vec3::new(x as f32 + 0.5, -0.25, z as f32 + 0.5),
                    [0.5, 0.25, 0.5],
                )?;
            }
        }
        let owner = grid_route_owner(&mut scene, Vec3::new(0.5, 0.1, 2.5))?;
        spawn_group(&mut scene, group("wide", 0.4, 0.02, 45.0, 1.0))?;
        let mut destination = grid_destination([5, 5], [4.5, 2.5]);
        destination.group = Some("wide".into());
        let wide =
            destination.plan_route(&scene, owner, 40, &mut SupportQueryBudget::new(65_536)?)?;
        assert!(
            wide.iter().all(|point| {
                !(point.x > 1.0 && point.x < 4.0 && point.z > 1.0 && point.z < 4.0)
            })
        );
        assert!(
            wide.iter()
                .any(|point| (point.z - 0.5).abs() < 1e-5 || (point.z - 4.5).abs() < 1e-5)
        );
        destination.group = None;
        let narrow =
            destination.plan_route(&scene, owner, 40, &mut SupportQueryBudget::new(65_536)?)?;
        assert!(
            narrow
                .iter()
                .any(|point| { point.x > 1.0 && point.x < 4.0 && point.z > 1.0 && point.z < 4.0 })
        );
        Ok(())
    }

    #[test]
    fn nav_bounds_constrain_grid_sampling_endpoints_and_validation()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(16);
        spawn_test_collider(&mut scene, Vec3::new(1.5, -0.25, 0.5), [1.5, 0.25, 0.5])?;
        let owner = grid_route_owner(&mut scene, Vec3::new(0.5, 0.1, 0.5))?;
        let destination = grid_destination([3, 1], [2.5, 0.5]);
        let bounds_node = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            bounds_node,
            NavBoundsElement {
                min: [0.0, -1.0, 0.0],
                max: [2.0, 1.0, 1.0],
            },
        )?;
        let samples =
            destination.sample_grid_cells(&scene, 16, &mut SupportQueryBudget::new(1024)?)?;
        assert_eq!(samples.len(), 3);
        assert!(samples[0].is_some());
        assert!(samples[1].is_some());
        assert!(samples[2].is_none());
        assert!(matches!(
            destination.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(1024)?),
            Err(SceneNavigationError::Region)
        ));
        let mut inside = destination.clone();
        inside.goal = [1.5, 0.5];
        scene.insert_component(owner, destination.clone())?;
        assert!(matches!(
            prepare_npc_routes(&scene, 16, &mut SupportQueryBudget::new(1024)?),
            Err(SceneNavigationError::Region)
        ));
        scene.insert_component(owner, inside.clone())?;
        assert!(
            inside
                .plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(1024)?)?
                .len()
                >= 2
        );

        scene.set_active(bounds_node, false)?;
        let all = destination.sample_grid_cells(&scene, 16, &mut SupportQueryBudget::new(1024)?)?;
        assert!(all.iter().all(Option::is_some));
        assert!(
            destination
                .plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(1024)?)?
                .len()
                >= 3
        );
        scene.insert_component(
            bounds_node,
            NavBoundsElement {
                min: [0.0, 0.0, 0.0],
                max: [0.0, 1.0, 1.0],
            },
        )?;
        assert!(matches!(
            validate_navigation_metadata(&scene),
            Err(SceneNavigationError::AuthoredNavBounds)
        ));
        scene.insert_component(
            bounds_node,
            NavBoundsElement {
                min: [0.0, -1.0, 0.0],
                max: [2.0, 1.0, 1.0],
            },
        )?;
        scene.set_active(bounds_node, true)?;
        let second = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            second,
            NavBoundsElement {
                min: [-1.0, -1.0, -1.0],
                max: [3.0, 1.0, 2.0],
            },
        )?;
        assert!(matches!(
            validate_navigation_metadata(&scene),
            Err(SceneNavigationError::ConflictingNavBounds)
        ));
        assert!(matches!(
            inside.sample_grid_cells(&scene, 16, &mut SupportQueryBudget::new(1024)?),
            Err(SceneNavigationError::ConflictingNavBounds)
        ));
        Ok(())
    }

    #[test]
    fn destination_area_filter_is_serde_optional_and_legacy_roundtrips_unchanged()
    -> Result<(), Box<dyn std::error::Error>> {
        let legacy_grid = serde_json::json!({
            "origin": [0.0, 0.0],
            "cells": [5, 3],
            "cell_size": 1.0,
            "floor_y": [-0.1, 0.2],
            "max_step_height": 0.02,
            "max_slope_tan": 0.6,
            "min_clearance": 0.4,
            "goal": [4.5, 0.5]
        });
        let destination: NpcDestination = serde_json::from_value(legacy_grid.clone())?;
        assert_eq!(destination.area_filter, None);
        let serialized = serde_json::to_value(&destination)?;
        assert!(serialized.get("area_filter").is_none());
        assert_eq!(serialized["cells"], legacy_grid["cells"]);
        assert_eq!(serialized["goal"], legacy_grid["goal"]);
        assert_eq!(destination.goal, [4.5, 0.5]);
        let filtered: NpcDestination = serde_json::from_value(serde_json::json!({
            "origin": [0.0, 0.0],
            "cells": [5, 3],
            "cell_size": 1.0,
            "floor_y": [-0.1, 0.2],
            "max_step_height": 0.02,
            "max_slope_tan": 0.6,
            "min_clearance": 0.4,
            "goal": [4.5, 0.5],
            "area_filter": ["road"]
        }))?;
        assert_eq!(filtered.area_filter, Some(vec!["road".to_string()]));
        assert_eq!(
            serde_json::to_value(&filtered)?["area_filter"],
            serde_json::json!(["road"])
        );

        let legacy_mesh = serde_json::json!({ "goal": [1.0, 0.0, 1.0] });
        let destination: NpcNavMeshDestination = serde_json::from_value(legacy_mesh.clone())?;
        assert_eq!(destination.area_filter, None);
        assert_eq!(serde_json::to_value(&destination)?, legacy_mesh);
        let filtered: NpcNavMeshDestination = serde_json::from_value(serde_json::json!({
            "goal": [1.0, 0.0, 1.0],
            "area_filter": ["road"]
        }))?;
        assert_eq!(filtered.area_filter, Some(vec!["road".to_string()]));
        Ok(())
    }

    #[test]
    fn grid_area_cost_prefers_cheaper_detour_in_planning_preparation_and_sampling()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(32);
        spawn_test_collider(&mut scene, Vec3::new(2.5, -0.25, 1.5), [2.5, 0.25, 1.5])?;
        let owner = grid_route_owner(&mut scene, Vec3::new(0.5, 0.1, 0.5))?;
        let destination = grid_destination([5, 3], [4.5, 0.5]);
        scene.insert_component(owner, destination.clone())?;

        let baseline = prepare_npc_routes(&scene, 16, &mut SupportQueryBudget::new(4096)?)?;
        let baseline = route_waypoints(&baseline[0].1)?;
        assert_eq!(
            baseline,
            [
                [0.5, 0.0, 0.5],
                [1.5, 0.0, 0.5],
                [2.5, 0.0, 0.5],
                [3.5, 0.0, 0.5],
                [4.5, 0.0, 0.5]
            ]
        );

        let mud = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            mud,
            NavAreaElement {
                name: "mud".into(),
                cost: 50.0,
                min: [2.0, -1.0, 0.0],
                max: [3.0, 1.0, 1.0],
            },
        )?;
        let planned =
            destination.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(4096)?)?;
        let planned: Vec<[f64; 3]> = planned.into_iter().map(|point| point.to_array()).collect();
        assert!(
            !planned
                .iter()
                .any(|point| (point[0] - 2.5).abs() < 1e-6 && (point[2] - 0.5).abs() < 1e-6)
        );
        assert_eq!(planned.last().copied(), Some([4.5, 0.0, 0.5]));
        let prepared = prepare_npc_routes(&scene, 16, &mut SupportQueryBudget::new(4096)?)?;
        assert_eq!(route_waypoints(&prepared[0].1)?, planned);
        let samples =
            destination.sample_grid_cells(&scene, 16, &mut SupportQueryBudget::new(4096)?)?;
        assert!(samples.iter().all(Option::is_some));

        scene
            .component_mut::<NavAreaElement>(mud)?
            .expect("area")
            .cost = 0.0;
        assert!(matches!(
            validate_navigation_metadata(&scene),
            Err(SceneNavigationError::AuthoredNavArea)
        ));
        assert!(matches!(
            destination.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(4096)?),
            Err(SceneNavigationError::AuthoredNavArea)
        ));
        scene
            .component_mut::<NavAreaElement>(mud)?
            .expect("area")
            .cost = 50.0;
        scene.set_active(mud, false)?;
        assert_eq!(
            destination.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(4096)?)?,
            route_points(&baseline)
        );
        Ok(())
    }

    #[test]
    fn grid_area_filter_blocks_excluded_area_and_rejects_unknown_filter_names()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(32);
        spawn_test_collider(&mut scene, Vec3::new(2.5, -0.25, 1.5), [2.5, 0.25, 1.5])?;
        let owner = grid_route_owner(&mut scene, Vec3::new(0.5, 0.1, 0.5))?;
        let destination = grid_destination([5, 3], [4.5, 0.5]);
        let safe = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            safe,
            NavAreaElement {
                name: "safe".into(),
                cost: 1.0,
                min: [0.0, -1.0, 0.0],
                max: [5.0, 1.0, 3.0],
            },
        )?;
        let hazard = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            hazard,
            NavAreaElement {
                name: "hazard".into(),
                cost: 1.0,
                min: [2.0, -1.0, 0.0],
                max: [3.0, 1.0, 1.0],
            },
        )?;
        scene.insert_component(owner, destination.clone())?;

        let direct = prepare_npc_routes(&scene, 16, &mut SupportQueryBudget::new(4096)?)?;
        let direct = route_waypoints(&direct[0].1)?;
        assert!(direct.contains(&[2.5, 0.0, 0.5]));

        let mut filtered = destination.clone();
        filtered.area_filter = Some(vec!["safe".into()]);
        scene.insert_component(owner, filtered.clone())?;
        let planned =
            filtered.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(4096)?)?;
        let planned: Vec<[f64; 3]> = planned.into_iter().map(|point| point.to_array()).collect();
        assert!(
            !planned
                .iter()
                .any(|point| (point[0] - 2.5).abs() < 1e-6 && (point[2] - 0.5).abs() < 1e-6)
        );
        let prepared = prepare_npc_routes(&scene, 16, &mut SupportQueryBudget::new(4096)?)?;
        assert_eq!(route_waypoints(&prepared[0].1)?, planned);
        let samples =
            filtered.sample_grid_cells(&scene, 16, &mut SupportQueryBudget::new(4096)?)?;
        assert!(samples[0].is_some());
        assert!(samples[2].is_none(), "hazard cell must be blocked");

        let mut empty = destination.clone();
        empty.area_filter = Some(Vec::new());
        scene.insert_component(owner, empty.clone())?;
        let allowed = empty.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(4096)?)?;
        assert_eq!(allowed, route_points(&direct));

        let mut unknown = destination.clone();
        unknown.area_filter = Some(vec!["ghost".into()]);
        scene.insert_component(owner, unknown)?;
        assert!(matches!(
            validate_navigation_metadata(&scene),
            Err(SceneNavigationError::UnknownNavArea)
        ));
        assert!(matches!(
            prepare_npc_routes(&scene, 16, &mut SupportQueryBudget::new(4096)?),
            Err(SceneNavigationError::UnknownNavArea)
        ));

        let goal_hazard = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            goal_hazard,
            NavAreaElement {
                name: "goal-hazard".into(),
                cost: 1.0,
                min: [4.0, -1.0, 0.0],
                max: [5.0, 1.0, 1.0],
            },
        )?;
        scene.insert_component(owner, filtered.clone())?;
        assert!(matches!(
            filtered.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(4096)?),
            Err(SceneNavigationError::Navigation(
                NavigationError::BlockedEndpoint
            ))
        ));
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "covers defaults, legacy serde, full round-trip, boundaries and every invalid build-setting field"
    )]
    #[test]
    fn nav_group_build_settings_validate_bounds_and_keep_legacy_serde()
    -> Result<(), Box<dyn std::error::Error>> {
        use std::collections::BTreeSet;

        let legacy_json = serde_json::json!({
            "name": "guard",
            "height": 1.8,
            "max_climb_height": 0.35,
            "max_slope_degrees": 45.0,
            "radius": 0.4
        });
        let legacy: NavGroupElement = serde_json::from_value(legacy_json)?;
        assert_eq!(legacy, group("guard", 1.8, 0.35, 45.0, 0.4));
        assert_eq!(legacy.ledge_drop_height, 0.0);
        assert_eq!(legacy.max_jump_across_distance, 0.0);
        assert_eq!(legacy.min_region_area, 0.0);
        assert!(!legacy.override_voxel_size);
        assert_eq!(legacy.voxel_size, DEFAULT_NAV_GROUP_VOXEL_SIZE);
        assert!(!legacy.override_tile_size);
        assert_eq!(legacy.tile_size, DEFAULT_NAV_GROUP_TILE_SIZE);
        assert_eq!(legacy.max_job_workers, 0);
        assert!(!legacy.build_height_mesh);
        assert!(legacy.valid());
        assert!(NavGroupElement::default().valid());

        // Legacy JSON serializes back to exactly the old five keys.
        let encoded_legacy = serde_json::to_value(&legacy)?;
        assert_eq!(
            encoded_legacy
                .as_object()
                .expect("object")
                .keys()
                .map(String::as_str)
                .collect::<BTreeSet<_>>(),
            BTreeSet::from([
                "height",
                "max_climb_height",
                "max_slope_degrees",
                "name",
                "radius",
            ])
        );
        assert_eq!(
            serde_json::from_value::<NavGroupElement>(encoded_legacy)?,
            legacy
        );

        let configured = NavGroupElement {
            ledge_drop_height: 0.5,
            max_jump_across_distance: 2.0,
            min_region_area: 1.0,
            override_voxel_size: true,
            voxel_size: 0.25,
            override_tile_size: true,
            tile_size: 128,
            max_job_workers: 4,
            build_height_mesh: true,
            ..legacy.clone()
        };
        assert!(configured.valid());
        let encoded = serde_json::to_value(&configured)?;
        assert_eq!(encoded["ledge_drop_height"], 0.5);
        assert_eq!(encoded["max_jump_across_distance"], 2.0);
        assert_eq!(encoded["min_region_area"], 1.0);
        assert_eq!(encoded["override_voxel_size"], true);
        assert_eq!(encoded["voxel_size"], 0.25);
        assert_eq!(encoded["override_tile_size"], true);
        assert_eq!(encoded["tile_size"], 128);
        assert_eq!(encoded["max_job_workers"], 4);
        assert_eq!(encoded["build_height_mesh"], true);
        assert_eq!(
            serde_json::from_value::<NavGroupElement>(encoded)?,
            configured
        );

        let boundaries = NavGroupElement {
            ledge_drop_height: MAX_NAV_GROUP_LEDGE_DROP_HEIGHT,
            max_jump_across_distance: MAX_NAV_GROUP_MAX_JUMP_ACROSS_DISTANCE,
            min_region_area: MAX_NAV_GROUP_REGION_AREA,
            voxel_size: MAX_NAV_GROUP_VOXEL_SIZE,
            tile_size: MAX_NAV_GROUP_TILE_SIZE,
            max_job_workers: MAX_NAV_GROUP_JOB_WORKERS,
            ..legacy.clone()
        };
        assert!(boundaries.valid());
        assert!(
            NavGroupElement {
                voxel_size: MIN_NAV_GROUP_VOXEL_SIZE,
                tile_size: MIN_NAV_GROUP_TILE_SIZE,
                ..legacy.clone()
            }
            .valid()
        );

        let invalid_groups = [
            NavGroupElement {
                ledge_drop_height: -0.1,
                ..legacy.clone()
            },
            NavGroupElement {
                ledge_drop_height: MAX_NAV_GROUP_LEDGE_DROP_HEIGHT + 0.1,
                ..legacy.clone()
            },
            NavGroupElement {
                ledge_drop_height: f32::NAN,
                ..legacy.clone()
            },
            NavGroupElement {
                max_jump_across_distance: -0.1,
                ..legacy.clone()
            },
            NavGroupElement {
                max_jump_across_distance: MAX_NAV_GROUP_MAX_JUMP_ACROSS_DISTANCE + 0.1,
                ..legacy.clone()
            },
            NavGroupElement {
                max_jump_across_distance: f32::INFINITY,
                ..legacy.clone()
            },
            NavGroupElement {
                min_region_area: -0.1,
                ..legacy.clone()
            },
            NavGroupElement {
                min_region_area: MAX_NAV_GROUP_REGION_AREA + 1.0,
                ..legacy.clone()
            },
            NavGroupElement {
                min_region_area: f32::NAN,
                ..legacy.clone()
            },
            NavGroupElement {
                voxel_size: MIN_NAV_GROUP_VOXEL_SIZE - 0.001,
                ..legacy.clone()
            },
            NavGroupElement {
                voxel_size: MAX_NAV_GROUP_VOXEL_SIZE + 0.1,
                ..legacy.clone()
            },
            NavGroupElement {
                voxel_size: f32::NAN,
                ..legacy.clone()
            },
            NavGroupElement {
                tile_size: 0,
                ..legacy.clone()
            },
            NavGroupElement {
                tile_size: MAX_NAV_GROUP_TILE_SIZE + 1,
                ..legacy.clone()
            },
            NavGroupElement {
                max_job_workers: MAX_NAV_GROUP_JOB_WORKERS + 1,
                ..legacy.clone()
            },
        ];
        for invalid in invalid_groups {
            assert!(!invalid.valid(), "{invalid:?}");
        }
        Ok(())
    }

    #[test]
    fn nav_link_fields_validate_bounds_and_keep_legacy_serde()
    -> Result<(), Box<dyn std::error::Error>> {
        let legacy_json = serde_json::json!({
            "from": [0.5, 0.0, 0.5],
            "to": [2.5, 0.0, 0.5],
            "cost": 2.0,
            "bidirectional": true
        });
        let legacy: NavLinkElement = serde_json::from_value(legacy_json.clone())?;
        assert_eq!(legacy.width, 0.0);
        assert_eq!(legacy.area, None);
        assert_eq!(legacy.agent_group, None);
        assert!(legacy.valid());
        let encoded_legacy = serde_json::to_value(&legacy)?;
        assert_eq!(
            encoded_legacy, legacy_json,
            "legacy link JSON must round-trip byte-for-byte"
        );
        assert!(NavLinkElement::default().valid());

        let configured = NavLinkElement {
            width: 2.5,
            area: Some("road".into()),
            agent_group: Some("guard".into()),
            ..legacy.clone()
        };
        assert!(configured.valid());
        let encoded = serde_json::to_value(&configured)?;
        assert_eq!(encoded["width"], 2.5);
        assert_eq!(encoded["area"], "road");
        assert_eq!(encoded["agent_group"], "guard");
        assert_eq!(
            serde_json::from_value::<NavLinkElement>(encoded)?,
            configured
        );
        assert!(
            NavLinkElement {
                width: MAX_NAV_LINK_WIDTH,
                ..legacy.clone()
            }
            .valid()
        );
        assert!(
            NavLinkElement {
                width: MIN_NAV_LINK_WIDTH,
                ..legacy.clone()
            }
            .valid()
        );

        for invalid in [
            NavLinkElement {
                width: -0.1,
                ..legacy.clone()
            },
            NavLinkElement {
                width: MAX_NAV_LINK_WIDTH + 0.1,
                ..legacy.clone()
            },
            NavLinkElement {
                width: f32::NAN,
                ..legacy.clone()
            },
            NavLinkElement {
                area: Some(String::new()),
                ..legacy.clone()
            },
            NavLinkElement {
                area: Some("bad area".into()),
                ..legacy.clone()
            },
            NavLinkElement {
                agent_group: Some("bad/group".into()),
                ..legacy.clone()
            },
        ] {
            assert!(!invalid.valid(), "{invalid:?}");
        }
        Ok(())
    }

    #[test]
    fn nav_group_min_region_area_prunes_small_walkable_components()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(32);
        spawn_test_collider(&mut scene, Vec3::new(0.5, -0.25, 0.5), [0.5, 0.25, 0.5])?;
        spawn_test_collider(&mut scene, Vec3::new(3.5, -0.25, 0.5), [1.5, 0.25, 0.5])?;
        let owner = grid_route_owner(&mut scene, Vec3::new(2.5, 0.1, 0.5))?;
        let group_node = spawn_group(
            &mut scene,
            NavGroupElement {
                min_region_area: 2.0,
                ..group("prune", 0.4, 0.02, 45.0, 0.0)
            },
        )?;
        let mut destination = grid_destination([5, 1], [4.5, 0.5]);
        destination.group = Some("prune".into());
        scene.insert_component(owner, destination.clone())?;

        let samples =
            destination.sample_grid_cells(&scene, 16, &mut SupportQueryBudget::new(2048)?)?;
        assert_eq!(samples.len(), 5);
        assert!(
            samples[0].is_none(),
            "1-cell island area 1 < 2 must be pruned: {samples:?}"
        );
        assert!(samples[1].is_none(), "gap cell has no floor");
        assert!(samples[2..].iter().all(Option::is_some), "{samples:?}");
        let route =
            destination.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(2048)?)?;
        assert_eq!(
            route,
            route_points(&[[2.5, 0.0, 0.5], [3.5, 0.0, 0.5], [4.5, 0.0, 0.5]])
        );
        let prepared = prepare_npc_routes(&scene, 16, &mut SupportQueryBudget::new(2048)?)?;
        assert_eq!(
            route_waypoints(&prepared[0].1)?,
            route.iter().map(DVec3::to_array).collect::<Vec<_>>()
        );

        // Exact threshold: component {0} has area 1.0 and is kept at min 1.0.
        scene
            .component_mut::<NavGroupElement>(group_node)?
            .expect("group")
            .min_region_area = 1.0;
        let at_threshold =
            destination.sample_grid_cells(&scene, 16, &mut SupportQueryBudget::new(2048)?)?;
        assert!(at_threshold[0].is_some(), "{at_threshold:?}");

        // Zero restores the legacy walkability exactly (only the gap stays blocked).
        scene
            .component_mut::<NavGroupElement>(group_node)?
            .expect("group")
            .min_region_area = 0.0;
        let legacy =
            destination.sample_grid_cells(&scene, 16, &mut SupportQueryBudget::new(2048)?)?;
        assert!(legacy[0].is_some());
        assert!(legacy[1].is_none());
        assert!(legacy[2..].iter().all(Option::is_some));

        // A goal inside a pruned 1-cell component fails as a blocked endpoint.
        scene
            .component_mut::<NavGroupElement>(group_node)?
            .expect("group")
            .min_region_area = 2.0;
        let mut island_goal = destination.clone();
        island_goal.goal = [0.5, 0.5];
        assert!(matches!(
            island_goal.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(2048)?),
            Err(SceneNavigationError::Navigation(
                NavigationError::BlockedEndpoint
            ))
        ));
        Ok(())
    }

    #[test]
    fn nav_group_min_region_area_uses_four_neighbour_components()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(16);
        spawn_test_collider(&mut scene, Vec3::new(0.5, -0.25, 0.5), [0.25, 0.25, 0.25])?;
        spawn_test_collider(&mut scene, Vec3::new(1.5, -0.25, 1.5), [0.25, 0.25, 0.25])?;
        let group_node = spawn_group(
            &mut scene,
            NavGroupElement {
                min_region_area: 1.5,
                ..group("diagonal", 0.4, 0.02, 45.0, 0.0)
            },
        )?;
        let destination = NpcDestination {
            origin: [0.0, 0.0],
            cells: [2, 2],
            cell_size: 1.0,
            floor_y: [-0.1, 0.2],
            max_step_height: 0.02,
            max_slope_tan: 0.6,
            min_clearance: 0.4,
            goal: [1.5, 1.5],
            group: Some("diagonal".into()),
            area_filter: None,
            cost_overrides: Default::default(),
        };
        let pruned =
            destination.sample_grid_cells(&scene, 16, &mut SupportQueryBudget::new(2048)?)?;
        assert_eq!(
            pruned,
            vec![None, None, None, None],
            "two diagonal 1-cell regions are separate 4-neighbour components (area 1 < 1.5)"
        );
        scene
            .component_mut::<NavGroupElement>(group_node)?
            .expect("group")
            .min_region_area = 0.5;
        let kept =
            destination.sample_grid_cells(&scene, 16, &mut SupportQueryBudget::new(2048)?)?;
        assert!(
            kept[0].is_some() && kept[3].is_some() && kept[1].is_none() && kept[2].is_none(),
            "{kept:?}"
        );
        Ok(())
    }

    #[test]
    fn nav_group_ledge_drop_height_relaxes_only_descending_ledges()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(16);
        spawn_test_collider(&mut scene, Vec3::new(0.5, -0.25, 0.5), [0.5, 0.25, 0.5])?;
        spawn_test_collider(&mut scene, Vec3::new(1.5, -0.75, 0.5), [0.5, 0.25, 0.5])?;
        let owner = grid_route_owner(&mut scene, Vec3::new(0.5, 0.1, 0.5))?;
        let group_node = spawn_group(
            &mut scene,
            NavGroupElement {
                ledge_drop_height: 0.5,
                ..group("dropper", 0.4, 0.02, 45.0, 0.0)
            },
        )?;
        let destination = NpcDestination {
            origin: [0.0, 0.0],
            cells: [2, 1],
            cell_size: 1.0,
            floor_y: [-0.8, 0.2],
            max_step_height: 0.02,
            max_slope_tan: 0.6,
            min_clearance: 0.4,
            goal: [1.5, 0.5],
            group: Some("dropper".into()),
            area_filter: None,
            cost_overrides: Default::default(),
        };
        let drop_route =
            destination.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(1024)?)?;
        assert_eq!(
            drop_route,
            route_points(&[[0.5, 0.0, 0.5], [1.5, -0.5, 0.5]])
        );
        let samples =
            destination.sample_grid_cells(&scene, 16, &mut SupportQueryBudget::new(1024)?)?;
        assert!(samples.iter().all(Option::is_some), "{samples:?}");

        // The drop allowance must not permit climbing back up the ledge.
        let reverse_owner = grid_route_owner(&mut scene, Vec3::new(1.5, -0.4, 0.5))?;
        let mut reverse = destination.clone();
        reverse.goal = [0.5, 0.5];
        assert!(matches!(
            reverse.plan_route(
                &scene,
                reverse_owner,
                16,
                &mut SupportQueryBudget::new(1024)?
            ),
            Err(SceneNavigationError::Navigation(
                NavigationError::Unreachable
            ))
        ));

        // Below the 0.5 m drop, and with the legacy default 0, the ledge stays closed.
        for limit in [0.49, 0.0] {
            scene
                .component_mut::<NavGroupElement>(group_node)?
                .expect("group")
                .ledge_drop_height = limit;
            assert!(matches!(
                destination.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(1024)?),
                Err(SceneNavigationError::Navigation(
                    NavigationError::Unreachable
                ))
            ));
        }
        Ok(())
    }

    #[test]
    fn nav_group_max_jump_across_distance_bridges_gaps_within_limit()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(16);
        spawn_test_collider(&mut scene, Vec3::new(0.5, -0.25, 0.5), [0.5, 0.25, 0.5])?;
        spawn_test_collider(&mut scene, Vec3::new(2.5, -0.25, 0.5), [0.5, 0.25, 0.5])?;
        let owner = grid_route_owner(&mut scene, Vec3::new(0.5, 0.1, 0.5))?;
        let group_node = spawn_group(
            &mut scene,
            NavGroupElement {
                max_jump_across_distance: 2.0,
                ..group("jumper", 0.4, 0.02, 45.0, 0.0)
            },
        )?;
        let mut destination = grid_destination([3, 1], [2.5, 0.5]);
        destination.group = Some("jumper".into());
        scene.insert_component(owner, destination.clone())?;
        let jumped =
            destination.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(1024)?)?;
        assert_eq!(jumped, route_points(&[[0.5, 0.0, 0.5], [2.5, 0.0, 0.5]]));
        let samples =
            destination.sample_grid_cells(&scene, 16, &mut SupportQueryBudget::new(1024)?)?;
        assert_eq!(samples.iter().filter(|value| value.is_some()).count(), 2);
        assert!(
            samples[1].is_none(),
            "jumping does not make the gap cell standable"
        );
        let prepared = prepare_npc_routes(&scene, 16, &mut SupportQueryBudget::new(1024)?)?;
        assert_eq!(
            route_waypoints(&prepared[0].1)?,
            [[0.5, 0.0, 0.5], [2.5, 0.0, 0.5]]
        );
        for limit in [0.0, 1.99] {
            scene
                .component_mut::<NavGroupElement>(group_node)?
                .expect("group")
                .max_jump_across_distance = limit;
            assert!(
                matches!(
                    destination.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(1024)?),
                    Err(SceneNavigationError::Navigation(
                        NavigationError::Unreachable
                    ))
                ),
                "limit {limit} must not bridge a 2 m gap"
            );
        }
        Ok(())
    }

    #[test]
    fn nav_link_area_cost_scales_link_traversal_and_honours_cost_overrides()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(16);
        spawn_test_collider(&mut scene, Vec3::new(1.5, -0.25, 0.5), [1.5, 0.25, 0.5])?;
        let owner = grid_route_owner(&mut scene, Vec3::new(0.5, 0.1, 0.5))?;
        let destination = grid_destination([3, 1], [2.5, 0.5]);
        scene.insert_component(owner, destination.clone())?;
        let area = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            area,
            NavAreaElement {
                name: "road".into(),
                cost: 0.1,
                min: [10.0, -1.0, 10.0],
                max: [11.0, 1.0, 11.0],
            },
        )?;
        let link = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            link,
            NavLinkElement {
                from: [0.5, 0.0, 0.5],
                to: [2.5, 0.0, 0.5],
                cost: 10.0,
                bidirectional: true,
                ..NavLinkElement::default()
            },
        )?;
        let walked =
            destination.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(2048)?)?;
        assert_eq!(
            walked,
            route_points(&[[0.5, 0.0, 0.5], [1.5, 0.0, 0.5], [2.5, 0.0, 0.5]])
        );

        // `area` multiplies the authored cost 10.0 by the area's 0.1 -> 1.0.
        scene
            .component_mut::<NavLinkElement>(link)?
            .expect("link")
            .area = Some("road".into());
        let discounted =
            destination.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(2048)?)?;
        assert_eq!(
            discounted,
            route_points(&[[0.5, 0.0, 0.5], [2.5, 0.0, 0.5]])
        );
        let prepared = prepare_npc_routes(&scene, 16, &mut SupportQueryBudget::new(2048)?)?;
        assert_eq!(
            route_waypoints(&prepared[0].1)?,
            [[0.5, 0.0, 0.5], [2.5, 0.0, 0.5]]
        );

        // A product below the 1.0 minimum link-cost floor is clamped, not rejected.
        scene
            .component_mut::<NavLinkElement>(link)?
            .expect("link")
            .cost = 1.0;
        let clamped =
            destination.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(2048)?)?;
        assert_eq!(clamped, discounted);

        // Per-query area cost overrides also redirect the link cost: 1 * 100.
        let mut overridden = destination.clone();
        overridden.cost_overrides.insert("road".into(), 100.0);
        scene.insert_component(owner, overridden.clone())?;
        let expensive =
            overridden.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(2048)?)?;
        assert_eq!(expensive, walked);

        // Unknown and inactive active-area references are rejected.
        scene
            .component_mut::<NavLinkElement>(link)?
            .expect("link")
            .area = Some("ghost".into());
        assert!(matches!(
            validate_navigation_metadata(&scene),
            Err(SceneNavigationError::UnknownNavArea)
        ));
        assert!(matches!(
            overridden.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(2048)?),
            Err(SceneNavigationError::UnknownNavArea)
        ));
        let hidden = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            hidden,
            NavAreaElement {
                name: "hidden".into(),
                cost: 1.0,
                min: [20.0, -1.0, 20.0],
                max: [21.0, 1.0, 21.0],
            },
        )?;
        scene.set_active(hidden, false)?;
        scene
            .component_mut::<NavLinkElement>(link)?
            .expect("link")
            .area = Some("hidden".into());
        assert!(matches!(
            validate_navigation_metadata(&scene),
            Err(SceneNavigationError::UnknownNavArea)
        ));
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "covers group gating, cache separation, builder API and active-reference validation"
    )]
    #[test]
    fn nav_link_agent_group_gates_link_by_destination_group_and_cache_key()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scene = SceneGraph::new(16);
        for x in [0.5, 2.5] {
            spawn_test_collider(&mut scene, Vec3::new(x, -0.25, 0.5), [0.5, 0.25, 0.5])?;
        }
        let jumpers = spawn_group(&mut scene, group("jumpers", 0.4, 0.02, 45.0, 0.0))?;
        spawn_group(&mut scene, group("walkers", 0.4, 0.02, 45.0, 0.0))?;
        let link = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            link,
            NavLinkElement {
                from: [0.5, 0.0, 0.5],
                to: [2.5, 0.0, 0.5],
                cost: 2.0,
                bidirectional: true,
                agent_group: Some("jumpers".into()),
                ..NavLinkElement::default()
            },
        )?;
        let owner = grid_route_owner(&mut scene, Vec3::new(0.5, 0.1, 0.5))?;
        let mut jumper = grid_destination([3, 1], [2.5, 0.5]);
        jumper.group = Some("jumpers".into());
        assert_eq!(
            jumper.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(2048)?)?,
            route_points(&[[0.5, 0.0, 0.5], [2.5, 0.0, 0.5]])
        );
        let mut walker = jumper.clone();
        walker.group = Some("walkers".into());
        assert!(matches!(
            walker.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(2048)?),
            Err(SceneNavigationError::Navigation(
                NavigationError::Unreachable
            ))
        ));
        let mut ungrouped = jumper.clone();
        ungrouped.group = None;
        assert!(matches!(
            ungrouped.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(2048)?),
            Err(SceneNavigationError::Navigation(
                NavigationError::Unreachable
            ))
        ));

        scene.insert_component(owner, jumper.clone())?;
        assert!(validate_navigation_metadata(&scene).is_ok());
        let prepared = prepare_npc_routes(&scene, 16, &mut SupportQueryBudget::new(2048)?)?;
        assert_eq!(
            route_waypoints(&prepared[0].1)?,
            [[0.5, 0.0, 0.5], [2.5, 0.0, 0.5]]
        );

        // Group names are part of the grid cache key even with identical movement fields.
        let jump_resolved = jumper.resolved_settings(&scene)?;
        let walk_resolved = walker.resolved_settings(&scene)?;
        assert_eq!(jump_resolved.agent_group.as_deref(), Some("jumpers"));
        assert_eq!(walk_resolved.agent_group.as_deref(), Some("walkers"));
        let mut cached = Vec::new();
        let mut budget = SupportQueryBudget::new(4096)?;
        let jump_grid = cached_grid(&mut cached, &scene, &jump_resolved, 16, &mut budget)?;
        assert_eq!(jump_grid.link_count(), 1);
        let walk_grid = cached_grid(&mut cached, &scene, &walk_resolved, 16, &mut budget)?;
        assert_eq!(walk_grid.link_count(), 0);
        assert_eq!(cached.len(), 2);

        // The group-less builder API and explicit group context both gate the link.
        let settings = SceneNavigationSettings {
            origin: DVec2::ZERO,
            width: 3,
            depth: 1,
            cell_size: 1.0,
            floor_y: [-0.1, 0.2],
            max_step_height: 0.02,
            max_slope_tan: 0.6,
            min_clearance: 0.4,
        };
        let mut plain = SceneNavigationGrid::build(
            &scene,
            settings,
            9,
            16,
            &mut SupportQueryBudget::new(1024)?,
        )?;
        assert_eq!(plain.add_authored_links(&scene, 4)?, 0);
        assert_eq!(plain.link_count(), 0);
        let mut gated = SceneNavigationGrid::build(
            &scene,
            settings,
            9,
            16,
            &mut SupportQueryBudget::new(1024)?,
        )?;
        assert_eq!(
            gated.add_authored_links_for_group(&scene, 4, Some("jumpers"))?,
            1
        );

        // Unknown and inactive group references are rejected.
        scene
            .component_mut::<NavLinkElement>(link)?
            .expect("link")
            .agent_group = Some("ghost".into());
        assert!(matches!(
            validate_navigation_metadata(&scene),
            Err(SceneNavigationError::UnknownNavGroup)
        ));
        assert!(matches!(
            jumper.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(2048)?),
            Err(SceneNavigationError::UnknownNavGroup)
        ));
        scene
            .component_mut::<NavLinkElement>(link)?
            .expect("link")
            .agent_group = Some("jumpers".into());
        scene.remove_component::<NpcDestination>(owner)?;
        scene.set_active(jumpers, false)?;
        assert!(matches!(
            validate_navigation_metadata(&scene),
            Err(SceneNavigationError::UnknownNavGroup)
        ));
        assert!(matches!(
            jumper.plan_route(&scene, owner, 16, &mut SupportQueryBudget::new(2048)?),
            Err(SceneNavigationError::UnknownNavGroup)
        ));
        Ok(())
    }
}
