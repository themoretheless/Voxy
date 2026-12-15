use voxy_core::{LocalIndex, PADDED_EDGE, PADDED_VOLUME};
use voxy_world::{BlockRegistry, BlockStateId, ChunkSnapshot, Occlusion, PalettedBlocks};

use crate::types::{EDGE, FaceNeighbor, LightingError};

/// Packed palettes hold at most this many blocks, so a slot always fits one byte.
const MAX_PACKED_PALETTE: usize = 256;

const LOCAL_ROW: usize = EDGE;
const LOCAL_SLAB: usize = EDGE * EDGE;
const PADDED_ROW: usize = PADDED_EDGE;
const PADDED_SLAB: usize = PADDED_EDGE * PADDED_EDGE;

/// Padded occlusion and emission of the center chunk plus its one-cell face halo.
#[derive(Debug)]
pub(crate) struct PaddedCells {
    pub(crate) opaque: Vec<bool>,
    pub(crate) emission: Vec<u8>,
    pub(crate) has_emission: bool,
}

impl PaddedCells {
    pub(crate) fn new() -> Self {
        Self {
            opaque: vec![true; PADDED_VOLUME],
            emission: vec![0_u8; PADDED_VOLUME],
            has_emission: false,
        }
    }

    #[inline]
    pub(crate) fn reset(&mut self) {
        self.opaque.fill(true);
        self.emission.fill(0);
        self.has_emission = false;
    }

    #[inline]
    pub(crate) fn fill(
        &mut self,
        registry: &BlockRegistry,
        block: BlockStateId,
        index: usize,
    ) -> Result<(), LightingError> {
        let definition = registry
            .get(block)
            .ok_or(LightingError::UnknownBlock(block.get()))?;
        self.opaque[index] = definition.occlusion == Occlusion::FullCube;
        self.emission[index] = definition.emission;
        if definition.emission > 0 {
            self.has_emission = true;
        }
        Ok(())
    }

    /// Resolves every palette entry once into `(blocked, emission)` classes, reporting
    /// whether any entry emits.
    fn classify(
        registry: &BlockRegistry,
        palette: &[BlockStateId],
        classes: &mut Vec<(bool, u8)>,
    ) -> Result<bool, LightingError> {
        classes.clear();
        classes.reserve(palette.len());
        let mut any_emission = false;
        for &block in palette {
            let definition = registry
                .get(block)
                .ok_or(LightingError::UnknownBlock(block.get()))?;
            let blocked = definition.occlusion == Occlusion::FullCube;
            let emission = definition.emission;
            any_emission |= emission > 0;
            classes.push((blocked, emission));
        }
        Ok(any_emission)
    }

    /// Fills the center cells by classifying each distinct block once and expanding the
    /// chunk's palette indices instead of resolving every cell through the registry.
    pub(crate) fn fill_center_paletted(
        &mut self,
        registry: &BlockRegistry,
        blocks: &PalettedBlocks,
        palette_buf: &mut Vec<BlockStateId>,
        slots_buf: &mut Vec<u16>,
        classes_buf: &mut Vec<(bool, u8)>,
    ) -> Result<(), LightingError> {
        if let PalettedBlocks::Packed {
            bits_per_index,
            palette,
            words,
        } = blocks
        {
            let any_emission = Self::classify(registry, palette, classes_buf)?;
            return match usize::from(*bits_per_index) {
                1 => self.expand_packed::<1, 8, { window_cells(1, 8) }>(
                    words,
                    classes_buf,
                    any_emission,
                ),
                2 => self.expand_packed::<2, 4, { window_cells(2, 4) }>(
                    words,
                    classes_buf,
                    any_emission,
                ),
                3 => self.expand_packed::<3, 2, { window_cells(3, 2) }>(
                    words,
                    classes_buf,
                    any_emission,
                ),
                4 => self.expand_packed::<4, 2, { window_cells(4, 2) }>(
                    words,
                    classes_buf,
                    any_emission,
                ),
                5 => self.expand_packed::<5, 1, { window_cells(5, 1) }>(
                    words,
                    classes_buf,
                    any_emission,
                ),
                6 => self.expand_packed::<6, 1, { window_cells(6, 1) }>(
                    words,
                    classes_buf,
                    any_emission,
                ),
                7 => self.expand_packed::<7, 1, { window_cells(7, 1) }>(
                    words,
                    classes_buf,
                    any_emission,
                ),
                8 => self.expand_packed::<8, 1, { window_cells(8, 1) }>(
                    words,
                    classes_buf,
                    any_emission,
                ),
                _ => {
                    blocks.palette_indices_into(palette_buf, slots_buf);
                    self.fill_center_slots(registry, palette_buf, slots_buf, classes_buf)
                }
            };
        }
        blocks.palette_indices_into(palette_buf, slots_buf);
        self.fill_center_slots(registry, palette_buf, slots_buf, classes_buf)
    }

