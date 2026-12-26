//! Filled-mode geometry: horizontal/vertical axis cuts and bounded
//! horizontal-band approximations of radial sweeps.
//!
//! Radial fill orientations mirror Unity UGUI `Image.FillOrigin` values:
//! Radial90 0..3 = bottom-left, top-left, top-right, bottom-right;
//! Radial180 0..3 = bottom, left, top, right;
//! Radial360 0..3 = bottom, right, top, left. `fill_clockwise` sweeps
//! clockwise on screen. Because `UiImagePatch` only describes axis-aligned
//! rectangles, a radial sweep is emitted as [`RADIAL_BAND_COUNT`] horizontal
//! bands whose x extents are exact at the band center line (a deterministic
//! staircase approximation, at most `RADIAL_BAND_COUNT * 4` patches).
use super::{UiImage, UiImageFillMethod, UiImagePatch, push_clipped_patch};

/// Number of horizontal bands used to approximate radial fills.
pub(super) const RADIAL_BAND_COUNT: usize = 64;

pub(super) fn filled_patches(image: &UiImage, draw: [f32; 4], clip: [f32; 4]) -> Vec<UiImagePatch> {
    let amount = image.fill_amount;
    if amount <= 0.0 {
        return Vec::new();
    }
    if amount >= 1.0 {
        let mut out = Vec::with_capacity(1);
        push_clipped_patch(&mut out, draw, image.uv_min, image.uv_max, clip);
        return out;
    }
    match image.fill_method {
        UiImageFillMethod::Horizontal => axis_fill(image, draw, clip, true),
        UiImageFillMethod::Vertical => axis_fill(image, draw, clip, false),
        UiImageFillMethod::Radial90 => radial_patches(image, draw, clip, 90.0),
        UiImageFillMethod::Radial180 => radial_patches(image, draw, clip, 180.0),
        UiImageFillMethod::Radial360 => radial_patches(image, draw, clip, 360.0),
    }
}

fn axis_fill(
    image: &UiImage,
    draw: [f32; 4],
    clip: [f32; 4],
    horizontal: bool,
) -> Vec<UiImagePatch> {
    let amount = image.fill_amount;
    let [fx0, fx1, fy0, fy1] = if horizontal {
        if image.fill_origin == 1 {
            [1.0 - amount, 1.0, 0.0, 1.0]
        } else {
            [0.0, amount, 0.0, 1.0]
        }
    } else if image.fill_origin == 1 {
        [0.0, 1.0, 0.0, amount]
    } else {
        [0.0, 1.0, 1.0 - amount, 1.0]
    };
    let dest = [
        draw[0] + draw[2] * fx0,
        draw[1] + draw[3] * fy0,
        draw[2] * (fx1 - fx0),
        draw[3] * (fy1 - fy0),
    ];
    let uv_min = [
        image.uv_min[0] + (image.uv_max[0] - image.uv_min[0]) * fx0,
        image.uv_min[1] + (image.uv_max[1] - image.uv_min[1]) * fy0,
    ];
    let uv_max = [
        image.uv_min[0] + (image.uv_max[0] - image.uv_min[0]) * fx1,
        image.uv_min[1] + (image.uv_max[1] - image.uv_min[1]) * fy1,
    ];
    let mut out = Vec::with_capacity(1);
    push_clipped_patch(&mut out, dest, uv_min, uv_max, clip);
    out
}

