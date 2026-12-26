//! Spatial hash grid over segment cells and candidate pair enumeration.
//!
//! Split out of `contact.rs` (plan step B4) with unchanged bodies.

use super::*;

// An injective 96-bit cell key retains signed coordinates while avoiding
// the array hash's length prefix in the self-contact broad phase.
pub(in crate::hair) fn cell_key(cell: [i32; 3]) -> (u64, u32) {
    (
        (u64::from(cell[0] as u32) << 32) | u64::from(cell[1] as u32),
        cell[2] as u32,
    )
}

pub(in crate::hair) type SegmentId = (usize, usize);
pub(super) type ContactGrid = HashMap<(u64, u32), Vec<(SegmentId, [i32; 3])>>;

// Preserve lexicographic pair order while sorting compact integer keys.
pub(super) fn sort_contact_pairs(pairs: &mut [(SegmentId, SegmentId)]) {
    if pairs.len() < 128 {
        pairs.sort_unstable();
        return;
    }
    let (mut rod_max, mut segment_max) = (0usize, 0usize);
    for &(a, b) in pairs.iter() {
        rod_max = rod_max.max(a.0).max(b.0);
        segment_max = segment_max.max(a.1).max(b.1);
    }
    let rod_bits = (usize::BITS - rod_max.leading_zeros()).max(1);
    let segment_bits = (usize::BITS - segment_max.leading_zeros()).max(1);
    if 2 * (rod_bits + segment_bits) > 64 {
        pairs.sort_unstable();
        return;
    }
    let mut keys: Vec<u64> = pairs
        .iter()
        .map(|&(a, b)| {
            (((((a.0 as u64) << segment_bits) | a.1 as u64) << rod_bits | b.0 as u64)
                << segment_bits)
                | b.1 as u64
        })
        .collect();
    keys.sort_unstable();
    let rod_mask = (1u64 << rod_bits) - 1;
    let segment_mask = (1u64 << segment_bits) - 1;
    for (pair, mut key) in pairs.iter_mut().zip(keys) {
        let ib = (key & segment_mask) as usize;
        key >>= segment_bits;
        let rb = (key & rod_mask) as usize;
        key >>= rod_bits;
        let ia = (key & segment_mask) as usize;
        key >>= segment_bits;
        *pair = ((key as usize, ia), (rb, ib));
    }
}

pub(in crate::hair) fn unique_cell_pairs(grid: &ContactGrid) -> Vec<(SegmentId, SegmentId)> {
    unique_cell_pairs_filtered(grid, |_| true)
}
pub(super) fn unique_cell_pairs_filtered(
    grid: &ContactGrid,
    mut keep: impl FnMut((SegmentId, SegmentId)) -> bool,
) -> Vec<(SegmentId, SegmentId)> {
    let mut pairs = Vec::with_capacity(grid.len().saturating_mul(2));
    visit_pairs(grid, |pair| {
        if keep(pair) {
            pairs.push(pair);
        }
    });
    sort_contact_pairs(&mut pairs);
    pairs
}

// Dense segment numbers follow (rod, segment) order. Bucket by the first
// endpoint and sort only the second, avoiding a global sort of expanded pairs.
pub(super) fn projection_rows(grid: &ContactGrid, offsets: &[usize]) -> Vec<Vec<u16>> {
    let mut rows = vec![Vec::new(); *offsets.last().unwrap()];
    visit_pairs(grid, |((ra, ia), (rb, ib))| {
        rows[offsets[ra] + ia].push(u16::try_from(offsets[rb] + ib).unwrap());
    });
    for row in &mut rows {
        row.sort_unstable();
    }
    rows
}

fn visit_pairs(grid: &ContactGrid, mut visit: impl FnMut((SegmentId, SegmentId))) {
    for (&key, entries) in grid {
        for a in 0..entries.len() {
            for b in a + 1..entries.len() {
                let owner = std::array::from_fn(|axis| entries[a].1[axis].max(entries[b].1[axis]));
                if cell_key(owner) != key {
                    continue;
                }
                let mut pair = (entries[a].0, entries[b].0);
                if pair.0 > pair.1 {
                    pair = (pair.1, pair.0);
                }
                if pair.0.0 == pair.1.0 && pair.0.1.abs_diff(pair.1.1) <= 2 {
                    continue;
                }
                visit(pair);
            }
        }
    }
}

#[cfg(test)]
pub(super) fn candidate_cell_pairs(grid: &ContactGrid) -> Vec<(SegmentId, SegmentId)> {
    let mut pairs = Vec::new();
    for (&key, entries) in grid {
        let cell = [
            (key.0 >> 32) as u32 as i32,
            key.0 as u32 as i32,
            key.1 as i32,
        ];
        for a in 0..entries.len() {
            for b in a + 1..entries.len() {
                let mut pair = (entries[a].0, entries[b].0);
                if pair.0.0 == pair.1.0 && pair.0.1.abs_diff(pair.1.1) <= 2 {
                    continue;
                }
                // Reject duplicate cells axis by axis before packing a new key.
                // The first shared integer cell remains the sole pair owner.
                if (0..3).any(|axis| entries[a].1[axis].max(entries[b].1[axis]) != cell[axis]) {
                    continue;
                }
                if pair.0 > pair.1 {
                    pair = (pair.1, pair.0);
                }
                pairs.push(pair);
            }
        }
    }
    pairs.sort_unstable();
    pairs
}

