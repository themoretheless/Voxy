//! Editor viewport geometry for authored polygon/grid navigation and route previews.
//!
//! Geometry is world-space and drawn with the overlay pipeline (depth-independent,
//! painter-ordered alpha blending) after world draws and before selection/gizmo
//! outlines. A small elevation offset keeps it readable above authored surfaces.
//! Covers convex polygon fills/borders, polygon and grid off-mesh links,
//! destination markers, selected polygon or heightfield route previews, and the
//! selected heightfield region bounds plus bounded walkable/blocked/path cell
//! heatmap.
use crate::{App, Graphics};
use glam::{Mat4, Vec3};
use std::collections::BTreeMap;
use voxy_gameplay::{
    CharacterBody, CharacterPhysics, NavBoundsElement, NavLinkElement, NavMeshBakeElement,
    NavMeshLinkElement, NavPolygonElement, NpcDestination, NpcNavMeshDestination, NpcRoute,
    SceneNavMesh, SceneNavigationGrid, SupportQueryBudget, validate_authoring_game_descriptors,
    validate_authoring_navmesh,
};
use voxy_render::{SceneError, SceneMesh, SceneRenderer, SceneVertex};
use voxy_scene::{NodeId, ObjectId, SceneGraph};

/// Maximum active polygons represented in one overlay frame.
pub(crate) const MAX_OVERLAY_POLYGONS: usize = SceneNavMesh::MAX_POLYGONS;
/// Maximum links represented in one overlay frame (matches core link capacity).
pub(crate) const MAX_OVERLAY_LINKS: usize = 1024;
/// Maximum authored grid links represented in one overlay frame.
///
/// Shared with gameplay route preparation so the overlay draws the same bounded
/// link set that grid route planning applies.
pub(crate) const MAX_OVERLAY_GRID_LINKS: usize = SceneNavigationGrid::MAX_AUTHORED_LINKS;
/// Maximum sampled grid cells rendered in one overlay heatmap frame.
///
/// Larger selected regions are still sampled for diagnostics (up to the
/// gameplay route ceiling), but only the first row-major cells are emitted and
/// omitted cells are counted in `skipped`.
pub(crate) const MAX_OVERLAY_GRID_CELLS: usize = 256;
/// Maximum destination/goal markers represented in one overlay frame.
pub(crate) const MAX_OVERLAY_DESTINATIONS: usize = 512;
/// Collider capacity and query budget used for bounded grid route previews.
const OVERLAY_VALIDATION_CAPACITY: usize = 128;
const OVERLAY_GRID_COLLIDER_CAPACITY: usize = OVERLAY_VALIDATION_CAPACITY;
const OVERLAY_GRID_QUERY_BUDGET: usize = 65_536;
/// Hard vertex cap for one overlay mesh; overflow truncates deterministically.
const MAX_OVERLAY_VERTICES: usize = 98_304;
/// Hard index cap for one overlay mesh.
const MAX_OVERLAY_INDICES: usize = 196_608;

const POLYGON_FILL_COLOR: [f32; 4] = [0.18, 0.72, 0.52, 0.22];
const POLYGON_BORDER_COLOR: [f32; 4] = [0.32, 0.95, 0.68, 0.95];
const LINK_DIRECTED_COLOR: [f32; 4] = [1.0, 0.72, 0.22, 0.95];
const LINK_BIDIRECTIONAL_COLOR: [f32; 4] = [0.32, 0.72, 1.0, 0.95];
const GRID_LINK_DIRECTED_COLOR: [f32; 4] = [1.0, 0.42, 0.35, 0.95];
const GRID_LINK_BIDIRECTIONAL_COLOR: [f32; 4] = [0.82, 0.52, 1.0, 0.95];
const GRID_REGION_COLOR: [f32; 4] = [0.55, 0.86, 1.0, 0.95];
const GRID_CELL_WALKABLE_COLOR: [f32; 4] = [0.18, 0.78, 0.88, 0.22];
const GRID_CELL_BLOCKED_COLOR: [f32; 4] = [0.95, 0.28, 0.28, 0.32];
const GRID_CELL_PATH_COLOR: [f32; 4] = [1.0, 0.9, 0.3, 0.38];
const DESTINATION_COLOR: [f32; 4] = [1.0, 0.36, 0.66, 0.9];
const DESTINATION_CORE_COLOR: [f32; 4] = [1.0, 0.9, 0.95, 1.0];
const GRID_DESTINATION_COLOR: [f32; 4] = [0.72, 0.55, 1.0, 0.9];
const GRID_DESTINATION_CORE_COLOR: [f32; 4] = [0.92, 0.88, 1.0, 1.0];
const ROUTE_COLOR: [f32; 4] = [1.0, 0.95, 0.3, 0.95];
const ROUTE_WAYPOINT_COLOR: [f32; 4] = [1.0, 1.0, 0.8, 1.0];
const ROUTE_START_COLOR: [f32; 4] = [0.35, 0.95, 1.0, 1.0];
/// Fractional inset of each heatmap cell quad from its cell bounds.
const GRID_CELL_INSET: f32 = 0.08;
/// Region outline width multiplier relative to `line_width`.
const GRID_REGION_LINE_SCALE: f32 = 1.25;

/// World-space styling for the navmesh debug overlay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NavMeshOverlayStyle {
    /// Upward Y offset applied to every overlay position.
    pub elevation: f32,
    /// Full world-space width of polygon borders, link lines and route lines.
    pub line_width: f32,
    /// World-space radius of destination and waypoint diamond markers.
    pub marker_radius: f32,
    /// Base world-space length of link and route arrowheads.
    pub arrow_length: f32,
}

impl Default for NavMeshOverlayStyle {
    fn default() -> Self {
        Self {
            elevation: 0.02,
            line_width: 0.025,
            marker_radius: 0.12,
            arrow_length: 0.18,
        }
    }
}

impl NavMeshOverlayStyle {
    fn sanitized(self) -> Self {
        let default = Self::default();
        let non_negative = |value: f32, fallback: f32| {
            if value.is_finite() && value >= 0.0 {
                value
            } else {
                fallback
            }
        };
        Self {
            elevation: if self.elevation.is_finite() {
                self.elevation
            } else {
                default.elevation
            },
            line_width: non_negative(self.line_width, default.line_width),
            marker_radius: non_negative(self.marker_radius, default.marker_radius),
            arrow_length: non_negative(self.arrow_length, default.arrow_length),
        }
    }
}

/// Result of planning a preview for the selected node.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NavMeshRouteStatus {
    /// A bounded polygon navmesh path or an authored route was available.
    Planned,
    /// The selected node had a polygon destination but the mesh/route was unusable.
    Unavailable,
}

/// Selected-route preview data. `waypoints` are unlifted world-space route points.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NavMeshRoutePreview {
    pub status: NavMeshRouteStatus,
    pub waypoints: Vec<[f32; 3]>,
}

/// Built overlay geometry and diagnostics for tests and future UI status.
#[derive(Debug)]
pub(crate) struct NavMeshOverlay {
    pub mesh: Option<SceneMesh>,
    pub polygon_count: usize,
    pub link_count: usize,
    pub grid_link_count: usize,
    pub destination_count: usize,
    /// Selected grid region outlines emitted (0 or 1).
    pub grid_region_count: usize,
    /// Sampled cells in the selected grid region.
    pub grid_cell_count: usize,
    /// Sampled walkable cells in the selected grid region.
    pub grid_walkable_count: usize,
    /// Sampled blocked/open cells in the selected grid region.
    pub grid_blocked_count: usize,
    /// Rendered route-path cells highlighted in the selected grid heatmap.
    pub grid_path_count: usize,
    /// Cells actually emitted in the bounded heatmap.
    pub grid_rendered_cell_count: usize,
    pub skipped: usize,
    pub unresolved_links: usize,
    pub route: Option<NavMeshRoutePreview>,
}

struct PolygonVisual {
    vertices: Vec<[f32; 3]>,
    centroid: [f32; 3],
    normal: Vec3,
}

/// Builds the complete navmesh overlay mesh from active authored components.
///
/// Invalid descriptors are skipped instead of failing the frame. Polygon link
/// endpoints resolve through `resolve` (typically durable IDs to runtime nodes);
/// unresolved polygon links still show their midpoint marker. Heightfield route
/// preview uses `NpcDestination::plan_route`, the same bounded grid snapshot and
/// authored grid-link admission as route preparation. Route preview is skipped
/// gracefully when the selected destination cannot be planned (including invalid,
/// out-of-grid, duplicate or over-capacity authored grid links).
///
/// For the selected active grid `NpcDestination`, the authored region bounds and
/// a bounded row-major cell heatmap (walkable / blocked / route cells) are emitted
/// using the same sampling budgets and settings as route preparation. Invalid,
/// over-capacity or over-budget regions are skipped with diagnostics instead of
/// failing the frame. Grid visuals are emitted before polygons/routes so the
/// selected route remains painter-last.
#[expect(
    clippy::too_many_lines,
    reason = "overlay layers are emitted in one deterministic order: grid region/heatmap, fills, borders, links, destinations, route"
)]
pub(crate) fn build(
    graph: &SceneGraph,
    resolve: impl Fn(&ObjectId) -> Option<NodeId>,
    selected: Option<NodeId>,
    style: NavMeshOverlayStyle,
) -> NavMeshOverlay {
    let style = style.sanitized();
    let mut builder = MeshBuilder::new(style.elevation);
    let mut skipped = 0_usize;
    let route = selected_route(graph, &resolve, selected);
    let mut grid_visual = GridVisualDiagnostics::default();
    if let Some(destination) = selected_grid_destination(graph, selected) {
        let grid_route = route.as_ref().is_some_and(|preview| {
            preview.status == NavMeshRouteStatus::Planned && selected_route_is_grid(graph, selected)
        });
        grid_visual = emit_grid_visual(
            &mut builder,
            graph,
            &destination,
            route.as_ref(),
            grid_route,
            style,
        );
        skipped += grid_visual.skipped;
    }
    let clip_bounds = {
        let mut active = graph.active_components::<NavBoundsElement>();
        match (active.next(), active.next()) {
            (Some((_, bounds)), None) if bounds.valid() => Some(*bounds),
            _ => None,
        }
    };
    // An active `game.nav-mesh-bake.v1` replaces the authored polygon mesh
    // with the collider-derived baked mesh; authored polygons and navmesh links
    // are ignored while baking, matching route preparation and the runtime.
    // Invalid or failed bakes fall back to the authored debug view.
    let baked_mesh = active_bake_mesh(graph);
    let mut polygons = Vec::new();
    let mut polygon_by_node = BTreeMap::new();
    if let Some(mesh) = &baked_mesh {
        let total = mesh.polygon_count();
        if total > MAX_OVERLAY_POLYGONS {
            skipped += total - MAX_OVERLAY_POLYGONS;
        }
        for index in 0..total.min(MAX_OVERLAY_POLYGONS) {
            let Some(source) = mesh.polygon_vertices(index) else {
                skipped += 1;
                continue;
            };
            let vertices: Vec<[f32; 3]> =
                source.iter().map(|vertex| builder.lift(*vertex)).collect();
            let Some(centroid) = centroid(&vertices) else {
                skipped += 1;
                continue;
            };
            let normal = polygon_normal(&vertices);
            polygons.push(PolygonVisual {
                vertices,
                centroid,
                normal,
            });
        }
    } else {
        for (node, polygon) in graph.active_components::<NavPolygonElement>() {
            if polygons.len() >= MAX_OVERLAY_POLYGONS {
                skipped += 1;
                continue;
            }
            if !polygon.valid() {
                skipped += 1;
                continue;
            }
            let clipped = match &clip_bounds {
                Some(bounds) => match bounds.clip_polygon(&polygon.vertices) {
                    Some(vertices) => Some(vertices),
                    None => {
                        skipped += 1;
                        continue;
                    }
                },
                None => None,
            };
            let source = clipped.as_deref().unwrap_or(&polygon.vertices);
            let vertices: Vec<[f32; 3]> =
                source.iter().map(|vertex| builder.lift(*vertex)).collect();
            let Some(centroid) = centroid(&vertices) else {
                skipped += 1;
                continue;
            };
            let normal = polygon_normal(&vertices);
            polygon_by_node.insert(node, polygons.len());
            polygons.push(PolygonVisual {
                vertices,
                centroid,
                normal,
            });
        }
    }
    for polygon in &polygons {
        if !builder.push_fill(&polygon.vertices, POLYGON_FILL_COLOR) {
            skipped += 1;
        }
    }
    for polygon in &polygons {
        if !builder.push_border(
            &polygon.vertices,
            polygon.normal,
            style.line_width,
            POLYGON_BORDER_COLOR,
        ) {
            skipped += 1;
        }
    }
    let polygon_count = polygons.len();

    let mut link_count = 0_usize;
    let mut unresolved_links = 0_usize;
    if baked_mesh.is_none() {
        for (_, link) in graph.active_components::<NavMeshLinkElement>() {
            if link_count >= MAX_OVERLAY_LINKS {
                skipped += 1;
                continue;
            }
            if !link.valid() {
                skipped += 1;
                continue;
            }
            link_count += 1;
            let from = resolve(&link.from)
                .and_then(|node| polygon_by_node.get(&node))
                .map(|index| polygons[*index].centroid);
            let to = resolve(&link.to)
                .and_then(|node| polygon_by_node.get(&node))
                .map(|index| polygons[*index].centroid);
            let midpoint = builder.lift(link.midpoint);
            let color = if link.bidirectional {
                LINK_BIDIRECTIONAL_COLOR
            } else {
                LINK_DIRECTED_COLOR
            };
            unresolved_links += usize::from(emit_link(
                &mut builder,
                LinkEnds { from, to },
                midpoint,
                link.cost,
                link.bidirectional,
                color,
                style,
            ));
        }
    }

    let mut grid_link_count = 0_usize;
    for (_, link) in graph.active_components::<NavLinkElement>() {
        if grid_link_count >= MAX_OVERLAY_GRID_LINKS {
            skipped += 1;
            continue;
        }
        if !link.valid() {
            skipped += 1;
            continue;
        }
        grid_link_count += 1;
        let from = builder.lift(link.from);
        let to = builder.lift(link.to);
        let midpoint = builder.lift([
            (link.from[0] + link.to[0]) * 0.5,
            (link.from[1] + link.to[1]) * 0.5,
            (link.from[2] + link.to[2]) * 0.5,
        ]);
        let color = if link.bidirectional {
            GRID_LINK_BIDIRECTIONAL_COLOR
        } else {
            GRID_LINK_DIRECTED_COLOR
        };
        let _ = emit_link(
            &mut builder,
            LinkEnds {
                from: Some(from),
                to: Some(to),
            },
            midpoint,
            link.cost,
            link.bidirectional,
            color,
            style,
        );
    }

    let mut destination_count = 0_usize;
    for (_, destination) in graph.active_components::<NpcNavMeshDestination>() {
        if destination_count >= MAX_OVERLAY_DESTINATIONS || !destination.valid() {
            skipped += 1;
            continue;
        }
        destination_count += 1;
        let point = builder.lift(destination.goal);
        builder.push_diamond(point, style.marker_radius, DESTINATION_COLOR);
        builder.push_diamond(point, style.marker_radius * 0.45, DESTINATION_CORE_COLOR);
    }
    for (_, destination) in graph.active_components::<NpcDestination>() {
        if destination_count >= MAX_OVERLAY_DESTINATIONS {
            skipped += 1;
            continue;
        }
        let [goal_x, goal_z] = destination.goal;
        let base_y = destination.floor_y[0];
        if [goal_x, goal_z, base_y]
            .iter()
            .any(|value| !value.is_finite() || value.abs() > 1_000_000.0)
        {
            skipped += 1;
            continue;
        }
        destination_count += 1;
        let point = builder.lift([goal_x as f32, base_y as f32, goal_z as f32]);
        builder.push_diamond(point, style.marker_radius, GRID_DESTINATION_COLOR);
        builder.push_diamond(
            point,
            style.marker_radius * 0.45,
            GRID_DESTINATION_CORE_COLOR,
        );
    }

    if let Some(preview) = &route
        && preview.status == NavMeshRouteStatus::Planned
        && !preview.waypoints.is_empty()
    {
        let waypoints: Vec<[f32; 3]> = preview
            .waypoints
            .iter()
            .map(|point| builder.lift(*point))
            .collect();
        for pair in waypoints.windows(2) {
            builder.push_strip(pair[0], pair[1], style.line_width * 1.3, ROUTE_COLOR);
            builder.push_arrowhead(
                pair[1],
                pair[0],
                style.arrow_length * 0.9,
                style.line_width * 2.8,
                ROUTE_COLOR,
            );
        }
        builder.push_diamond(waypoints[0], style.marker_radius * 0.65, ROUTE_START_COLOR);
        for point in waypoints.iter().skip(1) {
            builder.push_diamond(*point, style.marker_radius * 0.45, ROUTE_WAYPOINT_COLOR);
        }
    }
    skipped += usize::from(builder.truncated);
    let mesh = if builder.vertices.is_empty() {
        None
    } else {
        SceneMesh::new(builder.vertices, builder.indices).ok()
    };
    NavMeshOverlay {
        mesh,
        polygon_count,
        link_count,
        grid_link_count,
        destination_count,
        grid_region_count: grid_visual.region_count,
        grid_cell_count: grid_visual.cell_count,
        grid_walkable_count: grid_visual.walkable_count,
        grid_blocked_count: grid_visual.blocked_count,
        grid_path_count: grid_visual.path_count,
        grid_rendered_cell_count: grid_visual.rendered_cell_count,
        skipped,
        unresolved_links,
        route,
    }
}

