//! Find a reachable point even when another target covers the centre.
//! Rectangles are the input router's clipped, half-open regions. A disabled
//! region still intercepts a press. Alpha is irrelevant to input routing.

pub(super) type Rect = [f32; 4];

pub(super) fn rect(region: &voxy_ui::HitRegion) -> Rect {
    [
        region.origin[0],
        region.origin[1],
        region.size[0],
        region.size[1],
    ]
}

pub(super) fn center([x, y, w, h]: Rect) -> [f32; 2] {
    [x + w * 0.5, y + h * 0.5]
}

pub(super) fn contains([x, y, w, h]: Rect, [px, py]: [f32; 2]) -> bool {
    (x..x + w).contains(&px) && (y..y + h).contains(&py)
}

#[derive(Debug)]
pub(super) struct Exposure {
    pub point: Option<[f32; 2]>,
    pub fraction: f64,
}

// Sweep the vertical strips induced by the blocker edges. Merging their y
// intervals avoids double counting and gaps missed by a fixed sample grid.
pub(super) fn exposure(bounds: Rect, blockers: impl Iterator<Item = Rect>) -> Exposure {
    let [x, y, width, height] = bounds;
    let end = [x + width, y + height];
    let mut cuts = vec![x, end[0]];
    let mut middle_free = true;
    let mut spans = Vec::new();
    for area @ [left, top, w, h] in blockers {
        let x0 = x.max(left);
        let x1 = end[0].min(left + w);
        let y0 = y.max(top);
        let y1 = end[1].min(top + h);
        if x0 < x1 && y0 < y1 {
            cuts.extend([x0, x1]);
            spans.push([x0, x1, y0, y1]);
            middle_free &= !contains(area, center(bounds));
        }
    }
    cuts.sort_unstable_by(f32::total_cmp);
    cuts.dedup();
    let mut free = 0.;
    let mut best = 0.;
    let mut candidate = None;
    let mut occupied = Vec::new();
    for strip in cuts.windows(2) {
        let (x0, x1) = (strip[0], strip[1]);
        occupied.clear();
        for &[l, r, t, b] in &spans {
            if l < x1 && r > x0 {
                occupied.push((t, b));
            }
        }
        occupied.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        occupied.push((end[1], end[1]));
        let mut cursor = y;
        for &(top, bottom) in &occupied {
            if top > cursor {
                let area = (f64::from(x1) - f64::from(x0)) * (f64::from(top) - f64::from(cursor));
                free += area;
                if area > best {
                    best = area;
                    let p = [x0.midpoint(x1), cursor.midpoint(top)];
                    candidate = Some([
                        if p[0] < x1 { p[0] } else { x0 },
                        if p[1] < top { p[1] } else { cursor },
                    ]);
                }
            }
            cursor = cursor.max(bottom);
        }
    }
    let total = (f64::from(end[0]) - f64::from(x)) * (f64::from(end[1]) - f64::from(y));
    let point = if middle_free && contains(bounds, center(bounds)) {
        Some(center(bounds))
    } else {
        candidate
    };
    Exposure {
        point,
        fraction: if total > 0. {
            (free / total).clamp(0., 1.)
        } else {
            0.
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_occluders_and_a_thin_uncovered_strip() {
        let button = [0., 0., 100., 20.];
        let blockers = [
            [0., 0., 80., 20.],
            [40., 0., 59.5, 25.],
            [40., 0., 59.5, 20.],
        ];
        let visible = exposure(button, blockers.into_iter());
        assert_eq!(visible.point, Some([99.75, 10.]));
        assert_eq!(visible.fraction, 0.005);
        let blocked = exposure(button, blockers.into_iter().chain([[99.5, 0., 8., 20.]]));
        assert_eq!(blocked.point, None);
        assert_eq!(blocked.fraction, 0.);
    }

    #[test]
    fn uncovered_area_matches_an_independent_grid_with_integer_edges() {
        let bounds = [0., 0., 16., 16.];
        for i in 0..64 {
            let blockers: Vec<_> = (0..i % 9)
                .map(|j| {
                    [
                        ((5 * i + 3 * j) % 18) as f32 - 2.,
                        ((3 * i + 7 * j) % 13) as f32,
                        ((i + j) % 12 + 1) as f32,
                        ((7 * i + j) % 11 + 1) as f32,
                    ]
                })
                .collect();
            let e = exposure(bounds, blockers.iter().copied());
            let free = |p| !blockers.iter().any(|&r| contains(r, p));
            let count = (0..256)
                .filter(|i| free([(i % 16) as f32 + 0.5, (i / 16) as f32 + 0.5]))
                .count();
            assert_eq!(e.fraction, count as f64 / 256.);
            assert_eq!(e.point.is_some(), count > 0);
            assert!(e.point.is_none_or(|p| contains(bounds, p) && free(p)));
        }
    }
}
