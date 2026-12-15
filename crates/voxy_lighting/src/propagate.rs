use std::cell::RefCell;

use voxy_core::{CHUNK_VOLUME, CancelToken, PADDED_EDGE, PADDED_VOLUME};
use voxy_world::BlockStateId;

use crate::padded::{PaddedCells, face_strides, fill_face_halo};
use crate::types::{
    EDGE, FaceNeighbor, LightVolume, LightingBudget, LightingError, LightingInput, MAX_LIGHT,
};

/// Reusable per-worker scratch buffers for [`build_light_with_scratch`], eliminating
/// `34^3` padded field (`sky`, `block`, `frontier`, `unlit`), palette, and BFS queue
/// heap allocations across chunk derivations while preserving exact BFS step budgets.
#[derive(Debug)]
pub struct LightingScratch {
    cells: PaddedCells,
    sky: Vec<u8>,
    frontier: Vec<u8>,
    unlit: Vec<u8>,
    queue: Vec<u16>,
    palette: Vec<BlockStateId>,
    slots: Vec<u16>,
    classes: Vec<(bool, u8)>,
}

impl Default for LightingScratch {
    fn default() -> Self {
        Self::new()
    }
}

impl LightingScratch {
    #[must_use]
    pub fn new() -> Self {
        Self {
            cells: PaddedCells::new(),
            sky: vec![0_u8; PADDED_VOLUME],
            frontier: vec![0_u8; PADDED_VOLUME],
            unlit: vec![0_u8; PADDED_VOLUME],
            queue: vec![0_u16; 15 * PADDED_VOLUME],
            palette: Vec::new(),
            slots: Vec::new(),
            classes: Vec::new(),
        }
    }
}

thread_local! {
    static THREAD_LIGHT_SCRATCH: RefCell<LightingScratch> = RefCell::new(LightingScratch::new());
}

pub(crate) const STRIDE_Z: usize = PADDED_EDGE;
pub(crate) const STRIDE_Y: usize = PADDED_EDGE * PADDED_EDGE;

/// Level bit that marks an opaque cell inside a light field. Relaxation then rejects
/// opaque neighbors with the level comparison alone, and `<< 4` still packs to zero.
const OPAQUE_MARK: u8 = 0x10;

/// Packs the center chunk's sky and block levels into one byte per cell.
///
/// Kept as its own function so the three buffers are distinct parameters, which lets the
/// row loop vectorize.
fn pack_center(sky: &[u8], block: &[u8], packed: &mut [u8]) {
    for y in 0..EDGE {
        let py = (y + 1) * PADDED_EDGE;
        for z in 0..EDGE {
            let base_padded = (py + (z + 1)) * PADDED_EDGE + 1;
            let base_local = EDGE * (z + EDGE * y);
            let sky_row = &sky[base_padded..base_padded + EDGE];
            let block_row = &block[base_padded..base_padded + EDGE];
            let out_row = &mut packed[base_local..base_local + EDGE];
            for ((out, &level), &emission) in out_row.iter_mut().zip(sky_row).zip(block_row) {
                *out = (level << 4) | (emission & !OPAQUE_MARK);
            }
        }
    }
}

/// Folds opacity into a light field so relaxation needs no separate occlusion array.
fn mark_opaque(opaque: &[bool], light: &mut [u8]) {
    for (level, &blocked) in light.iter_mut().zip(opaque) {
        *level = if blocked { OPAQUE_MARK } else { *level };
    }
}

/// Same as [`mark_opaque`] for block light, which keeps its own emission level.
fn mark_opaque_emission(opaque: &[bool], emission: &mut [u8]) {
    for (level, &blocked) in emission.iter_mut().zip(opaque) {
        *level |= u8::from(blocked) * OPAQUE_MARK;
    }
}

