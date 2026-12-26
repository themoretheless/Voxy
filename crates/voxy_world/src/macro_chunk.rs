//! Hierarchical far-field macro chunks outside the canonical $32^3$ near chunks.
//!
//! # Scheme
//!
//! Near chunks stay canonical: a $32^3$ cell volume at one block per cell. A **macro chunk**
//! is a coarse $32^3$ cell volume whose cells stand for `2^lod` blocks per axis, so it can
//! reuse the canonical 32-cell greedy quad and packed-quad bounds while covering a much
//! larger world region:
//!
//! | lod | chunks per axis | cell size | covered blocks | world blocks per macro chunk |
//! |-----|-----------------|-----------|----------------|------------------------------|
//! | 1   | $2 \times 2 \times 2$   | 2 blocks | $64^3$         | $64^3$                       |
//! | 2   | $4 \times 4 \times 4$   | 4 blocks | $128^3$        | $128^3$                      |
//!
//! Macro volumes are sampled deterministically from the canonical `ChunkData` of the
//! covered chunks. Each chunk is first reduced with `PalettedBlocks::downsample_2x` (and,
//! for `lod = 2`, one further 2x majority step), then the $2^{lod} \times 2^{lod} \times 2^{lod}$
//! sub-volumes are assembled into one macro volume. Majority voting prefers non-air blocks
//! so thin silhouettes survive at distance; ties keep the first non-air candidate in
//! `(y, z, x)` sample order. Concrete block state ids are preserved, never synthesized, so
//! material lookup in the mesher and renderer is identical to near chunks. Missing source
//! chunks contribute air, which makes empty regions elide to an empty mesh.
//!
//! Macro chunks are addressed with [`MacroChunkPos`], whose grid is world-anchored to
//! multiples of the macro block edge. Macro chunks never replace canonical chunks; the
//! near/far handoff is expressed in world block bounds ([`BlockBounds`]) so the runtime can
//! omit far cells already covered by near chunks.
//!
//! The far mesher (`voxy_mesher::build_macro_mesh`) consumes a macro volume, adds outer-edge
//! skirts of [`MACRO_SKIRT_DEPTH`] coarse cells, and returns a regular
//! `ChunkMesh` whose quad origins/extents are coarse macro cells, not blocks. Renderers
//! must scale those quads by the macro chunk's cell size.

use std::sync::Arc;

use voxy_core::{CHUNK_EDGE, CHUNK_VOLUME, ChunkPos, VoxelPos};

use crate::block::BlockStateId;
use crate::chunk::{ChunkData, downsample_dense_2x};
use crate::world::{VoxelView, World};

/// Coarse cells per macro chunk axis (`32`, shared with canonical chunk edge).
pub const MACRO_EDGE: usize = CHUNK_EDGE as usize;
/// Coarse cells per macro chunk (`32^3`, shared with canonical chunk volume).
pub const MACRO_VOLUME: usize = CHUNK_VOLUME;
/// Number of `u64` words in a [`MacroCellMask`] (`32^3 / 64`).
pub const MACRO_MASK_WORDS: usize = MACRO_VOLUME / 64;
/// One bit per coarse macro cell: bit `x + 32 * (z + 32 * y)` is set when that cell was
/// marked for removal by a near/inner cutout. The far mesher uses this to identify real
/// cutout boundaries (as opposed to natural air) for stitching skirts.
pub type MacroCellMask = [u64; MACRO_MASK_WORDS];
/// Smallest supported hierarchical macro LOD (2 blocks per coarse cell).
pub const MIN_MACRO_LOD: u8 = 1;
/// Largest supported hierarchical macro LOD (4 blocks per coarse cell).
pub const MAX_MACRO_LOD: u8 = 2;
/// Default skirt depth in coarse cells hanging below exposed outer boundary tops.
///
/// Two coarse cells cover the largest height mismatch between adjacent LOD levels at
/// `lod = 2` and any T-junction crack along a greedy quad edge at both levels.
pub const MACRO_SKIRT_DEPTH: u8 = 2;

/// Half-open world block bounds (`min` inclusive, `max` exclusive).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BlockBounds {
    pub min: [i64; 3],
    pub max: [i64; 3],
}

impl BlockBounds {
    /// Builds non-empty block bounds.
    #[must_use]
    pub fn new(min: [i64; 3], max: [i64; 3]) -> Option<Self> {
        (0..3)
            .all(|axis| min[axis] < max[axis])
            .then_some(Self { min, max })
    }

