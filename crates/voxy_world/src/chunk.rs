use std::collections::BTreeMap;
use std::sync::Arc;

use voxy_core::{CHUNK_VOLUME, ChunkPos, LocalIndex, LocalPos};

use crate::BlockStateId;

/// Largest palette that stays packed; more distinct blocks switch to direct storage.
const MAX_PALETTE: usize = 256;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PalettedBlocks {
    Uniform(BlockStateId),
    Packed {
        bits_per_index: u8,
        palette: Box<[BlockStateId]>,
        words: Box<[u64]>,
    },
    Direct(Box<[BlockStateId]>),
}

impl PalettedBlocks {
    #[must_use]
    pub fn uniform(block: BlockStateId) -> Self {
        Self::Uniform(block)
    }

    /// Chooses a canonical representation for exactly one chunk of cells.
    ///
    /// The packed palette is the sorted set of blocks actually present, so equal cell
    /// contents always produce equal representations.
    ///
    /// # Errors
    ///
    /// Returns [`ChunkError::InvalidCellCount`] unless the input contains `32³` cells.
    pub fn from_dense(dense: Vec<BlockStateId>) -> Result<Self, ChunkError> {
        if dense.len() != CHUNK_VOLUME {
            return Err(ChunkError::InvalidCellCount(dense.len()));
        }
        let Some(palette) = sorted_palette(&dense) else {
            return Ok(Self::Direct(dense.into_boxed_slice()));
        };
        if palette.len() == 1 {
            return Ok(Self::Uniform(dense[0]));
        }
        let bits = bits_for_palette(palette.len());
        let words = pack_dense_with_sorted_palette(&dense, &palette, bits);
        Ok(Self::Packed {
            bits_per_index: bits,
            palette: palette.into_boxed_slice(),
            words: words.into_boxed_slice(),
        })
    }

    /// Constructs a canonical [`PalettedBlocks::Packed`] representation directly from a validated
    /// sorted unique palette (`2..=MAX_PALETTE`) and one palette slot (`< palette.len()`) per cell,
    /// returning `None` if any slot is unused so canonicality matches [`Self::from_dense`].
    #[must_use]
    pub fn from_canonical_palette_slots(palette: Vec<BlockStateId>, slots: &[u16]) -> Option<Self> {
        if slots.len() != CHUNK_VOLUME || palette.len() < 2 || palette.len() > MAX_PALETTE {
            return None;
        }
        if palette.windows(2).any(|pair| pair[0] >= pair[1]) {
            return None;
        }
        let palette_len = palette.len();
        let mut seen = [false; MAX_PALETTE];
        let mut seen_count = 0_usize;
        let bits = bits_for_palette(palette_len);
        let bit_width = u32::from(bits);
        let mut words = Vec::with_capacity(packed_word_count(bits));
        let mut acc = 0_u64;
        let mut acc_bits = 0_u32;
        for &raw_slot in slots {
            let slot = usize::from(raw_slot);
            if slot >= palette_len {
                return None;
            }
            if !seen[slot] {
                seen[slot] = true;
                seen_count += 1;
            }
            let v = u64::from(raw_slot);
            acc |= v << acc_bits;
            acc_bits += bit_width;
            if acc_bits >= 64 {
                words.push(acc);
                acc_bits -= 64;
                acc = if acc_bits == 0 {
                    0
                } else {
                    v >> (bit_width - acc_bits)
                };
            }
        }
        if acc_bits > 0 {
            words.push(acc);
        }
        if seen_count != palette_len {
            return None;
        }
        Some(Self::Packed {
            bits_per_index: bits,
            palette: palette.into_boxed_slice(),
            words: words.into_boxed_slice(),
        })
    }

    #[inline]
    #[must_use]
    pub fn get(&self, index: LocalIndex) -> BlockStateId {
        match self {
            Self::Uniform(block) => *block,
            Self::Packed {
                bits_per_index,
                palette,
                words,
            } => {
                let palette_index = usize::try_from(read_packed(
                    words,
                    usize::from(index.get()),
                    *bits_per_index,
                ))
                .unwrap_or(0);
                palette[palette_index]
            }
            Self::Direct(blocks) => blocks[usize::from(index.get())],
        }
    }

    /// Reads a contiguous X-row (`x in 0..32`) at `(y, z)` into `out` without 32 separate match dispatches.
    #[inline]
    pub fn get_row_x(&self, y: u8, z: u8, out: &mut [BlockStateId; 32]) {
        assert!(y < 32 && z < 32);
        let row_start = 32 * (usize::from(z) + 32 * usize::from(y));
        match self {
            Self::Uniform(block) => out.fill(*block),
            Self::Direct(blocks) => {
                out.copy_from_slice(&blocks[row_start..row_start + 32]);
            }
            Self::Packed {
                bits_per_index,
                palette,
                words,
            } => {
                let bits = *bits_per_index;
                for (dx, slot) in out.iter_mut().enumerate() {
                    let palette_index =
                        usize::try_from(read_packed(words, row_start + dx, bits)).unwrap_or(0);
                    *slot = palette[palette_index];
                }
            }
        }
    }