/// Compile-time boundary capability table for each cell in the `34^3` padded volume.
/// Eliminates integer divisions (`/ 34` and `% 34`) from `neighbor_candidates`.
///
/// Sized to the `u16` queue index range so reading it needs no bounds check.
static BOUNDARY_FLAGS: [u8; 1 << 16] = {
    let mut table = [0_u8; 1 << 16];
    let mut y = 0;
    while y < PADDED_EDGE {
        let mut z = 0;
        while z < PADDED_EDGE {
            let mut x = 0;
            while x < PADDED_EDGE {
                let mut flags = 0_u8;
                if y > 0 {
                    flags |= 1 << 0;
                }
                if y < PADDED_EDGE - 1 {
                    flags |= 1 << 1;
                }
                if x > 0 {
                    flags |= 1 << 2;
                }
                if x < PADDED_EDGE - 1 {
                    flags |= 1 << 3;
                }
                if z > 0 {
                    flags |= 1 << 4;
                }
                if z < PADDED_EDGE - 1 {
                    flags |= 1 << 5;
                }
                table[(y * PADDED_EDGE + z) * PADDED_EDGE + x] = flags;
                x += 1;
            }
            z += 1;
        }
        y += 1;
    }
    table
};

/// Builds a center-chunk light volume from canonical data and a one-cell face halo.
///
/// Direct skylight travels downward without attenuation; all lateral/upward skylight and emitted
/// block light attenuate by one per voxel. Opaque cells neither receive nor transmit light.
///
/// # Errors
///
/// Returns cancellation, invalid budget, unknown block, inconsistent stamp, or propagation budget
/// failures without publishing a partial volume.
pub fn build_light(
    input: &LightingInput,
    budget: LightingBudget,
    cancel: &CancelToken,
) -> Result<LightVolume, LightingError> {
    THREAD_LIGHT_SCRATCH
        .with_borrow_mut(|scratch| build_light_with_scratch(input, budget, cancel, scratch))
}

/// Builds a center-chunk light volume reusing caller-supplied [`LightingScratch`] buffers.
///
/// Produces bit-exact output and step-budget accounting identical to [`build_light`].
///
/// # Errors
///
/// Returns cancellation, invalid budget, unknown block, inconsistent stamp, or propagation budget
/// failures without publishing a partial volume.
pub fn build_light_with_scratch(
    input: &LightingInput,
    budget: LightingBudget,
    cancel: &CancelToken,
    scratch: &mut LightingScratch,
) -> Result<LightVolume, LightingError> {
    validate(input, budget)?;
    if cancel.is_cancelled() {
        return Err(LightingError::Cancelled);
    }
    scratch.cells.reset();
    let registry = &input.registry;
    if let voxy_world::PalettedBlocks::Uniform(block) = &input.center.data.blocks {
        scratch.cells.fill_center_uniform(registry, *block)?;
    } else {
        scratch.cells.fill_center_paletted(
            registry,
            &input.center.data.blocks,
            &mut scratch.palette,
            &mut scratch.slots,
            &mut scratch.classes,
        )?;
    }
    for face in FaceNeighbor::ALL {
        let Some(neighbor) = &input.neighbors[face.index()] else {
            continue;
        };
        fill_face_halo(
            &mut scratch.cells,
            registry,
            neighbor,
            face,
            &mut scratch.classes,
        )?;
    }

    scratch.sky.fill(0);
    if input.sky_from_above {
        let check_top_halo = input.neighbors[FaceNeighbor::PosY.index()].is_some();
        seed_direct_sky(&scratch.cells.opaque, &mut scratch.sky, check_top_halo);
    }
    mark_opaque(&scratch.cells.opaque, &mut scratch.sky);
    propagate::<true>(
        &mut scratch.sky,
        &mut scratch.frontier,
        &mut scratch.unlit,
        &mut scratch.queue,
        budget,
        cancel,
    )?;
    if scratch.cells.has_emission {
        mark_opaque_emission(&scratch.cells.opaque, &mut scratch.cells.emission);
        propagate::<false>(
            &mut scratch.cells.emission,
            &mut scratch.frontier,
            &mut scratch.unlit,
            &mut scratch.queue,
            budget,
            cancel,
        )?;
    }

    let mut packed = vec![0_u8; CHUNK_VOLUME];
    pack_center(&scratch.sky, &scratch.cells.emission, &mut packed);
    Ok(LightVolume {
        packed: packed.into_boxed_slice(),
        stamp: input.stamp.clone(),
    })
}

