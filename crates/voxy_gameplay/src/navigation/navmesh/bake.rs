//! Auto-baked polygon navigation mesh derived from the sampled walkable grid.
//!
//! [`SceneNavMesh::bake`] runs the same scene sampling as
//! [`SceneNavigationGrid::build`](super::super::SceneNavigationGrid::build)
//! (raycast floor elevation, headroom, active bounds, obstacles, area costs,
//! agent-radius inflation, step/slope limits and optional group overrides),
//! then tiles the walkable cells into convex axis-aligned rectangles whose
//! shared edges form ordinary [`NavMesh`] portals.
//!
//! # Geometry
//!
//! * Each rectangle is a planar quad. Flat runs stay at the sampled floor
//!   elevation; a linear ramp is represented by a tilted quad whose corners
//!   extrapolate the least-squares plane fitted to its cell centres. Runs are
//!   split where a single affine surface no longer fits.
//! * Adjacent rectangles are conformed (split at T-junctions) until every
//!   shared boundary is a full edge of both sides. A shared boundary only
//!   becomes a portal when the grid allows the 4-neighbour step in both
//!   directions (`max_step_height`/`max_slope_tan` rule).
//! * Where two connected rectangles meet at different elevations, the bake
//!   inserts a vertical "riser" quad (or triangle when one end touches) so the
//!   step is traversable through shared-edge portals as well.
//! * Cells whose centre lies in an active [`NavAreaElement`](super::super::NavAreaElement)
//!   keep that area name and cost. Runs are split at area boundaries so a
//!   rectangle never straddles two areas.
//!
//! # Limitations
//!
//! Shared-edge portals plus risers form the sampled grid's two-way 4-neighbour
//! step/slope graph. Diagonal (8-neighbour) A* moves only shortcut an already
//! connected 4-neighbour path (the grid requires both orthogonal neighbours to
//! be steppable), so they add no reachability. Group `ledge_drop_height` adds
//! directed one-way ledge-drop graph portals and group
//! `max_jump_across_distance` adds jump-across graph portals between non-adjacent
//! cells within that horizontal distance (`bake/portals.rs`). These auto-portals
//! use `NavMesh::add_directed_portal` (not authored off-mesh links), keep
//! `link_count` unchanged, and place the route waypoint on the destination
//! polygon. A world-space [`NavLinkElement`](super::super::NavLinkElement)
//! can bridge such gaps and disconnected islands explicitly; see `Baked
//! links` below. A boundary whose cell pairs mix connected and disconnected
//! steps is split until every boundary piece is uniform; a boundary whose two
//! edge profiles cross (non-monotone step) cannot be represented by a planar
//! riser and fails with [`SceneNavigationError::InvalidNavMeshBake`].
//! `raycast` stays a straight-segment planar-coverage query, so a segment that
//! leaves both polygon planes (for example, crossing a step) is reported as
//! obstructed even though the portal graph routes across it; off-mesh links
//! are waypoints only and never add geometric coverage to the spatial queries.
//!
//! # Baked links
//!
//! Active world-space [`NavLinkElement`](super::super::NavLinkElement)
//! components are resolved after the polygons are built and added as explicit
//! [`NavMeshLink`](voxy_navigation::navmesh::NavMeshLink)s. Endpoints use the
//! same baked floor snap as runtime route endpoints: authored X/Z must stay
//! over a walkable polygon and authored Y may differ from the sampled floor by
//! at most the effective agent height. The link midpoint is the arithmetic
//! mean of the two snapped endpoints and may lie off-mesh (for example above a
//! gap). `cost`, `bidirectional`, `area` and `agent_group` follow the sampled
//! grid's authored-link semantics: `area` multiplies the authored cost by the
//! active area's authored cost at bake time and clamps to the `1.0` floor
//! (per-query `cost_overrides` rescale polygon costs only, not an already baked
//! link cost), and a group-gated link applies only when `bake_with_group`
//! resolves the same group. `width` stays validated metadata only. A link may
//! not join a polygon to itself, unordered polygon pairs must be unique, and at
//! most four resolved links may touch one polygon. Endpoint, duplicate,
//! same-polygon and capacity failures reject the whole bake.
//!
//! Authored [`NavPolygonElement`](super::NavPolygonElement) and
//! [`NavMeshLinkElement`](super::NavMeshLinkElement) components (durable
//! `ObjectId` endpoints) remain authored-mesh inputs and are ignored by the
//! bake; while auto-bake is enabled they are also excluded from the runtime
//! navigation fingerprint. Authored polygons remain the input of
//! [`SceneNavMesh::build`], which is unchanged.
//!
//! Baked links add no polygon geometry and are not part of spatial queries.
//! Endpoint resolution is vertical only: authored X/Z must already be over a
//! walkable polygon (there is no horizontal nearest-polygon search), and
//! `width` is not a proximity threshold. `NavLinkElement` has no authored
//! midpoint, so the route midpoint is the mean of the snapped endpoints.
//! Per-query `cost_overrides` cannot rescale an `area`-multiplied link cost
//! already fixed at bake time.
use super::super::{
    ResolvedGridSettings, SceneNavigationError, SceneNavigationGrid, SceneNavigationSettings, area,
    group,
};
use super::SceneNavMesh;
use crate::SupportQueryBudget;
use std::collections::{BTreeMap, BTreeSet};
use voxy_navigation::NavigationError;
use voxy_navigation::navmesh::{NavBounds, NavMesh, NavMeshLink, NavPolygon};
use voxy_scene::SceneGraph;

mod links;
mod portals;

/// Maximum absolute residual (world units) of cell centres from a fitted
/// rectangle plane. Below the polygon containment tolerance (`1e-3`) so an
/// endpoint sampled at its cell centre still lies inside its polygon.
const FIT_TOLERANCE: f32 = 2.5e-4;
/// Edge-coordinate quantization shared with `voxy_navigation::navmesh`
/// (its private `EPSILON`), so portal detection agrees with the core mesh.
const EDGE_QUANTUM: f64 = 1e-4;

