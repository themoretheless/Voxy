//! Tiled-mode geometry: repeat the whole UV rectangle without stretching.
//!
//! Tiles are anchored at the drawing rectangle's top-left corner and laid out
//! at a logical-pixel pitch (`tile_size`, else `source_size / multiplier`,
//! else a single tile spanning the rectangle). The final partial row/column is
//! clipped with proportionally cropped UVs. A grid that would need more than
//! [`MAX_UI_IMAGE_PATCHES`] patches enlarges its tile pitch on both axes (the
//! area stays fully covered); no image ever emits more patches than the budget.
use super::{MAX_UI_IMAGE_PATCHES, UiImage, UiImagePatch, push_clipped_patch};

pub(super) fn tiled_patches(image: &UiImage, draw: [f32; 4], clip: [f32; 4]) -> Vec<UiImagePatch> {
    let [rx, ry, rw, rh] = draw;
    let (pitch_w, pitch_h) = match (image.tile_size, image.source_size) {
        (Some([width, height]), _) => (f64::from(width), f64::from(height)),
        (None, Some([width, height])) => (
            f64::from(width) / f64::from(image.pixels_per_unit_multiplier),
            f64::from(height) / f64::from(image.pixels_per_unit_multiplier),
        ),
        (None, None) => (f64::from(rw), f64::from(rh)),
    };
    if !pitch_w.is_finite() || !pitch_h.is_finite() || pitch_w <= 0.0 || pitch_h <= 0.0 {
        return Vec::new();
    }
    let rw64 = f64::from(rw);
    let rh64 = f64::from(rh);
    let cols = (rw64 / pitch_w).ceil();
    let rows = (rh64 / pitch_h).ceil();
    if !cols.is_finite() || !rows.is_finite() || cols < 1.0 || rows < 1.0 {
        return Vec::new();
    }
    let (cols, rows, pitch_w, pitch_h) = if cols * rows > MAX_UI_IMAGE_PATCHES as f64 {
        let (cols, rows) = bounded_tile_grid(cols, rows);
        (
            cols as f64,
            rows as f64,
            rw64 / cols as f64,
            rh64 / rows as f64,
        )
    } else {
        (cols, rows, pitch_w, pitch_h)
    };
    let cols = cols as usize;
    let rows = rows as usize;
    let mut out = Vec::new();
    for row in 0..rows {
        let y0 = row as f64 * pitch_h;
        let y1 = if row + 1 == rows {
            rh64
        } else {
            ((row as f64 + 1.0) * pitch_h).min(rh64)
        };
        if y1 <= y0 {
            continue;
        }
        let fy = ((y1 - y0) / pitch_h).clamp(0.0, 1.0);
        for col in 0..cols {
            let x0 = col as f64 * pitch_w;
            let x1 = if col + 1 == cols {
                rw64
            } else {
                ((col as f64 + 1.0) * pitch_w).min(rw64)
            };
            if x1 <= x0 {
                continue;
            }
            let fx = ((x1 - x0) / pitch_w).clamp(0.0, 1.0);
            let dest = [
                (f64::from(rx) + x0) as f32,
                (f64::from(ry) + y0) as f32,
                (x1 - x0) as f32,
                (y1 - y0) as f32,
            ];
            let uv_min = [image.uv_min[0], image.uv_min[1]];
            let uv_max = [
                image.uv_min[0] + (image.uv_max[0] - image.uv_min[0]) * fx as f32,
                image.uv_min[1] + (image.uv_max[1] - image.uv_min[1]) * fy as f32,
            ];
            push_clipped_patch(&mut out, dest, uv_min, uv_max, clip);
            if out.len() >= MAX_UI_IMAGE_PATCHES {
                return out;
            }
        }
    }
    out
}

/// Pick a `(columns, rows)` grid inside the patch budget for a requested
/// tiling grid that exceeds it. The aspect ratio of the grid is preserved as
/// closely as integer rounding allows and both dimensions are at least one.
fn bounded_tile_grid(cols: f64, rows: f64) -> (u64, u64) {
    let max = MAX_UI_IMAGE_PATCHES as f64;
    let ratio = cols / rows;
    let guess = if ratio.is_finite() && ratio > 0.0 {
        (max * ratio).sqrt()
    } else {
        max
    };
    let mut cols = guess.floor().clamp(1.0, max).min(cols).max(1.0);
    let mut rows = (max / cols).floor().clamp(1.0, max).min(rows).max(1.0);
    while cols * rows > max {
        cols = (max / rows).floor().clamp(1.0, max).min(cols);
        if cols * rows <= max {
            break;
        }
        rows = (max / cols).floor().clamp(1.0, max).min(rows).max(1.0);
        if cols * rows <= max {
            break;
        }
        cols = (cols - 1.0).max(1.0);
    }
    (cols as u64, rows as u64)
}
