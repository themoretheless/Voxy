//! Greedy 2D bitmask quad merging and naive oracle mesh builders.

use std::cell::RefCell;
use std::num::NonZeroU8;

use voxy_core::{CancelToken, LocalIndex, LocalPos, PADDED_EDGE, PADDED_VOLUME};
use voxy_world::{BlockStateId, MaterialId, Occlusion, RenderKind, Sample};

use crate::classify::{FaceDecision, SlotClass, boundary_face, classify_directed_face, interior_face};
use crate::neighborhood::{HALO_OFFSETS, HaloOffset, MeshingInput, sample_relative};
use crate::types::{
    ChunkMesh, FaceDir, LocalAabb, MAX_DIRECTED_FACES, MeshError, Quad, QuadDiagonal, RenderLayer,
    quad_diagonal_flip_for_ao,
};

type FaceMask = [Option<(MaterialId, RenderLayer, [u8; 4])>; 1024];

/// One slice's face mask plus the per-row bits of the cells that emitted a face.
/// The bits are filled alongside the cells so merging never rescans the mask.
struct SliceMask {
    cells: FaceMask,
    active: [u32; 32],
}

impl SliceMask {
    fn new() -> Self {
        Self {
            cells: [None; 1024],
            active: [0; 32],
        }
    }
}

/// Largest palette that still gets a tabulated pair decision; `64 * 64` entries stay
/// inside L1 and cost less than the branchy per-pair classification it replaces.
const PAIR_TABLE_MAX: usize = 64;

/// Interior pair decisions for one face direction, indexed `source * len + neighbor`.
/// Empty when the palette is too large to tabulate, which falls back to per-pair
/// classification.
struct PairTable {
    len: usize,
    cells: Vec<Option<(MaterialId, RenderLayer)>>,
}

impl PairTable {
    fn build(&mut self, classes: &[SlotClass], mat_idx: usize) {
        let len = classes.len();
        self.len = len;
        self.cells.clear();
        if len > PAIR_TABLE_MAX {
            return;
        }
        self.cells.reserve(len * len);
        for source in 0..len {
            for neighbor in 0..len {
                self.cells.push(interior_face(
                    classes,
                    source as u16,
                    neighbor as u16,
                    mat_idx,
                ));
            }
        }
    }

    #[inline]
    fn decision(
        &self,
        classes: &[SlotClass],
        source: u16,
        neighbor: u16,
        mat_idx: usize,
    ) -> Option<(MaterialId, RenderLayer)> {
        if self.cells.is_empty() {
            interior_face(classes, source, neighbor, mat_idx)
        } else {
            self.cells[usize::from(source) * self.len + usize::from(neighbor)]
        }
    }
}

/// Mask shared by all 32 slices of one x face. An x-uniform row pairs a slot with
/// itself in every slice, so its decision is slice-independent and only the rows in
/// `non_uniform` have to be refilled per slice.
struct XTemplate {
    cells: FaceMask,
    active: [u32; 32],
    non_uniform: [u16; 1024],
    non_uniform_len: usize,
}

impl XTemplate {
    fn new() -> Self {
        Self {
            cells: [None; 1024],
            active: [0; 32],
            non_uniform: [0; 1024],
            non_uniform_len: 0,
        }
    }

    fn build(&mut self, fill: &InteriorFill<'_>) {
        self.active = [0; 32];
        self.non_uniform_len = 0;
        for cell in 0..1024_usize {
            let decision = match fill.rows[cell] {
                Some(slot) => fill.decision(slot, slot),
                None => {
                    self.non_uniform[self.non_uniform_len] = cell as u16;
                    self.non_uniform_len += 1;
                    None
                }
            };
            self.cells[cell] = decision.map(|(mat, layer)| (mat, layer, [3; 4]));
            if decision.is_some() {
                self.active[cell >> 5] |= 1_u32 << (cell & 31);
            }
        }
    }
}

/// Per-face data shared by every interior slice fill.
struct InteriorFill<'a> {
    classes: &'a [SlotClass],
    slots: &'a [u16],
    rows: &'a [Option<u16>; 1024],
    pairs: &'a PairTable,
    mat_idx: usize,
}

