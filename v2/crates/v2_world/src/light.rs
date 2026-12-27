//! Light of the sky and of glowing blocks, 0 to 15 in every cell that is not opaque. It exists only
//! where a window has been entered.

use crate::{BlockRegistry, CHUNK_SIZE, CHUNK_VOLUME, Chunk, ChunkPos, VoxelWorld};
use std::collections::VecDeque;
use std::sync::Arc;
use v2_math::IVec3;

/// Under the open sky, with nothing glowing nearby.
pub const DAYLIGHT: u8 = 0xf0;
const FULL: u8 = 15;
/// Light goes at most this far before nothing is left of it.
const REACH: i32 = FULL as i32;
const SIZE: i32 = CHUNK_SIZE as i32;

/// A cell that takes no light.
const BLOCKED: u8 = 0x80;

/// Cells of a box and of a shell around it, whose light is given.
struct Cells {
    lo: IVec3,
    size: [usize; 3],
    /// `BLOCKED` with the light that the block gives off.
    blocks: Vec<u8>,
    sky: Vec<u8>,
    glow: Vec<u8>,
}

impl Cells {
    /// For a box between two blocks. Until it is known otherwise, everything is closed.
    fn new(lo: IVec3, hi: IVec3) -> Self {
        let size = [hi.x - lo.x, hi.y - lo.y, hi.z - lo.z].map(|n| n as usize + 3);
        let count = size.iter().product();
        Self {
            lo: lo - IVec3::splat(1),
            size,
            blocks: vec![BLOCKED; count],
            sky: vec![0; count],
            glow: vec![0; count],
        }
    }

    fn at(&self, x: usize, y: usize, z: usize) -> usize {
        x + self.size[0] * (z + self.size[2] * y)
    }

    /// Steps to the neighbours, the one below first.
    fn steps(&self) -> [isize; 6] {
        let (z, y) = (self.size[0], self.size[0] * self.size[2]);
        let (z, y) = (z as isize, y as isize);
        [-y, y, -1, 1, -z, z]
    }

    /// The part of a chunk that lies in the box: rows of the chunk with where they begin here.
    fn rows(&self, pos: ChunkPos, mut visit: impl FnMut(usize, usize, usize)) {
        let from = pos.origin_world() - self.lo;
        let clip = |from: i32, size: usize| {
            let end = (size as i32 - from).min(SIZE);
            (-from).max(0)..end.max(0)
        };
        let xs = clip(from.x, self.size[0]);
        if xs.is_empty() {
            return;
        }
        for y in clip(from.y, self.size[1]) {
            for z in clip(from.z, self.size[2]) {
                let here = [from.x + xs.start, from.y + y, from.z + z].map(|n| n as usize);
                let there = Chunk::idx(xs.start as usize, y as usize, z as usize);
                visit(there, self.at(here[0], here[1], here[2]), xs.len());
            }
        }
    }

    fn read(&mut self, pos: ChunkPos, chunk: &Chunk, kinds: &[u8]) {
        let mut rows = Vec::new();
        self.rows(pos, |there, here, count| rows.push((there, here, count)));
        for (there, here, count) in rows {
            let blocks = &chunk.blocks()[there..there + count];
            for (cell, block) in self.blocks[here..].iter_mut().zip(blocks) {
                *cell = kinds.get(block.0 as usize).copied().unwrap_or(0);
            }
            if let Some(light) = &chunk.light {
                for (i, light) in light[there..there + count].iter().enumerate() {
                    self.sky[here + i] = light >> 4;
                    self.glow[here + i] = light & 15;
                }
            }
        }
    }

