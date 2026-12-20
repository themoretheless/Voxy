//! Parallel read-only rejection for the ordered strand projection.
//!
//! A segment stays within a ball of radius `margin` about its original
//! centreline if both endpoints do. A separating plane with more than
//! `separation + 2 * margin` of clearance then remains separating after
//! any sequence of projections. Check this invariant after every move.

use super::*;

struct Segment {
    points: [V; 2],
    low: V,
    high: V,
}

impl Segment {
    #[expect(
        clippy::needless_bitwise_bool,
        reason = "one branch for all six interval comparisons"
    )]
    fn may_touch(&self, other: &Self, limit: f64) -> bool {
        let overlap = (0..3).fold(true, |ok, k| {
            ok & (self.low[k] <= other.high[k]) & (other.low[k] <= self.high[k])
        });
        let [a, b] = self.points;
        let [c, d] = other.points;
        // This test rejects only on distance between the two infinite
        // lines, including its near-parallel and roundoff guards.
        overlap && segment_pair_within(a, b, c, d, limit).is_some()
    }
}

// Keep the ordered simulation grid as the outer contract. Within it,
// quantize the *expanded* endpoint intervals. A monotone quantizer
// cannot separate overlapping closed intervals. The original boxes
// still determine eligibility and recovery after the first large move.
fn fine_intervals(segments: &[Segment]) -> Vec<CellBox> {
    let mut lower = segments[0].low;
    let mut upper = segments[0].high;
    for s in segments {
        for k in 0..3 {
            lower[k] = lower[k].min(s.low[k]);
            upper[k] = upper[k].max(s.high[k]);
        }
    }
    let scale: V = std::array::from_fn(|k| 255. / (upper[k] - lower[k]).max(1e-9));
    let quantize = |p: V| std::array::from_fn(|k| ((p[k] - lower[k]) * scale[k]) as i32);
    segments
        .iter()
        .map(|s| (quantize(s.low), quantize(s.high)))
        .collect()
}

pub(super) struct Candidates {
    snapshot: Vec<Segment>,
    margin: f64,
    batches: Vec<Vec<(u16, u16)>>,
}

impl Candidates {
    pub(super) fn collect(
        ids: &[SegmentId],
        boxes: &[CellBox],
        rods: &[HairRod],
        separation: f64,
        project: bool,
        workers: usize,
    ) -> Option<Self> {
        if workers < 2 || ids.len() < 2048 {
            return None;
        }
        if u16::try_from(ids.len()).is_err() {
            return None;
        }
        let margin = if project { 3. * separation } else { 0. };
        // Include slack for translated coordinates and arithmetic on the
        // endpoints. Limit the fast path to ordinary simulation scales.
        let limit = separation + 2. * margin + 1e-9;
        let mut snapshot = Vec::with_capacity(ids.len());
        for &(r, i) in ids {
            let a = rods[r].x[i];
            let b = rods[r].x[i + 1];
            if !(0..3).all(|k| a[k].abs() < 1e4 && b[k].abs() < 1e4) {
                return None;
            }
            snapshot.push(Segment {
                points: [a, b],
                low: std::array::from_fn(|k| a[k].min(b[k]) - limit),
                high: std::array::from_fn(|k| a[k].max(b[k])),
            });
        }
        // A dense knot can have quadratically many witnesses. Bound scratch
        // storage per batch and use the streaming grid for that case.
        const ROWS: usize = 64;
        const MAX_PAIRS: usize = ROWS * 128;
        let intervals = fine_intervals(&snapshot);
        let fine = CellMasks::new(&intervals)?;
        let mut batches = vec![Vec::new(); ids.len().div_ceil(ROWS)];
        let jobs = std::sync::Mutex::new(batches.iter_mut().enumerate());
        let process = || {
            loop {
                let Some((j, pairs)) = jobs.lock().unwrap().next() else {
                    break;
                };
                let rows = j * ROWS..((j + 1) * ROWS).min(ids.len());
                fine.visit_rows(ids, &intervals, rows, |a, b| {
                    if pairs.len() < MAX_PAIRS
                        && snapshot[a].may_touch(&snapshot[b], limit)
                        && (0..3).all(|k| {
                            boxes[a].0[k] <= boxes[b].1[k] && boxes[b].0[k] <= boxes[a].1[k]
                        })
                    {
                        pairs.push((a as u16, b as u16));
                    }
                });
            }
        };
        std::thread::scope(|scope| {
            for _ in 1..workers.min(16) {
                scope.spawn(process);
            }
            process();
        });
        if batches.iter().any(|batch| batch.len() == MAX_PAIRS) {
            return None;
        }
        Some(Self {
            snapshot,
            margin,
            batches,
        })
    }

    pub(super) fn visit_ordered(
        &self,
        grid: impl FnOnce() -> CellMasks,
        ids: &[SegmentId],
        boxes: &[CellBox],
        mut visit: impl FnMut(usize, usize) -> bool,
    ) {
        for &(a, b) in self.batches.iter().flatten() {
            let (a, b) = (usize::from(a), usize::from(b));
            if !visit(a, b) {
                // Resume strictly after this projection using the original
                // coarse cells and the current bounds. Never replay an impulse.
                grid().visit_rows(ids, boxes, a..ids.len(), |i, j| {
                    if (i, j) > (a, b) {
                        visit(i, j);
                    }
                });
                break;
            }
        }
    }