impl InteriorFill<'_> {
    #[inline]
    fn decision(&self, source: u16, neighbor: u16) -> Option<(MaterialId, RenderLayer)> {
        self.pairs
            .decision(self.classes, source, neighbor, self.mat_idx)
    }
}

#[inline]
const fn vertex_ao_level(side1: bool, side2: bool, corner: bool) -> u8 {
    if side1 && side2 {
        0
    } else {
        3 - (side1 as u8) - (side2 as u8) - (corner as u8)
    }
}

#[inline]
const fn quad_diagonal_for_ao(ao: [u8; 4]) -> QuadDiagonal {
    if quad_diagonal_flip_for_ao(ao[0], ao[1], ao[2], ao[3]) {
        QuadDiagonal::Vu
    } else {
        QuadDiagonal::Uv
    }
}

#[inline]
fn sample_occluding(input: &MeshingInput, x: i16, y: i16, z: i16) -> bool {
    match sample_relative(input, x, y, z) {
        Sample::Loaded(id) => input
            .registry
            .get(id)
            .is_some_and(|def| def.occlusion == Occlusion::FullCube),
        Sample::Unloaded { .. } | Sample::Unavailable { .. } => false,
    }
}

#[inline]
fn face_ao_from_input(input: &MeshingInput, local: LocalPos, face: FaceDir) -> [u8; 4] {
    let (normal_axis, u_axis, v_axis) = face.axes();
    let mut base = [
        i16::from(local.x()),
        i16::from(local.y()),
        i16::from(local.z()),
    ];
    base[normal_axis] += if face.positive() { 1 } else { -1 };
    let occ = |du: i16, dv: i16| {
        let mut p = base;
        p[u_axis] += du;
        p[v_axis] += dv;
        sample_occluding(input, p[0], p[1], p[2])
    };
    let n_u0 = occ(-1, 0);
    let n_u1 = occ(1, 0);
    let n_v0 = occ(0, -1);
    let n_v1 = occ(0, 1);
    [
        vertex_ao_level(n_u0, n_v0, occ(-1, -1)),
        vertex_ao_level(n_u1, n_v0, occ(1, -1)),
        vertex_ao_level(n_u1, n_v1, occ(1, 1)),
        vertex_ao_level(n_u0, n_v1, occ(-1, 1)),
    ]
}

#[inline]
fn is_full_cube(registry: &voxy_world::BlockRegistry, id: BlockStateId) -> bool {
    registry
        .get(id)
        .is_some_and(|def| def.occlusion == Occlusion::FullCube)
}

#[inline]
const fn halo_span(delta: i8) -> (std::ops::Range<usize>, usize) {
    match delta {
        -1 => (0..1_usize, 31_usize),
        0 => (1..33_usize, 0_usize),
        _ => (33..34_usize, 0_usize),
    }
}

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

fn fill_halo_solid(
    px_range: std::ops::Range<usize>,
    py_range: std::ops::Range<usize>,
    pz_range: &std::ops::Range<usize>,
    padded: &mut [u8],
) {
    for py in py_range {
        for pz in pz_range.clone() {
            let row = (py * PADDED_EDGE + pz) * PADDED_EDGE;
            padded[row + px_range.start..row + px_range.end].fill(1);
        }
    }
}

#[inline]
fn write_packed_halo_rows(
    words: &[u64],
    bits: usize,
    offset: HaloOffset,
    padded: &mut [u8],
    slot_occ: impl Fn(usize) -> u8,
) {
    let (px_range, lx_base) = halo_span(offset.dx);
    let (py_range, ly_base) = halo_span(offset.dy);
    let (pz_range, lz_base) = halo_span(offset.dz);
    for (iy, py) in py_range.enumerate() {
        let y_base = (ly_base + iy) * 1024;
        for (iz, pz) in pz_range.clone().enumerate() {
            let cell_row = y_base + (lz_base + iz) * 32 + lx_base;
            let pad_row = (py * PADDED_EDGE + pz) * PADDED_EDGE;
            for (ix, px) in px_range.clone().enumerate() {
                let slot = read_packed_slot(words, cell_row + ix, bits);
                padded[pad_row + px] = slot_occ(slot);
            }
        }
    }
}