    /// Finds the light inside of the shell anew.
    fn solve(&mut self) {
        let [w, h, d] = self.size;
        let layer = w * d;
        let mut sky = VecDeque::new();
        let mut glow = VecDeque::new();
        let is_shell = |x: usize, y: usize, z: usize| {
            x == 0 || y == 0 || z == 0 || x == w - 1 || y == h - 1 || z == d - 1
        };
        for y in (0..h).rev() {
            for z in 0..d {
                for x in 0..w {
                    let i = self.at(x, y, z);
                    if is_shell(x, y, z) {
                        self.blocks[i] = BLOCKED;
                        for (light, queue) in [(&self.sky, &mut sky), (&self.glow, &mut glow)] {
                            if light[i] > 1 {
                                queue.push_back(i);
                            }
                        }
                        continue;
                    }
                    let block = self.blocks[i];
                    self.glow[i] = block & 15;
                    if self.glow[i] > 1 {
                        glow.push_back(i);
                    }
                    let is_open = block & BLOCKED == 0 && self.sky[i + layer] == FULL;
                    self.sky[i] = if is_open { FULL } else { 0 };
                }
            }
        }
        // Of the open sky only what stands next to a shadow has anything to give.
        for y in 1..h - 1 {
            for z in 1..d - 1 {
                for x in 1..w - 1 {
                    let i = self.at(x, y, z);
                    let sides = [i - 1, i + 1, i - w, i + w];
                    let is_dark = |&n: &usize| self.sky[n] < FULL - 1;
                    if self.sky[i] == FULL && sides.iter().any(is_dark) {
                        sky.push_back(i);
                    }
                }
            }
        }
        let steps = self.steps();
        spread(&self.blocks, &mut self.sky, sky, steps);
        spread(&self.blocks, &mut self.glow, glow, steps);
    }
}

/// Passes light on until nobody gets more.
fn spread(blocks: &[u8], light: &mut [u8], mut queue: VecDeque<usize>, steps: [isize; 6]) {
    while let Some(i) = queue.pop_front() {
        let next = light[i].saturating_sub(1);
        for step in steps {
            let Some(n) = i.checked_add_signed(step).filter(|&n| n < light.len()) else {
                continue;
            };
            if light[n] < next && blocks[n] & BLOCKED == 0 {
                light[n] = next;
                queue.push_back(n);
            }
        }
    }
}

/// What light meets, by the number of a block.
fn kinds(blocks: &BlockRegistry) -> Vec<u8> {
    let kind = |id| {
        let def = blocks.get(id);
        let blocked = def.opaque && !def.clear;
        def.light.min(FULL) | if blocked { BLOCKED } else { 0 }
    };
    blocks.ids().map(kind).collect()
}

impl VoxelWorld {
    /// Light at a block as `[sky, glow]`, 0 to 15 each. Without a window it is always day.
    pub fn light_at(&self, p: IVec3) -> [u8; 2] {
        let (pos, x, y, z) = ChunkPos::from_block(p);
        let light = self.chunk(pos).and_then(|c| c.light.as_ref());
        let light = light.map_or(DAYLIGHT, |light| light[Chunk::idx(x, y, z)]);
        [light >> 4, light & 15]
    }

    /// The light between two blocks will have to be found again.
    pub(crate) fn unlight(&mut self, lo: IVec3, hi: IVec3) {
        let (mut lo, mut hi) = (lo, hi);
        // One region instead of two of which one would need the light of the other.
        let near = |lo: i32, hi: i32, from: i32, to: i32| {
            from <= hi + 2 * REACH + 1 && to >= lo - 2 * REACH - 1
        };
        while let Some(i) = self
            .unlit
            .iter()
            .position(|(from, to)| near(lo.x, hi.x, from.x, to.x) && near(lo.z, hi.z, from.z, to.z))
        {
            let (from, to) = self.unlit.swap_remove(i);
            lo = IVec3::new(lo.x.min(from.x), lo.y.min(from.y), lo.z.min(from.z));
            hi = IVec3::new(hi.x.max(to.x), hi.y.max(to.y), hi.z.max(to.z));
        }
        self.unlit.push((lo, hi));
    }

