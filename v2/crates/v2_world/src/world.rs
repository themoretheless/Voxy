use crate::{BlockId, BlockRegistry, CHUNK_SIZE, Chunk, ChunkPos};
use std::collections::BTreeMap;
use v2_math::IVec3;

/// Sparse collection of 16x16x16 voxel chunks with neighbor dirty tracking.
#[derive(Clone, Debug)]
pub struct VoxelWorld {
    chunks: BTreeMap<ChunkPos, Chunk>,
    pub blocks: BlockRegistry,
}

impl Default for VoxelWorld {
    fn default() -> Self {
        Self::new()
    }
}

impl VoxelWorld {
    pub fn new() -> Self {
        Self {
            chunks: BTreeMap::new(),
            blocks: BlockRegistry::with_defaults(),
        }
    }

    pub fn from_chunks(chunks: BTreeMap<ChunkPos, Chunk>) -> Self {
        Self {
            chunks,
            ..Self::new()
        }
    }

    #[inline]
    pub fn get_block(&self, p: IVec3) -> BlockId {
        let (cpos, lx, ly, lz) = ChunkPos::from_block(p);
        self.chunks
            .get(&cpos)
            .map(|c| c.get(lx, ly, lz))
            .unwrap_or(BlockId::AIR)
    }

    #[inline]
    pub fn is_solid(&self, p: IVec3) -> bool {
        self.blocks.is_solid(self.get_block(p))
    }

    #[inline]
    pub fn is_opaque(&self, p: IVec3) -> bool {
        self.blocks.is_opaque(self.get_block(p))
    }

    pub fn set_block(&mut self, p: IVec3, id: BlockId) -> BlockId {
        let (cpos, lx, ly, lz) = ChunkPos::from_block(p);
        if id == BlockId::AIR && !self.chunks.contains_key(&cpos) {
            return BlockId::AIR;
        }
        let old = self.chunks.entry(cpos).or_default().set(lx, ly, lz, id);
        if old == id {
            return old;
        }
        // Mark adjacent chunks dirty when editing on a chunk boundary so culling & AO update.
        let max = CHUNK_SIZE - 1;
        let neighbors = [
            (lx == 0, ChunkPos::new(cpos.x - 1, cpos.y, cpos.z)),
            (lx == max, ChunkPos::new(cpos.x + 1, cpos.y, cpos.z)),
            (ly == 0, ChunkPos::new(cpos.x, cpos.y - 1, cpos.z)),
            (ly == max, ChunkPos::new(cpos.x, cpos.y + 1, cpos.z)),
            (lz == 0, ChunkPos::new(cpos.x, cpos.y, cpos.z - 1)),
            (lz == max, ChunkPos::new(cpos.x, cpos.y, cpos.z + 1)),
        ];
        for (touch, np) in neighbors {
            if touch && let Some(c) = self.chunks.get_mut(&np) {
                c.dirty = true;
                c.epoch = c.epoch.wrapping_add(1).max(1);
            }
        }
        old
    }