pub(crate) fn validate(input: &LightingInput, budget: LightingBudget) -> Result<(), LightingError> {
    if budget.max_propagation_steps == 0 {
        return Err(LightingError::InvalidBudget);
    }
    if input.stamp.center != input.center.revision {
        return Err(LightingError::StampMismatch);
    }
    for face in FaceNeighbor::ALL {
        let actual = input.neighbors[face.index()]
            .as_ref()
            .map(|snapshot| snapshot.revision);
        if input.stamp.faces[face.index()] != actual {
            return Err(LightingError::StampMismatch);
        }
    }
    Ok(())
}

pub(crate) fn seed_direct_sky(opaque: &[bool], sky: &mut [u8], check_top_halo: bool) {
    // Direct skylight stops at the first opaque cell of a column and stays stopped, so
    // one still-lit flag per column walked slab by slab reproduces it without branches.
    let mut lit = [1_u8; EDGE * EDGE];
    if check_top_halo {
        let halo_slab = (EDGE + 1) * PADDED_EDGE * PADDED_EDGE;
        for z in 0..EDGE {
            let halo_row = halo_slab + (z + 1) * PADDED_EDGE + 1;
            let lit_row = &mut lit[z * EDGE..(z + 1) * EDGE];
            for (keep, &blocked) in lit_row.iter_mut().zip(&opaque[halo_row..halo_row + EDGE]) {
                *keep = u8::from(!blocked);
            }
        }
    }
    for y in (0..EDGE).rev() {
        for z in 0..EDGE {
            let row = ((y + 1) * PADDED_EDGE + (z + 1)) * PADDED_EDGE + 1;
            let lit_row = &mut lit[z * EDGE..(z + 1) * EDGE];
            let opaque_row = &opaque[row..row + EDGE];
            let sky_row = &mut sky[row..row + EDGE];
            for ((keep, &blocked), out) in lit_row.iter_mut().zip(opaque_row).zip(sky_row) {
                let value = *keep & u8::from(!blocked);
                *keep = value;
                *out = value * MAX_LIGHT;
            }
        }
    }
}