    /// Brings the light up to date after edits.
    pub fn relight(&mut self) {
        let Some((from, to)) = self.lit_box() else {
            return self.unlit.clear();
        };
        for (lo, hi) in std::mem::take(&mut self.unlit) {
            // Light from the sky falls down as far as it likes.
            let lo = IVec3::new(
                (lo.x - REACH).max(from.x),
                from.y,
                (lo.z - REACH).max(from.z),
            );
            let hi = IVec3::new(
                (hi.x + REACH).min(to.x),
                (hi.y + REACH).min(to.y),
                (hi.z + REACH).min(to.z),
            );
            if lo.x <= hi.x && lo.y <= hi.y && lo.z <= hi.z {
                self.light(lo, hi);
            }
        }
    }

    pub(crate) fn light_all(&mut self) {
        if let Some((lo, hi)) = self.lit_box() {
            self.light(lo, hi);
        }
    }

    /// First and last block of the window.
    fn lit_box(&self) -> Option<(IVec3, IVec3)> {
        let (lo, hi) = self.window()?.ends();
        let is_empty = lo.x > hi.x || lo.y > hi.y;
        let last = hi.origin_world() + IVec3::splat(SIZE - 1);
        (!is_empty).then_some((lo.origin_world(), last))
    }

    /// Finds the light between two blocks anew. What is around them stays as it is.
    fn light(&mut self, lo: IVec3, hi: IVec3) {
        let kinds = kinds(&self.blocks);
        let mut cells = Cells::new(lo, hi);
        let one = IVec3::splat(1);
        let near: Vec<_> = self
            .chunks_between(lo - one, hi + one)
            .map(|(pos, _)| pos)
            .collect();
        for &pos in &near {
            if let Some(chunk) = self.chunks.get(&pos) {
                cells.read(pos, chunk, &kinds);
            }
        }
        let is_top = self.lit_box().is_some_and(|(_, top)| top.y == hi.y);
        if is_top {
            let top = cells.at(0, cells.size[1] - 1, 0);
            cells.sky[top..].fill(FULL);
        }
        cells.solve();

        for pos in near {
            let Some(chunk) = self.chunks.get(&pos) else {
                continue;
            };
            let old = chunk.light.as_deref();
            let mut light = old.copied().unwrap_or([0; CHUNK_VOLUME]);
            cells.rows(pos, |there, here, count| {
                for i in 0..count {
                    light[there + i] = cells.sky[here + i] << 4 | cells.glow[here + i];
                }
            });
            if old != Some(&light) {
                self.keep_light(pos, light);
            }
        }
    }

    fn keep_light(&mut self, pos: ChunkPos, light: [u8; CHUNK_VOLUME]) {
        let epoch = self.next_epoch();
        let Some(chunk) = self.chunks.get_mut(&pos) else {
            return;
        };
        let chunk = Arc::make_mut(chunk);
        let old = chunk.light.replace(Box::new(light));
        let light = chunk.light.as_deref();
        chunk.epoch = epoch;
        chunk.dirty = true;
        // A face shows the light in front of it, which can be in the next chunk.
        let last = CHUNK_SIZE - 1;
        let is_other = |x, y, z| {
            let i = Chunk::idx(x, y, z);
            old.as_deref().map(|l| l[i]) != light.map(|l| l[i])
        };
        let is_side_new = |at: &dyn Fn(usize, usize) -> [usize; 3]| {
            let mut cells =
                (0..CHUNK_VOLUME / CHUNK_SIZE).map(|i| at(i % CHUNK_SIZE, i / CHUNK_SIZE));
            cells.any(|[x, y, z]| is_other(x, y, z))
        };
        let sides = [
            ([-1, 0, 0], is_side_new(&|a, b| [0, a, b])),
            ([1, 0, 0], is_side_new(&|a, b| [last, a, b])),
            ([0, -1, 0], is_side_new(&|a, b| [a, 0, b])),
            ([0, 1, 0], is_side_new(&|a, b| [a, last, b])),
            ([0, 0, -1], is_side_new(&|a, b| [a, b, 0])),
            ([0, 0, 1], is_side_new(&|a, b| [a, b, last])),
        ];
        for ([x, y, z], is_new) in sides {
            if is_new {
                self.renew(ChunkPos::new(pos.x + x, pos.y + y, pos.z + z));
            }
        }
    }
}