    pub(super) fn contains(&self, index: usize, (r, i): SegmentId, rods: &[HairRod]) -> bool {
        // These are exactly the two particles touched by project(). They
        // are also the moving endpoints of both adjacent segments.
        (0..2).all(|j| {
            let delta = sub(rods[r].x[i + j], self.snapshot[index].points[j]);
            dot(delta, delta) <= self.margin * self.margin
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<HairRod> {
        // Alternate crossing and parallel neighbours. Include exact
        // coincidence, near misses, shared-plane contacts and empty cells.
        let mut rods = Vec::new();
        for i in 0..512 {
            let x = (i % 32) as f64 * 0.015;
            let y = (i / 32) as f64 * 0.015;
            let z = 0.000024 * (i % 7) as f64;
            for (dx, dy, z) in [
                (1., 0., 0.),
                if i % 2 == 0 { (0., 1., z) } else { (1., 0., z) },
            ] {
                let points = [-0.004, -0.001, 0.003].map(|s| [x + dx * s, y + dy * s, z]);
                rods.push(HairRod::new(points.to_vec(), Default::default()).unwrap());
            }
        }
        rods
    }

    #[test]
    fn fine_bins_keep_closed_boundaries_across_words_and_large_translations() {
        let mut snapshot = Vec::new();
        for i in 0..374 {
            // Degenerate Z and alternating interval lengths. Several
            // pairs touch at exactly one coordinate. Scramble row order.
            let t = f64::from(i * 311 % 374);
            let low = [9998. + t / 4096., -0.25 - t / 65536., 0.];
            let high = [low[0] + f64::from(i % 23) / 4096., low[1] + 0.00016, 0.];
            snapshot.push(Segment {
                points: [low, high],
                low,
                high,
            });
        }
        let ids: Vec<_> = (0..snapshot.len()).map(|i| (i, 0)).collect();
        let fine = fine_intervals(&snapshot);
        let masks = CellMasks::new(&fine).unwrap();
        let mut expected = Vec::new();
        let mut actual = Vec::new();
        let overlaps = |i: usize, j: usize| {
            (0..3).all(|k| {
                snapshot[i].low[k] <= snapshot[j].high[k]
                    && snapshot[j].low[k] <= snapshot[i].high[k]
            })
        };
        for i in 0..ids.len() {
            for j in i + 1..ids.len() {
                if overlaps(i, j) {
                    expected.push((i, j));
                }
            }
        }
        masks.visit(&ids, &fine, |i, j| {
            if overlaps(i, j) {
                actual.push((i, j));
            }
        });
        assert!(actual.len() > ids.len());
        assert_eq!(actual, expected);
    }

    #[test]
    fn parallel_rejection_preserves_projection_and_refresh_order() {
        let mut one = fixture();
        let mut many = one.clone();
        let radius = 4e-5;
        let a = project_strands(&mut one, radius, 1);
        let b = project_strands(&mut many, radius, 4);
        assert!(a.len() > 100);
        assert_eq!(
            serde_json::to_vec(&a).unwrap(),
            serde_json::to_vec(&b).unwrap()
        );
        for (u, v) in one.iter().zip(&many) {
            assert_eq!(u.positions(), v.positions());
            assert_eq!(
                serde_json::to_vec(&u.contacts).unwrap(),
                serde_json::to_vec(&v.contacts).unwrap()
            );
        }
        let c = refresh_strand_responses_with_workers(&mut one, radius, &a, 1);
        let d = refresh_strand_responses_with_workers(&mut many, radius, &b, 4);
        assert!(!c.is_empty());
        assert_eq!(
            serde_json::to_vec(&c).unwrap(),
            serde_json::to_vec(&d).unwrap()
        );
    }

    #[test]
    fn escaping_endpoint_resumes_at_the_next_cell_pair() {
        let mut rods = fixture();
        let ids: Vec<_> = (0..rods.len()).flat_map(|r| [(r, 0), (r, 1)]).collect();
        let boxes: Vec<_> = ids
            .iter()
            .map(|&(r, _)| {
                let cell = [(r / 6 % 20) as i32, (r / 120) as i32, 0];
                (cell, cell)
            })
            .collect();
        let grid = CellMasks::new(&boxes).unwrap();
        assert!(Candidates::collect(&ids, &boxes, &rods, 8e-5, true, 1).is_none());
        let list = Candidates::collect(&ids, &boxes, &rods, 8e-5, true, 4).unwrap();
        let mut seen = Vec::new();
        let mut order = Vec::new();
        grid.visit(&ids, &boxes, |a, b| order.push((a, b)));
        let prefix: Vec<_> = list
            .batches
            .iter()
            .flatten()
            .take(11)
            .map(|&(a, b)| (usize::from(a), usize::from(b)))
            .collect();
        assert_eq!(prefix.len(), 11);
        let switch = prefix[10];
        let remainder = order.iter().filter(|&&pair| pair > switch).copied();
        let expected: Vec<_> = prefix.into_iter().chain(remainder).collect();
        assert!(expected.len() > list.batches.iter().map(Vec::len).sum::<usize>());
        list.visit_ordered(
            || grid,
            &ids,
            &boxes,
            |a, b| {
                seen.push((a, b));
                if (a, b) == switch {
                    let (r, i) = ids[a];
                    assert!(list.contains(a, ids[a], &rods));
                    rods[r].x[i + 1][2] += list.margin * 1.1;
                    assert!(!list.contains(a, ids[a], &rods));
                    return false;
                }
                true
            },
        );
        assert_eq!(seen, expected);
    }

    #[test]
    fn coincident_knot_has_a_bounded_streaming_fallback() {
        let rods = vec![fixture()[0].clone(); 1024];
        let ids: Vec<_> = (0..rods.len()).flat_map(|r| [(r, 0), (r, 1)]).collect();
        let boxes = vec![([0; 3], [0; 3]); ids.len()];
        assert!(Candidates::collect(&ids, &boxes, &rods, 8e-5, true, 4).is_none());
    }
}
