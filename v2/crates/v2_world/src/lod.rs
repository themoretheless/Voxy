//! Terrain that is far away, in cells of 2 and 4 blocks.

use crate::mesher::{Halo, OVERLAP};
use crate::world::{Columns, FarChunk};
use crate::{BlockId, CHUNK_SIZE, Chunk, ChunkPos, VoxelWorld, Window};
use std::collections::BTreeSet;
use std::sync::Arc;

pub(crate) const LEVELS: u8 = 2;
/// Chunks of an area of the finest level.
const AREA: i32 = 4;
/// Blocks by which coarse cells lie lower than the grid, so that the sea ends at the same height in
/// all of them.
pub const FAR_DROP: i32 = 1;
const HALF: usize = CHUNK_SIZE / 2;

/// Columns of blocks from the first to the one after the last.
#[derive(Clone, Copy)]
struct Square {
    lo: [i64; 2],
    hi: [i64; 2],
}

impl Square {
    /// Around a chunk `center` in areas of `size` chunks.
    fn around(center: [i32; 2], size: i32, radius: i32) -> Self {
        let blocks = CHUNK_SIZE as i64 * size as i64;
        let edge = |at: i32, by: i32| (at.div_euclid(size) + by) as i64 * blocks;
        Self {
            lo: center.map(|c| edge(c, -radius)),
            hi: center.map(|c| edge(c, radius + 1)),
        }
    }

    fn holds(&self, at: [i64; 2]) -> bool {
        (0..2).all(|i| self.lo[i] <= at[i] && at[i] < self.hi[i])
    }
}

/// One cell for every eight: the most frequent block that is not air, the first of them if there
/// are several. So thin walls do not vanish. What lies on top counts alone, because that is seen:
/// ground stays green, whatever is below the grass.
pub(crate) fn halve(parts: [Option<&Chunk>; 8]) -> Chunk {
    let mut out = Chunk::new();
    for (i, part) in parts.into_iter().enumerate() {
        let Some(part) = part.filter(|p| !p.is_empty()) else {
            continue;
        };
        let to = [i & 1, i >> 1 & 1, i >> 2 & 1].map(|n| n * HALF);
        for y in 0..HALF {
            for z in 0..HALF {
                for x in 0..HALF {
                    let block = |k: usize| {
                        let (dx, dz, dy) = (k & 1, k >> 1 & 1, k >> 2 & 1);
                        part.get(2 * x + dx, 2 * y + dy, 2 * z + dz)
                    };
                    out.put(
                        to[0] + x,
                        to[1] + y,
                        to[2] + z,
                        most([0, 1, 2, 3, 4, 5, 6, 7].map(block)),
                    );
                }
            }
        }
    }
    out.count();
    out
}

fn most(blocks: [BlockId; 8]) -> BlockId {
    if blocks == [blocks[0]; 8] {
        return blocks[0];
    }
    let (lower, upper) = blocks.split_at(4);
    let blocks = match upper.iter().any(|&b| b != BlockId::AIR) {
        true => upper,
        false => lower,
    };
    let (mut best, mut most) = (BlockId::AIR, 0);
    for &block in blocks.iter().filter(|&&b| b != BlockId::AIR) {
        let count = blocks.iter().filter(|&&b| b == block).count();
        if count > most {
            (best, most) = (block, count);
        }
    }
    best
}

impl VoxelWorld {
    /// Draws the rings around the window as far as they have changed.
    pub(crate) fn build_far(&mut self) {
        let Some(window) = self.window().copied().filter(|w| w.far_radius > 0) else {
            self.far.clear();
            self.halved.clear();
            return;
        };
        for pos in self.touched.keys().copied().collect::<Vec<_>>() {
            for level in 1..=LEVELS {
                let part = |n: i32| n >> level;
                let at = ChunkPos::new(part(pos.x), part(pos.y), part(pos.z));
                self.halved.remove(&(level, at));
                // Those beside it hide faces behind its blocks.
                self.far.retain(|&(l, p), _| {
                    let near = |a: i32, b: i32| a.abs_diff(b) <= 1;
                    l != level || !(near(p.x, at.x) && near(p.y, at.y) && near(p.z, at.z))
                });
            }
        }
        let mut shown = vec![Square::around(window.center, 1, window.radius)];
        let mut old = std::mem::take(&mut self.far);
        let mut used = BTreeSet::new();
        for level in 1..=LEVELS {
            let ring = Square::around(window.center, AREA << (level - 1), window.far_radius);
            let size = (CHUNK_SIZE as i64) << level;
            let range = |i: usize| (ring.lo[i] / size) as i32..(ring.hi[i] / size) as i32;
            let columns = range(0).flat_map(|x| range(1).map(move |z| [x, z]));
            let columns = columns.map(|at| (at, cut(level, at, &ring, &shown)));
            let is_open = |row: &u32| row >> 1 & 0xffff != 0xffff;
            let columns = columns.filter(|(_, cut)| cut[1..=CHUNK_SIZE].iter().any(is_open));
            let columns: Vec<_> = columns.collect();
            let layers = (window.height + (1 << level)) >> level;
            // Each one hides faces of those beside it, so all have to be there first.
            for &(at, _) in &columns {
                self.halve_column(level, at, layers, &window);
            }
            for ([x, z], cut) in columns {
                for y in 0..layers {
                    let key = (level, ChunkPos::new(x, y, z));
                    used.insert(key);
                    let same = old.remove(&key).filter(|far| far.cut == cut);
                    let far = same.unwrap_or_else(|| self.draw_far(key, cut));
                    self.far.insert(key, far);
                }
            }
            shown.push(ring);
        }
        self.halved.retain(|key, _| used.contains(key));
    }