    #[must_use]
    pub fn to_dense(&self) -> Vec<BlockStateId> {
        match self {
            Self::Uniform(block) => vec![*block; CHUNK_VOLUME],
            Self::Direct(blocks) => blocks.to_vec(),
            Self::Packed {
                bits_per_index,
                palette,
                words,
            } => {
                let mut dense = Vec::with_capacity(CHUNK_VOLUME);
                for_each_packed(words, *bits_per_index, |slot| dense.push(palette[slot]));
                dense
            }
        }
    }

    /// Expands the chunk into its distinct blocks plus one palette index per cell.
    ///
    /// Consumers that classify blocks per distinct block (meshing, lighting) index a
    /// table built from the returned palette instead of resolving every cell. Packed and
    /// uniform chunks expand in one pass; direct chunks derive the sorted palette first.
    #[must_use]
    pub fn palette_indices(&self) -> (Vec<BlockStateId>, Vec<u16>) {
        let mut palette = Vec::new();
        let mut slots = Vec::new();
        self.palette_indices_into(&mut palette, &mut slots);
        (palette, slots)
    }

    /// [`Self::palette_indices`] into caller-owned buffers, which are cleared first.
    /// Reusing the buffers avoids a 64 KiB allocation per chunk on the meshing and
    /// lighting paths.
    pub fn palette_indices_into(&self, palette: &mut Vec<BlockStateId>, slots: &mut Vec<u16>) {
        palette.clear();
        slots.clear();
        match self {
            Self::Uniform(block) => {
                palette.push(*block);
                slots.resize(CHUNK_VOLUME, 0);
            }
            Self::Packed {
                bits_per_index,
                palette: packed,
                words,
            } => {
                palette.extend_from_slice(packed);
                unpack_indices_into(words, *bits_per_index, slots);
            }
            Self::Direct(blocks) => {
                palette.extend_from_slice(blocks);
                palette.sort_unstable();
                palette.dedup();
                slots.extend(blocks.iter().map(|block| {
                    palette
                        .binary_search(block)
                        .map_or(0, |slot| u16::try_from(slot).unwrap_or(0))
                }));
            }
        }
    }

    /// Returns a repacked copy with the supplied cells replaced.
    ///
    /// Later updates to the same cell win. The result is the canonical representation
    /// of the updated cells, exactly as [`Self::from_dense`] would choose it.
    ///
    /// # Errors
    ///
    /// Propagates an internal cell-count invariant failure.
    pub fn with_updates(&self, updates: &[(LocalIndex, BlockStateId)]) -> Result<Self, ChunkError> {
        if let Some(packed) = self.with_updates_in_palette(updates) {
            return Ok(packed);
        }
        let mut dense = self.to_dense();
        for &(index, block) in updates {
            dense[usize::from(index.get())] = block;
        }
        Self::from_dense(dense)
    }

    /// Rewrites packed indices in place when every update stays inside the current
    /// palette and no palette entry disappears, so the canonical palette is unchanged.
    fn with_updates_in_palette(&self, updates: &[(LocalIndex, BlockStateId)]) -> Option<Self> {
        let Self::Packed {
            bits_per_index,
            palette,
            words,
        } = self
        else {
            return None;
        };
        let bits = *bits_per_index;
        let mut resolved = Vec::with_capacity(updates.len());
        for &(index, block) in updates {
            let slot = palette.binary_search(&block).ok()?;
            resolved.push((usize::from(index.get()), slot));
        }
        let mut words = words.clone();
        let mut overwritten = [false; MAX_PALETTE];
        for &(cell, slot) in &resolved {
            let previous = usize::try_from(read_packed(&words, cell, bits)).ok()?;
            overwritten[previous] = true;
            set_packed(&mut words, cell, bits, slot_value(slot));
        }
        // Only the final value of each updated cell is guaranteed present; every other
        // overwritten slot must still occur somewhere in the untouched cells.
        for &(cell, _) in &resolved {
            let kept = usize::try_from(read_packed(&words, cell, bits)).ok()?;
            overwritten[kept] = false;
        }
        let mut missing = overwritten[..palette.len()]
            .iter()
            .filter(|flag| **flag)
            .count();
        if missing > 0 {
            scan_packed(&words, bits, |slot| {
                if overwritten[slot] {
                    overwritten[slot] = false;
                    missing -= 1;
                }
                missing > 0
            });
            if missing > 0 {
                return None;
            }
        }
        Some(Self::Packed {
            bits_per_index: bits,
            palette: palette.clone(),
            words,
        })
    }

    #[must_use]
    pub fn encoded_bytes(&self) -> usize {
        match self {
            Self::Uniform(_) => size_of::<BlockStateId>(),
            Self::Packed { palette, words, .. } => {
                size_of::<BlockStateId>() * palette.len() + size_of::<u64>() * words.len()
            }
            Self::Direct(blocks) => size_of::<BlockStateId>() * blocks.len(),
        }
    }

