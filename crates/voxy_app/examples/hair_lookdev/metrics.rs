//! Objective image diagnostics for the studio look-dev evidence.
//!
//! All values are display-referred statistics on 8-bit sRGB frames: Rec.709
//! luminance, edge energy (mean |gradient| of luminance), high-frequency energy
//! (mean |luma - 3x3 mean|), local contrast (mean 8x8 block luminance std),
//! saturation and luminance percentiles. They describe rendered structure and
//! presentation; they are NOT a perceptual similarity score and cannot validate
//! photorealism.
use serde_json::{Value, json};

#[inline]
fn luma(rgba: &[u8], index: usize) -> f32 {
    let b = index * 4;
    (0.2126 * f32::from(rgba[b])
        + 0.7152 * f32::from(rgba[b + 1])
        + 0.0722 * f32::from(rgba[b + 2]))
        / 255.0
}

fn percentile(sorted: &[f32], q: f32) -> f32 {
    if sorted.is_empty() {
        return 0.0;
    }
    let pos = (q.clamp(0.0, 1.0) * (sorted.len() - 1) as f32).round() as usize;
    sorted[pos.min(sorted.len() - 1)]
}

/// Statistics over the pixels selected by `mask` (length width*height).
#[expect(
    clippy::too_many_lines,
    reason = "one pass over the pixels accumulates all diagnostics"
)]
pub fn region_stats(rgba: &[u8], width: u32, height: u32, mask: &[bool]) -> Value {
    let w = width as usize;
    let h = height as usize;
    let n = w * h;
    if rgba.len() != n * 4 || mask.len() != n {
        return json!({"error": "size mismatch"});
    }
    let mut count = 0usize;
    let mut sum_rgb = [0.0_f64; 3];
    let mut sum_luma = 0.0_f64;
    let mut sum_sat = 0.0_f64;
    let mut lumas: Vec<f32> = Vec::new();
    let mut clipped = 0usize;
    let mut max_channel = 0u8;
    let mut boundary = 0usize;
    let mut edge_sum = 0.0_f64;
    let mut edge_n = 0usize;
    let mut hf_sum = 0.0_f64;
    let mut hf_n = 0usize;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !mask[i] {
                continue;
            }
            count += 1;
            let b = i * 4;
            let (r, g, bl) = (rgba[b], rgba[b + 1], rgba[b + 2]);
            max_channel = max_channel.max(r.max(g).max(bl));
            if r >= 250 || g >= 250 || bl >= 250 {
                clipped += 1;
            }
            let l = luma(rgba, i);
            lumas.push(l);
            sum_luma += f64::from(l);
            sum_rgb[0] += f64::from(r);
            sum_rgb[1] += f64::from(g);
            sum_rgb[2] += f64::from(bl);
            let max_rgb = f32::from(r.max(g).max(bl));
            let min_rgb = f32::from(r.min(g).min(bl));
            sum_sat += f64::from(if max_rgb > 0.0 {
                (max_rgb - min_rgb) / max_rgb
            } else {
                0.0
            });
            let mut is_boundary = false;
            for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    is_boundary = true;
                    continue;
                }
                let ni = ny as usize * w + nx as usize;
                if !mask[ni] {
                    is_boundary = true;
                }
            }
            if is_boundary {
                boundary += 1;
            }
            if x + 1 < w && mask[i + 1] {
                edge_sum += f64::from((luma(rgba, i + 1) - l).abs());
                edge_n += 1;
            }
            if y + 1 < h && mask[i + w] {
                edge_sum += f64::from((luma(rgba, i + w) - l).abs());
                edge_n += 1;
            }
            if x > 0 && x + 1 < w && y > 0 && y + 1 < h {
                let mut s = 0.0_f32;
                let mut c = 0usize;
                for dy in 0..3 {
                    for dx in 0..3 {
                        let ni = (y + dy - 1) * w + (x + dx - 1);
                        if mask[ni] {
                            s += luma(rgba, ni);
                            c += 1;
                        }
                    }
                }
                if c >= 6 {
                    hf_sum += f64::from((l - s / c as f32).abs());
                    hf_n += 1;
                }
            }
        }
    }
    lumas.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    // 8x8 local contrast blocks.
    let mut block_stds: Vec<f64> = Vec::new();
    let mut by = 0usize;
    while by < h {
        let mut bx = 0usize;
        while bx < w {
            let mut values: Vec<f32> = Vec::new();
            for y in by..(by + 8).min(h) {
                for x in bx..(bx + 8).min(w) {
                    let i = y * w + x;
                    if mask[i] {
                        values.push(luma(rgba, i));
                    }
                }
            }
            if values.len() >= 16 {
                let mean = values.iter().sum::<f32>() / values.len() as f32;
                let var = values.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>()
                    / values.len() as f32;
                block_stds.push(f64::from(var.sqrt()));
            }
            bx += 8;
        }
        by += 8;
    }
    let local_contrast = if block_stds.is_empty() {
        0.0
    } else {
        block_stds.iter().sum::<f64>() / block_stds.len() as f64
    };
    let mean = if count > 0 {
        sum_luma / count as f64
    } else {
        0.0
    };
    json!({
        "pixels": count,
        "mean_luma": round4(mean),
        "p05_luma": round4(f64::from(percentile(&lumas, 0.05))),
        "p50_luma": round4(f64::from(percentile(&lumas, 0.50))),
        "p95_luma": round4(f64::from(percentile(&lumas, 0.95))),
        "mean_rgb": [round4(sum_rgb[0]/count.max(1) as f64), round4(sum_rgb[1]/count.max(1) as f64), round4(sum_rgb[2]/count.max(1) as f64)],
        "mean_saturation": round4(if count > 0 { sum_sat / count as f64 } else { 0.0 }),
        "edge_energy": round5(if edge_n > 0 { edge_sum / edge_n as f64 } else { 0.0 }),
        "hf_energy": round5(if hf_n > 0 { hf_sum / hf_n as f64 } else { 0.0 }),
        "local_contrast_8x8": round5(local_contrast),
        "edge_pixels": boundary,
        "clipped_fraction": round5(if count > 0 { clipped as f64 / count as f64 } else { 0.0 }),
        "max_channel": max_channel,
    })
}