    /// Takes a column of chunks together, unless that has been done.
    fn halve_column(&mut self, level: u8, [x, z]: [i32; 2], layers: i32, window: &Window) {
        let key = |y| (level, ChunkPos::new(x, y, z));
        if (0..layers).all(|y| self.halved.contains_key(&key(y))) {
            return;
        }
        for (y, chunk) in self.coarse(level, [x, z], window).into_iter().enumerate() {
            self.halved.insert(key(y as i32), Arc::new(chunk));
        }
    }

    fn coarse(&self, level: u8, [x, z]: [i32; 2], window: &Window) -> Vec<Chunk> {
        let parts: [Vec<Arc<Chunk>>; 4] = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dz)| {
            let (x, z) = (2 * x + dx, 2 * z + dz);
            match level {
                1 => {
                    let fine = self.chunks_anywhere(x, z, window);
                    let at = |y: usize| fine.get(y).map(|c| &**c);
                    let raised = |y: usize| Chunk::raised(y.checked_sub(1).and_then(at), at(y));
                    (0..=fine.len()).map(|y| Arc::new(raised(y))).collect()
                }
                _ => {
                    let finer = self.coarse(level - 1, [x, z], window);
                    finer.into_iter().map(Arc::new).collect()
                }
            }
        });
        let layers = parts[0].len().div_ceil(2);
        let layer = |y: usize| {
            // In the order of `halve`: x first, then y, then z.
            halve(std::array::from_fn(|i| {
                let (dx, dy, dz) = (i & 1, i >> 1 & 1, i >> 2 & 1);
                parts[dx + 2 * dz].get(2 * y + dy).map(|c| &**c)
            }))
        };
        (0..layers).map(layer).collect()
    }

    fn draw_far(&mut self, (level, pos): (u8, ChunkPos), cut: Columns) -> FarChunk {
        let find = |pos| self.halved.get(&(level, pos)).map(|c| &**c);
        let mut halo = Halo::new(pos, find);
        // Where something else is drawn there is nothing, so the edge is closed by walls. They
        // hide what would be a gap, because coarse ground is never lower than fine ground.
        halo.cut(&cut);
        let mut mesh = halo.mesh(&self.blocks, OVERLAP);
        (mesh.pos, mesh.epoch) = (pos, self.next_epoch());
        let mesh = Arc::new(mesh);
        FarChunk { level, mesh, cut }
    }
}

/// Which columns of a coarse chunk are outside of its ring or shown by something finer.
fn cut(level: u8, pos: [i32; 2], ring: &Square, shown: &[Square]) -> Columns {
    std::array::from_fn(|z| {
        let is_cut = |x: usize| {
            let block = |chunk: i32, cell: usize| {
                (chunk as i64 * CHUNK_SIZE as i64 + cell as i64 - 1) << level
            };
            let at = [block(pos[0], x), block(pos[1], z)];
            !ring.holds(at) || shown.iter().any(|square| square.holds(at))
        };
        (0..CHUNK_SIZE + 2).fold(0, |row, x| row | (is_cut(x) as u32) << x)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halving_keeps_thin_walls_and_ties() {
        let mut chunk = Chunk::new();
        let mut set = |x: usize, y: usize, z: usize, id| {
            chunk.set(x, y, z, id);
        };
        // One block of eight is enough.
        set(1, 1, 1, BlockId::BRICK);
        // The most frequent one of the upper four wins, however late it comes.
        set(2, 0, 0, BlockId::DIRT);
        set(3, 0, 0, BlockId::DIRT);
        set(2, 0, 1, BlockId::DIRT);
        set(2, 1, 0, BlockId::BRICK);
        set(2, 1, 1, BlockId::STONE);
        set(3, 1, 1, BlockId::STONE);
        // Among equals it is the first one: by z, then by x.
        set(5, 0, 0, BlockId::DIRT);
        set(4, 0, 1, BlockId::SAND);
        set(6, 1, 1, BlockId::SAND);
        set(7, 1, 0, BlockId::DIRT);
        let parts = [None, None, None, None, None, None, None, Some(&chunk)];
        let half = halve(parts);
        let at = |x, y, z| half.get(HALF + x, HALF + y, HALF + z);
        let row = [0, 1, 2, 3, 4].map(|x| at(x, 0, 0));
        assert_eq!(
            row,
            [
                BlockId::BRICK,
                BlockId::STONE,
                BlockId::DIRT,
                BlockId::DIRT,
                BlockId::AIR
            ]
        );
        assert_eq!(
            half.runs().iter().filter(|r| r.0 != BlockId::AIR).count(),
            3
        );
        assert!(!half.is_empty());
    }
}