fn fill_halo_packed(
    registry: &voxy_world::BlockRegistry,
    bits_per_index: u8,
    palette: &[BlockStateId],
    words: &[u64],
    offset: HaloOffset,
    padded: &mut [u8],
) -> bool {
    let bits = usize::from(bits_per_index);
    if bits == 0 || bits > 64 || palette.is_empty() {
        return false;
    }
    let (px_range, _) = halo_span(offset.dx);
    let (py_range, _) = halo_span(offset.dy);
    let (pz_range, _) = halo_span(offset.dz);

    if palette.len() <= 64 {
        let mut occ_mask = 0_u64;
        for (slot, &id) in palette.iter().enumerate() {
            if is_full_cube(registry, id) {
                occ_mask |= 1_u64 << slot;
            }
        }
        if occ_mask == 0 {
            return true;
        }
        if occ_mask.count_ones() as usize == palette.len() {
            fill_halo_solid(px_range, py_range, &pz_range, padded);
            return true;
        }
        write_packed_halo_rows(words, bits, offset, padded, |slot| {
            ((occ_mask >> slot) & 1) as u8
        });
        return true;
    }

    if palette.len() > 256 {
        return false;
    }
    let mut occ_slots = [0_u8; 256];
    let mut occ_count = 0_usize;
    for (idx, &id) in palette.iter().enumerate() {
        let occ = u8::from(is_full_cube(registry, id));
        occ_count += usize::from(occ);
        occ_slots[idx] = occ;
    }
    if occ_count == 0 {
        return true;
    }
    if occ_count == palette.len() {
        fill_halo_solid(px_range, py_range, &pz_range, padded);
        return true;
    }
    write_packed_halo_rows(words, bits, offset, padded, |slot| occ_slots[slot]);
    true
}

fn fill_neighbor_halo(
    input: &MeshingInput,
    halo_idx: usize,
    offset: HaloOffset,
    padded: &mut [u8],
) {
    let Some(neighbor) = &input.neighbors[halo_idx] else {
        return;
    };
    let (px_range, lx_base) = halo_span(offset.dx);
    let (py_range, ly_base) = halo_span(offset.dy);
    let (pz_range, lz_base) = halo_span(offset.dz);
    match &neighbor.data.blocks {
        voxy_world::PalettedBlocks::Uniform(block) => {
            if is_full_cube(&input.registry, *block) {
                fill_halo_solid(px_range, py_range, &pz_range, padded);
            }
            return;
        }
        voxy_world::PalettedBlocks::Packed {
            bits_per_index,
            palette,
            words,
        } if fill_halo_packed(
            &input.registry,
            *bits_per_index,
            palette,
            words,
            offset,
            padded,
        ) =>
        {
            return;
        }
        _ => {}
    }
    for (iy, py) in py_range.enumerate() {
        let ly = (ly_base + iy) as u8;
        for (iz, pz) in pz_range.clone().enumerate() {
            let lz = (lz_base + iz) as u8;
            let row = (py * PADDED_EDGE + pz) * PADDED_EDGE;
            for (ix, px) in px_range.clone().enumerate() {
                let lx = (lx_base + ix) as u8;
                let local = LocalPos::new(lx, ly, lz).expect("halo local in 0..32");
                let id = neighbor.data.blocks.get(local.index());
                padded[row + px] = u8::from(is_full_cube(&input.registry, id));
            }
        }
    }
}