    /// Expands packed palette slots straight into the padded center cells.
    fn expand_packed<const BITS: usize, const GROUP: usize, const WINDOW: usize>(
        &mut self,
        words: &[u64],
        classes: &[(bool, u8)],
        any_emission: bool,
    ) -> Result<(), LightingError> {
        let table = GroupTable::<GROUP>::new(BITS, classes);
        for y in 0..EDGE {
            for z in 0..EDGE {
                let local_row = LOCAL_ROW * (z + EDGE * y);
                let padded_row = ((y + 1) * PADDED_EDGE + (z + 1)) * PADDED_EDGE + 1;
                expand_row::<BITS, GROUP, WINDOW>(
                    words,
                    local_row,
                    &mut self.opaque[padded_row..padded_row + EDGE],
                    &mut self.emission[padded_row..padded_row + EDGE],
                    &table,
                    any_emission,
                );
            }
        }
        if any_emission {
            self.has_emission = true;
        }
        Ok(())
    }

    fn fill_center_slots(
        &mut self,
        registry: &BlockRegistry,
        palette: &[BlockStateId],
        slots: &[u16],
        classes: &mut Vec<(bool, u8)>,
    ) -> Result<(), LightingError> {
        let any_emission = Self::classify(registry, palette, classes)?;
        if classes.len() <= MAX_PACKED_PALETTE {
            let mut table = [(false, 0_u8); MAX_PACKED_PALETTE];
            table[..classes.len()].copy_from_slice(classes);
            for y in 0..EDGE {
                let local_slab = LOCAL_SLAB * y;
                let padded_slab = PADDED_SLAB * (y + 1);
                for z in 0..EDGE {
                    let slot_row = &slots[local_slab + LOCAL_ROW * z..][..EDGE];
                    let padded_row = padded_slab + PADDED_ROW * (z + 1) + 1;
                    let opaque_row = &mut self.opaque[padded_row..padded_row + EDGE];
                    if any_emission {
                        let emission_row = &mut self.emission[padded_row..padded_row + EDGE];
                        for ((out, emit), &slot) in
                            opaque_row.iter_mut().zip(emission_row).zip(slot_row)
                        {
                            let (blocked, emission) = table[usize::from(slot & 0xff)];
                            *out = blocked;
                            *emit = emission;
                        }
                    } else {
                        for (out, &slot) in opaque_row.iter_mut().zip(slot_row) {
                            *out = table[usize::from(slot & 0xff)].0;
                        }
                    }
                }
            }
        } else {
            for y in 0..EDGE {
                for z in 0..EDGE {
                    let base_local = EDGE * (z + EDGE * y);
                    let base_padded = ((y + 1) * PADDED_EDGE + (z + 1)) * PADDED_EDGE + 1;
                    for x in 0..EDGE {
                        let (blocked, emission) = classes[usize::from(slots[base_local + x])];
                        self.opaque[base_padded + x] = blocked;
                        self.emission[base_padded + x] = emission;
                    }
                }
            }
        }
        if any_emission {
            self.has_emission = true;
        }
        Ok(())
    }

    /// Fills every center cell from one definition without expanding the chunk.
    pub(crate) fn fill_center_uniform(
        &mut self,
        registry: &BlockRegistry,
        block: BlockStateId,
    ) -> Result<(), LightingError> {
        let definition = registry
            .get(block)
            .ok_or(LightingError::UnknownBlock(block.get()))?;
        let blocked = definition.occlusion == Occlusion::FullCube;
        for y in 0..EDGE {
            for z in 0..EDGE {
                let start = ((y + 1) * PADDED_EDGE + (z + 1)) * PADDED_EDGE + 1;
                self.opaque[start..start + EDGE].fill(blocked);
                self.emission[start..start + EDGE].fill(definition.emission);
            }
        }
        if definition.emission > 0 {
            self.has_emission = true;
        }
        Ok(())
    }
}

/// Classified palette entries expanded `GROUP` cells per lookup.
struct GroupTable<const GROUP: usize> {
    opaque: [[bool; GROUP]; MAX_PACKED_PALETTE],
    emission: [[u8; GROUP]; MAX_PACKED_PALETTE],
}