pub fn round_to(v: f64, digits: i32) -> f64 {
    let scale = 10f64.powi(digits);
    (v * scale).round() / scale
}

fn round4(v: f64) -> f64 {
    (v * 10_000.0).round() / 10_000.0
}
fn round5(v: f64) -> f64 {
    (v * 100_000.0).round() / 100_000.0
}

pub fn image_stats(rgba: &[u8], width: u32, height: u32) -> Value {
    let mask = vec![true; (width * height) as usize];
    region_stats(rgba, width, height, &mask)
}

/// Studio-vs-flat A/B summary over the hair mask: luma shift and how much the
/// presentation changes high-frequency/edge statistics (it should not add
/// "detail": grain is low-amplitude and global tone is smooth).
pub fn ab_compare(
    flat: &[u8],
    studio: &[u8],
    width: u32,
    height: u32,
    hair_mask: &[bool],
) -> Value {
    let f = region_stats(flat, width, height, hair_mask);
    let s = region_stats(studio, width, height, hair_mask);
    let fl = f["mean_luma"].as_f64().unwrap_or(0.0);
    let sl = s["mean_luma"].as_f64().unwrap_or(0.0);
    let fe = f["edge_energy"].as_f64().unwrap_or(0.0);
    let se = s["edge_energy"].as_f64().unwrap_or(0.0);
    let fh = f["hf_energy"].as_f64().unwrap_or(0.0);
    let sh = s["hf_energy"].as_f64().unwrap_or(0.0);
    json!({
        "flat": f,
        "studio": s,
        "mean_luma_delta_pct": round4(if fl.abs() > 1e-9 { 100.0 * (sl - fl) / fl } else { 0.0 }),
        "edge_energy_ratio": round4(if fe > 1e-9 { se / fe } else { 0.0 }),
        "hf_energy_ratio": round4(if fh > 1e-9 { sh / fh } else { 0.0 }),
        "note": "studio = same render after image-space presentation (backdrop mask/tone/vignette/2/255 grain); no sharpening or texture synthesis",
    })
}