fn fill_padded_occluding(
    input: &MeshingInput,
    classes: &[SlotClass],
    slots: &[u16],
    rows: &mut [Option<u16>; 1024],
    padded: &mut [u8],
) {
    padded.fill(0);
    for y in 0..32_usize {
        for z in 0..32_usize {
            let row_idx = 32 * y + z;
            let pad_base = ((y + 1) * PADDED_EDGE + (z + 1)) * PADDED_EDGE + 1;
            // The uniformity test shares this pass with the fill, so the slots stay in
            // cache instead of being walked once more by a separate scan.
            let local_base = 32 * row_idx;
            let row = &slots[local_base..local_base + 32];
            let first = row[0];
            if row[1..].iter().all(|&slot| slot == first) {
                rows[row_idx] = Some(first);
                if classes[usize::from(first)].full_cube {
                    padded[pad_base..pad_base + 32].fill(1);
                }
                continue;
            }
            rows[row_idx] = None;
            for x in 0..32_usize {
                padded[pad_base + x] = u8::from(classes[usize::from(row[x])].full_cube);
            }
        }
    }
    for (halo_idx, &offset) in HALO_OFFSETS.iter().enumerate() {
        fill_neighbor_halo(input, halo_idx, offset, padded);
    }
}

/// Local-cell index stride per axis, matching `x + 32 * (z + 32 * y)`.
const CELL_STRIDE: [usize; 3] = [1, 1024, 32];

/// Padded-array index stride per axis, matching `x + PADDED_EDGE * (z + PADDED_EDGE * y)`.
const PADDED_STRIDE: [usize; 3] = [1, PADDED_EDGE * PADDED_EDGE, PADDED_EDGE];

/// Ambient occlusion of one face cell from the 8 padded neighbours around `base`,
/// the index of the air-side cell. `strides` holds the padded strides of the
/// normal, u and v axes, so every lookup is one offset load instead of a
/// recomputed three-axis index.
#[inline]
fn face_ao_from_padded(
    padded: &[u8],
    strides: (usize, usize, usize),
    base: usize,
) -> [u8; 4] {
    let (s_u, s_v) = (strides.1, strides.2);
    let n_u0 = padded[base - s_u] != 0;
    let n_u1 = padded[base + s_u] != 0;
    let n_v0 = padded[base - s_v] != 0;
    let n_v1 = padded[base + s_v] != 0;
    [
        vertex_ao_level(n_u0, n_v0, padded[base - s_u - s_v] != 0),
        vertex_ao_level(n_u1, n_v0, padded[base + s_u - s_v] != 0),
        vertex_ao_level(n_u1, n_v1, padded[base + s_u + s_v] != 0),
        vertex_ao_level(n_u0, n_v1, padded[base - s_u + s_v] != 0),
    ]
}

/// Builds an unmerged face mesh used as the correctness oracle.
///
/// # Errors
///
/// Returns cancellation or an output-bound failure.
pub fn build_naive_mesh(
    input: &MeshingInput,
    cancel: &CancelToken,
) -> Result<ChunkMesh, MeshError> {
    let mut quads = Vec::new();
    for index in LocalIndex::all() {
        if index.get() % 1024 == 0 && cancel.is_cancelled() {
            return Err(MeshError::Cancelled);
        }
        let local = index.position();
        let source = input.center.data.blocks.get(index);
        for face in FaceDir::ALL {
            let normal = face.normal();
            let neighbor = sample_relative(
                input,
                i16::from(local.x()) + normal[0],
                i16::from(local.y()) + normal[1],
                i16::from(local.z()) + normal[2],
            );
            if let FaceDecision::Emit { material, layer } =
                classify_directed_face(source, &neighbor, face, &input.registry)
            {
                if quads.len() == MAX_DIRECTED_FACES {
                    return Err(MeshError::OutputLimit);
                }
                let ao = face_ao_from_input(input, local, face);
                quads.push(make_quad(local, face, 1, 1, material, layer, ao));
            }
        }
    }
    Ok(finish_mesh(quads))
}