    /// Visits matching cells in ascending local-index order.
    pub fn visit_matching(&self, blocks: &[BlockStateId], mut visit: impl FnMut(LocalIndex)) {
        match self {
            Self::Uniform(block) => {
                if blocks.contains(block) {
                    LocalIndex::all().for_each(visit);
                }
            }
            Self::Packed {
                bits_per_index,
                palette,
                words,
            } => {
                let mut matching = [false; MAX_PALETTE];
                let mut found = false;
                for (slot, block) in palette.iter().enumerate() {
                    matching[slot] = blocks.contains(block);
                    found |= matching[slot];
                }
                if found {
                    let mut indices = LocalIndex::all();
                    for_each_packed(words, *bits_per_index, |slot| {
                        let index = indices.next().expect("packed cell count");
                        if matching[slot] {
                            visit(index);
                        }
                    });
                }
            }
            Self::Direct(cells) => {
                for (index, block) in LocalIndex::all().zip(cells.iter()) {
                    if blocks.contains(block) {
                        visit(index);
                    }
                }
            }
        }
    }

    /// Counts occurrences of `block` across all `32³` cells without allocating a dense copy.
    #[must_use]
    pub fn count_block(&self, block: BlockStateId) -> usize {
        match self {
            Self::Uniform(present) => {
                if *present == block {
                    CHUNK_VOLUME
                } else {
                    0
                }
            }
            Self::Packed {
                bits_per_index,
                palette,
                words,
            } => {
                let Ok(target_slot) = palette.binary_search(&block) else {
                    return 0;
                };
                let mut count = 0_usize;
                for_each_packed(words, *bits_per_index, |slot| {
                    if slot == target_slot {
                        count += 1;
                    }
                });
                count
            }
            Self::Direct(blocks) => blocks.iter().filter(|&&b| b == block).count(),
        }
    }

    /// Fills the inclusive sub-box `min..=max` with `block`, returning the canonical repacked representation.
    ///
    /// # Errors
    ///
    /// Propagates any internal cell-count invariant failure.
    pub fn fill_box(
        &self,
        min: LocalPos,
        max: LocalPos,
        block: BlockStateId,
    ) -> Result<Self, ChunkError> {
        if min.x() > max.x() || min.y() > max.y() || min.z() > max.z() {
            return Ok(self.clone());
        }
        if min.x() == 0
            && min.y() == 0
            && min.z() == 0
            && max.x() == 31
            && max.y() == 31
            && max.z() == 31
        {
            return Ok(Self::Uniform(block));
        }
        if let Self::Uniform(existing) = self
            && *existing == block
        {
            return Ok(self.clone());
        }
        let mut dense = self.to_dense();
        for y in min.y()..=max.y() {
            for z in min.z()..=max.z() {
                let row_start = 32 * (usize::from(z) + 32 * usize::from(y));
                let start = row_start + usize::from(min.x());
                let end = row_start + usize::from(max.x()) + 1;
                dense[start..end].fill(block);
            }
        }
        Self::from_dense(dense)
    }

    /// Downsamples the $32^3$ chunk into a $16^3$ (`4096`-cell) LOD mip volume using majority
    /// voting over each $2 \times 2 \times 2$ cell octant (preferring non-air blocks so thin
    /// silhouettes are preserved at distance).
    #[must_use]
    pub fn downsample_2x(&self) -> Box<[BlockStateId; 4096]> {
        if let Self::Uniform(block) = self {
            return Box::new([*block; 4096]);
        }
        let dense = self.to_dense();
        let mut mip = Box::new([BlockStateId::AIR; 4096]);
        for my in 0_usize..16 {
            for mz in 0_usize..16 {
                for mx in 0_usize..16 {
                    let mut samples = [BlockStateId::AIR; 8];
                    let mut k = 0_usize;
                    for dy in 0_usize..2 {
                        let y = my * 2 + dy;
                        for dz in 0_usize..2 {
                            let z = mz * 2 + dz;
                            let base = 32 * (z + 32 * y) + mx * 2;
                            samples[k] = dense[base];
                            samples[k + 1] = dense[base + 1];
                            k += 2;
                        }
                    }
                    let mut best = BlockStateId::AIR;
                    let mut best_count = 0_u8;
                    for &candidate in &samples {
                        if candidate == BlockStateId::AIR {
                            continue;
                        }
                        let mut count = 0_u8;
                        for &other in &samples {
                            if other == candidate {
                                count += 1;
                            }
                        }
                        if count > best_count {
                            best_count = count;
                            best = candidate;
                        }
                    }
                    mip[mx + 16 * (mz + 16 * my)] = best;
                }
            }
        }
        mip
    }