/// Propagates previously solved face-neighbor [`LightVolume`] boundary slices across chunk seams
/// by seeding the 6 face halos of `scratch` and running bounded BFS relaxation.
///
/// Call this after single-chunk [`build_light_with_scratch`] passes when neighbor light volumes
/// are available (e.g. vertical skylight shafts below `y == 0` or cross-chunk lamps up to 15 voxels
/// away from a chunk seam).
///
/// # Errors
///
/// Returns cancellation, invalid budget, unknown block, inconsistent stamp, or propagation budget
/// failures without publishing a partial volume.
pub fn build_light_with_neighbor_volumes(
    input: &LightingInput,
    neighbor_lights: &[Option<&LightVolume>; 6],
    budget: LightingBudget,
    cancel: &CancelToken,
    scratch: &mut LightingScratch,
) -> Result<LightVolume, LightingError> {
    if neighbor_lights.iter().all(Option::is_none) {
        return build_light_with_scratch(input, budget, cancel, scratch);
    }
    validate(input, budget)?;
    if cancel.is_cancelled() {
        return Err(LightingError::Cancelled);
    }
    scratch.cells.reset();
    let registry = &input.registry;
    if let voxy_world::PalettedBlocks::Uniform(block) = &input.center.data.blocks {
        scratch.cells.fill_center_uniform(registry, *block)?;
    } else {
        scratch.cells.fill_center_paletted(
            registry,
            &input.center.data.blocks,
            &mut scratch.palette,
            &mut scratch.slots,
            &mut scratch.classes,
        )?;
    }
    for face in FaceNeighbor::ALL {
        if let Some(neighbor) = &input.neighbors[face.index()] {
            fill_face_halo(
                &mut scratch.cells,
                registry,
                neighbor,
                face,
                &mut scratch.classes,
            )?;
        }
    }

    scratch.sky.fill(0);
    if input.sky_from_above {
        let check_top_halo = input.neighbors[FaceNeighbor::PosY.index()].is_some();
        seed_direct_sky(&scratch.cells.opaque, &mut scratch.sky, check_top_halo);
    }
    let mut has_halo_block_light = false;
    // Opaque halo cells are skipped below, so the marker pass has to follow the seeding.
    for face in FaceNeighbor::ALL {
        let Some(vol) = neighbor_lights[face.index()] else {
            continue;
        };
        let (local_base, local_a, local_b, padded_base, padded_a, padded_b) = face_strides(face);
        let bytes = vol.bytes();
        // Even if neighbor wasn't provided in `input.neighbors`, allow light halo if non-opaque:
        let clear_opaque = input.neighbors[face.index()].is_none();
        for a in 0..EDGE {
            let local_row = local_base + a * local_a;
            let padded_row = padded_base + a * padded_a;
            for b in 0..EDGE {
                let padded_idx = padded_row + b * padded_b;
                if clear_opaque {
                    scratch.cells.opaque[padded_idx] = false;
                }
                if scratch.cells.opaque[padded_idx] {
                    continue;
                }
                let local_byte = bytes[local_row + b * local_b];
                let n_sky = local_byte >> 4;
                let n_block = local_byte & 0x0f;
                if n_sky > scratch.sky[padded_idx] {
                    scratch.sky[padded_idx] = n_sky;
                }
                if n_block > scratch.cells.emission[padded_idx] {
                    scratch.cells.emission[padded_idx] = n_block;
                    if n_block > 1 {
                        has_halo_block_light = true;
                    }
                }
            }
        }
    }

    mark_opaque(&scratch.cells.opaque, &mut scratch.sky);
    propagate::<true>(
        &mut scratch.sky,
        &mut scratch.frontier,
        &mut scratch.unlit,
        &mut scratch.queue,
        budget,
        cancel,
    )?;
    if scratch.cells.has_emission || has_halo_block_light {
        mark_opaque_emission(&scratch.cells.opaque, &mut scratch.cells.emission);
        propagate::<false>(
            &mut scratch.cells.emission,
            &mut scratch.frontier,
            &mut scratch.unlit,
            &mut scratch.queue,
            budget,
            cancel,
        )?;
    }

    let mut packed = vec![0_u8; CHUNK_VOLUME];
    pack_center(&scratch.sky, &scratch.cells.emission, &mut packed);
    Ok(LightVolume {
        packed: packed.into_boxed_slice(),
        stamp: input.stamp.clone(),
    })
}

/// Boundary flag set of a cell whose six face neighbors all lie inside the volume.
const INTERIOR: u8 = 0x3f;

/// Offsets of a cell's six face neighbors inside the `2 * STRIDE_Y + 1` window centered on it.
const WINDOW_DOWN: usize = 0;
const WINDOW_X_NEG: usize = STRIDE_Y - 1;
const WINDOW_Z_NEG: usize = STRIDE_Y - STRIDE_Z;
const WINDOW_Z_POS: usize = STRIDE_Y + STRIDE_Z;
const WINDOW_X_POS: usize = STRIDE_Y + 1;
const WINDOW_UP: usize = 2 * STRIDE_Y;