    /// Returns true when the block position lies inside the half-open bounds.
    #[must_use]
    pub fn contains(&self, block: [i64; 3]) -> bool {
        (0..3).all(|axis| block[axis] >= self.min[axis] && block[axis] < self.max[axis])
    }

    /// Returns true when both half-open boxes overlap.
    #[must_use]
    pub fn intersects(&self, other: &Self) -> bool {
        (0..3).all(|axis| self.min[axis] < other.max[axis] && other.min[axis] < self.max[axis])
    }

    /// Intersection of two half-open boxes, or `None` when they only touch or are disjoint.
    #[must_use]
    pub fn intersection(&self, other: &Self) -> Option<Self> {
        let min = [0, 1, 2].map(|axis| self.min[axis].max(other.min[axis]));
        let max = [0, 1, 2].map(|axis| self.max[axis].min(other.max[axis]));
        Self::new(min, max)
    }

    /// Smallest half-open box containing both inputs.
    #[must_use]
    pub fn union(&self, other: &Self) -> Self {
        Self {
            min: [0, 1, 2].map(|axis| self.min[axis].min(other.min[axis])),
            max: [0, 1, 2].map(|axis| self.max[axis].max(other.max[axis])),
        }
    }
}

/// World-anchored position of one hierarchical macro chunk.
///
/// `x`, `y`, `z` index the macro grid at `lod`: the covered block region starts at
/// `(x, y, z) * edge(lod)`. Negative coordinates use Euclidean division, matching
/// [`ChunkPos`] indexing.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct MacroChunkPos {
    pub lod: u8,
    pub x: i64,
    pub y: i64,
    pub z: i64,
}

impl MacroChunkPos {
    /// Builds a validated macro chunk position.
    #[must_use]
    pub const fn new(lod: u8, x: i64, y: i64, z: i64) -> Option<Self> {
        if lod < MIN_MACRO_LOD || lod > MAX_MACRO_LOD {
            return None;
        }
        Some(Self { lod, x, y, z })
    }

    /// Canonical chunks covered per axis (`2` at `lod = 1`, `4` at `lod = 2`).
    #[must_use]
    pub const fn chunks_per_axis(self) -> i64 {
        1_i64 << self.lod
    }

    /// World blocks per coarse cell (`2` at `lod = 1`, `4` at `lod = 2`).
    #[must_use]
    pub const fn cell_size(self) -> i64 {
        1_i64 << self.lod
    }

    /// World blocks per macro chunk axis (`64` at `lod = 1`, `128` at `lod = 2`).
    #[must_use]
    pub const fn block_edge(self) -> i64 {
        CHUNK_EDGE << self.lod
    }

    /// Canonical chunk coordinate of the macro chunk's minimum corner.
    #[must_use]
    pub fn chunk_origin(self) -> Option<ChunkPos> {
        let n = self.chunks_per_axis();
        Some(ChunkPos {
            x: self.x.checked_mul(n)?,
            y: self.y.checked_mul(n)?,
            z: self.z.checked_mul(n)?,
        })
    }

    /// World block coordinate of the macro chunk's minimum corner.
    #[must_use]
    pub fn block_origin(self) -> Option<[i64; 3]> {
        let edge = self.block_edge();
        Some([
            self.x.checked_mul(edge)?,
            self.y.checked_mul(edge)?,
            self.z.checked_mul(edge)?,
        ])
    }

    /// Half-open world block bounds covered by this macro chunk.
    #[must_use]
    pub fn block_bounds(self) -> Option<BlockBounds> {
        let origin = self.block_origin()?;
        let edge = self.block_edge();
        let max = [
            origin[0].checked_add(edge)?,
            origin[1].checked_add(edge)?,
            origin[2].checked_add(edge)?,
        ];
        BlockBounds::new(origin, max)
    }

    /// Macro chunk containing a canonical chunk at `lod`.
    #[must_use]
    pub fn from_chunk(lod: u8, chunk: ChunkPos) -> Option<Self> {
        if !(MIN_MACRO_LOD..=MAX_MACRO_LOD).contains(&lod) {
            return None;
        }
        let n = 1_i64 << lod;
        Some(Self {
            lod,
            x: chunk.x.div_euclid(n),
            y: chunk.y.div_euclid(n),
            z: chunk.z.div_euclid(n),
        })
    }