/// Builds a deterministic greedy quad mesh using the same classifier as the oracle.
///
/// # Errors
///
/// Returns cancellation or an output-bound failure.
pub fn build_mesh(input: &MeshingInput, cancel: &CancelToken) -> Result<ChunkMesh, MeshError> {
    if cancel.is_cancelled() {
        return Err(MeshError::Cancelled);
    }
    if let voxy_world::PalettedBlocks::Uniform(block) = &input.center.data.blocks
        && input
            .registry
            .get(*block)
            .is_some_and(|def| def.render == RenderKind::Invisible)
    {
        return Ok(finish_mesh(Vec::new()));
    }

    // Classify each distinct block once; interior slices then only compare slots.
    // Meshing runs as pure jobs on worker threads; each thread keeps its expansion
    // buffers so a chunk does not allocate 64 KiB of slots per build.
    SCRATCH.with_borrow_mut(|(palette, slots, padded_occ, classes, pairs)| {
        input
            .center
            .data
            .blocks
            .palette_indices_into(palette, slots);
        if padded_occ.len() != PADDED_VOLUME {
            padded_occ.resize(PADDED_VOLUME, 0);
        }
        classes.clear();
        classes.extend(
            palette
                .iter()
                .map(|&block| SlotClass::classify(&input.registry, block)),
        );
        mesh_from_slots(input, cancel, palette, slots, padded_occ, classes, pairs)
    })
}

thread_local! {
    static SCRATCH: RefCell<(
        Vec<BlockStateId>,
        Vec<u16>,
        Vec<u8>,
        Vec<SlotClass>,
        PairTable,
    )> = const {
        RefCell::new((
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            PairTable {
                len: 0,
                cells: Vec::new(),
            },
        ))
    };
}

fn mesh_from_slots(
    input: &MeshingInput,
    cancel: &CancelToken,
    palette: &[BlockStateId],
    slots: &[u16],
    padded_occ: &mut [u8],
    classes: &[SlotClass],
    pairs: &mut PairTable,
) -> Result<ChunkMesh, MeshError> {
    let mut rows = [None; 1024];
    fill_padded_occluding(input, classes, slots, &mut rows, padded_occ);
    // One distinct block that never faces itself (occluding, grouped or invisible)
    // cannot produce interior faces at all.
    let skip_interior = palette.len() == 1 && interior_face(classes, 0, 0, 0).is_none();
    let mut quads = Vec::new();
    let mut mask = SliceMask::new();
    let mut template = XTemplate::new();

    for face in FaceDir::ALL {
        pairs.build(classes, face.material_index());
        let fill = InteriorFill {
            classes,
            slots,
            rows: &rows,
            pairs,
            mat_idx: face.material_index(),
        };
        if matches!(face, FaceDir::NegX | FaceDir::PosX) {
            template.build(&fill);
            mask.cells.copy_from_slice(&template.cells);
        }
        for slice in 0_u8..32 {
            if cancel.is_cancelled() {
                return Err(MeshError::Cancelled);
            }
            let is_boundary = match face {
                FaceDir::NegX | FaceDir::NegY | FaceDir::NegZ => slice == 0,
                FaceDir::PosX | FaceDir::PosY | FaceDir::PosZ => slice == 31,
            };
            if !is_boundary && skip_interior {
                continue;
            }
            let mask_has_any = if is_boundary {
                boundary_mask(input, classes, slots, padded_occ, face, slice, &mut mask)
            } else {
                interior_mask(&fill, &template, padded_occ, face, slice, &mut mask)
            };
            if mask_has_any {
                merge_mask(&mut mask, face, slice, &mut quads)?;
            }
        }
    }
    Ok(finish_mesh(quads))
}

fn populate_mask_ao(padded_occ: &[u8], face: FaceDir, slice: u8, mask: &mut SliceMask) {
    let (normal_axis, u_axis, v_axis) = face.axes();
    let strides = (
        PADDED_STRIDE[normal_axis],
        PADDED_STRIDE[u_axis],
        PADDED_STRIDE[v_axis],
    );
    let air_normal_pad = if face.positive() {
        usize::from(slice) + 2
    } else {
        usize::from(slice)
    };
    let normal_base = air_normal_pad * strides.0;
    for v in 0..32_usize {
        let mut bits = mask.active[v];
        if bits == 0 {
            continue;
        }
        let row_base = v * 32;
        let row_start = normal_base + (v + 1) * strides.2;
        while bits != 0 {
            let u = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            if let Some((_, _, ao)) = &mut mask.cells[row_base + u] {
                *ao = face_ao_from_padded(padded_occ, strides, row_start + (u + 1) * strides.1);
            }
        }
    }
}

