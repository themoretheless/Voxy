use crate::BlockId;
use v2_math::IVec3;

pub const CHUNK_SIZE: usize = 16;
pub const CHUNK_VOLUME: usize = CHUNK_SIZE * CHUNK_SIZE * CHUNK_SIZE;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct ChunkPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl ChunkPos {
    #[inline]
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    #[inline]
    pub fn from_block(p: IVec3) -> (Self, usize, usize, usize) {
        let s = CHUNK_SIZE as i32;
        let cx = p.x.div_euclid(s);
        let cy = p.y.div_euclid(s);
        let cz = p.z.div_euclid(s);
        let lx = p.x.rem_euclid(s) as usize;
        let ly = p.y.rem_euclid(s) as usize;
        let lz = p.z.rem_euclid(s) as usize;
        (Self::new(cx, cy, cz), lx, ly, lz)
    }

    #[inline]
    pub fn origin_world(self) -> IVec3 {
        let s = CHUNK_SIZE as i32;
        IVec3::new(self.x * s, self.y * s, self.z * s)
    }
}

/// 16x16x16 voxel chunk with monotonic epoch stamp for incremental GPU updates.
#[derive(Clone, Debug)]
pub struct Chunk {
    blocks: [BlockId; CHUNK_VOLUME],
    pub epoch: u64,
    pub dirty: bool,
    solid_count: u32,
}

impl Default for Chunk {
    fn default() -> Self {
        Self::new()
    }
}

impl Chunk {
    pub fn new() -> Self {
        Self {
            blocks: [BlockId::AIR; CHUNK_VOLUME],
            epoch: 1,
            dirty: true,
            solid_count: 0,
        }
    }

    #[inline]
    fn idx(x: usize, y: usize, z: usize) -> usize {
        x + CHUNK_SIZE * (z + CHUNK_SIZE * y)
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize, z: usize) -> BlockId {
        self.blocks[Self::idx(x, y, z)]
    }

    #[inline]
    pub fn set(&mut self, x: usize, y: usize, z: usize, id: BlockId) -> BlockId {
        let i = Self::idx(x, y, z);
        let old = self.blocks[i];
        if old == id {
            return old;
        }
        if old != BlockId::AIR {
            self.solid_count = self.solid_count.saturating_sub(1);
        }
        if id != BlockId::AIR {
            self.solid_count += 1;
        }
        self.blocks[i] = id;
        self.epoch = self.epoch.wrapping_add(1).max(1);
        self.dirty = true;
        old
    }

    /// Run-length view of the chunk in storage order (X fastest, then Z, then Y).
    pub fn runs(&self) -> Vec<(BlockId, u32)> {
        let mut out: Vec<(BlockId, u32)> = Vec::new();
        for &id in &self.blocks {
            match out.last_mut() {
                Some((last, n)) if *last == id => *n += 1,
                _ => out.push((id, 1)),
            }
        }
        out
    }

    /// Rebuilds a chunk from `runs()`; the runs must cover exactly `CHUNK_VOLUME` blocks.
    pub fn from_runs(runs: &[(BlockId, u32)]) -> Result<Self, String> {
        let mut chunk = Self::new();
        let mut pos = 0usize;
        for &(id, n) in runs {
            let end = pos
                .checked_add(n as usize)
                .filter(|&e| e <= CHUNK_VOLUME)
                .ok_or("block runs exceed chunk volume")?;
            chunk.blocks[pos..end].fill(id);
            if id != BlockId::AIR {
                chunk.solid_count += n;
            }
            pos = end;
        }
        if pos != CHUNK_VOLUME {
            return Err(format!("block runs cover {pos} of {CHUNK_VOLUME} blocks"));
        }
        Ok(chunk)
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.solid_count == 0
    }
}