    /// Macro chunk containing a world voxel at `lod`.
    #[must_use]
    pub fn from_voxel(lod: u8, voxel: VoxelPos) -> Option<Self> {
        if !(MIN_MACRO_LOD..=MAX_MACRO_LOD).contains(&lod) {
            return None;
        }
        let edge = CHUNK_EDGE << lod;
        Some(Self {
            lod,
            x: voxel.x.div_euclid(edge),
            y: voxel.y.div_euclid(edge),
            z: voxel.z.div_euclid(edge),
        })
    }

    /// Returns true when the canonical chunk is one of this macro chunk's `8` or `64` sources.
    #[must_use]
    pub fn contains_chunk(self, chunk: ChunkPos) -> bool {
        let Some(origin) = self.chunk_origin() else {
            return false;
        };
        let n = self.chunks_per_axis();
        [chunk.x, chunk.y, chunk.z]
            .into_iter()
            .zip([origin.x, origin.y, origin.z])
            .all(|(value, base)| value >= base && value < base.saturating_add(n))
    }
}

/// Coarse cell storage of one macro chunk (`32^3` `BlockStateId`s, x-fastest).
pub type MacroCells = Box<[BlockStateId; MACRO_VOLUME]>;

/// Allocates an all-air macro volume without a large stack temporary.
#[must_use]
pub fn empty_macro_cells() -> MacroCells {
    vec![BlockStateId::AIR; MACRO_VOLUME]
        .into_boxed_slice()
        .try_into()
        .expect("macro volume size")
}

/// Deterministically samples one macro chunk from canonical chunk data.
///
/// Missing source chunks (`None`) contribute air. Returns `None` for an invalid LOD or a
/// coordinate overflow while computing the covered chunk range.
#[must_use]
pub fn sample_macro_chunk(
    pos: MacroChunkPos,
    mut source: impl FnMut(ChunkPos) -> Option<Arc<ChunkData>>,
) -> Option<MacroCells> {
    if !(MIN_MACRO_LOD..=MAX_MACRO_LOD).contains(&pos.lod) {
        return None;
    }
    let origin = pos.chunk_origin()?;
    let chunks_per_axis = pos.chunks_per_axis();
    let sub = MACRO_EDGE / usize::try_from(chunks_per_axis).ok()?;
    let mut cells = empty_macro_cells();
    for dz in 0..chunks_per_axis {
        for dy in 0..chunks_per_axis {
            for dx in 0..chunks_per_axis {
                let chunk_pos = ChunkPos {
                    x: origin.x.checked_add(dx)?,
                    y: origin.y.checked_add(dy)?,
                    z: origin.z.checked_add(dz)?,
                };
                let Some(data) = source(chunk_pos) else {
                    continue;
                };
                let mip = downsample_chunk_cells(&data, sub);
                let (ox, oy, oz) = (
                    usize::try_from(dx).ok()? * sub,
                    usize::try_from(dy).ok()? * sub,
                    usize::try_from(dz).ok()? * sub,
                );
                for my in 0..sub {
                    for mz in 0..sub {
                        let source_row = sub * (mz + sub * my);
                        let target_row = MACRO_EDGE * ((oz + mz) + MACRO_EDGE * (oy + my)) + ox;
                        cells[target_row..target_row + sub]
                            .copy_from_slice(&mip[source_row..source_row + sub]);
                    }
                }
            }
        }
    }
    Some(cells)
}

/// Downsamples one canonical chunk down to `sub` cells per axis (`16` at `lod = 1`,
/// `8` at `lod = 2`) using the shared 2x majority rule.
fn downsample_chunk_cells(data: &ChunkData, sub: usize) -> Vec<BlockStateId> {
    let mut mip = data.blocks.downsample_2x().to_vec();
    let mut edge = 16_usize;
    while edge > sub {
        mip = downsample_dense_2x(&mip, edge);
        edge /= 2;
    }
    mip
}

/// Samples one macro chunk from the resident chunks of `world`; absent chunks contribute air.
#[must_use]
pub fn downsample_macro_chunk(world: &World, pos: MacroChunkPos) -> Option<MacroCells> {
    sample_macro_chunk(pos, |chunk| {
        world.chunk(chunk).map(|snapshot| snapshot.data)
    })
}