impl<const GROUP: usize> GroupTable<GROUP> {
    /// Indexes every combination of `GROUP` slots that `bits` bits per slot can spell.
    fn new(bits: usize, classes: &[(bool, u8)]) -> Self {
        let mut table = Self {
            opaque: [[false; GROUP]; MAX_PACKED_PALETTE],
            emission: [[0_u8; GROUP]; MAX_PACKED_PALETTE],
        };
        let Self { opaque, emission } = &mut table;
        let slot_mask = (1_usize << bits) - 1;
        for (index, entry) in opaque.iter_mut().enumerate().take(1 << (bits * GROUP)) {
            for (cell, out) in entry.iter_mut().enumerate() {
                let slot = (index >> (cell * bits)) & slot_mask;
                let (blocked, level) = classes.get(slot).copied().unwrap_or((false, 0));
                *out = blocked;
                emission[index][cell] = level;
            }
        }
        table
    }
}

/// Expands one row of `EDGE` packed cells into the matching padded row.
///
/// `WINDOW` cells share one unaligned window load and `GROUP` cells share one table
/// lookup, so a row costs `EDGE / WINDOW` window reads instead of one slot per cell.
#[inline]
fn expand_row<const BITS: usize, const GROUP: usize, const WINDOW: usize>(
    words: &[u64],
    local_row: usize,
    opaque_row: &mut [bool],
    emission_row: &mut [u8],
    table: &GroupTable<GROUP>,
    any_emission: bool,
) {
    let index_bits = BITS * GROUP;
    let index_mask = (1_u64 << index_bits) - 1;
    for window in 0..EDGE / WINDOW {
        let cell = window * WINDOW;
        let bits = read_window(words, (local_row + cell) * BITS, WINDOW * BITS);
        for group in 0..WINDOW / GROUP {
            let index = ((bits >> (group * index_bits)) & index_mask) as usize;
            let out = cell + group * GROUP;
            opaque_row[out..out + GROUP].copy_from_slice(&table.opaque[index]);
            if any_emission {
                emission_row[out..out + GROUP].copy_from_slice(&table.emission[index]);
            }
        }
    }
}

/// Reads one packed palette slot, spanning the word boundary when needed.
#[inline]
fn read_packed_slot(words: &[u64], cell_index: usize, bits: usize) -> usize {
    let bit_pos = cell_index * bits;
    let word_idx = bit_pos >> 6;
    let bit_off = bit_pos & 63;
    let mask = u64::MAX >> (64 - bits);
    let mut raw = words[word_idx] >> bit_off;
    if bit_off + bits > 64 {
        raw |= words[word_idx + 1] << (64 - bit_off);
    }
    (raw & mask) as usize
}

/// Most cells that share one window read: a row divisor that fits `bits` bits per cell
/// into 64 bits and holds whole `group` lookups.
const fn window_cells(bits: usize, group: usize) -> usize {
    let mut cells = EDGE;
    while cells > 0 {
        if EDGE.is_multiple_of(cells) && cells.is_multiple_of(group) && cells * bits <= 64 {
            return cells;
        }
        cells -= 1;
    }
    group
}

/// Reads `span <= 64` bits starting at `bit_pos`, spanning at most one word boundary.
#[inline]
fn read_window(words: &[u64], bit_pos: usize, span: usize) -> u64 {
    let word_idx = bit_pos >> 6;
    let bit_off = bit_pos & 63;
    let mut window = words[word_idx] >> bit_off;
    if bit_off + span > 64 {
        window |= words.get(word_idx + 1).copied().unwrap_or(0) << (64 - bit_off);
    }
    window
}

/// Expands the neighbor's contiguous packed rows into one halo face.
fn fill_face_rows<const BITS: usize, const GROUP: usize, const WINDOW: usize>(
    cells: &mut PaddedCells,
    words: &[u64],
    classes: &[(bool, u8)],
    any_emission: bool,
    face: FaceNeighbor,
) {
    let (local_base, local_a, _, padded_base, padded_a, _) = face_strides(face);
    let table = GroupTable::<GROUP>::new(BITS, classes);
    for a in 0..EDGE {
        let padded_row = padded_base + a * padded_a;
        expand_row::<BITS, GROUP, WINDOW>(
            words,
            local_base + a * local_a,
            &mut cells.opaque[padded_row..padded_row + EDGE],
            &mut cells.emission[padded_row..padded_row + EDGE],
            &table,
            any_emission,
        );
    }
}

