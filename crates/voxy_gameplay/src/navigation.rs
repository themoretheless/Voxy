//! Sample a bounded single-floor navigation region from the scene's static collision geometry.
use crate::{
    BoxCollider, CharacterBody, CharacterPhysics, KinematicBody, PhysicsError, RayQuery,
    SceneQueries, SupportQueryBudget,
};
use glam::{DVec2, DVec3, Vec3};
use std::collections::HashSet;
use voxy_input::InputMap;
use voxy_navigation::{Cell, HeightfieldNavGrid, NavLink, NavigationError};
use voxy_scene::{NodeId, ObjectId, SceneGraph, SceneId};

mod dynamic;
mod navmesh;
pub use dynamic::{
    MAX_DYNAMIC_ROUTES, NavigationFingerprint, NavigationRefresh, NavigationRefreshState,
    NavigationRouteUpdate, NavigationRuntime, NavigationRuntimeError, NavigationRuntimeStatus,
};
pub use navmesh::{NavMeshLinkElement, NavPolygonElement, NpcNavMeshDestination, SceneNavMesh};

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

/// Authored world-space off-mesh connection. Endpoints are resolved to grid
/// cells when a navigation grid is built; the component owns no runtime state.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NavLinkElement {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub cost: f32,
    #[serde(default)]
    pub bidirectional: bool,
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
    }
}