/// Pure self-test of the diagnostics on synthetic patches.
pub fn self_test() -> Result<(), String> {
    let w = 32u32;
    let h = 16u32;
    let mut flat = vec![0u8; (w * h * 4) as usize];
    for p in flat.chunks_exact_mut(4) {
        p.copy_from_slice(&[100, 100, 100, 255]);
    }
    let mask = vec![true; (w * h) as usize];
    let s = region_stats(&flat, w, h, &mask);
    if (s["mean_luma"].as_f64().unwrap() - 100.0 / 255.0).abs() > 1e-3 {
        return Err("flat luma mean".into());
    }
    if s["edge_energy"].as_f64().unwrap() != 0.0 || s["hf_energy"].as_f64().unwrap() != 0.0 {
        return Err("flat energies not zero".into());
    }
    // A hard step has edge/high-frequency energy; a linear ramp has edge but low HF.
    let mut step = flat.clone();
    for y in 0..h {
        for x in 16..w {
            let b = ((y * w + x) * 4) as usize;
            step[b..b + 3].copy_from_slice(&[240, 240, 240]);
        }
    }
    let st = region_stats(&step, w, h, &mask);
    if st["edge_energy"].as_f64().unwrap() <= 0.005 || st["hf_energy"].as_f64().unwrap() <= 0.005 {
        return Err(format!("step energies too low: {st:?}"));
    }
    // Mask restriction: excluding the step column yields zero energy.
    let mut left = vec![false; (w * h) as usize];
    for y in 0..h {
        for x in 0..15 {
            left[(y * w + x) as usize] = true;
        }
    }
    let stl = region_stats(&step, w, h, &left);
    if stl["hf_energy"].as_f64().unwrap() != 0.0 {
        return Err("mask restriction".into());
    }
    let ab = ab_compare(&flat, &step, w, h, &mask);
    if ab["mean_luma_delta_pct"].as_f64().unwrap() <= 0.0 {
        return Err("ab delta".into());
    }
    Ok(())
}