/// Base index and per-`a`/per-`b` strides of one face's cells in the local and padded layouts.
///
/// `a` and `b` walk the face's two in-plane axes; every caller visits the face in that order.
pub(crate) fn face_strides(face: FaceNeighbor) -> (usize, usize, usize, usize, usize, usize) {
    let last = EDGE - 1;
    // (neighbor-local fixed coordinate, padded fixed coordinate) along the face axis.
    let (fixed_local, fixed_padded) = match face {
        FaceNeighbor::NegX | FaceNeighbor::NegY | FaceNeighbor::NegZ => (last, 0),
        FaceNeighbor::PosX | FaceNeighbor::PosY | FaceNeighbor::PosZ => (0, PADDED_EDGE - 1),
    };
    match face {
        FaceNeighbor::NegX | FaceNeighbor::PosX => (
            fixed_local,
            LOCAL_SLAB,
            LOCAL_ROW,
            PADDED_SLAB + PADDED_ROW + fixed_padded,
            PADDED_SLAB,
            PADDED_ROW,
        ),
        FaceNeighbor::NegY | FaceNeighbor::PosY => (
            LOCAL_SLAB * fixed_local,
            LOCAL_ROW,
            1,
            PADDED_SLAB * fixed_padded + PADDED_ROW + 1,
            PADDED_ROW,
            1,
        ),
        FaceNeighbor::NegZ | FaceNeighbor::PosZ => (
            LOCAL_ROW * fixed_local,
            LOCAL_SLAB,
            1,
            PADDED_SLAB + PADDED_ROW * fixed_padded + 1,
            PADDED_SLAB,
            1,
        ),
    }
}

/// Copies the neighbor's boundary slice into the matching halo face.
pub(crate) fn fill_face_halo(
    cells: &mut PaddedCells,
    registry: &BlockRegistry,
    neighbor: &ChunkSnapshot,
    face: FaceNeighbor,
    classes: &mut Vec<(bool, u8)>,
) -> Result<(), LightingError> {
    let (local_base, local_a, local_b, padded_base, padded_a, padded_b) = face_strides(face);
    let blocks = &neighbor.data.blocks;
    if let PalettedBlocks::Uniform(block) = blocks {
        let definition = registry
            .get(*block)
            .ok_or(LightingError::UnknownBlock(block.get()))?;
        let blocked = definition.occlusion == Occlusion::FullCube;
        let emission = definition.emission;
        if emission > 0 {
            cells.has_emission = true;
        }
        for a in 0..EDGE {
            for b in 0..EDGE {
                let padded_idx = padded_base + a * padded_a + b * padded_b;
                cells.opaque[padded_idx] = blocked;
                cells.emission[padded_idx] = emission;
            }
        }
        return Ok(());
    }
    if let PalettedBlocks::Packed {
        bits_per_index,
        palette,
        words,
    } = blocks
    {
        let any_emission = PaddedCells::classify(registry, palette, classes)?;
        let bits = usize::from(*bits_per_index);
        if local_b == 1 && (1..=8).contains(&bits) {
            // The face's inner axis is contiguous in the neighbor's packed layout, so the
            // row expander reads whole groups of slots from one unaligned window load.
            match bits {
                1 => fill_face_rows::<1, 8, { window_cells(1, 8) }>(
                    cells, words, classes, any_emission, face,
                ),
                2 => fill_face_rows::<2, 4, { window_cells(2, 4) }>(
                    cells, words, classes, any_emission, face,
                ),
                3 => fill_face_rows::<3, 2, { window_cells(3, 2) }>(
                    cells, words, classes, any_emission, face,
                ),
                4 => fill_face_rows::<4, 2, { window_cells(4, 2) }>(
                    cells, words, classes, any_emission, face,
                ),
                5 => fill_face_rows::<5, 1, { window_cells(5, 1) }>(
                    cells, words, classes, any_emission, face,
                ),
                6 => fill_face_rows::<6, 1, { window_cells(6, 1) }>(
                    cells, words, classes, any_emission, face,
                ),
                7 => fill_face_rows::<7, 1, { window_cells(7, 1) }>(
                    cells, words, classes, any_emission, face,
                ),
                _ => fill_face_rows::<8, 1, { window_cells(8, 1) }>(
                    cells, words, classes, any_emission, face,
                ),
            }
            if any_emission {
                cells.has_emission = true;
            }
            return Ok(());
        }
        let mut table = [(false, 0_u8); MAX_PACKED_PALETTE];
        table[..classes.len()].copy_from_slice(classes);
        for a in 0..EDGE {
            for b in 0..EDGE {
                let slot = read_packed_slot(words, local_base + a * local_a + b * local_b, bits);
                let (blocked, emission) = table[slot & (MAX_PACKED_PALETTE - 1)];
                let padded_idx = padded_base + a * padded_a + b * padded_b;
                cells.opaque[padded_idx] = blocked;
                if any_emission {
                    cells.emission[padded_idx] = emission;
                }
            }
        }
        if any_emission {
            cells.has_emission = true;
        }
        return Ok(());
    }
    for a in 0..EDGE {
        for b in 0..EDGE {
            let Some(local) = LocalIndex::new(
                u16::try_from(local_base + a * local_a + b * local_b).unwrap_or(u16::MAX),
            ) else {
                continue;
            };
            let block = blocks.get(local);
            cells.fill(registry, block, padded_base + a * padded_a + b * padded_b)?;
        }
    }
    Ok(())
}