/// Settings for [`SceneNavMesh::bake`]: the sampled heightfield region plus a
/// Unity `NavMeshBuildSettings`-like agent profile and polygon budget.
///
/// The navigation region and floor band come from [`Self::navigation`] (the
/// same [`SceneNavigationSettings`] used by `SceneNavigationGrid::build`).
/// `cell_size` is the bake voxel size: it is recorded by
/// [`NavMeshBakeMetadata::voxel_size`]. `agent_height` is applied as the
/// sampled headroom: the effective `min_clearance` is
/// `max(navigation.min_clearance, agent_height)`. `agent_radius` is inflated on
/// the grid's conservative cell lattice exactly like a group radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavMeshBakeSettings {
    /// Region, floor band and legacy step/slope/clearance sampling settings.
    pub navigation: SceneNavigationSettings,
    /// Agent radius in metres, `0.05..=10.0` (default `0.5`).
    pub agent_radius: f32,
    /// Agent height in metres, `0.5..=10.0` (default `2.0`), applied as headroom.
    pub agent_height: f32,
    /// Maximum baked polygon count, `1..=SceneNavMesh::MAX_POLYGONS`
    /// (default `SceneNavMesh::MAX_POLYGONS`).
    pub max_polygons: usize,
}

impl NavMeshBakeSettings {
    /// Inclusive minimum agent radius in metres.
    pub const MIN_AGENT_RADIUS: f32 = 0.05;
    /// Inclusive maximum agent radius in metres.
    pub const MAX_AGENT_RADIUS: f32 = 10.0;
    /// Default agent radius in metres.
    pub const DEFAULT_AGENT_RADIUS: f32 = 0.5;
    /// Inclusive minimum agent height in metres.
    pub const MIN_AGENT_HEIGHT: f32 = 0.5;
    /// Inclusive maximum agent height in metres.
    pub const MAX_AGENT_HEIGHT: f32 = 10.0;
    /// Default agent height in metres.
    pub const DEFAULT_AGENT_HEIGHT: f32 = 2.0;

    /// Builds default agent settings for `navigation` (0.5 m radius, 2 m
    /// height, full [`SceneNavMesh::MAX_POLYGONS`] budget).
    #[must_use]
    pub fn new(navigation: SceneNavigationSettings) -> Self {
        Self {
            navigation,
            agent_radius: Self::DEFAULT_AGENT_RADIUS,
            agent_height: Self::DEFAULT_AGENT_HEIGHT,
            max_polygons: SceneNavMesh::MAX_POLYGONS,
        }
    }

    /// Sampled grid cell size in metres, i.e. the bake voxel size.
    #[must_use]
    pub fn voxel_size(&self) -> f32 {
        self.navigation.cell_size
    }

    /// Returns whether the region, agent profile and polygon budget are valid.
    #[must_use]
    pub fn valid(&self) -> bool {
        let navigation = &self.navigation;
        let [bottom, top] = navigation.floor_y;
        navigation.width > 0
            && navigation.depth > 0
            && navigation.width.checked_mul(navigation.depth).is_some()
            && navigation.origin.is_finite()
            && navigation.cell_size.is_finite()
            && navigation.cell_size > 0.0
            && bottom.is_finite()
            && top.is_finite()
            && top > bottom
            && bottom.abs() <= f64::from(f32::MAX)
            && top.abs() <= f64::from(f32::MAX)
            && navigation.max_step_height.is_finite()
            && navigation.max_step_height >= 0.0
            && navigation.max_slope_tan.is_finite()
            && navigation.max_slope_tan > 0.0
            && navigation.min_clearance.is_finite()
            && navigation.min_clearance >= 0.0
            && self.agent_radius.is_finite()
            && (Self::MIN_AGENT_RADIUS..=Self::MAX_AGENT_RADIUS).contains(&self.agent_radius)
            && self.agent_height.is_finite()
            && (Self::MIN_AGENT_HEIGHT..=Self::MAX_AGENT_HEIGHT).contains(&self.agent_height)
            && (1..=SceneNavMesh::MAX_POLYGONS).contains(&self.max_polygons)
    }
}

/// Resolved settings and geometry summary of an auto-baked [`SceneNavMesh`].
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NavMeshBakeMetadata {
    /// Effective sampled-grid settings after group overrides and headroom.
    pub navigation: SceneNavigationSettings,
    /// Effective agent radius in metres.
    pub agent_radius: f32,
    /// Effective agent height / headroom in metres (`navigation.min_clearance`).
    pub agent_height: f32,
    /// Active [`NavGroupElement`](super::super::NavGroupElement) name, if any.
    pub agent_group: Option<String>,
    /// Polygon budget used for this bake.
    pub max_polygons: usize,
    /// Number of walkable sampled cells before rectangle tiling.
    pub walkable_cells: usize,
    /// Number of rectangles produced before step risers were inserted.
    pub rectangles: usize,
    /// Number of step riser polygons inserted between elevation layers.
    pub risers: usize,
    /// Total polygon count of the published mesh.
    pub polygon_count: usize,
    /// Number of resolved off-mesh links in the published mesh.
    #[serde(default)]
    pub link_count: usize,
    /// Deterministic fingerprint of the effective settings, baked polygons and
    /// resolved links.
    pub fingerprint: [u8; 32],
}

impl NavMeshBakeMetadata {
    /// Sampled grid cell size in metres, i.e. the bake voxel size.
    #[must_use]
    pub fn voxel_size(&self) -> f32 {
        self.navigation.cell_size
    }
}

/// Internal resolved bake request: effective grid settings plus budget.
struct BakeRequest {
    navigation: SceneNavigationSettings,
    agent_radius: f32,
    agent_height: f32,
    max_polygons: usize,
    agent_group: Option<String>,
    ledge_drop_height: f32,
    max_jump_across_distance: f32,
    min_region_area: f32,
}