    /// Computes a hierarchical 2-level sparse octree occupancy mask (`SparseChunkOctreeMask`)
    /// indicating which $16^3$ octants (8 bits) and $8^3$ sub-octants (64 bits) contain at least
    /// one non-air voxel.
    #[must_use]
    pub fn sparse_octree_mask(&self) -> SparseChunkOctreeMask {
        match self {
            Self::Uniform(block) => {
                if *block == BlockStateId::AIR {
                    SparseChunkOctreeMask {
                        octants_16: 0,
                        sub_octants_8: 0,
                    }
                } else {
                    SparseChunkOctreeMask {
                        octants_16: u8::MAX,
                        sub_octants_8: u64::MAX,
                    }
                }
            }
            Self::Packed { palette, .. } if palette.first().copied() != Some(BlockStateId::AIR) => {
                // `BlockStateId::AIR` is 0 and palettes are sorted; if the first entry is non-air,
                // the chunk contains zero air cells.
                SparseChunkOctreeMask {
                    octants_16: u8::MAX,
                    sub_octants_8: u64::MAX,
                }
            }
            _ => {
                let dense = self.to_dense();
                let mut octants_16 = 0_u8;
                let mut sub_octants_8 = 0_u64;
                for sy in 0_usize..4 {
                    for sz in 0_usize..4 {
                        for sx in 0_usize..4 {
                            let sub_bit = sx + 4 * (sz + 4 * sy);
                            let mut occupied = false;
                            'cell: for dy in 0_usize..8 {
                                let y = sy * 8 + dy;
                                for dz in 0_usize..8 {
                                    let z = sz * 8 + dz;
                                    let base = 32 * (z + 32 * y) + sx * 8;
                                    for &b in &dense[base..base + 8] {
                                        if b != BlockStateId::AIR {
                                            occupied = true;
                                            break 'cell;
                                        }
                                    }
                                }
                            }
                            if occupied {
                                sub_octants_8 |= 1_u64 << sub_bit;
                                let oct_bit = (sx >> 1) + 2 * ((sz >> 1) + 2 * (sy >> 1));
                                octants_16 |= 1_u8 << oct_bit;
                            }
                        }
                    }
                }
                SparseChunkOctreeMask {
                    octants_16,
                    sub_octants_8,
                }
            }
        }
    }

    /// Validates structural invariants of `PalettedBlocks` so untrusted/hand-constructed
    /// variants cannot panic out-of-bounds during indexing or meshing.
    #[must_use]
    pub fn is_structurally_valid(&self) -> bool {
        match self {
            Self::Uniform(_) => true,
            Self::Direct(blocks) => blocks.len() == CHUNK_VOLUME,
            Self::Packed {
                bits_per_index,
                palette,
                words,
            } => {
                let bits = *bits_per_index;
                if !(1..=8).contains(&bits)
                    || palette.is_empty()
                    || palette.len() > MAX_PALETTE
                    || words.len() != packed_word_count(bits)
                {
                    return false;
                }
                let palette_len = palette.len();
                let mut ok = true;
                for_each_packed(words, bits, |slot| {
                    if slot >= palette_len {
                        ok = false;
                    }
                });
                ok
            }
        }
    }

    /// Returns the highest local `y` coordinate (`0..32`) containing a non-air voxel
    /// in the `(x, z)` column, or `None` if the column is entirely air or out of bounds.
    #[must_use]
    pub fn column_top_solid_y(&self, x: u8, z: u8) -> Option<u8> {
        if x >= 32 || z >= 32 {
            return None;
        }
        if let Self::Uniform(block) = self {
            return (*block != BlockStateId::AIR).then_some(31);
        }
        for y in (0..32_u8).rev() {
            let pos = LocalPos::new(x, y, z).ok()?;
            if self.get(pos.index()) != BlockStateId::AIR {
                return Some(y);
            }
        }
        None
    }
}

/// Two-level hierarchical occupancy bitmask for a $32^3$ chunk (`8` $16^3$ octants and
/// `64` $8^3$ sub-octants).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SparseChunkOctreeMask {
    pub octants_16: u8,
    pub sub_octants_8: u64,
}

impl SparseChunkOctreeMask {
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.octants_16 == 0 && self.sub_octants_8 == 0
    }
}

/// Sorted distinct blocks of a chunk, or `None` once more than [`MAX_PALETTE`] occur.
fn sorted_palette(dense: &[BlockStateId]) -> Option<Vec<BlockStateId>> {
    let mut palette: Vec<BlockStateId> = Vec::with_capacity(16);
    let mut previous = None;
    for &block in dense {
        if previous == Some(block) {
            continue;
        }
        previous = Some(block);
        if let Err(slot) = palette.binary_search(&block) {
            if palette.len() == MAX_PALETTE {
                return None;
            }
            palette.insert(slot, block);
        }
    }
    Some(palette)
}

fn palette_slot(palette: &[BlockStateId], block: BlockStateId) -> u64 {
    palette.binary_search(&block).map_or(0, slot_value)
}

fn slot_value(slot: usize) -> u64 {
    u64::try_from(slot).unwrap_or(0)
}

fn bits_for_palette(len: usize) -> u8 {
    u8::try_from((usize::BITS - (len - 1).leading_zeros()).max(1)).unwrap_or(8)
}