/// Fills the mask of a chunk-boundary slice by sampling the halo through the oracle classifier.
fn boundary_mask(
    input: &MeshingInput,
    classes: &[SlotClass],
    slots: &[u16],
    padded_occ: &[u8],
    face: FaceDir,
    slice: u8,
    mask: &mut SliceMask,
) -> bool {
    let (normal_axis, u_axis, v_axis) = face.axes();
    let normal = face.normal();
    let offset = HaloOffset {
        dx: i8::try_from(normal[0]).unwrap_or(0),
        dy: i8::try_from(normal[1]).unwrap_or(0),
        dz: i8::try_from(normal[2]).unwrap_or(0),
    };
    let neighbor = offset
        .index()
        .and_then(|index| input.neighbors[index].as_ref());
    let mirrored = if face.positive() { 0 } else { 31 };
    let mat_idx = face.material_index();
    let normal_stride = CELL_STRIDE[normal_axis];
    let u_stride = CELL_STRIDE[u_axis];
    let v_stride = CELL_STRIDE[v_axis];
    let slice_base = usize::from(slice) * normal_stride;

    // Fast path when neighbor chunk is unloaded: every visible block emits its face.
    if neighbor.is_none() {
        let mut mask_has_any = false;
        for v in 0..32_usize {
            let row = v * v_stride + slice_base;
            for u in 0..32_usize {
                let source_class = &classes[usize::from(slots[row + u * u_stride])];
                if let Some(layer) = source_class.layer {
                    mask.cells[v * 32 + u] =
                        Some((source_class.materials[mat_idx], layer, [3; 4]));
                    mask.active[v] |= 1_u32 << u;
                    mask_has_any = true;
                }
            }
        }
        if mask_has_any {
            populate_mask_ao(padded_occ, face, slice, mask);
        }
        return mask_has_any;
    }

    let neighbor_snapshot = neighbor.expect("checked Some above");
    // Fast path when neighbor chunk is uniform and full-cube occluding: all boundary faces are culled.
    if let voxy_world::PalettedBlocks::Uniform(n_block) = &neighbor_snapshot.data.blocks {
        let n_class = SlotClass::classify(&input.registry, *n_block);
        if n_class.known && n_class.full_cube {
            return false;
        }
    }

    // The halo only contributes occlusion and interface group, so the neighbor palette
    // is classified once instead of running the full directed classifier per cell.
    let neighbor_classes: Vec<SlotClass> = match &neighbor_snapshot.data.blocks {
        voxy_world::PalettedBlocks::Packed { palette, .. } => palette
            .iter()
            .map(|&block| SlotClass::classify(&input.registry, block))
            .collect(),
        voxy_world::PalettedBlocks::Uniform(block) => {
            vec![SlotClass::classify(&input.registry, *block)]
        }
        voxy_world::PalettedBlocks::Direct(_) => Vec::new(),
    };
    let neighbor_base = mirrored * normal_stride;
    let mut mask_has_any = false;
    for v in 0..32_usize {
        let row = v * v_stride;
        for u in 0..32_usize {
            let source_class = &classes[usize::from(slots[slice_base + row + u * u_stride])];
            if source_class.layer.is_none() {
                continue;
            }
            let neighbor_cell = neighbor_base + row + u * u_stride;
            let neighbor_class = match &neighbor_snapshot.data.blocks {
                voxy_world::PalettedBlocks::Packed {
                    bits_per_index,
                    words,
                    ..
                } => neighbor_classes[read_packed_slot(
                    words,
                    neighbor_cell,
                    usize::from(*bits_per_index),
                )],
                voxy_world::PalettedBlocks::Uniform(_) => neighbor_classes[0],
                voxy_world::PalettedBlocks::Direct(blocks) => {
                    SlotClass::classify(&input.registry, blocks[neighbor_cell])
                }
            };
            if let Some((material, layer)) = boundary_face(source_class, &neighbor_class, mat_idx)
            {
                mask.cells[v * 32 + u] = Some((material, layer, [3; 4]));
                mask.active[v] |= 1_u32 << u;
                mask_has_any = true;
            }
        }
    }
    if mask_has_any {
        populate_mask_ao(padded_occ, face, slice, mask);
    }
    mask_has_any
}