impl BakeRequest {
    fn new(
        scene: &SceneGraph,
        settings: NavMeshBakeSettings,
        group_name: Option<&str>,
    ) -> Result<Self, SceneNavigationError> {
        if !settings.valid() {
            return Err(SceneNavigationError::InvalidNavMeshBake);
        }
        super::validate_descriptors(scene)?;
        let mut request = Self {
            navigation: settings.navigation,
            agent_radius: settings.agent_radius,
            agent_height: settings.agent_height,
            max_polygons: settings.max_polygons,
            agent_group: None,
            ledge_drop_height: 0.0,
            max_jump_across_distance: 0.0,
            min_region_area: 0.0,
        };
        request.navigation.min_clearance =
            request.navigation.min_clearance.max(settings.agent_height);
        if let Some(name) = group_name {
            let resolved = group::resolve(scene, name)?;
            request.navigation.max_step_height = resolved.max_climb_height;
            request.navigation.max_slope_tan = resolved.max_slope_tan();
            request.navigation.min_clearance = resolved.height;
            request.agent_radius = resolved.radius;
            request.agent_height = resolved.height;
            request.agent_group = Some(name.to_owned());
            request.ledge_drop_height = resolved.ledge_drop_height;
            request.max_jump_across_distance = resolved.max_jump_across_distance;
            request.min_region_area = resolved.min_region_area;
        }
        Ok(request)
    }
}

impl SceneNavMesh {
    /// Auto-bakes a polygon navigation mesh from the scene's static colliders.
    ///
    /// The walkable cells come from the same sampled heightfield as
    /// [`SceneNavigationGrid::build`](super::super::SceneNavigationGrid::build):
    /// floor raycasts, headroom, active bounds, obstacle carving and area costs
    /// all apply. The cells are tiled into convex planar rectangles; adjacent
    /// rectangles share full edges (step boundaries get a vertical riser) so
    /// the ordinary [`NavMesh`] portal graph routes over them.
    ///
    /// Authored [`NavPolygonElement`](super::NavPolygonElement) and
    /// [`NavMeshLinkElement`](super::NavMeshLinkElement) components are
    /// ignored. Active world-space
    /// [`NavLinkElement`](super::super::NavLinkElement) links are resolved to
    /// the baked polygons and added as off-mesh links; see the module
    /// documentation for endpoint snapping, midpoint and validation rules.
    ///
    /// # Errors
    /// Rejects invalid settings ([`SceneNavigationError::InvalidNavMeshBake`]),
    /// scene metadata validation failures, an empty walkable result
    /// ([`SceneNavigationError::EmptyNavMeshBake`]), an exceeded polygon budget
    /// ([`SceneNavigationError::NavMeshBakeCapacity`]), invalid authored
    /// world-space links ([`SceneNavigationError::BakedNavLinkEndpoint`],
    /// [`SceneNavigationError::AuthoredLink`],
    /// [`SceneNavigationError::DuplicateNavMeshLink`],
    /// [`SceneNavigationError::BakedNavLinkCapacity`]) and underlying
    /// physics/grid budget failures.
    pub fn bake(
        scene: &SceneGraph,
        settings: NavMeshBakeSettings,
        max_cells: usize,
        collider_capacity: usize,
        budget: &mut SupportQueryBudget,
    ) -> Result<Self, SceneNavigationError> {
        let request = BakeRequest::new(scene, settings, None)?;
        bake_resolved(scene, request, max_cells, collider_capacity, budget)
    }