/// Raises `slot` to `candidate` when that is brighter, reporting whether it changed.
#[inline]
fn relax(slot: &mut u8, candidate: u8) -> bool {
    if candidate > *slot {
        *slot = candidate;
        true
    } else {
        false
    }
}

/// Raises one boundary neighbor and queues it when the new level can still propagate.
#[expect(
    clippy::inline_always,
    reason = "the boundary blocks relax six neighbors per pop, so the call must fold in"
)]
#[inline(always)]
fn relax_neighbor(
    light: &mut [u8],
    queue: &mut [u16],
    len: &mut usize,
    neighbor: usize,
    candidate: u8,
) {
    if candidate > light[neighbor] {
        light[neighbor] = candidate;
        if candidate > 1 {
            queue[*len] = neighbor as u16;
            *len += 1;
        }
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "the bounded BFS keeps its boundary cases inline (docs/PLAN.md R1)"
)]
fn propagate<const PRESERVE_DOWN: bool>(
    light: &mut [u8],
    frontier: &mut [u8],
    unlit: &mut [u8],
    queue: &mut [u16],
    budget: LightingBudget,
    cancel: &CancelToken,
) -> Result<(), LightingError> {
    // Only cells that can still raise a neighbor enter the queue. A lit cell whose
    // neighbors are already at least as bright would be popped and discarded, so it
    // is charged to the step budget directly instead; the queue order and therefore
    // the number of effective steps are unchanged.
    // One pass classifies every cell: `unlit` feeds the binary frontier, and the two
    // reductions decide which frontier path runs and how many steps the skipped pops cost.
    let (mixed, lit_count) =
        light
            .iter()
            .zip(unlit.iter_mut())
            .fold((0_u8, 0_u32), |(mixed, lit), (&level, unlit)| {
                let masked = level & !OPAQUE_MARK;
                *unlit = u8::from(level == 0);
                (
                    mixed | u8::from(masked != 0 && masked != MAX_LIGHT),
                    lit + u32::from(masked > 1),
                )
            });
    if mixed == 0 {
        binary_frontier_into(light, frontier, unlit);
    } else {
        mixed_frontier_into::<PRESERVE_DOWN>(light, frontier);
    }
    // Flags are exactly 0 or 1, so eight of them read as one word whose set bytes are
    // the frontier cells, in index order.
    let mut len = 0_usize;
    for (chunk_index, chunk) in frontier.chunks_exact(8).enumerate() {
        let mut word = u64::from_le_bytes([
            chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
        ]);
        while word != 0 {
            let offset = usize::try_from(word.trailing_zeros() >> 3).unwrap_or(0);
            queue[len] = (chunk_index * 8 + offset) as u16;
            len += 1;
            word &= word - 1;
        }
    }
    let mut steps = (lit_count as usize) - len;
    if steps > budget.max_propagation_steps {
        return Err(LightingError::BudgetExceeded);
    }
    // Pushes only ever append, so a read cursor over the buffer is a FIFO without the
    // wraparound bookkeeping of a deque.
    let mut head = 0_usize;
    while head < len {
        let index = usize::from(queue[head]);
        head += 1;
        steps += 1;
        if steps > budget.max_propagation_steps {
            return Err(LightingError::BudgetExceeded);
        }
        if steps.is_multiple_of(1024) && cancel.is_cancelled() {
            return Err(LightingError::Cancelled);
        }
        if BOUNDARY_FLAGS[index] == INTERIOR {
            // One range check covers all six neighbors, and the fixed window offsets need
            // none of their own. Opaque neighbors carry `OPAQUE_MARK`, which no candidate
            // can exceed.
            let window_end = index + STRIDE_Y + 1;
            let window = &mut light[index - STRIDE_Y..window_end];
            // Queued cells always hold a level above one, so the attenuation never saturates.
            let level = window[STRIDE_Y] & !OPAQUE_MARK;
            debug_assert!(level > 1);
            let attenuated = level.wrapping_sub(1);
            let down = if PRESERVE_DOWN && level == MAX_LIGHT {
                MAX_LIGHT
            } else {
                attenuated
            };
            if attenuated > 1 {
                if relax(&mut window[WINDOW_DOWN], down) {
                    queue[len] = (index - STRIDE_Y) as u16;
                    len += 1;
                }
                if relax(&mut window[WINDOW_UP], attenuated) {
                    queue[len] = (index + STRIDE_Y) as u16;
                    len += 1;
                }
                if relax(&mut window[WINDOW_X_NEG], attenuated) {
                    queue[len] = (index - 1) as u16;
                    len += 1;
                }
                if relax(&mut window[WINDOW_X_POS], attenuated) {
                    queue[len] = (index + 1) as u16;
                    len += 1;
                }
                if relax(&mut window[WINDOW_Z_NEG], attenuated) {
                    queue[len] = (index - STRIDE_Z) as u16;
                    len += 1;
                }
                if relax(&mut window[WINDOW_Z_POS], attenuated) {
                    queue[len] = (index + STRIDE_Z) as u16;
                    len += 1;
                }
            } else {
                // A level of two only writes ones, and a level of one propagates nothing.
                relax(&mut window[WINDOW_DOWN], down);
                relax(&mut window[WINDOW_UP], attenuated);
                relax(&mut window[WINDOW_X_NEG], attenuated);
                relax(&mut window[WINDOW_X_POS], attenuated);
                relax(&mut window[WINDOW_Z_NEG], attenuated);
                relax(&mut window[WINDOW_Z_POS], attenuated);
            }
        } else {
            let level = light[index] & !OPAQUE_MARK;
            let attenuated = level.wrapping_sub(1);
            let down = if PRESERVE_DOWN && level == MAX_LIGHT {
                MAX_LIGHT
            } else {
                attenuated
            };
            let flags = BOUNDARY_FLAGS[index];
            if flags & (1 << 0) != 0 {
                relax_neighbor(light, queue, &mut len, index - STRIDE_Y, down);
            }
            if flags & (1 << 1) != 0 {
                relax_neighbor(light, queue, &mut len, index + STRIDE_Y, attenuated);
            }
            if flags & (1 << 2) != 0 {
                relax_neighbor(light, queue, &mut len, index - 1, attenuated);
            }
            if flags & (1 << 3) != 0 {
                relax_neighbor(light, queue, &mut len, index + 1, attenuated);
            }
            if flags & (1 << 4) != 0 {
                relax_neighbor(light, queue, &mut len, index - STRIDE_Z, attenuated);
            }
            if flags & (1 << 5) != 0 {
                relax_neighbor(light, queue, &mut len, index + STRIDE_Z, attenuated);
            }
        }
    }
    Ok(())
}