fn packed_word_count(bits: u8) -> usize {
    (CHUNK_VOLUME * usize::from(bits)).div_ceil(64)
}

fn pack_dense_with_sorted_palette(
    dense: &[BlockStateId],
    palette: &[BlockStateId],
    bits: u8,
) -> Vec<u64> {
    let bit_width = u32::from(bits);
    let mut words = Vec::with_capacity(packed_word_count(bits));
    let mut cached = (dense[0], palette_slot(palette, dense[0]));
    let mut acc = 0_u64;
    let mut acc_bits = 0_u32;
    for &block in dense {
        if block != cached.0 {
            cached = (block, palette_slot(palette, block));
        }
        let v = cached.1;
        acc |= v << acc_bits;
        acc_bits += bit_width;
        if acc_bits >= 64 {
            words.push(acc);
            acc_bits -= 64;
            acc = if acc_bits == 0 {
                0
            } else {
                v >> (bit_width - acc_bits)
            };
        }
    }
    if acc_bits > 0 {
        words.push(acc);
    }
    words
}

/// Visits every cell's palette slot in index order with one bounds check per word.
fn for_each_packed(words: &[u64], bits: u8, mut visit: impl FnMut(usize)) {
    scan_packed(words, bits, |slot| {
        visit(slot);
        true
    });
}

/// Expands every packed palette slot into one `u16` per block, in index order.
///
/// Palette slots never exceed `CHUNK_VOLUME`, so they fit `u16`. Each width gets a group
/// of cells that spans at most one 64-bit window, so the shift of every cell in a group is
/// a compile-time constant and the group unrolls into straight-line code.
fn unpack_indices_into(words: &[u64], bits: u8, indices: &mut Vec<u16>) {
    indices.resize(CHUNK_VOLUME, 0);
    match bits {
        0 => {}
        1 => unpack_groups::<1, 64>(words, indices),
        2 => unpack_groups::<2, 32>(words, indices),
        3 => unpack_groups::<3, 16>(words, indices),
        4 => unpack_groups::<4, 16>(words, indices),
        5 => unpack_groups::<5, 8>(words, indices),
        6 => unpack_groups::<6, 8>(words, indices),
        7 => unpack_groups::<7, 8>(words, indices),
        8 => unpack_groups::<8, 8>(words, indices),
        _ => unpack_wide(words, usize::from(bits), indices),
    }
}

/// Expands `GROUP` cells per 64-bit window for a width of `W` bits per cell.
fn unpack_groups<const W: usize, const GROUP: usize>(words: &[u64], indices: &mut [u16]) {
    let mask = (1_u64 << W) - 1;
    for (group, out) in indices.chunks_exact_mut(GROUP).enumerate() {
        let bit = group * GROUP * W;
        let word = bit >> 6;
        let offset = bit & 63;
        let mut window = words[word] >> offset;
        if offset + GROUP * W > 64 {
            window |= words.get(word + 1).copied().unwrap_or(0) << (64 - offset);
        }
        for (slot, cell) in out.iter_mut().enumerate() {
            *cell = ((window >> (slot * W)) & mask) as u16;
        }
    }
}

/// Fallback for widths no group table covers; reads one cell at a time.
fn unpack_wide(words: &[u64], width: usize, indices: &mut [u16]) {
    let mask = (1_u64 << width) - 1;
    for (index, cell) in indices.iter_mut().enumerate() {
        let bit = index * width;
        let word = bit >> 6;
        let offset = bit & 63;
        let mut window = words[word] >> offset;
        if offset + width > 64 {
            window |= words.get(word + 1).copied().unwrap_or(0) << (64 - offset);
        }
        *cell = (window & mask) as u16;
    }
}

/// Visits palette slots in index order until the visitor returns `false`.
fn scan_packed(words: &[u64], bits: u8, mut visit: impl FnMut(usize) -> bool) {
    let bits = usize::from(bits);
    let mask = (1_u64 << bits) - 1;
    let mut word = 0;
    let mut shift = 0;
    let mut current = words.first().copied().unwrap_or(0);
    for _ in 0..CHUNK_VOLUME {
        let mut value = current >> shift;
        if shift + bits > 64 {
            value |= words[word + 1] << (64 - shift);
        }
        if !visit(usize::try_from(value & mask).unwrap_or(0)) {
            return;
        }
        shift += bits;
        if shift >= 64 {
            shift -= 64;
            word += 1;
            current = words.get(word).copied().unwrap_or(0);
        }
    }
}

#[inline]
fn set_packed(words: &mut [u64], index: usize, bits: u8, value: u64) {
    let bit = index * usize::from(bits);
    let word = bit / 64;
    let shift = bit % 64;
    let mask = (1_u64 << bits) - 1;
    words[word] = (words[word] & !(mask << shift)) | (value << shift);
    if shift + usize::from(bits) > 64 {
        let spill = 64 - shift;
        words[word + 1] = (words[word + 1] & !(mask >> spill)) | (value >> spill);
    }
}