    /// Auto-bakes a polygon mesh using an active
    /// [`NavGroupElement`](super::super::NavGroupElement)'s agent profile.
    ///
    /// Group `height`, `max_climb_height`, `max_slope_degrees`, `radius`,
    /// `ledge_drop_height`, `max_jump_across_distance` and `min_region_area`
    /// override the matching navigation/agent fields exactly like
    /// [`NpcDestination`](super::super::NpcDestination::group) resolution:
    /// `agent_radius`/`agent_height` from `settings` are replaced by the
    /// group's `radius`/`height`. The region, floor band and polygon budget
    /// still come from `settings`. The group's `ledge_drop_height` and
    /// `max_jump_across_distance` also add directed ledge-drop and jump-across
    /// portals to the baked portal graph (see module documentation). A
    /// [`NavLinkElement`](super::super::NavLinkElement) whose `agent_group`
    /// names this group (or is absent) is applied; other group-gated links are
    /// skipped, matching sampled-grid link application.
    ///
    /// # Errors
    /// Same as [`Self::bake`], plus [`SceneNavigationError::UnknownNavGroup`]
    /// for a missing or inactive group.
    pub fn bake_with_group(
        scene: &SceneGraph,
        settings: NavMeshBakeSettings,
        group: &str,
        max_cells: usize,
        collider_capacity: usize,
        budget: &mut SupportQueryBudget,
    ) -> Result<Self, SceneNavigationError> {
        let request = BakeRequest::new(scene, settings, Some(group))?;
        bake_resolved(scene, request, max_cells, collider_capacity, budget)
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "one staged bake: grid build, tiling, conforming, risers and publication"
)]
fn bake_resolved(
    scene: &SceneGraph,
    request: BakeRequest,
    max_cells: usize,
    collider_capacity: usize,
    budget: &mut SupportQueryBudget,
) -> Result<SceneNavMesh, SceneNavigationError> {
    let resolved = ResolvedGridSettings {
        settings: request.navigation,
        agent_radius: request.agent_radius,
        area_filter: area::AreaFilter::default(),
        cost_overrides: BTreeMap::new(),
        agent_group: request.agent_group.clone(),
        ledge_drop_height: request.ledge_drop_height,
        max_jump_across_distance: request.max_jump_across_distance,
        min_region_area: request.min_region_area,
    };
    let grid = SceneNavigationGrid::build_configured(
        scene,
        resolved,
        max_cells,
        collider_capacity,
        budget,
    )?;
    let elevations = grid.walkable_elevations()?;
    let active_bounds = super::super::bounds::active(scene)?;
    let active_areas = area::active_sorted(scene)?;
    let active_obstacles = super::super::obstacle::active_sorted(scene)?;
    let width = request.navigation.width;
    let depth = request.navigation.depth;
    let cell_size = request.navigation.cell_size;
    let mut cells = vec![
        CellSample {
            walkable: false,
            elevation: 0.0,
            area: None,
        };
        width * depth
    ];
    let mut walkable_cells = 0_usize;
    for z in 0..depth {
        for x in 0..width {
            let Some(elevation) = elevations[z * width + x] else {
                continue;
            };
            let centre_x = request.navigation.origin.x + (x as f64 + 0.5) * f64::from(cell_size);
            let centre_z = request.navigation.origin.y + (z as f64 + 0.5) * f64::from(cell_size);
            let area = active_areas
                .iter()
                .position(|candidate| candidate.bounds.contains_xz(centre_x, centre_z));
            cells[z * width + x] = CellSample {
                walkable: true,
                elevation,
                area,
            };
            walkable_cells += 1;
        }
    }
    let geometry = GridGeometry {
        cells: &cells,
        width,
        depth,
        origin_x: request.navigation.origin.x,
        origin_z: request.navigation.origin.y,
        cell_size,
        settings: request.navigation,
        ledge_drop_height: request.ledge_drop_height,
    };
    let mut rects = geometry.decompose();
    if rects.is_empty() {
        return Err(SceneNavigationError::EmptyNavMeshBake);
    }
    conform_rects(&geometry, &mut rects, request.max_polygons)?;
    let rectangles = rects.len();
    let BakedPolygons {
        polygons,
        areas,
        risers,
    } = build_polygons(&geometry, &rects, request.max_polygons)?;
    let polygon_count = polygons.len();
    let polygon_areas: Vec<Option<String>> = areas
        .iter()
        .map(|area| area.map(|index| active_areas[index].name.clone()))
        .collect();
    let polygon_costs: Vec<f32> = areas
        .iter()
        .map(|area| area.map_or(1.0, |index| active_areas[index].cost))
        .collect();
    let polygon_blocked = vec![false; polygon_count];
    let mut mesh = NavMesh::new(polygons, request.max_polygons).map_err(map_mesh_error)?;
    let resolved_links = links::resolve_baked_links(
        scene,
        &mesh,
        request.navigation.min_clearance,
        request.agent_group.as_deref(),
        &active_areas,
    )?;
    links::add_baked_links(&mut mesh, &resolved_links)?;
    portals::add_jump_ledge_portals(
        &mut mesh,
        &geometry,
        &rects,
        request.max_jump_across_distance,
    )
    .map_err(SceneNavigationError::Navigation)?;
    let link_count = mesh.link_count();
    let fingerprint = bake_fingerprint(
        &request,
        active_bounds.as_ref(),
        &mesh,
        &polygon_areas,
        &polygon_costs,
        walkable_cells,
        rectangles,
        risers,
        &resolved_links,
    );
    let metadata = NavMeshBakeMetadata {
        navigation: request.navigation,
        agent_radius: request.agent_radius,
        agent_height: request.navigation.min_clearance,
        agent_group: request.agent_group.clone(),
        max_polygons: request.max_polygons,
        walkable_cells,
        rectangles,
        risers,
        polygon_count,
        link_count,
        fingerprint,
    };
    Ok(SceneNavMesh {
        mesh,
        polygon_count,
        link_count,
        bounds: active_bounds,
        polygon_areas,
        polygon_costs,
        polygon_blocked,
        obstacles: active_obstacles,
        bake: Some(metadata),
    })
}

/// Polygons produced from the conformed rectangles, in deterministic order:
/// rectangles first, then any step risers sorted by boundary key.
struct BakedPolygons {
    polygons: Vec<NavPolygon>,
    areas: Vec<Option<usize>>,
    risers: usize,
}

/// Builds rectangle quads plus the risers that join connected elevation steps.
fn build_polygons(
    geometry: &GridGeometry<'_>,
    rects: &[Rect],
    max_polygons: usize,
) -> Result<BakedPolygons, SceneNavigationError> {
    let corner_tables: Vec<[[f32; 3]; 4]> = rects
        .iter()
        .map(|rect| rect_corners(rect, geometry))
        .collect();
    let mut polygons: Vec<NavPolygon> = Vec::with_capacity(rects.len());
    let mut areas: Vec<Option<usize>> = Vec::with_capacity(rects.len());
    for (index, rect) in rects.iter().enumerate() {
        let polygon = NavPolygon::new(corner_tables[index].to_vec())
            .map_err(|_| SceneNavigationError::InvalidNavMeshBake)?;
        polygons.push(polygon);
        areas.push(rect.area);
    }
    let mut risers = 0_usize;
    for (key, entries) in &edge_map(rects) {
        if entries.len() != 2 {
            continue;
        }
        let mask = geometry.boundary_mask(*key);
        if mask.is_empty() || mask.iter().all(|connected| !*connected) {
            continue;
        }
        if !mask.iter().all(|connected| *connected) {
            return Err(SceneNavigationError::InvalidNavMeshBake);
        }
        let (first, first_edge) = entries[0];
        let (second, second_edge) = entries[1];
        let [a0, a1] = edge_endpoints(&rects[first], first_edge, &corner_tables[first], *key);
        let [b0, b1] = edge_endpoints(&rects[second], second_edge, &corner_tables[second], *key);
        if quantized_edge_match(a0, a1, b0, b1) {
            continue;
        }
        let vertices =
            riser_vertices([a0, a1], [b0, b1]).ok_or(SceneNavigationError::InvalidNavMeshBake)?;
        let polygon =
            NavPolygon::new(vertices).map_err(|_| SceneNavigationError::InvalidNavMeshBake)?;
        let area = if rects[first].area == rects[second].area {
            rects[first].area
        } else {
            None
        };
        polygons.push(polygon);
        areas.push(area);
        risers += 1;
        if polygons.len() > max_polygons {
            return Err(SceneNavigationError::NavMeshBakeCapacity);
        }
    }
    Ok(BakedPolygons {
        polygons,
        areas,
        risers,
    })
}

