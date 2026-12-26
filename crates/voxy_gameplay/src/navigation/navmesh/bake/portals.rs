//! Directed ledge-drop and jump-across auto-portals for baked polygon meshes.
//!
//! Auto-portals apply the resolved group connectivity limits
//! (`ledge_drop_height` / `max_jump_across_distance`) with the same
//! `step_allowed` elevation rules as the sampled heightfield grid. Unlike
//! authored `NavLinkElement` links they are added through
//! `NavMesh::add_directed_portal`: they never consume off-mesh `NavLink` quotas,
//! never change `link_count`, and emit a route waypoint that lies on the
//! destination rectangle plane rather than mid-air above a ledge or gap.

use super::{GridGeometry, Rect, step_allowed};
use std::collections::BTreeMap;
use voxy_navigation::NavigationError;
use voxy_navigation::navmesh::NavMesh;

type PortalCandidates = BTreeMap<(usize, usize), (f32, [f32; 3])>;

/// Waypoint for target cell `(x, z)` projected onto the plane of its rectangle
/// polygon (`rect` index in `rects` equals its `NavMesh` polygon index, because
/// `build_polygons` emits rectangle polygons first).
fn plane_waypoint(geometry: &GridGeometry<'_>, rect: &Rect, x: usize, z: usize) -> [f32; 3] {
    let local_x = (x as f32 + 0.5) * geometry.cell_size;
    let local_z = (z as f32 + 0.5) * geometry.cell_size;
    [
        (geometry.origin_x + f64::from(local_x)) as f32,
        rect.plane.elevation(local_x, local_z),
        (geometry.origin_z + f64::from(local_z)) as f32,
    ]
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn offer(best: &mut PortalCandidates, from: usize, to: usize, cost: f32, waypoint: [f32; 3]) {
    if from == to {
        return;
    }
    let entry = best.entry((from, to)).or_insert((cost, waypoint));
    if cost < entry.0 {
        *entry = (cost, waypoint);
    }
}

fn cell_polygon_map(geometry: &GridGeometry<'_>, rects: &[Rect]) -> Vec<Option<usize>> {
    let mut cell_poly = vec![None; geometry.width * geometry.depth];
    for (rect_index, rect) in rects.iter().enumerate() {
        for z in rect.z0..rect.z1 {
            for x in rect.x0..rect.x1 {
                cell_poly[z * geometry.width + x] = Some(rect_index);
            }
        }
    }
    cell_poly
}

fn collect_ledge_portals(
    geometry: &GridGeometry<'_>,
    rects: &[Rect],
    cell_poly: &[Option<usize>],
    best: &mut PortalCandidates,
) {
    let settings = geometry.settings;
    let ledge = geometry.ledge_drop_height;
    for z in 0..geometry.depth {
        for x in 0..geometry.width {
            if !geometry.cell(x, z).walkable {
                continue;
            }
            let Some(from_poly) = cell_poly[z * geometry.width + x] else {
                continue;
            };
            for (nx, nz) in [
                (x + 1, z),
                (x.wrapping_sub(1), z),
                (x, z + 1),
                (x, z.wrapping_sub(1)),
            ] {
                if nx >= geometry.width || nz >= geometry.depth || !geometry.cell(nx, nz).walkable {
                    continue;
                }
                if geometry.edge_connected(x, z, nx, nz) {
                    continue;
                }
                let a = geometry.cell(x, z).elevation;
                let b = geometry.cell(nx, nz).elevation;
                if !step_allowed(a, b, &settings, ledge) {
                    continue;
                }
                let Some(to_poly) = cell_poly[nz * geometry.width + nx] else {
                    continue;
                };
                let from_point = plane_waypoint(geometry, &rects[from_poly], x, z);
                let target = plane_waypoint(geometry, &rects[to_poly], nx, nz);
                offer(
                    best,
                    from_poly,
                    to_poly,
                    distance(from_point, target),
                    target,
                );
            }
        }
    }
}

fn collect_jump_portals(
    geometry: &GridGeometry<'_>,
    rects: &[Rect],
    cell_poly: &[Option<usize>],
    jump: f32,
    best: &mut PortalCandidates,
) {
    let settings = geometry.settings;
    let ledge = geometry.ledge_drop_height;
    let max_d_cells = f64::from(jump) / f64::from(geometry.cell_size);
    let reach = max_d_cells.ceil() as usize;
    for z in 0..geometry.depth {
        for x in 0..geometry.width {
            if !geometry.cell(x, z).walkable {
                continue;
            }
            let Some(from_poly) = cell_poly[z * geometry.width + x] else {
                continue;
            };
            let z0 = z.saturating_sub(reach);
            let z1 = (z + reach + 1).min(geometry.depth);
            let x0 = x.saturating_sub(reach);
            let x1 = (x + reach + 1).min(geometry.width);
            for nz in z0..z1 {
                for nx in x0..x1 {
                    if nx.abs_diff(x) <= 1 && nz.abs_diff(z) <= 1 {
                        continue;
                    }
                    let dx = nx as f64 - x as f64;
                    let dz = nz as f64 - z as f64;
                    if (dx * dx + dz * dz).sqrt() > max_d_cells + 1e-9 {
                        continue;
                    }
                    if !geometry.cell(nx, nz).walkable {
                        continue;
                    }
                    let a = geometry.cell(x, z).elevation;
                    let b = geometry.cell(nx, nz).elevation;
                    if !step_allowed(a, b, &settings, ledge) {
                        continue;
                    }
                    let Some(to_poly) = cell_poly[nz * geometry.width + nx] else {
                        continue;
                    };
                    let from_point = plane_waypoint(geometry, &rects[from_poly], x, z);
                    let target = plane_waypoint(geometry, &rects[to_poly], nx, nz);
                    offer(
                        best,
                        from_poly,
                        to_poly,
                        distance(from_point, target),
                        target,
                    );
                }
            }
        }
    }
}

/// Adds deterministic one-way ledge-drop and jump-across graph portals.
///
/// At `ledge_drop_height == 0` no one-way ledge portal is possible (plain
/// `step_allowed` is symmetric, matching `edge_connected`); at
/// `max_jump_across_distance == 0` no jump scan runs. Zero limits therefore
/// leave the baked graph bit-identical to the legacy bake.
///
/// # Errors
/// Propagates validation failures from `NavMesh::add_directed_portal`.
pub(super) fn add_jump_ledge_portals(
    mesh: &mut NavMesh,
    geometry: &GridGeometry<'_>,
    rects: &[Rect],
    max_jump_across_distance: f32,
) -> Result<(), NavigationError> {
    if geometry.ledge_drop_height <= 0.0 && max_jump_across_distance <= 0.0 {
        return Ok(());
    }
    let cell_poly = cell_polygon_map(geometry, rects);
    let mut best = PortalCandidates::new();
    collect_ledge_portals(geometry, rects, &cell_poly, &mut best);
    if max_jump_across_distance > 0.0 {
        collect_jump_portals(
            geometry,
            rects,
            &cell_poly,
            max_jump_across_distance,
            &mut best,
        );
    }
    for ((from, to), (cost, waypoint)) in best {
        mesh.add_directed_portal(from, to, waypoint, cost)?;
    }
    Ok(())
}