#[derive(Default)]
struct GridVisualDiagnostics {
    region_count: usize,
    cell_count: usize,
    walkable_count: usize,
    blocked_count: usize,
    path_count: usize,
    rendered_cell_count: usize,
    skipped: usize,
}

fn selected_grid_destination(
    graph: &SceneGraph,
    selected: Option<NodeId>,
) -> Option<NpcDestination> {
    let owner = selected?;
    if !graph.active_in_hierarchy(owner).unwrap_or(false) {
        return None;
    }
    graph
        .component::<NpcDestination>(owner)
        .ok()
        .flatten()
        .cloned()
}

/// Grid route previews take priority only when no polygon destination or
/// authored `NpcRoute` shadows the grid destination in `selected_route`.
fn selected_route_is_grid(graph: &SceneGraph, selected: Option<NodeId>) -> bool {
    let Some(owner) = selected else {
        return false;
    };
    graph
        .component::<NpcDestination>(owner)
        .ok()
        .flatten()
        .is_some()
        && graph
            .component::<NpcNavMeshDestination>(owner)
            .ok()
            .flatten()
            .is_none()
        && graph.component::<NpcRoute>(owner).ok().flatten().is_none()
}

fn grid_cell_at(destination: &NpcDestination, point: [f32; 3]) -> Option<(usize, usize)> {
    let size = f64::from(destination.cell_size);
    if !size.is_finite() || size <= 0.0 {
        return None;
    }
    let x = (f64::from(point[0]) - destination.origin[0]) / size;
    let z = (f64::from(point[2]) - destination.origin[1]) / size;
    if !x.is_finite()
        || !z.is_finite()
        || x < 0.0
        || z < 0.0
        || x >= destination.cells[0] as f64
        || z >= destination.cells[1] as f64
    {
        return None;
    }
    Some((x.floor() as usize, z.floor() as usize))
}

#[expect(
    clippy::too_many_lines,
    reason = "region bounds, bounded heatmap emission and diagnostics share one deterministic loop"
)]
fn emit_grid_visual(
    builder: &mut MeshBuilder,
    graph: &SceneGraph,
    destination: &NpcDestination,
    route: Option<&NavMeshRoutePreview>,
    grid_route: bool,
    style: NavMeshOverlayStyle,
) -> GridVisualDiagnostics {
    let mut diagnostics = GridVisualDiagnostics::default();
    let Ok(mut budget) = SupportQueryBudget::new(OVERLAY_GRID_QUERY_BUDGET) else {
        diagnostics.skipped = 1;
        return diagnostics;
    };
    let Ok(samples) =
        destination.sample_grid_cells(graph, OVERLAY_GRID_COLLIDER_CAPACITY, &mut budget)
    else {
        diagnostics.skipped = 1;
        return diagnostics;
    };
    let width = destination.cells[0];
    let depth = destination.cells[1];
    let Some(count) = width.checked_mul(depth) else {
        diagnostics.skipped = 1;
        return diagnostics;
    };
    let cell_size = f64::from(destination.cell_size);
    if width == 0
        || depth == 0
        || count != samples.len()
        || !cell_size.is_finite()
        || cell_size <= 0.0
        || destination
            .origin
            .iter()
            .chain(&destination.floor_y)
            .any(|value| !value.is_finite() || value.abs() > 1_000_000.0)
    {
        diagnostics.skipped = 1;
        return diagnostics;
    }
    let top = destination.floor_y[1] as f32;
    let min_x = destination.origin[0] as f32;
    let min_z = destination.origin[1] as f32;
    let max_x = (destination.origin[0] + cell_size * width as f64) as f32;
    let max_z = (destination.origin[1] + cell_size * depth as f64) as f32;
    let corners = [
        builder.lift([min_x, top, min_z]),
        builder.lift([max_x, top, min_z]),
        builder.lift([max_x, top, max_z]),
        builder.lift([min_x, top, max_z]),
    ];
    let mut region_complete = corners.iter().flatten().all(|value| value.is_finite());
    for index in 0..4 {
        region_complete &= builder.push_strip(
            corners[index],
            corners[(index + 1) % 4],
            style.line_width * GRID_REGION_LINE_SCALE,
            GRID_REGION_COLOR,
        );
    }
    if region_complete {
        diagnostics.region_count = 1;
    } else {
        diagnostics.skipped += 1;
    }

    let mut path = vec![false; count];
    if grid_route && let Some(preview) = route {
        for waypoint in &preview.waypoints {
            if let Some((x, z)) = grid_cell_at(destination, *waypoint)
                && let Some(entry) = path.get_mut(z * width + x)
            {
                *entry = true;
            }
        }
    }
    diagnostics.cell_count = count;
    diagnostics.walkable_count = samples.iter().filter(|sample| sample.is_some()).count();
    diagnostics.blocked_count = count.saturating_sub(diagnostics.walkable_count);
    let inset = (destination.cell_size * GRID_CELL_INSET) as f64;
    for z in 0..depth {
        for x in 0..width {
            let index = z * width + x;
            let Some(sample) = samples.get(index) else {
                diagnostics.skipped += 1;
                continue;
            };
            if diagnostics.rendered_cell_count >= MAX_OVERLAY_GRID_CELLS {
                diagnostics.skipped += 1;
                continue;
            }
            let walkable = sample.is_some();
            let path_cell = walkable && path.get(index).copied().unwrap_or(false);
            let color = if path_cell {
                GRID_CELL_PATH_COLOR
            } else if walkable {
                GRID_CELL_WALKABLE_COLOR
            } else {
                GRID_CELL_BLOCKED_COLOR
            };
            let x0 = destination.origin[0] + cell_size * x as f64 + inset;
            let z0 = destination.origin[1] + cell_size * z as f64 + inset;
            let x1 = destination.origin[0] + cell_size * (x + 1) as f64 - inset;
            let z1 = destination.origin[1] + cell_size * (z + 1) as f64 - inset;
            let quad = [
                builder.lift([x0 as f32, top, z0 as f32]),
                builder.lift([x1 as f32, top, z0 as f32]),
                builder.lift([x1 as f32, top, z1 as f32]),
                builder.lift([x0 as f32, top, z1 as f32]),
            ];
            if builder.push_quad(quad, color) {
                diagnostics.rendered_cell_count += 1;
                if path_cell {
                    diagnostics.path_count += 1;
                }
            } else {
                diagnostics.skipped += 1;
            }
        }
    }
    diagnostics
}

/// Builds the active auto-baked navmesh for overlay display and route preview.
///
/// Uses the same bounded query budget and collider capacity as authoring
/// validation (`validate_authoring_navmesh`); a missing/invalid bake descriptor
/// or failed bake yields `None` and the overlay falls back to authored geometry.
fn active_bake_mesh(graph: &SceneGraph) -> Option<SceneNavMesh> {
    let element = NavMeshBakeElement::active(graph).ok().flatten()?;
    let mut budget = SupportQueryBudget::new(OVERLAY_GRID_QUERY_BUDGET).ok()?;
    element
        .bake_mesh(graph, OVERLAY_VALIDATION_CAPACITY, &mut budget)
        .ok()
}

/// Projects `point` vertically onto a baked mesh surface, mirroring the
/// runtime's baked endpoint contract (authored meshes keep the on-plane rule).
fn snap_baked_overlay_endpoint(
    mesh: &SceneNavMesh,
    point: [f32; 3],
    area_filter: Option<&[String]>,
) -> Option<[f32; 3]> {
    let max_distance = mesh.bake_metadata()?.agent_height;
    if !point.iter().all(|value| value.is_finite()) || !max_distance.is_finite() {
        return None;
    }
    let first = mesh.sample_position_filtered(point, max_distance, area_filter)?;
    let second = mesh.sample_position_filtered(
        [point[0], first.position[1] as f32, point[2]],
        max_distance,
        area_filter,
    )?;
    let horizontal = (second.position[0] - f64::from(point[0])).abs() <= 1e-3
        && (second.position[2] - f64::from(point[2])).abs() <= 1e-3;
    horizontal.then_some([point[0], second.position[1] as f32, point[2]])
}

fn selected_route(
    graph: &SceneGraph,
    resolve: &impl Fn(&ObjectId) -> Option<NodeId>,
    selected: Option<NodeId>,
) -> Option<NavMeshRoutePreview> {
    let owner = selected?;
    if !graph.active_in_hierarchy(owner).unwrap_or(false) {
        return None;
    }
    let polygon = graph
        .component::<NpcNavMeshDestination>(owner)
        .ok()
        .flatten()
        .cloned();
    let route = graph.component::<NpcRoute>(owner).ok().flatten();
    let grid = graph
        .component::<NpcDestination>(owner)
        .ok()
        .flatten()
        .cloned();
    if polygon.is_none() && route.is_none() && grid.is_none() {
        return None;
    }
    if !play_preflight(graph, resolve) {
        return Some(unavailable_route());
    }
    if let Some(destination) = polygon {
        if !destination.valid()
            || route.is_some()
            || graph
                .component::<CharacterBody>(owner)
                .ok()
                .flatten()
                .is_none()
        {
            return Some(unavailable_route());
        }
        let mesh = active_bake_mesh(graph).or_else(|| SceneNavMesh::build(graph, resolve).ok());
        let Some(mesh) = mesh else {
            return Some(unavailable_route());
        };
        let Ok(world) = graph.world_matrix(owner) else {
            return Some(unavailable_route());
        };
        let mut start = world.w_axis.truncate().to_array();
        if !start.iter().all(|value| value.is_finite()) {
            return Some(unavailable_route());
        }
        let mut goal = destination.goal;
        if mesh.is_baked() {
            // Baked polygons sit on the sampled floor while owners are
            // body-centred; snap both endpoints like runtime route planning.
            let filter = destination.area_filter.as_deref();
            let Some(snapped_start) = snap_baked_overlay_endpoint(&mesh, start, filter) else {
                return Some(unavailable_route());
            };
            let Some(snapped_goal) = snap_baked_overlay_endpoint(&mesh, goal, filter) else {
                return Some(unavailable_route());
            };
            start = snapped_start;
            goal = snapped_goal;
        }
        return Some(
            match mesh.find_path_with_overrides(
                start,
                goal,
                SceneNavMesh::MAX_EXPANDED,
                destination.area_filter.as_deref(),
                &destination.cost_overrides,
            ) {
                Ok(path) => NavMeshRoutePreview {
                    status: NavMeshRouteStatus::Planned,
                    waypoints: path.points,
                },
                Err(_) => unavailable_route(),
            },
        );
    }
    if let Some(route) = route {
        if grid.is_some()
            || graph
                .component::<CharacterBody>(owner)
                .ok()
                .flatten()
                .is_none()
        {
            return Some(unavailable_route());
        }
        return Some(match authored_route_waypoints(route) {
            Some(waypoints) => NavMeshRoutePreview {
                status: NavMeshRouteStatus::Planned,
                waypoints,
            },
            None => unavailable_route(),
        });
    }
    if let Some(destination) = grid {
        return Some(plan_grid_route(graph, owner, &destination));
    }
    None
}

/// Mirrors the editor/standalone Play preflight that gates route preparation:
/// shared authoring descriptors, active navmesh geometry/link resolution, and
/// character/static physics validation. The authoring descriptor variant avoids
/// requiring a host liquid runtime just to draw a preview; liquid binding
/// attachment and other runtime-only checks remain Play-owned. Grid destination
/// previews additionally apply authored grid links through
/// `NpcDestination::plan_route`, so link admission/route errors become
/// `Unavailable` via `plan_grid_route`.
fn play_preflight(graph: &SceneGraph, resolve: &impl Fn(&ObjectId) -> Option<NodeId>) -> bool {
    validate_authoring_game_descriptors(graph, OVERLAY_VALIDATION_CAPACITY).is_ok()
        && validate_authoring_navmesh(graph, resolve).is_ok()
        && CharacterPhysics::new(
            graph,
            OVERLAY_VALIDATION_CAPACITY,
            OVERLAY_VALIDATION_CAPACITY,
        )
        .validate(graph)
        .is_ok()
}

fn unavailable_route() -> NavMeshRoutePreview {
    NavMeshRoutePreview {
        status: NavMeshRouteStatus::Unavailable,
        waypoints: Vec::new(),
    }
}

fn plan_grid_route(
    graph: &SceneGraph,
    owner: NodeId,
    destination: &NpcDestination,
) -> NavMeshRoutePreview {
    let Ok(mut budget) = SupportQueryBudget::new(OVERLAY_GRID_QUERY_BUDGET) else {
        return unavailable_route();
    };
    let Ok(points) =
        destination.plan_route(graph, owner, OVERLAY_GRID_COLLIDER_CAPACITY, &mut budget)
    else {
        return unavailable_route();
    };
    let mut waypoints = Vec::with_capacity(points.len());
    for point in points {
        let waypoint = point.as_vec3().to_array();
        if waypoint.iter().any(|value| !value.is_finite()) {
            return unavailable_route();
        }
        waypoints.push(waypoint);
    }
    NavMeshRoutePreview {
        status: NavMeshRouteStatus::Planned,
        waypoints,
    }
}