fn map_mesh_error(error: NavigationError) -> SceneNavigationError {
    match error {
        NavigationError::Capacity => SceneNavigationError::NavMeshBakeCapacity,
        other => SceneNavigationError::Navigation(other),
    }
}

/// Sampled walkable cell: elevation plus the most specific active area index.
#[derive(Clone, Copy, Debug)]
struct CellSample {
    walkable: bool,
    elevation: f32,
    area: Option<usize>,
}

/// A fitted plane `y = a * local_x + b * local_z + c` in grid-local coordinates.
#[derive(Clone, Copy, Debug)]
struct Plane {
    a: f32,
    b: f32,
    c: f32,
}

impl Plane {
    fn elevation(&self, local_x: f32, local_z: f32) -> f32 {
        self.a * local_x + self.b * local_z + self.c
    }
}

struct PlaneFit {
    plane: Plane,
    residual: f32,
    /// Index (in row-major sample order) of the worst-fitting sample.
    worst: usize,
}

/// Axis-aligned cell rectangle with the affine surface fitted to its cells.
#[derive(Clone, Copy, Debug)]
struct Rect {
    x0: usize,
    x1: usize,
    z0: usize,
    z1: usize,
    area: Option<usize>,
    plane: Plane,
}

/// Integer grid edge key, normalized so both orientations map to one portal.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
struct EdgeKey {
    a: (usize, usize),
    b: (usize, usize),
}

impl EdgeKey {
    fn new(a: (usize, usize), b: (usize, usize)) -> Self {
        if a <= b {
            Self { a, b }
        } else {
            Self { a: b, b: a }
        }
    }
}

/// Shared sampling context for decomposition and portal connectivity.
struct GridGeometry<'a> {
    cells: &'a [CellSample],
    width: usize,
    depth: usize,
    origin_x: f64,
    origin_z: f64,
    cell_size: f32,
    settings: SceneNavigationSettings,
    ledge_drop_height: f32,
}

impl GridGeometry<'_> {
    fn cell(&self, x: usize, z: usize) -> &CellSample {
        &self.cells[z * self.width + x]
    }

    /// Local grid coordinates of a cell centre (origin-relative, in metres).
    fn local_centre(&self, x: usize, z: usize) -> (f64, f64) {
        let size = f64::from(self.cell_size);
        ((x as f64 + 0.5) * size, (z as f64 + 0.5) * size)
    }

    /// Least-squares plane fit over the cell centres of a rectangle.
    fn plane_fit(&self, x0: usize, x1: usize, z0: usize, z1: usize) -> Option<PlaneFit> {
        let mut points = Vec::with_capacity((x1 - x0) * (z1 - z0));
        for z in z0..z1 {
            for x in x0..x1 {
                let cell = self.cell(x, z);
                if !cell.walkable {
                    return None;
                }
                let (local_x, local_z) = self.local_centre(x, z);
                points.push((local_x, local_z, f64::from(cell.elevation)));
            }
        }
        fit_affine(&points)
    }

    fn row_pieces(&self, z: usize) -> Vec<(usize, usize)> {
        let mut pieces = Vec::new();
        let mut x = 0;
        while x < self.width {
            if !self.cell(x, z).walkable {
                x += 1;
                continue;
            }
            let area = self.cell(x, z).area;
            let start = x;
            // A row piece may only merge cells the grid's step/slope rule
            // connects; a too-steep ramp therefore stays split at the cells.
            while x < self.width
                && self.cell(x, z).walkable
                && self.cell(x, z).area == area
                && (x == start || self.edge_connected(x - 1, z, x, z))
            {
                x += 1;
            }
            self.push_affine_pieces(z, start, x, &mut pieces);
        }
        pieces
    }

    /// Splits a walkable same-area row run into maximal affine sub-runs.
    fn push_affine_pieces(
        &self,
        z: usize,
        start: usize,
        end: usize,
        out: &mut Vec<(usize, usize)>,
    ) {
        if end - start <= 1 {
            out.push((start, end));
            return;
        }
        let Some(fit) = self.plane_fit(start, end, z, z + 1) else {
            out.push((start, end));
            return;
        };
        if fit.residual <= FIT_TOLERANCE {
            out.push((start, end));
            return;
        }
        let mut jump_at = start + 1;
        let mut max_jump = 0.0_f32;
        for x in start + 1..end {
            let jump = (self.cell(x, z).elevation - self.cell(x - 1, z).elevation).abs();
            if jump > max_jump {
                max_jump = jump;
                jump_at = x;
            }
        }
        let split = if max_jump > FIT_TOLERANCE * 4.0 {
            jump_at
        } else {
            (start + fit.worst).clamp(start + 1, end - 1)
        };
        self.push_affine_pieces(z, start, split, out);
        self.push_affine_pieces(z, split, end, out);
    }

    /// Greedy row runs plus vertical merge while the union stays affine.
    fn decompose(&self) -> Vec<Rect> {
        let mut rects: Vec<Rect> = Vec::new();
        let mut live: Vec<usize> = Vec::new();
        for z in 0..self.depth {
            let mut next_live = Vec::new();
            for (x0, x1) in self.row_pieces(z) {
                let area = self.cell(x0, z).area;
                let mut merged = false;
                for &index in &live {
                    let rect = rects[index];
                    if rect.x0 != x0 || rect.x1 != x1 || rect.area != area || rect.z1 != z {
                        continue;
                    }
                    // Every column across the shared row boundary must be a
                    // connected grid step before the rows may share one polygon.
                    if !(x0..x1).all(|x| self.edge_connected(x, z - 1, x, z)) {
                        continue;
                    }
                    let Some(fit) = self.plane_fit(x0, x1, rect.z0, z + 1) else {
                        continue;
                    };
                    if fit.residual <= FIT_TOLERANCE {
                        rects[index].z1 = z + 1;
                        rects[index].plane = fit.plane;
                        next_live.push(index);
                        merged = true;
                        break;
                    }
                }
                if merged {
                    continue;
                }
                let Some(fit) = self.plane_fit(x0, x1, z, z + 1) else {
                    continue;
                };
                rects.push(Rect {
                    x0,
                    x1,
                    z0: z,
                    z1: z + 1,
                    area,
                    plane: fit.plane,
                });
                next_live.push(rects.len() - 1);
            }
            live = next_live;
        }
        rects
    }

    /// Both-direction 4-neighbour step test matching the heightfield's
    /// `can_step` step/slope rule (one-way ledge drops become directed
    /// auto-portals rather than shared-edge portals).
    fn edge_connected(&self, a_x: usize, a_z: usize, b_x: usize, b_z: usize) -> bool {
        let a = self.cell(a_x, a_z);
        let b = self.cell(b_x, b_z);
        if !a.walkable || !b.walkable {
            return false;
        }
        step_allowed(
            a.elevation,
            b.elevation,
            &self.settings,
            self.ledge_drop_height,
        ) && step_allowed(
            b.elevation,
            a.elevation,
            &self.settings,
            self.ledge_drop_height,
        )
    }

    /// Connectivity of every cell pair along a boundary edge, in boundary order.
    fn boundary_mask(&self, key: EdgeKey) -> Vec<bool> {
        let (a, b) = (key.a, key.b);
        if a.1 == b.1 {
            let z = a.1;
            if z == 0 || z >= self.depth {
                return Vec::new();
            }
            (a.0..b.0)
                .map(|x| self.edge_connected(x, z - 1, x, z))
                .collect()
        } else {
            let x = a.0;
            if x == 0 || x >= self.width {
                return Vec::new();
            }
            (a.1..b.1)
                .map(|z| self.edge_connected(x - 1, z, x, z))
                .collect()
        }
    }
}