/// Marks every coarse cell whose whole block range lies inside `cutout` in `mask` and
/// returns the number of newly marked cells.
///
/// Callers align `cutout` to the macro cell grid (the near window and inner LOD regions
/// are multiples of 32 blocks, which is divisible by both LOD cell sizes). Cells that
/// straddle the cutout boundary stay unchanged, so a far mesh never loses a partially
/// visible cell.
pub fn mark_macro_cells(
    pos: MacroChunkPos,
    cutout: &BlockBounds,
    mask: &mut MacroCellMask,
) -> usize {
    let Some(origin) = pos.block_origin() else {
        return 0;
    };
    let cell = pos.cell_size();
    let mut marked = 0_usize;
    for y in 0..MACRO_EDGE {
        for z in 0..MACRO_EDGE {
            for x in 0..MACRO_EDGE {
                let block = [
                    origin[0] + x as i64 * cell,
                    origin[1] + y as i64 * cell,
                    origin[2] + z as i64 * cell,
                ];
                if cutout.contains(block)
                    && cutout.contains([
                        block[0] + cell - 1,
                        block[1] + cell - 1,
                        block[2] + cell - 1,
                    ])
                {
                    let index = x + MACRO_EDGE * (z + MACRO_EDGE * y);
                    let word = index / 64;
                    let bit = 1_u64 << (index % 64);
                    if mask[word] & bit == 0 {
                        mask[word] |= bit;
                        marked += 1;
                    }
                }
            }
        }
    }
    marked
}

/// Clears every coarse cell whose bit is set in `mask` and returns the number of non-air
/// cells cleared. Masked cells become air, so they read as open space for face culling
/// and AO and produce a closed far wall at the cutout boundary.
pub fn clear_masked_macro_cells(cells: &mut MacroCells, mask: &MacroCellMask) -> usize {
    let mut cleared = 0_usize;
    for (word_index, &word) in mask.iter().enumerate() {
        let mut bits = word;
        while bits != 0 {
            let bit = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            let index = word_index * 64 + bit;
            if cells[index] != BlockStateId::AIR {
                cells[index] = BlockStateId::AIR;
                cleared += 1;
            }
        }
    }
    cleared
}

/// Marks every cell fully inside `cutout`, clears the marked cells, and returns the number
/// of non-air cells cleared. This is the one-shot form of [`mark_macro_cells`] +
/// [`clear_masked_macro_cells`].
pub fn mask_macro_cells_marked(
    cells: &mut MacroCells,
    pos: MacroChunkPos,
    cutout: &BlockBounds,
) -> usize {
    let mut mask: MacroCellMask = [0; MACRO_MASK_WORDS];
    mark_macro_cells(pos, cutout, &mut mask);
    clear_masked_macro_cells(cells, &mask)
}

/// Clears every coarse cell whose whole block range lies inside `cutout` and returns the
/// number of cleared cells.
pub fn mask_macro_cells(cells: &mut MacroCells, pos: MacroChunkPos, cutout: &BlockBounds) -> usize {
    mask_macro_cells_marked(cells, pos, cutout)
}