    pub fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.chunks.get(&pos)
    }

    /// Chunks that exist between two blocks, in order.
    pub fn chunks_between(&self, lo: IVec3, hi: IVec3) -> impl Iterator<Item = (ChunkPos, &Chunk)> {
        let (lo, hi) = (ChunkPos::from_block(lo).0, ChunkPos::from_block(hi).0);
        let columns = (lo.x..=hi.x).flat_map(move |x| (lo.y..=hi.y).map(move |y| (x, y)));
        columns.flat_map(move |(x, y)| {
            let ends = ChunkPos::new(x, y, lo.z)..=ChunkPos::new(x, y, hi.z);
            self.chunks.range(ends).map(|(&at, chunk)| (at, chunk))
        })
    }

    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    pub fn chunk_positions(&self) -> impl Iterator<Item = ChunkPos> + '_ {
        self.chunks.keys().copied()
    }

    pub fn take_dirty_chunks(&mut self) -> Vec<ChunkPos> {
        let mut out = Vec::new();
        for (&pos, chunk) in &mut self.chunks {
            if chunk.dirty {
                chunk.dirty = false;
                out.push(pos);
            }
        }
        out
    }

    /// Generates a scenic multi-chunk island with hills, a river channel, stone plaza,
    /// brick archway, wood bridge, and amber lanterns for unified PBR + voxel testing.
    pub fn generate_sandbox_island() -> Self {
        let mut w = Self::new();

        for x in -24i32..=23 {
            for z in -24i32..=23 {
                let fx = x as f32;
                let fz = z as f32;
                let dist = (fx * fx + fz * fz).sqrt();
                if dist > 23.5 {
                    continue;
                }

                // Gentle rolling terrain with a recessed pond/river channel along x ~ -7..=-3.
                let ridge = ((fx * 0.14).sin() * (fz * 0.13).cos() * 2.2)
                    + ((fx * 0.08 + fz * 0.09).cos() * 1.4);
                let mut h = (5.0 + ridge) as i32;

                // Carve central plaza flat around origin for clean shadows and PBR props.
                if x.abs() <= 8 && z.abs() <= 8 {
                    h = 5;
                }
                // Carve a scenic water canal along z = -8..-4.
                let in_canal = (-9..=-5).contains(&z) && x.abs() <= 21;
                // Raise a stone cliff terrace on the north side (z < -12).
                if z < -12 && x.abs() <= 14 {
                    h = h.max(8);
                }

                let edge_drop = if dist > 19.5 {
                    ((dist - 19.5) * 1.1) as i32
                } else {
                    0
                };
                h = (h - edge_drop).max(1);

                for y in 0..=h {
                    let block = if in_canal && y >= 3 {
                        if y == 3 {
                            BlockId::WATER
                        } else {
                            continue;
                        }
                    } else if in_canal && y == 2 {
                        BlockId::SAND
                    } else if y == h {
                        if x.abs() <= 7 && z.abs() <= 7 {
                            if (x + z) % 2 == 0 {
                                BlockId::SLATE
                            } else {
                                BlockId::STONE
                            }
                        } else if z < -12 && x.abs() <= 12 {
                            BlockId::STONE
                        } else if h <= 3 {
                            BlockId::SAND
                        } else {
                            BlockId::GRASS
                        }
                    } else if y >= h - 2 {
                        BlockId::DIRT
                    } else {
                        BlockId::STONE
                    };
                    w.set_block(IVec3::new(x, y, z), block);
                }
            }
        }

        // Wood bridge spanning the canal at x = -2..=2, z = -10..=-4.
        for z in -10..=-4 {
            for x in -2..=2 {
                w.set_block(IVec3::new(x, 5, z), BlockId::WOOD);
            }
            if z % 2 == 0 {
                w.set_block(IVec3::new(-2, 6, z), BlockId::WOOD);
                w.set_block(IVec3::new(2, 6, z), BlockId::WOOD);
            }
        }

        // Brick archway framing the bridge entrance on the north terrace.
        for y in 6..=11 {
            w.set_block(IVec3::new(-4, y, -12), BlockId::BRICK);
            w.set_block(IVec3::new(4, y, -12), BlockId::BRICK);
            w.set_block(IVec3::new(-3, y, -12), BlockId::BRICK);
            w.set_block(IVec3::new(3, y, -12), BlockId::BRICK);
        }
        for x in -4..=4 {
            w.set_block(IVec3::new(x, 12, -12), BlockId::BRICK);
            w.set_block(IVec3::new(x, 13, -12), BlockId::SLATE);
        }
        // glowing lantern blocks inside the arch & corners of the plaza.
        w.set_block(IVec3::new(-3, 10, -11), BlockId::GLOW_AMBER);
        w.set_block(IVec3::new(3, 10, -11), BlockId::GLOW_AMBER);
        for (lx, lz) in [(-6, -6), (6, -6), (-6, 6), (6, 6)] {
            w.set_block(IVec3::new(lx, 6, lz), BlockId::SLATE);
            w.set_block(IVec3::new(lx, 7, lz), BlockId::SLATE);
            w.set_block(IVec3::new(lx, 8, lz), BlockId::GLOW_AMBER);
        }

        // Central stepped pedestal for the rotating crystal beacon.
        for x in -1..=1 {
            for z in -1..=1 {
                w.set_block(IVec3::new(x, 6, z), BlockId::SLATE);
            }
        }
        w.set_block(IVec3::new(0, 7, 0), BlockId::STONE);

        // Two stylized voxel trees for rich silhouette shadows.
        for (tx, tz) in [(-12, 8), (11, 5), (-14, -14)] {
            let mut ground_y = 1;
            for y in (0..20).rev() {
                if w.is_solid(IVec3::new(tx, y, tz)) {
                    ground_y = y;
                    break;
                }
            }
            for y in 1..=5 {
                w.set_block(IVec3::new(tx, ground_y + y, tz), BlockId::WOOD);
            }
            for dy in 4..=7 {
                let rad: i32 = if dy >= 7 { 1 } else { 2 };
                for dx in -rad..=rad {
                    for dz in -rad..=rad {
                        if dx.abs() + dz.abs() <= rad + 1 && !(dy < 6 && dx == 0 && dz == 0) {
                            w.set_block(
                                IVec3::new(tx + dx, ground_y + dy, tz + dz),
                                BlockId::GRASS,
                            );
                        }
                    }
                }
            }
        }

        w
    }
}