fn step_allowed(from: f32, to: f32, settings: &SceneNavigationSettings, ledge: f32) -> bool {
    let dh = to - from;
    let step = dh.abs();
    let slope = step / settings.cell_size;
    if step <= settings.max_step_height && slope <= settings.max_slope_tan {
        return true;
    }
    dh < 0.0 && -dh <= ledge
}

/// Fits `y = a x + b z + c` to local sample points and reports the worst residual.
fn fit_affine(points: &[(f64, f64, f64)]) -> Option<PlaneFit> {
    let count = points.len();
    if count == 0 {
        return None;
    }
    let count_f = count as f64;
    let mut sum_x = 0.0_f64;
    let mut sum_z = 0.0_f64;
    let mut sum_y = 0.0_f64;
    for &(x, z, y) in points {
        sum_x += x;
        sum_z += z;
        sum_y += y;
    }
    let mean_x = sum_x / count_f;
    let mean_z = sum_z / count_f;
    let mean_y = sum_y / count_f;
    let same_x = points.iter().all(|point| point.0 == points[0].0);
    let same_z = points.iter().all(|point| point.1 == points[0].1);
    let (a, b) = if same_x && same_z {
        (0.0, 0.0)
    } else if same_x {
        let mut zz = 0.0_f64;
        let mut zy = 0.0_f64;
        for &(_, z, y) in points {
            zz += (z - mean_z) * (z - mean_z);
            zy += (z - mean_z) * (y - mean_y);
        }
        (0.0, if zz > 0.0 { zy / zz } else { 0.0 })
    } else if same_z {
        let mut xx = 0.0_f64;
        let mut xy = 0.0_f64;
        for &(x, _, y) in points {
            xx += (x - mean_x) * (x - mean_x);
            xy += (x - mean_x) * (y - mean_y);
        }
        (if xx > 0.0 { xy / xx } else { 0.0 }, 0.0)
    } else {
        let mut xx = 0.0_f64;
        let mut zz = 0.0_f64;
        let mut xz = 0.0_f64;
        let mut xy = 0.0_f64;
        let mut zy = 0.0_f64;
        for &(x, z, y) in points {
            let dx = x - mean_x;
            let dz = z - mean_z;
            let dy = y - mean_y;
            xx += dx * dx;
            zz += dz * dz;
            xz += dx * dz;
            xy += dx * dy;
            zy += dz * dy;
        }
        let det = xx * zz - xz * xz;
        if det.abs() <= f64::EPSILON {
            (0.0, 0.0)
        } else {
            ((xy * zz - zy * xz) / det, (zy * xx - xy * xz) / det)
        }
    };
    let c = mean_y - a * mean_x - b * mean_z;
    let plane = Plane {
        a: a as f32,
        b: b as f32,
        c: c as f32,
    };
    let mut residual = 0.0_f32;
    let mut worst = 0;
    for (index, &(x, z, y)) in points.iter().enumerate() {
        let error = (y - f64::from(plane.elevation(x as f32, z as f32))).abs() as f32;
        if error > residual {
            residual = error;
            worst = index;
        }
    }
    Some(PlaneFit {
        plane,
        residual,
        worst,
    })
}

fn rect_corner_grid(rect: &Rect) -> [(usize, usize); 4] {
    [
        (rect.x0, rect.z0),
        (rect.x1, rect.z0),
        (rect.x1, rect.z1),
        (rect.x0, rect.z1),
    ]
}

fn rect_edges(rect: &Rect) -> [EdgeKey; 4] {
    let corners = rect_corner_grid(rect);
    std::array::from_fn(|edge| EdgeKey::new(corners[edge], corners[(edge + 1) % 4]))
}