/// Fills one mask row from an x-row and its neighbor x-row (both contiguous in `slots`).
#[inline]
fn fill_row(
    fill: &InteriorFill<'_>,
    (row, base): (usize, usize),
    (neighbor_row, neighbor_base): (usize, usize),
    out: &mut [Option<(MaterialId, RenderLayer, [u8; 4])>],
) -> u32 {
    if let (Some(source), Some(neighbor)) = (fill.rows[row], fill.rows[neighbor_row]) {
        return match fill.decision(source, neighbor) {
            Some((mat, layer)) => {
                out.fill(Some((mat, layer, [3; 4])));
                u32::MAX
            }
            None => 0,
        };
    }
    let mut bits = 0_u32;
    for (u, cell) in out.iter_mut().enumerate() {
        if let Some((mat, layer)) =
            fill.decision(fill.slots[base + u], fill.slots[neighbor_base + u])
        {
            *cell = Some((mat, layer, [3; 4]));
            bits |= 1_u32 << u;
        }
    }
    bits
}

/// Fills the mask of an interior slice from per-slot classes; both cells are in the chunk.
fn interior_mask(
    fill: &InteriorFill<'_>,
    template: &XTemplate,
    padded_occ: &[u8],
    face: FaceDir,
    slice: u8,
    mask: &mut SliceMask,
) -> bool {
    let slice_idx = usize::from(slice);
    let neighbor_slice = if face.positive() {
        slice_idx + 1
    } else {
        slice_idx - 1
    };
    let mut mask_has_any = false;
    match face {
        FaceDir::NegX | FaceDir::PosX => {
            mask.active = template.active;
            for &cell in &template.non_uniform[..template.non_uniform_len] {
                let cell = usize::from(cell);
                let base = 32 * cell;
                let decision = fill.decision(
                    fill.slots[base + slice_idx],
                    fill.slots[base + neighbor_slice],
                );
                mask.cells[cell] = decision.map(|(mat, layer)| (mat, layer, [3; 4]));
                if decision.is_some() {
                    mask.active[cell >> 5] |= 1_u32 << (cell & 31);
                }
            }
            mask_has_any = mask.active.iter().any(|&bits| bits != 0);
        }
        FaceDir::NegY | FaceDir::PosY => {
            for v in 0..32 {
                let bits = fill_row(
                    fill,
                    (slice_idx * 32 + v, 32 * (v + 32 * slice_idx)),
                    (neighbor_slice * 32 + v, 32 * (v + 32 * neighbor_slice)),
                    &mut mask.cells[v * 32..v * 32 + 32],
                );
                mask.active[v] = bits;
                mask_has_any |= bits != 0;
            }
        }
        FaceDir::NegZ | FaceDir::PosZ => {
            for v in 0..32 {
                let bits = fill_row(
                    fill,
                    (v * 32 + slice_idx, 32 * (slice_idx + 32 * v)),
                    (v * 32 + neighbor_slice, 32 * (neighbor_slice + 32 * v)),
                    &mut mask.cells[v * 32..v * 32 + 32],
                );
                mask.active[v] = bits;
                mask_has_any |= bits != 0;
            }
        }
    }
    if mask_has_any {
        populate_mask_ao(padded_occ, face, slice, mask);
    }
    mask_has_any
}