/// Returns `(center_x, center_y, start_angle_degrees)` in normalized y-up
/// coordinates spanning `-1..=1` on both axes around the drawing rectangle.
fn radial_parameters(
    method: UiImageFillMethod,
    origin: usize,
    clockwise: bool,
) -> Option<(f64, f64, f64)> {
    let origin_f = origin as f64;
    match method {
        UiImageFillMethod::Radial90 => {
            let centers = [(-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (1.0, -1.0)];
            let &(cx, cy) = centers.get(origin)?;
            let clockwise_start = 90.0 - 90.0 * origin_f;
            let start = if clockwise {
                clockwise_start
            } else {
                clockwise_start - 90.0
            };
            Some((cx, cy, start))
        }
        UiImageFillMethod::Radial180 => {
            let centers = [(0.0, -1.0), (-1.0, 0.0), (0.0, 1.0), (1.0, 0.0)];
            let &(cx, cy) = centers.get(origin)?;
            let clockwise_start = 180.0 - 90.0 * origin_f;
            let start = if clockwise {
                clockwise_start
            } else {
                clockwise_start - 180.0
            };
            Some((cx, cy, start))
        }
        UiImageFillMethod::Radial360 => {
            if origin > 3 {
                return None;
            }
            let start = -90.0 + 90.0 * origin_f;
            Some((0.0, 0.0, start))
        }
        UiImageFillMethod::Horizontal | UiImageFillMethod::Vertical => None,
    }
}

fn radial_patches(
    image: &UiImage,
    draw: [f32; 4],
    clip: [f32; 4],
    max_span: f64,
) -> Vec<UiImagePatch> {
    let Some((cx, cy, start)) = radial_parameters(
        image.fill_method,
        image.fill_origin as usize,
        image.fill_clockwise,
    ) else {
        return Vec::new();
    };
    let span = max_span * f64::from(image.fill_amount);
    if span <= 0.0 {
        return Vec::new();
    }
    let clockwise = image.fill_clockwise;
    let end = start + if clockwise { -span } else { span };
    let du = f64::from(image.uv_max[0] - image.uv_min[0]);
    let dv = f64::from(image.uv_max[1] - image.uv_min[1]);
    let rx = f64::from(draw[0]);
    let ry = f64::from(draw[1]);
    let rw = f64::from(draw[2]);
    let rh = f64::from(draw[3]);
    let mut out = Vec::new();
    for band in 0..RADIAL_BAND_COUNT {
        let fy0 = band as f64 / RADIAL_BAND_COUNT as f64;
        let fy1 = (band + 1) as f64 / RADIAL_BAND_COUNT as f64;
        // Sample at the vertical center of the band (v is y-up in -1..=1).
        let vs = 1.0 - (fy0 + fy1);
        let mut breaks = vec![-1.0_f64, 1.0_f64];
        for angle_deg in [start, end] {
            let angle = angle_deg.to_radians();
            let sin = angle.sin();
            let cos = angle.cos();
            if sin.abs() > 1e-9 {
                let t = (vs - cy) / sin;
                if t >= 0.0 {
                    let u = cx + t * cos;
                    if u > -1.0 && u < 1.0 {
                        breaks.push(u);
                    }
                }
            }
        }
        if (vs - cy).abs() < 1e-9 && cx > -1.0 && cx < 1.0 {
            breaks.push(cx);
        }
        breaks.sort_by(f64::total_cmp);
        breaks.dedup_by(|a, b| (*a - *b).abs() < 1e-12);
        for pair in breaks.windows(2) {
            let (ua, ub) = (pair[0], pair[1]);
            if ub - ua <= 1e-9 {
                continue;
            }
            let mid = (ua + ub) * 0.5;
            if !angle_in_sweep(mid, vs, cx, cy, start, span, clockwise) {
                continue;
            }
            let fx0 = (ua + 1.0) * 0.5;
            let fx1 = (ub + 1.0) * 0.5;
            let x0 = rx + rw * fx0;
            let x1 = rx + rw * fx1;
            let y0 = ry + rh * fy0;
            let y1 = ry + rh * fy1;
            let dest = [x0 as f32, y0 as f32, (x1 - x0) as f32, (y1 - y0) as f32];
            let uv_min = [
                (f64::from(image.uv_min[0]) + du * fx0) as f32,
                (f64::from(image.uv_min[1]) + dv * fy0) as f32,
            ];
            let uv_max = [
                (f64::from(image.uv_min[0]) + du * fx1) as f32,
                (f64::from(image.uv_min[1]) + dv * fy1) as f32,
            ];
            push_clipped_patch(&mut out, dest, uv_min, uv_max, clip);
        }
    }
    out
}

/// Whether the direction from `(cx, cy)` to `(u, v)` lies inside the swept
/// angular range starting at `start` for `span` degrees in the chosen
/// direction. `span` is strictly less than 360 here (full fills bypass the
/// band loop).
fn angle_in_sweep(
    u: f64,
    v: f64,
    cx: f64,
    cy: f64,
    start: f64,
    span: f64,
    clockwise: bool,
) -> bool {
    let dx = u - cx;
    let dy = v - cy;
    if dx * dx + dy * dy <= 1e-18 {
        return span > 0.0;
    }
    let theta = dy.atan2(dx).to_degrees();
    let delta = if clockwise {
        (start - theta).rem_euclid(360.0)
    } else {
        (theta - start).rem_euclid(360.0)
    };
    delta <= span + 1e-7
}