fn edge_map(rects: &[Rect]) -> BTreeMap<EdgeKey, Vec<(usize, usize)>> {
    let mut map: BTreeMap<EdgeKey, Vec<(usize, usize)>> = BTreeMap::new();
    for (index, rect) in rects.iter().enumerate() {
        for (edge, key) in rect_edges(rect).into_iter().enumerate() {
            map.entry(key).or_default().push((index, edge));
        }
    }
    map
}

/// World-space corners of a rectangle in winding order
/// `[north-west, north-east, south-east, south-west]` (up-facing negative-Y
/// normal, matching authored polygon winding).
fn rect_corners(rect: &Rect, geometry: &GridGeometry<'_>) -> [[f32; 3]; 4] {
    let boundary = |index: usize| (index as f32) * geometry.cell_size;
    let local = [
        (boundary(rect.x0), boundary(rect.z0)),
        (boundary(rect.x1), boundary(rect.z0)),
        (boundary(rect.x1), boundary(rect.z1)),
        (boundary(rect.x0), boundary(rect.z1)),
    ];
    local.map(|(local_x, local_z)| {
        [
            (geometry.origin_x + f64::from(local_x)) as f32,
            rect.plane.elevation(local_x, local_z),
            (geometry.origin_z + f64::from(local_z)) as f32,
        ]
    })
}

/// Endpoints of rectangle `edge`, oriented from `key.a` to `key.b`.
fn edge_endpoints(
    rect: &Rect,
    edge: usize,
    corners: &[[f32; 3]; 4],
    key: EdgeKey,
) -> [[f32; 3]; 2] {
    let grid = rect_corner_grid(rect);
    let next = (edge + 1) % 4;
    if grid[edge] == key.a {
        [corners[edge], corners[next]]
    } else {
        [corners[next], corners[edge]]
    }
}

/// Whether the core mesh's quantized edge keys would treat two edges as shared.
fn quantized_edge_match(a0: [f32; 3], a1: [f32; 3], b0: [f32; 3], b1: [f32; 3]) -> bool {
    let a0 = quantize(a0);
    let a1 = quantize(a1);
    let b0 = quantize(b0);
    let b1 = quantize(b1);
    (a0 == b0 && a1 == b1) || (a0 == b1 && a1 == b0)
}

fn quantize(point: [f32; 3]) -> [i64; 3] {
    point.map(|value| (f64::from(value) / EDGE_QUANTUM).round() as i64)
}

/// Builds the vertical riser joining two same-XZ boundary edges at different
/// elevations. Returns `None` when the edge elevations cross (no planar riser).
fn riser_vertices(a: [[f32; 3]; 2], b: [[f32; 3]; 2]) -> Option<Vec<[f32; 3]>> {
    let a_le_b = a[0][1] <= b[0][1] && a[1][1] <= b[1][1];
    let b_le_a = b[0][1] <= a[0][1] && b[1][1] <= a[1][1];
    let (low, high) = if a_le_b {
        (a, b)
    } else if b_le_a {
        (b, a)
    } else {
        return None;
    };
    let mut points = vec![low[0], low[1], high[1], high[0]];
    points.dedup();
    if points.len() > 1 && points[0] == points[points.len() - 1] {
        points.pop();
    }
    (points.len() >= 3).then_some(points)
}

/// Splits T-junction vertices until every shared boundary is a full edge.
fn t_junction_splits(rects: &[Rect]) -> (Vec<BTreeSet<usize>>, Vec<BTreeSet<usize>>) {
    let mut x_splits: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); rects.len()];
    let mut z_splits: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); rects.len()];
    for (index, rect) in rects.iter().enumerate() {
        for (other_index, other) in rects.iter().enumerate() {
            if index == other_index {
                continue;
            }
            if (rect.z1 == other.z0 || rect.z0 == other.z1)
                && rect.x0.max(other.x0) < rect.x1.min(other.x1)
            {
                for x in [other.x0, other.x1] {
                    if x > rect.x0 && x < rect.x1 {
                        x_splits[index].insert(x);
                    }
                }
            }
            if (rect.x1 == other.x0 || rect.x0 == other.x1)
                && rect.z0.max(other.z0) < rect.z1.min(other.z1)
            {
                for z in [other.z0, other.z1] {
                    if z > rect.z0 && z < rect.z1 {
                        z_splits[index].insert(z);
                    }
                }
            }
        }
    }
    (x_splits, z_splits)
}

fn has_splits(x_splits: &[BTreeSet<usize>], z_splits: &[BTreeSet<usize>]) -> bool {
    x_splits.iter().any(|set| !set.is_empty()) || z_splits.iter().any(|set| !set.is_empty())
}

fn split_rects(
    rects: &[Rect],
    x_splits: &[BTreeSet<usize>],
    z_splits: &[BTreeSet<usize>],
    max_polygons: usize,
) -> Result<Vec<Rect>, SceneNavigationError> {
    let mut out = Vec::new();
    for (index, rect) in rects.iter().enumerate() {
        let mut xs = vec![rect.x0];
        xs.extend(
            x_splits[index]
                .iter()
                .copied()
                .filter(|x| *x > rect.x0 && *x < rect.x1),
        );
        xs.push(rect.x1);
        xs.sort_unstable();
        xs.dedup();
        let mut zs = vec![rect.z0];
        zs.extend(
            z_splits[index]
                .iter()
                .copied()
                .filter(|z| *z > rect.z0 && *z < rect.z1),
        );
        zs.push(rect.z1);
        zs.sort_unstable();
        zs.dedup();
        for x_window in xs.windows(2) {
            for z_window in zs.windows(2) {
                out.push(Rect {
                    x0: x_window[0],
                    x1: x_window[1],
                    z0: z_window[0],
                    z1: z_window[1],
                    area: rect.area,
                    plane: rect.plane,
                });
                if out.len() > max_polygons {
                    return Err(SceneNavigationError::NavMeshBakeCapacity);
                }
            }
        }
    }
    Ok(out)
}