fn authored_route_waypoints(route: &NpcRoute) -> Option<Vec<[f32; 3]>> {
    let value = serde_json::to_value(route).ok()?;
    let raw: Vec<[f64; 3]> = serde_json::from_value(value.get("waypoints")?.clone()).ok()?;
    if raw.is_empty() {
        return None;
    }
    let waypoints: Vec<[f32; 3]> = raw
        .into_iter()
        .map(|point| point.map(|value| value as f32))
        .collect();
    waypoints
        .iter()
        .all(|point| point.iter().all(|value| value.is_finite()))
        .then_some(waypoints)
}

fn centroid(points: &[[f32; 3]]) -> Option<[f32; 3]> {
    if points.is_empty() {
        return None;
    }
    let mut sum = [0.0_f64; 3];
    for point in points {
        for (axis, value) in point.iter().enumerate() {
            sum[axis] += f64::from(*value);
        }
    }
    let count = points.len() as f64;
    let centroid = [0_usize, 1, 2].map(|axis| (sum[axis] / count) as f32);
    centroid
        .iter()
        .all(|value| value.is_finite())
        .then_some(centroid)
}

fn polygon_normal(points: &[[f32; 3]]) -> Vec3 {
    let origin = Vec3::from_array(points[0]);
    for index in 1..points.len().saturating_sub(1) {
        let cross = (Vec3::from_array(points[index]) - origin)
            .cross(Vec3::from_array(points[index + 1]) - origin);
        if cross.length_squared() > 1e-10 {
            return cross.normalize();
        }
    }
    Vec3::Y
}

#[derive(Clone, Copy)]
struct LinkEnds {
    from: Option<[f32; 3]>,
    to: Option<[f32; 3]>,
}

/// Emits line strips, arrowhead(s) and a midpoint marker. Returns `true` when
/// an authored endpoint could not be resolved.
fn emit_link(
    builder: &mut MeshBuilder,
    ends: LinkEnds,
    midpoint: [f32; 3],
    cost: f32,
    bidirectional: bool,
    color: [f32; 4],
    style: NavMeshOverlayStyle,
) -> bool {
    let arrow = style.arrow_length * (0.75 + 0.125 * cost.clamp(0.0, 4.0));
    let arrow_width = style.line_width * 2.4;
    let mut unresolved = false;
    match (ends.from, ends.to) {
        (Some(from), Some(to)) => {
            builder.push_strip(from, midpoint, style.line_width, color);
            builder.push_strip(midpoint, to, style.line_width, color);
            builder.push_arrowhead(to, midpoint, arrow, arrow_width, color);
            if bidirectional {
                builder.push_arrowhead(from, midpoint, arrow, arrow_width, color);
            }
        }
        (Some(from), None) => {
            builder.push_strip(from, midpoint, style.line_width, color);
            builder.push_arrowhead(midpoint, from, arrow, arrow_width, color);
            unresolved = true;
        }
        (None, Some(to)) => {
            builder.push_strip(midpoint, to, style.line_width, color);
            builder.push_arrowhead(to, midpoint, arrow, arrow_width, color);
            unresolved = true;
        }
        (None, None) => unresolved = true,
    }
    builder.push_diamond(midpoint, style.marker_radius * 0.35, color);
    unresolved
}

struct MeshBuilder {
    vertices: Vec<SceneVertex>,
    indices: Vec<u32>,
    elevation: f32,
    truncated: bool,
}

impl MeshBuilder {
    fn new(elevation: f32) -> Self {
        Self {
            vertices: Vec::new(),
            indices: Vec::new(),
            elevation,
            truncated: false,
        }
    }

    fn lift(&self, point: [f32; 3]) -> [f32; 3] {
        [point[0], point[1] + self.elevation, point[2]]
    }

    fn can_push(&mut self, vertices: usize, indices: usize) -> bool {
        if self.vertices.len() + vertices > MAX_OVERLAY_VERTICES
            || self.indices.len() + indices > MAX_OVERLAY_INDICES
        {
            self.truncated = true;
            return false;
        }
        true
    }

    fn push_quad(&mut self, points: [[f32; 3]; 4], color: [f32; 4]) -> bool {
        if !self.can_push(4, 6) {
            return false;
        }
        if points.iter().flatten().any(|value| !value.is_finite()) {
            self.truncated = true;
            return false;
        }
        let base = self.vertices.len() as u32;
        for position in points {
            self.vertices.push(SceneVertex {
                position,
                uv: [0.0; 2],
                color,
            });
        }
        self.indices
            .extend([0, 1, 2, 0, 2, 3].map(|index| base + index));
        true
    }

    fn push_fill(&mut self, points: &[[f32; 3]], color: [f32; 4]) -> bool {
        if points.len() < 3 || !self.can_push(points.len(), (points.len() - 2) * 3) {
            return false;
        }
        if points.iter().flatten().any(|value| !value.is_finite()) {
            self.truncated = true;
            return false;
        }
        let base = self.vertices.len() as u32;
        for position in points {
            self.vertices.push(SceneVertex {
                position: *position,
                uv: [0.0; 2],
                color,
            });
        }
        for index in 1..points.len() - 1 {
            self.indices
                .extend([base, base + index as u32, base + index as u32 + 1]);
        }
        true
    }

    fn push_diamond(&mut self, center: [f32; 3], radius: f32, color: [f32; 4]) -> bool {
        if radius <= 0.0 || center.iter().any(|value| !value.is_finite()) {
            return true;
        }
        self.push_quad(
            [
                [center[0] + radius, center[1], center[2]],
                [center[0], center[1], center[2] + radius],
                [center[0] - radius, center[1], center[2]],
                [center[0], center[1], center[2] - radius],
            ],
            color,
        )
    }

    fn push_strip(&mut self, a: [f32; 3], b: [f32; 3], width: f32, color: [f32; 4]) -> bool {
        if width <= 0.0
            || !a.iter().all(|value| value.is_finite())
            || !b.iter().all(|value| value.is_finite())
        {
            return true;
        }
        let dx = b[0] - a[0];
        let dz = b[2] - a[2];
        let length = (dx * dx + dz * dz).sqrt();
        if !length.is_finite() || length <= 1e-6 {
            return true;
        }
        let half = width * 0.5;
        let side_x = -dz / length * half;
        let side_z = dx / length * half;
        if !side_x.is_finite() || !side_z.is_finite() {
            return true;
        }
        self.push_quad(
            [
                [a[0] + side_x, a[1], a[2] + side_z],
                [a[0] - side_x, a[1], a[2] - side_z],
                [b[0] - side_x, b[1], b[2] - side_z],
                [b[0] + side_x, b[1], b[2] + side_z],
            ],
            color,
        )
    }

    fn push_arrowhead(
        &mut self,
        tip: [f32; 3],
        from: [f32; 3],
        length: f32,
        width: f32,
        color: [f32; 4],
    ) -> bool {
        if length <= 0.0
            || width <= 0.0
            || !tip.iter().all(|value| value.is_finite())
            || !from.iter().all(|value| value.is_finite())
        {
            return true;
        }
        let dx = tip[0] - from[0];
        let dz = tip[2] - from[2];
        let span = (dx * dx + dz * dz).sqrt();
        if !span.is_finite() || span <= 1e-6 {
            return true;
        }
        let ux = dx / span;
        let uz = dz / span;
        let half = width * 0.5;
        let back_x = tip[0] - ux * length;
        let back_z = tip[2] - uz * length;
        let points = [
            tip,
            [back_x - uz * half, tip[1], back_z + ux * half],
            [back_x + uz * half, tip[1], back_z - ux * half],
        ];
        if points.iter().flatten().any(|value| !value.is_finite()) || !self.can_push(3, 3) {
            return false;
        }
        let base = self.vertices.len() as u32;
        for position in points {
            self.vertices.push(SceneVertex {
                position,
                uv: [0.0; 2],
                color,
            });
        }
        self.indices.extend([base, base + 1, base + 2]);
        true
    }

    fn push_border(
        &mut self,
        points: &[[f32; 3]],
        normal: Vec3,
        width: f32,
        color: [f32; 4],
    ) -> bool {
        if width <= 0.0 || points.len() < 3 {
            return true;
        }
        let mut up = normal;
        if up.y < 0.0 {
            up = -up;
        }
        let half = width * 0.5;
        let mut pushed = true;
        for index in 0..points.len() {
            let a = Vec3::from_array(points[index]);
            let b = Vec3::from_array(points[(index + 1) % points.len()]);
            let edge = b - a;
            if edge.length_squared() <= 1e-12 {
                continue;
            }
            let side = up
                .cross(edge)
                .try_normalize()
                .or_else(|| Vec3::Y.cross(edge).try_normalize())
                .unwrap_or(Vec3::ZERO)
                * half;
            if side.length_squared() <= 1e-16 {
                continue;
            }
            pushed &= self.push_quad(
                [
                    (a + side).to_array(),
                    (b + side).to_array(),
                    (b - side).to_array(),
                    (a - side).to_array(),
                ],
                color,
            );
        }
        pushed
    }
}

impl App {
    fn build_navmesh_overlay(&self, style: NavMeshOverlayStyle) -> NavMeshOverlay {
        build(
            &self.scene,
            |id| {
                self.object_ids
                    .iter()
                    .zip(&self.instances)
                    .find_map(|(candidate, node)| (candidate == id).then_some(*node))
            },
            self.instances.get(self.selected).copied(),
            style,
        )
    }

    /// Synchronizes the cached overlay mesh with toggle, selection and scene edits.
    ///
    /// Runs before world draw preparation so GPU geometry accounting includes the
    /// overlay for this frame's LOD residency budget. Hidden/empty overlays drop
    /// their GPU geometry immediately.
    pub(super) fn sync_navmesh_overlay(
        &mut self,
        panels_visible: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let visible = panels_visible
            && self.navmesh_visible
            && self.play.playing.is_none()
            && !self.standalone
            && self.build.project.is_some()
            && self
                .frame_styles
                .as_ref()
                .is_some_and(|styles| styles.fog.is_empty());
        let has_graphics = self.graphics.is_some();
        let key = visible.then(|| {
            (
                self.scene.change_token(),
                self.instances.get(self.selected).copied(),
                has_graphics,
            )
        });
        if self.navmesh_overlay_key == key {
            return Ok(());
        }
        if let Some(graphics) = self.graphics.as_mut() {
            graphics.navmesh_geometry = None;
            graphics.navmesh_transforms.clear();
        }
        if key.is_none() {
            self.navmesh_overlay_key = None;
            if std::env::var_os("VOXY_NAVMESH_TRACE").is_some() {
                eprintln!(
                    "NAVMESH OVERLAY hidden builds={}",
                    self.navmesh_overlay_builds
                );
            }
            return Ok(());
        }
        self.navmesh_overlay_key = key;
        self.navmesh_overlay_builds = self.navmesh_overlay_builds.saturating_add(1);
        let overlay = self.build_navmesh_overlay(NavMeshOverlayStyle::default());
        if std::env::var_os("VOXY_NAVMESH_TRACE").is_some() {
            eprintln!(
                "NAVMESH OVERLAY builds={} polygons={} links={} grid_links={} destinations={} grid_regions={} grid_cells={} grid_walkable={} grid_blocked={} grid_path={} grid_rendered={} skipped={} unresolved={} route={:?}",
                self.navmesh_overlay_builds,
                overlay.polygon_count,
                overlay.link_count,
                overlay.grid_link_count,
                overlay.destination_count,
                overlay.grid_region_count,
                overlay.grid_cell_count,
                overlay.grid_walkable_count,
                overlay.grid_blocked_count,
                overlay.grid_path_count,
                overlay.grid_rendered_cell_count,
                overlay.skipped,
                overlay.unresolved_links,
                overlay.route.as_ref().map(|preview| preview.status),
            );
        }
        let Some(graphics) = self.graphics.as_mut() else {
            return Ok(());
        };
        let Some(mesh) = overlay.mesh.as_ref() else {
            return Ok(());
        };
        let bytes = SceneRenderer::mesh_allocation_bytes(mesh);
        if graphics.geometry_bytes().saturating_add(bytes)
            > graphics.residency_cache.geometry_budget
        {
            return Ok(());
        }
        graphics.navmesh_geometry = Some(graphics.renderer.upload_mesh(&graphics.device, mesh)?);
        Ok(())
    }
}

impl Graphics {
    pub(super) fn update_navmesh_overlay_transform(
        &mut self,
        view: u8,
        view_projection: Mat4,
    ) -> Result<(), SceneError> {
        if self.navmesh_geometry.is_none() {
            self.navmesh_transforms.clear();
            return Ok(());
        }
        let transform = match self.navmesh_transforms.entry(view) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => entry.insert(
                self.renderer
                    .create_transform(&self.device, Mat4::IDENTITY)?,
            ),
        };
        transform.update(&self.queue, view_projection)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panels::{Action, Tool};
    use crate::project_prefab_tests::Temp;
    use std::collections::{HashMap, HashSet};
    use std::sync::Arc;
    use voxy_gameplay::{
        BoxCollider, CharacterBody, NavLinkElement, NavMeshBakeElement, NpcDestination,
        NpcNavMeshDestination, NpcRoute, SceneNavigationSettings,
    };
    use voxy_scene::Transform;
    use winit::keyboard::KeyCode;

    struct Fixture {
        scene: SceneGraph,
        ids: BTreeMap<ObjectId, NodeId>,
    }

    impl Fixture {
        fn new(capacity: usize) -> Self {
            Self {
                scene: SceneGraph::new(capacity),
                ids: BTreeMap::new(),
            }
        }