#[inline]
fn read_packed(words: &[u64], index: usize, bits: u8) -> u64 {
    let bit = index * usize::from(bits);
    let word = bit / 64;
    let shift = bit % 64;
    let mask = (1_u64 << bits) - 1;
    let mut value = words[word] >> shift;
    if shift + usize::from(bits) > 64 {
        value |= words[word + 1] << (64 - shift);
    }
    value & mask
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChunkData {
    pub blocks: PalettedBlocks,
    pub block_data: BTreeMap<LocalIndex, Arc<[u8]>>,
}

impl ChunkData {
    /// Bytes of block storage and attached block-data payloads.
    ///
    /// This is a logical payload charge, excluding allocator, map-node and `Arc`
    /// overhead. Shared payloads are charged per entry, so summing snapshots does
    /// not deduplicate shared allocations. Returns `None` on size overflow.
    #[must_use]
    pub fn payload_bytes(&self) -> Option<usize> {
        self.block_data
            .values()
            .try_fold(self.blocks.encoded_bytes(), |bytes, value| {
                bytes.checked_add(value.len())
            })
    }

    #[must_use]
    pub fn uniform(block: BlockStateId) -> Self {
        Self {
            blocks: PalettedBlocks::uniform(block),
            block_data: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub struct ChunkRevision(u64);

impl ChunkRevision {
    #[must_use]
    pub const fn from_raw(value: u64) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }

    #[must_use]
    pub const fn checked_next(self) -> Option<Self> {
        match self.0.checked_add(1) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ChunkSnapshot {
    pub pos: ChunkPos,
    pub revision: ChunkRevision,
    pub data: Arc<ChunkData>,
}

#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("invalid chunk: {self:?}")]
pub enum ChunkError {
    InvalidCellCount(usize),
}

/// Computes the zero-order Shannon entropy $H = -\sum p_i \log_2(p_i)$ in bits per voxel
/// from palette occurrence counts and total cell count.
#[must_use]
pub fn chunk_shannon_entropy_bits_per_voxel(palette_counts: &[u32], total_voxels: u32) -> f32 {
    if total_voxels == 0 || palette_counts.is_empty() {
        return 0.0;
    }
    let total = total_voxels as f32;
    let mut entropy = 0.0_f32;
    for &count in palette_counts {
        if count > 0 {
            let p = (count as f32 / total).clamp(0.0, 1.0);
            if p > 0.0 {
                entropy -= p * p.log2();
            }
        }
    }
    entropy.max(0.0)
}

/// Selects the cache-aligned packed palette bit width (`0, 1, 2, 4, 8, 16`) capable of addressing
/// `unique_states` distinct block states.
#[inline]
#[must_use]
pub const fn optimal_palette_bit_width(unique_states: usize) -> u8 {
    if unique_states <= 1 {
        0
    } else if unique_states <= 2 {
        1
    } else if unique_states <= 4 {
        2
    } else if unique_states <= 16 {
        4
    } else if unique_states <= 256 {
        8
    } else {
        16
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn id(value: u32) -> BlockStateId {
        BlockStateId::from_test(value)
    }

    #[test]
    fn representations_match_dense_oracle() {
        for unique in [1, 2, 3, 16, 17, 255, 256, 257] {
            let dense: Vec<_> = (0..CHUNK_VOLUME)
                .map(|index| id(u32::try_from(index % unique).unwrap()))
                .collect();
            let blocks = PalettedBlocks::from_dense(dense.clone()).unwrap();
            assert_eq!(blocks.to_dense(), dense);
            match unique {
                1 => assert!(matches!(blocks, PalettedBlocks::Uniform(_))),
                2..=256 => assert!(matches!(blocks, PalettedBlocks::Packed { .. })),
                _ => assert!(matches!(blocks, PalettedBlocks::Direct(_))),
            }
        }
    }

    #[test]
    fn updates_repack_and_can_collapse_to_uniform() {
        let original = PalettedBlocks::uniform(id(1));
        let changed = original
            .with_updates(&[(LocalIndex::new(31).unwrap(), id(2))])
            .unwrap();
        assert!(matches!(changed, PalettedBlocks::Packed { .. }));
        let restored = changed
            .with_updates(&[(LocalIndex::new(31).unwrap(), id(1))])
            .unwrap();
        assert_eq!(restored, PalettedBlocks::Uniform(id(1)));
    }

    #[test]
    fn payload_charge_includes_metadata_for_each_representation() {
        for unique in [1, 3, 257] {
            let dense = (0..CHUNK_VOLUME)
                .map(|index| id(u32::try_from(index % unique).unwrap()))
                .collect();
            let blocks = PalettedBlocks::from_dense(dense).unwrap();
            let block_bytes = match unique {
                1 => 4,
                3 => 3 * 4 + CHUNK_VOLUME * 2 / 8,
                _ => CHUNK_VOLUME * 4,
            };
            let shared: Arc<[u8]> = Arc::from([1_u8, 2, 3, 4, 5]);
            let chunk = ChunkData {
                blocks,
                block_data: BTreeMap::from([
                    (LocalIndex::new(0).unwrap(), Arc::clone(&shared)),
                    (LocalIndex::new(1).unwrap(), shared),
                    (LocalIndex::new(2).unwrap(), Arc::from([])),
                ]),
            };
            assert_eq!(chunk.payload_bytes(), Some(block_bytes + 10));
        }
    }

    /// Deterministic generator so the oracle comparison is reproducible.
    struct Lcg(u64);

    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            self.0 >> 33
        }

        fn below(&mut self, bound: usize) -> usize {
            usize::try_from(self.next()).unwrap() % bound
        }
    }

    fn apply_dense(
        blocks: &PalettedBlocks,
        updates: &[(LocalIndex, BlockStateId)],
    ) -> PalettedBlocks {
        let mut dense = blocks.to_dense();
        for &(index, block) in updates {
            dense[usize::from(index.get())] = block;
        }
        PalettedBlocks::from_dense(dense).unwrap()
    }

    fn assert_canonical(blocks: &PalettedBlocks) {
        if let PalettedBlocks::Packed {
            bits_per_index,
            palette,
            words,
        } = blocks
        {
            assert!(palette.windows(2).all(|pair| pair[0] < pair[1]));
            let present: BTreeSet<_> = blocks.to_dense().into_iter().collect();
            assert_eq!(present.into_iter().collect::<Vec<_>>(), palette.to_vec());
            assert_eq!(*bits_per_index, bits_for_palette(palette.len()));
            assert_eq!(words.len(), packed_word_count(*bits_per_index));
        }
    }

    fn local(cell: usize) -> LocalIndex {
        LocalIndex::new(u16::try_from(cell).unwrap()).unwrap()
    }

    #[test]
    fn from_dense_matches_sorted_unique_palette_for_random_cells() {
        let mut random = Lcg(7);
        for unique in [2, 3, 5, 7, 16, 100, 256, 300] {
            let dense: Vec<_> = (0..CHUNK_VOLUME)
                .map(|_| id(u32::try_from(random.below(unique)).unwrap()))
                .collect();
            let blocks = PalettedBlocks::from_dense(dense.clone()).unwrap();
            assert_eq!(blocks.to_dense(), dense);
            assert_canonical(&blocks);
            for cell in [0, 1, 63, 64, 1000, CHUNK_VOLUME - 1] {
                assert_eq!(blocks.get(local(cell)), dense[cell]);
            }
        }
    }

    #[test]
    fn in_palette_updates_match_dense_oracle() {
        let mut random = Lcg(11);
        for unique in [2, 3, 4, 7, 8, 9, 31, 33, 255, 256] {
            let dense: Vec<_> = (0..CHUNK_VOLUME)
                .map(|cell| id(u32::try_from(cell % unique).unwrap()))
                .collect();
            let blocks = PalettedBlocks::from_dense(dense).unwrap();
            for round in 0..8 {
                let count = 1 + random.below(64) * round;
                let updates: Vec<_> = (0..count)
                    .map(|_| {
                        let block = id(u32::try_from(random.below(unique + 1)).unwrap());
                        (local(random.below(CHUNK_VOLUME)), block)
                    })
                    .collect();
                let fast = blocks.with_updates(&updates).unwrap();
                assert_eq!(fast, apply_dense(&blocks, &updates));
                assert_canonical(&fast);
            }
        }
    }

    #[test]
    fn removing_last_occurrence_shrinks_palette() {
        let mut dense = vec![id(1); CHUNK_VOLUME];
        dense[5] = id(2);
        dense[6] = id(3);
        let blocks = PalettedBlocks::from_dense(dense).unwrap();
        let overwrite = [(local(6), id(1))];
        let shrunk = blocks.with_updates(&overwrite).unwrap();
        match &shrunk {
            PalettedBlocks::Packed { palette, .. } => {
                assert_eq!(palette.to_vec(), vec![id(1), id(2)]);
            }
            other => panic!("expected packed, got {other:?}"),
        }
        assert_eq!(shrunk, apply_dense(&blocks, &overwrite));
        let moved = blocks
            .with_updates(&[(local(6), id(1)), (local(7), id(3))])
            .unwrap();
        assert_eq!(
            moved,
            blocks
                .with_updates(&[(local(7), id(3)), (local(6), id(1))])
                .unwrap()
        );
        assert_canonical(&moved);
    }

    #[test]
    fn duplicate_updates_apply_in_order() {
        let dense: Vec<_> = (0..CHUNK_VOLUME)
            .map(|cell| id(u32::try_from(cell % 3).unwrap()))
            .collect();
        let blocks = PalettedBlocks::from_dense(dense).unwrap();
        let cell = local(4_000);
        let updates = [(cell, id(2)), (cell, id(0)), (cell, id(1))];
        let result = blocks.with_updates(&updates).unwrap();
        assert_eq!(result.get(cell), id(1));
        assert_eq!(result, apply_dense(&blocks, &updates));
    }

    #[test]
    fn transient_duplicate_write_does_not_keep_a_vanished_palette_entry() {
        // Block 2 occurs only at cell 1; cell 2 is briefly written with 2 and then
        // overwritten, so the final palette must drop block 2.
        let mut dense = vec![id(1); CHUNK_VOLUME];
        dense[1] = id(2);
        dense[2] = id(1);
        dense[3] = id(3);
        let blocks = PalettedBlocks::from_dense(dense).unwrap();
        let updates = [(local(2), id(2)), (local(2), id(3)), (local(1), id(1))];
        let result = blocks.with_updates(&updates).unwrap();
        match &result {
            PalettedBlocks::Packed { palette, .. } => {
                assert_eq!(palette.to_vec(), vec![id(1), id(3)]);
            }
            other => panic!("expected packed, got {other:?}"),
        }
        assert_eq!(result, apply_dense(&blocks, &updates));
        assert_canonical(&result);
    }

    #[test]
    fn straddling_fields_round_trip_through_set_packed() {
        for bits in 1..=8_u8 {
            let mut words = vec![0_u64; packed_word_count(bits)];
            let mask = (1_u64 << bits) - 1;
            let value = |cell: usize, factor: u64| (u64::try_from(cell).unwrap() * factor) & mask;
            for cell in 0..CHUNK_VOLUME {
                set_packed(&mut words, cell, bits, value(cell, 7));
            }
            for cell in 0..CHUNK_VOLUME {
                assert_eq!(read_packed(&words, cell, bits), value(cell, 7));
            }
            for cell in (0..CHUNK_VOLUME).step_by(13) {
                set_packed(&mut words, cell, bits, value(cell, 3));
            }
            let mut visited = Vec::with_capacity(CHUNK_VOLUME);
            for_each_packed(&words, bits, |slot| visited.push(slot_value(slot)));
            for (cell, seen) in visited.iter().enumerate() {
                let expected = if cell % 13 == 0 {
                    value(cell, 3)
                } else {
                    value(cell, 7)
                };
                assert_eq!(
                    read_packed(&words, cell, bits),
                    expected,
                    "bits {bits} cell {cell}"
                );
                assert_eq!(*seen, expected, "bits {bits} cell {cell}");
            }
        }
    }

    #[test]
    fn matching_cells_preserve_dense_order_for_every_encoding() {
        for states in [1, 5, 257] {
            let dense = (0..CHUNK_VOLUME)
                .map(|index| id((index % states) as u32))
                .collect::<Vec<_>>();
            let blocks = PalettedBlocks::from_dense(dense.clone()).unwrap();
            let targets = [id(0), id(3), id(256)];
            let expected = LocalIndex::all()
                .zip(dense.iter())
                .filter_map(|(index, block)| targets.contains(block).then_some(index))
                .collect::<Vec<_>>();
            let mut actual = Vec::new();
            blocks.visit_matching(&targets, |index| actual.push(index));
            assert_eq!(actual, expected);
            blocks.visit_matching(&[id(300)], |_| panic!("absent block matched"));
        }
    }

    #[test]
    fn fill_box_and_count_block_match_dense_reference() {
        let base = PalettedBlocks::uniform(id(0));
        let min = LocalPos::new(4, 2, 8).unwrap();
        let max = LocalPos::new(11, 5, 15).unwrap();
        let filled = base.fill_box(min, max, id(7)).unwrap();
        assert_canonical(&filled);
        let expected_box = (8 * 4 * 8) as usize;
        assert_eq!(filled.count_block(id(7)), expected_box);
        assert_eq!(filled.count_block(id(0)), CHUNK_VOLUME - expected_box);
        assert_eq!(filled.count_block(id(99)), 0);

        let full = filled
            .fill_box(
                LocalPos::new(0, 0, 0).unwrap(),
                LocalPos::new(31, 31, 31).unwrap(),
                id(3),
            )
            .unwrap();
        assert_eq!(full, PalettedBlocks::Uniform(id(3)));
        assert_eq!(full.count_block(id(3)), CHUNK_VOLUME);

        let mip = filled.downsample_2x();
        assert_eq!(mip[2 + 16 * (4 + 16)], id(7));
        assert_eq!(mip[0], id(0));

        let mask = filled.sparse_octree_mask();
        assert!(!mask.is_empty());
        assert_eq!(mask.octants_16 & 1, 1);
        assert!(base.sparse_octree_mask().is_empty());
        assert_eq!(filled.column_top_solid_y(4, 8), Some(5));
        assert_eq!(filled.column_top_solid_y(0, 0), None);

        assert!((chunk_shannon_entropy_bits_per_voxel(&[32_768], 32_768) - 0.0).abs() < 1e-6);
        assert!(
            (chunk_shannon_entropy_bits_per_voxel(&[16_384, 16_384], 32_768) - 1.0).abs() < 1e-5
        );
        assert_eq!(optimal_palette_bit_width(1), 0);
        assert_eq!(optimal_palette_bit_width(2), 1);
        assert_eq!(optimal_palette_bit_width(17), 8);
        assert_eq!(optimal_palette_bit_width(300), 16);
    }
}