/// Boundary pieces where only part of the cell pairs are step-connected.
fn mixed_boundary_splits(
    geometry: &GridGeometry<'_>,
    rects: &[Rect],
) -> (Vec<BTreeSet<usize>>, Vec<BTreeSet<usize>>) {
    let mut x_splits: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); rects.len()];
    let mut z_splits: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); rects.len()];
    for (key, entries) in &edge_map(rects) {
        if entries.len() != 2 {
            continue;
        }
        let mask = geometry.boundary_mask(*key);
        if mask.is_empty() || mask.iter().all(|connected| *connected) {
            continue;
        }
        if mask.iter().all(|connected| !*connected) {
            continue;
        }
        let horizontal = key.a.1 == key.b.1;
        for position in 1..mask.len() {
            if mask[position] == mask[position - 1] {
                continue;
            }
            for &(rect_index, _) in entries {
                if horizontal {
                    x_splits[rect_index].insert(key.a.0 + position);
                } else {
                    z_splits[rect_index].insert(key.a.1 + position);
                }
            }
        }
    }
    (x_splits, z_splits)
}

/// Alternates T-junction conforming with mixed-step boundary splits.
fn conform_rects(
    geometry: &GridGeometry<'_>,
    rects: &mut Vec<Rect>,
    max_polygons: usize,
) -> Result<(), SceneNavigationError> {
    loop {
        let (x_splits, z_splits) = t_junction_splits(rects);
        if has_splits(&x_splits, &z_splits) {
            *rects = split_rects(rects, &x_splits, &z_splits, max_polygons)?;
            continue;
        }
        let (x_splits, z_splits) = mixed_boundary_splits(geometry, rects);
        if has_splits(&x_splits, &z_splits) {
            *rects = split_rects(rects, &x_splits, &z_splits, max_polygons)?;
            continue;
        }
        break;
    }
    Ok(())
}

fn hash_f32(hasher: &mut blake3::Hasher, value: f32) {
    hasher.update(&value.to_bits().to_le_bytes());
}

fn hash_f64(hasher: &mut blake3::Hasher, value: f64) {
    hasher.update(&value.to_bits().to_le_bytes());
}

fn hash_optional_str(hasher: &mut blake3::Hasher, value: Option<&str>) {
    match value {
        Some(text) => {
            hasher.update(&[1]);
            hasher.update(&(text.len() as u64).to_le_bytes());
            hasher.update(text.as_bytes());
        }
        None => {
            hasher.update(&[0]);
        }
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "deterministic digest covers settings, bounds, polygons, areas and links in one pass"
)]
fn bake_fingerprint(
    request: &BakeRequest,
    bounds: Option<&NavBounds>,
    mesh: &NavMesh,
    polygon_areas: &[Option<String>],
    polygon_costs: &[f32],
    walkable_cells: usize,
    rectangles: usize,
    risers: usize,
    links: &[NavMeshLink],
) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"voxy.navmesh.bake.v1");
    let navigation = &request.navigation;
    hash_f64(&mut hasher, navigation.origin.x);
    hash_f64(&mut hasher, navigation.origin.y);
    hasher.update(&(navigation.width as u64).to_le_bytes());
    hasher.update(&(navigation.depth as u64).to_le_bytes());
    hash_f32(&mut hasher, navigation.cell_size);
    hash_f64(&mut hasher, navigation.floor_y[0]);
    hash_f64(&mut hasher, navigation.floor_y[1]);
    hash_f32(&mut hasher, navigation.max_step_height);
    hash_f32(&mut hasher, navigation.max_slope_tan);
    hash_f32(&mut hasher, navigation.min_clearance);
    hash_f32(&mut hasher, request.agent_radius);
    hash_f32(&mut hasher, request.agent_height);
    hash_f32(&mut hasher, request.ledge_drop_height);
    hash_f32(&mut hasher, request.max_jump_across_distance);
    hash_f32(&mut hasher, request.min_region_area);
    hasher.update(&(request.max_polygons as u64).to_le_bytes());
    hash_optional_str(&mut hasher, request.agent_group.as_deref());
    match bounds {
        Some(bounds) => {
            hasher.update(&[1]);
            for value in bounds.min.into_iter().chain(bounds.max) {
                hash_f32(&mut hasher, value);
            }
        }
        None => {
            hasher.update(&[0]);
        }
    }
    hasher.update(&(walkable_cells as u64).to_le_bytes());
    hasher.update(&(rectangles as u64).to_le_bytes());
    hasher.update(&(risers as u64).to_le_bytes());
    hasher.update(&(mesh.polygon_count() as u64).to_le_bytes());
    for index in 0..mesh.polygon_count() {
        let vertices = mesh
            .polygon_vertices(index)
            .expect("published polygon index is in range");
        hasher.update(&(vertices.len() as u64).to_le_bytes());
        for vertex in vertices {
            for value in vertex {
                hash_f32(&mut hasher, *value);
            }
        }
        hash_optional_str(&mut hasher, polygon_areas[index].as_deref());
        hash_f32(&mut hasher, polygon_costs[index]);
    }
    // Link-free bakes keep the round-43 digest stream byte-identical. Adding
    // resolved links (or changing any of their polygon endpoints, midpoint,
    // cost or direction) appends data and changes the digest.
    if !links.is_empty() {
        hasher.update(&(links.len() as u64).to_le_bytes());
        for link in links {
            hasher.update(&(link.from as u64).to_le_bytes());
            hasher.update(&(link.to as u64).to_le_bytes());
            for value in link.midpoint {
                hash_f32(&mut hasher, value);
            }
            hash_f32(&mut hasher, link.cost);
            hasher.update(&[u8::from(link.bidirectional)]);
        }
    }
    let digest = hasher.finalize();
    *digest.as_bytes()
}

#[cfg(test)]
mod link_tests;
#[cfg(test)]
mod portal_tests;
#[cfg(test)]
mod tests;