/// Frontier flags when lit cells hold mixed levels.
///
/// A row resolves its candidate levels once, then tests each of the six shifted neighbor
/// reads as a slice loop so the whole row vectorizes. The directions a volume face does
/// not have are skipped per row, and the two row ends skip the X directions.
fn mixed_frontier_into<const PRESERVE_DOWN: bool>(light: &[u8], frontier: &mut [u8]) {
    let mut masked = [0_u8; PADDED_EDGE];
    let mut attenuated = [0_u8; PADDED_EDGE];
    let mut down = [0_u8; PADDED_EDGE];
    for y in 0..PADDED_EDGE {
        for z in 0..PADDED_EDGE {
            let row = (y * PADDED_EDGE + z) * PADDED_EDGE;
            let cells = &light[row..row + PADDED_EDGE];
            for (x, &level) in cells.iter().enumerate() {
                let level = level & !OPAQUE_MARK;
                masked[x] = level;
                attenuated[x] = level.wrapping_sub(1);
                down[x] = if PRESERVE_DOWN && level == MAX_LIGHT {
                    MAX_LIGHT
                } else {
                    attenuated[x]
                };
            }
            let mut raise = [false; PADDED_EDGE];
            if y > 0 {
                let neighbor = &light[row - STRIDE_Y..][..PADDED_EDGE];
                for (flag, (candidate, &level)) in
                    raise.iter_mut().zip(down.iter().zip(neighbor))
                {
                    *flag |= *candidate > level;
                }
            }
            if y < PADDED_EDGE - 1 {
                let neighbor = &light[row + STRIDE_Y..][..PADDED_EDGE];
                for (flag, (candidate, &level)) in
                    raise.iter_mut().zip(attenuated.iter().zip(neighbor))
                {
                    *flag |= *candidate > level;
                }
            }
            if z > 0 {
                let neighbor = &light[row - STRIDE_Z..][..PADDED_EDGE];
                for (flag, (candidate, &level)) in
                    raise.iter_mut().zip(attenuated.iter().zip(neighbor))
                {
                    *flag |= *candidate > level;
                }
            }
            if z < PADDED_EDGE - 1 {
                let neighbor = &light[row + STRIDE_Z..][..PADDED_EDGE];
                for (flag, (candidate, &level)) in
                    raise.iter_mut().zip(attenuated.iter().zip(neighbor))
                {
                    *flag |= *candidate > level;
                }
            }
            for (flag, (candidate, &level)) in
                raise[..PADDED_EDGE - 1].iter_mut().zip(attenuated.iter().zip(&cells[1..]))
            {
                *flag |= *candidate > level;
            }
            for (flag, (candidate, &level)) in
                raise[1..].iter_mut().zip(attenuated[1..].iter().zip(cells))
            {
                *flag |= *candidate > level;
            }
            let out = &mut frontier[row..row + PADDED_EDGE];
            for (flag, (&raise, &level)) in out.iter_mut().zip(raise.iter().zip(masked.iter())) {
                *flag = u8::from(raise) & u8::from(level > 1);
            }
        }
    }
}