        fn spawn(&mut self, id: &str, translation: [f32; 3]) -> NodeId {
            let node = self
                .scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::from_array(translation),
                        ..Default::default()
                    },
                )
                .unwrap();
            assert!(self.ids.insert(ObjectId(id.into()), node).is_none());
            node
        }

        fn resolve(&self, id: &ObjectId) -> Option<NodeId> {
            self.ids.get(id).copied()
        }

        fn build(&self, selected: Option<NodeId>, style: NavMeshOverlayStyle) -> NavMeshOverlay {
            build(&self.scene, |id| self.resolve(id), selected, style)
        }
    }

    fn quad(x0: f32, x1: f32, z0: f32, z1: f32, y: f32) -> NavPolygonElement {
        NavPolygonElement {
            vertices: vec![[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]],
        }
    }

    fn add_polygon(
        fixture: &mut Fixture,
        id: &str,
        x0: f32,
        x1: f32,
        z0: f32,
        z1: f32,
        y: f32,
    ) -> NodeId {
        let node = fixture.spawn(id, [0.0; 3]);
        fixture
            .scene
            .insert_component(node, quad(x0, x1, z0, z1, y))
            .unwrap();
        node
    }

    fn add_link(
        fixture: &mut Fixture,
        id: &str,
        from: &str,
        to: &str,
        midpoint: [f32; 3],
        cost: f32,
        bidirectional: bool,
    ) -> NodeId {
        let node = fixture.spawn(id, [0.0; 3]);
        fixture
            .scene
            .insert_component(
                node,
                NavMeshLinkElement {
                    from: ObjectId(from.into()),
                    to: ObjectId(to.into()),
                    midpoint,
                    cost,
                    bidirectional,
                },
            )
            .unwrap();
        node
    }

    fn approx(left: [f32; 3], right: [f32; 3]) -> bool {
        (0..3).all(|axis| (left[axis] - right[axis]).abs() < 1e-5)
    }

    fn count_color(mesh: &SceneMesh, color: [f32; 4]) -> usize {
        mesh.vertices()
            .iter()
            .filter(|vertex| vertex.color == color)
            .count()
    }

    fn assert_finite(mesh: &SceneMesh) {
        assert!(
            mesh.vertices()
                .iter()
                .all(|vertex| vertex.position.iter().all(|value| value.is_finite()))
        );
    }

    fn bounds_z(mesh: &SceneMesh) -> (f32, f32) {
        let mut min = f32::INFINITY;
        let mut max = f32::NEG_INFINITY;
        for vertex in mesh.vertices() {
            min = min.min(vertex.position[2]);
            max = max.max(vertex.position[2]);
        }
        (min, max)
    }

    #[test]
    fn polygons_fan_triangulate_with_scaled_borders_and_elevation() {
        let mut fixture = Fixture::new(8);
        add_polygon(&mut fixture, "polygon", 0.0, 1.0, 0.0, 2.0, 0.5);
        let overlay = fixture.build(None, NavMeshOverlayStyle::default());
        assert_eq!(overlay.polygon_count, 1);
        assert_eq!(overlay.skipped, 0);
        assert!(overlay.route.is_none());
        let mesh = overlay.mesh.unwrap();
        assert_eq!(mesh.vertices().len(), 20);
        assert_eq!(mesh.indices().len(), 30);
        assert_eq!(&mesh.indices()[..6], &[0, 1, 2, 0, 2, 3]);
        assert_eq!(count_color(&mesh, POLYGON_FILL_COLOR), 4);
        assert_eq!(count_color(&mesh, POLYGON_BORDER_COLOR), 16);
        assert!(
            mesh.vertices()[..4]
                .iter()
                .all(|vertex| vertex.color[3] < 1.0)
        );
        assert!(
            mesh.vertices()
                .iter()
                .all(|vertex| (vertex.position[1] - 0.52).abs() < 1e-5)
        );
        let (min_z, max_z) = bounds_z(&mesh);
        assert!((min_z + 0.0125).abs() < 1e-5, "{min_z}");
        assert!((max_z - 2.0125).abs() < 1e-5, "{max_z}");

        let lifted = fixture.build(
            None,
            NavMeshOverlayStyle {
                elevation: 0.25,
                line_width: 0.1,
                ..Default::default()
            },
        );
        let mesh = lifted.mesh.unwrap();
        assert!(
            mesh.vertices()
                .iter()
                .all(|vertex| (vertex.position[1] - 0.75).abs() < 1e-5)
        );
        let (min_z, max_z) = bounds_z(&mesh);
        assert!((min_z + 0.05).abs() < 1e-5, "{min_z}");
        assert!((max_z - 2.05).abs() < 1e-5, "{max_z}");

        let fill_only = fixture.build(
            None,
            NavMeshOverlayStyle {
                line_width: 0.0,
                ..Default::default()
            },
        );
        let mesh = fill_only.mesh.unwrap();
        assert_eq!(mesh.vertices().len(), 4);
        assert_eq!(mesh.indices().len(), 6);
    }

    #[test]
    fn convex_pentagon_uses_fan_triangulation() {
        let mut fixture = Fixture::new(4);
        let node = fixture.spawn("pentagon", [0.0; 3]);
        fixture
            .scene
            .insert_component(
                node,
                NavPolygonElement {
                    vertices: vec![
                        [0.0, 0.0, 0.0],
                        [2.0, 0.0, 0.0],
                        [2.5, 0.0, 1.0],
                        [1.0, 0.0, 1.5],
                        [-0.5, 0.0, 1.0],
                    ],
                },
            )
            .unwrap();
        let overlay = fixture.build(None, NavMeshOverlayStyle::default());
        assert_eq!(overlay.polygon_count, 1);
        let mesh = overlay.mesh.unwrap();
        assert_eq!(mesh.vertices().len(), 25);
        assert_eq!(mesh.indices().len(), 39);
        assert_eq!(&mesh.indices()[..9], &[0, 1, 2, 0, 2, 3, 0, 3, 4]);
        assert_finite(&mesh);
    }

    #[test]
    fn links_draw_midpoint_markers_arrows_and_bidirectional_geometry() {
        let mut fixture = Fixture::new(12);
        add_polygon(&mut fixture, "polygon-a", 0.0, 1.0, 0.0, 1.0, 0.0);
        let polygon_b = add_polygon(&mut fixture, "polygon-b", 3.0, 4.0, 0.0, 1.0, 0.0);
        let link = add_link(
            &mut fixture,
            "bridge",
            "polygon-a",
            "polygon-b",
            [2.0, 0.0, 0.5],
            1.0,
            false,
        );
        let directed = fixture.build(None, NavMeshOverlayStyle::default());
        assert_eq!(directed.polygon_count, 2);
        assert_eq!(directed.link_count, 1);
        assert_eq!(directed.unresolved_links, 0);
        assert_eq!(directed.skipped, 0);
        let mesh = directed.mesh.as_ref().unwrap();
        assert_eq!(mesh.vertices().len(), 40 + 15);
        assert_eq!(mesh.indices().len(), 60 + 21);
        assert_eq!(count_color(mesh, LINK_DIRECTED_COLOR), 15);
        assert!(
            mesh.vertices()
                .iter()
                .any(|vertex| vertex.color == LINK_DIRECTED_COLOR
                    && approx(vertex.position, [3.5, 0.02, 0.5]))
        );
        assert!(
            mesh.vertices()
                .iter()
                .any(|vertex| vertex.color == LINK_DIRECTED_COLOR
                    && approx(vertex.position, [2.042, 0.02, 0.5]))
        );

        fixture
            .scene
            .insert_component(
                link,
                NavMeshLinkElement {
                    from: ObjectId("polygon-a".into()),
                    to: ObjectId("polygon-b".into()),
                    midpoint: [2.0, 0.0, 0.5],
                    cost: 1.0,
                    bidirectional: true,
                },
            )
            .unwrap();
        let bidirectional = fixture.build(None, NavMeshOverlayStyle::default());
        let mesh = bidirectional.mesh.unwrap();
        assert_eq!(mesh.vertices().len(), 40 + 18);
        assert_eq!(mesh.indices().len(), 60 + 24);
        assert_eq!(count_color(&mesh, LINK_BIDIRECTIONAL_COLOR), 18);
        assert!(
            mesh.vertices()
                .iter()
                .any(|vertex| vertex.color == LINK_BIDIRECTIONAL_COLOR
                    && approx(vertex.position, [0.5, 0.02, 0.5]))
        );
        let directed_mesh = directed.mesh.unwrap();

        fixture
            .scene
            .insert_component(
                link,
                NavMeshLinkElement {
                    from: ObjectId("polygon-a".into()),
                    to: ObjectId("polygon-b".into()),
                    midpoint: [2.0, 0.0, 0.5],
                    cost: 4.0,
                    bidirectional: false,
                },
            )
            .unwrap();
        let costly = fixture.build(None, NavMeshOverlayStyle::default());
        let costly_mesh = costly.mesh.unwrap();
        assert_eq!(costly_mesh.vertices().len(), directed_mesh.vertices().len());
        assert_ne!(costly_mesh.vertices(), directed_mesh.vertices());

        fixture.scene.set_active(link, false).unwrap();
        let inactive = fixture.build(None, NavMeshOverlayStyle::default());
        assert_eq!(inactive.link_count, 0);
        assert_eq!(inactive.mesh.unwrap().vertices().len(), 40);

        fixture.scene.set_active(link, true).unwrap();
        fixture.scene.set_active(polygon_b, false).unwrap();
        let unresolved = fixture.build(None, NavMeshOverlayStyle::default());
        assert_eq!(unresolved.polygon_count, 1);
        assert_eq!(unresolved.link_count, 1);
        assert_eq!(unresolved.unresolved_links, 1);
        assert_eq!(unresolved.mesh.unwrap().vertices().len(), 20 + 11);
    }

    #[expect(
        clippy::too_many_lines,
        reason = "covers planned, authored, unreachable and grid-marker route preview cases"
    )]
    #[test]
    fn selected_destination_previews_route_and_grid_markers() {
        let mut fixture = Fixture::new(8);
        add_polygon(&mut fixture, "polygon-a", 0.0, 1.0, 0.0, 1.0, 0.1);
        add_polygon(&mut fixture, "polygon-b", 3.0, 4.0, 0.0, 1.0, 0.1);
        let link = add_link(
            &mut fixture,
            "bridge",
            "polygon-a",
            "polygon-b",
            [2.0, 0.1, 0.5],
            1.0,
            true,
        );
        let owner = fixture.spawn("npc", [0.5, 0.1, 0.5]);
        fixture
            .scene
            .insert_component(
                owner,
                CharacterBody {
                    half_extents: [0.1; 3],
                    speed: 3.0,
                    ..Default::default()
                },
            )
            .unwrap();
        fixture
            .scene
            .insert_component(
                owner,
                NpcNavMeshDestination {
                    goal: [3.5, 0.1, 0.5],
                    area_filter: None,
                    cost_overrides: Default::default(),
                },
            )
            .unwrap();
        let base = fixture.build(None, NavMeshOverlayStyle::default());
        let base_vertices = base.mesh.as_ref().unwrap().vertices().len();
        assert_eq!(base.destination_count, 1);
        assert_eq!(base_vertices, 40 + 18 + 8);

        let planned = fixture.build(Some(owner), NavMeshOverlayStyle::default());
        let preview = planned.route.clone().unwrap();
        assert_eq!(preview.status, NavMeshRouteStatus::Planned);
        assert_eq!(
            preview.waypoints,
            vec![[0.5, 0.1, 0.5], [2.0, 0.1, 0.5], [3.5, 0.1, 0.5]]
        );
        let mesh = planned.mesh.unwrap();
        assert_eq!(mesh.vertices().len(), base_vertices + 26);
        assert_eq!(count_color(&mesh, ROUTE_COLOR), 14);
        assert_eq!(count_color(&mesh, ROUTE_START_COLOR), 4);
        assert_eq!(count_color(&mesh, ROUTE_WAYPOINT_COLOR), 8);
        assert_finite(&mesh);

        fixture
            .scene
            .remove_component::<NavMeshLinkElement>(link)
            .unwrap();
        let unreachable = fixture.build(Some(owner), NavMeshOverlayStyle::default());
        let preview = unreachable.route.unwrap();
        assert_eq!(preview.status, NavMeshRouteStatus::Unavailable);
        assert!(preview.waypoints.is_empty());
        let mesh = unreachable.mesh.unwrap();
        assert_eq!(mesh.vertices().len(), 40 + 8);
        assert_eq!(count_color(&mesh, ROUTE_COLOR), 0);

        fixture
            .scene
            .remove_component::<NpcNavMeshDestination>(owner)
            .unwrap();
        fixture
            .scene
            .insert_component(
                owner,
                NpcRoute::new(vec![[0.5, 0.1, 0.5], [1.25, 0.1, 0.5], [1.5, 0.1, 0.5]]).unwrap(),
            )
            .unwrap();
        let authored = fixture.build(Some(owner), NavMeshOverlayStyle::default());
        let preview = authored.route.unwrap();
        assert_eq!(preview.status, NavMeshRouteStatus::Planned);
        assert_eq!(
            preview.waypoints,
            vec![[0.5, 0.1, 0.5], [1.25, 0.1, 0.5], [1.5, 0.1, 0.5]]
        );
        assert_eq!(authored.destination_count, 0);

        fixture.scene.remove_component::<NpcRoute>(owner).unwrap();
        fixture
            .scene
            .insert_component(
                owner,
                NpcDestination {
                    origin: [-1.0, -1.0],
                    cells: [4, 4],
                    cell_size: 0.5,
                    floor_y: [0.0, 0.2],
                    max_step_height: 0.3,
                    max_slope_tan: 1.0,
                    min_clearance: 0.4,
                    goal: [1.0, 0.5],
                    group: None,
                    area_filter: None,
                    cost_overrides: Default::default(),
                },
            )
            .unwrap();
        let grid = fixture.build(Some(owner), NavMeshOverlayStyle::default());
        assert_eq!(
            grid.route.as_ref().map(|preview| preview.status),
            Some(NavMeshRouteStatus::Unavailable)
        );
        assert_eq!(grid.destination_count, 1);
        let mesh = grid.mesh.unwrap();
        assert!(
            mesh.vertices()
                .iter()
                .any(|vertex| vertex.color == GRID_DESTINATION_COLOR
                    && approx(vertex.position, [1.12, 0.02, 0.5]))
        );
        let scaled = fixture.build(
            Some(owner),
            NavMeshOverlayStyle {
                marker_radius: 0.3,
                ..Default::default()
            },
        );
        assert!(scaled.mesh.unwrap().vertices().iter().any(|vertex| {
            vertex.color == GRID_DESTINATION_COLOR && approx(vertex.position, [1.3, 0.02, 0.5])
        }));
    }

    #[test]
    fn invalid_descriptors_are_skipped_and_output_stays_bounded() {
        let mut invalid = Fixture::new(8);
        let bad = invalid.spawn("bad", [0.0; 3]);
        invalid
            .scene
            .insert_component(
                bad,
                NavPolygonElement {
                    vertices: vec![
                        [0.0, 0.0, 0.0],
                        [1.0, 0.0, 0.0],
                        [0.25, 0.0, 0.25],
                        [0.0, 0.0, 1.0],
                    ],
                },
            )
            .unwrap();
        let bad_link = invalid.spawn("bad-link", [0.0; 3]);
        invalid
            .scene
            .insert_component(
                bad_link,
                NavMeshLinkElement {
                    from: ObjectId("bad".into()),
                    to: ObjectId("bad".into()),
                    midpoint: [0.0; 3],
                    cost: 1.0,
                    bidirectional: true,
                },
            )
            .unwrap();
        let bad_target = invalid.spawn("bad-target", [0.0; 3]);
        invalid
            .scene
            .insert_component(
                bad_target,
                NpcNavMeshDestination {
                    goal: [f32::NAN, 0.0, 0.0],
                    area_filter: None,
                    cost_overrides: Default::default(),
                },
            )
            .unwrap();
        let skipped = invalid.build(None, NavMeshOverlayStyle::default());
        assert_eq!(skipped.polygon_count, 0);
        assert_eq!(skipped.link_count, 0);
        assert_eq!(skipped.destination_count, 0);
        assert_eq!(skipped.skipped, 3);
        assert!(skipped.mesh.is_none());

        let mut style_fixture = Fixture::new(4);
        add_polygon(&mut style_fixture, "polygon", 0.0, 1.0, 0.0, 1.0, 0.0);
        let sanitized = style_fixture.build(
            None,
            NavMeshOverlayStyle {
                elevation: f32::NAN,
                line_width: f32::NAN,
                marker_radius: 0.0,
                arrow_length: f32::INFINITY,
            },
        );
        let mesh = sanitized.mesh.unwrap();
        assert_eq!(mesh.vertices().len(), 20);
        assert_finite(&mesh);
        assert!(
            mesh.vertices()
                .iter()
                .all(|vertex| (vertex.position[1] - 0.02).abs() < 1e-5)
        );

        let mut capped = Fixture::new(MAX_OVERLAY_POLYGONS + 16);
        for index in 0..=MAX_OVERLAY_POLYGONS {
            add_polygon(
                &mut capped,
                &format!("polygon-{index}"),
                index as f32 * 2.0,
                index as f32 * 2.0 + 1.0,
                0.0,
                1.0,
                0.0,
            );
        }
        let bounded = capped.build(None, NavMeshOverlayStyle::default());
        assert_eq!(bounded.polygon_count, MAX_OVERLAY_POLYGONS);
        assert_eq!(bounded.skipped, 1);
        let mesh = bounded.mesh.unwrap();
        assert_eq!(mesh.vertices().len(), MAX_OVERLAY_POLYGONS * 20);
        assert_eq!(mesh.indices().len(), MAX_OVERLAY_POLYGONS * 30);
        assert!(mesh.vertices().len() <= MAX_OVERLAY_VERTICES);
        assert_finite(&mesh);
    }

    #[test]
    fn app_toggle_controls_overlay_and_selected_destination_preview() {
        let temp = Temp::new();
        let project = crate::project::create(&temp.0.join("navmesh"), "Navmesh Overlay").unwrap();
        let mut app = crate::App::from_project(&project).unwrap();
        app.edit_key(KeyCode::KeyD).unwrap();
        app.edit_key(KeyCode::KeyD).unwrap();
        let a = app.instances[0];
        let b = app.instances[1];
        let polygon_a_id = app.object_ids[0].clone();
        let polygon_b_id = app.object_ids[1].clone();
        app.scene
            .set_local(
                b,
                Transform {
                    translation: Vec3::new(0.5, 0.1, 0.5),
                    ..Default::default()
                },
            )
            .unwrap();
        app.scene
            .insert_component(a, quad(0.0, 1.0, 0.0, 1.0, 0.1))
            .unwrap();
        app.scene
            .insert_component(b, quad(3.0, 4.0, 0.0, 1.0, 0.1))
            .unwrap();
        app.scene
            .insert_component(
                b,
                CharacterBody {
                    half_extents: [0.1; 3],
                    speed: 3.0,
                    ..Default::default()
                },
            )
            .unwrap();
        app.scene
            .insert_component(
                a,
                NavMeshLinkElement {
                    from: polygon_a_id,
                    to: polygon_b_id,
                    midpoint: [2.0, 0.1, 0.5],
                    cost: 1.0,
                    bidirectional: true,
                },
            )
            .unwrap();
        app.scene
            .insert_component(
                b,
                NpcNavMeshDestination {
                    goal: [3.5, 0.1, 0.5],
                    area_filter: None,
                    cost_overrides: Default::default(),
                },
            )
            .unwrap();
        app.commit_authoring().unwrap();
        app.selected = 1;
        let before = app.authoring_document().unwrap();
        assert!(!app.navmesh_visible);
        app.panel_action(Action::Tool(Tool::Navmesh)).unwrap();
        assert!(app.navmesh_visible);
        assert_eq!(app.authoring_document().unwrap(), before);

        let overlay = app.build_navmesh_overlay(NavMeshOverlayStyle::default());
        let preview = overlay.route.unwrap();
        assert_eq!(preview.status, NavMeshRouteStatus::Planned);
        assert_eq!(
            preview.waypoints,
            vec![[0.5, 0.1, 0.5], [2.0, 0.1, 0.5], [3.5, 0.1, 0.5]]
        );
        assert_eq!(overlay.polygon_count, 2);
        assert_eq!(overlay.link_count, 1);
        assert_eq!(overlay.destination_count, 1);

        app.scene
            .set_local(
                b,
                Transform {
                    translation: Vec3::new(0.75, 0.1, 0.5),
                    ..Default::default()
                },
            )
            .unwrap();
        let moved = app.build_navmesh_overlay(NavMeshOverlayStyle::default());
        assert_eq!(moved.route.unwrap().waypoints[0], [0.75, 0.1, 0.5]);

        app.panel_action(Action::Tool(Tool::Navmesh)).unwrap();
        assert!(!app.navmesh_visible);
        app.stop_workers().unwrap();
        drop(app);
    }

    fn grid_destination(goal: [f64; 2]) -> NpcDestination {
        NpcDestination {
            origin: [0.0, 0.0],
            cells: [2, 1],
            cell_size: 1.0,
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

    fn grid_region_destination(cells: [usize; 2], goal: [f64; 2]) -> NpcDestination {
        NpcDestination {
            cells,
            ..grid_destination(goal)
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "covers base/planned/blocked/out-of-grid/invalid/inactive grid preview states"
    )]
    #[test]
    fn selected_grid_destination_previews_route_and_degrades_gracefully() {
        let mut fixture = Fixture::new(16);
        let floor = fixture.spawn("floor", [1.0, -0.25, 0.5]);
        fixture
            .scene
            .insert_component(
                floor,
                BoxCollider {
                    half_extents: [1.0, 0.25, 0.5],
                },
            )
            .unwrap();
        let owner = fixture.spawn("npc", [0.5, 0.1, 0.5]);
        fixture
            .scene
            .insert_component(
                owner,
                CharacterBody {
                    half_extents: [0.1; 3],
                    speed: 3.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let destination = grid_destination([1.5, 0.5]);
        fixture
            .scene
            .insert_component(owner, destination.clone())
            .unwrap();
        let base = fixture.build(None, NavMeshOverlayStyle::default());
        assert_eq!(base.destination_count, 1);
        assert!(base.route.is_none());
        assert_eq!(base.grid_region_count, 0);
        assert_eq!(base.grid_cell_count, 0);
        assert_eq!(base.grid_rendered_cell_count, 0);
        assert_eq!(base.mesh.unwrap().vertices().len(), 8);

        let planned = fixture.build(Some(owner), NavMeshOverlayStyle::default());
        let preview = planned.route.unwrap();
        assert_eq!(preview.status, NavMeshRouteStatus::Planned);
        assert_eq!(preview.waypoints, vec![[0.5, 0.0, 0.5], [1.5, 0.0, 0.5]]);
        assert_eq!(planned.grid_region_count, 1);
        assert_eq!(planned.grid_cell_count, 2);
        assert_eq!(planned.grid_walkable_count, 2);
        assert_eq!(planned.grid_blocked_count, 0);
        assert_eq!(planned.grid_path_count, 2);
        assert_eq!(planned.grid_rendered_cell_count, 2);
        assert_eq!(planned.skipped, 0);
        let mesh = planned.mesh.unwrap();
        assert_eq!(mesh.vertices().len(), 8 + 15 + 16 + 8);
        assert_eq!(count_color(&mesh, GRID_REGION_COLOR), 16);
        assert_eq!(count_color(&mesh, GRID_CELL_PATH_COLOR), 8);
        assert_eq!(count_color(&mesh, GRID_CELL_WALKABLE_COLOR), 0);
        assert_eq!(count_color(&mesh, GRID_CELL_BLOCKED_COLOR), 0);
        assert_eq!(count_color(&mesh, ROUTE_COLOR), 7);
        assert_eq!(count_color(&mesh, ROUTE_START_COLOR), 4);
        assert_eq!(count_color(&mesh, ROUTE_WAYPOINT_COLOR), 4);
        assert_finite(&mesh);

        fixture
            .scene
            .remove_component::<BoxCollider>(floor)
            .unwrap();
        let blocked = fixture.build(Some(owner), NavMeshOverlayStyle::default());
        assert_eq!(
            blocked.route.unwrap().status,
            NavMeshRouteStatus::Unavailable
        );
        assert_eq!(blocked.grid_region_count, 1);
        assert_eq!(blocked.grid_cell_count, 2);
        assert_eq!(blocked.grid_walkable_count, 0);
        assert_eq!(blocked.grid_blocked_count, 2);
        assert_eq!(blocked.grid_path_count, 0);
        assert_eq!(blocked.grid_rendered_cell_count, 2);
        assert_eq!(blocked.skipped, 0);
        let mesh = blocked.mesh.unwrap();
        assert_eq!(mesh.vertices().len(), 8 + 16 + 8);
        assert_eq!(count_color(&mesh, GRID_CELL_BLOCKED_COLOR), 8);
        assert_eq!(count_color(&mesh, GRID_CELL_PATH_COLOR), 0);
        assert_finite(&mesh);

        fixture
            .scene
            .insert_component(
                floor,
                BoxCollider {
                    half_extents: [1.0, 0.25, 0.5],
                },
            )
            .unwrap();
        fixture
            .scene
            .insert_component(owner, grid_destination([5.0, 0.5]))
            .unwrap();
        let outside = fixture.build(Some(owner), NavMeshOverlayStyle::default());
        assert_eq!(
            outside.route.unwrap().status,
            NavMeshRouteStatus::Unavailable
        );
        assert_eq!(outside.grid_region_count, 1);
        assert_eq!(outside.grid_cell_count, 2);
        assert_eq!(outside.grid_walkable_count, 2);
        assert_eq!(outside.grid_path_count, 0);
        assert_eq!(outside.skipped, 0);
        assert_eq!(outside.mesh.unwrap().vertices().len(), 8 + 16 + 8);
        fixture
            .scene
            .insert_component(
                owner,
                NpcDestination {
                    cells: [0, 1],
                    ..destination
                },
            )
            .unwrap();
        let invalid = fixture.build(Some(owner), NavMeshOverlayStyle::default());
        assert_eq!(
            invalid.route.unwrap().status,
            NavMeshRouteStatus::Unavailable
        );
        assert_eq!(invalid.grid_region_count, 0);
        assert_eq!(invalid.grid_cell_count, 0);
        assert_eq!(invalid.grid_walkable_count, 0);
        assert_eq!(invalid.grid_blocked_count, 0);
        assert_eq!(invalid.grid_rendered_cell_count, 0);
        assert_eq!(invalid.skipped, 1);
        assert_eq!(invalid.mesh.unwrap().vertices().len(), 8);

        fixture.scene.set_active(owner, false).unwrap();
        let inactive = fixture.build(Some(owner), NavMeshOverlayStyle::default());
        assert!(inactive.route.is_none());
        assert!(inactive.mesh.is_none());
        assert_eq!(inactive.grid_region_count, 0);
        assert_eq!(inactive.grid_cell_count, 0);
    }

    #[expect(
        clippy::too_many_lines,
        reason = "covers region bounds, walkable/blocked/path cell colors and route cells in one scene"
    )]
    #[test]
    fn selected_grid_destination_draws_region_heatmap_and_path_cells() {
        let mut fixture = Fixture::new(16);
        let floor = fixture.spawn("floor", [1.0, -0.25, 1.0]);
        fixture
            .scene
            .insert_component(
                floor,
                BoxCollider {
                    half_extents: [1.0, 0.25, 1.0],
                },
            )
            .unwrap();
        let wall = fixture.spawn("wall", [1.5, 1.0, 0.5]);
        fixture
            .scene
            .insert_component(
                wall,
                BoxCollider {
                    half_extents: [0.5, 1.0, 0.5],
                },
            )
            .unwrap();
        let owner = fixture.spawn("npc", [0.5, 0.1, 0.5]);
        fixture
            .scene
            .insert_component(
                owner,
                CharacterBody {
                    half_extents: [0.1; 3],
                    speed: 3.0,
                    ..Default::default()
                },
            )
            .unwrap();
        fixture
            .scene
            .insert_component(owner, grid_region_destination([2, 2], [0.5, 1.5]))
            .unwrap();
        let base = fixture.build(None, NavMeshOverlayStyle::default());
        assert_eq!(base.destination_count, 1);
        assert_eq!(base.grid_region_count, 0);
        assert_eq!(base.mesh.unwrap().vertices().len(), 8);

        let overlay = fixture.build(Some(owner), NavMeshOverlayStyle::default());
        let preview = overlay.route.clone().unwrap();
        assert_eq!(preview.status, NavMeshRouteStatus::Planned);
        assert_eq!(preview.waypoints, vec![[0.5, 0.0, 0.5], [0.5, 0.0, 1.5]]);
        assert_eq!(overlay.grid_region_count, 1);
        assert_eq!(overlay.grid_cell_count, 4);
        assert_eq!(overlay.grid_walkable_count, 3);
        assert_eq!(overlay.grid_blocked_count, 1);
        assert_eq!(overlay.grid_path_count, 2);
        assert_eq!(overlay.grid_rendered_cell_count, 4);
        assert_eq!(overlay.skipped, 0);
        let mesh = overlay.mesh.unwrap();
        assert_eq!(mesh.vertices().len(), 16 + 4 * 4 + 8 + 15);
        assert_eq!(mesh.indices().len(), 24 + 4 * 6 + 12 + 21);
        assert_eq!(count_color(&mesh, GRID_REGION_COLOR), 16);
        assert_eq!(count_color(&mesh, GRID_CELL_PATH_COLOR), 8);
        assert_eq!(count_color(&mesh, GRID_CELL_WALKABLE_COLOR), 4);
        assert_eq!(count_color(&mesh, GRID_CELL_BLOCKED_COLOR), 4);
        assert_eq!(count_color(&mesh, ROUTE_COLOR), 7);
        assert_finite(&mesh);
        let style = NavMeshOverlayStyle::default();
        let plane = 0.2 + style.elevation;
        let grid_colors = [
            GRID_REGION_COLOR,
            GRID_CELL_WALKABLE_COLOR,
            GRID_CELL_BLOCKED_COLOR,
            GRID_CELL_PATH_COLOR,
        ];
        for vertex in mesh.vertices() {
            if grid_colors.contains(&vertex.color) {
                assert!(approx([0.0, vertex.position[1], 0.0], [0.0, plane, 0.0]));
            }
        }
        let region: Vec<[f32; 3]> = mesh
            .vertices()
            .iter()
            .filter(|vertex| vertex.color == GRID_REGION_COLOR)
            .map(|vertex| vertex.position)
            .collect();
        let half = style.line_width * GRID_REGION_LINE_SCALE * 0.5;
        let min_x = region
            .iter()
            .map(|point| point[0])
            .fold(f32::INFINITY, f32::min);
        let max_x = region
            .iter()
            .map(|point| point[0])
            .fold(f32::NEG_INFINITY, f32::max);
        let min_z = region
            .iter()
            .map(|point| point[2])
            .fold(f32::INFINITY, f32::min);
        let max_z = region
            .iter()
            .map(|point| point[2])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!((min_x + half).abs() < 1e-4);
        assert!((max_x - (2.0 + half)).abs() < 1e-4);
        assert!((min_z + half).abs() < 1e-4);
        assert!((max_z - (2.0 + half)).abs() < 1e-4);
        assert!(mesh.vertices().iter().any(|vertex| {
            vertex.color == GRID_CELL_BLOCKED_COLOR && approx(vertex.position, [1.08, plane, 0.08])
        }));
        assert!(mesh.vertices().iter().any(|vertex| {
            vertex.color == GRID_CELL_PATH_COLOR && approx(vertex.position, [0.08, plane, 0.08])
        }));
        assert!(mesh.vertices().iter().any(|vertex| {
            vertex.color == GRID_CELL_PATH_COLOR && approx(vertex.position, [0.08, plane, 1.08])
        }));
    }

    #[test]
    fn grid_region_heatmap_truncates_at_cell_cap() {
        let mut fixture = Fixture::new(16);
        let floor = fixture.spawn("floor", [10.0, -0.25, 10.0]);
        fixture
            .scene
            .insert_component(
                floor,
                BoxCollider {
                    half_extents: [10.0, 0.25, 10.0],
                },
            )
            .unwrap();
        let owner = fixture.spawn("npc", [0.5, 0.1, 0.5]);
        fixture
            .scene
            .insert_component(
                owner,
                CharacterBody {
                    half_extents: [0.1; 3],
                    speed: 3.0,
                    ..Default::default()
                },
            )
            .unwrap();
        fixture
            .scene
            .insert_component(owner, grid_region_destination([20, 20], [0.5, 1.5]))
            .unwrap();
        let overlay = fixture.build(Some(owner), NavMeshOverlayStyle::default());
        assert_eq!(
            overlay.route.map(|preview| preview.status),
            Some(NavMeshRouteStatus::Planned)
        );
        assert_eq!(overlay.grid_region_count, 1);
        assert_eq!(overlay.grid_cell_count, 400);
        assert_eq!(overlay.grid_walkable_count, 400);
        assert_eq!(overlay.grid_blocked_count, 0);
        assert_eq!(overlay.grid_path_count, 2);
        assert_eq!(overlay.grid_rendered_cell_count, MAX_OVERLAY_GRID_CELLS);
        assert_eq!(overlay.skipped, 400 - MAX_OVERLAY_GRID_CELLS);
        let mesh = overlay.mesh.unwrap();
        assert_eq!(count_color(&mesh, GRID_REGION_COLOR), 16);
        assert_eq!(count_color(&mesh, GRID_CELL_PATH_COLOR), 2 * 4);
        assert_eq!(
            count_color(&mesh, GRID_CELL_WALKABLE_COLOR),
            (MAX_OVERLAY_GRID_CELLS - 2) * 4
        );
        assert_eq!(count_color(&mesh, GRID_CELL_BLOCKED_COLOR), 0);
        assert!(mesh.vertices().len() <= MAX_OVERLAY_VERTICES);
        assert!(mesh.indices().len() <= MAX_OVERLAY_INDICES);
        assert_finite(&mesh);
    }

    #[expect(
        clippy::too_many_lines,
        reason = "covers over-cell-cap, collider-capacity and query-budget sampling failures"
    )]
    #[test]
    fn grid_region_over_budget_and_capacity_failures_skip_gracefully() {
        let mut crowded = Fixture::new(180);
        let floor = crowded.spawn("crowded-floor", [10.0, -0.25, 10.0]);
        crowded
            .scene
            .insert_component(
                floor,
                BoxCollider {
                    half_extents: [10.0, 0.25, 10.0],
                },
            )
            .unwrap();
        for index in 0..128 {
            let blocker = crowded.spawn(
                &format!("blocker-{index}"),
                [100.0 + index as f32, 0.0, 100.0],
            );
            crowded
                .scene
                .insert_component(
                    blocker,
                    BoxCollider {
                        half_extents: [0.1, 0.1, 0.1],
                    },
                )
                .unwrap();
        }
        let owner = crowded.spawn("crowded-npc", [0.5, 0.1, 0.5]);
        crowded
            .scene
            .insert_component(
                owner,
                CharacterBody {
                    half_extents: [0.1; 3],
                    speed: 3.0,
                    ..Default::default()
                },
            )
            .unwrap();
        crowded
            .scene
            .insert_component(owner, grid_region_destination([20, 20], [0.5, 0.5]))
            .unwrap();
        let capacity = crowded.build(Some(owner), NavMeshOverlayStyle::default());
        assert_eq!(capacity.grid_region_count, 0);
        assert_eq!(capacity.grid_cell_count, 0);
        assert_eq!(capacity.grid_rendered_cell_count, 0);
        assert_eq!(capacity.skipped, 1);
        assert_eq!(
            capacity.route.map(|preview| preview.status),
            Some(NavMeshRouteStatus::Unavailable)
        );
        let mesh = capacity.mesh.unwrap();
        assert_eq!(mesh.vertices().len(), 8);
        assert_finite(&mesh);

        let mut budgeted = Fixture::new(160);
        let floor = budgeted.spawn("budget-floor", [10.0, -0.25, 10.0]);
        budgeted
            .scene
            .insert_component(
                floor,
                BoxCollider {
                    half_extents: [10.0, 0.25, 10.0],
                },
            )
            .unwrap();
        for index in 0..126 {
            let blocker = budgeted.spawn(
                &format!("budget-blocker-{index}"),
                [100.0 + index as f32, 0.0, 100.0],
            );
            budgeted
                .scene
                .insert_component(
                    blocker,
                    BoxCollider {
                        half_extents: [0.1, 0.1, 0.1],
                    },
                )
                .unwrap();
        }
        let owner = budgeted.spawn("budget-npc", [0.5, 0.1, 0.5]);
        budgeted
            .scene
            .insert_component(
                owner,
                CharacterBody {
                    half_extents: [0.1; 3],
                    speed: 3.0,
                    ..Default::default()
                },
            )
            .unwrap();
        budgeted
            .scene
            .insert_component(owner, grid_region_destination([32, 32], [0.5, 1.5]))
            .unwrap();
        let over_budget = budgeted.build(Some(owner), NavMeshOverlayStyle::default());
        assert_eq!(over_budget.grid_region_count, 0);
        assert_eq!(over_budget.grid_cell_count, 0);
        assert_eq!(over_budget.grid_rendered_cell_count, 0);
        assert_eq!(over_budget.skipped, 1);
        assert_eq!(
            over_budget.route.map(|preview| preview.status),
            Some(NavMeshRouteStatus::Unavailable)
        );
        assert_finite(&over_budget.mesh.unwrap());
    }

    #[expect(
        clippy::too_many_lines,
        reason = "covers wall bypass, destination admission, duplicate/out-of-grid/invalid links and grid link capacity"
    )]
    #[test]
    fn selected_grid_destination_routes_through_authored_links_and_rejects_bad_links() {
        let mut fixture = Fixture::new(24);
        let floor = fixture.spawn("floor", [1.5, -0.25, 0.5]);
        fixture
            .scene
            .insert_component(
                floor,
                BoxCollider {
                    half_extents: [1.5, 0.25, 0.5],
                },
            )
            .unwrap();
        let wall = fixture.spawn("wall", [1.5, 1.0, 0.5]);
        fixture
            .scene
            .insert_component(
                wall,
                BoxCollider {
                    half_extents: [0.5, 1.0, 0.5],
                },
            )
            .unwrap();
        let owner = fixture.spawn("npc", [0.5, 0.1, 0.5]);
        fixture
            .scene
            .insert_component(
                owner,
                CharacterBody {
                    half_extents: [0.1; 3],
                    speed: 3.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let destination = grid_region_destination([3, 1], [2.5, 0.5]);
        fixture
            .scene
            .insert_component(owner, destination.clone())
            .unwrap();
        let blocked = fixture.build(Some(owner), NavMeshOverlayStyle::default());
        assert_eq!(
            blocked.route.unwrap().status,
            NavMeshRouteStatus::Unavailable
        );
        assert_eq!(blocked.grid_link_count, 0);
        assert_eq!(blocked.grid_region_count, 1);
        assert_eq!(blocked.grid_cell_count, 3);
        assert_eq!(blocked.grid_walkable_count, 2);
        assert_eq!(blocked.grid_blocked_count, 1);
        assert_eq!(blocked.grid_path_count, 0);
        assert_eq!(blocked.grid_rendered_cell_count, 3);
        let mesh = blocked.mesh.unwrap();
        assert_eq!(count_color(&mesh, GRID_CELL_BLOCKED_COLOR), 4);
        assert_eq!(count_color(&mesh, GRID_CELL_PATH_COLOR), 0);

        let link = fixture.spawn("bridge", [0.0; 3]);
        let bridge = NavLinkElement {
            from: [0.5, 0.0, 0.5],
            to: [2.5, 0.0, 0.5],
            cost: 2.0,
            bidirectional: true,
            ..NavLinkElement::default()
        };
        fixture
            .scene
            .insert_component(link, bridge.clone())
            .unwrap();
        let linked = fixture.build(Some(owner), NavMeshOverlayStyle::default());
        assert_eq!(linked.grid_region_count, 1);
        assert_eq!(linked.grid_cell_count, 3);
        assert_eq!(linked.grid_walkable_count, 2);
        assert_eq!(linked.grid_blocked_count, 1);
        assert_eq!(linked.grid_path_count, 2);
        assert_eq!(linked.grid_rendered_cell_count, 3);
        assert_eq!(linked.skipped, 0);
        assert_eq!(
            linked.route.clone().unwrap().waypoints,
            vec![[0.5, 0.0, 0.5], [2.5, 0.0, 0.5]]
        );
        assert_eq!(linked.grid_link_count, 1);
        let mut plan_budget = SupportQueryBudget::new(65_536).unwrap();
        let planned = destination
            .plan_route(&fixture.scene, owner, 128, &mut plan_budget)
            .unwrap();
        assert_eq!(
            planned
                .iter()
                .map(|point| point.as_vec3().to_array())
                .collect::<Vec<_>>(),
            linked.route.as_ref().unwrap().waypoints
        );
        let mesh = linked.mesh.unwrap();
        assert_eq!(count_color(&mesh, GRID_CELL_PATH_COLOR), 8);
        assert_eq!(count_color(&mesh, GRID_CELL_BLOCKED_COLOR), 4);
        assert_eq!(count_color(&mesh, GRID_CELL_WALKABLE_COLOR), 0);

        let duplicate = fixture.spawn("duplicate", [0.0; 3]);
        fixture
            .scene
            .insert_component(
                duplicate,
                NavLinkElement {
                    from: bridge.to,
                    to: bridge.from,
                    bidirectional: false,
                    ..bridge.clone()
                },
            )
            .unwrap();
        assert_eq!(
            fixture
                .build(Some(owner), NavMeshOverlayStyle::default())
                .route
                .unwrap()
                .status,
            NavMeshRouteStatus::Unavailable
        );
        fixture
            .scene
            .remove_component::<NavLinkElement>(duplicate)
            .unwrap();

        let outside = fixture.spawn("outside", [0.0; 3]);
        fixture
            .scene
            .insert_component(
                outside,
                NavLinkElement {
                    from: [9.0, 0.0, 0.5],
                    to: [2.5, 0.0, 0.5],
                    cost: 2.0,
                    bidirectional: true,
                    ..NavLinkElement::default()
                },
            )
            .unwrap();
        assert_eq!(
            fixture
                .build(Some(owner), NavMeshOverlayStyle::default())
                .route
                .unwrap()
                .status,
            NavMeshRouteStatus::Unavailable
        );
        fixture
            .scene
            .remove_component::<NavLinkElement>(outside)
            .unwrap();

        let invalid = fixture.spawn("invalid", [0.0; 3]);
        fixture
            .scene
            .insert_component(
                invalid,
                NavLinkElement {
                    cost: 0.5,
                    ..bridge.clone()
                },
            )
            .unwrap();
        assert_eq!(
            fixture
                .build(Some(owner), NavMeshOverlayStyle::default())
                .route
                .unwrap()
                .status,
            NavMeshRouteStatus::Unavailable
        );
        fixture
            .scene
            .remove_component::<NavLinkElement>(invalid)
            .unwrap();
        assert_eq!(
            fixture
                .build(Some(owner), NavMeshOverlayStyle::default())
                .route
                .unwrap()
                .status,
            NavMeshRouteStatus::Planned
        );

        let mut small = Fixture::new(16);
        let pad = small.spawn("pad", [1.0, -0.25, 1.0]);
        small
            .scene
            .insert_component(
                pad,
                BoxCollider {
                    half_extents: [1.0, 0.25, 1.0],
                },
            )
            .unwrap();
        let small_owner = small.spawn("small-npc", [0.5, 0.1, 0.5]);
        small
            .scene
            .insert_component(
                small_owner,
                CharacterBody {
                    half_extents: [0.1; 3],
                    speed: 3.0,
                    ..Default::default()
                },
            )
            .unwrap();
        small
            .scene
            .insert_component(small_owner, grid_region_destination([2, 2], [1.5, 1.5]))
            .unwrap();
        let centers = [
            [0.5, 0.0, 0.5],
            [1.5, 0.0, 0.5],
            [0.5, 0.0, 1.5],
            [1.5, 0.0, 1.5],
        ];
        let pairs = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3)];
        let mut links = Vec::new();
        for (index, (from, to)) in pairs.into_iter().enumerate() {
            let node = small.spawn(&format!("small-link-{index}"), [0.0; 3]);
            small
                .scene
                .insert_component(
                    node,
                    NavLinkElement {
                        from: centers[from],
                        to: centers[to],
                        cost: 1.0,
                        bidirectional: true,
                        ..NavLinkElement::default()
                    },
                )
                .unwrap();
            links.push(node);
        }
        let over_capacity = small.build(Some(small_owner), NavMeshOverlayStyle::default());
        assert_eq!(
            over_capacity.route.as_ref().map(|preview| preview.status),
            Some(NavMeshRouteStatus::Unavailable)
        );
        assert_eq!(over_capacity.grid_region_count, 1);
        assert_eq!(over_capacity.grid_cell_count, 4);
        assert_eq!(over_capacity.grid_rendered_cell_count, 4);
        small
            .scene
            .remove_component::<NavLinkElement>(links[4])
            .unwrap();
        let bounded = small.build(Some(small_owner), NavMeshOverlayStyle::default());
        assert_eq!(
            bounded.route.as_ref().map(|preview| preview.status),
            Some(NavMeshRouteStatus::Planned)
        );
        assert_eq!(
            bounded.route.as_ref().unwrap().waypoints,
            vec![[0.5, 0.0, 0.5], [1.5, 0.0, 1.5]]
        );
        assert_eq!(bounded.grid_path_count, 2);
        let mesh = bounded.mesh.unwrap();
        assert_eq!(count_color(&mesh, GRID_CELL_PATH_COLOR), 8);
        assert_eq!(count_color(&mesh, GRID_CELL_WALKABLE_COLOR), 8);
    }

    #[expect(
        clippy::too_many_lines,
        reason = "exercises every Play admission rejection that gates grid, polygon and authored-route previews"
    )]
    #[test]
    fn overlay_route_admission_matches_play_rejections() {
        let mut fixture = Fixture::new(24);
        let floor = fixture.spawn("floor", [1.0, -0.25, 0.5]);
        fixture
            .scene
            .insert_component(
                floor,
                BoxCollider {
                    half_extents: [1.0, 0.25, 0.5],
                },
            )
            .unwrap();
        let owner = fixture.spawn("npc", [0.5, 0.1, 0.5]);
        fixture
            .scene
            .insert_component(
                owner,
                CharacterBody {
                    half_extents: [0.1; 3],
                    speed: 3.0,
                    ..Default::default()
                },
            )
            .unwrap();
        fixture
            .scene
            .insert_component(owner, grid_destination([1.5, 0.5]))
            .unwrap();
        assert_eq!(
            fixture
                .build(Some(owner), NavMeshOverlayStyle::default())
                .route
                .unwrap()
                .status,
            NavMeshRouteStatus::Planned
        );

        fixture
            .scene
            .remove_component::<CharacterBody>(owner)
            .unwrap();
        assert_eq!(
            fixture
                .build(Some(owner), NavMeshOverlayStyle::default())
                .route
                .unwrap()
                .status,
            NavMeshRouteStatus::Unavailable
        );
        fixture
            .scene
            .insert_component(
                owner,
                CharacterBody {
                    half_extents: [0.1; 3],
                    speed: 3.0,
                    ..Default::default()
                },
            )
            .unwrap();

        fixture
            .scene
            .insert_component(
                owner,
                NpcRoute::new(vec![[0.5, 0.0, 0.5], [1.0, 0.0, 0.5]]).unwrap(),
            )
            .unwrap();
        assert_eq!(
            fixture
                .build(Some(owner), NavMeshOverlayStyle::default())
                .route
                .unwrap()
                .status,
            NavMeshRouteStatus::Unavailable
        );
        fixture.scene.remove_component::<NpcRoute>(owner).unwrap();

        fixture
            .scene
            .insert_component(
                owner,
                NpcNavMeshDestination {
                    goal: [0.5, 0.1, 0.5],
                    area_filter: None,
                    cost_overrides: Default::default(),
                },
            )
            .unwrap();
        assert_eq!(
            fixture
                .build(Some(owner), NavMeshOverlayStyle::default())
                .route
                .unwrap()
                .status,
            NavMeshRouteStatus::Unavailable
        );
        fixture
            .scene
            .remove_component::<NpcNavMeshDestination>(owner)
            .unwrap();

        let bad_polygon = fixture.spawn("bad-polygon", [0.0; 3]);
        fixture
            .scene
            .insert_component(
                bad_polygon,
                NavPolygonElement {
                    vertices: vec![
                        [0.0, 0.0, 0.0],
                        [1.0, 0.0, 0.0],
                        [0.25, 0.0, 0.25],
                        [0.0, 0.0, 1.0],
                    ],
                },
            )
            .unwrap();
        assert_eq!(
            fixture
                .build(Some(owner), NavMeshOverlayStyle::default())
                .route
                .unwrap()
                .status,
            NavMeshRouteStatus::Unavailable
        );
        fixture
            .scene
            .remove_component::<NavPolygonElement>(bad_polygon)
            .unwrap();

        let missing_link = fixture.spawn("missing-link", [0.0; 3]);
        fixture
            .scene
            .insert_component(
                missing_link,
                NavMeshLinkElement {
                    from: ObjectId("ghost-a".into()),
                    to: ObjectId("ghost-b".into()),
                    midpoint: [0.0; 3],
                    cost: 1.0,
                    bidirectional: true,
                },
            )
            .unwrap();
        assert_eq!(
            fixture
                .build(Some(owner), NavMeshOverlayStyle::default())
                .route
                .unwrap()
                .status,
            NavMeshRouteStatus::Unavailable
        );
        fixture
            .scene
            .remove_component::<NavMeshLinkElement>(missing_link)
            .unwrap();
        assert_eq!(
            fixture
                .build(Some(owner), NavMeshOverlayStyle::default())
                .route
                .unwrap()
                .status,
            NavMeshRouteStatus::Planned
        );

        let mut polygon_fixture = Fixture::new(8);
        let polygon_a = polygon_fixture.spawn("polygon-a", [0.0; 3]);
        polygon_fixture
            .scene
            .insert_component(polygon_a, quad(0.0, 1.0, 0.0, 1.0, 0.1))
            .unwrap();
        let polygon_b = polygon_fixture.spawn("polygon-b", [0.0; 3]);
        polygon_fixture
            .scene
            .insert_component(polygon_b, quad(3.0, 4.0, 0.0, 1.0, 0.1))
            .unwrap();
        polygon_fixture
            .scene
            .insert_component(
                polygon_a,
                NavMeshLinkElement {
                    from: ObjectId("polygon-a".into()),
                    to: ObjectId("polygon-b".into()),
                    midpoint: [2.0, 0.1, 0.5],
                    cost: 1.0,
                    bidirectional: true,
                },
            )
            .unwrap();
        let polygon_owner = polygon_fixture.spawn("polygon-owner", [0.5, 0.1, 0.5]);
        polygon_fixture
            .scene
            .insert_component(
                polygon_owner,
                NpcNavMeshDestination {
                    goal: [3.5, 0.1, 0.5],
                    area_filter: None,
                    cost_overrides: Default::default(),
                },
            )
            .unwrap();
        assert_eq!(
            polygon_fixture
                .build(Some(polygon_owner), NavMeshOverlayStyle::default())
                .route
                .unwrap()
                .status,
            NavMeshRouteStatus::Unavailable
        );
        polygon_fixture
            .scene
            .insert_component(
                polygon_owner,
                CharacterBody {
                    half_extents: [0.1; 3],
                    speed: 3.0,
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(
            polygon_fixture
                .build(Some(polygon_owner), NavMeshOverlayStyle::default())
                .route
                .unwrap()
                .status,
            NavMeshRouteStatus::Planned
        );
        polygon_fixture
            .scene
            .insert_component(
                polygon_owner,
                NpcRoute::new(vec![[0.5, 0.1, 0.5], [1.0, 0.1, 0.5]]).unwrap(),
            )
            .unwrap();
        assert_eq!(
            polygon_fixture
                .build(Some(polygon_owner), NavMeshOverlayStyle::default())
                .route
                .unwrap()
                .status,
            NavMeshRouteStatus::Unavailable
        );
        polygon_fixture
            .scene
            .remove_component::<NpcRoute>(polygon_owner)
            .unwrap();
        polygon_fixture
            .scene
            .insert_component(polygon_owner, grid_destination([1.5, 0.5]))
            .unwrap();
        assert_eq!(
            polygon_fixture
                .build(Some(polygon_owner), NavMeshOverlayStyle::default())
                .route
                .unwrap()
                .status,
            NavMeshRouteStatus::Unavailable
        );
        polygon_fixture
            .scene
            .remove_component::<NpcDestination>(polygon_owner)
            .unwrap();
        polygon_fixture
            .scene
            .remove_component::<NpcNavMeshDestination>(polygon_owner)
            .unwrap();
        polygon_fixture
            .scene
            .insert_component(
                polygon_owner,
                NpcRoute::new(vec![[0.5, 0.1, 0.5], [1.0, 0.1, 0.5]]).unwrap(),
            )
            .unwrap();
        assert_eq!(
            polygon_fixture
                .build(Some(polygon_owner), NavMeshOverlayStyle::default())
                .route
                .unwrap()
                .status,
            NavMeshRouteStatus::Planned
        );
        polygon_fixture
            .scene
            .remove_component::<CharacterBody>(polygon_owner)
            .unwrap();
        assert_eq!(
            polygon_fixture
                .build(Some(polygon_owner), NavMeshOverlayStyle::default())
                .route
                .unwrap()
                .status,
            NavMeshRouteStatus::Unavailable
        );
    }

    #[expect(
        clippy::too_many_lines,
        reason = "covers directed/bidirectional geometry, cost scaling, invalid skips and the link cap"
    )]
    #[test]
    fn authored_grid_links_draw_directed_bidirectional_and_bounded_geometry() {
        let mut fixture = Fixture::new(16);
        let directed = fixture.spawn("directed", [0.0; 3]);
        fixture
            .scene
            .insert_component(
                directed,
                NavLinkElement {
                    from: [0.0, 0.0, 0.0],
                    to: [2.0, 0.0, 0.0],
                    cost: 1.0,
                    bidirectional: false,
                    ..NavLinkElement::default()
                },
            )
            .unwrap();
        let bidirectional = fixture.spawn("bidirectional", [0.0; 3]);
        fixture
            .scene
            .insert_component(
                bidirectional,
                NavLinkElement {
                    from: [0.0, 0.0, 1.0],
                    to: [2.0, 0.0, 1.0],
                    cost: 4.0,
                    bidirectional: true,
                    ..NavLinkElement::default()
                },
            )
            .unwrap();
        let overlay = fixture.build(None, NavMeshOverlayStyle::default());
        assert_eq!(overlay.grid_link_count, 2);
        assert_eq!(overlay.link_count, 0);
        assert_eq!(overlay.skipped, 0);
        let mesh = overlay.mesh.unwrap();
        assert_eq!(mesh.vertices().len(), 15 + 18);
        assert_eq!(mesh.indices().len(), 21 + 24);
        assert_eq!(count_color(&mesh, GRID_LINK_DIRECTED_COLOR), 15);
        assert_eq!(count_color(&mesh, GRID_LINK_BIDIRECTIONAL_COLOR), 18);
        assert!(mesh.vertices().iter().any(|vertex| {
            vertex.color == GRID_LINK_DIRECTED_COLOR && approx(vertex.position, [1.042, 0.02, 0.0])
        }));
        assert!(mesh.vertices().iter().any(|vertex| {
            vertex.color == GRID_LINK_DIRECTED_COLOR && approx(vertex.position, [2.0, 0.02, 0.0])
        }));
        assert!(mesh.vertices().iter().any(|vertex| {
            vertex.color == GRID_LINK_BIDIRECTIONAL_COLOR
                && approx(vertex.position, [0.0, 0.02, 1.0])
        }));
        assert_finite(&mesh);

        fixture
            .scene
            .insert_component(
                directed,
                NavLinkElement {
                    from: [0.0, 0.0, 0.0],
                    to: [2.0, 0.0, 0.0],
                    cost: 4.0,
                    bidirectional: false,
                    ..NavLinkElement::default()
                },
            )
            .unwrap();
        let costly = fixture.build(None, NavMeshOverlayStyle::default());
        let costly_mesh = costly.mesh.unwrap();
        assert_eq!(costly_mesh.vertices().len(), mesh.vertices().len());
        assert_ne!(costly_mesh.vertices(), mesh.vertices());

        let same_endpoint = fixture.spawn("same-endpoint", [0.0; 3]);
        fixture
            .scene
            .insert_component(
                same_endpoint,
                NavLinkElement {
                    from: [1.0, 0.0, 1.0],
                    to: [1.0, 0.0, 1.0],
                    cost: 2.0,
                    bidirectional: true,
                    ..NavLinkElement::default()
                },
            )
            .unwrap();
        let nonfinite = fixture.spawn("nonfinite", [0.0; 3]);
        fixture
            .scene
            .insert_component(
                nonfinite,
                NavLinkElement {
                    from: [f32::NAN, 0.0, 0.0],
                    to: [1.0, 0.0, 0.0],
                    cost: 2.0,
                    bidirectional: true,
                    ..NavLinkElement::default()
                },
            )
            .unwrap();
        let skipped = fixture.build(None, NavMeshOverlayStyle::default());
        assert_eq!(skipped.grid_link_count, 2);
        assert_eq!(skipped.skipped, 2);

        let mut capped = Fixture::new(MAX_OVERLAY_GRID_LINKS + 16);
        for index in 0..=MAX_OVERLAY_GRID_LINKS {
            let node = capped.spawn(&format!("grid-link-{index}"), [0.0; 3]);
            capped
                .scene
                .insert_component(
                    node,
                    NavLinkElement {
                        from: [index as f32, 0.0, 0.0],
                        to: [index as f32 + 1.0, 0.0, 0.0],
                        cost: 1.0,
                        bidirectional: false,
                        ..NavLinkElement::default()
                    },
                )
                .unwrap();
        }
        let bounded = capped.build(None, NavMeshOverlayStyle::default());
        assert_eq!(bounded.grid_link_count, MAX_OVERLAY_GRID_LINKS);
        assert_eq!(bounded.skipped, 1);
        let mesh = bounded.mesh.unwrap();
        assert_eq!(mesh.vertices().len(), MAX_OVERLAY_GRID_LINKS * 15);
        assert!(mesh.vertices().len() <= MAX_OVERLAY_VERTICES);
        assert_finite(&mesh);
    }

    fn install_frame_styles(app: &mut App) {
        app.frame_styles = Some(crate::frame_styles::FrameStyles {
            camera: app.camera.clone(),
            light: None,
            shadow: None,
            casters: HashSet::new(),
            materials: HashMap::new(),
            parts: HashMap::new(),
            ui_owners: HashSet::new(),
            fog_issue: None,
            fog: Vec::new(),
        });
    }

    #[expect(
        clippy::too_many_lines,
        reason = "exercises cache hit, selection/scene invalidation and every hide path in one lifecycle"
    )]
    #[test]
    fn app_sync_caches_invalidates_and_clears_overlay_state_without_gpu() {
        let temp = Temp::new();
        let project = crate::project::create(&temp.0.join("sync"), "Overlay Sync").unwrap();
        let mut app = App::from_project(&project).unwrap();
        app.edit_key(KeyCode::KeyD).unwrap();
        app.edit_key(KeyCode::KeyD).unwrap();
        let floor = app.instances[0];
        let owner = app.instances[1];
        app.scene
            .set_local(
                floor,
                Transform {
                    translation: Vec3::new(1.0, -0.25, 0.5),
                    ..Default::default()
                },
            )
            .unwrap();
        app.scene
            .set_local(
                owner,
                Transform {
                    translation: Vec3::new(0.5, 0.1, 0.5),
                    ..Default::default()
                },
            )
            .unwrap();
        app.scene
            .insert_component(
                floor,
                BoxCollider {
                    half_extents: [1.0, 0.25, 0.5],
                },
            )
            .unwrap();
        app.scene
            .insert_component(
                owner,
                CharacterBody {
                    half_extents: [0.1; 3],
                    speed: 3.0,
                    ..Default::default()
                },
            )
            .unwrap();
        app.scene
            .insert_component(owner, grid_destination([1.5, 0.5]))
            .unwrap();
        app.scene
            .insert_component(
                floor,
                NavLinkElement {
                    from: [0.25, 0.2, 0.25],
                    to: [1.75, 0.2, 0.75],
                    cost: 2.0,
                    bidirectional: true,
                    ..NavLinkElement::default()
                },
            )
            .unwrap();
        app.commit_authoring().unwrap();
        app.selected = 1;
        install_frame_styles(&mut app);
        app.navmesh_visible = true;
        assert!(app.graphics.is_none());
        assert_eq!(app.navmesh_overlay_builds, 0);

        let overlay = app.build_navmesh_overlay(NavMeshOverlayStyle::default());
        let preview = overlay.route.unwrap();
        assert_eq!(preview.status, NavMeshRouteStatus::Planned);
        assert_eq!(preview.waypoints, vec![[0.5, 0.0, 0.5], [1.5, 0.0, 0.5]]);
        assert_eq!(overlay.grid_link_count, 1);
        assert_eq!(overlay.destination_count, 1);
        assert_eq!(overlay.grid_region_count, 1);
        assert_eq!(overlay.grid_cell_count, 2);
        assert_eq!(overlay.grid_walkable_count, 2);
        assert_eq!(overlay.grid_blocked_count, 0);
        assert_eq!(overlay.grid_path_count, 2);
        assert_eq!(overlay.grid_rendered_cell_count, 2);
        assert_eq!(overlay.skipped, 0);

        app.sync_navmesh_overlay(true).unwrap();
        assert_eq!(app.navmesh_overlay_builds, 1);
        assert!(app.navmesh_overlay_key.is_some());
        app.sync_navmesh_overlay(true).unwrap();
        assert_eq!(app.navmesh_overlay_builds, 1);

        app.selected = 0;
        app.sync_navmesh_overlay(true).unwrap();
        assert_eq!(app.navmesh_overlay_builds, 2);
        let floor_overlay = app.build_navmesh_overlay(NavMeshOverlayStyle::default());
        assert!(floor_overlay.route.is_none());
        assert_eq!(floor_overlay.grid_region_count, 0);
        assert_eq!(floor_overlay.grid_cell_count, 0);
        assert_eq!(floor_overlay.grid_rendered_cell_count, 0);
        app.selected = 1;
        app.sync_navmesh_overlay(true).unwrap();
        assert_eq!(app.navmesh_overlay_builds, 3);

        app.scene
            .set_local(
                owner,
                Transform {
                    translation: Vec3::new(1.2, 0.1, 0.5),
                    ..Default::default()
                },
            )
            .unwrap();
        app.sync_navmesh_overlay(true).unwrap();
        assert_eq!(app.navmesh_overlay_builds, 4);
        let moved_overlay = app.build_navmesh_overlay(NavMeshOverlayStyle::default());
        assert_eq!(
            moved_overlay.route.as_ref().unwrap().waypoints,
            vec![[1.5, 0.0, 0.5]]
        );
        assert_eq!(moved_overlay.grid_region_count, 1);
        assert_eq!(moved_overlay.grid_cell_count, 2);
        assert_eq!(moved_overlay.grid_walkable_count, 2);
        assert_eq!(moved_overlay.grid_path_count, 1);
        assert_eq!(moved_overlay.grid_rendered_cell_count, 2);
        assert_eq!(moved_overlay.skipped, 0);

        app.play.playing = Some(app.authoring_document().unwrap());
        app.sync_navmesh_overlay(true).unwrap();
        assert!(app.navmesh_overlay_key.is_none());
        assert_eq!(app.navmesh_overlay_builds, 4);
        app.play.playing = None;
        app.sync_navmesh_overlay(true).unwrap();
        assert_eq!(app.navmesh_overlay_builds, 5);

        app.standalone = true;
        app.sync_navmesh_overlay(true).unwrap();
        assert!(app.navmesh_overlay_key.is_none());
        assert_eq!(app.navmesh_overlay_builds, 5);
        app.standalone = false;
        app.sync_navmesh_overlay(true).unwrap();
        assert_eq!(app.navmesh_overlay_builds, 6);

        app.navmesh_visible = false;
        app.sync_navmesh_overlay(true).unwrap();
        assert!(app.navmesh_overlay_key.is_none());
        assert_eq!(app.navmesh_overlay_builds, 6);
        app.navmesh_visible = true;
        app.sync_navmesh_overlay(false).unwrap();
        assert!(app.navmesh_overlay_key.is_none());
        assert_eq!(app.navmesh_overlay_builds, 6);
        app.sync_navmesh_overlay(true).unwrap();
        assert_eq!(app.navmesh_overlay_builds, 7);
        app.stop_workers().unwrap();
        drop(app);
    }

    fn offscreen_overlay_pixels(
        app: &mut App,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Vec<u8> {
        let target = |format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("navmesh overlay offscreen target"),
                size: wgpu::Extent3d {
                    width: 64,
                    height: 64,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let color = target(
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let depth = target(
            wgpu::TextureFormat::Depth32Float,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let color_view = color.create_view(&Default::default());
        let depth_view = depth.create_view(&Default::default());
        app.draw_frame(Some(voxy_render::SceneViewTargets {
            color: &color_view,
            depth: &depth_view,
            xray_depth: None,
            resolve: None,
            overlay_depth: &depth_view,
        }))
        .unwrap();
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("navmesh overlay readback"),
            size: 64 * 64 * 4,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &color,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256),
                    rows_per_image: Some(64),
                },
            },
            color.size(),
        );
        queue.submit([encoder.finish()]);
        let (sender, receiver) = std::sync::mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                sender.send(result).unwrap();
            });
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        receiver.recv().unwrap().unwrap();
        let bytes = buffer.slice(..).get_mapped_range().unwrap().to_vec();
        buffer.unmap();
        bytes
    }

    #[test]
    #[ignore = "requires real GPU; offscreen navmesh overlay draw/cache/hide lifecycle"]
    #[expect(
        clippy::too_many_lines,
        reason = "real offscreen GPU lifecycle exercises draw, cache hit, invalidation and hide paths"
    )]
    fn offscreen_navmesh_overlay_draw_cache_and_hide_lifecycle() {
        let instance = voxy_render::GraphicsOptions::default().create_instance();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        assert_ne!(adapter.get_info().device_type, wgpu::DeviceType::Cpu);
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let temp = Temp::new();
        let project = crate::project::create(&temp.0.join("gpu"), "Overlay GPU").unwrap();
        let mut app = App::from_project(&project).unwrap();
        app.edit_key(KeyCode::KeyD).unwrap();
        app.edit_key(KeyCode::KeyD).unwrap();
        let floor = app.instances[0];
        let owner = app.instances[1];
        let polygon_a = app.object_ids[0].clone();
        let polygon_b = app.object_ids[1].clone();
        app.scene
            .set_local(
                floor,
                Transform {
                    translation: Vec3::new(1.5, -0.25, 0.5),
                    ..Default::default()
                },
            )
            .unwrap();
        app.scene
            .set_local(
                owner,
                Transform {
                    translation: Vec3::new(0.5, 0.1, 0.5),
                    ..Default::default()
                },
            )
            .unwrap();
        app.scene
            .insert_component(floor, quad(0.0, 1.0, 0.0, 1.0, 0.1))
            .unwrap();
        app.scene
            .insert_component(
                floor,
                BoxCollider {
                    half_extents: [1.5, 0.25, 0.5],
                },
            )
            .unwrap();
        app.scene
            .insert_component(owner, quad(3.0, 4.0, 0.0, 1.0, 0.1))
            .unwrap();
        app.scene
            .insert_component(
                owner,
                CharacterBody {
                    half_extents: [0.1; 3],
                    speed: 3.0,
                    ..Default::default()
                },
            )
            .unwrap();
        app.scene
            .insert_component(
                floor,
                NavLinkElement {
                    from: [0.25, 0.2, 0.25],
                    to: [2.75, 0.2, 0.75],
                    cost: 1.0,
                    bidirectional: true,
                    ..NavLinkElement::default()
                },
            )
            .unwrap();
        app.scene
            .insert_component(
                owner,
                NavMeshLinkElement {
                    from: polygon_a,
                    to: polygon_b,
                    midpoint: [2.0, 0.1, 0.5],
                    cost: 1.0,
                    bidirectional: true,
                },
            )
            .unwrap();
        app.scene
            .insert_component(owner, grid_region_destination([3, 1], [2.5, 0.5]))
            .unwrap();
        app.commit_authoring().unwrap();
        app.selected = 1;
        app.camera.legacy = false;
        app.camera.perspective = true;
        app.camera.target = Vec3::new(1.75, 0.1, 0.5);
        app.camera.distance = 5.0;
        app.camera.yaw = 0.6;
        app.camera.pitch = 0.5;
        app.panels = Some(
            crate::panels::Panels::with_registry(Arc::new(
                crate::editor_component_registry().unwrap(),
            ))
            .unwrap(),
        );
        app.graphics = Some(
            Graphics::new(
                adapter,
                device.clone(),
                queue.clone(),
                voxy_render::SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm),
                None,
                None,
                (256 * 1024 * 1024, 256 * 1024 * 1024),
            )
            .unwrap(),
        );
        app.navmesh_visible = false;
        let off_pixels = offscreen_overlay_pixels(&mut app, &device, &queue);
        let graphics = app.graphics.as_ref().unwrap();
        assert!(graphics.navmesh_geometry.is_none());
        assert!(graphics.navmesh_transforms.is_empty());
        assert_eq!(app.navmesh_overlay_builds, 0);
        let bytes_off = graphics.geometry_bytes();

        app.navmesh_visible = true;
        let on_pixels = offscreen_overlay_pixels(&mut app, &device, &queue);
        let graphics = app.graphics.as_ref().unwrap();
        let geometry = graphics.navmesh_geometry.as_ref().unwrap();
        let overlay_bytes = geometry.allocation_bytes();
        assert_eq!(graphics.navmesh_transforms.len(), 1);
        assert_eq!(app.navmesh_overlay_builds, 1);
        assert_eq!(graphics.geometry_bytes(), bytes_off + overlay_bytes);
        assert_ne!(
            on_pixels, off_pixels,
            "navmesh overlay did not reach pixels"
        );
        let overlay = app.build_navmesh_overlay(NavMeshOverlayStyle::default());
        assert_eq!(overlay.grid_region_count, 1);
        assert_eq!(overlay.grid_cell_count, 3);
        assert_eq!(overlay.grid_walkable_count, 3);
        assert_eq!(overlay.grid_path_count, 2);
        assert_eq!(overlay.grid_rendered_cell_count, 3);
        assert_eq!(overlay.grid_link_count, 1);
        assert_eq!(overlay.skipped, 0);

        let on_again = offscreen_overlay_pixels(&mut app, &device, &queue);
        let graphics = app.graphics.as_ref().unwrap();
        assert_eq!(on_again, on_pixels);
        assert_eq!(app.navmesh_overlay_builds, 1);
        assert_eq!(
            graphics
                .navmesh_geometry
                .as_ref()
                .unwrap()
                .allocation_bytes(),
            overlay_bytes
        );
        assert_eq!(graphics.geometry_bytes(), bytes_off + overlay_bytes);

        app.selected = 0;
        let _ = offscreen_overlay_pixels(&mut app, &device, &queue);
        assert_eq!(app.navmesh_overlay_builds, 2);
        assert!(app.graphics.as_ref().unwrap().navmesh_geometry.is_some());
        assert_eq!(app.graphics.as_ref().unwrap().navmesh_transforms.len(), 1);
        app.selected = 1;
        let _ = offscreen_overlay_pixels(&mut app, &device, &queue);
        assert_eq!(app.navmesh_overlay_builds, 3);
        let graphics = app.graphics.as_ref().unwrap();
        let bytes_edit_on = graphics.geometry_bytes();
        let overlay_bytes_edit = graphics
            .navmesh_geometry
            .as_ref()
            .unwrap()
            .allocation_bytes();

        app.standalone = true;
        let _ = offscreen_overlay_pixels(&mut app, &device, &queue);
        let graphics = app.graphics.as_ref().unwrap();
        assert!(graphics.navmesh_geometry.is_none());
        assert!(graphics.navmesh_transforms.is_empty());
        assert!(graphics.geometry_bytes() < bytes_edit_on);
        assert_eq!(app.navmesh_overlay_builds, 3);
        app.standalone = false;
        let _ = offscreen_overlay_pixels(&mut app, &device, &queue);
        assert_eq!(app.navmesh_overlay_builds, 4);
        let graphics = app.graphics.as_ref().unwrap();
        assert_eq!(graphics.geometry_bytes(), bytes_edit_on);
        assert_eq!(
            graphics
                .navmesh_geometry
                .as_ref()
                .unwrap()
                .allocation_bytes(),
            overlay_bytes_edit
        );
        assert_eq!(graphics.navmesh_transforms.len(), 1);

        app.navmesh_visible = false;
        let _ = offscreen_overlay_pixels(&mut app, &device, &queue);
        let graphics = app.graphics.as_ref().unwrap();
        assert!(graphics.navmesh_geometry.is_none());
        assert!(graphics.navmesh_transforms.is_empty());
        assert_eq!(
            graphics.geometry_bytes() + overlay_bytes_edit,
            bytes_edit_on
        );
        assert_eq!(app.navmesh_overlay_builds, 4);
        app.navmesh_visible = true;
        let restored = offscreen_overlay_pixels(&mut app, &device, &queue);
        assert_eq!(restored, on_pixels);
        assert_eq!(app.navmesh_overlay_builds, 5);
        assert_eq!(
            app.graphics.as_ref().unwrap().geometry_bytes(),
            bytes_edit_on
        );
        app.stop_workers().unwrap();
        assert!(pollster::block_on(scope.pop()).is_none());
        drop(app);
    }

    #[test]
    fn baked_navmesh_element_draws_baked_polygons_and_previews_baked_route() {
        let mut fixture = Fixture::new(32);
        let floor = fixture.spawn("floor", [5.0, -0.15, 2.0]);
        fixture
            .scene
            .insert_component(
                floor,
                BoxCollider {
                    half_extents: [5.0, 0.25, 2.0],
                },
            )
            .unwrap();
        let npc = fixture.spawn("npc", [1.5, 0.2, 1.5]);
        fixture
            .scene
            .insert_component(
                npc,
                CharacterBody {
                    half_extents: [0.1; 3],
                    speed: 3.0,
                    ..Default::default()
                },
            )
            .unwrap();
        fixture
            .scene
            .insert_component(
                npc,
                NpcNavMeshDestination {
                    goal: [8.5, 0.2, 1.5],
                    area_filter: None,
                    cost_overrides: Default::default(),
                },
            )
            .unwrap();
        let bake = fixture.spawn("bake", [0.0; 3]);
        fixture
            .scene
            .insert_component(
                bake,
                NavMeshBakeElement::new(SceneNavigationSettings {
                    origin: glam::DVec2::ZERO,
                    width: 10,
                    depth: 4,
                    cell_size: 1.0,
                    floor_y: [-0.1, 0.2],
                    max_step_height: 0.05,
                    max_slope_tan: 0.6,
                    min_clearance: 0.4,
                }),
            )
            .unwrap();

        let overlay = fixture.build(Some(npc), NavMeshOverlayStyle::default());
        assert!(
            overlay.polygon_count >= 1,
            "baked navmesh polygons must be drawn"
        );
        assert_eq!(overlay.link_count, 0);
        let route = overlay.route.expect("baked route preview");
        assert_eq!(route.status, NavMeshRouteStatus::Planned);
        assert!(route.waypoints.len() >= 2);
        let last = route.waypoints.last().unwrap();
        assert!((last[0] - 8.5).abs() < 1e-3, "{last:?}");
        assert!((last[1] - 0.1).abs() < 1e-3, "{last:?}");
        let mesh = overlay.mesh.expect("overlay mesh");
        assert_finite(&mesh);
        assert!(count_color(&mesh, POLYGON_FILL_COLOR) >= 4);

        // Authored polygons are ignored while a bake element is active.
        let authored = fixture.spawn("authored", [0.0; 3]);
        fixture
            .scene
            .insert_component(authored, quad(0.0, 1.0, 0.0, 1.0, 5.0))
            .unwrap();
        let baked_again = fixture.build(None, NavMeshOverlayStyle::default());
        assert_eq!(baked_again.polygon_count, overlay.polygon_count);
    }
}