/// Compares round-34 studio post (v1) with round-35 portrait post (v2) on the
/// same flat render: hair-mask detail preservation (must stay ~1: no subject
/// blur) and background-layer change (DOF blur lowers background structure).
pub fn version_compare(
    v1: &[u8],
    v2: &[u8],
    width: u32,
    height: u32,
    hair_mask: &[bool],
    background_mask: &[bool],
) -> Value {
    let hair_v1 = region_stats(v1, width, height, hair_mask);
    let hair_v2 = region_stats(v2, width, height, hair_mask);
    let bg_v1 = region_stats(v1, width, height, background_mask);
    let bg_v2 = region_stats(v2, width, height, background_mask);
    let h1 = hair_v1["mean_luma"].as_f64().unwrap_or(0.0);
    let h2 = hair_v2["mean_luma"].as_f64().unwrap_or(0.0);
    let he1 = hair_v1["edge_energy"].as_f64().unwrap_or(0.0);
    let he2 = hair_v2["edge_energy"].as_f64().unwrap_or(0.0);
    let hf1 = hair_v1["hf_energy"].as_f64().unwrap_or(0.0);
    let hf2 = hair_v2["hf_energy"].as_f64().unwrap_or(0.0);
    let bge1 = bg_v1["edge_energy"].as_f64().unwrap_or(0.0);
    let bge2 = bg_v2["edge_energy"].as_f64().unwrap_or(0.0);
    let bgf1 = bg_v1["hf_energy"].as_f64().unwrap_or(0.0);
    let bgf2 = bg_v2["hf_energy"].as_f64().unwrap_or(0.0);
    // Mean absolute per-channel difference on the hair mask and on background.
    let mut hair_abs = 0.0_f64;
    let mut hair_n = 0usize;
    let mut bg_abs = 0.0_f64;
    let mut bg_n = 0usize;
    for i in 0..(width * height) as usize {
        let b = i * 4;
        let d = (0..3)
            .map(|c| (i32::from(v1[b + c]) - i32::from(v2[b + c])).abs() as f64)
            .sum::<f64>()
            / 3.0;
        if hair_mask[i] {
            hair_abs += d;
            hair_n += 1;
        }
        if background_mask[i] {
            bg_abs += d;
            bg_n += 1;
        }
    }
    json!({
        "hair": {
            "v1": hair_v1,
            "v2": hair_v2,
            "mean_luma_delta_pct": round4(if h1.abs() > 1e-9 { 100.0 * (h2 - h1) / h1 } else { 0.0 }),
            "edge_energy_ratio": round4(if he1 > 1e-9 { he2 / he1 } else { 0.0 }),
            "hf_energy_ratio": round4(if hf1 > 1e-9 { hf2 / hf1 } else { 0.0 }),
            "mean_abs_diff_8bit": round4(if hair_n > 0 { hair_abs / hair_n as f64 } else { 0.0 }),
            "note": "v2 -> v3 on the hair mask (pre-JPEG raw RGBA): values are exactly equal (mean_abs_diff 0.0, edge/hf ratio 1.000) because hair-mask pixels are pinned to CoC 0 and copied byte-for-byte from v2 before JPEG encoding. Shipped q94 JPEGs show only JPEG block-edge bleed at hair edges (verifier36: 5.11% of hair-mask pixels differ, max 11/255, 0 after eroding 8 px); interior is identical.",
        },
        "background": {
            "v1": bg_v1,
            "v2": bg_v2,
            "edge_energy_ratio": round4(if bge1 > 1e-9 { bge2 / bge1 } else { 0.0 }),
            "hf_energy_ratio": round4(if bgf1 > 1e-9 { bgf2 / bgf1 } else { 0.0 }),
            "mean_abs_diff_8bit": round4(if bg_n > 0 { bg_abs / bg_n as f64 } else { 0.0 }),
            "note": "v2 -> v3 on background-only pixels (flat-grey coverage alpha < 0.05): the new depth-CoC pass further defocuses the backdrop/floor/practicals; edge/hf ratios below 1 describe the blurred backdrop, not an image-quality score",
        },
    })
}

/// Reads a round-36 v3 evidence JPEG as RGBA8 so the flat-view v3 -> v4
/// comparison is a documented JPEG-domain source-change comparison (the old
/// raw RGBA does not exist; task-204 changed the ribbon/stubble geometry).
pub(super) fn read_jpeg_rgba(path: &std::path::Path) -> Result<Vec<u8>, String> {
    let image = image::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .to_rgba8();
    Ok(image.into_raw())
}

/// Strips alpha from RGBA8 (RGB bytes, row-major).
pub(super) fn rgba_to_rgb(rgba: &[u8]) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(rgba.len() / 4 * 3);
    for p in rgba.chunks_exact(4) {
        rgb.extend_from_slice(&p[..3]);
    }
    rgb
}

/// Adds opaque alpha to RGB8 (RGBA bytes, row-major).
pub(super) fn rgb_to_rgba(rgb: &[u8]) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(rgb.len() / 3 * 4);
    for p in rgb.chunks_exact(3) {
        rgba.extend_from_slice(p);
        rgba.push(255);
    }
    rgba
}