/// Frontier flags when every lit cell holds `MAX_LIGHT`, as after direct sky seeding.
///
/// Any candidate a lit cell offers exceeds an unlit level, so a lit cell is a frontier
/// cell exactly when some face neighbor is non-opaque and unlit. The neighbor test is
/// expressed as shifted slice ORs so it vectorizes instead of decoding coordinates per cell.
fn binary_frontier_into(light: &[u8], reach: &mut [u8], unlit: &[u8]) {
    reach.fill(0);
    or_shifted(reach, unlit, STRIDE_Y);
    for slab in 0..PADDED_EDGE {
        let range = slab * STRIDE_Y..(slab + 1) * STRIDE_Y;
        or_shifted(&mut reach[range.clone()], &unlit[range], STRIDE_Z);
    }
    for row in 0..PADDED_EDGE * PADDED_EDGE {
        let range = row * PADDED_EDGE..(row + 1) * PADDED_EDGE;
        or_shifted(&mut reach[range.clone()], &unlit[range], 1);
    }
    for (flag, &level) in reach.iter_mut().zip(light) {
        *flag &= u8::from((level & !OPAQUE_MARK) == MAX_LIGHT);
    }
}

/// Marks each cell whose neighbor at `+shift` or `-shift` inside the block is set.
fn or_shifted(target: &mut [u8], source: &[u8], shift: usize) {
    let len = target.len();
    for (flag, &neighbor) in target[..len - shift].iter_mut().zip(&source[shift..]) {
        *flag |= neighbor;
    }
    for (flag, &neighbor) in target[shift..].iter_mut().zip(&source[..len - shift]) {
        *flag |= neighbor;
    }
}

#[cfg(test)]
#[inline]
pub(crate) fn padded_index(pos: [i64; 3]) -> usize {
    let [x, y, z] = pos.map(|value| usize::try_from(value + 1).unwrap_or(0));
    voxy_core::padded_index(x, y, z)
}
