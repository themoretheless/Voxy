//! Walkable region pruning for sampled navigation grids.

use super::{Cell, HeightfieldNavGrid, SceneNavigationError};

/// Blocks whole 4-neighbour (edge-adjacent) walkable connected components
/// whose sampled area `cells * cell_size²` is strictly below `min_region_area`.
///
/// Walkability is evaluated from the finished heightfield (after clearance,
/// obstacle inflation, bounds and area filters), so all blocking inputs are
/// known. Diagonal-only cell contact does not join two components. Components
/// containing the start or goal are pruned like any other; `min_region_area`
/// `0.0` skips this pass and preserves legacy grids exactly.
pub(super) fn prune_small_walkable_regions(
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
