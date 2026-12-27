//! Outlines to 8-bit coverage: every pixel gets exactly the share of it that the glyph covers.
use super::font::{Outline, OutlinePoint};

/// More than any glyph of a real font at the largest text size; a damaged one draws nothing.
const MAX_SIDE: f32 = 512.0;

/// Coverage of a glyph. `left` and `top` lead from the pen on the baseline to its corner, y down.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Coverage {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Draws an outline `scale` pixels per font unit large, moved right by `shift` of a pixel.
pub fn rasterize(outline: &Outline, scale: f32, shift: f32) -> Coverage {
    let points: Vec<OutlinePoint> = outline
        .points
        .iter()
        .map(|p| OutlinePoint {
            x: p.x * scale + shift,
            y: -p.y * scale,
            on: p.on,
        })
        .collect();
    let (mut low, mut high) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
    for p in &points {
        low = [low[0].min(p.x), low[1].min(p.y)];
        high = [high[0].max(p.x), high[1].max(p.y)];
    }
    let (left, top) = (low[0].floor(), low[1].floor());
    let (w, h) = (high[0].ceil() - left, high[1].ceil() - top);
    if !(w > 0.0 && h > 0.0 && w <= MAX_SIDE && h <= MAX_SIDE) {
        return Coverage::default();
    }
    // One more column takes what the last pixel hands on.
    let stride = w as usize + 1;
    let mut change = vec![0.0_f32; stride * h as usize];
    let mut line = |a: [f32; 2], b: [f32; 2]| {
        let local = |p: [f32; 2]| [p[0] - left, p[1] - top];
        add_line(&mut change, stride, local(a), local(b));
    };
    let mut start = 0;
    for &end in &outline.ends {
        contour(&points[start..end], &mut line);
        start = end;
    }
    let mut pixels = Vec::with_capacity(w as usize * h as usize);
    for row in change.chunks(stride) {
        let mut sum = 0.0;
        for change in &row[..stride - 1] {
            sum += change;
            pixels.push((sum.abs().min(1.0) * 255.0 + 0.5) as u8);
        }
    }
    Coverage {
        left: left as i32,
        top: top as i32,
        width: w as u32,
        height: h as u32,
        pixels,
    }
}

/// Hands the sides of a contour on, curves as short lines.
fn contour(points: &[OutlinePoint], line: &mut impl FnMut([f32; 2], [f32; 2])) {
    let middle = |a: OutlinePoint, b: OutlinePoint| [(a.x + b.x) * 0.5, (a.y + b.y) * 0.5];
    let n = points.len();
    if n < 2 {
        return;
    }
    // Between two off-curve points there is a point of the curve half way.
    let first = points.iter().position(|p| p.on);
    let (start, origin) = match first {
        Some(i) => (i, [points[i].x, points[i].y]),
        None => (0, middle(points[n - 1], points[0])),
    };
    let skip = usize::from(first.is_some());
    let mut pen = origin;
    let mut steer: Option<OutlinePoint> = None;
    for i in skip..n {
        let p = points[(start + i) % n];
        let to = match (steer, p.on) {
            (Some(s), false) => middle(s, p),
            (None, false) => {
                steer = Some(p);
                continue;
            }
            (_, true) => [p.x, p.y],
        };
        side(pen, steer, to, line);
        pen = to;
        steer = (!p.on).then_some(p);
    }
    side(pen, steer, origin, line);
}

fn side(
    a: [f32; 2],
    steer: Option<OutlinePoint>,
    b: [f32; 2],
    line: &mut impl FnMut([f32; 2], [f32; 2]),
) {
    let Some(s) = steer else {
        return line(a, b);
    };
    // How far the curve leaves its chord tells how many lines are close enough.
    let bend = (a[0] - 2.0 * s.x + b[0]).hypot(a[1] - 2.0 * s.y + b[1]);
    let steps = (bend * 2.0).sqrt().ceil().clamp(1.0, 24.0) as u32;
    let mut from = a;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let u = 1.0 - t;
        let at = |a: f32, s: f32, b: f32| u * u * a + 2.0 * u * t * s + t * t * b;
        let to = if i == steps {
            b
        } else {
            [at(a[0], s.x, b[0]), at(a[1], s.y, b[1])]
        };
        line(from, to);
        from = to;
    }
}

/// Adds what a line changes in the coverage of all that is right of it, pixel by pixel.
fn add_line(change: &mut [f32], stride: usize, a: [f32; 2], b: [f32; 2]) {
    if a[1] == b[1] {
        return;
    }
    let (sign, a, b) = if a[1] < b[1] {
        (1.0, a, b)
    } else {
        (-1.0, b, a)
    };
    let slope = (b[0] - a[0]) / (b[1] - a[1]);
    let right = (stride - 1) as f32;
    let rows = change.len() / stride;
    for row in a[1] as usize..(b[1].ceil() as usize).min(rows) {
        let (y0, y1) = (a[1].max(row as f32), b[1].min(row as f32 + 1.0));
        if y1 <= y0 {
            continue;
        }
        let x = |y: f32| (a[0] + (y - a[1]) * slope).clamp(0.0, right);
        let (x0, x1) = (x(y0).min(x(y1)), x(y0).max(x(y1)));
        let cells = &mut change[row * stride..(row + 1) * stride];
        let mut cell = |c: usize, height: f32, middle: f32| {
            let share = (middle - c as f32) * height * sign;
            cells[c] += height * sign - share;
            if let Some(next) = cells.get_mut(c + 1) {
                *next += share;
            }
        };
        let height = y1 - y0;
        let (first, last) = (x0 as usize, x1 as usize);
        if first == last || x1 - x0 < 1e-6 {
            cell(first, height, (x0 + x1) * 0.5);
            continue;
        }
        for c in first..=last {
            let (l, r) = (x0.max(c as f32), x1.min(c as f32 + 1.0));
            cell(c, height * (r - l) / (x1 - x0), (l + r) * 0.5);
        }
    }
}