fn validate_grid_link_descriptors(scene: &SceneGraph) -> Result<(), SceneNavigationError> {
    if scene
        .components::<NavLinkElement>()
        .any(|(_, link)| !link.valid())
    {
        return Err(SceneNavigationError::AuthoredLink);
    }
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
    /// # Errors
    /// Rejects invalid bounds and insufficient query/cell budgets before publishing a grid.
    pub fn build(
        scene: &SceneGraph,
        settings: SceneNavigationSettings,
        max_cells: usize,
        collider_capacity: usize,
        budget: &mut SupportQueryBudget,
    ) -> Result<Self, SceneNavigationError> {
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
        let grid = HeightfieldNavGrid::new(
            settings.width,
            settings.depth,
            max_cells,
            settings.cell_size,
            settings.max_step_height,
            settings.max_slope_tan,
            settings.min_clearance,
        )?;
        let mut candidate = Self {
            scene: scene.identity(),
            settings,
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
            }
        }
        *budget = staged;
        Ok(candidate)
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
    /// Duplicate cell pairs (in either direction, including pairs already added
    /// to this grid by an earlier call or [`Self::add_off_mesh_link`]) and links
    /// whose endpoints fall in the same cell are rejected. The effective capacity
    /// is `capacity.min(Self::MAX_AUTHORED_LINKS)` and is also bounded by the grid
    /// cell/link capacity. No partial link set is published on failure. Applying
    /// the same active link set twice therefore fails with
    /// [`SceneNavigationError::AuthoredLink`] instead of duplicating links.
    /// # Errors
    /// Rejects invalid descriptors, endpoints outside the grid, same-cell or
    /// duplicate links and capacity exhaustion with [`SceneNavigationError::AuthoredLink`].
    pub fn add_authored_links(
        &mut self,
        scene: &SceneGraph,
        capacity: usize,
    ) -> Result<usize, SceneNavigationError> {
        validate_grid_link_descriptors(scene)?;
        let capacity = capacity.min(Self::MAX_AUTHORED_LINKS);
        let width = self.settings.width;
        let max_links = width
            .checked_mul(self.settings.depth)
            .ok_or(SceneNavigationError::AuthoredLink)?;
        let mut links = Vec::new();
        let mut pairs = Vec::new();
        let mut seen_pairs = self.link_pairs.clone();
        for (_, link) in scene.active_components::<NavLinkElement>() {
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
            let link = NavLink::new(from, to, link.cost, link.bidirectional)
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

/// A scene-authored goal within a single navigation layer.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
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
}

impl NpcDestination {
    pub(crate) fn validate(self) -> Result<(), PhysicsError> {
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

    fn settings(self) -> SceneNavigationSettings {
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

    fn cell(self, position: DVec2) -> Result<Cell, SceneNavigationError> {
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

    /// Plans the bounded world-space heightfield route for `owner` through this
    /// destination, using the same grid snapshot, cell conversion and search
    /// budgets as route preparation. Editor previews use this to match Play.
    ///
    /// Admission mirrors route preparation's grid branch: scene-wide navmesh
    /// descriptor/conflict validation, an active owner with [`CharacterBody`], no
    /// pre-existing [`NpcRoute`], no conflicting [`NpcNavMeshDestination`],
    /// destination validation and grid/scene-physics validation. Active authored
    /// grid [`NavLinkElement`] links are applied once to the built grid via
    /// [`SceneNavigationGrid::add_authored_links`] with the shared bounded
    /// capacity; invalid, out-of-grid, duplicate, same-cell and over-capacity
    /// links fail with [`SceneNavigationError::AuthoredLink`]. Active navmesh link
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
        self,
        scene: &SceneGraph,
        owner: NodeId,
        collider_capacity: usize,
        budget: &mut SupportQueryBudget,
    ) -> Result<Vec<DVec3>, SceneNavigationError> {
        navmesh::validate_descriptors(scene)?;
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
        let position = crate::character_world::translation(scene, owner)?.as_dvec3();
        let start = self.cell(DVec2::new(position.x, position.z))?;
        let goal = self.cell(DVec2::from_array(self.goal))?;
        let grid = build_linked_grid(scene, self.settings(), collider_capacity, budget)?;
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
        self,
        scene: &SceneGraph,
        collider_capacity: usize,
        budget: &mut SupportQueryBudget,
    ) -> Result<Vec<Option<f32>>, SceneNavigationError> {
        self.validate()?;
        let grid = SceneNavigationGrid::build(
            scene,
            self.settings(),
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
    settings: SceneNavigationSettings,
    collider_capacity: usize,
    budget: &mut SupportQueryBudget,
) -> Result<&'a SceneNavigationGrid, SceneNavigationError> {
    if let Some(index) = grids.iter().position(|grid| grid.settings == settings) {
        return Ok(&grids[index]);
    }
    grids.push(build_linked_grid(
        scene,
        settings,
        collider_capacity,
        budget,
    )?);
    Ok(grids.last().expect("new navigation grid"))
}

fn build_linked_grid(
    scene: &SceneGraph,
    settings: SceneNavigationSettings,
    collider_capacity: usize,
    budget: &mut SupportQueryBudget,
) -> Result<SceneNavigationGrid, SceneNavigationError> {
    let mut grid = SceneNavigationGrid::build(
        scene,
        settings,
        SceneNavigationGrid::MAX_CELLS,
        collider_capacity,
        budget,
    )?;
    grid.add_authored_links(scene, SceneNavigationGrid::MAX_AUTHORED_LINKS)?;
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
        let start = destination.cell(DVec2::new(position.x, position.z))?;
        let goal = destination.cell(DVec2::from_array(destination.goal))?;
        let settings = destination.settings();
        let grid = cached_grid(&mut grids, scene, settings, collider_capacity, &mut staged)?;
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
            let waypoints = mesh.waypoints(
                position.to_array(),
                destination.goal,
                SceneNavMesh::MAX_EXPANDED,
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

impl NpcRoute {
    pub(crate) const MAX_WAYPOINTS: usize = 1024;
    const ARRIVAL_TOLERANCE: f64 = 1e-5;

    /// # Errors
    /// Rejects empty, oversized or nonfinite routes and coordinates outside the solver bounds.
    pub fn new(waypoints: Vec<[f64; 3]>) -> Result<Self, PhysicsError> {
        if waypoints.is_empty() || waypoints.len() > Self::MAX_WAYPOINTS {
            return Err(PhysicsError::InvalidMotion);
        }
        let mut hash = blake3::Hasher::new();
        for &waypoint in waypoints.iter().flatten() {
            if !waypoint.is_finite() || waypoint.abs() > 1e6 {
                return Err(PhysicsError::InvalidMotion);
            }
            hash.update(&waypoint.to_bits().to_le_bytes());
        }
        Ok(Self {
            waypoints,
            signature: *hash.finalize().as_bytes(),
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
#[derive(Debug)]
pub struct NavigationFollower {
    scene: SceneId,
    owner: NodeId,
    waypoints: Vec<DVec3>,
    next: usize,
    tolerance: f64,
}

impl SceneNavigationGrid {
    /// Plans a route for an active character in the supplied scene.
    /// # Errors
    /// Rejects invalid character ownership, path endpoints and search budget exhaustion.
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
        Ok(NavigationFollower {
            scene: scene.identity(),
            owner,
            waypoints: self.waypoints(start, goal, max_expanded)?,
            next: 0,
            tolerance: f64::from(self.settings.cell_size) * 1e-5,
        })
    }
}

impl NavigationFollower {
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.next == self.waypoints.len()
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

/// Advances one shared physics tick and commits all route cursors after collision resolution.
/// Use a neutral input map for autonomous-only simulation. An input map with active
/// player actions applies the solver's normal input in addition to the route motion.
/// # Errors
/// Rejects duplicate or foreign followers, inactive or detached characters and physics
/// failures. Rejected physics ticks preserve route cursors.
pub fn step_navigation_followers(
    physics: &mut CharacterPhysics,
    scene: &mut SceneGraph,
    input: &mut InputMap,
    dt: f64,
    followers: &mut [NavigationFollower],
) -> Result<(), PhysicsError> {
    if !dt.is_finite() || dt <= 0. {
        return Err(PhysicsError::InvalidStep);
    }
    if followers.len() > physics.max_bodies {
        return Err(PhysicsError::InvalidMotion);
    }
    let mut owners = HashSet::with_capacity(followers.len());
    let mut motions = Vec::<(NodeId, Vec3)>::with_capacity(followers.len());
    let mut cursors = Vec::with_capacity(followers.len());
    for follower in followers.iter() {
        let owner = follower.owner;
        if follower.scene != scene.identity()
            || !owners.insert(owner)
            || !scene.active_in_hierarchy(owner)?
        {
            return Err(PhysicsError::InvalidMotion);
        }
        let body = scene
            .component::<CharacterBody>(owner)?
            .ok_or(PhysicsError::InvalidMotion)?;
        let position = match physics.accepted_pose(scene, owner)? {
            Some(pose) => pose.physical_center,
            None => crate::character_world::translation(scene, owner)?.as_dvec3(),
        };
        let next = follower.cursor_at(follower.next, position);
        if let Some(target) = follower.waypoints.get(next) {
            let max_distance = body.speed * dt;
            if !max_distance.is_finite() || max_distance < 0. {
                return Err(PhysicsError::InvalidMotion);
            }
            motions.push((
                owner,
                planar_delta(*target, position)
                    .clamp_length_max(max_distance)
                    .as_vec3(),
            ));
        }
        cursors.push(next);
    }

    physics.fixed_step_with_motion(scene, input, dt, &motions)?;
    for (follower, next) in followers.iter_mut().zip(cursors) {
        follower.next = physics.states.get(&follower.owner).map_or(next, |body| {
            follower.cursor_at(next, crate::precise_center(body.state.body))
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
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
        };
        let mut budget = SupportQueryBudget::new(128)?;
        let waypoints = destination.plan_route(&scene, owner, 8, &mut budget)?;
        assert_eq!(
            waypoints,
            vec![DVec3::new(0.5, 0., 0.5), DVec3::new(1.5, 0., 0.5)]
        );
        scene.insert_component(owner, destination)?;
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
            },
        )?;
        assert!(matches!(
            destination.plan_route(&scene, owner, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::ConflictingNavigationDestinations)
        ));
        scene.remove_component::<NpcNavMeshDestination>(owner)?;
        let mut invalid = destination;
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
        scene.insert_component(owner, destination)?;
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

    #[test]
    fn authored_grid_links_respect_direction_and_are_applied_once_per_cached_grid()
    -> Result<(), Box<dyn std::error::Error>> {
        let (mut scene, owner) = walled_grid_scene()?;
        let forward = grid_destination([3, 1], [2.5, 0.5]);
        scene.insert_component(owner, forward)?;
        let link = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            link,
            NavLinkElement {
                from: [0.5, 0.0, 0.5],
                to: [2.5, 0.0, 0.5],
                cost: 2.0,
                bidirectional: false,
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
        scene.insert_component(owner, reverse)?;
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
        let first = cached_grid(&mut cached, &scene, settings, 8, &mut budget)?;
        assert_eq!(first.link_count(), 1);
        let second = cached_grid(&mut cached, &scene, settings, 8, &mut budget)?;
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
        scene.insert_component(owner, destination)?;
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
        scene.insert_component(owner, destination)?;
        let link = scene.spawn(None, Transform::default())?;
        let valid = NavLinkElement {
            from: [0.5, 0.0, 0.5],
            to: [2.5, 0.0, 0.5],
            cost: 2.0,
            bidirectional: true,
        };
        for invalid in [
            NavLinkElement { cost: 0.5, ..valid },
            NavLinkElement {
                from: [0.5, 0.0, 0.5],
                to: [0.5, 0.0, 0.5],
                ..valid
            },
            NavLinkElement {
                from: [f32::NAN, 0.0, 0.0],
                ..valid
            },
            NavLinkElement {
                from: [0.1, 0.0, 0.1],
                to: [0.9, 0.0, 0.9],
                ..valid
            },
            NavLinkElement {
                from: [9.0, 0.0, 0.5],
                ..valid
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
                ..valid
            },
        )?;
        scene.insert_component(
            duplicate,
            NavLinkElement {
                from: valid.to,
                to: valid.from,
                bidirectional: false,
                ..valid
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
        scene.insert_component(owner, destination)?;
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
        let mut invalid = destination;
        invalid.cells = [0, 1];
        assert!(matches!(
            invalid.sample_grid_cells(&scene, 8, &mut SupportQueryBudget::new(128)?),
            Err(SceneNavigationError::Physics(PhysicsError::InvalidMotion))
        ));
        invalid = destination;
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
}