fn merge_mask(
    mask: &mut SliceMask,
    face: FaceDir,
    slice: u8,
    output: &mut Vec<Quad>,
) -> Result<(), MeshError> {
    let (normal_axis, u_axis, v_axis) = face.axes();
    for v in 0_usize..32 {
        while mask.active[v] != 0 {
            let u = mask.active[v].trailing_zeros() as usize;
            let v_row = v * 32;
            let Some(key) = mask.cells[v_row + u] else {
                mask.active[v] &= !(1_u32 << u);
                continue;
            };
            let mut width = 1_usize;
            while u + width < 32
                && (mask.active[v] & (1_u32 << (u + width))) != 0
                && mask.cells[v_row + u + width] == Some(key)
            {
                width += 1;
            }
            let span_mask = if width == 32 {
                u32::MAX
            } else {
                ((1_u32 << width) - 1) << u
            };
            let mut height = 1_usize;
            'find_height: while v + height < 32 {
                if (mask.active[v + height] & span_mask) != span_mask {
                    break;
                }
                let row_base = (v + height) * 32 + u;
                for col in 0..width {
                    if mask.cells[row_base + col] != Some(key) {
                        break 'find_height;
                    }
                }
                height += 1;
            }
            for row in 0..height {
                mask.active[v + row] &= !span_mask;
            }
            let mut origin = [0_u8; 3];
            origin[normal_axis] = slice + u8::from(face.positive());
            origin[u_axis] = u8::try_from(u).unwrap_or(0);
            origin[v_axis] = u8::try_from(v).unwrap_or(0);
            if output.len() == MAX_DIRECTED_FACES {
                return Err(MeshError::OutputLimit);
            }
            output.push(Quad {
                origin,
                extent_u: NonZeroU8::new(u8::try_from(width).unwrap_or(32)).unwrap(),
                extent_v: NonZeroU8::new(u8::try_from(height).unwrap_or(32)).unwrap(),
                face,
                material: key.0,
                layer: key.1,
                ao: key.2,
                diagonal: quad_diagonal_for_ao(key.2),
            });
        }
    }
    Ok(())
}

#[inline]
fn make_quad(
    local: LocalPos,
    face: FaceDir,
    extent_u: u8,
    extent_v: u8,
    material: MaterialId,
    layer: RenderLayer,
    ao: [u8; 4],
) -> Quad {
    let mut origin = [local.x(), local.y(), local.z()];
    let (normal_axis, _, _) = face.axes();
    origin[normal_axis] += u8::from(face.positive());
    Quad {
        origin,
        extent_u: NonZeroU8::new(extent_u).unwrap(),
        extent_v: NonZeroU8::new(extent_v).unwrap(),
        face,
        material,
        layer,
        ao,
        diagonal: quad_diagonal_for_ao(ao),
    }
}

fn finish_mesh(quads: Vec<Quad>) -> ChunkMesh {
    if quads.is_empty() {
        return ChunkMesh {
            opaque: Box::new([]),
            cutout: Box::new([]),
            translucent: Box::new([]),
            bounds: LocalAabb::EMPTY,
        };
    }
    let mut min = [u8::MAX; 3];
    let mut max = [0_u8; 3];
    let mut opaque_count = 0_usize;
    let mut cutout_count = 0_usize;
    let mut translucent_count = 0_usize;
    for quad in &quads {
        let (_, u_axis, v_axis) = quad.face.axes();
        let mut quad_max = quad.origin;
        quad_max[u_axis] += quad.extent_u.get();
        quad_max[v_axis] += quad.extent_v.get();
        for axis in 0..3 {
            min[axis] = min[axis].min(quad.origin[axis]);
            max[axis] = max[axis].max(quad_max[axis]);
        }
        match quad.layer {
            RenderLayer::Opaque => opaque_count += 1,
            RenderLayer::Cutout => cutout_count += 1,
            RenderLayer::Translucent => translucent_count += 1,
        }
    }
    let mut opaque = Vec::with_capacity(opaque_count);
    let mut cutout = Vec::with_capacity(cutout_count);
    let mut translucent = Vec::with_capacity(translucent_count);
    for quad in quads {
        match quad.layer {
            RenderLayer::Opaque => opaque.push(quad),
            RenderLayer::Cutout => cutout.push(quad),
            RenderLayer::Translucent => translucent.push(quad),
        }
    }
    ChunkMesh {
        opaque: opaque.into_boxed_slice(),
        cutout: cutout.into_boxed_slice(),
        translucent: translucent.into_boxed_slice(),
        bounds: LocalAabb { min, max },
    }
}