/// Returns true when every coarse cell is air.
#[must_use]
pub fn macro_cells_are_empty(cells: &MacroCells) -> bool {
    cells.iter().all(|&block| block == BlockStateId::AIR)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use voxy_core::{WorldEpoch, split_voxel};

    use super::*;
    use crate::block::test_registry;
    use crate::chunk::PalettedBlocks;
    use crate::generator::GeneratedChunk;
    use crate::world::WorldLimits;

    fn stone() -> BlockStateId {
        BlockStateId::from_test(1)
    }

    fn dirt() -> BlockStateId {
        BlockStateId::from_test(2)
    }

    fn chunk_data(blocks: PalettedBlocks) -> Arc<ChunkData> {
        Arc::new(ChunkData {
            blocks,
            block_data: BTreeMap::new(),
        })
    }

    fn dense_chunk(mut fill: impl FnMut(u8, u8, u8) -> BlockStateId) -> Arc<ChunkData> {
        let mut dense = vec![BlockStateId::AIR; CHUNK_VOLUME];
        for y in 0..32_u8 {
            for z in 0..32_u8 {
                for x in 0..32_u8 {
                    dense[usize::from(x) + 32 * (usize::from(z) + 32 * usize::from(y))] =
                        fill(x, y, z);
                }
            }
        }
        chunk_data(PalettedBlocks::from_dense(dense).unwrap())
    }

    #[test]
    fn macro_positions_map_negative_coordinates_and_alignment() {
        let pos = MacroChunkPos::new(1, -1, 0, 2).unwrap();
        assert_eq!(pos.cell_size(), 2);
        assert_eq!(pos.block_edge(), 64);
        assert_eq!(pos.chunks_per_axis(), 2);
        assert_eq!(pos.chunk_origin(), Some(ChunkPos { x: -2, y: 0, z: 4 }));
        assert_eq!(pos.block_origin(), Some([-64, 0, 128]));
        assert_eq!(
            pos.block_bounds(),
            BlockBounds::new([-64, 0, 128], [0, 64, 192])
        );
        assert!(pos.contains_chunk(ChunkPos { x: -2, y: 0, z: 4 }));
        assert!(pos.contains_chunk(ChunkPos { x: -1, y: 1, z: 5 }));
        assert!(!pos.contains_chunk(ChunkPos { x: 0, y: 0, z: 4 }));
        assert_eq!(
            MacroChunkPos::from_chunk(1, ChunkPos { x: -1, y: 0, z: 5 }),
            Some(pos)
        );
        assert_eq!(
            MacroChunkPos::from_voxel(
                1,
                VoxelPos {
                    x: -1,
                    y: 0,
                    z: 128
                }
            ),
            Some(MacroChunkPos {
                lod: 1,
                x: -1,
                y: 0,
                z: 2
            })
        );
        let lod2 = MacroChunkPos::new(2, -2, 0, 1).unwrap();
        assert_eq!(lod2.block_edge(), 128);
        assert_eq!(lod2.chunks_per_axis(), 4);
        assert_eq!(
            MacroChunkPos::from_chunk(2, ChunkPos { x: -5, y: 0, z: 7 }),
            Some(lod2)
        );
        assert_eq!(MacroChunkPos::new(0, 0, 0, 0), None);
        assert_eq!(MacroChunkPos::new(3, 0, 0, 0), None);
        assert_eq!(
            MacroChunkPos::from_chunk(0, ChunkPos { x: 0, y: 0, z: 0 }),
            None
        );
    }

    #[test]
    fn majority_downsample_preserves_thin_and_prefers_non_air() {
        let data = dense_chunk(|x, y, z| {
            if (x, y, z) == (0, 0, 0) {
                stone()
            } else {
                BlockStateId::AIR
            }
        });
        let mip = data.blocks.downsample_2x();
        assert_eq!(mip[0], stone());
        assert_eq!(mip[1], BlockStateId::AIR);

        let tie = dense_chunk(|x, y, z| match (x, y, z) {
            (0, 0, 0) => stone(),
            (1, 0, 0) => dirt(),
            _ => BlockStateId::AIR,
        });
        assert_eq!(tie.blocks.downsample_2x()[0], stone());

        let majority = dense_chunk(|x, y, z| {
            if x < 2 && y < 2 && z == 0 {
                dirt()
            } else if (x, y, z) == (0, 0, 1) {
                stone()
            } else {
                BlockStateId::AIR
            }
        });
        assert_eq!(majority.blocks.downsample_2x()[0], dirt());
    }

    #[test]
    fn lod1_sampling_composes_eight_chunks_deterministically() {
        let mut source = BTreeMap::new();
        source.insert(
            ChunkPos { x: 1, y: 1, z: 1 },
            chunk_data(PalettedBlocks::uniform(stone())),
        );
        source.insert(
            ChunkPos { x: 0, y: 0, z: 0 },
            dense_chunk(|x, y, z| {
                if (x, y, z) == (31, 31, 31) {
                    dirt()
                } else {
                    BlockStateId::AIR
                }
            }),
        );
        let pos = MacroChunkPos::new(1, 0, 0, 0).unwrap();
        let sample = |pos: ChunkPos| source.get(&pos).cloned();
        let cells = sample_macro_chunk(pos, sample).unwrap();
        let index = |x: usize, y: usize, z: usize| x + 32 * (z + 32 * y);
        assert_eq!(cells[index(15, 15, 15)], dirt());
        assert_eq!(cells[index(16, 16, 16)], stone());
        assert_eq!(cells[index(31, 31, 31)], stone());
        assert_eq!(cells[index(0, 0, 0)], BlockStateId::AIR);
        assert_eq!(cells.iter().filter(|&&b| b == stone()).count(), 4096);
        let again = sample_macro_chunk(pos, sample).unwrap();
        assert_eq!(cells, again);
        assert!(!macro_cells_are_empty(&cells));
    }

    #[test]
    fn lod2_sampling_halves_twice_and_uses_four_chunk_offsets() {
        let mut source = BTreeMap::new();
        source.insert(
            ChunkPos { x: 1, y: 0, z: 0 },
            chunk_data(PalettedBlocks::uniform(dirt())),
        );
        source.insert(
            ChunkPos { x: 0, y: 0, z: 0 },
            dense_chunk(|x, y, z| {
                if (x, y, z) == (3, 0, 0) {
                    stone()
                } else {
                    BlockStateId::AIR
                }
            }),
        );
        let pos = MacroChunkPos::new(2, 0, 0, 0).unwrap();
        let cells = sample_macro_chunk(pos, |p| source.get(&p).cloned()).unwrap();
        let index = |x: usize, y: usize, z: usize| x + 32 * (z + 32 * y);
        // Chunk (0,0,0) maps to macro cells 0..8 on each axis; one block at local x=3
        // survives both 2x majority steps, while chunk (1,0,0) maps to macro x 8..16.
        assert_eq!(cells[index(0, 0, 0)], stone());
        assert_eq!(cells[index(8, 0, 0)], dirt());
        assert_eq!(cells[index(15, 7, 7)], dirt());
        assert_eq!(cells[index(16, 0, 0)], BlockStateId::AIR);
        assert_eq!(cells.iter().filter(|&&b| b == dirt()).count(), 512);
    }

    #[test]
    fn sampling_missing_chunks_and_empty_regions_stays_empty() {
        let pos = MacroChunkPos::new(1, 3, 0, -2).unwrap();
        let cells = sample_macro_chunk(pos, |_| None).unwrap();
        assert!(macro_cells_are_empty(&cells));
        assert!(sample_macro_chunk(MacroChunkPos { lod: 0, ..pos }, |_| None).is_none());
    }

    #[test]
    fn masking_clears_only_cells_fully_inside_cutout() {
        let pos = MacroChunkPos::new(1, 0, 0, 0).unwrap();
        let mut cells = sample_macro_chunk(pos, |p| {
            (p == ChunkPos { x: 0, y: 0, z: 0 })
                .then(|| chunk_data(PalettedBlocks::uniform(stone())))
        })
        .unwrap();
        assert_eq!(
            cells.iter().filter(|&&b| b == stone()).count(),
            16 * 16 * 16
        );
        // Mask macro-local block box [0, 32) x [0, 32) x [0, 32): 16 cells per axis.
        let cutout = BlockBounds::new([0, 0, 0], [32, 32, 32]).unwrap();
        let masked = mask_macro_cells(&mut cells, pos, &cutout);
        assert_eq!(masked, 16 * 16 * 16);
        assert!(macro_cells_are_empty(&cells));

        let mut cells =
            sample_macro_chunk(pos, |_| Some(chunk_data(PalettedBlocks::uniform(stone()))))
                .unwrap();
        // A cutout that cuts through cells (unaligned) clears nothing outside the box and
        // leaves cells straddling its boundary intact.
        let cutout = BlockBounds::new([1, 0, 0], [31, 32, 32]).unwrap();
        let masked = mask_macro_cells(&mut cells, pos, &cutout);
        assert_eq!(masked, 14 * 16 * 16);
        // Cell x=0 spans blocks 0..1 and cell x=15 spans 30..31; both straddle the
        // unaligned cutout and stay solid, as do cells outside the cutout.
        assert_eq!(cells[0], stone());
        assert_eq!(cells[15], stone());
        assert_eq!(cells[16], stone());
        assert_eq!(cells[1], BlockStateId::AIR);
    }

    #[test]
    fn world_sampling_matches_chunk_mips() {
        let registry = Arc::new(test_registry());
        let mut world = World::new(
            WorldEpoch::new(1).unwrap(),
            Arc::clone(&registry),
            WorldLimits::default(),
        );
        let data = dense_chunk(|x, y, z| {
            if (x, y, z) == (5, 6, 7) {
                stone()
            } else {
                BlockStateId::AIR
            }
        });
        world
            .insert_generated(GeneratedChunk {
                pos: ChunkPos { x: -1, y: 0, z: 0 },
                data: (*data).clone(),
            })
            .unwrap();
        let pos = MacroChunkPos::from_chunk(1, ChunkPos { x: -1, y: 0, z: 0 }).unwrap();
        let cells = downsample_macro_chunk(&world, pos).unwrap();
        let (_, local) = split_voxel(VoxelPos { x: -27, y: 6, z: 7 });
        assert_eq!(local.x(), 5);
        // chunk x=-1 maps to macro local x 16..32; local (5,6,7) halves to mip (2,3,3).
        let index = |x: usize, y: usize, z: usize| x + 32 * (z + 32 * y);
        assert_eq!(cells[index(18, 3, 3)], stone());
        assert_eq!(cells.iter().filter(|&&b| b == stone()).count(), 1);
    }
}