#[test]
fn row_order_matches_global_sort_with_mixed_lengths() {
    let mut grid = ContactGrid::new();
    let offsets = [0, 8, 11, 30, 35];
    let mut ids = Vec::new();
    for (rod, bounds) in offsets.windows(2).enumerate() {
        for seg in 0..bounds[1] - bounds[0] {
            ids.push((rod, seg));
            for x in -1..=1 {
                grid.entry(cell_key([x, 0, 1]))
                    .or_default()
                    .insert(0, ((rod, seg), [-1, 0, 1]));
            }
        }
    }
    let mut actual = Vec::new();
    for (a, row) in projection_rows(&grid, &offsets).into_iter().enumerate() {
        for b in row {
            actual.push((ids[a], ids[b as usize]));
        }
    }
    assert_eq!(actual, candidate_cell_pairs(&grid));
}

// Two cumulative masks per axis describe intervals that start no later
// than a cell and intervals that end no earlier. Their intersection gives
// exactly the pairs sharing at least one grid cell. Consume in segment
// order without materializing pairs or reordering sequential projections.
pub(super) struct CellMasks {
    start: [Vec<u64>; 3],
    end: [Vec<u64>; 3],
    low: [i32; 3],
    words: usize,
}

pub(super) type CellBox = ([i32; 3], [i32; 3]);

impl CellMasks {
    pub(super) fn new(boxes: &[CellBox]) -> Option<Self> {
        Self::plan(boxes).map(|populate| populate())
    }

    // A narrower parallel search may finish without ever falling back to
    // the original cells. Check their limits up front and allocate only
    // if they are actually visited.
    pub(super) fn plan(boxes: &[CellBox]) -> Option<impl FnOnce() -> Self + '_> {
        let &(mut low, mut high) = boxes.first()?;
        if boxes.len() > 16384 {
            return None;
        }
        for &(a, b) in boxes {
            for k in 0..3 {
                low[k] = low[k].min(a[k]);
                high[k] = high[k].max(b[k]);
            }
        }
        // Keep sparse worlds and pathological coordinate ranges on the
        // hash grid. Widen before subtracting potentially saturated cells.
        let span = std::array::from_fn::<_, 3, _>(|k| i64::from(high[k]) - i64::from(low[k]) + 1);
        if span.iter().any(|&n| n > 256) {
            return None;
        }
        Some(move || Self::populate(boxes, low, span))
    }

    fn populate(boxes: &[CellBox], low: [i32; 3], span: [i64; 3]) -> Self {
        let words = boxes.len().div_ceil(64);
        let mut start = span.map(|n| vec![0u64; words * n as usize]);
        let mut end = start.clone();
        for (i, &(a, b)) in boxes.iter().enumerate() {
            let bit = 1u64 << (i % 64);
            for k in 0..3 {
                start[k][(a[k] - low[k]) as usize * words + i / 64] |= bit;
                end[k][(b[k] - low[k]) as usize * words + i / 64] |= bit;
            }
        }
        // Cumulative bitsets across the bins. The words within a row
        // are independent, including when the final word is incomplete.
        fn accumulate<'a>(rows: impl Iterator<Item = &'a mut [u64]>) {
            rows.reduce(|previous, row| {
                for (dst, src) in row.iter_mut().zip(previous) {
                    *dst |= *src;
                }
                row
            });
        }
        for k in 0..3 {
            accumulate(start[k].chunks_exact_mut(words));
            accumulate(end[k].chunks_exact_mut(words).rev());
        }
        Self {
            start,
            end,
            low,
            words,
        }
    }

    pub(super) fn visit(
        &self,
        ids: &[SegmentId],
        boxes: &[CellBox],
        pair: impl FnMut(usize, usize),
    ) {
        self.visit_rows(ids, boxes, 0..ids.len(), pair);
    }

    pub(super) fn visit_rows(
        &self,
        ids: &[SegmentId],
        boxes: &[CellBox],
        rows: std::ops::Range<usize>,
        mut pair: impl FnMut(usize, usize),
    ) {
        for a in rows {
            let (min, max) = boxes[a];
            let first = (a + 1) / 64;
            let range = |k: usize| {
                let i = (max[k] - self.low[k]) as usize * self.words;
                let j = (min[k] - self.low[k]) as usize * self.words;
                (
                    &self.start[k][i..i + self.words],
                    &self.end[k][j..j + self.words],
                )
            };
            let (sx, ex) = range(0);
            let (sy, ey) = range(1);
            let (sz, ez) = range(2);
            let mut keep = u64::MAX << ((a + 1) % 64);
            for word in first..self.words {
                let mut bits =
                    sx[word] & ex[word] & sy[word] & ey[word] & sz[word] & ez[word] & keep;
                keep = u64::MAX;
                while bits != 0 {
                    let b = word * 64 + bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    if b > a + 2 || ids[a].0 != ids[b].0 {
                        pair(a, b);
                    }
                }
            }
        }
    }
}

#[test]
fn cell_masks_preserve_pairs_across_words_and_overlapping_cells() {
    let mut ids = Vec::new();
    let mut boxes = Vec::new();
    let mut grid = ContactGrid::new();
    for r in 0..37 {
        for i in 0..3 + r % 9 {
            let min = [r as i32 % 5 - 3, i as i32 % 4 - 2, -2];
            let max = [min[0] + 2, min[1] + 1, 0];
            ids.push((r, i));
            boxes.push((min, max));
            for x in min[0]..=max[0] {
                for y in min[1]..=max[1] {
                    for z in min[2]..=max[2] {
                        grid.entry(cell_key([x, y, z]))
                            .or_default()
                            .push(((r, i), min));
                    }
                }
            }
        }
    }
    let masks = CellMasks::new(&boxes).unwrap();
    let mut actual = Vec::new();
    masks.visit(&ids, &boxes, |a, b| actual.push((ids[a], ids[b])));
    assert_eq!(actual, candidate_cell_pairs(&grid));
    boxes[0].0[0] = i32::MIN;
    assert!(CellMasks::new(&boxes).is_none());
}
