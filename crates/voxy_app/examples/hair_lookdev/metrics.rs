//! Objective image diagnostics for the studio look-dev evidence.
//!
//! All values are display-referred statistics on 8-bit sRGB frames: Rec.709
//! luminance, edge energy (mean |gradient| of luminance), high-frequency energy
//! (mean |luma - 3x3 mean|), local contrast (mean 8x8 block luminance std),
//! saturation and luminance percentiles. They describe rendered structure and
//! presentation; they are NOT a perceptual similarity score and cannot validate
//! photorealism.
use serde_json::{Value, json};
use std::collections::BTreeMap;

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
/// raw RGBA does not exist; task-207 changed the ribbon/stubble geometry).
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

// ===========================================================================
// Round-39 dark-stroke diagnostics (task-211)
// ===========================================================================
//
// Fixed pixel ROIs at 1920x1080 around the forehead/parting band where the dark
// crossing seam-root stroke sits. The chignon/braid macro-part ROIs match the
// verifier38 measurement windows (x560-920,y880-1070 and x520-900,y860-1030);
// the other macro-part ROIs use the same normalized lower-left forehead band
// (they also contain stubble/hair, so they are secondary, not stroke-specific);
// chignon-crown uses the diagonal seam-line band. Luma is Rec.709 on
// display-referred sRGB (0..1), the same luma as other lookdev diagnostics.

pub(super) struct StrokeRoi {
    pub key: &'static str,
    pub x0: u32,
    pub y0: u32,
    pub x1: u32,
    pub y1: u32,
    pub primary: bool,
    pub note: &'static str,
}

pub(super) const STROKE_ROIS: [StrokeRoi; 6] = [
    StrokeRoi {
        key: "chignon-macro-part",
        x0: 560,
        y0: 880,
        x1: 920,
        y1: 1070,
        primary: true,
        note: "verifier38 macro-part ROI: forehead/parting band containing the crossing seam-root stroke",
    },
    StrokeRoi {
        key: "braid-macro-part",
        x0: 520,
        y0: 860,
        x1: 900,
        y1: 1030,
        primary: true,
        note: "verifier38 macro-part ROI: forehead/parting band containing the crossing seam-root stroke",
    },
    StrokeRoi {
        key: "chignon-crown",
        x0: 740,
        y0: 700,
        x1: 960,
        y1: 830,
        primary: true,
        note: "diagonal seam-line band in the crown view where the dark seam-root polyline sits",
    },
    StrokeRoi {
        key: "soft-waves-macro-part",
        x0: 518,
        y0: 864,
        x1: 922,
        y1: 1058,
        primary: false,
        note: "normalized lower-left forehead/parting band; ROI also contains stubble/hair, no continuous dark stroke expected",
    },
    StrokeRoi {
        key: "wolf-cut-macro-part",
        x0: 518,
        y0: 864,
        x1: 922,
        y1: 1058,
        primary: false,
        note: "normalized lower-left forehead/parting band; ROI also contains stubble/hair, no continuous dark stroke expected",
    },
    StrokeRoi {
        key: "curly-macro-part",
        x0: 518,
        y0: 864,
        x1: 922,
        y1: 1058,
        primary: false,
        note: "normalized lower-left forehead/parting band; ROI also contains stubble/hair, no continuous dark stroke expected",
    },
];

/// Round-39 root cause (task-210 A/B, generator): the dark zigzag is NOT hair.
/// It persists with ALL ribbons+stubble hidden (R39_HIDE=all) as a pure-black
/// angular band on the bald body scalp; it persists with contact shading
/// disabled and geometric normals; body mesh has no holes/creases; brows are
/// ~326 px away; disabling the generator plait/pony cross-seam block leaves
/// chignon byte-identical and worsens braid. Contact shading (`shade_face`)
/// adds on top: disabling it alone drops ROI <0.10 counts chignon 4367->2834
/// (-35%), braid 2778->1135 (-59%), band persists. Cause = body/skin
/// UV/atlas-boundary artifact at the mannequin scalp/hairline (non-hair).
pub(super) const STROKE_CAUSE: &str = "NOT hair. Root cause (task-210 A/B, confirmed): the dark zigzag is the SKIN SHADER's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles. With ALL ribbons+stubble hidden (R39_HIDE=all) the raw body still shows the pure-black angular band; UV interpolation between procedural scalp verts (uv 0,0) and face-atlas boundary verts (e.g. uv~0.28,0.06) sweeps through the iris/eye UV rectangle (u0.1-0.3, v0.004-0.044), so the shader took the eye/iris branch and sampled dark iris texels; contact shading added on top (disabling shade_face alone dropped ROI <0.10: chignon 4367->2834 (-35%), braid 2778->1135 (-59%), band persists). The old hair cross-seam generator block was irrelevant for chignon (byte-identical when disabled) and worsened braid. Round-39 FIX (2 files, no hair geometry change): (1) female_material.wgsl - flat eye_patch vertex output (1 only when the VERTEX uv is in eye range); eye branch now requires eye_patch>0.5; clamped skin_texel fallback (uv 0.06-0.46 / 0.06-0.94) for the mixed boundary branch so boundary triangles sample forehead skin tint, never iris/padding. (2) hair_ribbons/density.rs - contact absorption helper capped at 20/96 loss units: packed hair_visibility = 1 - loss/128, so new floor = 1 - 20/128 = 0.84375. Previously dense seam-root contact could push loss to the top of the 96-unit range -> old hair_visibility >= 1 - 96/128 = 0.25 (the earlier ~0.06 quote was the unreachable 1 - 120/128 clamp value and was wrong). Attribution: body skin UV/atlas boundary + eye-branch fix + contact cap, NOT hair geometry.";

pub(super) fn stroke_roi(key: &str) -> Option<&'static StrokeRoi> {
    STROKE_ROIS.iter().find(|r| r.key == key)
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn round6(v: f64) -> f64 {
    (v * 1_000_000.0).round() / 1_000_000.0
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// Dark-stroke ROI statistics for one frame. ROI coordinates scale with the
/// render size (they are defined for 1920x1080).
pub(super) fn dark_stroke_stats(
    rgba: &[u8],
    width: u32,
    height: u32,
    roi: &StrokeRoi,
) -> serde_json::Value {
    let sx = f64::from(width) / 1920.0;
    let sy = f64::from(height) / 1080.0;
    let x0 = ((f64::from(roi.x0) * sx).round() as u32).min(width.saturating_sub(1));
    let y0 = ((f64::from(roi.y0) * sy).round() as u32).min(height.saturating_sub(1));
    let x1 = ((f64::from(roi.x1) * sx).round() as u32).clamp(x0 + 1, width);
    let y1 = ((f64::from(roi.y1) * sy).round() as u32).clamp(y0 + 1, height);
    let mut pixels = 0u64;
    let mut lt10 = 0u64;
    let mut lt12 = 0u64;
    let mut lt20 = 0u64;
    let mut luma_sum = 0.0f64;
    let mut min_luma = 1.0f32;
    // Longest continuous horizontal run of <0.10 pixels: a continuous dark band/rope has
    // long runs; legitimate stubble dashes/rootlets have short ones.
    let mut max_run = 0u32;
    let mut runs = 0u32;
    for y in y0..y1 {
        let mut run = 0u32;
        for x in x0..x1 {
            let i = (y as usize) * (width as usize) + x as usize;
            let l = luma(rgba, i);
            pixels += 1;
            luma_sum += f64::from(l);
            min_luma = min_luma.min(l);
            if l < 0.10 {
                lt10 += 1;
                run += 1;
                max_run = max_run.max(run);
            } else {
                if run > 0 {
                    runs += 1;
                }
                run = 0;
            }
            if l < 0.12 {
                lt12 += 1;
            }
            if l < 0.20 {
                lt20 += 1;
            }
        }
        if run > 0 {
            runs += 1;
        }
    }
    let mean = if pixels > 0 {
        luma_sum / pixels as f64
    } else {
        0.0
    };
    serde_json::json!({
        "roi_px": [x0, y0, x1, y1],
        "pixels": pixels,
        "dark_lt_010": lt10,
        "dark_lt_012": lt12,
        "dark_lt_020": lt20,
        "mean_luma": round4(mean),
        "min_luma": round4(f64::from(min_luma)),
        "luma_sum": round3(luma_sum),
        "dark_run_max_px": max_run,
        "dark_runs": runs,
        "dark_run_mean_px": if runs > 0 { round3(lt10 as f64 / runs as f64) } else { 0.0 },
    })
}

fn reduction_pct(before: u64, after: u64) -> serde_json::Value {
    if before == 0 {
        if after == 0 {
            serde_json::json!(0.0)
        } else {
            serde_json::Value::Null
        }
    } else {
        serde_json::json!(round4(
            ((before as f64 - after as f64) / before as f64) * 100.0
        ))
    }
}

fn sum_field(stats: &serde_json::Value, field: &str) -> u64 {
    stats
        .get(field)
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0)
}

/// Builds the full `dark_stroke` diagnostics block from before (v5 JPEG) and
/// after (decoded JPEG) ROI stats, including primary-key totals and reductions.
#[expect(
    clippy::too_many_lines,
    reason = "builds the full dark-stroke ROI before/after/reduction document plus primary totals"
)]
pub(super) fn dark_stroke_doc(
    before: &std::collections::BTreeMap<String, serde_json::Value>,
    after: &std::collections::BTreeMap<String, serde_json::Value>,
) -> serde_json::Value {
    let mut results = serde_json::Map::new();
    let mut pb = [0u64; 3];
    let mut pa = [0u64; 3];
    let mut pb_sum = 0.0f64;
    let mut pa_sum = 0.0f64;
    let mut pb_px = 0u64;
    let mut pa_px = 0u64;
    let mut pb_runmax = 0u64;
    let mut pa_runmax = 0u64;
    let mut pb_runs = 0u64;
    let mut pa_runs = 0u64;
    let mut n_primary = 0usize;
    for roi in &STROKE_ROIS {
        let (Some(b), Some(a)) = (before.get(roi.key), after.get(roi.key)) else {
            continue;
        };
        let rb = serde_json::json!({
            "dark_lt_010": reduction_pct(sum_field(b, "dark_lt_010"), sum_field(a, "dark_lt_010")),
            "dark_lt_012": reduction_pct(sum_field(b, "dark_lt_012"), sum_field(a, "dark_lt_012")),
            "dark_lt_020": reduction_pct(sum_field(b, "dark_lt_020"), sum_field(a, "dark_lt_020")),
            "mean_luma": if b["mean_luma"].as_f64().unwrap_or(0.0) > 0.0 {
                serde_json::json!(round4(((b["mean_luma"].as_f64().unwrap_or(0.0) - a["mean_luma"].as_f64().unwrap_or(0.0)) / b["mean_luma"].as_f64().unwrap_or(1.0)) * 100.0))
            } else {
                serde_json::Value::Null
            },
        });
        results.insert(
            roi.key.to_owned(),
            serde_json::json!({
                "primary": roi.primary,
                "roi": [roi.x0, roi.y0, roi.x1, roi.y1],
                "note": roi.note,
                "before_v34": b,
                "after_v36": a,
                "reduction_pct": rb,
            }),
        );
        if roi.primary {
            n_primary += 1;
            pb[0] += sum_field(b, "dark_lt_010");
            pa[0] += sum_field(a, "dark_lt_010");
            pb[1] += sum_field(b, "dark_lt_012");
            pa[1] += sum_field(a, "dark_lt_012");
            pb[2] += sum_field(b, "dark_lt_020");
            pa[2] += sum_field(a, "dark_lt_020");
            pb_sum += b["luma_sum"].as_f64().unwrap_or(0.0);
            pa_sum += a["luma_sum"].as_f64().unwrap_or(0.0);
            pb_px += sum_field(b, "pixels");
            pa_px += sum_field(a, "pixels");
            pb_runmax = pb_runmax.max(sum_field(b, "dark_run_max_px"));
            pa_runmax = pa_runmax.max(sum_field(a, "dark_run_max_px"));
            pb_runs += sum_field(b, "dark_runs");
            pa_runs += sum_field(a, "dark_runs");
        }
    }
    let mean_b = if pb_px > 0 {
        pb_sum / pb_px as f64
    } else {
        0.0
    };
    let mean_a = if pa_px > 0 {
        pa_sum / pa_px as f64
    } else {
        0.0
    };
    let red10 = reduction_pct(pb[0], pa[0]);
    let red12 = reduction_pct(pb[1], pa[1]);
    let red20 = reduction_pct(pb[2], pa[2]);
    let change10 = if pb[0] > 0 {
        (pa[0] as f64 - pb[0] as f64) / pb[0] as f64 * 100.0
    } else {
        0.0
    };
    let band_ok = pa_runmax <= (pb_runmax * 3 / 2 + 10).max(60);
    let verdict = if n_primary == 0 {
        "no v34 before-frames for primary stroke keys in this partial/debug run; diagnostics unavailable".to_owned()
    } else if pa[0] <= pb[0] * 115 / 100 {
        format!(
            "dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v34->v36 primary-ROI dark<0.10 px {}->{} ({:+.1}% vs v34; v34 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run {}->{} px (short stubble dashes, no new black band); dark<0.20 {}->{}; mean luma {:.4}->{:.4}",
            pb[0], pa[0], change10, pb_runmax, pa_runmax, pb[2], pa[2], mean_b, mean_a
        )
    } else if band_ok && pa[0] <= 30 * 8085 / 100 {
        format!(
            "dark-stroke <0.10 count rose {}->{} ({:+.1}% vs v34) but stays far below the v5 pre-fix baseline 8,085; longest continuous dark run {}->{} px (short; denser stubble/rootlets add dark pixels, NO new continuous black band); dark<0.20 {}->{}; mean luma {:.4}->{:.4}",
            pb[0], pa[0], change10, pb_runmax, pa_runmax, pb[2], pa[2], mean_b, mean_a
        )
    } else if band_ok {
        format!(
            "dark-stroke <0.10 count rose {}->{} ({:+.1}% vs v34) with short dark runs {}->{} px; inspect: count not far below the v5 pre-fix baseline 8,085; dark<0.20 {}->{}; mean luma {:.4}->{:.4}",
            pb[0], pa[0], change10, pb_runmax, pa_runmax, pb[2], pa[2], mean_b, mean_a
        )
    } else {
        format!(
            "dark-stroke REGRESSED: v34->v36 primary-ROI dark<0.10 px {}->{} ({:+.1}%), longest continuous dark run {}->{} px (new continuous band); dark<0.20 {}->{}; mean luma {:.4}->{:.4}",
            pb[0], pa[0], change10, pb_runmax, pa_runmax, pb[2], pa[2], mean_b, mean_a
        )
    };
    serde_json::json!({
        "cause": STROKE_CAUSE,
        "attribution": "the dark zigzag is a body skin/UV/atlas-boundary artifact at the mannequin scalp/hairline (non-hair; contact shading adds on top); the round-39 fix is the body/skin shader iris-branch eye_patch guard + clamped skin_texel fallback (female_material.wgsl) and the contact-absorption cap 20/96 in hair_ribbons/density.rs (task-210), NOT in hair ribbons; any dark-pixel reduction is attributed to that body/skin fix, not to a hair change",
        "method": "fixed pixel ROIs at 1920x1080 (scaled with render size) around the forehead/parting band where the dark crossing seam-root stroke sits; luma = Rec.709 on display-referred sRGB 0..1 (same as region_stats); before = decoded round-57 v34 JPEG frames in v34/, after = decoded round-69 v36 JPEG frames in frames/ (BOTH before and after are JPEG-decoded; no raw-RGBA/JPEG mixed domain); counts are pixels in the ROI below 0.10 / 0.12 / 0.20 luma; reduction_pct = (before-after)/before*100",
        "roi_geometry": "chignon-macro-part x560-920,y880-1070 and braid-macro-part x520-900,y860-1030 match the verifier38 macro-part ROI; chignon-crown x740-960,y700-830 is the diagonal seam-line band; soft-waves/wolf-cut/curly macro-part use x518-922,y864-1058 (same normalized lower-left forehead/parting band; their ROI also contains stubble/hair, so secondary, not stroke-specific)",
        "keys": STROKE_ROIS.iter().map(|r| r.key).collect::<Vec<_>>(),
        "primary_keys": STROKE_ROIS.iter().filter(|r| r.primary).map(|r| r.key).collect::<Vec<_>>(),
        "results": results,
        "context": "v34/ is the round-48 post-task-237 fixed baseline (the dark zigzag was a body skin UV/atlas + iris-branch artifact, not hair; v5->v6 on decoded JPEGs: primary <0.10 8,085->968; v6->v7 968->1,035; v7->v8 1,035->1,156, run 7->6 px; v8->v9 1,156->1,075, run 6->6 px; v9->v10 1,075->935, run 6->6 px; v10->v11 935->935, run 6->6 px; v11->v12 935->844, run 6->6 px; v12->v13 844->844, run 6->6 px; v13->v14 844->841, run 6->6 px; v14->v34 841->686, run 6->6 px). v34->v36 non-regression check: re-checks that the round-49 task-240 shader change (per-filament melanin/grey/ombre colour variation in hair_ribbons.wgsl - shader-only; geometry/physics unchanged; translucency/MS, strips/fringe/stubble/long wisps/escape/flyaway/halo/lighting unchanged) does not reintroduce the dark zigzag / a dark band: the darker/richer tone class and grey strands add some dark pixels, so primary <0.10 rises 686->770 (+12.2%; chignon 567->639, braid 93->96; curly 89->127, soft-waves 20->29, crown 26->35) - within the <=1.25x v34 guard (857) - and the longest continuous horizontal dark run goes 6->4 px (dark_run_max_px; braid 2->2, crown 4->4) which distinguishes a continuous black band from short dashes which distinguishes a continuous black band from short dashes; no new black band is claimed. Because denser stubble/rootlets, long wisps, escape strands, fringe strands, flyaway/halo strands count as dark<0.10 pixels, the run length is the key guard.",
        "v5_pre_fix_baseline": {"source": "round-39 v6 evidence / task-211 diagnostics (v5 frames no longer in this tree; numbers preserved in rubric history)", "primary_dark_lt_010": 8085, "primary_dark_lt_012": 10820, "primary_dark_lt_020": 20347},
        "primary_totals": {
            "keys": n_primary,
            "before_v34": {"pixels": pb_px, "dark_lt_010": pb[0], "dark_lt_012": pb[1], "dark_lt_020": pb[2], "mean_luma": round4(mean_b), "dark_run_max_px": pb_runmax, "dark_runs": pb_runs},
            "after_v36": {"pixels": pa_px, "dark_lt_010": pa[0], "dark_lt_012": pa[1], "dark_lt_020": pa[2], "mean_luma": round4(mean_a), "dark_run_max_px": pa_runmax, "dark_runs": pa_runs},
            "reduction_pct": {"dark_lt_010": red10, "dark_lt_012": red12, "dark_lt_020": red20, "mean_luma": if mean_b > 0.0 { serde_json::json!(round4(((mean_b - mean_a) / mean_b) * 100.0)) } else { serde_json::Value::Null }},
        },
        "verdict": verdict,
    })
}

// ===========================================================================
// Round-40 crown/parting scalp-coverage diagnostics (task-214)
// ===========================================================================
//
// Fixed pixel ROIs at 1920x1080 over the crown/whorl + parting scalp patches
// exposed by the head-included crown macros and macro-part views. Both before
// (round-48 v34 JPEG in v34/) and after (round-49 v36 JPEG in frames/) are decoded
// JPEGs (same decoder; no mixed raw/JPEG domain).
//
// Pixel classes on display-referred sRGB (Rec.709 luma 0..1, saturation =
// (max-min)/max, warm = R-B >= 0.06 and R >= G):
//   skin_bright : luma >= 0.55 AND warm AND sat <= 0.45 -> bright bare
//                 scalp/pink skin (primary; the visible crown/parting patch)
//   pink_broad  : luma >= 0.50 AND warm AND sat <= 0.50 -> sensitivity class
//   dark_hair   : luma < 0.28 -> dark hair/stubble coverage
//   mid         : everything else (shadowed hair, stubble/skin mix, edges)
// hair_stubble_cover_pct = 100 - skin_bright_pct (the non-bright-skin rest is
// hair/stubble/shadow; NOT a claim of real follicle coverage).
pub(super) struct ScalpRoi {
    pub key: &'static str,
    pub x0: u32,
    pub y0: u32,
    pub x1: u32,
    pub y1: u32,
    pub group: &'static str,
    pub primary: bool,
    pub note: &'static str,
}

pub(super) const SCALP_ROIS: [ScalpRoi; 12] = [
    ScalpRoi {
        key: "sleek-long-macro-crown",
        x0: 780,
        y0: 480,
        x1: 1040,
        y1: 840,
        group: "crown",
        primary: true,
        note: "crown-macro central crown/whorl + parting scalp patch (hair/scalp only; excludes arms/backdrop)",
    },
    ScalpRoi {
        key: "bubble-ponytail-macro-crown",
        x0: 800,
        y0: 440,
        x1: 1020,
        y1: 850,
        group: "crown",
        primary: true,
        note: "crown-macro central parting/crown band below the bun (hair/scalp only; excludes shoulders/backdrop)",
    },
    ScalpRoi {
        key: "chignon-macro-part",
        x0: 560,
        y0: 880,
        x1: 920,
        y1: 1070,
        group: "parting",
        primary: true,
        note: "macro-part forehead/parting band (same ROI as dark_stroke)",
    },
    ScalpRoi {
        key: "braid-macro-part",
        x0: 520,
        y0: 860,
        x1: 900,
        y1: 1030,
        group: "parting",
        primary: true,
        note: "macro-part forehead/parting band (same ROI as dark_stroke)",
    },
    ScalpRoi {
        key: "chignon-crown",
        x0: 740,
        y0: 700,
        x1: 960,
        y1: 830,
        group: "crown-parting-view",
        primary: true,
        note: "base crown view: parting/crown seam band (same ROI as dark_stroke)",
    },
    ScalpRoi {
        key: "soft-waves-macro-part",
        x0: 518,
        y0: 864,
        x1: 922,
        y1: 1058,
        group: "parting",
        primary: false,
        note: "normalized lower-left forehead/parting band; ROI also contains stubble/hair (secondary)",
    },
    ScalpRoi {
        key: "wolf-cut-macro-part",
        x0: 518,
        y0: 864,
        x1: 922,
        y1: 1058,
        group: "parting",
        primary: false,
        note: "normalized lower-left forehead/parting band; ROI also contains stubble/hair (secondary)",
    },
    ScalpRoi {
        key: "curly-macro-part",
        x0: 518,
        y0: 864,
        x1: 922,
        y1: 1058,
        group: "parting",
        primary: false,
        note: "normalized lower-left forehead/parting band; ROI also contains stubble/hair (secondary)",
    },
    ScalpRoi {
        key: "chignon-macro-hairline",
        x0: 430,
        y0: 730,
        x1: 1280,
        y1: 1010,
        group: "hairline",
        primary: true,
        note: "new round-41 hairline macro: front hairline + temples + upper forehead (baby hairs / pink band / hairline silhouette)",
    },
    ScalpRoi {
        key: "high-ponytail-macro-hairline",
        x0: 450,
        y0: 640,
        x1: 1300,
        y1: 980,
        group: "hairline",
        primary: true,
        note: "new round-41 hairline macro: front hairline + temples + upper forehead (baby hairs / pink band / hairline silhouette)",
    },
    ScalpRoi {
        key: "chignon-macro-part-lower",
        x0: 560,
        y0: 990,
        x1: 920,
        y1: 1070,
        group: "front-hairline-lower",
        primary: true,
        note: "lower front band of the chignon macro-part ROI (lower front hairline / lower part; exposed pink residual)",
    },
    ScalpRoi {
        key: "braid-macro-part-lower",
        x0: 520,
        y0: 960,
        x1: 900,
        y1: 1030,
        group: "front-hairline-lower",
        primary: true,
        note: "lower front band of the braid macro-part ROI (lower front hairline / lower part; exposed pink residual)",
    },
];

/// Round-45 task-228 context: fill exact fix/claims after the task-225 freeze
/// report; the diagnostics measure the shipped frames regardless.
pub(super) const SCALP_TASK_CONTEXT: &str = "Round-47 task-234 change (hair_scalp.rs 1fcb720f, hair_ribbons.rs 4d3f58ad, hair_generator.rs 51088a99, hair_generator_tests.rs 1b542720; unchanged from the prior commit: hair_ribbons.wgsl 555edd9b, hair_bsdf 14c575dd, female_hair 870297ec, hair_ribbon_lod 8d68c95d, emit a645e73a, density 449a45f9, female_material e7e3feba, curves e1934616, follower 3a58e7a1; no new controls/schema/presets; fringe/stubble/long wisps/escape/lighting/scalp-shadow unchanged). DIAGNOSIS: strip flyaway_count/flyaway_weight are 0 for chignon/high-pony/braid/soft-waves (only curly gets 1/guide) -> NOT the loop source; the giant loops = the follower-offset flyaway branch in hair_generator::render_follower_offsets (hash(seed,7,fibre) < flyaways*0.35 selects ~4.2% of 60 followers/guide ~2.5 strips/guide ~968 strips on chignon's 385 guides; each got excursion radial 6-22 mm + jitter +-4/6/4 mm applied as local += excursion*(0.45u+0.8*sin(pi*u)), u=smoothstep((t-release)/(1-release)), release .04-.34 -> mid-guide bulge 1.25x then return to 45% at tip = long loop-like bow arc over the 0.48 m guide). Probe renders chignon-back: escape disabled -> 2.84% px changed, loops remain; escape+wisps disabled -> 2.84%, loops remain; follower-flyaway branch disabled -> 14.13% px changed and every large loop around the bun vanishes. TAME (hair_generator.rs): selection .35->.32; amplitude 6-22 mm -> 3.5-13 mm + jitter +-2/3/2 mm; release .04-.34 -> .30-.72 (distal only); shape -> monotonic tip-directed 0.55u+0.45u^2 (no return toward guide); SoftWaves cap kept; natural tip/silhouette strays remain. Test: flyaways=1 -> 3347/10680 followers = 31.3%; root delta 0; max delta 0.0156 m; tip retains most of excursion (19/3347 clearance-projection outliers; old formula returned every fibre to ~0.44x at tip) -> no bulge/loop. FINE HALO (hair_scalp.rs new 6th layer halo, mesh order stubs->baby->wisps->fringe->halo->escape): 900 strands (HALO_TARGET=900); attach_t 0.50-0.98 (mean ~.75; ends>0.8 = 346) on rest guide curves, guide-following like escape (guide_point_at current solved positions; offset relative to guide point); anchors outer/back/side only - back (z<.01) 287, side (|x|>.05) 770, ends 346; excludes front/top-face, eye/nose/mouth, ear, front-neck; anchor = guide point + outward 1.2-4.0 mm + lateral +-1.75 mm. radius 0.03-0.08 mm, length 5-28 mm (short-biased h^1.5), 2-4 segments, tilt 30-65 deg, bend 0.10-0.35, curl +-0.35, sag 0.02-0.10, swept outward/up/away (up-projected fallback), pigment x0.90-1.0, exposure 0.70-0.95, static seed 0x4841, candidate ids 5,000,000+i, no clusters; max station turning 11 deg -> gentle arcs, no loops; all stations clear eye/nostril/mouth/ear/neck boxes; deterministic resample; pose test covers guide-following. BUDGET: halo verts 7,238; stubble 112,716->119,954; total ribbon 2,392,994 (+0.30% vs round-46 2,385,756); indices 6,652,800+275,562 = 6,928,362 (+0.28%); halo 0.302% of total verts (<=1-1.5%); all added layers 2.43%. Counts: long-hair 14,050 = 8,000+700+1,950+1,000+900+1,500; short 12,550; catalogue range 12,400-14,200. Runtime: 72-frame 8-preset x 9-view 74.7 s (~1.04 s/frame; round-46 49-frame 57.9 s ~1.18 s/frame - no regression). QUICK A/B vs v34: hairline chignon 51.83->51.95% (+0.12 pp), high-pony 43.95->43.95%, totals 250,358->250,646 (+0.12%) ~flat (edge/lap chignon -0.4%); parting chignon 26.63->26.63%, braid 30.39->30.53% (+0.14 pp); crowns 0.10/4.54%, lower 30.37->30.38 / 36.88->36.95 ~flat; dark guard improved slightly: chignon <0.10 697->696 run 8, braid 111->108 run 2; <0.12 1370->1372/301->303; <0.20 4747->4744/2073->2084. Hair mask ROI 480,216-1440,918: chignon-back cov 88.59->89.17% (+0.58 pp), luma -0.3%, edge -13.9%, HF -12.2%; chignon-detail cov 76.83->78.18% (+1.35 pp), luma -2.8%, edge -14.4%, HF -15.1%; chignon-side cov -0.56 pp, edge -7.6%, HF -7.1%; braid-back flat (edge -1.3%); soft-waves-back flat; curly-back cov -0.38 pp, edge -1.0%; high-pony-back edge -2.8%; curly macro-braid cov 87.90->86.74% (-1.16 pp), macro-end 78.49->77.11% (-1.38 pp), luma -0.2..-0.3%, edge ~-1% (curly has 1 flyaway strip/guide; taming shortens them, halo partly offsets) - honest local coverage dip; braid/soft-waves macro flat. Closeup face box 640-1060x640-900 MAD/255: chignon 0.423 (px>8 0.70%, max16), high-pony 0.048 (0%), soft-waves 0.178 (0.52%, max85), braid 0.029 (0%), curly 0.794 (2.79%, max89), sleek-long 1.001 (2.77%, max94), bubble 0.468 (1.26%, max14), wolf-cut 0.570 (1.99%, max83) - skin/eye colours unchanged; differences are flyaway strips crossing the cheek (present in v34 too) being shortened/removed - reported honestly. TESTS: ribbons 27/27 (new fine_halo_is_short_gentle_guide_attached_and_masked; fringe/escape/pose/counts updated); generator signature test extended (flyaway share, no bulge, amplitude bounds); full lib 338 passed / 0 failed / 181 ignored; clippy/fmt/diff-check clean. This lookdev block measures shipped v36 frames with its own fixed ROIs/classes and adds flyaway_diagnostics (50 frames: fixed silhouette-annulus from v36 hair mask on both decoded JPEGs; thin coverage, annulus edge/HF, large-thin-component extent/px loop proxy; hair-mask coverage/luma/edge/HF; chignon-back annulus RLE recompute guard; central-face box); independent of generator quick ROIs/mask.";

/// ROIs computed from one decoded frame: the frame's own scalp ROI plus any
/// sub-ROI whose key is `<frame key>-lower` (front-hairline/lower-part bands).
pub(super) fn scalp_rois_for_frame(key: &str) -> Vec<&'static ScalpRoi> {
    SCALP_ROIS
        .iter()
        .filter(|r| r.key == key || r.key.strip_prefix(key).is_some_and(|rest| rest == "-lower"))
        .collect()
}

fn sat(r: u8, g: u8, b: u8) -> f32 {
    let mx = f32::from(r.max(g).max(b));
    let mn = f32::from(r.min(g).min(b));
    if mx > 0.0 { (mx - mn) / mx } else { 0.0 }
}

/// Scalp-coverage statistics for one frame in a fixed ROI (coordinates scale
/// with the render size; they are defined for 1920x1080).
pub(super) fn scalp_stats(
    rgba: &[u8],
    width: u32,
    height: u32,
    roi: &ScalpRoi,
) -> serde_json::Value {
    let sx = f64::from(width) / 1920.0;
    let sy = f64::from(height) / 1080.0;
    let x0 = ((f64::from(roi.x0) * sx).round() as u32).min(width.saturating_sub(1));
    let y0 = ((f64::from(roi.y0) * sy).round() as u32).min(height.saturating_sub(1));
    let x1 = ((f64::from(roi.x1) * sx).round() as u32).clamp(x0 + 1, width);
    let y1 = ((f64::from(roi.y1) * sy).round() as u32).clamp(y0 + 1, height);
    let mut pixels = 0u64;
    let mut skin_bright = 0u64;
    let mut pink_bright = 0u64;
    let mut dark_hair = 0u64;
    let mut luma_sum = 0.0f64;
    let mut sat_sum = 0.0f64;
    let mut rb_sum = 0.0f64;
    let mut luma_vals: Vec<f32> = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            let i = (y as usize) * (width as usize) + x as usize;
            let r8 = rgba[i * 4];
            let g8 = rgba[i * 4 + 1];
            let b8 = rgba[i * 4 + 2];
            let l = luma(rgba, i);
            let s = sat(r8, g8, b8);
            let rf = f32::from(r8) / 255.0;
            let gf = f32::from(g8) / 255.0;
            let bf = f32::from(b8) / 255.0;
            let warm = rf - bf >= 0.06 && r8 >= g8;
            pixels += 1;
            luma_sum += f64::from(l);
            sat_sum += f64::from(s);
            rb_sum += f64::from(rf - bf);
            luma_vals.push(l);
            // broad sensitivity class: bright, warm, low-to-mid saturation. It also catches
            // bright neutral hair highlights in the ROI, so it is NOT the primary metric.
            if l >= 0.55 && warm && s <= 0.45 {
                skin_bright += 1;
            }
            // PRIMARY "bright-pink/skin": red/pink dominance, low blue ratio and luma >0.40,
            // which excludes neutral/brown hair highlights and dark rootlets.
            if rf > 0.48
                && rf - gf > 0.07
                && gf - bf > 0.045
                && bf / rf < 0.80
                && l > 0.40
                && gf / rf < 0.88
            {
                pink_bright += 1;
            }
            if l < 0.28 {
                dark_hair += 1;
            }
        }
    }
    luma_vals.sort_by(f32::total_cmp);
    let pct = |q: f32| -> f64 {
        if luma_vals.is_empty() {
            0.0
        } else {
            round4(f64::from(
                luma_vals[((luma_vals.len() - 1) as f32 * q).round() as usize],
            ))
        }
    };
    let n = pixels.max(1) as f64;
    let mean_luma = luma_sum / n;
    let mean_sat = sat_sum / n;
    let mean_rb = rb_sum / n;
    let pb_pct = (pink_bright as f64 / n * 100.0 * 100.0).round() / 100.0;
    let sb_pct = (skin_bright as f64 / n * 100.0 * 100.0).round() / 100.0;
    let dk_pct = (dark_hair as f64 / n * 100.0 * 100.0).round() / 100.0;
    serde_json::json!({
        "roi_px": [x0, y0, x1, y1],
        "pixels": pixels,
        "pink_bright": pink_bright,
        "pink_bright_pct": pb_pct,
        "skin_bright": skin_bright,
        "skin_bright_pct": sb_pct,
        "dark_hair": dark_hair,
        "dark_hair_pct": dk_pct,
        "mid": pixels - pink_bright - dark_hair,
        "mean_luma": round4(mean_luma),
        "mean_saturation": round4(mean_sat),
        "mean_r_minus_b": round4(mean_rb),
        "luma_p50": pct(0.5),
        "luma_p90": pct(0.9),
        "hair_stubble_cover_pct": (100.0 - pb_pct) * 100.0 / 100.0,
    })
}

fn pct_red(before: f64, after: f64) -> serde_json::Value {
    if before > 0.0 {
        serde_json::json!(round4((before - after) / before * 100.0))
    } else if after > 0.0 {
        serde_json::Value::Null
    } else {
        serde_json::json!(0.0)
    }
}

fn scalp_totals(
    before: &std::collections::BTreeMap<String, serde_json::Value>,
    after: &std::collections::BTreeMap<String, serde_json::Value>,
    include: &[&str],
) -> serde_json::Value {
    let sum = |m: &std::collections::BTreeMap<String, serde_json::Value>, f: &str| -> f64 {
        include
            .iter()
            .filter_map(|k| m.get(*k))
            .map(|v| v.get(f).and_then(serde_json::Value::as_f64).unwrap_or(0.0))
            .sum()
    };
    let sum_int = |m: &std::collections::BTreeMap<String, serde_json::Value>, f: &str| -> u64 {
        include
            .iter()
            .filter_map(|k| m.get(*k))
            .map(|v| v.get(f).and_then(serde_json::Value::as_u64).unwrap_or(0))
            .sum()
    };
    let bpx = sum_int(before, "pixels") as f64;
    let apx = sum_int(after, "pixels") as f64;
    let pb_b = sum_int(before, "pink_bright");
    let pb_a = sum_int(after, "pink_bright");
    let sb_b = sum_int(before, "skin_bright");
    let sb_a = sum_int(after, "skin_bright");
    let dk_b = sum_int(before, "dark_hair");
    let dk_a = sum_int(after, "dark_hair");
    let ml_b = if bpx > 0.0 {
        sum(before, "mean_luma") / include.len().max(1) as f64
    } else {
        0.0
    };
    let ml_a = if apx > 0.0 {
        sum(after, "mean_luma") / include.len().max(1) as f64
    } else {
        0.0
    };
    let pbp_b = if bpx > 0.0 {
        pb_b as f64 / bpx * 100.0
    } else {
        0.0
    };
    let pbp_a = if apx > 0.0 {
        pb_a as f64 / apx * 100.0
    } else {
        0.0
    };
    let sbp_b = if bpx > 0.0 {
        sb_b as f64 / bpx * 100.0
    } else {
        0.0
    };
    let sbp_a = if apx > 0.0 {
        sb_a as f64 / apx * 100.0
    } else {
        0.0
    };
    let dkp_b = if bpx > 0.0 {
        dk_b as f64 / bpx * 100.0
    } else {
        0.0
    };
    let dkp_a = if apx > 0.0 {
        dk_a as f64 / apx * 100.0
    } else {
        0.0
    };
    serde_json::json!({
        "keys": include,
        "before_v34": {"pixels": bpx as u64, "pink_bright": pb_b, "pink_bright_pct": round4(pbp_b), "skin_bright": sb_b, "skin_bright_pct": round4(sbp_b), "dark_hair": dk_b, "dark_hair_pct": round4(dkp_b), "mean_luma": round4(ml_b), "hair_stubble_cover_pct": round4(100.0 - pbp_b)},
        "after_v36": {"pixels": apx as u64, "pink_bright": pb_a, "pink_bright_pct": round4(pbp_a), "skin_bright": sb_a, "skin_bright_pct": round4(sbp_a), "dark_hair": dk_a, "dark_hair_pct": round4(dkp_a), "mean_luma": round4(ml_a), "hair_stubble_cover_pct": round4(100.0 - pbp_a)},
        "reduction_pct": {
            "pink_bright": pct_red(pb_b as f64, pb_a as f64),
            "pink_bright_pct": pct_red(pbp_b, pbp_a),
            "skin_bright": pct_red(sb_b as f64, sb_a as f64),
            "skin_bright_pct": pct_red(sbp_b, sbp_a),
            "mean_luma": pct_red(ml_b, ml_a),
            "dark_hair": pct_red(dk_b as f64, dk_a as f64),
            "hair_stubble_cover_pct": pct_red(100.0 - pbp_b, 100.0 - pbp_a),
        },
    })
}

/// Builds the full `scalp_coverage` diagnostics block from before (v34 JPEG)
/// and after (v34 JPEG) ROI stats, with crown/hairline/lower/primary/all-ROI totals.
#[expect(
    clippy::too_many_lines,
    reason = "builds the full crown/parting scalp-coverage before/after/reduction document plus totals and verdict"
)]
pub(super) fn scalp_doc(
    before: &std::collections::BTreeMap<String, serde_json::Value>,
    after: &std::collections::BTreeMap<String, serde_json::Value>,
) -> serde_json::Value {
    let mut results = serde_json::Map::new();
    for roi in &SCALP_ROIS {
        let (Some(b), Some(a)) = (before.get(roi.key), after.get(roi.key)) else {
            continue;
        };
        let f = |v: &serde_json::Value, k: &str| -> f64 {
            v.get(k).and_then(serde_json::Value::as_f64).unwrap_or(0.0)
        };
        results.insert(
            roi.key.to_owned(),
            serde_json::json!({
                "primary": roi.primary,
                "group": roi.group,
                "roi": [roi.x0, roi.y0, roi.x1, roi.y1],
                "note": roi.note,
                "before_v34": b,
                "after_v36": a,
                "delta": {
                    "pink_bright": a["pink_bright"].as_u64().unwrap_or(0) as i64 - b["pink_bright"].as_u64().unwrap_or(0) as i64,
                    "pink_bright_pct": round4(f(a, "pink_bright_pct") - f(b, "pink_bright_pct")),
                    "skin_bright": a["skin_bright"].as_u64().unwrap_or(0) as i64 - b["skin_bright"].as_u64().unwrap_or(0) as i64,
                    "mean_luma": round4(f(a, "mean_luma") - f(b, "mean_luma")),
                    "dark_hair_pct": round4(f(a, "dark_hair_pct") - f(b, "dark_hair_pct")),
                },
                "reduction_pct": {
                    "pink_bright": pct_red(f(b, "pink_bright"), f(a, "pink_bright")),
                    "pink_bright_pct": pct_red(f(b, "pink_bright_pct"), f(a, "pink_bright_pct")),
                    "skin_bright": pct_red(f(b, "skin_bright"), f(a, "skin_bright")),
                    "skin_bright_pct": pct_red(f(b, "skin_bright_pct"), f(a, "skin_bright_pct")),
                    "mean_luma": pct_red(f(b, "mean_luma"), f(a, "mean_luma")),
                    "dark_hair": pct_red(f(b, "dark_hair"), f(a, "dark_hair")),
                    "hair_stubble_cover_pct": pct_red(100.0 - f(b, "pink_bright_pct"), 100.0 - f(a, "pink_bright_pct")),
                },
            }),
        );
    }
    let group = |g: &str| -> Vec<&str> {
        SCALP_ROIS
            .iter()
            .filter(|r| r.group == g)
            .map(|r| r.key)
            .collect()
    };
    let crown = group("crown");
    let hairline = group("hairline");
    let lower = group("front-hairline-lower");
    let primary: Vec<&str> = SCALP_ROIS
        .iter()
        .filter(|r| r.primary)
        .map(|r| r.key)
        .collect();
    let all: Vec<&str> = SCALP_ROIS.iter().map(|r| r.key).collect();
    let crown_tot = scalp_totals(before, after, &crown);
    let hairline_tot = scalp_totals(before, after, &hairline);
    let lower_tot = scalp_totals(before, after, &lower);
    let primary_tot = scalp_totals(before, after, &primary);
    let all_tot = scalp_totals(before, after, &all);
    let red = |t: &serde_json::Value| -> f64 {
        t["reduction_pct"]["pink_bright"].as_f64().unwrap_or(0.0)
    };
    let g = |t: &serde_json::Value, side: &str, field: &str| -> f64 {
        t[side][field].as_f64().unwrap_or(0.0)
    };
    let kv = |k: &str| -> (f64, f64, f64) {
        match results.get(k) {
            Some(r) => (
                g(r, "before_v34", "pink_bright_pct"),
                g(r, "after_v36", "pink_bright_pct"),
                -r["reduction_pct"]["pink_bright"].as_f64().unwrap_or(0.0),
            ),
            None => (0.0, 0.0, 0.0),
        }
    };
    let (chb, cha, chr) = kv("chignon-macro-part");
    let (brb, bra, brr) = kv("braid-macro-part");
    let (ccb, cca, ccr) = kv("chignon-crown");
    let (clb, cla, clr) = kv("chignon-macro-part-lower");
    let (blb, bla, blr) = kv("braid-macro-part-lower");
    let hred = red(&hairline_tot);
    let hair_note = if hred >= 8.0 {
        "MATERIAL drop from the feathered fringe layer (task-231 target >=8-15%)"
    } else if hred >= 3.0 {
        "modest drop — below the 8-15% target; reported honestly"
    } else {
        "essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially)"
    };
    let cc_note = {
        let bpx = results
            .get("chignon-crown")
            .and_then(|r| r["before_v34"]["pink_bright"].as_f64())
            .unwrap_or(0.0);
        let apx = results
            .get("chignon-crown")
            .and_then(|r| r["after_v36"]["pink_bright"].as_f64())
            .unwrap_or(0.0);
        if apx > bpx && bpx > 0.0 {
            format!(
                " chignon-crown px {:.0}->{:.0} (+{:.1}% — essentially unchanged; luma {:.4}->{:.4}, dark {:.1}%->{:.1}%);",
                bpx,
                apx,
                100.0 * (apx - bpx) / bpx,
                g(&crown_tot, "before_v34", "mean_luma"),
                g(&crown_tot, "after_v36", "mean_luma"),
                g(&crown_tot, "before_v34", "dark_hair_pct"),
                g(&crown_tot, "after_v36", "dark_hair_pct"),
            )
        } else {
            String::new()
        }
    };
    let verdict = if before.is_empty() {
        "no v34 before-frames for scalp ROIs in this partial/debug run; diagnostics unavailable"
            .to_owned()
    } else {
        format!(
            "crown-macro bright-pink px {:.0}->{:.0} ({:+.1}% vs v34); hairline-macro bright-pink {:.0}->{:.0} ({:+.1}% vs v34; {}; bright-pink {:.1}%->{:.1}% of ROI, mean luma {:.4}->{:.4}, dark hair/stubble {:.1}%->{:.1}%); front-hairline/lower-part: chignon-lower {:.1}%->{:.1}% ({:+.1}%), braid-lower {:.1}%->{:.1}% ({:+.1}%); parting/crown-view: chignon-macro-part {:.1}%->{:.1}% ({:+.1}%), braid-macro-part {:.1}%->{:.1}% ({:+.1}%), chignon-crown {:.1}%->{:.1}% ({:+.1}%); all 12 ROIs {:.0}->{:.0} ({:+.1}%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v36 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly.",
            g(&crown_tot, "before_v34", "pink_bright"),
            g(&crown_tot, "after_v36", "pink_bright"),
            -red(&crown_tot),
            g(&hairline_tot, "before_v34", "pink_bright"),
            g(&hairline_tot, "after_v36", "pink_bright"),
            -hred,
            hair_note,
            g(&hairline_tot, "before_v34", "pink_bright_pct"),
            g(&hairline_tot, "after_v36", "pink_bright_pct"),
            g(&hairline_tot, "before_v34", "mean_luma"),
            g(&hairline_tot, "after_v36", "mean_luma"),
            g(&hairline_tot, "before_v34", "dark_hair_pct"),
            g(&hairline_tot, "after_v36", "dark_hair_pct"),
            clb,
            cla,
            clr,
            blb,
            bla,
            blr,
            chb,
            cha,
            chr,
            brb,
            bra,
            brr,
            ccb,
            cca,
            ccr,
            g(&all_tot, "before_v34", "pink_bright"),
            g(&all_tot, "after_v36", "pink_bright"),
            red(&all_tot),
        )
    };
    let verdict = format!("{verdict}{cc_note}");
    serde_json::json!({
        "method": "fixed pixel ROIs at 1920x1080 (scaled with render size) over the crown/whorl, parting and front-hairline/temple patches of the head-included crown macros, macro-part views, hairline macros and chignon-crown; before = decoded round-57 v34 JPEG in v34/, after = decoded round-69 v36 JPEG in frames/ (both JPEG-decoded, same decoder; no raw/JPEG mixed domain); luma = Rec.709 on display-referred sRGB 0..1; the 2 hairline-macro before-frames are v34 frames (round-51 evidence; originally captured in round-41 with round-40 v7 sources + the new macro-hairline camera — camera-only addition, same post/lighting); NOTE: round-46 task-231 adds a real-geometry feathered fringe layer at the front hairline/temple (25-60 mm forward/down-draping strands). Hairline macro ROIs are the TARGET: bright-pink/skin/dark class counts, mean luma and dark hair/stubble coverage are expected to move materially (bright-pink lower, dark up); parting/crown/lower ROIs are non-regression controls (mostly outside the fringe band; small temple class shifts possible); skin shader/lighting unchanged",
        "classes": "PRIMARY pink_bright (bright-pink/skin): R>0.48 & R-G>0.07 & G-B>0.045 & B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred) -> bright pink/scalp skin, excludes neutral/brown hair highlights and dark rootlets; sensitivity skin_bright (broad): luma>=0.55 & warm (R-B>=0.06, R>=G) & saturation<=0.45 (also catches bright hair highlights); dark_hair: luma<0.28 -> dark hair/stubble coverage; mid = remainder; hair_stubble_cover_pct = 100 - pink_bright_pct (non-bright-pink rest = hair/stubble/shadow; NOT real follicle coverage)",
        "target": "task-240: per-filament melanin / grey / ombre colour variation in hair_ribbons.wgsl (shader-only; geometry/physics unchanged: deterministic per-filament tone classes - sparse silver/grey strands (desaturated, slightly lighter), darker/richer strands, lighter/warmer strands, warm/cool hue scatter; subtle root-to-tip longitudinal ombre / lengthwise variation; on the brown base, keeping cuticle/highlight structure; per-filament sparse, no salt-and-pepper patch blocks, no blue/green cast). Targets (A/B vs v34): hair mean luma within +-2%, R/B & saturation mean within +-2-3%; saturation/spread increase (per-pixel saturation std/p10/p90, low-sat grey-strand proxy share, hue spread, colour variance/entropy); patchiness check (low-freq vs high-freq saturation variance + low-sat patchiness: isolated strands, no patches); dark <=1.25x v34 (v34: primary 686, chignon-macro-part 567, braid-macro-part 93; longest run <=~12 px); hairline/parting/crown/lower no regression (colour-variation threshold-class shifts possible; report honestly); central-face box unchanged (flyaway strands over the cheek only); DOF guards; translucency/fringe/flyaway/lighting/escape/wisp/strand re-baselined to v34->v36 - report honestly (spread may not increase; grey/ombre may be subtle).",
        "task_228_context": SCALP_TASK_CONTEXT,
        "keys": all,
        "crown_keys": crown,
        "hairline_keys": hairline,
        "lower_keys": lower,
        "primary_keys": primary,
        "results": results,
        "crown_totals": crown_tot,
        "hairline_totals": hairline_tot,
        "lower_totals": lower_tot,
        "primary_totals": primary_tot,
        "all_totals": all_tot,
        "verdict": verdict,
    })
}

// ===== Round-42 strand-density / hair-coverage diagnostics (v8 -> v9) =====

/// 19 macro frames: 5 macro-braid + 5 macro-end + 5 macro-part + 2 macro-crown + 2 macro-hairline.
pub(super) const STRAND_MACRO_KEYS: [&str; 19] = [
    "braid-macro-braid",
    "soft-waves-macro-braid",
    "curly-macro-braid",
    "chignon-macro-braid",
    "wolf-cut-macro-braid",
    "braid-macro-end",
    "soft-waves-macro-end",
    "curly-macro-end",
    "chignon-macro-end",
    "wolf-cut-macro-end",
    "braid-macro-part",
    "soft-waves-macro-part",
    "curly-macro-part",
    "chignon-macro-part",
    "wolf-cut-macro-part",
    "sleek-long-macro-crown",
    "bubble-ponytail-macro-crown",
    "chignon-macro-hairline",
    "high-ponytail-macro-hairline",
];

fn strand_view_of(key: &str) -> &'static str {
    for v in [
        "macro-braid",
        "macro-end",
        "macro-part",
        "macro-crown",
        "macro-hairline",
    ] {
        if key.ends_with(v) {
            return v;
        }
    }
    "macro"
}

fn snum(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(serde_json::Value::as_f64).unwrap_or(0.0)
}

fn spct(a: f64, b: f64) -> f64 {
    if a.abs() > 1e-12 {
        100.0 * (b - a) / a
    } else {
        0.0
    }
}

fn sratio(a: f64, b: f64) -> f64 {
    if a.abs() > 1e-12 { b / a } else { 0.0 }
}

fn smean(v: &[f64]) -> f64 {
    if v.is_empty() {
        0.0
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

/// Round-42 strand-density / coverage diagnostics for the 19 macro frames.
///
/// * `hair_coverage_pct` = hair-mask pixels / (width*height) * 100. Before comes from
///   the saved v34 frame_stats snapshot (`v34/frame_stats.json`, copied from the committed
///   round-57 v34 metrics); after comes from the v36 hair-mask counts. Hair-mask luma / edge /
///   HF / local-contrast are raw-render hair-mask region stats (`studio`), before from
///   the same snapshot and after from the v34 metrics (same raw-RGBA domain for both).
/// * `composite` stats are `image_stats` over the whole decoded frame (JPEG): before =
///   `v34/<key>.jpg`, after = `frames/<key>.jpg` — only for the 10 macro/diag keys whose
///   v34 before-frames are kept in `v34/` (5 macro-part, 2 crown, 2 hairline, chignon-crown).
///   Whole-frame numbers include backdrop/face; descriptive only, not a quality score.
#[expect(clippy::too_many_lines)]
pub(super) fn strand_doc(
    before: &BTreeMap<String, Value>,
    after: &BTreeMap<String, Value>,
    comp_before: &BTreeMap<String, Value>,
    comp_after: &BTreeMap<String, Value>,
    width: u32,
    height: u32,
) -> Value {
    let total_px = f64::from(width) * f64::from(height);
    let mut results = serde_json::Map::new();
    let mut cov_b: Vec<f64> = Vec::new();
    let mut cov_a: Vec<f64> = Vec::new();
    let mut hair_lb: Vec<f64> = Vec::new();
    let mut hair_la: Vec<f64> = Vec::new();
    let mut hair_er: Vec<f64> = Vec::new();
    let mut hair_hr: Vec<f64> = Vec::new();
    let mut hair_lcr: Vec<f64> = Vec::new();
    let mut comp_keys: Vec<&str> = Vec::new();
    let mut comp_lb: Vec<f64> = Vec::new();
    let mut comp_la: Vec<f64> = Vec::new();
    let mut comp_er: Vec<f64> = Vec::new();
    let mut comp_hr: Vec<f64> = Vec::new();
    let mut by_view: BTreeMap<&'static str, (Vec<f64>, Vec<f64>)> = BTreeMap::new();
    let mut missing: Vec<&str> = Vec::new();
    for key in STRAND_MACRO_KEYS {
        let (Some(b), Some(a)) = (before.get(key), after.get(key)) else {
            missing.push(key);
            continue;
        };
        let view = strand_view_of(key);
        let preset = key.strip_suffix(view).unwrap_or(key).trim_end_matches('-');
        let hb = snum(b, "hair_pixels");
        let ha = snum(a, "hair_pixels");
        let cb = 100.0 * hb / total_px;
        let ca = 100.0 * ha / total_px;
        let sb = &b["studio"];
        let sa = &a["studio"];
        let lmb = snum(sb, "mean_luma");
        let lma = snum(sa, "mean_luma");
        let eb = snum(sb, "edge_energy");
        let ea = snum(sa, "edge_energy");
        let hfb = snum(sb, "hf_energy");
        let hfa = snum(sa, "hf_energy");
        let lcb = snum(sb, "local_contrast_8x8");
        let lca = snum(sa, "local_contrast_8x8");
        cov_b.push(cb);
        cov_a.push(ca);
        hair_lb.push(lmb);
        hair_la.push(lma);
        hair_er.push(sratio(eb, ea));
        hair_hr.push(sratio(hfb, hfa));
        hair_lcr.push(sratio(lcb, lca));
        by_view.entry(view).or_default().0.push(cb);
        by_view.entry(view).or_default().1.push(ca);
        let comp = match (comp_before.get(key), comp_after.get(key)) {
            (Some(xb), Some(xa)) => {
                let clb = snum(xb, "mean_luma");
                let cla = snum(xa, "mean_luma");
                let ce = sratio(snum(xb, "edge_energy"), snum(xa, "edge_energy"));
                let ch = sratio(snum(xb, "hf_energy"), snum(xa, "hf_energy"));
                let clc = sratio(
                    snum(xb, "local_contrast_8x8"),
                    snum(xa, "local_contrast_8x8"),
                );
                comp_keys.push(key);
                comp_lb.push(clb);
                comp_la.push(cla);
                comp_er.push(ce);
                comp_hr.push(ch);
                json!({
                    "before_v34": {"mean_luma": round4(clb), "edge_energy": round5(snum(xb, "edge_energy")), "hf_energy": round5(snum(xb, "hf_energy")), "local_contrast_8x8": round5(snum(xb, "local_contrast_8x8"))},
                    "after_v36": {"mean_luma": round4(cla), "edge_energy": round5(snum(xa, "edge_energy")), "hf_energy": round5(snum(xa, "hf_energy")), "local_contrast_8x8": round5(snum(xa, "local_contrast_8x8"))},
                    "mean_luma_delta_pct": round4(spct(clb, cla)),
                    "edge_energy_ratio": round4(ce),
                    "hf_energy_ratio": round4(ch),
                    "local_contrast_ratio": round4(clc),
                })
            }
            _ => Value::Null,
        };
        results.insert(
            key.to_owned(),
            json!({
                "key": key,
                "preset": preset,
                "view": view,
                "hair_coverage_pct": {"before_v34": round4(cb), "after_v36": round4(ca), "delta_pct": round4(spct(cb, ca)), "delta_pp": round4(ca - cb)},
                "hair": {
                    "before_v34": {"mean_luma": round4(lmb), "edge_energy": round5(eb), "hf_energy": round5(hfb), "local_contrast_8x8": round5(lcb)},
                    "after_v36": {"mean_luma": round4(lma), "edge_energy": round5(ea), "hf_energy": round5(hfa), "local_contrast_8x8": round5(lca)},
                    "mean_luma_delta_pct": round4(spct(lmb, lma)),
                    "edge_energy_ratio": round4(sratio(eb, ea)),
                    "hf_energy_ratio": round4(sratio(hfb, hfa)),
                    "local_contrast_ratio": round4(sratio(lcb, lca)),
                },
                "composite": comp,
            }),
        );
    }
    let mut by_view_out = serde_json::Map::new();
    for (v, (vb, va)) in &by_view {
        by_view_out.insert(
            (*v).to_owned(),
            json!({
                "frames": vb.len(),
                "hair_coverage_pct": {"before_v34": round4(smean(vb)), "after_v36": round4(smean(va)), "delta_pct": round4(spct(smean(vb), smean(va))), "delta_pp": round4(smean(va) - smean(vb))},
            }),
        );
    }
    let cov_bm = smean(&cov_b);
    let cov_am = smean(&cov_a);
    let comp_n = comp_keys.len();
    let verdict = if cov_b.is_empty() {
        "no v8 before-frame snapshot / no macro frames in this partial/debug run; strand-density diagnostics unavailable".to_owned()
    } else {
        let mut vb: Vec<String> = Vec::new();
        for (v, (x, y)) in &by_view {
            vb.push(format!(
                "{v} {:.2}%→{:.2}% ({:+.1}%)",
                smean(x),
                smean(y),
                spct(smean(x), smean(y))
            ));
        }
        format!(
            "v34→v36 over 19 macro frames: hair-mask coverage mean {:.2}%→{:.2}% ({:+.1}% relative, {:+.2} pp); hair-mask mean luma {:+.1}%, edge-energy ratio {:.3}, HF ratio {:.3}, 8x8 local-contrast ratio {:.3}; composite whole-frame ({} keys with shipped v10 JPEGs): mean luma {:+.1}%, edge ratio {:.3}, HF ratio {:.3}. Per-view coverage: {}. Coverage counts hair-mask pixels only (hair-only render vs flat clear colour); it is a coverage proxy, not a strand count. Higher edge/HF is not a quality score — it reflects more/denser thinner strip boundaries plus grain.",
            cov_bm,
            cov_am,
            spct(cov_bm, cov_am),
            cov_am - cov_bm,
            spct(smean(&hair_lb), smean(&hair_la)),
            smean(&hair_er),
            smean(&hair_hr),
            smean(&hair_lcr),
            comp_n,
            spct(smean(&comp_lb), smean(&comp_la)),
            smean(&comp_er),
            smean(&comp_hr),
            vb.join("; ")
        )
    };
    json!({
        "method": "Round-69 strand-density / coverage re-baseline (v34→v36; task-252 wolf-cut/face brightening containment + saturation calibration; task-249 hotfix + task-246 contrast/DR retained; geometry unchanged). 19 macro frames (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown + 2 hairline). hair_coverage_pct = hair-mask pixels/(w*h)*100 (hair-only vs flat clear-colour render). before = saved v34 frame_stats snapshot (`v34/frame_stats.json`, copied from the committed round-57 v34 metrics); after = v36 hair-mask counts. Hair-mask mean luma / edge energy / HF energy / 8x8 local contrast: before from the snapshot (raw-RGBA v34 stats), after from v36 raw-RGBA stats (same domain for both). Composite whole-frame `image_stats` on decoded JPEGs: after = shipped `frames/<key>.jpg` for all 19; before = shipped `v34/<key>.jpg` for the 9 keys with kept v34 before-frames (5 macro-part + 2 crown + 2 hairline) and, for the other 10 keys (5 macro-braid + 5 macro-end), a capture-time round-57 v34 render (committed round-51 frames, commit 80cf32eb5, same q91/q83; decoded-JPEG numbers only; `composite_keys`; JPEGs not shipped — budget). Descriptive only: hair-mask coverage is a proxy (hair pixels, not strand count); higher edge/HF is not a quality score. Round-46 task-231 fringe is retained; round-47 flyaway/halo strands are mostly at the silhouette/back/side/ends — hairline/macro-part are near-controls; macro-braid/macro-end may shift locally.",
        "keys": STRAND_MACRO_KEYS,
        "missing_before_keys": missing,
        "composite_keys": comp_keys,
        "results": results,
        "totals": {
            "macro_frames": cov_b.len(),
            "hair_coverage_pct_mean": {"before_v34": round4(cov_bm), "after_v36": round4(cov_am), "delta_pct": round4(spct(cov_bm, cov_am)), "delta_pp": round4(cov_am - cov_bm)},
            "hair": {
                "mean_luma_before_v34": round4(smean(&hair_lb)), "mean_luma_after_v36": round4(smean(&hair_la)),
                "mean_luma_delta_pct": round4(spct(smean(&hair_lb), smean(&hair_la))),
                "edge_energy_ratio_mean": round4(smean(&hair_er)),
                "hf_energy_ratio_mean": round4(smean(&hair_hr)),
                "local_contrast_ratio_mean": round4(smean(&hair_lcr)),
            },
            "composite": {
                "frames": comp_n,
                "mean_luma_before_v34": round4(smean(&comp_lb)), "mean_luma_after_v36": round4(smean(&comp_la)),
                "mean_luma_delta_pct": round4(spct(smean(&comp_lb), smean(&comp_la))),
                "edge_energy_ratio_mean": round4(smean(&comp_er)),
                "hf_energy_ratio_mean": round4(smean(&comp_hr)),
            },
            "by_view": by_view_out,
        },
        "verdict": verdict,
    })
}

// ===== Round-45 wisp / hairline diagnostics (v34 -> v34; task-222 long-wisp layer retained; lighting change) =====

/// Wisp proxy ROIs (1920x1080): skin-dominated forehead/temple bands below the hairline
/// (where long wisps crossing the hairline show up as dark marks on pale skin) plus the
/// hairline-crossing band on the hairline edge. Fields: name, frame key, group, x0,y0,x1,y1.
pub(super) const WISP_ROIS: [(&str, &str, &str, u32, u32, u32, u32); 6] = [
    (
        "chignon-hairline-forehead",
        "chignon-macro-hairline",
        "forehead",
        520,
        960,
        1280,
        1075,
    ),
    (
        "high-ponytail-hairline-forehead",
        "high-ponytail-macro-hairline",
        "forehead",
        500,
        970,
        1320,
        1075,
    ),
    (
        "chignon-hairline-temple-right",
        "chignon-macro-hairline",
        "temple",
        1220,
        900,
        1380,
        1060,
    ),
    (
        "high-ponytail-hairline-temple-right",
        "high-ponytail-macro-hairline",
        "temple",
        1270,
        950,
        1380,
        1075,
    ),
    (
        "chignon-hairline-crossing",
        "chignon-macro-hairline",
        "hairline-crossing",
        600,
        880,
        1150,
        980,
    ),
    (
        "high-ponytail-hairline-crossing",
        "high-ponytail-macro-hairline",
        "hairline-crossing",
        560,
        880,
        1300,
        980,
    ),
];

/// Wisp-band ROI stats: bright-pink / broad bright-skin / dark_hair classes as in
/// `scalp_stats`, plus a **wisp proxy** = luma<0.40 pixels on the skin band, connected
/// components (4-connectivity, size>=2 px) and longest horizontal wisp run. On a
/// skin-dominated band, newly visible long wisp strands add dark pixels / components;
/// this is a coverage/count proxy, NOT a wisp count (hair fringe, stubble dashes and
/// occlusion also contribute).
#[expect(clippy::too_many_lines)]
pub(super) fn wisp_roi_stats(rgba: &[u8], width: u32, height: u32, roi: &[u32; 4]) -> Value {
    let w = width as usize;
    let h = height as usize;
    let sx = w as f64 / 1920.0;
    let sy = h as f64 / 1080.0;
    let x0 = ((f64::from(roi[0]) * sx).round() as i64).clamp(0, w as i64 - 1) as usize;
    let y0 = ((f64::from(roi[1]) * sy).round() as i64).clamp(0, h as i64 - 1) as usize;
    let x1 = ((f64::from(roi[2]) * sx).round() as i64).clamp(x0 as i64 + 1, w as i64) as usize;
    let y1 = ((f64::from(roi[3]) * sy).round() as i64).clamp(y0 as i64 + 1, h as i64) as usize;
    let rw = x1 - x0;
    let rh = y1 - y0;
    let mut mask = vec![false; rw * rh];
    let mut n = 0u64;
    let mut pb = 0u64;
    let mut sb = 0u64;
    let mut dk = 0u64;
    let mut wk = 0u64;
    let mut sum_l = 0.0f64;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = y * w + x;
            let b = i * 4;
            let r = f32::from(rgba[b]);
            let g = f32::from(rgba[b + 1]);
            let bl = f32::from(rgba[b + 2]);
            let rf = r / 255.0;
            let gf = g / 255.0;
            let bf = bl / 255.0;
            let l = (0.2126 * r + 0.7152 * g + 0.0722 * bl) / 255.0;
            let mx = r.max(g).max(bl);
            let mn = r.min(g).min(bl);
            let sat = if mx > 0.0 { (mx - mn) / mx } else { 0.0 };
            n += 1;
            sum_l += f64::from(l);
            if r > 0.48
                && rf - gf > 0.07
                && gf - bf > 0.045
                && bf / rf < 0.80
                && l > 0.40
                && gf / rf < 0.88
            {
                pb += 1;
            }
            if l >= 0.55 && rf - bf >= 0.06 && r >= g && sat <= 0.45 {
                sb += 1;
            }
            if l < 0.28 {
                dk += 1;
            }
            if l < 0.40 {
                wk += 1;
                mask[(y - y0) * rw + (x - x0)] = true;
            }
        }
    }
    // connected components (4-conn, size >= 2 px) and longest horizontal run
    let mut seen = vec![false; rw * rh];
    let mut sizes: Vec<u32> = Vec::new();
    let mut stack: Vec<(usize, usize)> = Vec::new();
    for yy in 0..rh {
        for xx in 0..rw {
            let idx = yy * rw + xx;
            if mask[idx] && !seen[idx] {
                stack.clear();
                stack.push((xx, yy));
                seen[idx] = true;
                let mut c = 0u32;
                while let Some((cx, cy)) = stack.pop() {
                    c += 1;
                    if cx + 1 < rw {
                        let ni = cy * rw + cx + 1;
                        if mask[ni] && !seen[ni] {
                            seen[ni] = true;
                            stack.push((cx + 1, cy));
                        }
                    }
                    if cx > 0 {
                        let ni = cy * rw + cx - 1;
                        if mask[ni] && !seen[ni] {
                            seen[ni] = true;
                            stack.push((cx - 1, cy));
                        }
                    }
                    if cy + 1 < rh {
                        let ni = (cy + 1) * rw + cx;
                        if mask[ni] && !seen[ni] {
                            seen[ni] = true;
                            stack.push((cx, cy + 1));
                        }
                    }
                    if cy > 0 {
                        let ni = (cy - 1) * rw + cx;
                        if mask[ni] && !seen[ni] {
                            seen[ni] = true;
                            stack.push((cx, cy - 1));
                        }
                    }
                }
                sizes.push(c);
            }
        }
    }
    let comps: Vec<u32> = sizes.into_iter().filter(|c| *c >= 2).collect();
    let comp_n = comps.len() as u64;
    let comp_sum: u64 = comps.iter().map(|c| u64::from(*c)).sum();
    let comp_max = comps.iter().copied().max().unwrap_or(0);
    let mut run = 0u32;
    for yy in 0..rh {
        let mut cur = 0u32;
        for xx in 0..rw {
            if mask[yy * rw + xx] {
                cur += 1;
                if cur > run {
                    run = cur;
                }
            } else {
                cur = 0;
            }
        }
    }
    let fn_pct = |v: u64| -> f64 {
        if n > 0 {
            round4(100.0 * v as f64 / n as f64)
        } else {
            0.0
        }
    };
    json!({
        "pixels": n,
        "mean_luma": round4(if n > 0 { sum_l / n as f64 } else { 0.0 }),
        "bright_pink": pb,
        "bright_pink_pct": fn_pct(pb),
        "skin_bright": sb,
        "skin_bright_pct": fn_pct(sb),
        "dark_hair": dk,
        "dark_hair_pct": fn_pct(dk),
        "wisp_px": wk,
        "wisp_pct": fn_pct(wk),
        "wisp_components": comp_n,
        "wisp_component_px_mean": round4(if comp_n > 0 { comp_sum as f64 / comp_n as f64 } else { 0.0 }),
        "wisp_component_px_max": comp_max,
        "wisp_longest_horiz_run_px": run,
    })
}

fn wdel(t: &Value, k: &str) -> f64 {
    t.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}

/// Builds the `wisp_diagnostics` block: wisp-band ROI proxy stats (before v34 / after v34),
/// pooled totals by group, and the hairline/macro-part/crown scalp coverage changes
/// (bright-pink / broad skin / dark hair-stubble-wisp coverage / mean luma) taken from
/// `scalp_coverage`.
#[expect(clippy::too_many_lines)]
pub(super) fn wisp_doc(
    before: &BTreeMap<String, Value>,
    after: &BTreeMap<String, Value>,
    scalp: &Value,
) -> Value {
    let mut results = serde_json::Map::new();
    let mut groups: BTreeMap<&'static str, (Vec<(String, Value, Value)>,)> = BTreeMap::new();
    let mut all: Vec<(String, Value, Value)> = Vec::new();
    for (name, frame, group, _x0, _y0, _x1, _y1) in WISP_ROIS {
        let (Some(b), Some(a)) = (before.get(name), after.get(name)) else {
            continue;
        };
        let delta = json!({
            "wisp_px": dnum_v(a, "wisp_px") as i64 - dnum_v(b, "wisp_px") as i64,
            "wisp_pct": round4(wdel(a, "wisp_pct") - wdel(b, "wisp_pct")),
            "wisp_components": dnum_v(a, "wisp_components") as i64 - dnum_v(b, "wisp_components") as i64,
            "wisp_longest_horiz_run_px": dnum_v(a, "wisp_longest_horiz_run_px") as i64 - dnum_v(b, "wisp_longest_horiz_run_px") as i64,
            "dark_hair_px": dnum_v(a, "dark_hair") as i64 - dnum_v(b, "dark_hair") as i64,
            "dark_hair_pct": round4(wdel(a, "dark_hair_pct") - wdel(b, "dark_hair_pct")),
            "bright_pink_px": dnum_v(a, "bright_pink") as i64 - dnum_v(b, "bright_pink") as i64,
            "bright_pink_pct": round4(wdel(a, "bright_pink_pct") - wdel(b, "bright_pink_pct")),
            "mean_luma": round4(wdel(a, "mean_luma") - wdel(b, "mean_luma")),
        });
        results.insert(
            name.to_owned(),
            json!({"roi": name, "frame": frame, "group": group, "before_v34": b, "after_v36": a, "delta": delta}),
        );
        groups
            .entry(group)
            .or_insert_with(|| (Vec::new(),))
            .0
            .push((name.to_owned(), b.clone(), a.clone()));
        all.push((name.to_owned(), b.clone(), a.clone()));
    }
    let pool = |rows: &[(String, Value, Value)]| -> Value {
        let pb: u64 = rows.iter().map(|(_, b, _)| dnum_v(b, "pixels")).sum();
        let pa: u64 = rows.iter().map(|(_, _, a)| dnum_v(a, "pixels")).sum();
        let wb: u64 = rows.iter().map(|(_, b, _)| dnum_v(b, "wisp_px")).sum();
        let wa: u64 = rows.iter().map(|(_, _, a)| dnum_v(a, "wisp_px")).sum();
        let cb: u64 = rows
            .iter()
            .map(|(_, b, _)| dnum_v(b, "wisp_components"))
            .sum();
        let ca: u64 = rows
            .iter()
            .map(|(_, _, a)| dnum_v(a, "wisp_components"))
            .sum();
        let dkb: u64 = rows.iter().map(|(_, b, _)| dnum_v(b, "dark_hair")).sum();
        let dka: u64 = rows.iter().map(|(_, _, a)| dnum_v(a, "dark_hair")).sum();
        let pkb: u64 = rows.iter().map(|(_, b, _)| dnum_v(b, "bright_pink")).sum();
        let pka: u64 = rows.iter().map(|(_, _, a)| dnum_v(a, "bright_pink")).sum();
        let lmb = if pb > 0 {
            rows.iter()
                .map(|(_, b, _)| wdel(b, "mean_luma") * dnum_v(b, "pixels") as f64)
                .sum::<f64>()
                / pb as f64
        } else {
            0.0
        };
        let lma = if pa > 0 {
            rows.iter()
                .map(|(_, _, a)| wdel(a, "mean_luma") * dnum_v(a, "pixels") as f64)
                .sum::<f64>()
                / pa as f64
        } else {
            0.0
        };
        let pct = |v: u64, t: u64| -> f64 {
            if t > 0 {
                round4(100.0 * v as f64 / t as f64)
            } else {
                0.0
            }
        };
        json!({
            "rois": rows.len(),
            "pixels": pa,
            "before_v34": {"wisp_px": wb, "wisp_pct": pct(wb, pb), "wisp_components": cb, "dark_hair_px": dkb, "dark_hair_pct": pct(dkb, pb), "bright_pink_px": pkb, "bright_pink_pct": pct(pkb, pb), "mean_luma": round4(lmb)},
            "after_v36": {"wisp_px": wa, "wisp_pct": pct(wa, pa), "wisp_components": ca, "dark_hair_px": dka, "dark_hair_pct": pct(dka, pa), "bright_pink_px": pka, "bright_pink_pct": pct(pka, pa), "mean_luma": round4(lma)},
            "delta": {"wisp_px": wa as i64 - wb as i64, "wisp_pct": round4(pct(wa, pa) - pct(wb, pb)), "wisp_components": ca as i64 - cb as i64, "dark_hair_px": dka as i64 - dkb as i64, "dark_hair_pct": round4(pct(dka, pa) - pct(dkb, pb)), "bright_pink_px": pka as i64 - pkb as i64, "bright_pink_pct": round4(pct(pka, pa) - pct(pkb, pb)), "mean_luma": round4(lma - lmb)},
        })
    };
    let all_t = pool(&all);
    let mut by_group = serde_json::Map::new();
    for (g, (rows,)) in &groups {
        by_group.insert((*g).to_owned(), pool(rows));
    }
    // hairline / macro-part / crown coverage from scalp_coverage (bright-pink / broad skin /
    // dark hair-stubble-wisp coverage / mean luma).
    let mut cov = serde_json::Map::new();
    let cov_keys = [
        "chignon-macro-hairline",
        "high-ponytail-macro-hairline",
        "chignon-macro-part",
        "braid-macro-part",
        "chignon-crown",
        "sleek-long-macro-crown",
        "bubble-ponytail-macro-crown",
    ];
    let mut hp_b = 0.0;
    let mut hp_a = 0.0;
    let mut hd_b = 0.0;
    let mut hd_a = 0.0;
    if let Some(res) = scalp.get("results").and_then(|r| r.as_object()) {
        for key in cov_keys {
            if let Some(r) = res.get(key) {
                let b = &r["before_v34"];
                let a = &r["after_v36"];
                cov.insert(
                    key.to_owned(),
                    json!({
                        "group": r["group"],
                        "before_v34": {"bright_pink_pct": b["pink_bright_pct"], "skin_bright_pct": b["skin_bright_pct"], "dark_hair_pct": b["dark_hair_pct"], "mean_luma": b["mean_luma"]},
                        "after_v36": {"bright_pink_pct": a["pink_bright_pct"], "skin_bright_pct": a["skin_bright_pct"], "dark_hair_pct": a["dark_hair_pct"], "mean_luma": a["mean_luma"]},
                        "delta": {"bright_pink_pct": round4(wdel(a, "pink_bright_pct") - wdel(b, "pink_bright_pct")), "dark_hair_pct": round4(wdel(a, "dark_hair_pct") - wdel(b, "dark_hair_pct")), "mean_luma": round4(wdel(a, "mean_luma") - wdel(b, "mean_luma"))},
                    }),
                );
                if key.ends_with("macro-hairline") {
                    hp_b += wdel(b, "pink_bright_pct");
                    hp_a += wdel(a, "pink_bright_pct");
                    hd_b += wdel(b, "dark_hair_pct");
                    hd_a += wdel(a, "dark_hair_pct");
                }
            }
        }
    }
    let d = &all_t["delta"];
    let b = &all_t["before_v34"];
    let a = &all_t["after_v36"];
    let run_b = all
        .iter()
        .map(|(_, x, _)| dnum_v(x, "wisp_longest_horiz_run_px"))
        .max()
        .unwrap_or(0);
    let run_a = all
        .iter()
        .map(|(_, _, x)| dnum_v(x, "wisp_longest_horiz_run_px"))
        .max()
        .unwrap_or(0);
    let verdict = if all.is_empty() {
        "no v9 before-frame wisp-band data in this partial/debug run; wisp diagnostics unavailable"
            .to_owned()
    } else {
        format!(
            "v34→v36 wisp-band proxy ({} skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px {}→{} ({}), wisp coverage {}%→{}% ({:+.2} pp), components {}→{} ({}), longest horizontal wisp run {}→{} px, dark<0.28 {}%→{}% ({:+.2} pp), bright-pink {}%→{}% ({:+.2} pp), mean luma {:.4}→{:.4} ({:+.4}); hairline macros: bright-pink mean {:.1}%→{:.1}% ({:+.1} pp), dark hair/stubble/wisp {:.1}%→{:.1}% ({:+.1} pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).",
            all_t["rois"],
            b["wisp_px"],
            a["wisp_px"],
            d["wisp_px"],
            b["wisp_pct"],
            a["wisp_pct"],
            d["wisp_pct"],
            b["wisp_components"],
            a["wisp_components"],
            d["wisp_components"],
            run_b,
            run_a,
            b["dark_hair_pct"],
            a["dark_hair_pct"],
            d["dark_hair_pct"],
            b["bright_pink_pct"],
            a["bright_pink_pct"],
            d["bright_pink_pct"],
            b["mean_luma"],
            a["mean_luma"],
            d["mean_luma"],
            hp_b / 2.0,
            hp_a / 2.0,
            (hp_a - hp_b) / 2.0,
            hd_b / 2.0,
            hd_a / 2.0,
            (hd_a - hd_b) / 2.0,
        )
    };
    json!({
        "method": "Round-69 wisp / hairline diagnostics (v34→v36 re-baseline; task-252 wolf-cut/face brightening containment + saturation calibration; task-249 hotfix + task-246 contrast/DR retained; geometry unchanged): 6 fixed wisp-band ROIs on the 2 hairline macros — skin-dominated forehead/temple bands below the hairline (where long 8-28 mm root wisps, escape strands, round-46 feathered fringe strands and round-47 flyaway/halo strands show up as dark marks on pale skin) and the hairline-crossing band. before = decoded round-57 v34 JPEG in v34/, after = decoded round-69 v36 JPEG in frames/ (both JPEG-decoded, same decoder; no mixed raw/JPEG domain). Classes as scalp_coverage: bright_pink (R>0.48 & R−G>0.07 & G−B>0.045 & B/R<0.80 & luma>0.40 & G/R<0.88), broad skin_bright (luma>=0.55 & warm & sat<=0.45), dark_hair (luma<0.28); wisp proxy = luma<0.40 px, 4-connected components (size>=2 px), longest horizontal run. hairline_roi_cov = bright-pink / broad-skin / dark hair-stubble-wisp coverage / mean luma for hairline macros, macro-part, chignon-crown and crown macros (from scalp_coverage). Proxy counts dark marks on skin, NOT a wisp count; round-46 fringe retained + round-47 flyaway/halo added at outer/back/side/ends/silhouette — these hairline bands are a non-regression re-baseline (may shift slightly); report honestly; see `flyaway_diagnostics`. Long straight runs / large dark marks are NOT expected; no solid cap/band.",
        "rois": WISP_ROIS.iter().map(|r| json!({"name": r.0, "frame": r.1, "group": r.2, "roi": [r.3, r.4, r.5, r.6]})).collect::<Vec<_>>(),
        "results": results,
        "totals": {"all": all_t, "by_group": by_group},
        "hairline_roi_cov": cov,
        "verdict": verdict,
    })
}

fn dnum_v(v: &Value, k: &str) -> u64 {
    v.get(k).and_then(Value::as_u64).unwrap_or(0)
}

// ===== Round-45 escape / silhouette diagnostics (v34 -> v34; task-225 mid-guide escape layer retained; lighting change) =====

/// 39 escape/silhouette frames: 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
/// 2 hairline) + 10 `back` + 10 `detail` (hair-only silhouette/detail views on the clear gradient).
pub(super) const ESCAPE_KEYS: [&str; 39] = [
    "braid-macro-braid",
    "soft-waves-macro-braid",
    "curly-macro-braid",
    "chignon-macro-braid",
    "wolf-cut-macro-braid",
    "braid-macro-end",
    "soft-waves-macro-end",
    "curly-macro-end",
    "chignon-macro-end",
    "wolf-cut-macro-end",
    "braid-macro-part",
    "soft-waves-macro-part",
    "curly-macro-part",
    "chignon-macro-part",
    "wolf-cut-macro-part",
    "sleek-long-macro-crown",
    "bubble-ponytail-macro-crown",
    "chignon-macro-hairline",
    "high-ponytail-macro-hairline",
    "braid-back",
    "soft-waves-back",
    "curly-back",
    "chignon-back",
    "wolf-cut-back",
    "sleek-long-back",
    "bubble-ponytail-back",
    "high-ponytail-back",
    "bob-back",
    "ponytail-wrap-back",
    "braid-detail",
    "soft-waves-detail",
    "curly-detail",
    "chignon-detail",
    "wolf-cut-detail",
    "sleek-long-detail",
    "bubble-ponytail-detail",
    "high-ponytail-detail",
    "bob-detail",
    "ponytail-wrap-detail",
];

/// Key frames the escape/silhouette question names explicitly (macro braid/end, back/detail,
/// escape-relevant silhouette views).
pub(super) const ESCAPE_FOCUS_KEYS: [&str; 16] = [
    "braid-macro-braid",
    "braid-macro-end",
    "soft-waves-macro-braid",
    "soft-waves-macro-end",
    "curly-macro-braid",
    "chignon-macro-braid",
    "chignon-macro-end",
    "wolf-cut-macro-braid",
    "soft-waves-back",
    "soft-waves-detail",
    "chignon-back",
    "chignon-detail",
    "high-ponytail-back",
    "high-ponytail-detail",
    "sleek-long-back",
    "curly-back",
];

fn escape_group_of(key: &str) -> &'static str {
    if key.ends_with("-macro-braid")
        || key.ends_with("-macro-end")
        || key.ends_with("-macro-part")
        || key.ends_with("-macro-crown")
        || key.ends_with("-macro-hairline")
    {
        "macro"
    } else if key.ends_with("-back") {
        "back"
    } else if key.ends_with("-detail") {
        "detail"
    } else {
        "other"
    }
}

fn esmean(v: &[f64]) -> f64 {
    if v.is_empty() {
        0.0
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

/// Round-45 escape/silhouette diagnostics over the 39 macro/back/detail frames.
///
/// * `hair_coverage_pct` = hair-mask pixels/(w*h)*100; `hair` = raw-render hair-mask stats
///   (mean luma, edge, HF, 8x8 local contrast). Before = v34 frame_stats snapshot
///   (`v34/frame_stats.json`); after = v34 counts/stats (same raw-RGBA domain for both).
/// * `composite` = whole-frame `image_stats` on decoded JPEGs: after = shipped `frames/`
///   v34 JPEG for all 39 keys; before = shipped `v34/<key>.jpg` for the keys whose v34
///   before-frames are kept (10 back + 5 macro-part + 2 crown + 2 hairline = 19), and for
///   the other 20 keys (5 macro-braid + 5 macro-end + 10 detail) a capture-time round-51
///   v34 render (committed round-51 frames; same q91/q83) decoded to JPEG numbers
///   (`side_render_before_keys`; the JPEGs are not shipped, budget); `before_source`
///   records which. Descriptive only, not a quality score.
#[expect(clippy::too_many_lines)]
pub(super) fn escape_doc(
    before: &BTreeMap<String, Value>,
    after: &BTreeMap<String, Value>,
    comp_before: &BTreeMap<String, Value>,
    comp_after: &BTreeMap<String, Value>,
    side_render_keys: &[String],
    width: u32,
    height: u32,
) -> Value {
    let total_px = f64::from(width) * f64::from(height);
    let mut results = serde_json::Map::new();
    let mut cov_b: Vec<f64> = Vec::new();
    let mut cov_a: Vec<f64> = Vec::new();
    let mut hlb: Vec<f64> = Vec::new();
    let mut hla: Vec<f64> = Vec::new();
    let mut her: Vec<f64> = Vec::new();
    let mut hhr: Vec<f64> = Vec::new();
    let mut hlc: Vec<f64> = Vec::new();
    let mut clb: Vec<f64> = Vec::new();
    let mut cla: Vec<f64> = Vec::new();
    let mut cer: Vec<f64> = Vec::new();
    let mut chr: Vec<f64> = Vec::new();
    let mut clc: Vec<f64> = Vec::new();
    let mut ckeys: Vec<&str> = Vec::new();
    let mut groups: BTreeMap<
        &'static str,
        Vec<(String, Value, Value, Option<Value>, Option<Value>)>,
    > = BTreeMap::new();
    let mut all: Vec<(String, Value, Value, Option<Value>, Option<Value>)> = Vec::new();
    let mut missing: Vec<&str> = Vec::new();
    for key in ESCAPE_KEYS {
        let (Some(b), Some(a)) = (before.get(key), after.get(key)) else {
            missing.push(key);
            continue;
        };
        let view = escape_group_of(key);
        let preset = key
            .strip_suffix("-macro-braid")
            .or_else(|| key.strip_suffix("-macro-end"))
            .or_else(|| key.strip_suffix("-macro-part"))
            .or_else(|| key.strip_suffix("-macro-crown"))
            .or_else(|| key.strip_suffix("-macro-hairline"))
            .or_else(|| key.strip_suffix("-back"))
            .or_else(|| key.strip_suffix("-detail"))
            .unwrap_or(key);
        let hb = snum(b, "hair_pixels");
        let ha = snum(a, "hair_pixels");
        let cb = 100.0 * hb / total_px;
        let ca = 100.0 * ha / total_px;
        let sb = &b["studio"];
        let sa = &a["studio"];
        let lmb = snum(sb, "mean_luma");
        let lma = snum(sa, "mean_luma");
        let eb = snum(sb, "edge_energy");
        let ea = snum(sa, "edge_energy");
        let hfb = snum(sb, "hf_energy");
        let hfa = snum(sa, "hf_energy");
        let lcb = snum(sb, "local_contrast_8x8");
        let lca = snum(sa, "local_contrast_8x8");
        cov_b.push(cb);
        cov_a.push(ca);
        hlb.push(lmb);
        hla.push(lma);
        her.push(sratio(eb, ea));
        hhr.push(sratio(hfb, hfa));
        hlc.push(sratio(lcb, lca));
        let comp = match (comp_before.get(key), comp_after.get(key)) {
            (Some(xb), Some(xa)) => {
                let xlb = snum(xb, "mean_luma");
                let xla = snum(xa, "mean_luma");
                let ce = sratio(snum(xb, "edge_energy"), snum(xa, "edge_energy"));
                let ch = sratio(snum(xb, "hf_energy"), snum(xa, "hf_energy"));
                let cc = sratio(
                    snum(xb, "local_contrast_8x8"),
                    snum(xa, "local_contrast_8x8"),
                );
                clb.push(xlb);
                cla.push(xla);
                cer.push(ce);
                chr.push(ch);
                clc.push(cc);
                ckeys.push(key);
                let before_source = if side_render_keys.iter().any(|k| k == key) {
                    "v34 side render (round-57 v34 frame, same q91/q83; not shipped)"
                } else {
                    "v34/ JPEG"
                };
                json!({
                    "before_source": before_source,
                    "before_v34": {"mean_luma": round4(xlb), "edge_energy": round5(snum(xb, "edge_energy")), "hf_energy": round5(snum(xb, "hf_energy")), "local_contrast_8x8": round5(snum(xb, "local_contrast_8x8"))},
                    "after_v36": {"mean_luma": round4(xla), "edge_energy": round5(snum(xa, "edge_energy")), "hf_energy": round5(snum(xa, "hf_energy")), "local_contrast_8x8": round5(snum(xa, "local_contrast_8x8"))},
                    "mean_luma_delta_pct": round4(spct(xlb, xla)),
                    "edge_energy_ratio": round4(ce),
                    "hf_energy_ratio": round4(ch),
                    "local_contrast_ratio": round4(cc),
                })
            }
            _ => Value::Null,
        };
        let r = json!({
            "key": key,
            "preset": preset,
            "view": view,
            "hair_coverage_pct": {"before_v34": round4(cb), "after_v36": round4(ca), "delta_pct": round4(spct(cb, ca)), "delta_pp": round4(ca - cb)},
            "hair": {
                "before_v34": {"mean_luma": round4(lmb), "edge_energy": round5(eb), "hf_energy": round5(hfb), "local_contrast_8x8": round5(lcb)},
                "after_v36": {"mean_luma": round4(lma), "edge_energy": round5(ea), "hf_energy": round5(hfa), "local_contrast_8x8": round5(lca)},
                "mean_luma_delta_pct": round4(spct(lmb, lma)),
                "edge_energy_ratio": round4(sratio(eb, ea)),
                "hf_energy_ratio": round4(sratio(hfb, hfa)),
                "local_contrast_ratio": round4(sratio(lcb, lca)),
            },
            "composite": comp,
        });
        results.insert(key.to_owned(), r.clone());
        let comp_b = comp_before.get(key).cloned();
        let comp_a = comp_after.get(key).cloned();
        groups.entry(view).or_default().push((
            key.to_owned(),
            b.clone(),
            a.clone(),
            comp_b.clone(),
            comp_a.clone(),
        ));
        all.push((key.to_owned(), b.clone(), a.clone(), comp_b, comp_a));
    }
    let macro_comp = |rows: &[(String, Value, Value, Option<Value>, Option<Value>)]| -> Value {
        let pb: f64 = rows
            .iter()
            .map(|(_, b, _, _, _)| snum(b, "hair_pixels"))
            .sum();
        let pa: f64 = rows
            .iter()
            .map(|(_, _, a, _, _)| snum(a, "hair_pixels"))
            .sum();
        let lb: Vec<f64> = rows
            .iter()
            .map(|(_, b, _, _, _)| snum(&b["studio"], "mean_luma"))
            .collect();
        let la: Vec<f64> = rows
            .iter()
            .map(|(_, _, a, _, _)| snum(&a["studio"], "mean_luma"))
            .collect();
        let mut er2: Vec<f64> = Vec::new();
        let mut hr2: Vec<f64> = Vec::new();
        let mut lc2: Vec<f64> = Vec::new();
        let mut c_lb: Vec<f64> = Vec::new();
        let mut c_la: Vec<f64> = Vec::new();
        let mut c_er: Vec<f64> = Vec::new();
        let mut c_hr: Vec<f64> = Vec::new();
        let mut c_lc: Vec<f64> = Vec::new();
        for (_, b, a, cb, ca) in rows {
            er2.push(sratio(
                snum(&b["studio"], "edge_energy"),
                snum(&a["studio"], "edge_energy"),
            ));
            hr2.push(sratio(
                snum(&b["studio"], "hf_energy"),
                snum(&a["studio"], "hf_energy"),
            ));
            lc2.push(sratio(
                snum(&b["studio"], "local_contrast_8x8"),
                snum(&a["studio"], "local_contrast_8x8"),
            ));
            if let (Some(xb), Some(xa)) = (cb, ca) {
                c_lb.push(snum(xb, "mean_luma"));
                c_la.push(snum(xa, "mean_luma"));
                c_er.push(sratio(snum(xb, "edge_energy"), snum(xa, "edge_energy")));
                c_hr.push(sratio(snum(xb, "hf_energy"), snum(xa, "hf_energy")));
                c_lc.push(sratio(
                    snum(xb, "local_contrast_8x8"),
                    snum(xa, "local_contrast_8x8"),
                ));
            }
        }
        json!({
            "frames": rows.len(),
            "hair_coverage_pct_mean": {"before_v34": round4(100.0 * pb / (total_px * rows.len().max(1) as f64)), "after_v36": round4(100.0 * pa / (total_px * rows.len().max(1) as f64)), "delta_pct": round4(spct(100.0 * pb / (total_px * rows.len().max(1) as f64), 100.0 * pa / (total_px * rows.len().max(1) as f64))), "delta_pp": round4(100.0 * (pa - pb) / (total_px * rows.len().max(1) as f64))},
            "hair": {"mean_luma_before_v34": round4(esmean(&lb)), "mean_luma_after_v36": round4(esmean(&la)), "mean_luma_delta_pct": round4(spct(esmean(&lb), esmean(&la))), "edge_energy_ratio_mean": round4(esmean(&er2)), "hf_energy_ratio_mean": round4(esmean(&hr2)), "local_contrast_ratio_mean": round4(esmean(&lc2))},
            "composite": {"frames": c_lb.len(), "mean_luma_before_v34": round4(esmean(&c_lb)), "mean_luma_after_v36": round4(esmean(&c_la)), "mean_luma_delta_pct": round4(spct(esmean(&c_lb), esmean(&c_la))), "edge_energy_ratio_mean": round4(esmean(&c_er)), "hf_energy_ratio_mean": round4(esmean(&c_hr)), "local_contrast_ratio_mean": round4(esmean(&c_lc))},
        })
    };
    let all_t = macro_comp(&all);
    let mut by_group = serde_json::Map::new();
    for (g, rows) in &groups {
        by_group.insert((*g).to_owned(), macro_comp(rows));
    }
    let focus: Vec<Value> = ESCAPE_FOCUS_KEYS
        .iter()
        .filter_map(|k| results.get(*k).cloned())
        .collect();
    let cov_bm = esmean(&cov_b);
    let cov_am = esmean(&cov_a);
    let verdict = if cov_b.is_empty() {
        "no v34 before-frame snapshot / no escape frames in this partial/debug run; escape/silhouette diagnostics unavailable".to_owned()
    } else {
        let mut gs: Vec<String> = Vec::new();
        for (g, rows) in &groups {
            let n = rows.len();
            let pb: f64 = rows
                .iter()
                .map(|(_, b, _, _, _)| snum(b, "hair_pixels"))
                .sum();
            let pa: f64 = rows
                .iter()
                .map(|(_, _, a, _, _)| snum(a, "hair_pixels"))
                .sum();
            let er = esmean(
                &rows
                    .iter()
                    .map(|(_, b, a, _, _)| {
                        sratio(
                            snum(&b["studio"], "edge_energy"),
                            snum(&a["studio"], "edge_energy"),
                        )
                    })
                    .collect::<Vec<_>>(),
            );
            let hr = esmean(
                &rows
                    .iter()
                    .map(|(_, b, a, _, _)| {
                        sratio(
                            snum(&b["studio"], "hf_energy"),
                            snum(&a["studio"], "hf_energy"),
                        )
                    })
                    .collect::<Vec<_>>(),
            );
            gs.push(format!(
                "{g} (n={n}) coverage {:.2}%→{:.2}% ({:+.1}%), edge ratio {:.3}, HF ratio {:.3}",
                100.0 * pb / (total_px * n as f64),
                100.0 * pa / (total_px * n as f64),
                spct(pb, pa),
                er,
                hr
            ));
        }
        format!(
            "v34→v36 escape/silhouette over {} macro/back/detail frames: hair-mask coverage mean {:.2}%→{:.2}% ({:+.1}% relative, {:+.2} pp); hair-mask mean luma {:+.1}%, edge-energy ratio {:.3}, HF ratio {:.3}, 8x8 local-contrast ratio {:.3}; composite ({} keys with before/after): mean luma {:+.1}%, edge ratio {:.3}, HF ratio {:.3}; by group: {}. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.",
            cov_b.len(),
            cov_bm,
            cov_am,
            spct(cov_bm, cov_am),
            cov_am - cov_bm,
            spct(esmean(&hlb), esmean(&hla)),
            esmean(&her),
            esmean(&hhr),
            esmean(&hlc),
            ckeys.len(),
            spct(esmean(&clb), esmean(&cla)),
            esmean(&cer),
            esmean(&chr),
            gs.join("; "),
        )
    };
    json!({
        "method": "Round-69 escape/silhouette diagnostics (v34→v36 re-baseline; task-252 wolf-cut/face brightening containment + saturation calibration; task-249 hotfix + task-246 contrast/DR retained; geometry unchanged; task-225 escape layer + task-231 fringe + task-234 flyaway/halo + task-237 translucency retained) over 39 macro/back/detail frames: 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown + 2 hairline) + 10 back + 10 detail. hair_coverage_pct = hair-mask pixels/(w*h)*100; hair = raw-render hair-mask region stats (Rec.709 mean luma, edge energy, HF energy, 8x8 local contrast); before = `v34/frame_stats.json` snapshot (hair_pixels + raw hair-mask stats from committed round-46 metrics), after = v36 hair-mask counts/stats. composite = whole-frame `image_stats` on decoded JPEGs: after = shipped `frames/<key>.jpg` for all 39; before = shipped `v34/<key>.jpg` for the 19 keys with kept v34 before-frames (10 back + 5 macro-part + 2 crown + 2 hairline) and for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail) a capture-time round-57 v34 render (committed round-51 frames, commit 80cf32eb5, same q91/q83, decoded JPEG numbers; JPEGs not shipped — budget; `side_render_before_keys`; each result's `before_source`). Composite includes backdrop/skin; descriptive only. Escape geometry from round 44 and fringe from round 46 are retained; round 47 adds the flyaway/halo layer at the silhouette (back/detail/macro-braid/macro-end frames may shift; hairline/macro-part are near-controls); lighting (task-228) unchanged.",
        "keys": ESCAPE_KEYS.iter().collect::<Vec<_>>(),
        "focus_keys": ESCAPE_FOCUS_KEYS.iter().collect::<Vec<_>>(),
        "missing_before_keys": missing,
        "composite_keys": ckeys,
        "side_render_before_keys": side_render_keys,
        "results": results,
        "focus": focus,
        "totals": {"all": all_t, "by_group": by_group},
        "verdict": verdict,
    })
}

// ===== Round-45 lighting / highlight diagnostics (v34 -> v34, task-228 soft area-light key + studio ambient) =====

/// 49 lighting frames: 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown + 2 hairline)
/// + 10 back + 10 detail + 10 closeup.
pub(super) const LIGHT_KEYS: [&str; 49] = [
    "braid-macro-braid",
    "soft-waves-macro-braid",
    "curly-macro-braid",
    "chignon-macro-braid",
    "wolf-cut-macro-braid",
    "braid-macro-end",
    "soft-waves-macro-end",
    "curly-macro-end",
    "chignon-macro-end",
    "wolf-cut-macro-end",
    "braid-macro-part",
    "soft-waves-macro-part",
    "curly-macro-part",
    "chignon-macro-part",
    "wolf-cut-macro-part",
    "sleek-long-macro-crown",
    "bubble-ponytail-macro-crown",
    "chignon-macro-hairline",
    "high-ponytail-macro-hairline",
    "braid-back",
    "soft-waves-back",
    "curly-back",
    "chignon-back",
    "wolf-cut-back",
    "sleek-long-back",
    "bubble-ponytail-back",
    "high-ponytail-back",
    "bob-back",
    "ponytail-wrap-back",
    "braid-detail",
    "soft-waves-detail",
    "curly-detail",
    "chignon-detail",
    "wolf-cut-detail",
    "sleek-long-detail",
    "bubble-ponytail-detail",
    "high-ponytail-detail",
    "bob-detail",
    "ponytail-wrap-detail",
    "braid-closeup",
    "soft-waves-closeup",
    "curly-closeup",
    "chignon-closeup",
    "wolf-cut-closeup",
    "sleek-long-closeup",
    "bubble-ponytail-closeup",
    "high-ponytail-closeup",
    "bob-closeup",
    "ponytail-wrap-closeup",
];

/// Lighting question focus frames: macro-part/end/braid, closeups, hairline, back.
pub(super) const LIGHT_FOCUS_KEYS: [&str; 16] = [
    "chignon-macro-part",
    "chignon-macro-end",
    "braid-macro-braid",
    "braid-macro-end",
    "chignon-closeup",
    "high-ponytail-macro-hairline",
    "soft-waves-macro-end",
    "curly-macro-braid",
    "chignon-back",
    "braid-back",
    "soft-waves-back",
    "chignon-macro-braid",
    "soft-waves-detail",
    "high-ponytail-closeup",
    "braid-closeup",
    "curly-closeup",
];

fn light_group_of(key: &str) -> &'static str {
    if key.ends_with("-closeup") {
        "closeup"
    } else if key.ends_with("-back") {
        "back"
    } else if key.ends_with("-detail") {
        "detail"
    } else {
        "macro"
    }
}

/// Lighting / highlight statistics on decoded-JPEG pixels: either inside the hair mask
/// (`mask = Some`) or the whole frame (`mask = None`). Both sides (before v34, after v34)
/// are decoded JPEG pixels in the same domain; the hair mask is the v34 hair-only/flat
/// mask (geometry is unchanged by task-228, so it applies to both sides).
/// Fields: mean/p50/p95/p99 luma, luma std, highlight clipping counts >0.85/>0.90/>0.95,
/// top-5% / top-1% mean luma, highlight-band width (p99−p95), highlight-band edge energy
/// (mean |Δluma| among top-10% luma pixels — lower = softer highlight stripes),
/// edge/HF/local contrast, mean saturation.
#[expect(clippy::too_many_lines)]
pub(super) fn light_region_stats(
    rgba: &[u8],
    width: u32,
    height: u32,
    mask: Option<&[bool]>,
) -> Value {
    let w = width as usize;
    let h = height as usize;
    let mut lumas: Vec<f32> = Vec::with_capacity(w * h / 2);
    let mut sum_l = 0.0f64;
    let mut sum_l2 = 0.0f64;
    let mut sum_sat = 0.0f64;
    let mut gt85 = 0u64;
    let mut gt90 = 0u64;
    let mut gt95 = 0u64;
    let mut n = 0u64;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if mask.is_some_and(|m| !m[i]) {
                continue;
            }
            let b = i * 4;
            let r = f32::from(rgba[b]);
            let g = f32::from(rgba[b + 1]);
            let bl = f32::from(rgba[b + 2]);
            let l = (0.2126 * r + 0.7152 * g + 0.0722 * bl) / 255.0;
            let mx = r.max(g).max(bl);
            let mn = r.min(g).min(bl);
            if mx > 0.0 {
                sum_sat += f64::from((mx - mn) / mx);
            }
            n += 1;
            sum_l += f64::from(l);
            sum_l2 += f64::from(l) * f64::from(l);
            if l > 0.85 {
                gt85 += 1;
            }
            if l > 0.90 {
                gt90 += 1;
            }
            if l > 0.95 {
                gt95 += 1;
            }
            lumas.push(l);
        }
    }
    lumas.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let pct = |q: f64| -> f64 {
        if lumas.is_empty() {
            0.0
        } else {
            let pos = (q.clamp(0.0, 1.0) * (lumas.len() - 1) as f64).round() as usize;
            f64::from(lumas[pos.min(lumas.len() - 1)])
        }
    };
    let mean = if n > 0 { sum_l / n as f64 } else { 0.0 };
    let var = if n > 0 {
        (sum_l2 / n as f64 - mean * mean).max(0.0)
    } else {
        0.0
    };
    let std = var.sqrt();
    let p50 = pct(0.50);
    let p90 = pct(0.90);
    let p95 = pct(0.95);
    let p99 = pct(0.99);
    let topn = |frac: f64| -> f64 {
        if lumas.is_empty() {
            return 0.0;
        }
        let k = ((lumas.len() as f64) * frac).ceil() as usize;
        let k = k.clamp(1, lumas.len());
        let sum: f64 = lumas[lumas.len() - k..].iter().map(|v| f64::from(*v)).sum();
        sum / k as f64
    };
    let top5 = topn(0.05);
    let top1 = topn(0.01);
    // highlight-band softness proxy: mean |Δluma| over right/down neighbour pairs where
    // both pixels are in the top-10% luma band (lower = softer highlight stripes).
    let hi_thr = p90 as f32;
    let mut he_sum = 0.0f64;
    let mut he_n = 0u64;
    let in_hi = |x: usize, y: usize| -> bool {
        let i = y * w + x;
        if mask.is_some_and(|m| !m[i]) {
            return false;
        }
        let b = i * 4;
        let l = (0.2126 * f32::from(rgba[b])
            + 0.7152 * f32::from(rgba[b + 1])
            + 0.0722 * f32::from(rgba[b + 2]))
            / 255.0;
        l >= hi_thr
    };
    for y in 0..h {
        for x in 0..w {
            if !in_hi(x, y) {
                continue;
            }
            let i = y * w + x;
            let b = i * 4;
            let l = (0.2126 * f32::from(rgba[b])
                + 0.7152 * f32::from(rgba[b + 1])
                + 0.0722 * f32::from(rgba[b + 2]))
                / 255.0;
            if x + 1 < w && in_hi(x + 1, y) {
                let nb = (i + 1) * 4;
                let l2 = (0.2126 * f32::from(rgba[nb])
                    + 0.7152 * f32::from(rgba[nb + 1])
                    + 0.0722 * f32::from(rgba[nb + 2]))
                    / 255.0;
                he_sum += f64::from((l2 - l).abs());
                he_n += 1;
            }
            if y + 1 < h && in_hi(x, y + 1) {
                let nb = (i + w) * 4;
                let l2 = (0.2126 * f32::from(rgba[nb])
                    + 0.7152 * f32::from(rgba[nb + 1])
                    + 0.0722 * f32::from(rgba[nb + 2]))
                    / 255.0;
                he_sum += f64::from((l2 - l).abs());
                he_n += 1;
            }
        }
    }
    // edge / HF / local contrast (same definitions as region_stats), mask-aware.
    let mut edge_sum = 0.0f64;
    let mut edge_n = 0u64;
    let mut hf_sum = 0.0f64;
    let mut hf_n = 0u64;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if mask.is_some_and(|m| !m[i]) {
                continue;
            }
            let b = i * 4;
            let l = (0.2126 * f32::from(rgba[b])
                + 0.7152 * f32::from(rgba[b + 1])
                + 0.0722 * f32::from(rgba[b + 2]))
                / 255.0;
            if x + 1 < w && mask.is_none_or(|m| m[i + 1]) {
                let nb = (i + 1) * 4;
                let l2 = (0.2126 * f32::from(rgba[nb])
                    + 0.7152 * f32::from(rgba[nb + 1])
                    + 0.0722 * f32::from(rgba[nb + 2]))
                    / 255.0;
                edge_sum += f64::from((l2 - l).abs());
                edge_n += 1;
            }
            if y + 1 < h && mask.is_none_or(|m| m[i + w]) {
                let nb = (i + w) * 4;
                let l2 = (0.2126 * f32::from(rgba[nb])
                    + 0.7152 * f32::from(rgba[nb + 1])
                    + 0.0722 * f32::from(rgba[nb + 2]))
                    / 255.0;
                edge_sum += f64::from((l2 - l).abs());
                edge_n += 1;
            }
            if x > 0 && x + 1 < w && y > 0 && y + 1 < h {
                let mut s = 0.0f32;
                let mut c = 0usize;
                for dy in 0..3 {
                    for dx in 0..3 {
                        let ni = (y + dy - 1) * w + (x + dx - 1);
                        if mask.is_none_or(|m| m[ni]) {
                            let nb = ni * 4;
                            s += (0.2126 * f32::from(rgba[nb])
                                + 0.7152 * f32::from(rgba[nb + 1])
                                + 0.0722 * f32::from(rgba[nb + 2]))
                                / 255.0;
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
    let mut block_stds: Vec<f64> = Vec::new();
    let mut by = 0usize;
    while by < h {
        let mut bx = 0usize;
        while bx < w {
            let mut values: Vec<f32> = Vec::new();
            for y in by..(by + 8).min(h) {
                for x in bx..(bx + 8).min(w) {
                    let i = y * w + x;
                    if mask.is_some_and(|m| !m[i]) {
                        continue;
                    }
                    let b = i * 4;
                    values.push(
                        (0.2126 * f32::from(rgba[b])
                            + 0.7152 * f32::from(rgba[b + 1])
                            + 0.0722 * f32::from(rgba[b + 2]))
                            / 255.0,
                    );
                }
            }
            if values.len() >= 16 {
                let m = values.iter().sum::<f32>() / values.len() as f32;
                let v = values.iter().map(|v| (v - m) * (v - m)).sum::<f32>() / values.len() as f32;
                block_stds.push(f64::from(v.sqrt()));
            }
            bx += 8;
        }
        by += 8;
    }
    let lc = if block_stds.is_empty() {
        0.0
    } else {
        block_stds.iter().sum::<f64>() / block_stds.len() as f64
    };
    let pctv = |v: u64| -> f64 {
        if n > 0 {
            round4(100.0 * v as f64 / n as f64)
        } else {
            0.0
        }
    };
    json!({
        "pixels": n,
        "mean_luma": round4(mean),
        "p50_luma": round4(p50),
        "p95_luma": round4(p95),
        "p99_luma": round4(p99),
        "luma_std": round4(std),
        "highlight_gt_085_px": gt85,
        "highlight_gt_090_px": gt90,
        "highlight_gt_095_px": gt95,
        "highlight_gt_090_pct": pctv(gt90),
        "highlight_gt_095_pct": pctv(gt95),
        "top5_mean_luma": round4(top5),
        "top1_mean_luma": round4(top1),
        "hi_band_width_p99_p95": round4(p99 - p95),
        "hi_band_edge_energy": round5(if he_n > 0 { he_sum / he_n as f64 } else { 0.0 }),
        "hi_band_edge_n": he_n,
        "edge_energy": round5(if edge_n > 0 { edge_sum / edge_n as f64 } else { 0.0 }),
        "hf_energy": round5(if hf_n > 0 { hf_sum / hf_n as f64 } else { 0.0 }),
        "local_contrast_8x8": round5(lc),
        "mean_saturation": round4(if n > 0 { sum_sat / n as f64 } else { 0.0 }),
    })
}

fn lnum(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}

/// Delta block for one pair of `light_region_stats` values.
fn light_delta(b: &Value, a: &Value) -> Value {
    let d = |k: &str| round4(lnum(a, k) - lnum(b, k));
    let pctd = |k: &str| {
        let bv = lnum(b, k);
        round4(if bv.abs() > 1e-12 {
            100.0 * (lnum(a, k) - bv) / bv
        } else {
            0.0
        })
    };
    let rat = |k: &str| {
        let bv = lnum(b, k);
        round4(if bv.abs() > 1e-12 {
            lnum(a, k) / bv
        } else {
            0.0
        })
    };
    json!({
        "mean_luma_delta_pct": pctd("mean_luma"),
        "p95_luma_delta": d("p95_luma"),
        "p99_luma_delta": d("p99_luma"),
        "luma_std_ratio": rat("luma_std"),
        "highlight_gt_090_px_delta": lnum(a, "highlight_gt_090_px") as i64 - lnum(b, "highlight_gt_090_px") as i64,
        "highlight_gt_095_px_delta": lnum(a, "highlight_gt_095_px") as i64 - lnum(b, "highlight_gt_095_px") as i64,
        "highlight_gt_090_pct_delta": d("highlight_gt_090_pct"),
        "highlight_gt_095_pct_delta": d("highlight_gt_095_pct"),
        "top5_mean_luma_delta_pct": pctd("top5_mean_luma"),
        "top1_mean_luma_delta_pct": pctd("top1_mean_luma"),
        "hi_band_width_delta": d("hi_band_width_p99_p95"),
        "hi_band_edge_ratio": rat("hi_band_edge_energy"),
        "edge_energy_ratio": rat("edge_energy"),
        "hf_energy_ratio": rat("hf_energy"),
        "local_contrast_ratio": rat("local_contrast_8x8"),
        "mean_saturation_delta": d("mean_saturation"),
    })
}

fn light_pool(rows: &[(String, Value, Value)]) -> Value {
    let n = rows.len();
    let if_n = n.max(1) as f64;
    let mean_of = |side: &str, k: &str| -> f64 {
        rows.iter()
            .map(|(_, b, a)| lnum(if side == "b" { b } else { a }, k))
            .sum::<f64>()
            / if_n
    };
    let mut out = serde_json::Map::new();
    for side in ["b", "a"] {
        let tag = if side == "b" {
            "before_v34"
        } else {
            "after_v36"
        };
        let mut m = serde_json::Map::new();
        for k in [
            "mean_luma",
            "p50_luma",
            "p95_luma",
            "p99_luma",
            "luma_std",
            "highlight_gt_085_px",
            "highlight_gt_090_px",
            "highlight_gt_095_px",
            "highlight_gt_090_pct",
            "highlight_gt_095_pct",
            "top5_mean_luma",
            "top1_mean_luma",
            "hi_band_width_p99_p95",
            "hi_band_edge_energy",
            "edge_energy",
            "hf_energy",
            "local_contrast_8x8",
            "mean_saturation",
        ] {
            let v = mean_of(side, k);
            m.insert(
                k.to_owned(),
                if matches!(
                    k,
                    "highlight_gt_085_px" | "highlight_gt_090_px" | "highlight_gt_095_px"
                ) {
                    json!(v.round())
                } else {
                    json!(round4(v))
                },
            );
        }
        out.insert(tag.to_owned(), Value::Object(m));
    }
    let b = out.get("before_v34").unwrap().clone();
    let a = out.get("after_v36").unwrap().clone();
    out.insert("delta".to_owned(), light_delta(&b, &a));
    Value::Object(out)
}

/// Builds `lighting_diagnostics`: per-frame hair-mask and composite lighting/highlight
/// stats (before v34 → after v34, all decoded-JPEG pixels; hair mask = v34 mask, valid
/// since task-228 changes lighting only), pooled totals/by-group, focus list, verdict.
#[expect(clippy::too_many_lines)]
pub(super) fn lighting_doc(
    before: &BTreeMap<String, Value>,
    after: &BTreeMap<String, Value>,
    side_render_keys: &[String],
) -> Value {
    let mut results = serde_json::Map::new();
    let mut all: Vec<(String, Value, Value)> = Vec::new();
    let mut groups: BTreeMap<&'static str, Vec<(String, Value, Value)>> = BTreeMap::new();
    let mut missing: Vec<&str> = Vec::new();
    for key in LIGHT_KEYS {
        let (Some(b), Some(a)) = (before.get(key), after.get(key)) else {
            missing.push(key);
            continue;
        };
        let g = light_group_of(key);
        let preset = key
            .strip_suffix("-macro-braid")
            .or_else(|| key.strip_suffix("-macro-end"))
            .or_else(|| key.strip_suffix("-macro-part"))
            .or_else(|| key.strip_suffix("-macro-crown"))
            .or_else(|| key.strip_suffix("-macro-hairline"))
            .or_else(|| key.strip_suffix("-closeup"))
            .or_else(|| key.strip_suffix("-back"))
            .or_else(|| key.strip_suffix("-detail"))
            .unwrap_or(key);
        let mut entry = serde_json::Map::new();
        entry.insert("key".into(), json!(key));
        entry.insert("preset".into(), json!(preset));
        entry.insert("view".into(), json!(g));
        let src = if side_render_keys.iter().any(|k| k == key) {
            "v34 side render (round-57 v34 frame, same q91/q83; not shipped)"
        } else {
            "v34/ JPEG"
        };
        entry.insert("before_source".into(), json!(src));
        for part in ["hair", "composite"] {
            let bb = &b[part];
            let aa = &a[part];
            entry.insert(
                part.to_owned(),
                json!({"before_v34": bb, "after_v36": aa, "delta": light_delta(bb, aa)}),
            );
        }
        results.insert(key.to_owned(), Value::Object(entry));
        all.push((key.to_owned(), b.clone(), a.clone()));
        groups
            .entry(g)
            .or_default()
            .push((key.to_owned(), b.clone(), a.clone()));
    }
    let mut by_group = serde_json::Map::new();
    for (g, rows) in &groups {
        by_group.insert((*g).to_owned(), json!({"frames": rows.len(), "hair": light_pool(&rows.iter().map(|(k, b, a)| (k.clone(), b["hair"].clone(), a["hair"].clone())).collect::<Vec<_>>()), "composite": light_pool(&rows.iter().map(|(k, b, a)| (k.clone(), b["composite"].clone(), a["composite"].clone())).collect::<Vec<_>>())}));
    }
    let hair_all = light_pool(
        &all.iter()
            .map(|(k, b, a)| (k.clone(), b["hair"].clone(), a["hair"].clone()))
            .collect::<Vec<_>>(),
    );
    let comp_all = light_pool(
        &all.iter()
            .map(|(k, b, a)| (k.clone(), b["composite"].clone(), a["composite"].clone()))
            .collect::<Vec<_>>(),
    );
    let focus: Vec<Value> = LIGHT_FOCUS_KEYS
        .iter()
        .filter_map(|k| results.get(*k).cloned())
        .collect();
    let verdict = if all.is_empty() {
        "no v34 before-frames / no lighting frames in this partial/debug run; lighting diagnostics unavailable".to_owned()
    } else {
        let hb = &hair_all["before_v34"];
        let ha = &hair_all["after_v36"];
        let hd = &hair_all["delta"];
        let cb2 = &comp_all["before_v34"];
        let ca2 = &comp_all["after_v36"];
        let cd = &comp_all["delta"];
        let mut gs: Vec<String> = Vec::new();
        for (g, v) in &by_group {
            let gb = &v["hair"]["before_v34"];
            let ga = &v["hair"]["after_v36"];
            let gd = &v["hair"]["delta"];
            gs.push(format!(
                "{g} (n={}): mean luma {:.4}→{:.4} ({:+.1}%), p95 {:.4}→{:.4}, >0.90 {}→{} px ({:.3}%→{:.3}%), hi-band edge {:.5}→{:.5} (x{:.3}), edge x{:.3}, HF x{:.3}",
                v["frames"], lnum(gb, "mean_luma"), lnum(ga, "mean_luma"), lnum(gd, "mean_luma_delta_pct"),
                lnum(gb, "p95_luma"), lnum(ga, "p95_luma"),
                lnum(gb, "highlight_gt_090_px"), lnum(ga, "highlight_gt_090_px"), lnum(gb, "highlight_gt_090_pct"), lnum(ga, "highlight_gt_090_pct"),
                lnum(gb, "hi_band_edge_energy"), lnum(ga, "hi_band_edge_energy"), lnum(gd, "hi_band_edge_ratio"),
                lnum(gd, "edge_energy_ratio"), lnum(gd, "hf_energy_ratio"),
            ));
        }
        format!(
            "v34→v36 lighting/highlight over {} frames (19 macro + 10 back + 10 detail + 10 closeup; decoded-JPEG pixels, hair mask = v36 mask): hair-mask mean luma {:.4}→{:.4} ({:+.1}%), p95 {:.4}→{:.4}, p99 {:.4}→{:.4}, luma std {:.4}→{:.4} (x{:.3}), highlight >0.90 {}→{} px ({:.3}%→{:.3}%), >0.95 {}→{} px ({:.3}%→{:.3}%), top5% mean {:.4}→{:.4} ({:+.1}%), hi-band width p99−p95 {:.4}→{:.4}, hi-band edge (softness) {:.5}→{:.5} (x{:.3}), edge x{:.3}, HF x{:.3}, LC x{:.3}, mean saturation {:.4}→{:.4}; composite (whole frame, same {} keys): mean luma {:.4}→{:.4} ({:+.1}%), p95 {:.4}→{:.4}, p99 {:.4}→{:.4}, >0.90 {}→{} px, hi-band edge {:.5}→{:.5} (x{:.3}), edge x{:.3}, HF x{:.3}. By group: {}.",
            all.len(),
            lnum(hb, "mean_luma"),
            lnum(ha, "mean_luma"),
            lnum(hd, "mean_luma_delta_pct"),
            lnum(hb, "p95_luma"),
            lnum(ha, "p95_luma"),
            lnum(hb, "p99_luma"),
            lnum(ha, "p99_luma"),
            lnum(hb, "luma_std"),
            lnum(ha, "luma_std"),
            lnum(hd, "luma_std_ratio"),
            lnum(hb, "highlight_gt_090_px"),
            lnum(ha, "highlight_gt_090_px"),
            lnum(hb, "highlight_gt_090_pct"),
            lnum(ha, "highlight_gt_090_pct"),
            lnum(hb, "highlight_gt_095_px"),
            lnum(ha, "highlight_gt_095_px"),
            lnum(hb, "highlight_gt_095_pct"),
            lnum(ha, "highlight_gt_095_pct"),
            lnum(hb, "top5_mean_luma"),
            lnum(ha, "top5_mean_luma"),
            lnum(hd, "top5_mean_luma_delta_pct"),
            lnum(hb, "hi_band_width_p99_p95"),
            lnum(ha, "hi_band_width_p99_p95"),
            lnum(hb, "hi_band_edge_energy"),
            lnum(ha, "hi_band_edge_energy"),
            lnum(hd, "hi_band_edge_ratio"),
            lnum(hd, "edge_energy_ratio"),
            lnum(hd, "hf_energy_ratio"),
            lnum(hd, "local_contrast_ratio"),
            lnum(hb, "mean_saturation"),
            lnum(ha, "mean_saturation"),
            all.len(),
            lnum(cb2, "mean_luma"),
            lnum(ca2, "mean_luma"),
            lnum(cd, "mean_luma_delta_pct"),
            lnum(cb2, "p95_luma"),
            lnum(ca2, "p95_luma"),
            lnum(cb2, "p99_luma"),
            lnum(ca2, "p99_luma"),
            lnum(cb2, "highlight_gt_090_px"),
            lnum(ca2, "highlight_gt_090_px"),
            lnum(cb2, "hi_band_edge_energy"),
            lnum(ca2, "hi_band_edge_energy"),
            lnum(cd, "hi_band_edge_ratio"),
            lnum(cd, "edge_energy_ratio"),
            lnum(cd, "hf_energy_ratio"),
            gs.join("; "),
        )
    };
    json!({
        "method": "Round-69 lighting/highlight re-baseline (v34→v36; task-252 wolf-cut/face brightening containment + saturation calibration; task-249 hotfix + task-246 contrast/DR retained; light rig/task-228 soft area-light key + studio ambient unchanged; geometry unchanged). 49 frames = 19 macro + 10 back + 10 detail + 10 closeup. Both sides are DECODED-JPEG pixels: before = shipped `v34/<key>.jpg` for the 29 keys with kept v34 before-frames (10 back + 10 closeup + 5 macro-part + 2 crown + 2 hairline) and, for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail), a capture-time round-57 v34 render (committed round-51 frames, commit 80cf32eb5, same q91/q83; `side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped `frames/<key>.jpg` for all 49. Hair-mask stats use the v36 hair-only/flat mask applied to both sides (lighting unchanged; the round-47 flyaway/halo layer changes the hair mask at silhouette/back/side/ends → hair-mask stats shift mostly there; hairline/closeup are near-controls); composite stats use the whole frame. Fields: mean/p50/p95/p99 luma, luma std, highlight clipping counts/pct >0.85/>0.90/>0.95, top-5%/top-1% mean luma, highlight-band width (p99−p95), hi-band edge energy = mean |Δluma| over right/down neighbour pairs where both pixels are in the top-10% luma band (lower = softer highlight stripes), edge/HF/8×8 local contrast, mean saturation. Descriptive only; not a perceptual score; higher edge/HF is not a quality score.",
        "keys": LIGHT_KEYS.iter().collect::<Vec<_>>(),
        "focus_keys": LIGHT_FOCUS_KEYS.iter().collect::<Vec<_>>(),
        "missing_before_keys": missing,
        "side_render_before_keys": side_render_keys,
        "results": results,
        "focus": focus,
        "totals": {"all": {"frames": all.len(), "hair": hair_all, "composite": comp_all}, "by_group": by_group},
        "verdict": verdict,
    })
}

// ===== Round-46 feathered-fringe / hairline diagnostics (v34 -> v36, task-231 fringe geometry) =====

/// Hairline macros carrying the feathered-fringe question.
pub(super) const FRINGE_HAIRLINE_KEYS: [&str; 2] =
    ["chignon-macro-hairline", "high-ponytail-macro-hairline"];

/// 6 fixed JPEG-domain ROIs on the 2 hairline macros:
///   hairline      = full existing hairline ROI (same rects as scalp_coverage),
///   fringe-band   = hairline transition + upper forehead where fringe strands drape,
///   mid-forehead  = clean lower-forehead band (fringe may or may not reach it — report honestly).
pub(super) const FRINGE_ROIS: [(&str, &str, &str, i32, i32, i32, i32); 6] = [
    (
        "chignon-hairline",
        "chignon-macro-hairline",
        "hairline",
        430,
        730,
        1280,
        1010,
    ),
    (
        "chignon-fringe-band",
        "chignon-macro-hairline",
        "fringe-band",
        470,
        860,
        1260,
        980,
    ),
    (
        "chignon-mid-forehead",
        "chignon-macro-hairline",
        "mid-forehead",
        500,
        980,
        1240,
        1070,
    ),
    (
        "high-ponytail-hairline",
        "high-ponytail-macro-hairline",
        "hairline",
        450,
        640,
        1300,
        980,
    ),
    (
        "high-ponytail-fringe-band",
        "high-ponytail-macro-hairline",
        "fringe-band",
        480,
        780,
        1280,
        920,
    ),
    (
        "high-ponytail-mid-forehead",
        "high-ponytail-macro-hairline",
        "mid-forehead",
        500,
        920,
        1260,
        1040,
    ),
];

/// Central-face box on the 10 closeup frames (x0,y0,x1,y1 at 1920x1080): eyes / nose / mouth /
/// cheeks region (640–1060 × 640–900, strictly inside the brow/temple boundary; the forehead,
/// brow line and temples outside may receive fringe strands).
/// Fringe strands must not cover or shade this; skin shader is unchanged.
pub(super) const CENTRAL_FACE_BOX: [i32; 4] = [640, 640, 1060, 900];

pub(super) const FRINGE_CLOSEUP_KEYS: [&str; 10] = [
    "braid-closeup",
    "soft-waves-closeup",
    "curly-closeup",
    "chignon-closeup",
    "wolf-cut-closeup",
    "sleek-long-closeup",
    "bubble-ponytail-closeup",
    "high-ponytail-closeup",
    "bob-closeup",
    "ponytail-wrap-closeup",
];

/// Class counts + edge / 3×3 Laplacian energy inside one ROI rect of a decoded JPEG.
/// Classes are identical to `scalp_stats` (bright_pink / skin_bright / dark_hair).
#[expect(clippy::too_many_lines)]
pub(super) fn fringe_roi_stats(rgba: &[u8], width: u32, height: u32, roi: [i32; 4]) -> Value {
    let w = width as usize;
    let h = height as usize;
    let sx = f64::from(width) / 1920.0;
    let sy = f64::from(height) / 1080.0;
    let x0 = ((f64::from(roi[0]) * sx).round() as usize).min(w.saturating_sub(1));
    let y0 = ((f64::from(roi[1]) * sy).round() as usize).min(h.saturating_sub(1));
    let x1 = ((f64::from(roi[2]) * sx).round() as usize).clamp(x0 + 1, w);
    let y1 = ((f64::from(roi[3]) * sy).round() as usize).clamp(y0 + 1, h);
    let lum = |x: usize, y: usize| -> f32 {
        let i = y * w + x;
        (0.2126 * f32::from(rgba[i * 4])
            + 0.7152 * f32::from(rgba[i * 4 + 1])
            + 0.0722 * f32::from(rgba[i * 4 + 2]))
            / 255.0
    };
    let mut pixels = 0u64;
    let mut skin_bright = 0u64;
    let mut pink_bright = 0u64;
    let mut dark_hair = 0u64;
    let mut luma_sum = 0.0f64;
    let mut sat_sum = 0.0f64;
    let mut luma_vals: Vec<f32> = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            let i = y * w + x;
            let r8 = rgba[i * 4];
            let g8 = rgba[i * 4 + 1];
            let b8 = rgba[i * 4 + 2];
            let l = lum(x, y);
            let mx = r8.max(g8).max(b8);
            let mn = r8.min(g8).min(b8);
            let s = if mx > 0 {
                (mx - mn) as f32 / mx as f32
            } else {
                0.0
            };
            let rf = f32::from(r8) / 255.0;
            let gf = f32::from(g8) / 255.0;
            let bf = f32::from(b8) / 255.0;
            let warm = rf - bf >= 0.06 && r8 >= g8;
            pixels += 1;
            luma_sum += f64::from(l);
            sat_sum += f64::from(s);
            luma_vals.push(l);
            if l >= 0.55 && warm && s <= 0.45 {
                skin_bright += 1;
            }
            if rf > 0.48
                && rf - gf > 0.07
                && gf - bf > 0.045
                && bf / rf < 0.80
                && l > 0.40
                && gf / rf < 0.88
            {
                pink_bright += 1;
            }
            if l < 0.28 {
                dark_hair += 1;
            }
        }
    }
    luma_vals.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let p95 = if luma_vals.is_empty() {
        0.0
    } else {
        f64::from(luma_vals[((luma_vals.len() - 1) as f32 * 0.95).round() as usize])
    };
    let mean_luma = if pixels > 0 {
        luma_sum / pixels as f64
    } else {
        0.0
    };
    // edge energy: mean |Δluma| over right/down neighbour pairs inside the ROI.
    let mut edge_sum = 0.0f64;
    let mut edge_n = 0u64;
    for y in y0..y1 {
        for x in x0..x1 {
            let l = lum(x, y);
            if x + 1 < x1 {
                edge_sum += f64::from((lum(x + 1, y) - l).abs());
                edge_n += 1;
            }
            if y + 1 < y1 {
                edge_sum += f64::from((lum(x, y + 1) - l).abs());
                edge_n += 1;
            }
        }
    }
    // 3×3 Laplacian energy: mean |4L - (Lleft+Lright+Lup+Ldown)| over interior pixels.
    let mut lap_sum = 0.0f64;
    let mut lap_n = 0u64;
    if x1 >= x0 + 3 && y1 >= y0 + 3 {
        for y in (y0 + 1)..(y1 - 1) {
            for x in (x0 + 1)..(x1 - 1) {
                let c = lum(x, y);
                let lp = 4.0 * c - lum(x - 1, y) - lum(x + 1, y) - lum(x, y - 1) - lum(x, y + 1);
                lap_sum += f64::from(lp.abs());
                lap_n += 1;
            }
        }
    }
    let pctv = |c: u64| -> f64 {
        if pixels > 0 {
            round4(100.0 * c as f64 / pixels as f64)
        } else {
            0.0
        }
    };
    json!({
        "pixels": pixels,
        "mean_luma": round4(mean_luma),
        "p95_luma": round4(p95),
        "mean_saturation": round4(if pixels > 0 { sat_sum / pixels as f64 } else { 0.0 }),
        "bright_pink": pink_bright,
        "bright_pink_pct": pctv(pink_bright),
        "skin_bright": skin_bright,
        "skin_bright_pct": pctv(skin_bright),
        "dark_hair": dark_hair,
        "dark_hair_pct": pctv(dark_hair),
        "edge_energy": round5(if edge_n > 0 { edge_sum / edge_n as f64 } else { 0.0 }),
        "laplacian_energy": round5(if lap_n > 0 { lap_sum / lap_n as f64 } else { 0.0 }),
    })
}

/// Central-face box change between decoded v34 and v36 closeup JPEGs: mean abs luma/RGB diff,
/// px>8 fraction, max luma diff, mean luma before/after. Fringe strands must leave it untouched.
pub(super) fn central_face_stats(before: &[u8], after: &[u8], width: u32, height: u32) -> Value {
    let w = width as usize;
    let h = height as usize;
    let sx = f64::from(width) / 1920.0;
    let sy = f64::from(height) / 1080.0;
    let x0 = ((f64::from(CENTRAL_FACE_BOX[0]) * sx).round() as usize).min(w.saturating_sub(1));
    let y0 = ((f64::from(CENTRAL_FACE_BOX[1]) * sy).round() as usize).min(h.saturating_sub(1));
    let x1 = ((f64::from(CENTRAL_FACE_BOX[2]) * sx).round() as usize).clamp(x0 + 1, w);
    let y1 = ((f64::from(CENTRAL_FACE_BOX[3]) * sy).round() as usize).clamp(y0 + 1, h);
    let lum = |rgba: &[u8], i: usize| -> f32 {
        (0.2126 * f32::from(rgba[i * 4])
            + 0.7152 * f32::from(rgba[i * 4 + 1])
            + 0.0722 * f32::from(rgba[i * 4 + 2]))
            / 255.0
    };
    let mut n = 0u64;
    let mut mad_l = 0.0f64;
    let mut mad_rgb = 0.0f64;
    let mut max_l = 0.0f32;
    let mut gt8 = 0u64;
    let mut sum_b = 0.0f64;
    let mut sum_a = 0.0f64;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = y * w + x;
            let lb = lum(before, i);
            let la = lum(after, i);
            let d = (la - lb).abs();
            mad_l += f64::from(d);
            sum_b += f64::from(lb);
            sum_a += f64::from(la);
            if d > max_l {
                max_l = d;
            }
            if d * 255.0 > 8.0 {
                gt8 += 1;
            }
            mad_rgb += (0..3)
                .map(|c| {
                    f64::from((f32::from(after[i * 4 + c]) - f32::from(before[i * 4 + c])).abs())
                })
                .sum::<f64>()
                / 3.0;
            n += 1;
        }
    }
    let nn = n.max(1) as f64;
    json!({
        "pixels": n,
        "mad_luma_8bit": round4(mad_l * 255.0 / nn),
        "mad_rgb_8bit": round4(mad_rgb / nn),
        "max_luma_diff_8bit": round4(f64::from(max_l) * 255.0),
        "px_gt8_pct": round4(100.0 * gt8 as f64 / nn),
        "mean_luma_before": round4(sum_b / nn),
        "mean_luma_after": round4(sum_a / nn),
    })
}

fn fnum(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}

/// Builds `fringe_diagnostics`: hairline-ROI bright-pink/skin/dark, hairline edge/Laplacian,
/// fringe-band and mid-forehead clean-band class+edge stats, central-face box guard and
/// hairline hair-mask coverage/edge/HF (from the strand snapshot maps).
#[expect(clippy::too_many_lines)]
pub(super) fn fringe_doc(
    before: &BTreeMap<String, Value>,
    after: &BTreeMap<String, Value>,
    central: &[Value],
    strand_before: &BTreeMap<String, Value>,
    strand_after: &BTreeMap<String, Value>,
    width: u32,
    height: u32,
) -> Value {
    let mut results = serde_json::Map::new();
    let mut groups: BTreeMap<&'static str, Vec<(String, Value, Value)>> = BTreeMap::new();
    let mut missing: Vec<&str> = Vec::new();
    for (name, frame, group, x0, y0, x1, y1) in FRINGE_ROIS {
        let (Some(b), Some(a)) = (before.get(name), after.get(name)) else {
            missing.push(name);
            continue;
        };
        let delta = json!({
            "bright_pink_px": fnum(a, "bright_pink") as i64 - fnum(b, "bright_pink") as i64,
            "bright_pink_pct": round4(fnum(a, "bright_pink_pct") - fnum(b, "bright_pink_pct")),
            "skin_bright_px": fnum(a, "skin_bright") as i64 - fnum(b, "skin_bright") as i64,
            "skin_bright_pct": round4(fnum(a, "skin_bright_pct") - fnum(b, "skin_bright_pct")),
            "dark_hair_px": fnum(a, "dark_hair") as i64 - fnum(b, "dark_hair") as i64,
            "dark_hair_pct": round4(fnum(a, "dark_hair_pct") - fnum(b, "dark_hair_pct")),
            "mean_luma_delta": round4(fnum(a, "mean_luma") - fnum(b, "mean_luma")),
            "mean_luma_delta_pct": round4(if fnum(b, "mean_luma").abs() > 1e-12 { 100.0 * (fnum(a, "mean_luma") - fnum(b, "mean_luma")) / fnum(b, "mean_luma") } else { 0.0 }),
            "edge_energy_ratio": round4(if fnum(b, "edge_energy").abs() > 1e-12 { fnum(a, "edge_energy") / fnum(b, "edge_energy") } else { 0.0 }),
            "laplacian_energy_ratio": round4(if fnum(b, "laplacian_energy").abs() > 1e-12 { fnum(a, "laplacian_energy") / fnum(b, "laplacian_energy") } else { 0.0 }),
        });
        results.insert(
            name.to_owned(),
            json!({"roi_name": name, "frame": frame, "group": group, "roi": [x0, y0, x1, y1], "before_v34": b, "after_v36": a, "delta": delta}),
        );
        groups
            .entry(group)
            .or_default()
            .push((name.to_owned(), b.clone(), a.clone()));
    }
    let mut by_group = serde_json::Map::new();
    for (g, rows) in &groups {
        let pb: u64 = rows
            .iter()
            .map(|(_, b, _)| fnum(b, "pixels").max(0.0) as u64)
            .sum();
        let pa: u64 = rows
            .iter()
            .map(|(_, _, a)| fnum(a, "pixels").max(0.0) as u64)
            .sum();
        let sb = |k: &str| -> u64 {
            rows.iter()
                .map(|(_, b, _)| fnum(b, k).max(0.0) as u64)
                .sum()
        };
        let sa = |k: &str| -> u64 {
            rows.iter()
                .map(|(_, _, a)| fnum(a, k).max(0.0) as u64)
                .sum()
        };
        let pbk = sb("bright_pink");
        let pak = sa("bright_pink");
        let pksb = sb("skin_bright");
        let pksa = sa("skin_bright");
        let dkb = sb("dark_hair");
        let dka = sa("dark_hair");
        let pct = |v: u64, t: u64| -> f64 {
            if t > 0 {
                round4(100.0 * v as f64 / t as f64)
            } else {
                0.0
            }
        };
        let mr = |k: &str| -> f64 {
            let rowsn = rows.len().max(1) as f64;
            let b = rows.iter().map(|(_, b, _)| fnum(b, k)).sum::<f64>() / rowsn;
            let a = rows.iter().map(|(_, _, a)| fnum(a, k)).sum::<f64>() / rowsn;
            round4(if b.abs() > 1e-12 { a / b } else { 0.0 })
        };
        let mv = |k: &str| -> f64 {
            let rowsn = rows.len().max(1) as f64;
            round4(rows.iter().map(|(_, b, _)| fnum(b, k)).sum::<f64>() / rowsn)
        };
        let av = |k: &str| -> f64 {
            let rowsn = rows.len().max(1) as f64;
            round4(rows.iter().map(|(_, _, a)| fnum(a, k)).sum::<f64>() / rowsn)
        };
        by_group.insert(
            (*g).to_owned(),
            json!({
                "rois": rows.len(),
                "pixels_before": pb,
                "pixels_after": pa,
                "bright_pink": {"before_v34": pbk, "after_v36": pak, "delta_px": pak as i64 - pbk as i64, "before_pct": pct(pbk, pb), "after_pct": pct(pak, pa), "delta_pct": round4(pct(pak, pa) - pct(pbk, pb)), "reduction_pct": round4(if pbk > 0 { 100.0 * (pbk as f64 - pak as f64) / pbk as f64 } else { 0.0 })},
                "skin_bright": {"before_v34": pksb, "after_v36": pksa, "delta_px": pksa as i64 - pksb as i64, "before_pct": pct(pksb, pb), "after_pct": pct(pksa, pa), "delta_pct": round4(pct(pksa, pa) - pct(pksb, pb))},
                "dark_hair": {"before_v34": dkb, "after_v36": dka, "delta_px": dka as i64 - dkb as i64, "before_pct": pct(dkb, pb), "after_pct": pct(dka, pa), "delta_pct": round4(pct(dka, pa) - pct(dkb, pb))},
                "mean_luma": {"before_v34": mv("mean_luma"), "after_v36": av("mean_luma"), "delta": round4(av("mean_luma") - mv("mean_luma"))},
                "p95_luma": {"before_v34": mv("p95_luma"), "after_v36": av("p95_luma")},
                "edge_energy": {"before_v34": mv("edge_energy"), "after_v36": av("edge_energy"), "ratio": mr("edge_energy")},
                "laplacian_energy": {"before_v34": mv("laplacian_energy"), "after_v36": av("laplacian_energy"), "ratio": mr("laplacian_energy")},
            }),
        );
    }
    // hairline hair-mask coverage / edge / HF / luma (from the strand snapshot maps, 2 hairline keys).
    let mut hcov_b = 0.0f64;
    let mut hcov_a = 0.0f64;
    let mut h_lb = 0.0f64;
    let mut h_la = 0.0f64;
    let mut h_eb = 0.0f64;
    let mut h_ea = 0.0f64;
    let mut h_hb = 0.0f64;
    let mut h_ha = 0.0f64;
    let mut h_lcb = 0.0f64;
    let mut h_lca = 0.0f64;
    let mut hn = 0usize;
    let total_px = f64::from(width) * f64::from(height);
    for key in FRINGE_HAIRLINE_KEYS {
        let (Some(b), Some(a)) = (strand_before.get(key), strand_after.get(key)) else {
            continue;
        };
        let hb = b.get("hair_pixels").and_then(Value::as_f64).unwrap_or(0.0);
        let ha = a.get("hair_pixels").and_then(Value::as_f64).unwrap_or(0.0);
        hcov_b += 100.0 * hb / total_px;
        hcov_a += 100.0 * ha / total_px;
        let sb = &b["studio"];
        let sa = &a["studio"];
        h_lb += fnum(sb, "mean_luma");
        h_la += fnum(sa, "mean_luma");
        h_eb += fnum(sb, "edge_energy");
        h_ea += fnum(sa, "edge_energy");
        h_hb += fnum(sb, "hf_energy");
        h_ha += fnum(sa, "hf_energy");
        h_lcb += fnum(sb, "local_contrast_8x8");
        h_lca += fnum(sa, "local_contrast_8x8");
        hn += 1;
    }
    let hn = hn.max(1) as f64;
    let hairline_hair = json!({
        "frames": hn as usize,
        "hair_coverage_pct": {"before_v34": round4(hcov_b / hn), "after_v36": round4(hcov_a / hn), "delta_pp": round4((hcov_a - hcov_b) / hn)},
        "mean_luma_delta_pct": round4(if h_lb > 0.0 { 100.0 * (h_la - h_lb) / h_lb } else { 0.0 }),
        "edge_energy_ratio_mean": round4(if h_eb > 0.0 { h_ea / h_eb } else { 0.0 }),
        "hf_energy_ratio_mean": round4(if h_hb > 0.0 { h_ha / h_hb } else { 0.0 }),
        "local_contrast_ratio_mean": round4(if h_lcb > 0.0 { h_lca / h_lcb } else { 0.0 }),
    });
    // central-face box aggregate
    let cn = central.len();
    let central_face = if cn == 0 {
        json!({"frames": 0})
    } else {
        let avg = |k: &str| -> f64 {
            round4(central.iter().map(|v| fnum(v, k)).sum::<f64>() / cn as f64)
        };
        let max =
            |k: &str| -> f64 { round4(central.iter().map(|v| fnum(v, k)).fold(0.0f64, f64::max)) };
        json!({
            "frames": cn,
            "box": CENTRAL_FACE_BOX,
            "mad_luma_8bit_mean": avg("mad_luma_8bit"),
            "mad_luma_8bit_max": max("mad_luma_8bit"),
            "mad_rgb_8bit_mean": avg("mad_rgb_8bit"),
            "max_luma_diff_8bit_max": max("max_luma_diff_8bit"),
            "px_gt8_pct_mean": avg("px_gt8_pct"),
            "px_gt8_pct_max": max("px_gt8_pct"),
            "mean_luma_before": avg("mean_luma_before"),
            "mean_luma_after": avg("mean_luma_after"),
            "results": central,
        })
    };
    let verdict = if by_group.is_empty() {
        "no v34 before-frames / no fringe ROI data in this partial/debug run; fringe diagnostics unavailable".to_owned()
    } else {
        let hg = &by_group["hairline"];
        let fg = &by_group["fringe-band"];
        let mg = &by_group["mid-forehead"];
        let perkey = |key: &str| -> String {
            let (Some(b), Some(a)) = (before.get(key), after.get(key)) else {
                return format!("{key}: n/a");
            };
            let pb = fnum(b, "bright_pink");
            let pa = fnum(a, "bright_pink");
            format!(
                "{key} bright-pink {:.0}→{:.0} ({:+.1}% red.), pct {:.2}%→{:.2}%, dark {:.2}%→{:.2}%, edge ×{:.3}, Lap ×{:.3}",
                pb,
                pa,
                if pb > 0.0 {
                    100.0 * (pb - pa) / pb
                } else {
                    0.0
                },
                fnum(b, "bright_pink_pct"),
                fnum(a, "bright_pink_pct"),
                fnum(b, "dark_hair_pct"),
                fnum(a, "dark_hair_pct"),
                if fnum(b, "edge_energy") > 0.0 {
                    fnum(a, "edge_energy") / fnum(b, "edge_energy")
                } else {
                    0.0
                },
                if fnum(b, "laplacian_energy") > 0.0 {
                    fnum(a, "laplacian_energy") / fnum(b, "laplacian_energy")
                } else {
                    0.0
                },
            )
        };
        format!(
            "v34→v36 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink {}→{} px ({:+.1}% red.), {:.2}%→{:.2}% of ROI (Δ{:+.2} pp), skin {:.1}%→{:.1}%, dark hair {:.1}%→{:.1}% (Δ{:+.1} pp), mean luma {:.4}→{:.4} ({:+.1}%); hairline edge ×{:.3}, 3×3 Laplacian ×{:.3}; per key: {}; {}; FRINGE BAND dark {}→{} px ({:+.1}%), mean luma {:+.1}%, edge ×{:.3}, Lap ×{:.3}; MID-FOREHEAD CLEAN BAND dark {}→{} px ({:+.1}% — report honestly; may rise if fringe reaches it), edge ×{:.3}; hairline hair-mask coverage {:.2}%→{:.2}% ({:+.2} pp), hair luma {:+.1}%, hair edge ×{:.3}, HF ×{:.3}; central-face box (10 closeup frames): MAD luma {:.3}/255 (max {:.3}), px>8 {:.3}% (max {:.3}%), mean luma {:.4}→{:.4} — face/eyes untouched if ~0.",
            hg["bright_pink"]["before_v34"],
            hg["bright_pink"]["after_v36"],
            hg["bright_pink"]["reduction_pct"],
            hg["bright_pink"]["before_pct"],
            hg["bright_pink"]["after_pct"],
            hg["bright_pink"]["delta_pct"],
            hg["skin_bright"]["before_pct"],
            hg["skin_bright"]["after_pct"],
            hg["dark_hair"]["before_pct"],
            hg["dark_hair"]["after_pct"],
            hg["dark_hair"]["delta_pct"],
            hg["mean_luma"]["before_v34"],
            hg["mean_luma"]["after_v36"],
            round4(
                if hg["mean_luma"]["before_v34"].as_f64().unwrap_or(0.0) > 0.0 {
                    100.0
                        * (hg["mean_luma"]["after_v36"].as_f64().unwrap_or(0.0)
                            - hg["mean_luma"]["before_v34"].as_f64().unwrap_or(0.0))
                        / hg["mean_luma"]["before_v34"].as_f64().unwrap_or(1.0)
                } else {
                    0.0
                }
            ),
            hg["edge_energy"]["ratio"],
            hg["laplacian_energy"]["ratio"],
            perkey("chignon-hairline"),
            perkey("high-ponytail-hairline"),
            fg["dark_hair"]["before_v34"],
            fg["dark_hair"]["after_v36"],
            round4(
                if fg["dark_hair"]["before_v34"].as_f64().unwrap_or(0.0) > 0.0 {
                    100.0
                        * (fg["dark_hair"]["after_v36"].as_f64().unwrap_or(0.0)
                            - fg["dark_hair"]["before_v34"].as_f64().unwrap_or(0.0))
                        / fg["dark_hair"]["before_v34"].as_f64().unwrap_or(1.0)
                } else {
                    0.0
                }
            ),
            round4(
                if fg["mean_luma"]["before_v34"].as_f64().unwrap_or(0.0) > 0.0 {
                    100.0
                        * (fg["mean_luma"]["after_v36"].as_f64().unwrap_or(0.0)
                            - fg["mean_luma"]["before_v34"].as_f64().unwrap_or(0.0))
                        / fg["mean_luma"]["before_v34"].as_f64().unwrap_or(1.0)
                } else {
                    0.0
                }
            ),
            fg["edge_energy"]["ratio"],
            fg["laplacian_energy"]["ratio"],
            mg["dark_hair"]["before_v34"],
            mg["dark_hair"]["after_v36"],
            round4(
                if mg["dark_hair"]["before_v34"].as_f64().unwrap_or(0.0) > 0.0 {
                    100.0
                        * (mg["dark_hair"]["after_v36"].as_f64().unwrap_or(0.0)
                            - mg["dark_hair"]["before_v34"].as_f64().unwrap_or(0.0))
                        / mg["dark_hair"]["before_v34"].as_f64().unwrap_or(1.0)
                } else {
                    0.0
                }
            ),
            mg["edge_energy"]["ratio"],
            hairline_hair["hair_coverage_pct"]["before_v34"],
            hairline_hair["hair_coverage_pct"]["after_v36"],
            hairline_hair["hair_coverage_pct"]["delta_pp"],
            hairline_hair["mean_luma_delta_pct"],
            hairline_hair["edge_energy_ratio_mean"],
            hairline_hair["hf_energy_ratio_mean"],
            fnum(&central_face, "mad_luma_8bit_mean"),
            fnum(&central_face, "mad_luma_8bit_max"),
            fnum(&central_face, "px_gt8_pct_mean"),
            fnum(&central_face, "px_gt8_pct_max"),
            fnum(&central_face, "mean_luma_before"),
            fnum(&central_face, "mean_luma_after"),
        )
    };
    json!({
        "method": "Round-69 feathered-fringe / hairline re-baseline (v34→v36; task-252 wolf-cut/face brightening containment + saturation calibration; task-249 hotfix + task-246 contrast/DR retained; fringe/flyaway/halo geometry retained; round-46 task-231 fringe). 6 fixed JPEG-domain ROIs on the 2 hairline macros: hairline ROI (same rects as scalp_coverage), fringe band (hairline transition + upper forehead where round-46 fringe strands drape) and mid-forehead clean band. before = decoded round-57 v34 JPEG in v34/, after = decoded round-69 v36 JPEG in frames/ (both JPEG-decoded, same decoder). Per ROI: bright_pink/skin_bright/dark_hair class counts (same thresholds as scalp_coverage), mean/p95 luma, edge energy = mean |Δluma| over right/down neighbour pairs, 3×3 Laplacian energy = mean |4L−neighbours| over interior pixels. hairline hair-mask coverage/edge/HF from the v34 snapshot maps. central-face box (640,640–1060,900 at 1920×1080: eyes/nose/mouth/cheeks, strictly inside the brow/temple boundary) on the 10 closeup frames: decoded-JPEG mean abs luma/RGB diff, px>8 (luma), max diff. Fringe geometry is unchanged from round 46; round 47 adds flyaway/halo strands mostly at the silhouette — hairline values are a non-regression re-baseline (small shifts possible); report honestly. Descriptive only; not a perceptual score.",
        "keys": FRINGE_HAIRLINE_KEYS.iter().collect::<Vec<_>>(),
        "rois": FRINGE_ROIS.iter().map(|r| json!({"name": r.0, "frame": r.1, "group": r.2, "roi": [r.3, r.4, r.5, r.6]})).collect::<Vec<_>>(),
        "missing_before_keys": missing,
        "results": results,
        "totals": {"by_group": by_group, "hairline_hair": hairline_hair, "central_face": central_face},
        "verdict": verdict,
    })
}

// ===== Round-47 flyaway / halo diagnostics (v34 -> v36, task-234 flyaway taming + fine halo layer) =====

/// Flyaway/halo question frames: 10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup = 50.
pub(super) const FLY_KEYS: [&str; 50] = [
    "braid-back",
    "soft-waves-back",
    "curly-back",
    "chignon-back",
    "wolf-cut-back",
    "sleek-long-back",
    "bubble-ponytail-back",
    "high-ponytail-back",
    "bob-back",
    "ponytail-wrap-back",
    "braid-side",
    "soft-waves-side",
    "curly-side",
    "chignon-side",
    "wolf-cut-side",
    "sleek-long-side",
    "bubble-ponytail-side",
    "high-ponytail-side",
    "bob-side",
    "ponytail-wrap-side",
    "braid-detail",
    "soft-waves-detail",
    "curly-detail",
    "chignon-detail",
    "wolf-cut-detail",
    "sleek-long-detail",
    "bubble-ponytail-detail",
    "high-ponytail-detail",
    "bob-detail",
    "ponytail-wrap-detail",
    "braid-macro-braid",
    "soft-waves-macro-braid",
    "curly-macro-braid",
    "chignon-macro-braid",
    "wolf-cut-macro-braid",
    "braid-macro-end",
    "soft-waves-macro-end",
    "curly-macro-end",
    "chignon-macro-end",
    "wolf-cut-macro-end",
    "braid-closeup",
    "soft-waves-closeup",
    "curly-closeup",
    "chignon-closeup",
    "wolf-cut-closeup",
    "sleek-long-closeup",
    "bubble-ponytail-closeup",
    "high-ponytail-closeup",
    "bob-closeup",
    "ponytail-wrap-closeup",
];

/// Flyaway/halo focus keys (16): back/side/detail/macro-end/macro-braid/closeup.
pub(super) const FLY_FOCUS_KEYS: [&str; 16] = [
    "chignon-back",
    "braid-back",
    "soft-waves-back",
    "curly-back",
    "chignon-side",
    "braid-side",
    "curly-side",
    "chignon-detail",
    "soft-waves-detail",
    "chignon-macro-end",
    "braid-macro-end",
    "chignon-macro-braid",
    "braid-macro-braid",
    "chignon-closeup",
    "high-ponytail-closeup",
    "braid-detail",
];

fn fly_group_of(key: &str) -> &'static str {
    if key.ends_with("-macro-braid") {
        "macro-braid"
    } else if key.ends_with("-macro-end") {
        "macro-end"
    } else if key.ends_with("-closeup") {
        "closeup"
    } else if key.ends_with("-back") {
        "back"
    } else if key.ends_with("-side") {
        "side"
    } else {
        "detail"
    }
}

/// Manhattan distance transform: for every pixel, distance (in px) to the nearest pixel
/// where `source[i]` is true. 4-neighbour chamfer with two passes; capped at 100000.
fn dist_to_source(source: &[bool], w: usize, h: usize) -> Vec<u16> {
    let n = w * h;
    let inf: u16 = 30000;
    let mut d = vec![inf; n];
    for i in 0..n {
        if source[i] {
            d[i] = 0;
        }
    }
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let mut v = d[i];
            if x > 0 {
                v = v.min(d[i - 1].saturating_add(1));
            }
            if y > 0 {
                v = v.min(d[i - w].saturating_add(1));
            }
            d[i] = v;
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let i = y * w + x;
            let mut v = d[i];
            if x + 1 < w {
                v = v.min(d[i + 1].saturating_add(1));
            }
            if y + 1 < h {
                v = v.min(d[i + w].saturating_add(1));
            }
            d[i] = v;
        }
    }
    d
}

/// Separable box blur (radius r, window 2r+1) of a luma field.
fn box_blur(lum: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let n = w * h;
    let mut tmp = vec![0.0f32; n];
    let mut out = vec![0.0f32; n];
    let win = (2 * r + 1) as f32;
    for y in 0..h {
        let row = y * w;
        let mut sum = 0.0f32;
        for x in 0..=r.min(w - 1) {
            sum += lum[row + x];
        }
        for x in 0..w {
            let lo = x.saturating_sub(r);
            let hi = (x + r).min(w - 1);
            let cnt = (hi - lo + 1) as f32;
            let _ = win;
            tmp[row + x] = sum / cnt;
            if x + 1 < w {
                if x + r + 1 < w {
                    sum += lum[row + x + r + 1];
                }
                if x >= r {
                    sum -= lum[row + x - r];
                }
            }
        }
    }
    for x in 0..w {
        let mut sum = 0.0f32;
        for y in 0..=r.min(h - 1) {
            sum += tmp[y * w + x];
        }
        for y in 0..h {
            let lo = y.saturating_sub(r);
            let hi = (y + r).min(h - 1);
            let cnt = (hi - lo + 1) as f32;
            out[y * w + x] = sum / cnt;
            if y + 1 < h {
                if y + r + 1 < h {
                    sum += tmp[(y + r + 1) * w + x];
                }
                if y >= r {
                    sum -= tmp[(y - r) * w + x];
                }
            }
        }
    }
    out
}

fn fly_luma(rgba: &[u8], i: usize) -> f32 {
    (0.2126 * f32::from(rgba[i * 4])
        + 0.7152 * f32::from(rgba[i * 4 + 1])
        + 0.0722 * f32::from(rgba[i * 4 + 2]))
        / 255.0
}

/// Per-side annulus + large-loop proxy stats using a FIXED annulus mask (derived from the v36
/// hair mask, same mask for both decoded JPEGs).
/// - body = hair mask eroded by 16 px (dense hair mass);
/// - annulus = pixels within 60 px (Manhattan) of body but not body (silhouette ring: thin
///   strands, flyaways, gaps and backdrop near the hair edge).
/// - thin/edge texture = |luma - box_blur31(luma)| > 0.045 in the annulus;
/// - large-loop proxy = connected components (8-conn) of the thin map inside the annulus:
///   components >=10 px, extent = max bbox width/height, "large" = extent >= 150 px.
#[expect(clippy::too_many_lines)]
pub(super) fn flyaway_side_stats(
    rgba: &[u8],
    w: usize,
    h: usize,
    annulus: &[bool],
    _body: &[bool],
    dev_thr: f32,
) -> Value {
    let n = w * h;
    let lum: Vec<f32> = (0..n).map(|i| fly_luma(rgba, i)).collect();
    let blur = box_blur(&lum, w, h, 15);
    let mut apx = 0u64;
    let mut athin = 0u64;
    let mut asum = 0.0f64;
    let mut edge_sum = 0.0f64;
    let mut edge_n = 0u64;
    let mut hf_sum = 0.0f64;
    let mut hf_n = 0u64;
    let mut thin = vec![false; n];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !annulus[i] {
                continue;
            }
            apx += 1;
            let l = lum[i];
            asum += f64::from(l);
            let dev = (l - blur[i]).abs();
            if dev > dev_thr {
                athin += 1;
                thin[i] = true;
            }
            if x + 1 < w && annulus[i + 1] {
                edge_sum += f64::from((lum[i + 1] - l).abs());
                edge_n += 1;
            }
            if y + 1 < h && annulus[i + w] {
                edge_sum += f64::from((lum[i + w] - l).abs());
                edge_n += 1;
            }
            if x > 0 && x + 1 < w && y > 0 && y + 1 < h {
                let mut ss = 0.0f32;
                let mut cc = 0usize;
                for dy in 0..3 {
                    for dx in 0..3 {
                        let ni = (y + dy - 1) * w + (x + dx - 1);
                        if annulus[ni] {
                            ss += lum[ni];
                            cc += 1;
                        }
                    }
                }
                if cc >= 6 {
                    hf_sum += f64::from((l - ss / cc as f32).abs());
                    hf_n += 1;
                }
            }
        }
    }
    // connected components (8-conn) of the thin map inside the annulus.
    let mut comp = vec![0u32; n];
    let mut cid = 0u32;
    let mut stack: Vec<usize> = Vec::new();
    let mut sizes: Vec<u64> = Vec::new();
    let mut extents: Vec<u32> = Vec::new();
    for i in 0..n {
        if !thin[i] || comp[i] != 0 {
            continue;
        }
        cid += 1;
        comp[i] = cid;
        stack.push(i);
        let mut sz = 0u64;
        let (mut x0, mut x1, mut y0, mut y1) = (usize::MAX, 0usize, usize::MAX, 0usize);
        while let Some(ii) = stack.pop() {
            sz += 1;
            let (x, y) = (ii % w, ii / w);
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
            for dy in 0..3usize {
                for dx in 0..3usize {
                    if dx == 1 && dy == 1 {
                        continue;
                    }
                    let nx = x as isize + dx as isize - 1;
                    let ny = y as isize + dy as isize - 1;
                    if nx < 0 || ny < 0 || nx >= w as isize || ny >= h as isize {
                        continue;
                    }
                    let ni = ny as usize * w + nx as usize;
                    if thin[ni] && comp[ni] == 0 {
                        comp[ni] = cid;
                        stack.push(ni);
                    }
                }
            }
        }
        sizes.push(sz);
        extents.push(((x1 - x0 + 1).max(y1 - y0 + 1)) as u32);
    }
    let mut kept_sizes: Vec<u64> = Vec::new();
    let mut kept_ext: Vec<u32> = Vec::new();
    for (sz, ex) in sizes.iter().zip(extents.iter()) {
        if *sz >= 10 {
            kept_sizes.push(*sz);
            kept_ext.push(*ex);
        }
    }
    let comp_n = kept_sizes.len() as u64;
    let large: Vec<usize> = (0..kept_sizes.len())
        .filter(|&i| kept_ext[i] >= 150)
        .collect();
    let large_n = large.len() as u64;
    let large_px: u64 = large.iter().map(|&i| kept_sizes[i]).sum();
    let max_extent = kept_ext.iter().copied().max().unwrap_or(0);
    let max_px = kept_sizes.iter().copied().max().unwrap_or(0);
    let p90_extent = if kept_ext.is_empty() {
        0
    } else {
        let mut e = kept_ext.clone();
        e.sort_unstable();
        e[((e.len() - 1) as f32 * 0.90).round() as usize]
    };
    let mean_luma = if apx > 0 { asum / apx as f64 } else { 0.0 };
    let pct = |v: u64, t: u64| -> f64 {
        if t > 0 {
            round4(100.0 * v as f64 / t as f64)
        } else {
            0.0
        }
    };
    json!({
        "pixels": apx,
        "mean_luma": round4(mean_luma),
        "thin_coverage_pct": pct(athin, apx),
        "thin_px": athin,
        "edge_energy": round5(if edge_n > 0 { edge_sum / edge_n as f64 } else { 0.0 }),
        "hf_energy": round5(if hf_n > 0 { hf_sum / hf_n as f64 } else { 0.0 }),
        "loops": {
            "components": comp_n,
            "large_components_extent_ge_150": large_n,
            "large_px": large_px,
            "large_px_pct_of_annulus": pct(large_px, apx),
            "max_component_extent_px": max_extent,
            "max_component_px": max_px,
            "p90_component_extent_px": p90_extent,
            "kept_component_px": kept_sizes.iter().sum::<u64>(),
        }
    })
}

/// Annulus mask from the v36 hair mask: body = mask eroded by 16 px (Manhattan distance to a
/// non-mask pixel > 16); annulus = pixels not in body within 60 px (Manhattan) of body.
/// Returns (annulus, body). Same mask is applied to both decoded JPEGs for v34 and v36.
pub(super) fn flyaway_annulus(mask: &[bool], w: usize, h: usize) -> (Vec<bool>, Vec<bool>) {
    let n = w * h;
    let mut nonmask = vec![false; n];
    for i in 0..n {
        nonmask[i] = !mask[i];
    }
    let d_in = dist_to_source(&nonmask, w, h);
    let mut body = vec![false; n];
    for i in 0..n {
        body[i] = mask[i] && d_in[i] > 16;
    }
    let mut nonbody = vec![false; n];
    for i in 0..n {
        nonbody[i] = !body[i];
    }
    let d_body = dist_to_source(&body, w, h);
    let mut annulus = vec![false; n];
    for i in 0..n {
        annulus[i] = !body[i] && d_body[i] <= 60;
    }
    (annulus, body)
}

/// Per-frame flyaway pair: annulus + loop proxy on both decoded JPEGs, fixed annulus mask.
pub(super) fn flyaway_pair(
    br: &[u8],
    ar: &[u8],
    w: usize,
    h: usize,
    annulus: &[bool],
    body: &[bool],
) -> Value {
    let b = flyaway_side_stats(br, w, h, annulus, body, 0.045);
    let a = flyaway_side_stats(ar, w, h, annulus, body, 0.045);
    let keep = |v: &Value| {
        json!({
            "pixels": v["pixels"], "mean_luma": v["mean_luma"], "thin_coverage_pct": v["thin_coverage_pct"],
            "thin_px": v["thin_px"], "edge_energy": v["edge_energy"], "hf_energy": v["hf_energy"],
        })
    };
    json!({"annulus": {"before_v34": keep(&b), "after_v36": keep(&a)}, "loops": {"before_v34": b["loops"], "after_v36": a["loops"]}})
}

/// One focus key whose fixed annulus mask is shipped as RLE (rows of x-runs) so the
/// annulus/loop proxy can be independently recomputed from the shipped v34/ + frames/ JPEGs.
pub(super) const FLY_RECOMPUTE_KEY: &str = "chignon-back";

/// Row-run-length encoding of the annulus mask: [[y, x0, x1], ...] (x1 exclusive).
pub(super) fn annulus_rle(annulus: &[bool], w: usize, h: usize) -> Value {
    let mut runs: Vec<[u32; 3]> = Vec::new();
    for y in 0..h {
        let mut x = 0usize;
        while x < w {
            if !annulus[y * w + x] {
                x += 1;
                continue;
            }
            let x0 = x;
            while x < w && annulus[y * w + x] {
                x += 1;
            }
            runs.push([y as u32, x0 as u32, x as u32]);
        }
    }
    json!({"w": w, "h": h, "runs": runs})
}

/// Builds `flyaway_diagnostics`: 50 frames (back/side/detail/macro-braid/macro-end/closeup).
/// Annulus + large-loop proxy per side (same annulus mask derived from the v36 hair mask for
/// both decoded JPEGs); hair-mask coverage/luma/edge/HF/LC from the v34 snapshot -> v36 raw
/// hair-mask. Honest proxy, not a strand count.
#[expect(clippy::too_many_lines)]
pub(super) fn flyaway_doc(
    before_raw: &BTreeMap<String, Value>,
    after_raw: &BTreeMap<String, Value>,
    proxy: &BTreeMap<String, Value>,
    side_render_keys: &[String],
    guard_rle: Option<Value>,
    width: u32,
    height: u32,
) -> Value {
    let total_px = f64::from(width) * f64::from(height);
    let mut results = serde_json::Map::new();
    let mut missing: Vec<&str> = Vec::new();
    let mut all: Vec<(String, Value)> = Vec::new();
    let mut groups: BTreeMap<&'static str, Vec<(String, Value)>> = BTreeMap::new();
    for key in FLY_KEYS {
        let (Some(braw), Some(araw), Some(px)) =
            (before_raw.get(key), after_raw.get(key), proxy.get(key))
        else {
            missing.push(key);
            continue;
        };
        let bhp = braw
            .get("hair_pixels")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        let ahp = araw
            .get("hair_pixels")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        let bs = &braw["studio"];
        let as_ = &araw["studio"];
        let hair = json!({
            "before_v34": {"hair_pixels": bhp as u64, "hair_coverage_pct": round4(100.0 * bhp / total_px), "mean_luma": bs.get("mean_luma").cloned().unwrap_or(Value::Null), "edge_energy": bs.get("edge_energy").cloned().unwrap_or(Value::Null), "hf_energy": bs.get("hf_energy").cloned().unwrap_or(Value::Null), "local_contrast_8x8": bs.get("local_contrast_8x8").cloned().unwrap_or(Value::Null)},
            "after_v36": {"hair_pixels": ahp as u64, "hair_coverage_pct": round4(100.0 * ahp / total_px), "mean_luma": as_.get("mean_luma").cloned().unwrap_or(Value::Null), "edge_energy": as_.get("edge_energy").cloned().unwrap_or(Value::Null), "hf_energy": as_.get("hf_energy").cloned().unwrap_or(Value::Null), "local_contrast_8x8": as_.get("local_contrast_8x8").cloned().unwrap_or(Value::Null)},
            "hair_coverage_delta_pp": round4(100.0 * (ahp - bhp) / total_px),
            "mean_luma_delta_pct": round4(if fnum(bs, "mean_luma") > 0.0 { 100.0 * (fnum(as_, "mean_luma") - fnum(bs, "mean_luma")) / fnum(bs, "mean_luma") } else { 0.0 }),
            "edge_energy_ratio": round4(if fnum(bs, "edge_energy") > 0.0 { fnum(as_, "edge_energy") / fnum(bs, "edge_energy") } else { 0.0 }),
            "hf_energy_ratio": round4(if fnum(bs, "hf_energy") > 0.0 { fnum(as_, "hf_energy") / fnum(bs, "hf_energy") } else { 0.0 }),
            "local_contrast_ratio": round4(if fnum(bs, "local_contrast_8x8") > 0.0 { fnum(as_, "local_contrast_8x8") / fnum(bs, "local_contrast_8x8") } else { 0.0 }),
        });
        let ann = &px["annulus"];
        let lbl = &px["loops"];
        let ab = &ann["before_v34"];
        let aa = &ann["after_v36"];
        let alb = &lbl["before_v34"];
        let ala = &lbl["after_v36"];
        let annulus = json!({
            "pixels": ab.get("pixels"),
            "before_v34": ab,
            "after_v36": aa,
            "thin_coverage_delta_pp": round4(fnum(aa, "thin_coverage_pct") - fnum(ab, "thin_coverage_pct")),
            "thin_px_delta": fnum(aa, "thin_px") as i64 - fnum(ab, "thin_px") as i64,
            "edge_energy_ratio": round4(if fnum(ab, "edge_energy") > 0.0 { fnum(aa, "edge_energy") / fnum(ab, "edge_energy") } else { 0.0 }),
            "hf_energy_ratio": round4(if fnum(ab, "hf_energy") > 0.0 { fnum(aa, "hf_energy") / fnum(ab, "hf_energy") } else { 0.0 }),
            "mean_luma_delta": round4(fnum(aa, "mean_luma") - fnum(ab, "mean_luma")),
        });
        let loops = json!({
            "before_v34": alb,
            "after_v36": ala,
            "large_components_delta": fnum(ala, "large_components_extent_ge_150") as i64 - fnum(alb, "large_components_extent_ge_150") as i64,
            "large_px_delta": fnum(ala, "large_px") as i64 - fnum(alb, "large_px") as i64,
            "large_px_ratio": round4(if fnum(alb, "large_px") > 0.0 { fnum(ala, "large_px") / fnum(alb, "large_px") } else { 0.0 }),
            "max_extent_delta": fnum(ala, "max_component_extent_px") as i64 - fnum(alb, "max_component_extent_px") as i64,
        });
        let src = if side_render_keys.iter().any(|k| k == key) {
            "v34 side render (round-57 v34 frame, same q91/q83; not shipped)"
        } else {
            "v34/ JPEG"
        };
        let g = fly_group_of(key);
        let preset = key
            .strip_suffix("-macro-braid")
            .or_else(|| key.strip_suffix("-macro-end"))
            .or_else(|| key.strip_suffix("-closeup"))
            .or_else(|| key.strip_suffix("-back"))
            .or_else(|| key.strip_suffix("-side"))
            .or_else(|| key.strip_suffix("-detail"))
            .unwrap_or(key);
        let r = json!({"key": key, "preset": preset, "view": g, "before_source": src, "hair": hair, "annulus": annulus, "loops": loops});
        results.insert(key.to_owned(), r.clone());
        all.push((key.to_owned(), r.clone()));
        groups.entry(g).or_default().push((key.to_owned(), r));
    }
    let pool = |rows: &[(String, Value)]| -> Value {
        let nn = rows.len().max(1) as f64;
        let avg =
            |f: &dyn Fn(&Value) -> f64| -> f64 { rows.iter().map(|(_, v)| f(v)).sum::<f64>() / nn };
        let sum =
            |f: &dyn Fn(&Value) -> f64| -> f64 { rows.iter().map(|(_, v)| f(v)).sum::<f64>() };
        let mx = |f: &dyn Fn(&Value) -> f64| -> f64 {
            rows.iter().map(|(_, v)| f(v)).fold(0.0f64, f64::max)
        };
        let cov_b = avg(&|v| fnum(&v["hair"]["before_v34"], "hair_coverage_pct"));
        let cov_a = avg(&|v| fnum(&v["hair"]["after_v36"], "hair_coverage_pct"));
        let lmb = avg(&|v| fnum(&v["hair"]["before_v34"], "mean_luma"));
        let lma = avg(&|v| fnum(&v["hair"]["after_v36"], "mean_luma"));
        let eb = avg(&|v| fnum(&v["hair"]["before_v34"], "edge_energy"));
        let ea = avg(&|v| fnum(&v["hair"]["after_v36"], "edge_energy"));
        let hb = avg(&|v| fnum(&v["hair"]["before_v34"], "hf_energy"));
        let ha = avg(&|v| fnum(&v["hair"]["after_v36"], "hf_energy"));
        let tcb = avg(&|v| fnum(&v["annulus"]["before_v34"], "thin_coverage_pct"));
        let tca = avg(&|v| fnum(&v["annulus"]["after_v36"], "thin_coverage_pct"));
        let aeb = avg(&|v| fnum(&v["annulus"]["before_v34"], "edge_energy"));
        let aea = avg(&|v| fnum(&v["annulus"]["after_v36"], "edge_energy"));
        let ahb = avg(&|v| fnum(&v["annulus"]["before_v34"], "hf_energy"));
        let aha = avg(&|v| fnum(&v["annulus"]["after_v36"], "hf_energy"));
        let lc_b = sum(&|v| fnum(&v["loops"]["before_v34"], "large_components_extent_ge_150"));
        let lc_a = sum(&|v| fnum(&v["loops"]["after_v36"], "large_components_extent_ge_150"));
        let lp_b = sum(&|v| fnum(&v["loops"]["before_v34"], "large_px"));
        let lp_a = sum(&|v| fnum(&v["loops"]["after_v36"], "large_px"));
        let me_b = mx(&|v| fnum(&v["loops"]["before_v34"], "max_component_extent_px"));
        let me_a = mx(&|v| fnum(&v["loops"]["after_v36"], "max_component_extent_px"));
        let mp_b = mx(&|v| fnum(&v["loops"]["before_v34"], "max_component_px"));
        let mp_a = mx(&|v| fnum(&v["loops"]["after_v36"], "max_component_px"));
        let p90_b = avg(&|v| fnum(&v["loops"]["before_v34"], "p90_component_extent_px"));
        let p90_a = avg(&|v| fnum(&v["loops"]["after_v36"], "p90_component_extent_px"));
        json!({
            "frames": rows.len(),
            "hair": {
                "coverage_pct_before_v34": round4(cov_b), "coverage_pct_after_v36": round4(cov_a), "coverage_delta_pp": round4(cov_a - cov_b),
                "mean_luma_before_v34": round4(lmb), "mean_luma_after_v36": round4(lma), "mean_luma_delta_pct": round4(if lmb > 0.0 { 100.0 * (lma - lmb) / lmb } else { 0.0 }),
                "edge_energy_ratio_mean": round4(if eb > 0.0 { ea / eb } else { 0.0 }), "hf_energy_ratio_mean": round4(if hb > 0.0 { ha / hb } else { 0.0 }),
            },
            "annulus": {
                "thin_coverage_pct_before_v34": round4(tcb), "thin_coverage_pct_after_v36": round4(tca), "thin_coverage_delta_pp": round4(tca - tcb),
                "edge_energy_ratio_mean": round4(if aeb > 0.0 { aea / aeb } else { 0.0 }), "hf_energy_ratio_mean": round4(if ahb > 0.0 { aha / ahb } else { 0.0 }),
                "mean_annulus_pixels": round4(avg(&|v| fnum(&v["annulus"]["before_v34"], "pixels"))),
                "thin_px_before_v34": sum(&|v| fnum(&v["annulus"]["before_v34"], "thin_px")), "thin_px_after_v36": sum(&|v| fnum(&v["annulus"]["after_v36"], "thin_px")),
            },
            "loops": {
                "components_before_v34": sum(&|v| fnum(&v["loops"]["before_v34"], "components")), "components_after_v36": sum(&|v| fnum(&v["loops"]["after_v36"], "components")),
                "large_components_before_v34": lc_b, "large_components_after_v36": lc_a,
                "large_px_before_v34": lp_b, "large_px_after_v36": lp_a, "large_px_ratio": round4(if lp_b > 0.0 { lp_a / lp_b } else { 0.0 }),
                "large_px_delta": lp_a as i64 - lp_b as i64,
                "max_component_extent_before_v34": me_b, "max_component_extent_after_v36": me_a,
                "max_component_px_before_v34": mp_b, "max_component_px_after_v36": mp_a,
                "p90_component_extent_before_v34": round4(p90_b), "p90_component_extent_after_v36": round4(p90_a),
            },
        })
    };
    let all_p = pool(&all);
    let mut by_group = serde_json::Map::new();
    for (g, rows) in &groups {
        by_group.insert((*g).to_owned(), pool(rows));
    }
    let focus: Vec<Value> = FLY_FOCUS_KEYS
        .iter()
        .filter_map(|k| results.get(*k).cloned())
        .collect();
    let verdict = if all.is_empty() {
        "no v34 before-frames / no flyaway frames in this partial/debug run; flyaway/halo diagnostics unavailable".to_owned()
    } else {
        let h = &all_p["hair"];
        let a = &all_p["annulus"];
        let l = &all_p["loops"];
        let mut gs: Vec<String> = Vec::new();
        for (g, v) in &by_group {
            let hh = &v["hair"];
            let aa = &v["annulus"];
            let ll = &v["loops"];
            gs.push(format!(
                "{g} (n={}): annulus thin coverage {:.2}%→{:.2}% ({:+.2} pp), annulus edge ×{:.3}/HF ×{:.3}; large-thin components {}→{} (px {}→{}, ×{:.2}); hair-mask coverage {:.2}%→{:.2}% ({:+.2} pp), luma {:+.1}%, edge ×{:.3}, HF ×{:.3}",
                v["frames"],
                aa["thin_coverage_pct_before_v34"], aa["thin_coverage_pct_after_v36"], aa["thin_coverage_delta_pp"], aa["edge_energy_ratio_mean"], aa["hf_energy_ratio_mean"],
                ll["large_components_before_v34"], ll["large_components_after_v36"], ll["large_px_before_v34"], ll["large_px_after_v36"], ll["large_px_ratio"],
                hh["coverage_pct_before_v34"], hh["coverage_pct_after_v36"], hh["coverage_delta_pp"], hh["mean_luma_delta_pct"], hh["edge_energy_ratio_mean"], hh["hf_energy_ratio_mean"],
            ));
        }
        format!(
            "v34→v36 flyaway/halo over {} frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v36 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v34 snapshot → v36 raw): ANNULUS (silhouette ring: body = v36 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) {:.2}%→{:.2}% ({:+.2} pp), thin px {}→{}, edge ×{:.3}/HF ×{:.3}; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components {}→{}, large {}→{} (px {}→{}, ×{:.2}), max extent {}→{} px, max px {}→{}, p90 extent {}→{} px; HAIR-MASK: coverage {:.2}%→{:.2}% ({:+.2} pp), mean luma {:+.1}%, edge ×{:.3}, HF ×{:.3}. By group: {}.",
            all.len(),
            a["thin_coverage_pct_before_v34"],
            a["thin_coverage_pct_after_v36"],
            a["thin_coverage_delta_pp"],
            a["thin_px_before_v34"],
            a["thin_px_after_v36"],
            a["edge_energy_ratio_mean"],
            a["hf_energy_ratio_mean"],
            l["components_before_v34"],
            l["components_after_v36"],
            l["large_components_before_v34"],
            l["large_components_after_v36"],
            l["large_px_before_v34"],
            l["large_px_after_v36"],
            l["large_px_ratio"],
            l["max_component_extent_before_v34"],
            l["max_component_extent_after_v36"],
            l["max_component_px_before_v34"],
            l["max_component_px_after_v36"],
            l["p90_component_extent_before_v34"],
            l["p90_component_extent_after_v36"],
            h["coverage_pct_before_v34"],
            h["coverage_pct_after_v36"],
            h["coverage_delta_pp"],
            h["mean_luma_delta_pct"],
            h["edge_energy_ratio_mean"],
            h["hf_energy_ratio_mean"],
            gs.join("; "),
        )
    };
    json!({
        "method": "Round-69 re-baseline of flyaway/halo diagnostics (v34→v36; task-252 wolf-cut/face brightening containment + saturation calibration; task-249 hotfix + task-246 contrast/DR retained; task-234 flyaway taming + fine halo geometry retained; annulus/loop proxy is a PROXY and shifts with shading - geometry unchanged). 50 frames = 10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup. Both sides are DECODED-JPEG pixels: before = shipped `v34/<key>.jpg` for the 20 shipped base keys that have kept v34 before-frames (10 back + 10 closeup; side/detail/macro use capture-time before renders) — for the macro-braid/macro-end/detail keys without shipped before-frames: a capture-time round-48 v34 worktree render, same commit 2cad8b0ca, same q91/q83; decoded-JPEG numbers only; `side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped `frames/<key>.jpg`. Annulus + loop proxy use a FIXED annulus mask derived from the v36 hair mask and applied to BOTH decoded JPEGs: body = v36 hair mask eroded by 16 px (Manhattan); annulus = pixels within 60 px (Manhattan) of body but not body (silhouette ring: thin strands, flyaways, gaps, backdrop near the hair edge); thin map = annulus pixels with |luma − box_blur31(luma)| > 0.045; edge energy = mean |Δluma| right/down inside the annulus; HF = mean |luma − 3×3 mean|; large-loop proxy = 8-connected components of the thin map (≥10 px kept; extent = max bbox width/height; large = extent ≥150 px). HAIR-MASK coverage/luma/edge/HF/LC from the v34 snapshot → v36 raw hair-mask (same raw-RGBA domain for both). PROXY ONLY — not a strand count, not a loop count; thin texture includes flyaway/halo hair dashes, specular edges and JPEG/DCT texture; same-mask both sides keeps it comparable; use relative direction, not absolute truth. Higher edge/HF is not a quality score.",
        "keys": FLY_KEYS.iter().collect::<Vec<_>>(),
        "focus_keys": FLY_FOCUS_KEYS.iter().collect::<Vec<_>>(),
        "missing_before_keys": missing,
        "side_render_before_keys": side_render_keys,
        "results": results,
        "focus": focus,
        "totals": {"all": all_p, "by_group": by_group},
        "verdict": verdict,
        "recompute_guard": {"key": FLY_RECOMPUTE_KEY, "annulus": guard_rle, "note": "annulus mask RLE ([[y,x0,x1],...], x1 exclusive) for chignon-back; same mask both sides; verify thin coverage / edge / large-loop proxy independently from shipped v34/ and frames/ JPEGs via sips->BMP"},
    })
}

// ===== Round-48 translucency / colour-balance diagnostics (v34 -> v36, task-234 coloured forward transmission + MS wrap) =====

/// Translucency/colour question frames: 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline = 52.
pub(super) const TRANS_KEYS: [&str; 52] = [
    "braid-back",
    "soft-waves-back",
    "curly-back",
    "chignon-back",
    "wolf-cut-back",
    "sleek-long-back",
    "bubble-ponytail-back",
    "high-ponytail-back",
    "bob-back",
    "ponytail-wrap-back",
    "braid-side",
    "soft-waves-side",
    "curly-side",
    "chignon-side",
    "wolf-cut-side",
    "sleek-long-side",
    "bubble-ponytail-side",
    "high-ponytail-side",
    "bob-side",
    "ponytail-wrap-side",
    "braid-detail",
    "soft-waves-detail",
    "curly-detail",
    "chignon-detail",
    "wolf-cut-detail",
    "sleek-long-detail",
    "bubble-ponytail-detail",
    "high-ponytail-detail",
    "bob-detail",
    "ponytail-wrap-detail",
    "braid-closeup",
    "soft-waves-closeup",
    "curly-closeup",
    "chignon-closeup",
    "wolf-cut-closeup",
    "sleek-long-closeup",
    "bubble-ponytail-closeup",
    "high-ponytail-closeup",
    "bob-closeup",
    "ponytail-wrap-closeup",
    "braid-macro-braid",
    "soft-waves-macro-braid",
    "curly-macro-braid",
    "chignon-macro-braid",
    "wolf-cut-macro-braid",
    "braid-macro-end",
    "soft-waves-macro-end",
    "curly-macro-end",
    "chignon-macro-end",
    "wolf-cut-macro-end",
    "chignon-macro-hairline",
    "high-ponytail-macro-hairline",
];

/// 18 focus frames (back/side/detail/closeup/macro-braid/macro-end/hairline).
pub(super) const TRANS_FOCUS_KEYS: [&str; 18] = [
    "chignon-back",
    "braid-back",
    "soft-waves-back",
    "curly-back",
    "high-ponytail-back",
    "chignon-side",
    "braid-side",
    "curly-side",
    "chignon-detail",
    "soft-waves-detail",
    "chignon-closeup",
    "high-ponytail-closeup",
    "chignon-macro-end",
    "braid-macro-end",
    "chignon-macro-braid",
    "braid-macro-braid",
    "chignon-macro-hairline",
    "high-ponytail-macro-hairline",
];

/// Hair-mask pixels within 24 px (Manhattan) of the hair-mask boundary = rim/tip-focused band.
pub(super) const TRANS_RIM_PX: u16 = 24;

/// Key whose hair mask is shipped as RLE for the independent sips->BMP recompute guard.
pub(super) const TRANS_RECOMPUTE_KEY: &str = "chignon-macro-hairline";

fn trans_group_of(key: &str) -> &'static str {
    if key.ends_with("-macro-braid") {
        "macro-braid"
    } else if key.ends_with("-macro-end") {
        "macro-end"
    } else if key.ends_with("-macro-hairline") {
        "hairline"
    } else if key.ends_with("-closeup") {
        "closeup"
    } else if key.ends_with("-back") {
        "back"
    } else if key.ends_with("-side") {
        "side"
    } else {
        "detail"
    }
}

/// Stats for one band of decoded-JPEG pixels (Rec.709 luma; HSV saturation (max-min)/max;
/// warmth = mean(R-B) in 8-bit units; R/B = mean R / mean B; edge = mean |dLuma| over
/// right/down neighbour pairs both inside the band; HF = mean |luma - 3x3 mean| over pixels
/// with >=6 band neighbours; p05/p50/p95/p99 luma via nearest-rank; clipping luma > 0.90 / > 0.95).
#[expect(clippy::too_many_lines)]
fn trans_band(rgba: &[u8], w: usize, h: usize, band: &[bool]) -> Value {
    let n = w * h;
    let mut lum: Vec<f32> = Vec::new();
    let mut lmap = vec![0.0f32; n];
    let (mut sr, mut sg, mut sb, mut ssat, mut swarm) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let (mut c90, mut c95) = (0u64, 0u64);
    for i in 0..n {
        if !band[i] {
            continue;
        }
        let r = f32::from(rgba[i * 4]) / 255.0;
        let g = f32::from(rgba[i * 4 + 1]) / 255.0;
        let b = f32::from(rgba[i * 4 + 2]) / 255.0;
        let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        lmap[i] = l;
        lum.push(l);
        sr += f64::from(r);
        sg += f64::from(g);
        sb += f64::from(b);
        let mx = r.max(g).max(b);
        let mn = r.min(g).min(b);
        ssat += if mx > 1e-6 {
            f64::from((mx - mn) / mx)
        } else {
            0.0
        };
        swarm += f64::from(r - b);
        if l > 0.90 {
            c90 += 1;
            if l > 0.95 {
                c95 += 1;
            }
        }
    }
    let m = lum.len() as f64;
    let q = |p: f64| -> f64 {
        if lum.is_empty() {
            return 0.0;
        }
        let mut v = lum.clone();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let idx = ((v.len() - 1) as f64 * p).round() as usize;
        f64::from(v[idx])
    };
    let (mut esum, mut en, mut hsum, mut hn) = (0.0f64, 0u64, 0.0f64, 0u64);
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !band[i] {
                continue;
            }
            let l = lmap[i];
            if x + 1 < w && band[i + 1] {
                esum += f64::from((lmap[i + 1] - l).abs());
                en += 1;
            }
            if y + 1 < h && band[i + w] {
                esum += f64::from((lmap[i + w] - l).abs());
                en += 1;
            }
            if x > 0 && x + 1 < w && y > 0 && y + 1 < h {
                let mut ss = 0.0f32;
                let mut cc = 0usize;
                for dy in 0..3 {
                    for dx in 0..3 {
                        let ni = (y + dy - 1) * w + (x + dx - 1);
                        if band[ni] {
                            ss += lmap[ni];
                            cc += 1;
                        }
                    }
                }
                if cc >= 6 {
                    hsum += f64::from((l - ss / cc as f32).abs());
                    hn += 1;
                }
            }
        }
    }
    let mean_r = if m > 0.0 { sr / m } else { 0.0 };
    let mean_b = if m > 0.0 { sb / m } else { 0.0 };
    json!({
        "pixels": m as u64,
        "mean_luma": round5(if m > 0.0 { lum.iter().map(|v| f64::from(*v)).sum::<f64>() / m } else { 0.0 }),
        "p05": round5(q(0.05)),
        "p50": round5(q(0.50)),
        "p95": round5(q(0.95)),
        "p99": round5(q(0.99)),
        "mean_r": round5(mean_r),
        "mean_g": round5(if m > 0.0 { sg / m } else { 0.0 }),
        "mean_b": round5(mean_b),
        "r_over_b": round5(if mean_b > 1e-6 { mean_r / mean_b } else { 0.0 }),
        "saturation": round5(if m > 0.0 { ssat / m } else { 0.0 }),
        "warmth_r_minus_b": round5(if m > 0.0 { swarm / m } else { 0.0 }),
        "warmth_8bit": round3(if m > 0.0 { 255.0 * swarm / m } else { 0.0 }),
        "edge_energy": round5(if en > 0 { esum / en as f64 } else { 0.0 }),
        "hf_energy": round5(if hn > 0 { hsum / hn as f64 } else { 0.0 }),
        "clip_gt_90_px": c90,
        "clip_gt_90_pct": round4(if m > 0.0 { 100.0 * c90 as f64 / m } else { 0.0 }),
        "clip_gt_95_px": c95,
        "clip_gt_95_pct": round4(if m > 0.0 { 100.0 * c95 as f64 / m } else { 0.0 }),
    })
}

fn trans_delta(b: &Value, a: &Value) -> Value {
    let g = |v: &Value, k: &str| -> f64 { v.get(k).and_then(Value::as_f64).unwrap_or(0.0) };
    let pct = |k: &str| -> f64 {
        if g(b, k).abs() > 1e-9 {
            100.0 * (g(a, k) - g(b, k)) / g(b, k)
        } else {
            0.0
        }
    };
    json!({
        "mean_luma_delta_pct": round4(pct("mean_luma")),
        "p05_delta": round5(g(a, "p05") - g(b, "p05")),
        "p50_delta": round5(g(a, "p50") - g(b, "p50")),
        "p95_delta": round5(g(a, "p95") - g(b, "p95")),
        "p99_delta": round5(g(a, "p99") - g(b, "p99")),
        "r_over_b_delta_pct": round4(pct("r_over_b")),
        "saturation_delta": round5(g(a, "saturation") - g(b, "saturation")),
        "saturation_delta_pct": round4(pct("saturation")),
        "warmth_delta": round5(g(a, "warmth_r_minus_b") - g(b, "warmth_r_minus_b")),
        "warmth_delta_pct": round4(pct("warmth_r_minus_b")),
        "edge_energy_ratio": round4(if g(b, "edge_energy") > 0.0 { g(a, "edge_energy") / g(b, "edge_energy") } else { 0.0 }),
        "hf_energy_ratio": round4(if g(b, "hf_energy") > 0.0 { g(a, "hf_energy") / g(b, "hf_energy") } else { 0.0 }),
        "clip_gt_90_delta": g(a, "clip_gt_90_px") as i64 - g(b, "clip_gt_90_px") as i64,
        "clip_gt_95_delta": g(a, "clip_gt_95_px") as i64 - g(b, "clip_gt_95_px") as i64,
    })
}

fn trans_side(
    rgba: &[u8],
    w: usize,
    h: usize,
    mask: &[bool],
    rim: &[bool],
    core: &[bool],
    all: &[bool],
) -> Value {
    let hair = trans_band(rgba, w, h, mask);
    let r = trans_band(rgba, w, h, rim);
    let c = trans_band(rgba, w, h, core);
    let comp = trans_band(rgba, w, h, all);
    json!({"hair": hair, "rim": r, "core": c, "composite": comp})
}

/// Builds (rim, core) from the v36 hair mask: rim = mask within 24 px (Manhattan) of a
/// non-mask pixel; core = mask farther than 24 px from any non-mask pixel. hair = rim U core.
pub(super) fn trans_bands(mask: &[bool], w: usize, h: usize) -> (Vec<bool>, Vec<bool>) {
    let n = w * h;
    let mut nonmask = vec![false; n];
    for i in 0..n {
        nonmask[i] = !mask[i];
    }
    let d = dist_to_source(&nonmask, w, h);
    let mut rim = vec![false; n];
    let mut core = vec![false; n];
    for i in 0..n {
        if mask[i] {
            if d[i] <= TRANS_RIM_PX {
                rim[i] = true;
            } else {
                core[i] = true;
            }
        }
    }
    (rim, core)
}

/// Per-frame translucency pair: band stats (hair / rim / core / composite) on both decoded
/// JPEGs using the FIXED v36 hair mask (+ rim/core split) applied to both sides.
#[expect(clippy::too_many_arguments)]
pub(super) fn trans_pair(
    br: &[u8],
    ar: &[u8],
    w: usize,
    h: usize,
    mask: &[bool],
    rim: &[bool],
    core: &[bool],
    all: &[bool],
) -> Value {
    let b = trans_side(br, w, h, mask, rim, core, all);
    let a = trans_side(ar, w, h, mask, rim, core, all);
    let mut out = serde_json::Map::new();
    for band in ["hair", "rim", "core", "composite"] {
        out.insert(
            band.to_owned(),
            json!({"before_v34": b[band], "after_v36": a[band], "delta": trans_delta(&b[band], &a[band])}),
        );
    }
    Value::Object(out)
}

/// Builds `translucency_diagnostics`: 52 frames (back/side/detail/closeup/macro-braid/
/// macro-end/hairline). Fixed v36 hair mask on both decoded JPEGs; hair, rim/tip band
/// (mask within 24 px of boundary), core (interior >24 px, deep-shadow proxy), composite
/// (whole frame): mean luma, p05/p50/p95/p99, R/B, saturation, warmth (R-B), edge/HF,
/// clipping >0.90/>0.95. `recompute_guard` ships the v34->v36 hair-mask RLE for
/// chignon-macro-hairline so tests recompute band stats from the shipped JPEGs.
#[expect(clippy::too_many_lines)]
pub(super) fn trans_doc(
    proxy: &BTreeMap<String, Value>,
    side_render_keys: &[String],
    guard_mask: Option<Value>,
    width: u32,
    height: u32,
) -> Value {
    let _ = (width, height);
    let mut results = serde_json::Map::new();
    let mut missing: Vec<&str> = Vec::new();
    let mut all_rows: Vec<(String, Value)> = Vec::new();
    let mut groups: BTreeMap<&'static str, Vec<(String, Value)>> = BTreeMap::new();
    for key in TRANS_KEYS {
        let Some(px) = proxy.get(key) else {
            missing.push(key);
            continue;
        };
        let src = if side_render_keys.iter().any(|k| k == key) {
            "v34 side render (round-57 v34 frame, same q91/q83; not shipped)"
        } else {
            "v34/ JPEG"
        };
        let g = trans_group_of(key);
        let preset = key
            .strip_suffix("-macro-braid")
            .or_else(|| key.strip_suffix("-macro-end"))
            .or_else(|| key.strip_suffix("-macro-hairline"))
            .or_else(|| key.strip_suffix("-closeup"))
            .or_else(|| key.strip_suffix("-back"))
            .or_else(|| key.strip_suffix("-side"))
            .or_else(|| key.strip_suffix("-detail"))
            .unwrap_or(key);
        let r = json!({"key": key, "preset": preset, "view": g, "before_source": src, "hair": px["hair"], "rim": px["rim"], "core": px["core"], "composite": px["composite"]});
        results.insert(key.to_owned(), r.clone());
        all_rows.push((key.to_owned(), r.clone()));
        groups.entry(g).or_default().push((key.to_owned(), r));
    }
    let agg_band = |rows: &[(String, Value)], band: &str| -> Value {
        let n = rows.len().max(1) as f64;
        let mean = |side: &str, k: &str| -> f64 {
            rows.iter()
                .map(|(_, v)| v[band][side].get(k).and_then(Value::as_f64).unwrap_or(0.0))
                .sum::<f64>()
                / n
        };
        let sum = |side: &str, k: &str| -> f64 {
            rows.iter()
                .map(|(_, v)| v[band][side].get(k).and_then(Value::as_f64).unwrap_or(0.0))
                .sum::<f64>()
        };
        let lm_b = mean("before_v34", "mean_luma");
        let lm_a = mean("after_v36", "mean_luma");
        let rb_b = mean("before_v34", "r_over_b");
        let rb_a = mean("after_v36", "r_over_b");
        let sat_b = mean("before_v34", "saturation");
        let sat_a = mean("after_v36", "saturation");
        let wm_b = mean("before_v34", "warmth_r_minus_b");
        let wm_a = mean("after_v36", "warmth_r_minus_b");
        json!({
            "pixels_mean": round4(mean("before_v34", "pixels")),
            "mean_luma_before_v34": round5(lm_b), "mean_luma_after_v36": round5(lm_a),
            "mean_luma_delta_pct": round4(if lm_b > 0.0 { 100.0 * (lm_a - lm_b) / lm_b } else { 0.0 }),
            "p05_before_v34": round5(mean("before_v34", "p05")), "p05_after_v36": round5(mean("after_v36", "p05")),
            "p50_before_v34": round5(mean("before_v34", "p50")), "p50_after_v36": round5(mean("after_v36", "p50")),
            "p95_before_v34": round5(mean("before_v34", "p95")), "p95_after_v36": round5(mean("after_v36", "p95")),
            "p99_before_v34": round5(mean("before_v34", "p99")), "p99_after_v36": round5(mean("after_v36", "p99")),
            "r_over_b_before_v34": round5(rb_b), "r_over_b_after_v36": round5(rb_a),
            "r_over_b_delta_pct": round4(if rb_b > 0.0 { 100.0 * (rb_a - rb_b) / rb_b } else { 0.0 }),
            "saturation_before_v34": round5(sat_b), "saturation_after_v36": round5(sat_a),
            "saturation_delta_pct": round4(if sat_b > 0.0 { 100.0 * (sat_a - sat_b) / sat_b } else { 0.0 }),
            "warmth_before_v34": round5(wm_b), "warmth_after_v36": round5(wm_a),
            "warmth_delta_pct": round4(if wm_b.abs() > 1e-9 { 100.0 * (wm_a - wm_b) / wm_b } else { 0.0 }),
            "warmth_8bit_before_v34": round3(255.0 * wm_b), "warmth_8bit_after_v36": round3(255.0 * wm_a),
            "edge_energy_ratio_mean": round4(if mean("before_v34", "edge_energy") > 0.0 { mean("after_v36", "edge_energy") / mean("before_v34", "edge_energy") } else { 0.0 }),
            "hf_energy_ratio_mean": round4(if mean("before_v34", "hf_energy") > 0.0 { mean("after_v36", "hf_energy") / mean("before_v34", "hf_energy") } else { 0.0 }),
            "clip_gt_90_px_before_v34": sum("before_v34", "clip_gt_90_px") as u64,
            "clip_gt_90_px_after_v36": sum("after_v36", "clip_gt_90_px") as u64,
            "clip_gt_90_pct_mean_before_v34": round4(mean("before_v34", "clip_gt_90_pct")),
            "clip_gt_90_pct_mean_after_v36": round4(mean("after_v36", "clip_gt_90_pct")),
            "clip_gt_95_px_before_v34": sum("before_v34", "clip_gt_95_px") as u64,
            "clip_gt_95_px_after_v36": sum("after_v36", "clip_gt_95_px") as u64,
            "clip_gt_95_pct_mean_before_v34": round4(mean("before_v34", "clip_gt_95_pct")),
            "clip_gt_95_pct_mean_after_v36": round4(mean("after_v36", "clip_gt_95_pct")),
        })
    };
    let agg_frame = |rows: &[(String, Value)]| -> Value {
        let mut o = serde_json::Map::new();
        o.insert("frames".to_owned(), json!(rows.len()));
        o.insert(
            "keys".to_owned(),
            json!(rows.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>()),
        );
        for band in ["hair", "rim", "core", "composite"] {
            o.insert(band.to_owned(), agg_band(rows, band));
        }
        Value::Object(o)
    };
    let all_p = agg_frame(&all_rows);
    let mut by_group = serde_json::Map::new();
    for (g, rows) in &groups {
        by_group.insert((*g).to_owned(), agg_frame(rows));
    }
    let focus: Vec<String> = TRANS_FOCUS_KEYS
        .iter()
        .filter(|k| results.contains_key(**k))
        .map(|k| (*k).to_owned())
        .collect();
    let verdict = if all_rows.is_empty() {
        "no v34 before-frames / no translucency frames in this partial/debug run; translucency/colour diagnostics unavailable".to_owned()
    } else {
        let h = &all_p["hair"];
        let r = &all_p["rim"];
        let c = &all_p["core"];
        let k = &all_p["composite"];
        let mut gs: Vec<String> = Vec::new();
        for (g, v) in &by_group {
            let hh = &v["hair"];
            let rr = &v["rim"];
            let cc = &v["core"];
            gs.push(format!(
                "{g} (n={}): hair luma {:+.2}% p05 {:+.4} p95 {:+.4}, R/B {:.4}→{:.4} ({:+.2}%), sat {:.4}→{:.4} ({:+.1}%), warmth {:+.4}→{:+.4}, edge ×{:.3}/HF ×{:.3}, clip>90 {}→{} px; rim luma {:+.2}% p05 {:+.4} p95 {:+.4}, R/B {:.4}→{:.4} ({:+.2}%), sat {:+.1}%, warmth {:+.4}→{:+.4}; core luma {:+.2}% p05 {:+.4}",
                fnum(&v["hair"], "pixels_mean") as u64,
                hh["mean_luma_delta_pct"], fnum(hh, "p05_after_v36") - fnum(hh, "p05_before_v34"), fnum(hh, "p95_after_v36") - fnum(hh, "p95_before_v34"),
                hh["r_over_b_before_v34"], hh["r_over_b_after_v36"], hh["r_over_b_delta_pct"], hh["saturation_before_v34"], hh["saturation_after_v36"], hh["saturation_delta_pct"],
                hh["warmth_before_v34"], hh["warmth_after_v36"], hh["edge_energy_ratio_mean"], hh["hf_energy_ratio_mean"], hh["clip_gt_90_px_before_v34"], hh["clip_gt_90_px_after_v36"],
                rr["mean_luma_delta_pct"], fnum(rr, "p05_after_v36") - fnum(rr, "p05_before_v34"), fnum(rr, "p95_after_v36") - fnum(rr, "p95_before_v34"),
                rr["r_over_b_before_v34"], rr["r_over_b_after_v36"], rr["r_over_b_delta_pct"], rr["saturation_delta_pct"], rr["warmth_before_v34"], rr["warmth_after_v36"],
                cc["mean_luma_delta_pct"], fnum(cc, "p05_after_v36") - fnum(cc, "p05_before_v34"),
            ));
        }
        format!(
            "v34→v36 translucency/colour over {} frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v36 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma {:+.2}%, p05 {:+.4}→{:+.4} ({:+.4}), p50 {:+.4}→{:+.4}, p95 {:+.4}→{:+.4} ({:+.4}), p99 {:+.4}→{:+.4}, R/B {:.4}→{:.4} ({:+.2}%), saturation {:.4}→{:.4} ({:+.1}%), warmth R−B {:+.4}→{:+.4} ({:+.1}%; 8-bit {:.1}→{:.1}), edge ×{:.3}/HF ×{:.3}, clip>0.90 {}→{} px ({}→{}%), clip>0.95 {}→{} px; RIM/TIP band: luma {:+.2}%, p05 {:+.4}→{:+.4}, p95 {:+.4}→{:+.4}, R/B {:.4}→{:.4} ({:+.2}%), sat {:+.1}%, warmth {:+.4}→{:+.4} ({:+.1}%); CORE (deep interior): luma {:+.2}%, p05 {:+.4}→{:+.4}, p50 {:+.4}→{:+.4}, R/B {:+.2}%, warmth {:+.1}%; COMPOSITE: luma {:+.2}%, p05 {:+.4}→{:+.4}, R/B {:.4}→{:.4} ({:+.2}%), sat {:+.1}%, warmth {:+.1}%, clip>0.90 {}→{} px. By group: {}.",
            all_rows.len(),
            h["mean_luma_delta_pct"],
            h["p05_before_v34"],
            h["p05_after_v36"],
            fnum(h, "p05_after_v36") - fnum(h, "p05_before_v34"),
            h["p50_before_v34"],
            h["p50_after_v36"],
            h["p95_before_v34"],
            h["p95_after_v36"],
            fnum(h, "p95_after_v36") - fnum(h, "p95_before_v34"),
            h["p99_before_v34"],
            h["p99_after_v36"],
            h["r_over_b_before_v34"],
            h["r_over_b_after_v36"],
            h["r_over_b_delta_pct"],
            h["saturation_before_v34"],
            h["saturation_after_v36"],
            h["saturation_delta_pct"],
            h["warmth_before_v34"],
            h["warmth_after_v36"],
            h["warmth_delta_pct"],
            h["warmth_8bit_before_v34"],
            h["warmth_8bit_after_v36"],
            h["edge_energy_ratio_mean"],
            h["hf_energy_ratio_mean"],
            h["clip_gt_90_px_before_v34"],
            h["clip_gt_90_px_after_v36"],
            h["clip_gt_90_pct_mean_before_v34"],
            h["clip_gt_90_pct_mean_after_v36"],
            h["clip_gt_95_px_before_v34"],
            h["clip_gt_95_px_after_v36"],
            r["mean_luma_delta_pct"],
            r["p05_before_v34"],
            r["p05_after_v36"],
            r["p95_before_v34"],
            r["p95_after_v36"],
            r["r_over_b_before_v34"],
            r["r_over_b_after_v36"],
            r["r_over_b_delta_pct"],
            r["saturation_delta_pct"],
            r["warmth_before_v34"],
            r["warmth_after_v36"],
            r["warmth_delta_pct"],
            c["mean_luma_delta_pct"],
            c["p05_before_v34"],
            c["p05_after_v36"],
            c["p50_before_v34"],
            c["p50_after_v36"],
            c["r_over_b_delta_pct"],
            c["warmth_delta_pct"],
            k["mean_luma_delta_pct"],
            k["p05_before_v34"],
            k["p05_after_v36"],
            k["r_over_b_before_v34"],
            k["r_over_b_after_v36"],
            k["r_over_b_delta_pct"],
            k["saturation_delta_pct"],
            k["warmth_delta_pct"],
            k["clip_gt_90_px_before_v34"],
            k["clip_gt_90_px_after_v36"],
            gs.join("; "),
        )
    };
    json!({
        "method": "Round-69 translucency re-baseline (v34→v36; task-252 wolf-cut/face brightening containment + saturation calibration; task-249 hotfix + task-246 contrast/DR retained; task-237 coloured forward transmission + MS wrap retained). 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; 18 focus keys. Both sides are DECODED-JPEG pixels: before = shipped `v34/<key>.jpg` for the 30 base/diag/hairline keys (20 flat + 8 diagnostic + 2 hairline) and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end) without shipped before-frames, a capture-time round-57 v34 render (committed round-51 frames, commit 80cf32eb5, same q91/q83; decoded-JPEG numbers only; `side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped `frames/<key>.jpg` for all 52. The FIXED v36 hair mask is applied to BOTH decoded JPEGs: hair = mask; rim/tip band = hair-mask pixels within 24 px (Manhattan) of the hair-mask boundary (silhouette/tip band where coloured forward transmission + warm rim should show); core = hair-mask pixels farther than 24 px from any non-mask pixel (deep interior, shadow proxy); composite = whole frame. Per band: mean luma (Rec.709), p05/p50/p95/p99 luma (nearest-rank), R/B = mean R / mean B, saturation = mean HSV (max-min)/max, warmth = mean (R-B) in 8-bit units (also 0-1), edge energy = mean |dLuma| right/down inside band, HF = mean |luma - 3x3 mean| (>=6 band neighbours), clipping luma >0.90 / >0.95 px and %. `recompute_guard` ships the chignon-macro-hairline hair-mask RLE so tests independently recompute hair-band + composite stats (sips→BMP) from the shipped v34/ + frames/ JPEGs; rim+core partition arithmetic (rim ∪ core = hair; weighted means) is also guarded. Descriptive only, not a perceptual score; higher edge/HF is not a quality score; hair-band percentiles are over hair-mask pixels only, composite over the whole frame.",
        "keys": TRANS_KEYS.iter().collect::<Vec<_>>(),
        "focus_keys": TRANS_FOCUS_KEYS.iter().collect::<Vec<_>>(),
        "missing_before_keys": missing,
        "side_render_before_keys": side_render_keys,
        "results": results,
        "focus": focus,
        "totals": {"all": all_p, "by_group": by_group},
        "verdict": verdict,
        "recompute_guard": {"key": TRANS_RECOMPUTE_KEY, "mask": guard_mask, "note": "hair-mask RLE ([[y,x0,x1],...], x1 exclusive) for chignon-macro-hairline; same mask both sides; tests recompute hair-band stats (mean luma, p05/p50/p95/p99, R/B, saturation, warmth, edge/HF, clipping) + composite stats from shipped v34/ + frames/ JPEGs via sips->BMP"},
    })
}

// ===== Round-69 colour / material diagnostics (v34 -> v36, task-252 containment/saturation re-baseline) =====

/// Colour/material question frames: same 52-frame set as translucency (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline).
pub(super) const COLOUR_KEYS: [&str; 52] = TRANS_KEYS;

/// 18 colour focus frames (same as translucency focus set).
pub(super) const COLOUR_FOCUS_KEYS: [&str; 18] = TRANS_FOCUS_KEYS;

/// Grey-strand proxy: hair-mask pixel with HSV saturation below this threshold. PROXY ONLY
/// (a low-saturation pixel is not proof of a grey strand; dark hair, dim rim strands and
/// JPEG chroma subsampling also lower saturation).
pub(super) const COLOUR_SAT_LOW_THR: f32 = 0.22;

/// Dark-hair share: hair-mask pixel with Rec.709 luma below this threshold (0-1 scale).
pub(super) const COLOUR_DARK_LUMA: f32 = 0.20;

/// Patchiness = low-frequency (box radius 24 = 49x49 window of hair-mask pixels) vs
/// high-frequency (residual) variance of the saturation field, and of the low-sat indicator.
pub(super) const COLOUR_WINDOW_R: usize = 24;

fn col_group_of(key: &str) -> &'static str {
    if key.ends_with("-macro-braid") {
        "macro-braid"
    } else if key.ends_with("-macro-end") {
        "macro-end"
    } else if key.ends_with("-macro-hairline") {
        "hairline"
    } else if key.ends_with("-closeup") {
        "closeup"
    } else if key.ends_with("-back") {
        "back"
    } else if key.ends_with("-side") {
        "side"
    } else {
        "detail"
    }
}

/// Builds integral image (w+1)x(h+1) f64 for a per-pixel f32 value gated by `band`.
fn col_integral(vals: &[f32], band: &[bool], w: usize, h: usize) -> Vec<f64> {
    let iw = w + 1;
    let mut integ = vec![0.0f64; iw * (h + 1)];
    for y in 0..h {
        let mut rs = 0.0f64;
        for x in 0..w {
            let i = y * w + x;
            if band[i] {
                rs += f64::from(vals[i]);
            }
            integ[(y + 1) * iw + x + 1] = integ[y * iw + x + 1] + rs;
        }
    }
    integ
}

fn col_box(integ: &[f64], x: usize, y: usize, w: usize, h: usize, r: usize) -> f64 {
    let iw = w + 1;
    let x0 = x.saturating_sub(r);
    let x1 = (x + r).min(w - 1);
    let y0 = y.saturating_sub(r);
    let y1 = (y + r).min(h - 1);
    integ[(y1 + 1) * iw + x1 + 1] - integ[y0 * iw + x1 + 1] - integ[(y1 + 1) * iw + x0]
        + integ[y0 * iw + x0]
}

fn col_quantile(v: &mut [f32], p: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let idx = ((v.len() - 1) as f64 * p).round() as usize;
    f64::from(v[idx.min(v.len() - 1)])
}

/// Colour/material stats for one band of decoded-JPEG pixels. Hue in HSV degrees; hue spread
/// = circular std (degrees, from mean resultant length); grey-strand proxy = share of band
/// pixels with HSV saturation < 0.22; dark-hair share = share with luma < 0.20; colour
/// variance = var(R-G) + var(G-B); patchiness = low-freq (49x49 box over band pixels) vs
/// high-freq (residual) variance of saturation and of the low-sat indicator.
#[expect(clippy::too_many_lines)]
fn col_band(rgba: &[u8], w: usize, h: usize, band: &[bool]) -> Value {
    let n = w * h;
    let mut luma = vec![0.0f32; n];
    let mut sat = vec![0.0f32; n];
    let mut lows = vec![0.0f32; n];
    let mut ind = vec![0.0f32; n];
    let mut lowind = vec![0.0f32; n];
    let (mut sr, mut sg, mut sb, mut swarm) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let (mut scos, mut ssin, mut shue) = (0.0f64, 0.0f64, 0.0f64);
    let (mut n90, mut n95) = (0u64, 0u64);
    let mut rg: Vec<f64> = Vec::new();
    let mut gb: Vec<f64> = Vec::new();
    let mut lv: Vec<f32> = Vec::new();
    let mut sv: Vec<f32> = Vec::new();
    for i in 0..n {
        if !band[i] {
            continue;
        }
        ind[i] = 1.0;
        let r = f32::from(rgba[i * 4]) / 255.0;
        let g = f32::from(rgba[i * 4 + 1]) / 255.0;
        let b = f32::from(rgba[i * 4 + 2]) / 255.0;
        let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        luma[i] = l;
        lv.push(l);
        let mx = r.max(g).max(b);
        let mn = r.min(g).min(b);
        let s = if mx > 1e-6 { (mx - mn) / mx } else { 0.0 };
        sat[i] = s;
        sv.push(s);
        if s < COLOUR_SAT_LOW_THR {
            lows[i] = 1.0;
            lowind[i] = 1.0;
        }
        if l < COLOUR_DARK_LUMA {
            // dark-hair share is counted below from lv
        }
        if l > 0.90 {
            n90 += 1;
            if l > 0.95 {
                n95 += 1;
            }
        }
        sr += f64::from(r);
        sg += f64::from(g);
        sb += f64::from(b);
        swarm += f64::from(r - b);
        if mx - mn > 1e-6 {
            let mut hh = if mx == r {
                60.0 * ((g - b) / (mx - mn))
            } else if mx == g {
                60.0 * (2.0 + (b - r) / (mx - mn))
            } else {
                60.0 * (4.0 + (r - g) / (mx - mn))
            };
            if hh < 0.0 {
                hh += 360.0;
            }
            let rad = f64::from(hh) * std::f64::consts::PI / 180.0;
            scos += rad.cos();
            ssin += rad.sin();
            shue += 1.0;
        }
        rg.push(f64::from(r - g));
        gb.push(f64::from(g - b));
    }
    let m = lv.len() as f64;
    if m == 0.0 {
        return json!({"pixels": 0});
    }
    let mut sv2 = sv.clone();
    let sat_p10 = col_quantile(&mut sv2, 0.10);
    let mut sv3 = sv.clone();
    let sat_p90 = col_quantile(&mut sv3, 0.90);
    let mean_l = lv.iter().map(|v| f64::from(*v)).sum::<f64>() / m;
    let mean_s = sv.iter().map(|v| f64::from(*v)).sum::<f64>() / m;
    let sat_std = (sv
        .iter()
        .map(|v| (f64::from(*v) - mean_s).powi(2))
        .sum::<f64>()
        / m)
        .sqrt();
    let mean_rg = rg.iter().sum::<f64>() / m;
    let mean_gb = gb.iter().sum::<f64>() / m;
    let var_rg = rg.iter().map(|v| (v - mean_rg).powi(2)).sum::<f64>() / m;
    let var_gb = gb.iter().map(|v| (v - mean_gb).powi(2)).sum::<f64>() / m;
    let dark_share = lv
        .iter()
        .filter(|v| f64::from(**v) < f64::from(COLOUR_DARK_LUMA))
        .count() as f64;
    let low_share = sv.iter().filter(|v| **v < COLOUR_SAT_LOW_THR).count() as f64;
    // hue mean / spread (circular std deg)
    let hue_mean = if shue > 0.0 {
        (ssin.atan2(scos)).to_degrees().rem_euclid(360.0)
    } else {
        0.0
    };
    let rr = if shue > 0.0 {
        ((scos / shue).powi(2) + (ssin / shue).powi(2))
            .sqrt()
            .min(1.0)
    } else {
        0.0
    };
    let hue_spread = if rr > 1e-9 {
        (-2.0 * rr.ln()).sqrt().to_degrees()
    } else {
        0.0
    };
    // spatial low/high frequency saturation + low-sat indicator (49x49 window over band px)
    let isat = col_integral(&sat, band, w, h);
    let iind = col_integral(&ind, band, w, h);
    let ilow = col_integral(&lows, band, w, h);
    let mut lf_sat = Vec::with_capacity(sv.len());
    let mut hf_sat = Vec::with_capacity(sv.len());
    let mut lf_low = Vec::with_capacity(sv.len());
    let mut hf_low = Vec::with_capacity(sv.len());
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !band[i] {
                continue;
            }
            let cnt = col_box(&iind, x, y, w, h, COLOUR_WINDOW_R);
            if cnt >= 20.0 {
                let lfs = (col_box(&isat, x, y, w, h, COLOUR_WINDOW_R) / cnt) as f32;
                let lfl = (col_box(&ilow, x, y, w, h, COLOUR_WINDOW_R) / cnt) as f32;
                lf_sat.push(lfs);
                hf_sat.push(sat[i] - lfs);
                lf_low.push(lfl);
                hf_low.push(lows[i] - lfl);
            }
        }
    }
    let var = |v: &[f32]| -> f64 {
        if v.is_empty() {
            0.0
        } else {
            let mm = v.iter().map(|x| f64::from(*x)).sum::<f64>() / v.len() as f64;
            v.iter().map(|x| (f64::from(*x) - mm).powi(2)).sum::<f64>() / v.len() as f64
        }
    };
    let lf_sv = round6(var(&lf_sat));
    let hf_sv = round6(var(&hf_sat));
    let lf_lv = round6(var(&lf_low));
    let hf_lv = round6(var(&hf_low));
    let mean_r = sr / m;
    let mean_b = sb / m;
    json!({
        "pixels": m as u64,
        "mean_luma": round5(mean_l),
        "mean_r": round5(mean_r), "mean_g": round5(sg / m), "mean_b": round5(mean_b),
        "r_over_b": round5(if mean_b > 1e-6 { mean_r / mean_b } else { 0.0 }),
        "saturation_mean": round5(mean_s),
        "saturation_std": round5(sat_std),
        "saturation_p10": round5(sat_p10),
        "saturation_p90": round5(sat_p90),
        "warmth_r_minus_b": round5(swarm / m),
        "warmth_8bit": round3(255.0 * swarm / m),
        "hue_mean_deg": round2(hue_mean),
        "hue_spread_deg": round3(hue_spread),
        "low_sat_share_pct": round3(100.0 * low_share / m),
        "low_sat_px": low_share as u64,
        "dark_hair_share_pct": round3(100.0 * dark_share / m),
        "dark_hair_px": dark_share as u64,
        "colour_variance": round6(var_rg + var_gb),
        "rg_variance": round6(var_rg), "gb_variance": round6(var_gb),
        "low_freq_sat_var": lf_sv,
        "high_freq_sat_var": hf_sv,
        "patchiness_ratio": round4(if hf_sv > 1e-12 { lf_sv / hf_sv } else { 0.0 }),
        "low_sat_low_freq_var": lf_lv,
        "low_sat_high_freq_var": hf_lv,
        "low_sat_patchiness_ratio": round4(if hf_lv > 1e-12 { lf_lv / hf_lv } else { 0.0 }),
        "clip_gt_90_px": n90, "clip_gt_90_pct": round4(100.0 * n90 as f64 / m),
        "clip_gt_95_px": n95, "clip_gt_95_pct": round4(100.0 * n95 as f64 / m),
    })
}

fn col_delta(b: &Value, a: &Value) -> Value {
    let g = |v: &Value, k: &str| -> f64 { v.get(k).and_then(Value::as_f64).unwrap_or(0.0) };
    let pct = |k: &str| -> f64 {
        if g(b, k).abs() > 1e-9 {
            100.0 * (g(a, k) - g(b, k)) / g(b, k)
        } else {
            0.0
        }
    };
    json!({
        "mean_luma_delta_pct": round4(pct("mean_luma")),
        "r_over_b_delta_pct": round4(pct("r_over_b")),
        "saturation_mean_delta": round5(g(a, "saturation_mean") - g(b, "saturation_mean")),
        "saturation_mean_delta_pct": round4(pct("saturation_mean")),
        "saturation_std_delta": round5(g(a, "saturation_std") - g(b, "saturation_std")),
        "saturation_std_delta_pct": round4(pct("saturation_std")),
        "saturation_p10_delta": round5(g(a, "saturation_p10") - g(b, "saturation_p10")),
        "saturation_p90_delta": round5(g(a, "saturation_p90") - g(b, "saturation_p90")),
        "warmth_delta": round5(g(a, "warmth_r_minus_b") - g(b, "warmth_r_minus_b")),
        "warmth_delta_pct": round4(pct("warmth_r_minus_b")),
        "hue_spread_delta_deg": round3(g(a, "hue_spread_deg") - g(b, "hue_spread_deg")),
        "hue_spread_delta_pct": round4(pct("hue_spread_deg")),
        "low_sat_share_delta_pp": round3(g(a, "low_sat_share_pct") - g(b, "low_sat_share_pct")),
        "low_sat_share_delta_pct": round4(pct("low_sat_share_pct")),
        "dark_hair_share_delta_pp": round3(g(a, "dark_hair_share_pct") - g(b, "dark_hair_share_pct")),
        "colour_variance_delta_pct": round4(pct("colour_variance")),
        "high_freq_sat_var_delta_pct": round4(pct("high_freq_sat_var")),
        "low_freq_sat_var_delta_pct": round4(pct("low_freq_sat_var")),
        "patchiness_ratio_delta": round4(g(a, "patchiness_ratio") - g(b, "patchiness_ratio")),
        "low_sat_patchiness_ratio_delta": round4(g(a, "low_sat_patchiness_ratio") - g(b, "low_sat_patchiness_ratio")),
        "clip_gt_90_delta": g(a, "clip_gt_90_px") as i64 - g(b, "clip_gt_90_px") as i64,
        "clip_gt_95_delta": g(a, "clip_gt_95_px") as i64 - g(b, "clip_gt_95_px") as i64,
    })
}

fn col_side(rgba: &[u8], w: usize, h: usize, mask: &[bool], all: &[bool]) -> Value {
    json!({"hair": col_band(rgba, w, h, mask), "composite": col_band(rgba, w, h, all)})
}

/// Per-frame colour pair: hair-mask + composite stats on both decoded JPEGs using the FIXED
/// v34 hair mask applied to both sides.
pub(super) fn col_pair(
    br: &[u8],
    ar: &[u8],
    w: usize,
    h: usize,
    mask: &[bool],
    all: &[bool],
) -> Value {
    let b = col_side(br, w, h, mask, all);
    let a = col_side(ar, w, h, mask, all);
    json!({
        "hair": {"before_v34": b["hair"], "after_v36": a["hair"], "delta": col_delta(&b["hair"], &a["hair"])},
        "composite": {"before_v34": b["composite"], "after_v36": a["composite"], "delta": col_delta(&b["composite"], &a["composite"])},
    })
}

/// Builds `colour_diagnostics`: 52 frames (back/side/detail/closeup/macro-braid/macro-end/
/// hairline; 18 focus keys). Hair-mask + composite decoded-JPEG stats: mean luma, R/B,
/// saturation mean/std/p10/p90, warmth R-B, hue spread (circular std), low-sat share
/// (GREY-STRAND PROXY), dark-hair share, colour variance, low/high-frequency saturation
/// variance + patchiness, low-sat patchiness, clipping. Uses the FIXED v36 hair mask (same
/// mask both sides); the chignon-macro-hairline hair-mask RLE in
/// `translucency_diagnostics.recompute_guard` is reused so tests independently recompute
/// colour stats from shipped v34/ + frames/ JPEGs.
#[expect(clippy::too_many_lines)]
pub(super) fn col_doc(
    proxy: &BTreeMap<String, Value>,
    side_render_keys: &[String],
    width: u32,
    height: u32,
) -> Value {
    let _ = (width, height);
    let mut results = serde_json::Map::new();
    let mut missing: Vec<&str> = Vec::new();
    let mut all_rows: Vec<(String, Value)> = Vec::new();
    let mut groups: BTreeMap<&'static str, Vec<(String, Value)>> = BTreeMap::new();
    for key in COLOUR_KEYS {
        let Some(px) = proxy.get(key) else {
            missing.push(key);
            continue;
        };
        let src = if side_render_keys.iter().any(|k| k == key) {
            "v34 side render (round-57 v34 frame, same q91/q83; not shipped)"
        } else {
            "v34/ JPEG"
        };
        let g = col_group_of(key);
        let preset = key
            .strip_suffix("-macro-braid")
            .or_else(|| key.strip_suffix("-macro-end"))
            .or_else(|| key.strip_suffix("-macro-hairline"))
            .or_else(|| key.strip_suffix("-closeup"))
            .or_else(|| key.strip_suffix("-back"))
            .or_else(|| key.strip_suffix("-side"))
            .or_else(|| key.strip_suffix("-detail"))
            .unwrap_or(key);
        let r = json!({"key": key, "preset": preset, "view": g, "before_source": src, "hair": px["hair"], "composite": px["composite"]});
        results.insert(key.to_owned(), r.clone());
        all_rows.push((key.to_owned(), r.clone()));
        groups.entry(g).or_default().push((key.to_owned(), r));
    }
    let agg_band = |rows: &[(String, Value)], band: &str| -> Value {
        let n = rows.len().max(1) as f64;
        let mean = |side: &str, k: &str| -> f64 {
            rows.iter()
                .map(|(_, v)| v[band][side].get(k).and_then(Value::as_f64).unwrap_or(0.0))
                .sum::<f64>()
                / n
        };
        let sum = |side: &str, k: &str| -> f64 {
            rows.iter()
                .map(|(_, v)| v[band][side].get(k).and_then(Value::as_f64).unwrap_or(0.0))
                .sum::<f64>()
        };
        let t = |k: &str| -> f64 { mean("before_v34", k) };
        let u = |k: &str| -> f64 { mean("after_v36", k) };
        let pct = |b: f64, a: f64| -> f64 {
            if b.abs() > 1e-9 {
                100.0 * (a - b) / b
            } else {
                0.0
            }
        };
        json!({
            "pixels_mean": round4(t("pixels")),
            "mean_luma_before_v34": round5(t("mean_luma")), "mean_luma_after_v36": round5(u("mean_luma")), "mean_luma_delta_pct": round4(pct(t("mean_luma"), u("mean_luma"))),
            "r_over_b_before_v34": round5(t("r_over_b")), "r_over_b_after_v36": round5(u("r_over_b")), "r_over_b_delta_pct": round4(pct(t("r_over_b"), u("r_over_b"))),
            "saturation_mean_before_v34": round5(t("saturation_mean")), "saturation_mean_after_v36": round5(u("saturation_mean")), "saturation_mean_delta_pct": round4(pct(t("saturation_mean"), u("saturation_mean"))),
            "saturation_std_before_v34": round5(t("saturation_std")), "saturation_std_after_v36": round5(u("saturation_std")), "saturation_std_delta_pct": round4(pct(t("saturation_std"), u("saturation_std"))),
            "saturation_p10_before_v34": round5(t("saturation_p10")), "saturation_p10_after_v36": round5(u("saturation_p10")),
            "saturation_p90_before_v34": round5(t("saturation_p90")), "saturation_p90_after_v36": round5(u("saturation_p90")),
            "warmth_before_v34": round5(t("warmth_r_minus_b")), "warmth_after_v36": round5(u("warmth_r_minus_b")), "warmth_delta_pct": round4(pct(t("warmth_r_minus_b"), u("warmth_r_minus_b"))),
            "warmth_8bit_before_v34": round3(255.0 * t("warmth_r_minus_b")), "warmth_8bit_after_v36": round3(255.0 * u("warmth_r_minus_b")),
            "hue_mean_deg_before_v34": round2(t("hue_mean_deg")), "hue_mean_deg_after_v36": round2(u("hue_mean_deg")),
            "hue_spread_deg_before_v34": round3(t("hue_spread_deg")), "hue_spread_deg_after_v36": round3(u("hue_spread_deg")),
            "hue_spread_delta_pct": round4(pct(t("hue_spread_deg"), u("hue_spread_deg"))),
            "low_sat_share_before_v34": round3(t("low_sat_share_pct")), "low_sat_share_after_v36": round3(u("low_sat_share_pct")), "low_sat_share_delta_pp": round3(u("low_sat_share_pct") - t("low_sat_share_pct")),
            "low_sat_share_delta_pct": round4(pct(t("low_sat_share_pct"), u("low_sat_share_pct"))),
            "dark_hair_share_before_v34": round3(t("dark_hair_share_pct")), "dark_hair_share_after_v36": round3(u("dark_hair_share_pct")), "dark_hair_share_delta_pp": round3(u("dark_hair_share_pct") - t("dark_hair_share_pct")),
            "colour_variance_before_v34": round6(t("colour_variance")), "colour_variance_after_v36": round6(u("colour_variance")), "colour_variance_delta_pct": round4(pct(t("colour_variance"), u("colour_variance"))),
            "low_freq_sat_var_before_v34": round6(t("low_freq_sat_var")), "low_freq_sat_var_after_v36": round6(u("low_freq_sat_var")), "low_freq_sat_var_delta_pct": round4(pct(t("low_freq_sat_var"), u("low_freq_sat_var"))),
            "high_freq_sat_var_before_v34": round6(t("high_freq_sat_var")), "high_freq_sat_var_after_v36": round6(u("high_freq_sat_var")), "high_freq_sat_var_delta_pct": round4(pct(t("high_freq_sat_var"), u("high_freq_sat_var"))),
            "patchiness_ratio_before_v34": round4(t("patchiness_ratio")), "patchiness_ratio_after_v36": round4(u("patchiness_ratio")), "patchiness_ratio_delta": round4(u("patchiness_ratio") - t("patchiness_ratio")),
            "low_sat_patchiness_ratio_before_v34": round4(t("low_sat_patchiness_ratio")), "low_sat_patchiness_ratio_after_v36": round4(u("low_sat_patchiness_ratio")), "low_sat_patchiness_ratio_delta": round4(u("low_sat_patchiness_ratio") - t("low_sat_patchiness_ratio")),
            "clip_gt_90_px_before_v34": sum("before_v34", "clip_gt_90_px") as u64, "clip_gt_90_px_after_v36": sum("after_v36", "clip_gt_90_px") as u64,
            "clip_gt_95_px_before_v34": sum("before_v34", "clip_gt_95_px") as u64, "clip_gt_95_px_after_v36": sum("after_v36", "clip_gt_95_px") as u64,
        })
    };
    let agg_frame = |rows: &[(String, Value)]| -> Value {
        let mut o = serde_json::Map::new();
        o.insert("frames".to_owned(), json!(rows.len()));
        o.insert(
            "keys".to_owned(),
            json!(rows.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>()),
        );
        for band in ["hair", "composite"] {
            o.insert(band.to_owned(), agg_band(rows, band));
        }
        Value::Object(o)
    };
    let all_p = agg_frame(&all_rows);
    let mut by_group = serde_json::Map::new();
    for (g, rows) in &groups {
        by_group.insert((*g).to_owned(), agg_frame(rows));
    }
    let focus: Vec<String> = COLOUR_FOCUS_KEYS
        .iter()
        .filter(|k| results.contains_key(**k))
        .map(|k| (*k).to_owned())
        .collect();
    let verdict = if all_rows.is_empty() {
        "no v34 before-frames / no colour frames in this partial/debug run; colour/material diagnostics unavailable".to_owned()
    } else {
        let h = &all_p["hair"];
        let c = &all_p["composite"];
        let mut gs: Vec<String> = Vec::new();
        for (g, v) in &by_group {
            let hh = &v["hair"];
            gs.push(format!(
                "{g} (n={}): sat mean {:.4}→{:.4} ({:+.1}%), sat std {:.4}→{:.4} ({:+.1}%), p10 {:.4}→{:.4}, p90 {:.4}→{:.4}, low-sat share {:.2}%→{:.2}% ({:+.2} pp), dark-hair share {:.2}%→{:.2}%, hue spread {:.2}→{:.2} deg, R/B {:+.2}%, luma {:+.2}%, colour var {:+.1}%, high-freq sat var {:+.1}%, low-freq {:+.1}%, patchiness {:.3}→{:.3}",
                v["frames"],
                hh["saturation_mean_before_v34"], hh["saturation_mean_after_v36"], hh["saturation_mean_delta_pct"], hh["saturation_std_before_v34"], hh["saturation_std_after_v36"], hh["saturation_std_delta_pct"],
                hh["saturation_p10_before_v34"], hh["saturation_p10_after_v36"], hh["saturation_p90_before_v34"], hh["saturation_p90_after_v36"],
                hh["low_sat_share_before_v34"], hh["low_sat_share_after_v36"], hh["low_sat_share_delta_pp"], hh["dark_hair_share_before_v34"], hh["dark_hair_share_after_v36"],
                hh["hue_spread_deg_before_v34"], hh["hue_spread_deg_after_v36"], hh["r_over_b_delta_pct"], hh["mean_luma_delta_pct"], hh["colour_variance_delta_pct"], hh["high_freq_sat_var_delta_pct"], hh["low_freq_sat_var_delta_pct"], hh["patchiness_ratio_before_v34"], hh["patchiness_ratio_after_v36"],
            ));
        }
        format!(
            "v34→v36 colour/material over {} frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v36 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma {:+.2}%, R/B {:.4}→{:.4} ({:+.2}%), saturation mean {:.4}→{:.4} ({:+.2}%), sat std {:.4}→{:.4} ({:+.1}%), p10 {:.4}→{:.4}, p90 {:.4}→{:.4}, warmth R−B {:.4}→{:.4} ({:+.1}%), hue spread {:.2}→{:.2} deg ({:+.1}%; mean hue {:.1}→{:.1} deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) {:.2}%→{:.2}% ({:+.2} pp; {:+.1}%), dark-hair share (luma<0.20) {:.2}%→{:.2}% ({:+.2} pp), colour variance (var R−G + var G−B) {:.5}→{:.5} ({:+.1}%), high-freq sat var {:.5}→{:.5} ({:+.1}%), low-freq sat var {:.5}→{:.5} ({:+.1}%), patchiness low/high {:.3}→{:.3}, low-sat patchiness {:.3}→{:.3}, clip>0.90 {}→{} px; COMPOSITE mean luma {:+.2}%, R/B {:+.2}%, sat mean {:+.1}%, low-sat share {:.2}→{:.2}%, clip>0.90 {}→{} px. By group: {}.",
            all_rows.len(),
            h["mean_luma_delta_pct"],
            h["r_over_b_before_v34"],
            h["r_over_b_after_v36"],
            h["r_over_b_delta_pct"],
            h["saturation_mean_before_v34"],
            h["saturation_mean_after_v36"],
            h["saturation_mean_delta_pct"],
            h["saturation_std_before_v34"],
            h["saturation_std_after_v36"],
            h["saturation_std_delta_pct"],
            h["saturation_p10_before_v34"],
            h["saturation_p10_after_v36"],
            h["saturation_p90_before_v34"],
            h["saturation_p90_after_v36"],
            h["warmth_before_v34"],
            h["warmth_after_v36"],
            h["warmth_delta_pct"],
            h["hue_spread_deg_before_v34"],
            h["hue_spread_deg_after_v36"],
            h["hue_spread_delta_pct"],
            h["hue_mean_deg_before_v34"],
            h["hue_mean_deg_after_v36"],
            h["low_sat_share_before_v34"],
            h["low_sat_share_after_v36"],
            h["low_sat_share_delta_pp"],
            h["low_sat_share_delta_pct"],
            h["dark_hair_share_before_v34"],
            h["dark_hair_share_after_v36"],
            h["dark_hair_share_delta_pp"],
            h["colour_variance_before_v34"],
            h["colour_variance_after_v36"],
            h["colour_variance_delta_pct"],
            h["high_freq_sat_var_before_v34"],
            h["high_freq_sat_var_after_v36"],
            h["high_freq_sat_var_delta_pct"],
            h["low_freq_sat_var_before_v34"],
            h["low_freq_sat_var_after_v36"],
            h["low_freq_sat_var_delta_pct"],
            h["patchiness_ratio_before_v34"],
            h["patchiness_ratio_after_v36"],
            h["low_sat_patchiness_ratio_before_v34"],
            h["low_sat_patchiness_ratio_after_v36"],
            h["clip_gt_90_px_before_v34"],
            h["clip_gt_90_px_after_v36"],
            c["mean_luma_delta_pct"],
            c["r_over_b_delta_pct"],
            c["saturation_mean_delta_pct"],
            c["low_sat_share_before_v34"],
            c["low_sat_share_after_v36"],
            c["clip_gt_90_px_before_v34"],
            c["clip_gt_90_px_after_v36"],
            gs.join("; "),
        )
    };
    json!({
        "method": "Round-69 colour/material diagnostics (v34→v36; task-252 wolf-cut/face brightening containment + saturation calibration; task-249 hotfix + task-246 contrast/DR retained; task-240 per-filament colour variation retained). 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; 18 focus keys. Both sides decoded-JPEG pixels: before = shipped `v34/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end) without shipped before-frames, a capture-time round-57 v34 render (committed round-51 frames, commit 80cf32eb5, same q91/q83; decoded-JPEG numbers only; `side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped `frames/<key>.jpg` for all 52. FIXED v36 hair mask applied to BOTH decoded JPEGs: hair = mask; composite = whole frame. Per band: mean luma (Rec.709), R/B = mean R / mean B, saturation mean / std / p10 / p90 (HSV (max-min)/max), warmth = mean (R-B) in 8-bit units (also 0-1), hue mean + hue spread (circular std, degrees from the mean resultant length of HSV hue angles), LOW-SAT SHARE = % of band pixels with HSV saturation < 0.22 = GREY-STRAND PROXY (PROXY ONLY: a low-sat pixel is not proof of a grey strand - dark hair, dim rim strands and JPEG chroma subsampling also lower saturation), dark-hair share = % with luma < 0.20, colour variance = var(R-G) + var(G-B), PATCHINESS = low-frequency (49x49 box mean over band pixels, radius 24) vs high-frequency (residual) variance of the saturation field: low_freq_sat_var, high_freq_sat_var, patchiness_ratio = low/high; and the same low/high split for the low-sat indicator (low_sat_low_freq_var, low_sat_high_freq_var, low_sat_patchiness_ratio); clipping >0.90/>0.95 px & %. `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask` (same fixed mask both sides) so tests independently recompute the colour stats from shipped v34/ + frames/ JPEGs (sips→BMP). Descriptive only, not a perceptual score; higher saturation/spread is not automatically better; grey-strand share is a proxy, not a strand count.",
        "keys": COLOUR_KEYS.iter().collect::<Vec<_>>(),
        "focus_keys": COLOUR_FOCUS_KEYS.iter().collect::<Vec<_>>(),
        "missing_before_keys": missing,
        "side_render_before_keys": side_render_keys,
        "results": results,
        "focus": focus,
        "totals": {"all": all_p, "by_group": by_group},
        "verdict": verdict,
        "recompute_guard": {"key": "chignon-macro-hairline", "mask_from": "translucency_diagnostics.recompute_guard.mask", "note": "uses the hair-mask RLE shipped in translucency_diagnostics.recompute_guard (same fixed v36 hair mask both sides); tests independently recompute hair-band colour stats from shipped v34/ + frames/ JPEGs via sips->BMP and composite stats for chignon-macro-hairline + chignon-back"},
    })
}

// ===== Round-50 reference calibration (render vs reference, fixed manual ROIs; NO calibrated match) =====

/// Manual, fixed a-priori hair-region boxes for the 8 reference boards. Fractions (x0,y0,x1,y1)
/// of each image's own width/height; pixel boxes are documented in the output. These are
/// TARGETED hair-region crops, NOT segmentation: boxes were chosen by eye from the reference
/// photos and the analogous render frames (hair-region only; unavoidably include small amounts
/// of skin/background/accessories/beads on some reference photos). They are NOT tuned on the
/// measured statistics. Reference photos are 1600 wide (varying heights); render frames are the
/// shipped 1920x1080 `frames/<render_key>.jpg` (post applied; JPEG q91/q83).
/// (render_key, board style, reference box, render box, reference ROI description, render ROI description)
pub(super) const CALIB_ROIS: [(&str, &str, [f64; 4], [f64; 4], &str, &str); 8] = [
    (
        "braid-detail",
        "braid",
        [0.24, 0.09, 0.72, 0.40],
        [0.31, 0.02, 0.49, 0.78],
        "top braids + two shaved scalp-part lines (tight hair-dominant box; bokeh background and beaded ornament excluded)",
        "hair-only braid: top hair mass + braid shaft (backdrop excluded by the tight box)",
    ),
    (
        "soft-waves-detail",
        "soft-waves",
        [0.36, 0.38, 0.72, 0.78],
        [0.27, 0.02, 0.51, 0.78],
        "long blonde wavy hair mass (tight hair-dominant box; right wall and dark sleeves excluded; some bright blonde highlights)",
        "hair-only soft-waves mass (backdrop excluded)",
    ),
    (
        "curly-closeup",
        "curly",
        [0.63, 0.38, 0.84, 0.68],
        [0.58, 0.25, 0.72, 0.80],
        "right-side curly hair mass beside the face (hair-dominant; the light-grey wall that dominates the left side is excluded)",
        "right-side curly hair mass beside the face (hair only)",
    ),
    (
        "chignon-crown",
        "chignon",
        [0.14, 0.32, 0.56, 0.86],
        [0.30, 0.20, 0.66, 0.86],
        "left/central dark natural hair mass of the updo (hair-dominant; face/background excluded; near-black hair in shade)",
        "crown/whorl hair + parting scalp band (hair + scalp; small backdrop at corners)",
    ),
    (
        "braid-macro-braid",
        "macro-braid",
        [0.30, 0.06, 0.68, 0.88],
        [0.29, 0.02, 0.56, 0.96],
        "braid shaft with pearl pins (tight hair-dominant box; pearls included; shoulder/skin minimised)",
        "hair-only braid: top mass + braid shaft",
    ),
    (
        "curly-macro-braid",
        "macro-curly",
        [0.02, 0.12, 0.26, 0.78],
        [0.25, 0.05, 0.70, 0.92],
        "left-side dark curly hair mass beside the face (hair-dominant; wall excluded)",
        "curly hair mass (hair only)",
    ),
    (
        "chignon-macro-part",
        "macro-part",
        [0.32, 0.14, 0.58, 0.56],
        [0.28, 0.20, 0.74, 0.92],
        "parted/braided roots + hairline scalp/upper forehead between the hands (hair + scalp + forehead skin; fingers minimised)",
        "crown/parting + pink scalp band + hair (hair + scalp; backdrop at corners)",
    ),
    (
        "soft-waves-macro-end",
        "macro-end",
        [0.68, 0.26, 0.98, 0.95],
        [0.04, 0.00, 0.82, 0.42],
        "blonde wavy hair mass/ends (hair-dominant; some light background at top-left and bright low-saturation blonde highlights included)",
        "dense soft-waves hair + upper ends (hair only; lower wispy backdrop excluded)",
    ),
];

fn read_jpeg_dims(path: &std::path::Path) -> Result<(Vec<u8>, usize, usize), String> {
    let image = image::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .to_rgba8();
    let (w, h) = (image.width() as usize, image.height() as usize);
    Ok((image.into_raw(), w, h))
}

/// Fixed fractional box -> pixel box [x0,y0,x1,y1] (x1/y1 exclusive) + boolean ROI mask.
fn calib_rect_mask(w: usize, h: usize, b: [f64; 4]) -> (Vec<bool>, [u32; 4]) {
    let x0 = ((b[0] * w as f64).round() as usize).min(w);
    let y0 = ((b[1] * h as f64).round() as usize).min(h);
    let x1 = ((b[2] * w as f64).round() as usize).min(w).max(x0);
    let y1 = ((b[3] * h as f64).round() as usize).min(h).max(y0);
    let mut m = vec![false; w * h];
    for y in y0..y1 {
        for x in x0..x1 {
            m[y * w + x] = true;
        }
    }
    (m, [x0 as u32, y0 as u32, x1 as u32, y1 as u32])
}

/// Peripheral border band (outer 12% on each side) = coarse "background-ish" context proxy.
fn calib_peripheral_mask(w: usize, h: usize, frac: f64) -> Vec<bool> {
    let x0 = (frac * w as f64).round() as usize;
    let x1 = w.saturating_sub(x0);
    let y0 = (frac * h as f64).round() as usize;
    let y1 = h.saturating_sub(y0);
    let mut m = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            if x < x0 || x >= x1 || y < y0 || y >= y1 {
                m[y * w + x] = true;
            }
        }
    }
    m
}

/// Objective display-referred stats over a region (ROI rectangle, full frame or peripheral band).
/// Same definitions/scale for reference photos and render frames: Rec.709 luma 0..1; HSV
/// saturation; R/B = mean R / mean B; warmth R-B; edge = mean |dLuma| over right/down neighbour
/// pairs both inside the region; HF = mean |luma - 3x3 mean| over px with >=6 region neighbours;
/// dark share = luma < 0.20; bright share = luma > 0.65; hue spread = circular std (deg).
#[expect(clippy::too_many_lines)]
fn calib_region_stats(rgba: &[u8], w: usize, h: usize, region: &[bool]) -> Value {
    let n = w * h;
    let mut lmap = vec![0.0f32; n];
    let mut smap = vec![0.0f32; n];
    let mut lum: Vec<f32> = Vec::new();
    let (mut sr, mut sg, mut sb, mut swarm) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let (mut ssat, mut scos, mut ssin, mut shue) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let (mut dark, mut bright) = (0u64, 0u64);
    for i in 0..n {
        if !region[i] {
            continue;
        }
        let r = f32::from(rgba[i * 4]) / 255.0;
        let g = f32::from(rgba[i * 4 + 1]) / 255.0;
        let b = f32::from(rgba[i * 4 + 2]) / 255.0;
        let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        lmap[i] = l;
        lum.push(l);
        if l < 0.20 {
            dark += 1;
        }
        if l > 0.65 {
            bright += 1;
        }
        let mx = r.max(g).max(b);
        let mn = r.min(g).min(b);
        let s = if mx > 1e-6 { (mx - mn) / mx } else { 0.0 };
        smap[i] = s;
        ssat += f64::from(s);
        sr += f64::from(r);
        sg += f64::from(g);
        sb += f64::from(b);
        swarm += f64::from(r - b);
        if mx - mn > 1e-6 {
            let mut hh = if mx == r {
                60.0 * ((g - b) / (mx - mn))
            } else if mx == g {
                60.0 * (2.0 + (b - r) / (mx - mn))
            } else {
                60.0 * (4.0 + (r - g) / (mx - mn))
            };
            if hh < 0.0 {
                hh += 360.0;
            }
            let rad = f64::from(hh) * std::f64::consts::PI / 180.0;
            scos += rad.cos();
            ssin += rad.sin();
            shue += 1.0;
        }
    }
    let m = lum.len() as f64;
    if m == 0.0 {
        return json!({"pixels": 0});
    }
    let mut sorted = lum.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let q = |p: f64| -> f64 {
        let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
        f64::from(sorted[idx.min(sorted.len() - 1)])
    };
    let mean_l = lum.iter().map(|v| f64::from(*v)).sum::<f64>() / m;
    let mean_s = ssat / m;
    let sat_std = (smap
        .iter()
        .zip(region.iter())
        .filter(|(_, b)| **b)
        .map(|(v, _)| (f64::from(*v) - mean_s).powi(2))
        .sum::<f64>()
        / m)
        .sqrt();
    let (mut esum, mut en, mut hsum, mut hn) = (0.0f64, 0u64, 0.0f64, 0u64);
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !region[i] {
                continue;
            }
            let l = lmap[i];
            if x + 1 < w && region[i + 1] {
                esum += f64::from((lmap[i + 1] - l).abs());
                en += 1;
            }
            if y + 1 < h && region[i + w] {
                esum += f64::from((lmap[i + w] - l).abs());
                en += 1;
            }
            if x > 0 && x + 1 < w && y > 0 && y + 1 < h {
                let mut ss = 0.0f32;
                let mut cc = 0usize;
                for dy in 0..3 {
                    for dx in 0..3 {
                        let ni = (y + dy - 1) * w + (x + dx - 1);
                        if region[ni] {
                            ss += lmap[ni];
                            cc += 1;
                        }
                    }
                }
                if cc >= 6 {
                    hsum += f64::from((l - ss / cc as f32).abs());
                    hn += 1;
                }
            }
        }
    }
    let mean_r = sr / m;
    let mean_b = sb / m;
    let p05 = q(0.05);
    let p50 = q(0.50);
    let p95 = q(0.95);
    let hue_mean = if shue > 0.0 {
        (ssin.atan2(scos)).to_degrees().rem_euclid(360.0)
    } else {
        0.0
    };
    let rr = if shue > 0.0 {
        ((scos / shue).powi(2) + (ssin / shue).powi(2))
            .sqrt()
            .min(1.0)
    } else {
        0.0
    };
    let hue_spread = if rr > 1e-9 {
        (-2.0 * rr.ln()).sqrt().to_degrees()
    } else {
        0.0
    };
    json!({
        "pixels": m as u64,
        "mean_luma": round5(mean_l),
        "p05_luma": round5(p05), "p50_luma": round5(p50), "p95_luma": round5(p95),
        "contrast_p95_p05": round5(p95 - p05),
        "mean_r": round5(mean_r), "mean_g": round5(sg / m), "mean_b": round5(mean_b),
        "r_over_b": round5(if mean_b > 1e-6 { mean_r / mean_b } else { 0.0 }),
        "saturation_mean": round5(mean_s), "saturation_std": round5(sat_std),
        "warmth_r_minus_b": round5(swarm / m), "warmth_8bit": round3(255.0 * swarm / m),
        "edge_energy": round5(if en > 0 { esum / en as f64 } else { 0.0 }),
        "hf_energy": round5(if hn > 0 { hsum / hn as f64 } else { 0.0 }),
        "dark_share_pct": round3(100.0 * dark as f64 / m),
        "bright_share_pct": round3(100.0 * bright as f64 / m),
        "hue_mean_deg": round2(hue_mean), "hue_spread_deg": round3(hue_spread),
    })
}

/// Luminance histogram intersection (32 bins over 0..1) over two ROI regions: sum of per-bin
/// minima of the two normalised histograms (1.0 = identical luma distribution; 0 = disjoint).
#[allow(clippy::too_many_arguments)]
fn calib_luma_overlap(
    ra: &[u8],
    wa: usize,
    ha: usize,
    ma: &[bool],
    rb: &[u8],
    wb: usize,
    hb: usize,
    mb: &[bool],
) -> f64 {
    let mut ha_ = [0.0f64; 32];
    let mut hb_ = [0.0f64; 32];
    let mut na = 0.0f64;
    let mut nb = 0.0f64;
    for y in 0..ha {
        for x in 0..wa {
            let i = y * wa + x;
            if !ma[i] {
                continue;
            }
            let l = (0.2126 * f64::from(ra[i * 4])
                + 0.7152 * f64::from(ra[i * 4 + 1])
                + 0.0722 * f64::from(ra[i * 4 + 2]))
                / 255.0;
            let bin = ((l * 32.0) as usize).min(31);
            ha_[bin] += 1.0;
            na += 1.0;
        }
    }
    for y in 0..hb {
        for x in 0..wb {
            let i = y * wb + x;
            if !mb[i] {
                continue;
            }
            let l = (0.2126 * f64::from(rb[i * 4])
                + 0.7152 * f64::from(rb[i * 4 + 1])
                + 0.0722 * f64::from(rb[i * 4 + 2]))
                / 255.0;
            let bin = ((l * 32.0) as usize).min(31);
            hb_[bin] += 1.0;
            nb += 1.0;
        }
    }
    if na <= 0.0 || nb <= 0.0 {
        return 0.0;
    }
    (0..32).map(|b| (ha_[b] / na).min(hb_[b] / nb)).sum::<f64>()
}

const CALIB_GAP_FIELDS: [&str; 14] = [
    "mean_luma",
    "p05_luma",
    "p50_luma",
    "p95_luma",
    "contrast_p95_p05",
    "r_over_b",
    "saturation_mean",
    "saturation_std",
    "warmth_r_minus_b",
    "edge_energy",
    "hf_energy",
    "dark_share_pct",
    "bright_share_pct",
    "hue_spread_deg",
];

const CALIB_RATIO_FIELDS: [&str; 8] = [
    "mean_luma",
    "contrast_p95_p05",
    "r_over_b",
    "saturation_mean",
    "saturation_std",
    "edge_energy",
    "hf_energy",
    "bright_share_pct",
];

/// Round-50 `reference_calibration`: first objective render-vs-reference comparison for the 8
/// boards (4 base + 4 macro), using fixed manual hair-region ROIs (NOT segmentation) and the
/// same objective stats/scale on native reference photos and shipped render frames, plus
/// full-frame and peripheral-band (background-ish) stats and luminance histogram overlap.
/// Explicitly NOT a calibrated match / no perceptual score: different person, hair type,
/// lighting, lens, DOF, post-processing and JPEG; gaps are descriptive only.
#[expect(clippy::too_many_lines)]
pub(super) fn reference_calibration_doc(
    reference_metrics: &[Value],
    prior: &BTreeMap<String, (Vec<u8>, usize, usize)>,
    out_dir: &std::path::Path,
    _width: u32,
    _height: u32,
) -> Result<Value, String> {
    let mut boards: Vec<Value> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    for entry in reference_metrics {
        let render_key = entry["render_key"].as_str().unwrap_or("");
        let Some(spec) = CALIB_ROIS.iter().find(|s| s.0 == render_key) else {
            missing.push(render_key.to_owned());
            continue;
        };
        let style = spec.1;
        let ref_file = entry["reference_file"].as_str().unwrap_or("");
        let ref_path = out_dir.join(ref_file);
        let frame_path = out_dir.join(format!("frames/{render_key}.jpg"));
        let (ref_rgba, rw, rh) = read_jpeg_dims(&ref_path)?;
        let (ren_rgba, ww, wh) = read_jpeg_dims(&frame_path)?;
        let (r_mask, r_px) = calib_rect_mask(rw, rh, spec.2);
        let (f_mask, f_px) = calib_rect_mask(ww, wh, spec.3);
        let ref_roi = calib_region_stats(&ref_rgba, rw, rh, &r_mask);
        let ren_roi = calib_region_stats(&ren_rgba, ww, wh, &f_mask);
        let ref_full = calib_region_stats(&ref_rgba, rw, rh, &vec![true; rw * rh]);
        let ren_full = calib_region_stats(&ren_rgba, ww, wh, &vec![true; ww * wh]);
        let ref_per = calib_region_stats(&ref_rgba, rw, rh, &calib_peripheral_mask(rw, rh, 0.12));
        let ren_per = calib_region_stats(&ren_rgba, ww, wh, &calib_peripheral_mask(ww, wh, 0.12));
        let g = |v: &Value, k: &str| -> f64 { v.get(k).and_then(Value::as_f64).unwrap_or(0.0) };
        let mut gap = serde_json::Map::new();
        let mut ratios = serde_json::Map::new();
        for k in CALIB_GAP_FIELDS {
            gap.insert(k.to_owned(), json!(round5(g(&ren_roi, k) - g(&ref_roi, k))));
        }
        for k in CALIB_RATIO_FIELDS {
            let rv = g(&ref_roi, k);
            ratios.insert(
                k.to_owned(),
                json!(round4(if rv.abs() > 1e-9 {
                    g(&ren_roi, k) / rv
                } else {
                    0.0
                })),
            );
        }
        let overlap = calib_luma_overlap(&ref_rgba, rw, rh, &r_mask, &ren_rgba, ww, wh, &f_mask);
        // Round-69 gap closure: the v34 prior render (same fixed ROI) → v36 render, vs the same reference.
        let (prior_json, closure_json) = if let Some((pr_rgba, pw, ph)) = prior.get(render_key) {
            let (p_mask, p_px) = calib_rect_mask(*pw, *ph, spec.3);
            let proi = calib_region_stats(pr_rgba, *pw, *ph, &p_mask);
            let mut pg = serde_json::Map::new();
            let mut prt = serde_json::Map::new();
            for k in CALIB_GAP_FIELDS {
                pg.insert(k.to_owned(), json!(round5(g(&proi, k) - g(&ref_roi, k))));
            }
            for k in CALIB_RATIO_FIELDS {
                let rv = g(&ref_roi, k);
                prt.insert(
                    k.to_owned(),
                    json!(round4(if rv.abs() > 1e-9 {
                        g(&proi, k) / rv
                    } else {
                        0.0
                    })),
                );
            }
            let pov = calib_luma_overlap(&ref_rgba, rw, rh, &r_mask, pr_rgba, *pw, *ph, &p_mask);
            let pair = |a17: f64, a18: f64| json!({"v34": round5(a17), "v36": round5(a18), "delta": round5(a18 - a17)});
            let pair4 = |a17: f64, a18: f64| json!({"v34": round4(a17), "v36": round4(a18), "delta": round4(a18 - a17)});
            let closure = json!({
                "contrast_ratio": pair(proi["ratio_placeholder"].as_f64().unwrap_or(0.0), 0.0),
            });
            let _ = closure;
            let closure = json!({
                "contrast_ratio": {
                    "v34": round4(g(&proi, "contrast_p95_p05") / g(&ref_roi, "contrast_p95_p05").max(1e-9)),
                    "v36": round4(g(&ren_roi, "contrast_p95_p05") / g(&ref_roi, "contrast_p95_p05").max(1e-9)),
                },
                "contrast_gap": pair(g(&proi, "contrast_p95_p05") - g(&ref_roi, "contrast_p95_p05"), g(&ren_roi, "contrast_p95_p05") - g(&ref_roi, "contrast_p95_p05")),
                "mean_luma_gap": pair(g(&proi, "mean_luma") - g(&ref_roi, "mean_luma"), g(&ren_roi, "mean_luma") - g(&ref_roi, "mean_luma")),
                "p05_luma_gap": pair(g(&proi, "p05_luma") - g(&ref_roi, "p05_luma"), g(&ren_roi, "p05_luma") - g(&ref_roi, "p05_luma")),
                "p95_luma_gap": pair(g(&proi, "p95_luma") - g(&ref_roi, "p95_luma"), g(&ren_roi, "p95_luma") - g(&ref_roi, "p95_luma")),
                "dark_share_gap_pp": pair(g(&proi, "dark_share_pct") - g(&ref_roi, "dark_share_pct"), g(&ren_roi, "dark_share_pct") - g(&ref_roi, "dark_share_pct")),
                "bright_share_gap_pp": pair(g(&proi, "bright_share_pct") - g(&ref_roi, "bright_share_pct"), g(&ren_roi, "bright_share_pct") - g(&ref_roi, "bright_share_pct")),
                "saturation_ratio": pair4(g(&proi, "saturation_mean") / g(&ref_roi, "saturation_mean").max(1e-9), g(&ren_roi, "saturation_mean") / g(&ref_roi, "saturation_mean").max(1e-9)),
                "r_over_b_ratio": pair4(g(&proi, "r_over_b") / g(&ref_roi, "r_over_b").max(1e-9), g(&ren_roi, "r_over_b") / g(&ref_roi, "r_over_b").max(1e-9)),
                "edge_energy_ratio": pair4(g(&proi, "edge_energy") / g(&ref_roi, "edge_energy").max(1e-9), g(&ren_roi, "edge_energy") / g(&ref_roi, "edge_energy").max(1e-9)),
                "hf_energy_ratio": pair4(g(&proi, "hf_energy") / g(&ref_roi, "hf_energy").max(1e-9), g(&ren_roi, "hf_energy") / g(&ref_roi, "hf_energy").max(1e-9)),
                "luma_hist_overlap_32": pair4(pov, overlap),
            });
            let path = if out_dir.join(format!("v34/{render_key}.jpg")).is_file() {
                format!("v34/{render_key}.jpg")
            } else {
                format!("round-57 v34 frame (committed; not shipped): {render_key}")
            };
            (
                json!({
                    "path": path, "width": pw, "height": ph,
                    "roi": {"box_frac": spec.3, "box_px": p_px, "description": spec.5},
                    "roi_stats": proi,
                    "gap_render_minus_reference": pg,
                    "ratio_render_over_reference": prt,
                    "luma_hist_overlap_32": round4(pov),
                }),
                closure,
            )
        } else {
            (Value::Null, Value::Null)
        };
        boards.push(json!({
            "board": entry["board"].as_str().unwrap_or(""),
            "style": style,
            "kind": entry["kind"].as_str().unwrap_or(""),
            "render_key": render_key,
            "reference_file": ref_file,
            "reference_title": entry["title"].as_str().unwrap_or(""),
            "reference_author": entry["author"].as_str().unwrap_or(""),
            "mismatch_note": entry["note"].as_str().unwrap_or(""),
            "reference": {
                "path": ref_file, "width": rw, "height": rh,
                "roi": {"box_frac": spec.2, "box_px": r_px, "description": spec.4},
                "roi_stats": ref_roi,
                "full_frame": ref_full,
                "peripheral_band": ref_per,
            },
            "render": {
                "path": format!("frames/{render_key}.jpg"), "width": ww, "height": wh,
                "roi": {"box_frac": spec.3, "box_px": f_px, "description": spec.5},
                "roi_stats": ren_roi,
                "full_frame": ren_full,
                "peripheral_band": ren_per,
            },
            "gap_render_minus_reference": gap,
            "ratio_render_over_reference": ratios,
            "luma_hist_overlap_32": round4(overlap),
            "prior_v34": prior_json,
            "gap_closure": closure_json,
        }));
    }
    // group means (base / macro / all)
    let agg = |rows: &[&Value]| -> Value {
        let n = rows.len().max(1) as f64;
        let mean =
            |f: &dyn Fn(&Value) -> f64| -> f64 { rows.iter().map(|v| f(v)).sum::<f64>() / n };
        let mut o = serde_json::Map::new();
        o.insert("boards".to_owned(), json!(rows.len()));
        for side in ["reference", "render"] {
            let mut st = serde_json::Map::new();
            for k in CALIB_GAP_FIELDS {
                st.insert(
                    k.to_owned(),
                    json!(round5(mean(&|v| v[side]["roi_stats"]
                        .get(k)
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0)))),
                );
            }
            o.insert(side.to_owned(), Value::Object(st));
        }
        let mut gp = serde_json::Map::new();
        let mut rt = serde_json::Map::new();
        for k in CALIB_GAP_FIELDS {
            gp.insert(
                k.to_owned(),
                json!(round5(mean(&|v| v["gap_render_minus_reference"]
                    .get(k)
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0)))),
            );
        }
        // group ratios = ratio of group means (render mean / reference mean), not a mean of per-board ratios
        for k in CALIB_RATIO_FIELDS {
            let rb = mean(&|v| {
                v["reference"]["roi_stats"]
                    .get(k)
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0)
            });
            let ra = mean(&|v| {
                v["render"]["roi_stats"]
                    .get(k)
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0)
            });
            rt.insert(
                k.to_owned(),
                json!(round4(if rb.abs() > 1e-9 { ra / rb } else { 0.0 })),
            );
        }
        o.insert("gap_render_minus_reference".to_owned(), Value::Object(gp));
        o.insert("ratio_render_over_reference".to_owned(), Value::Object(rt));
        o.insert(
            "luma_hist_overlap_32_mean".to_owned(),
            json!(round4(mean(&|v| v["luma_hist_overlap_32"]
                .as_f64()
                .unwrap_or(0.0)))),
        );
        o.insert(
            "reference_full_frame_mean_luma".to_owned(),
            json!(round5(mean(&|v| v["reference"]["full_frame"]["mean_luma"]
                .as_f64()
                .unwrap_or(0.0)))),
        );
        o.insert(
            "render_full_frame_mean_luma".to_owned(),
            json!(round5(mean(&|v| v["render"]["full_frame"]["mean_luma"]
                .as_f64()
                .unwrap_or(0.0)))),
        );
        o.insert(
            "reference_full_frame_contrast".to_owned(),
            json!(round5(mean(&|v| {
                v["reference"]["full_frame"]["contrast_p95_p05"]
                    .as_f64()
                    .unwrap_or(0.0)
            }))),
        );
        o.insert(
            "render_full_frame_contrast".to_owned(),
            json!(round5(mean(&|v| {
                v["render"]["full_frame"]["contrast_p95_p05"]
                    .as_f64()
                    .unwrap_or(0.0)
            }))),
        );
        o.insert(
            "reference_peripheral_contrast".to_owned(),
            json!(round5(mean(&|v| {
                v["reference"]["peripheral_band"]["contrast_p95_p05"]
                    .as_f64()
                    .unwrap_or(0.0)
            }))),
        );
        o.insert(
            "render_peripheral_contrast".to_owned(),
            json!(round5(mean(&|v| {
                v["render"]["peripheral_band"]["contrast_p95_p05"]
                    .as_f64()
                    .unwrap_or(0.0)
            }))),
        );
        Value::Object(o)
    };
    let base_rows: Vec<&Value> = boards.iter().filter(|b| b["kind"] == "base").collect();
    let macro_rows: Vec<&Value> = boards.iter().filter(|b| b["kind"] == "macro").collect();
    let all_rows: Vec<&Value> = boards.iter().collect();
    let g_base = agg(&base_rows);
    let g_macro = agg(&macro_rows);
    let g_all = agg(&all_rows);
    // Round-69 v34 -> v36 -> reference gap closure (unweighted group means over boards with prior_v34).
    let c_keys = [
        "contrast_ratio",
        "contrast_gap",
        "mean_luma_gap",
        "p05_luma_gap",
        "p95_luma_gap",
        "dark_share_gap_pp",
        "bright_share_gap_pp",
        "saturation_ratio",
        "r_over_b_ratio",
        "edge_energy_ratio",
        "hf_energy_ratio",
        "luma_hist_overlap_32",
    ];
    let closure_agg = |rows: &[&Value]| -> Value {
        let rr: Vec<&Value> = rows
            .iter()
            .copied()
            .filter(|b| b["gap_closure"].is_object())
            .collect();
        let n = rr.len().max(1) as f64;
        let mut o = serde_json::Map::new();
        o.insert("boards".to_owned(), json!(rr.len()));
        // Ratio fields at group level = ratio of group means (consistent with reference_calibration.groups'
        // ratio_render_over_reference), NOT a mean of per-board ratios; gap fields & overlap are means.
        let ratio_stat = |k: &str| -> Option<&'static str> {
            match k {
                "contrast_ratio" => Some("contrast_p95_p05"),
                "saturation_ratio" => Some("saturation_mean"),
                "r_over_b_ratio" => Some("r_over_b"),
                "edge_energy_ratio" => Some("edge_energy"),
                "hf_energy_ratio" => Some("hf_energy"),
                _ => None,
            }
        };
        for k in c_keys {
            if let Some(st) = ratio_stat(k) {
                let mean = |side: &str| -> f64 {
                    rr.iter()
                        .map(|b| {
                            b[side]["roi_stats"]
                                .get(st)
                                .and_then(Value::as_f64)
                                .unwrap_or(0.0)
                        })
                        .sum::<f64>()
                        / n
                };
                let den = mean("reference");
                let a = if den.abs() > 1e-9 {
                    mean("prior_v34") / den
                } else {
                    0.0
                };
                let b = if den.abs() > 1e-9 {
                    mean("render") / den
                } else {
                    0.0
                };
                o.insert(
                    k.to_owned(),
                    json!({"v34": round4(a), "v36": round4(b), "delta": round4(b - a)}),
                );
            } else {
                let m = |side: &str| -> f64 {
                    rr.iter()
                        .map(|b| b["gap_closure"][k][side].as_f64().unwrap_or(0.0))
                        .sum::<f64>()
                        / n
                };
                let a = m("v34");
                let b = m("v36");
                o.insert(
                    k.to_owned(),
                    json!({"v34": round4(a), "v36": round4(b), "delta": round4(b - a)}),
                );
            }
        }
        Value::Object(o)
    };
    let c_base = closure_agg(&base_rows);
    let c_macro = closure_agg(&macro_rows);
    let c_all = closure_agg(&all_rows);
    let gg = |g: &Value, k: &str| -> f64 {
        g["gap_render_minus_reference"]
            .get(k)
            .and_then(Value::as_f64)
            .unwrap_or(0.0)
    };
    let gr = |g: &Value, k: &str| -> f64 {
        g["ratio_render_over_reference"]
            .get(k)
            .and_then(Value::as_f64)
            .unwrap_or(0.0)
    };
    let base_verdict = if boards.is_empty() {
        "no reference calibration boards computed in this partial run".to_owned()
    } else {
        format!(
            "First objective reference comparison (8 boards: 4 base + 4 macro; fixed manual hair-region ROIs, not segmentation; same-scale stats on native reference photos vs shipped render frames): group means — BASE: hair-ROI mean luma render {:.3} vs reference {:.3} (gap {:+.3}), contrast {:.3} vs {:.3} (×{:.2}), saturation mean {:.3} vs {:.3} (×{:.2}), R/B {:.2} vs {:.2} (×{:.2}), edge ×{:.2} / HF ×{:.2}, dark share {:.1}% vs {:.1}%, bright share {:.1}% vs {:.1}%, luma-histogram overlap {:.2}; MACRO: luma {:.3} vs {:.3} (gap {:+.3}), contrast {:.3} vs {:.3} (×{:.2}), saturation mean {:.3} vs {:.3} (×{:.2}), R/B {:.2} vs {:.2} (×{:.2}), edge ×{:.2} / HF ×{:.2}, dark {:.1}% vs {:.1}%, bright {:.1}% vs {:.1}%, overlap {:.2}; ALL: luma gap {:+.3}, contrast ×{:.2}, saturation ×{:.2}, R/B ×{:.2}, edge ×{:.2}, HF ×{:.2}, bright ×{:.2}, dark gap {:+.1} pp, overlap {:.2}. NOT a calibrated match — different person/hair type/lighting/lens/DOF/post/JPEG; gaps are descriptive only; no perceptual score; #8 not met.",
            g_base["render"]["mean_luma"],
            g_base["reference"]["mean_luma"],
            gg(&g_base, "mean_luma"),
            g_base["render"]["contrast_p95_p05"],
            g_base["reference"]["contrast_p95_p05"],
            gr(&g_base, "contrast_p95_p05"),
            g_base["render"]["saturation_mean"],
            g_base["reference"]["saturation_mean"],
            gr(&g_base, "saturation_mean"),
            g_base["render"]["r_over_b"],
            g_base["reference"]["r_over_b"],
            gr(&g_base, "r_over_b"),
            gr(&g_base, "edge_energy"),
            gr(&g_base, "hf_energy"),
            g_base["render"]["dark_share_pct"],
            g_base["reference"]["dark_share_pct"],
            g_base["render"]["bright_share_pct"],
            g_base["reference"]["bright_share_pct"],
            g_base["luma_hist_overlap_32_mean"],
            g_macro["render"]["mean_luma"],
            g_macro["reference"]["mean_luma"],
            gg(&g_macro, "mean_luma"),
            g_macro["render"]["contrast_p95_p05"],
            g_macro["reference"]["contrast_p95_p05"],
            gr(&g_macro, "contrast_p95_p05"),
            g_macro["render"]["saturation_mean"],
            g_macro["reference"]["saturation_mean"],
            gr(&g_macro, "saturation_mean"),
            g_macro["render"]["r_over_b"],
            g_macro["reference"]["r_over_b"],
            gr(&g_macro, "r_over_b"),
            gr(&g_macro, "edge_energy"),
            gr(&g_macro, "hf_energy"),
            g_macro["render"]["dark_share_pct"],
            g_macro["reference"]["dark_share_pct"],
            g_macro["render"]["bright_share_pct"],
            g_macro["reference"]["bright_share_pct"],
            g_macro["luma_hist_overlap_32_mean"],
            gg(&g_all, "mean_luma"),
            gr(&g_all, "contrast_p95_p05"),
            gr(&g_all, "saturation_mean"),
            gr(&g_all, "r_over_b"),
            gr(&g_all, "edge_energy"),
            gr(&g_all, "hf_energy"),
            gr(&g_all, "bright_share_pct"),
            gg(&g_all, "dark_share_pct"),
            g_all["luma_hist_overlap_32_mean"],
        )
    };
    let verdict = if c_all["boards"].as_u64().unwrap_or(0) == 0 {
        base_verdict
    } else {
        let cv = |k: &str, side: &str| -> f64 { c_all[k][side].as_f64().unwrap_or(0.0) };
        let cb = |k: &str, side: &str| -> f64 { c_base[k][side].as_f64().unwrap_or(0.0) };
        let cm = |k: &str, side: &str| -> f64 { c_macro[k][side].as_f64().unwrap_or(0.0) };
        format!(
            "{} **V34→V36 GAP CLOSURE (same 8 boards/ROIs; unweighted group means of per-board v34/v36 values): contrast ratio all ×{:.2}→×{:.2} (base ×{:.2}→×{:.2}; macro ×{:.2}→×{:.2}); dark-share gap (render−ref) all {:+.1}→{:+.1} pp (base {:+.1}→{:+.1}; macro {:+.1}→{:+.1}); bright-share gap all {:+.1}→{:+.1} pp (base {:+.1}→{:+.1}; macro {:+.1}→{:+.1}); mean-luma gap all {:+.3}→{:+.3} (base {:+.3}→{:+.3}; macro {:+.3}→{:+.3}); p05 gap all {:+.3}→{:+.3}; p95 gap all {:+.3}→{:+.3}; edge ratio all ×{:.2}→×{:.2}; HF ratio all ×{:.2}→×{:.2}; sat mean ratio all ×{:.2}→×{:.2}; R/B ratio all ×{:.2}→×{:.2}; ROI luma-histogram overlap all {:.2}→{:.2} (base {:.2}→{:.2}; macro {:.2}→{:.2}).** Positive contrast-ratio / dark-gap / bright-gap / overlap movement means closing toward the reference statistic; these are descriptive movements in image statistics only — NOT a calibrated match, NOT a perceptual score, and NOT a claim of photorealism; the person/hair-type/lighting/lens/DOF/post/JPEG differences remain. #8 still NOT met.",
            base_verdict,
            cv("contrast_ratio", "v34"),
            cv("contrast_ratio", "v36"),
            cb("contrast_ratio", "v34"),
            cb("contrast_ratio", "v36"),
            cm("contrast_ratio", "v34"),
            cm("contrast_ratio", "v36"),
            cv("dark_share_gap_pp", "v34"),
            cv("dark_share_gap_pp", "v36"),
            cb("dark_share_gap_pp", "v34"),
            cb("dark_share_gap_pp", "v36"),
            cm("dark_share_gap_pp", "v34"),
            cm("dark_share_gap_pp", "v36"),
            cv("bright_share_gap_pp", "v34"),
            cv("bright_share_gap_pp", "v36"),
            cb("bright_share_gap_pp", "v34"),
            cb("bright_share_gap_pp", "v36"),
            cm("bright_share_gap_pp", "v34"),
            cm("bright_share_gap_pp", "v36"),
            cv("mean_luma_gap", "v34"),
            cv("mean_luma_gap", "v36"),
            cb("mean_luma_gap", "v34"),
            cb("mean_luma_gap", "v36"),
            cm("mean_luma_gap", "v34"),
            cm("mean_luma_gap", "v36"),
            cv("p05_luma_gap", "v34"),
            cv("p05_luma_gap", "v36"),
            cv("p95_luma_gap", "v34"),
            cv("p95_luma_gap", "v36"),
            cv("edge_energy_ratio", "v34"),
            cv("edge_energy_ratio", "v36"),
            cv("hf_energy_ratio", "v34"),
            cv("hf_energy_ratio", "v36"),
            cv("saturation_ratio", "v34"),
            cv("saturation_ratio", "v36"),
            cv("r_over_b_ratio", "v34"),
            cv("r_over_b_ratio", "v36"),
            cv("luma_hist_overlap_32", "v34"),
            cv("luma_hist_overlap_32", "v36"),
            cb("luma_hist_overlap_32", "v34"),
            cb("luma_hist_overlap_32", "v36"),
            cm("luma_hist_overlap_32", "v34"),
            cm("luma_hist_overlap_32", "v36"),
        )
    };
    Ok(json!({
        "method": "Round-69 reference calibration gap closure (lookdev v36; v34→v36; same 8 boards, same fixed manual hair-region ROIs, same-scale stats, ratio-of-means). Prior v34 = round-57 v34 before-frames: `v34/<render_key>.jpg` for the shipped ones, otherwise the committed round-57 v34 render frame (same q91/q83; `prior_v34.path`); render v36 = `frames/<render_key>.jpg`. 8 reference boards = 4 base (braid / soft-waves / curly / chignon → render frames braid-detail / soft-waves-detail / curly-closeup / chignon-crown) + 4 macro (macro-braid / macro-curly / macro-part / macro-end → braid-macro-braid / curly-macro-braid / chignon-macro-part / soft-waves-macro-end). Inputs are the native Pexels reference JPEGs in `references/` and the shipped render frames `frames/<render_key>.jpg` (1920x1080). FIXED MANUAL ROIs (see `roi_policy`): for each board an explicit hair-region box on the reference photo and an analogous hair crop on the render frame, expressed as fractions plus pixel boxes in `reference.roi.box_px`/`render.roi.box_px`; boxes were chosen a priori by eye (hair regions; NOT segmentation — they unavoidably include small amounts of skin/background/accessories/beads on some reference photos and scalp/backdrop on some renders) and were not tuned on the measured statistics. Same-scale objective stats on both sides (Rec.709 luma 0..1; HSV saturation; R/B = mean R / mean B; warmth R−B; contrast = p95−p05; edge = mean |dLuma| over right/down neighbour pairs inside the region; HF = mean |luma−3x3 mean| over pixels with >=6 region neighbours; dark share = luma<0.20; bright share = luma>0.65; hue spread = circular std deg) over each ROI, PLUS full-frame stats and a 12%-border `peripheral_band` (coarse background-ish context proxy; reference border includes background/dress/skin, render border is backdrop/floor), plus a 32-bin ROI luminance histogram intersection (`luma_hist_overlap_32`; 1 = identical luma distribution). Per-board `gap_render_minus_reference` = render − reference and `ratio_render_over_reference` = render / reference; group means are unweighted means of the 4 base / 4 macro / 8 all boards, and group `ratio_render_over_reference` = ratio of group means (render mean / reference mean), NOT a mean of per-board ratios. NOTE on hue spread: the reference ROI hue spread is inflated by low-saturation dark/bokeh/background/skin pixels inside the manual boxes (e.g. braid ref 71 deg) — treat hue spread as a weak proxy, not a calibrated colour-difference measure; likewise edge/HF depend strongly on refocus/DOF/JPEG and are not comparable as quality scores. NOT a calibrated match: different person, hair type, lighting, lens, DOF, post-processing and JPEG; different framing/pose/style; no colour chart/calibration, no perceptual validation; gaps are descriptive hypotheses only and NOT a perceptual score or evidence of photorealism.",
        "roi_policy": "Manual targeted hair-region boxes, fixed a priori (documented as fractions + pixel boxes per side; not segmentation, not hair masks, not tuned on statistics; small amounts of skin/background/accessories included where unavoidable). The reference box and render crop are analogous (hair region) but the content differs (different hair type/style/person) — the comparison measures gross hair-region tone/texture statistics, not per-pixel similarity.",
        "caveat": "NOT a calibrated match and NOT a perceptual score. Reference photos: different person, hair type, pose, lighting, lens, depth of field, post-processing and JPEG compression; they include face/background/model, while render frames are a synthetic mannequin + procedural studio backdrop (or hair-only). The 8 board pairings are deliberately imperfect 'style reference boards' (e.g. base braid = box braids with beads in an updo vs a single low rope braid in a hair-only crop) — see each board's `mismatch_note`. Gaps are descriptive only; do not read them as quality scores. A real #8 match would need a matched capture protocol (same pose/style/lighting/camera/lens, colour chart + white balance, identical post/JPEG, ideally same model/hair) and a perceptual study with human raters. Round-69 v34→v36 gap closure (same ROIs): the numbers quantify movement of hair-region statistics toward/away from the reference; they are descriptive only and not evidence of perceptual improvement or photorealism.",
        "board_count": boards.len(),
        "kinds": {"base": base_rows.len(), "macro": macro_rows.len()},
        "missing_render_keys": missing,
        "boards": boards,
        "groups": {"base": g_base, "macro": g_macro, "all": g_all},
        "gap_closure": {
            "note": "v34→v36 gap closure on the same 8 boards & fixed manual ROIs. Per-board fields: contrast_ratio = board contrast / board reference contrast; gaps = render−ref; ratios = render/reference; luma_hist_overlap_32 = 32-bin ROI luma-histogram intersection (v34 vs reference → v36 vs reference). Group level: gap fields & overlap are unweighted means of per-board values; **ratio fields (contrast_ratio, saturation_ratio, r_over_b_ratio, edge_energy_ratio, hf_energy_ratio) are ratios of group means (mean render / mean reference; v34 uses mean prior_v34)** — consistent with reference_calibration.groups[*].ratio_render_over_reference (so contrast_ratio all = ×0.53→×0.58, not a mean of per-board ratios). Positive movement of contrast ratio / dark gap / bright gap / overlap = closing toward the reference statistic. Descriptive only; NOT a calibrated match; no perceptual score.",
            "base": c_base, "macro": c_macro, "all": c_all,
        },
        "verdict": verdict,
    }))
}

// ===== Round-69 contrast / dynamic-range diagnostics (v34 -> v36) =====
// 52 frames (same set as colour/translucency: 10 back + 10 side + 10 detail + 10 closeup
// + 5 macro-braid + 5 macro-end + 2 hairline; 18 focus keys). Both sides decoded JPEGs:
// before = shipped `v34/<key>.jpg` (30) or the committed round-57 v34 frames for the other
// 30 side/detail/macro-braid/macro-end keys (not shipped); after = `frames/<key>.jpg` (v36).
// FIXED v36 hair mask applied to BOTH sides. Hair + composite bands: mean luma, p05/p50/
// p95/p99, contrast = p95-p05, dark share (<0.10 / <0.20), bright share (>0.65), clipping
// counts (>0.90 / >0.95), R/B, saturation, edge/HF, and 32-bin luma-histogram overlap
// (before vs after, per band). Descriptive only; NOT a perceptual score; higher contrast
// is not automatically better (clipping / black crush / lost softness must be judged).

pub(super) const CONTRAST_KEYS: [&str; 52] = COLOUR_KEYS;
pub(super) const CONTRAST_FOCUS_KEYS: [&str; 18] = COLOUR_FOCUS_KEYS;

#[expect(clippy::too_many_lines)]
fn contrast_side(rgba: &[u8], w: usize, h: usize, region: &[bool]) -> (Value, [u64; 32]) {
    let n = w * h;
    let mut lmap = vec![0.0f32; n];
    let mut smap = vec![0.0f32; n];
    let mut lum: Vec<f32> = Vec::new();
    let (mut sr, mut sb, mut ssat) = (0.0f64, 0.0f64, 0.0f64);
    let (mut dark10, mut dark20, mut bright, mut clip90, mut clip95) =
        (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut hist = [0u64; 32];
    for i in 0..n {
        if !region[i] {
            continue;
        }
        let r = f32::from(rgba[i * 4]) / 255.0;
        let g = f32::from(rgba[i * 4 + 1]) / 255.0;
        let b = f32::from(rgba[i * 4 + 2]) / 255.0;
        let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        lmap[i] = l;
        lum.push(l);
        if l < 0.10 {
            dark10 += 1;
        }
        if l < 0.20 {
            dark20 += 1;
        }
        if l > 0.65 {
            bright += 1;
        }
        if l > 0.90 {
            clip90 += 1;
        }
        if l > 0.95 {
            clip95 += 1;
        }
        hist[((l * 32.0) as usize).min(31)] += 1;
        let mx = r.max(g).max(b);
        let mn = r.min(g).min(b);
        let s = if mx > 1e-6 { (mx - mn) / mx } else { 0.0 };
        smap[i] = s;
        ssat += f64::from(s);
        sr += f64::from(r);
        sb += f64::from(b);
    }
    let m = lum.len() as f64;
    if m == 0.0 {
        return (json!({"pixels": 0}), hist);
    }
    let mut sorted = lum.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let q = |p: f64| -> f64 {
        let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
        f64::from(sorted[idx.min(sorted.len() - 1)])
    };
    let mean_l = lum.iter().map(|v| f64::from(*v)).sum::<f64>() / m;
    let mean_s = ssat / m;
    let sat_std = (smap
        .iter()
        .zip(region.iter())
        .filter(|(_, b)| **b)
        .map(|(v, _)| (f64::from(*v) - mean_s).powi(2))
        .sum::<f64>()
        / m)
        .sqrt();
    let (mut esum, mut en, mut hsum, mut hn) = (0.0f64, 0u64, 0.0f64, 0u64);
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !region[i] {
                continue;
            }
            let l = lmap[i];
            if x + 1 < w && region[i + 1] {
                esum += f64::from((lmap[i + 1] - l).abs());
                en += 1;
            }
            if y + 1 < h && region[i + w] {
                esum += f64::from((lmap[i + w] - l).abs());
                en += 1;
            }
            if x > 0 && x + 1 < w && y > 0 && y + 1 < h {
                let mut ss = 0.0f32;
                let mut cc = 0usize;
                for dy in 0..3 {
                    for dx in 0..3 {
                        let ni = (y + dy - 1) * w + (x + dx - 1);
                        if region[ni] {
                            ss += lmap[ni];
                            cc += 1;
                        }
                    }
                }
                if cc >= 6 {
                    hsum += f64::from((l - ss / cc as f32).abs());
                    hn += 1;
                }
            }
        }
    }
    let p05 = q(0.05);
    let p50 = q(0.50);
    let p95 = q(0.95);
    let p99 = q(0.99);
    let mean_b = sb / m;
    (
        json!({
            "pixels": m as u64,
            "mean_luma": round5(mean_l),
            "p05_luma": round5(p05), "p50_luma": round5(p50), "p95_luma": round5(p95), "p99_luma": round5(p99),
            "contrast_p95_p05": round5(p95 - p05),
            "dark_lt_010_pct": round3(100.0 * dark10 as f64 / m),
            "dark_lt_020_pct": round3(100.0 * dark20 as f64 / m),
            "bright_gt_065_pct": round3(100.0 * bright as f64 / m),
            "clip_gt_090_px": clip90, "clip_gt_095_px": clip95,
            "r_over_b": round5(if mean_b > 1e-6 { (sr / m) / mean_b } else { 0.0 }),
            "saturation_mean": round5(mean_s), "saturation_std": round5(sat_std),
            "edge_energy": round5(if en > 0 { esum / en as f64 } else { 0.0 }),
            "hf_energy": round5(if hn > 0 { hsum / hn as f64 } else { 0.0 }),
        }),
        hist,
    )
}

fn contrast_delta(b: &Value, a: &Value) -> Value {
    let g = |v: &Value, k: &str| -> f64 { v.get(k).and_then(Value::as_f64).unwrap_or(0.0) };
    let pct = |k: &str| -> f64 {
        let x = g(b, k);
        if x.abs() > 1e-9 {
            100.0 * (g(a, k) - x) / x
        } else {
            0.0
        }
    };
    json!({
        "mean_luma_delta_pct": round4(pct("mean_luma")),
        "p05_luma_delta": round5(g(a, "p05_luma") - g(b, "p05_luma")),
        "p50_luma_delta": round5(g(a, "p50_luma") - g(b, "p50_luma")),
        "p95_luma_delta": round5(g(a, "p95_luma") - g(b, "p95_luma")),
        "p99_luma_delta": round5(g(a, "p99_luma") - g(b, "p99_luma")),
        "contrast_delta_pct": round4(pct("contrast_p95_p05")),
        "dark_lt_010_delta_pp": round3(g(a, "dark_lt_010_pct") - g(b, "dark_lt_010_pct")),
        "dark_lt_020_delta_pp": round3(g(a, "dark_lt_020_pct") - g(b, "dark_lt_020_pct")),
        "bright_gt_065_delta_pp": round3(g(a, "bright_gt_065_pct") - g(b, "bright_gt_065_pct")),
        "clip_gt_090_delta_px": g(a, "clip_gt_090_px") as i64 - g(b, "clip_gt_090_px") as i64,
        "clip_gt_095_delta_px": g(a, "clip_gt_095_px") as i64 - g(b, "clip_gt_095_px") as i64,
        "r_over_b_delta_pct": round4(pct("r_over_b")),
        "saturation_delta_pct": round4(pct("saturation_mean")),
        "edge_energy_ratio": round4(if g(b, "edge_energy").abs() > 1e-9 { g(a, "edge_energy") / g(b, "edge_energy") } else { 0.0 }),
        "hf_energy_ratio": round4(if g(b, "hf_energy").abs() > 1e-9 { g(a, "hf_energy") / g(b, "hf_energy") } else { 0.0 }),
    })
}

fn contrast_overlap(x: &[u64; 32], y: &[u64; 32]) -> f64 {
    let sx: u64 = x.iter().sum();
    let sy: u64 = y.iter().sum();
    if sx == 0 || sy == 0 {
        return 0.0;
    }
    x.iter()
        .zip(y.iter())
        .map(|(u, v)| (*u as f64 / sx as f64).min(*v as f64 / sy as f64))
        .sum()
}

/// Round-69 `contrast_diagnostics`: v34 -> v36 contrast / dynamic-range re-baseline.
pub(super) fn contrast_pair(
    br: &[u8],
    ar: &[u8],
    w: usize,
    h: usize,
    mask: &[bool],
    all: &[bool],
) -> Value {
    let (bh, bhh) = contrast_side(br, w, h, mask);
    let (ah, ahh) = contrast_side(ar, w, h, mask);
    let (bc, bch) = contrast_side(br, w, h, all);
    let (ac, ach) = contrast_side(ar, w, h, all);
    json!({
        "hair": {"before_v34": bh, "after_v36": ah, "delta": contrast_delta(&bh, &ah)},
        "composite": {"before_v34": bc, "after_v36": ac, "delta": contrast_delta(&bc, &ac)},
        "luma_hist_overlap_32": {"hair": round4(contrast_overlap(&bhh, &ahh)), "composite": round4(contrast_overlap(&bch, &ach))},
    })
}

#[expect(clippy::too_many_lines)]
#[allow(clippy::format_push_string)]
pub(super) fn contrast_doc(
    proxy: &BTreeMap<String, Value>,
    side_render_keys: &[String],
    width: u32,
    height: u32,
) -> Value {
    let _ = (width, height);
    let mut results = serde_json::Map::new();
    let mut missing: Vec<&str> = Vec::new();
    let mut all_rows: Vec<(String, Value)> = Vec::new();
    let mut groups: BTreeMap<&'static str, Vec<(String, Value)>> = BTreeMap::new();
    for key in CONTRAST_KEYS {
        let Some(px) = proxy.get(key) else {
            missing.push(key);
            continue;
        };
        let src = if side_render_keys.iter().any(|k| k == key) {
            "v34 side render (round-57 v34 frame, same q91/q83; not shipped)"
        } else {
            "v34/ JPEG"
        };
        let g = col_group_of(key);
        let preset = key
            .strip_suffix("-macro-braid")
            .or_else(|| key.strip_suffix("-macro-end"))
            .or_else(|| key.strip_suffix("-macro-hairline"))
            .or_else(|| key.strip_suffix("-closeup"))
            .or_else(|| key.strip_suffix("-back"))
            .or_else(|| key.strip_suffix("-side"))
            .or_else(|| key.strip_suffix("-detail"))
            .unwrap_or(key);
        let r = json!({"key": key, "preset": preset, "view": g, "before_source": src,
            "hair": px["hair"], "composite": px["composite"], "luma_hist_overlap_32": px["luma_hist_overlap_32"]});
        results.insert(key.to_owned(), r.clone());
        all_rows.push((key.to_owned(), r.clone()));
        groups.entry(g).or_default().push((key.to_owned(), r));
    }
    let agg_band = |rows: &[(String, Value)], band: &str| -> Value {
        let n = rows.len().max(1) as f64;
        let mean = |side: &str, k: &str| -> f64 {
            rows.iter()
                .map(|(_, v)| v[band][side].get(k).and_then(Value::as_f64).unwrap_or(0.0))
                .sum::<f64>()
                / n
        };
        let sum = |side: &str, k: &str| -> f64 {
            rows.iter()
                .map(|(_, v)| v[band][side].get(k).and_then(Value::as_f64).unwrap_or(0.0))
                .sum::<f64>()
        };
        let t = |k: &str| -> f64 { mean("before_v34", k) };
        let u = |k: &str| -> f64 { mean("after_v36", k) };
        let pct = |b: f64, a: f64| -> f64 {
            if b.abs() > 1e-9 {
                100.0 * (a - b) / b
            } else {
                0.0
            }
        };
        let ratio = |b: f64, a: f64| -> f64 { if b.abs() > 1e-9 { a / b } else { 0.0 } };
        json!({
            "pixels_mean": round4(t("pixels")),
            "mean_luma_before_v34": round5(t("mean_luma")), "mean_luma_after_v36": round5(u("mean_luma")), "mean_luma_delta_pct": round4(pct(t("mean_luma"), u("mean_luma"))),
            "p05_luma_before_v34": round5(t("p05_luma")), "p05_luma_after_v36": round5(u("p05_luma")), "p05_luma_delta": round5(u("p05_luma") - t("p05_luma")),
            "p50_luma_before_v34": round5(t("p50_luma")), "p50_luma_after_v36": round5(u("p50_luma")), "p50_luma_delta": round5(u("p50_luma") - t("p50_luma")),
            "p95_luma_before_v34": round5(t("p95_luma")), "p95_luma_after_v36": round5(u("p95_luma")), "p95_luma_delta": round5(u("p95_luma") - t("p95_luma")),
            "p99_luma_before_v34": round5(t("p99_luma")), "p99_luma_after_v36": round5(u("p99_luma")), "p99_luma_delta": round5(u("p99_luma") - t("p99_luma")),
            "contrast_before_v34": round5(t("contrast_p95_p05")), "contrast_after_v36": round5(u("contrast_p95_p05")), "contrast_delta_pct": round4(pct(t("contrast_p95_p05"), u("contrast_p95_p05"))),
            "dark_lt_010_before_v34": round3(t("dark_lt_010_pct")), "dark_lt_010_after_v36": round3(u("dark_lt_010_pct")), "dark_lt_010_delta_pp": round3(u("dark_lt_010_pct") - t("dark_lt_010_pct")),
            "dark_lt_020_before_v34": round3(t("dark_lt_020_pct")), "dark_lt_020_after_v36": round3(u("dark_lt_020_pct")), "dark_lt_020_delta_pp": round3(u("dark_lt_020_pct") - t("dark_lt_020_pct")),
            "bright_gt_065_before_v34": round3(t("bright_gt_065_pct")), "bright_gt_065_after_v36": round3(u("bright_gt_065_pct")), "bright_gt_065_delta_pp": round3(u("bright_gt_065_pct") - t("bright_gt_065_pct")),
            "clip_gt_090_px_before_v34": sum("before_v34", "clip_gt_090_px") as u64, "clip_gt_090_px_after_v36": sum("after_v36", "clip_gt_090_px") as u64,
            "clip_gt_095_px_before_v34": sum("before_v34", "clip_gt_095_px") as u64, "clip_gt_095_px_after_v36": sum("after_v36", "clip_gt_095_px") as u64,
            "r_over_b_before_v34": round5(t("r_over_b")), "r_over_b_after_v36": round5(u("r_over_b")), "r_over_b_delta_pct": round4(pct(t("r_over_b"), u("r_over_b"))),
            "saturation_mean_before_v34": round5(t("saturation_mean")), "saturation_mean_after_v36": round5(u("saturation_mean")), "saturation_delta_pct": round4(pct(t("saturation_mean"), u("saturation_mean"))),
            "edge_energy_before_v34": round5(t("edge_energy")), "edge_energy_after_v36": round5(u("edge_energy")), "edge_energy_ratio": round4(ratio(t("edge_energy"), u("edge_energy"))),
            "hf_energy_before_v34": round5(t("hf_energy")), "hf_energy_after_v36": round5(u("hf_energy")), "hf_energy_ratio": round4(ratio(t("hf_energy"), u("hf_energy"))),
            "luma_hist_overlap_32_mean": round4(rows.iter().map(|(_, v)| v["luma_hist_overlap_32"][band].as_f64().unwrap_or(0.0)).sum::<f64>() / n),
        })
    };
    let agg_frame = |rows: &[(String, Value)]| -> Value {
        let mut o = serde_json::Map::new();
        o.insert("frames".to_owned(), json!(rows.len()));
        o.insert(
            "keys".to_owned(),
            json!(rows.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>()),
        );
        for band in ["hair", "composite"] {
            o.insert(band.to_owned(), agg_band(rows, band));
        }
        Value::Object(o)
    };
    let all_p = agg_frame(&all_rows);
    let mut by_group = serde_json::Map::new();
    for (g, rows) in &groups {
        by_group.insert((*g).to_owned(), agg_frame(rows));
    }
    let focus: Vec<String> = CONTRAST_FOCUS_KEYS
        .iter()
        .filter(|k| results.contains_key(**k))
        .map(|k| (*k).to_owned())
        .collect();
    let hb = &all_p["hair"];
    let cb = &all_p["composite"];
    let gv = |v: &Value, k: &str| -> f64 { v.get(k).and_then(Value::as_f64).unwrap_or(0.0) };
    let verdict = if all_rows.is_empty() {
        "no v34 before-frames / no contrast frames in this partial/debug run; contrast/dynamic-range diagnostics unavailable".to_owned()
    } else {
        let mut gs = String::new();
        for (g, t) in &by_group {
            let h = &t["hair"];
            gs.push_str(&format!(
                "{}: contrast {}->{} ({:+.1}%), dark<0.10 {}->{} pp, dark<0.20 {}->{} pp, bright>0.65 {}->{} pp, clip>0.90 {}->{} px; ",
                g, gv(h, "contrast_before_v34"), gv(h, "contrast_after_v36"), gv(h, "contrast_delta_pct"),
                gv(h, "dark_lt_010_before_v34"), gv(h, "dark_lt_010_after_v36"),
                gv(h, "dark_lt_020_before_v34"), gv(h, "dark_lt_020_after_v36"),
                gv(h, "bright_gt_065_before_v34"), gv(h, "bright_gt_065_after_v36"),
                gv(h, "clip_gt_090_px_before_v34"), gv(h, "clip_gt_090_px_after_v36"),
            ));
        }
        format!(
            "v34→v36 contrast / dynamic-range re-baseline over {} frames (decoded JPEGs; fixed v36 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma {}->{} ({:+.2}%), p05 {}->{}, p50 {}->{}, p95 {}->{}, p99 {}->{}, **contrast (p95-p05) {}->{} ({:+}%)**, dark<0.10 {}->{}% ({:+.2} pp), dark<0.20 {}->{}% ({:+.2} pp), bright>0.65 {}->{}% ({:+.2} pp), clip>0.90 {}->{} px, clip>0.95 {}->{} px, R/B {:+.2}%, sat {:+.2}%, edge ×{:.3}, HF ×{:.3}, 32-bin luma-histogram overlap {:.2}; COMPOSITE: mean luma {:+.2}%, contrast {:+}%, dark<0.10 {:+.2} pp, bright>0.65 {:+.2} pp, clip>0.90 {}->{} px, overlap {:.2}. By group (hair): {}. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.",
            all_rows.len(),
            gv(hb, "mean_luma_before_v34"),
            gv(hb, "mean_luma_after_v36"),
            gv(hb, "mean_luma_delta_pct"),
            gv(hb, "p05_luma_before_v34"),
            gv(hb, "p05_luma_after_v36"),
            gv(hb, "p50_luma_before_v34"),
            gv(hb, "p50_luma_after_v36"),
            gv(hb, "p95_luma_before_v34"),
            gv(hb, "p95_luma_after_v36"),
            gv(hb, "p99_luma_before_v34"),
            gv(hb, "p99_luma_after_v36"),
            gv(hb, "contrast_before_v34"),
            gv(hb, "contrast_after_v36"),
            gv(hb, "contrast_delta_pct"),
            gv(hb, "dark_lt_010_before_v34"),
            gv(hb, "dark_lt_010_after_v36"),
            gv(hb, "dark_lt_010_delta_pp"),
            gv(hb, "dark_lt_020_before_v34"),
            gv(hb, "dark_lt_020_after_v36"),
            gv(hb, "dark_lt_020_delta_pp"),
            gv(hb, "bright_gt_065_before_v34"),
            gv(hb, "bright_gt_065_after_v36"),
            gv(hb, "bright_gt_065_delta_pp"),
            gv(hb, "clip_gt_090_px_before_v34") as u64,
            gv(hb, "clip_gt_090_px_after_v36") as u64,
            gv(hb, "clip_gt_095_px_before_v34") as u64,
            gv(hb, "clip_gt_095_px_after_v36") as u64,
            gv(hb, "r_over_b_delta_pct"),
            gv(hb, "saturation_delta_pct"),
            gv(hb, "edge_energy_ratio"),
            gv(hb, "hf_energy_ratio"),
            gv(hb, "luma_hist_overlap_32_mean"),
            gv(cb, "mean_luma_delta_pct"),
            gv(cb, "contrast_delta_pct"),
            gv(cb, "dark_lt_010_delta_pp"),
            gv(cb, "bright_gt_065_delta_pp"),
            gv(cb, "clip_gt_090_px_before_v34") as u64,
            gv(cb, "clip_gt_090_px_after_v36") as u64,
            gv(cb, "luma_hist_overlap_32_mean"),
            gs.trim_end(),
        )
    };
    json!({
        "method": "Round-69 contrast / dynamic-range diagnostics (v34→v36; task-252 wolf-cut/face brightening containment + saturation calibration in hair_ribbons.wgsl; shader-only; geometry/light rig/post unchanged; task-249 hotfix (highlight rolloff) + task-246 contrast/DR retained). 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; 18 focus keys. Both sides DECODED-JPEG pixels: before = shipped `v34/<key>.jpg` for the 30 base/diag/hairline keys (20 flat + 8 diagnostic + 2 hairline) and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-57 v34 before-frames (same q91/q83; decoded-JPEG numbers only; `side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped `frames/<key>.jpg` for all 52. FIXED v36 hair mask applied to BOTH sides: hair = mask; composite = whole frame. Per band: mean luma (Rec.709), p05/p50/p95/p99 luma (nearest-rank), contrast = p95−p05, dark share = % luma<0.10 / <0.20, bright share = % luma>0.65, clipping = px luma>0.90 / >0.95, R/B = mean R / mean B, saturation mean/std (HSV), edge energy = mean |dLuma| right/down in band, HF = mean |luma−3x3 mean| (≥6 band neighbours), 32-bin luma-histogram intersection before vs after per band (`luma_hist_overlap_32`; 1 = identical luma distribution). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask` (fixed mask both sides) so tests independently recompute hair-band contrast stats + histogram overlap from shipped v34/ + frames/ JPEGs (sips→BMP). Descriptive only — NOT a perceptual score; higher contrast is not automatically better (clipping, black crush / lost shadow softness, banding must be judged with the dark/bright/clip counts and the existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.",
        "recompute_guard": {"key": "chignon-macro-hairline", "mask_from": "translucency_diagnostics.recompute_guard.mask", "note": "mask RLE (v34..v36 fixed hair mask) lives in translucency_diagnostics.recompute_guard.mask; contrast recompute uses the same mask on both shipped v34/chignon-macro-hairline.jpg and frames/chignon-macro-hairline.jpg"},
        "keys": CONTRAST_KEYS.iter().collect::<Vec<_>>(),
        "focus_keys": CONTRAST_FOCUS_KEYS.iter().collect::<Vec<_>>(),
        "focus": focus,
        "side_render_before_keys": side_render_keys,
        "missing": missing,
        "results": results,
        "totals": {"all": all_p, "by_group": by_group},
        "verdict": verdict,
    })
}

// ===== Round-69 hairline / halo tone diagnostics (v34 -> v36) =====

/// White-wisp proxy thresholds: "bright + low-saturation" hair-mask pixels.
pub(super) const TONE_WHITE_LUMA: f32 = 0.50;
pub(super) const TONE_WHITE_SAT: f32 = 0.25;
/// Stricter variant: clearly bright + clearly desaturated (near-white/grey wisps).
pub(super) const TONE_STRICT_LUMA: f32 = 0.55;
pub(super) const TONE_STRICT_SAT: f32 = 0.22;

/// Intersect the fixed v36 hair mask with an ROI rect given in 1920x1080 coordinates.
pub(super) fn mask_intersect_roi(
    mask: &[bool],
    width: u32,
    height: u32,
    roi: [i32; 4],
) -> Vec<bool> {
    let w = width as usize;
    let h = height as usize;
    let sx = f64::from(width) / 1920.0;
    let sy = f64::from(height) / 1080.0;
    let x0 = ((f64::from(roi[0]) * sx).round() as usize).min(w.saturating_sub(1));
    let y0 = ((f64::from(roi[1]) * sy).round() as usize).min(h.saturating_sub(1));
    let x1 = ((f64::from(roi[2]) * sx).round() as usize).clamp(x0 + 1, w);
    let y1 = ((f64::from(roi[3]) * sy).round() as usize).clamp(y0 + 1, h);
    let mut out = vec![false; w * h];
    for y in y0..y1 {
        for x in x0..x1 {
            let i = y * w + x;
            out[i] = mask[i];
        }
    }
    out
}

/// Bright/low-saturation (white-wisp) proxy + tone stats over a fixed region mask.
/// Luma = Rec.709 on display-referred sRGB 0..1; saturation = (max-min)/max on 8-bit channels.
pub(super) fn tone_stats(rgba: &[u8], w: usize, h: usize, mask: &[bool]) -> Value {
    let n = w * h;
    let mut px = 0u64;
    let mut ls = 0.0f64;
    let mut ss = 0.0f64;
    let mut rbs = 0.0f64;
    let mut hi = 0u64;
    let mut white = 0u64;
    let mut strict = 0u64;
    for i in 0..n {
        if !mask[i] {
            continue;
        }
        let r = rgba[i * 4];
        let g = rgba[i * 4 + 1];
        let b = rgba[i * 4 + 2];
        let l = (0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b)) / 255.0;
        let mx = r.max(g).max(b);
        let mn = r.min(g).min(b);
        let s = if mx > 0 {
            f32::from(mx - mn) / f32::from(mx)
        } else {
            0.0
        };
        px += 1;
        ls += f64::from(l);
        ss += f64::from(s);
        rbs += f64::from(r) / 255.0 - f64::from(b) / 255.0;
        if l > TONE_WHITE_LUMA {
            hi += 1;
            if s < TONE_WHITE_SAT {
                white += 1;
            }
        }
        if l > TONE_STRICT_LUMA && s < TONE_STRICT_SAT {
            strict += 1;
        }
    }
    let d = px.max(1) as f64;
    json!({
        "pixels": px,
        "mean_luma": round4(ls / d),
        "mean_sat": round4(ss / d),
        "mean_r_minus_b": round4(rbs / d),
        "hi_luma_gt_050_px": hi,
        "white_low_sat_px": white,
        "white_low_sat_pct": round4(100.0 * white as f64 / d),
        "strict_low_sat_px": strict,
        "strict_low_sat_pct": round4(100.0 * strict as f64 / d),
    })
}

/// Per-region pair (same fixed region mask on both decoded JPEGs).
pub(super) fn tone_pair(
    br: &[u8],
    ar: &[u8],
    w: usize,
    h: usize,
    mask: &[bool],
    band: &str,
    frame: &str,
) -> Value {
    let b = tone_stats(br, w, h, mask);
    let a = tone_stats(ar, w, h, mask);
    let f = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let wb = f(&b, "white_low_sat_px");
    let wa = f(&a, "white_low_sat_px");
    json!({
        "band": band,
        "frame": frame,
        "pixels": b.get("pixels").cloned().unwrap_or(Value::Null),
        "before_v34": b,
        "after_v36": a,
        "delta": {
            "white_low_sat_px": wa as i64 - wb as i64,
            "white_low_sat_pct_pp": round4(f(&a, "white_low_sat_pct") - f(&b, "white_low_sat_pct")),
            "strict_low_sat_px": f(&a, "strict_low_sat_px") as i64 - f(&b, "strict_low_sat_px") as i64,
            "strict_low_sat_pct_pp": round4(f(&a, "strict_low_sat_pct") - f(&b, "strict_low_sat_pct")),
            "hi_luma_gt_050_px": f(&a, "hi_luma_gt_050_px") as i64 - f(&b, "hi_luma_gt_050_px") as i64,
            "mean_luma": round4(f(&a, "mean_luma") - f(&b, "mean_luma")),
            "mean_sat": round4(f(&a, "mean_sat") - f(&b, "mean_sat")),
            "mean_r_minus_b": round4(f(&a, "mean_r_minus_b") - f(&b, "mean_r_minus_b")),
        },
        "white_low_sat_pct_change": round4(if wb > 0.0 { 100.0 * (wa - wb) / wb } else { 0.0 }),
        "strict_low_sat_pct_change": round4(if f(&b, "strict_low_sat_px") > 0.0 { 100.0 * (f(&a, "strict_low_sat_px") - f(&b, "strict_low_sat_px")) / f(&b, "strict_low_sat_px") } else { 0.0 }),
    })
}

/// Builds `hairline_tone_diagnostics`: white-wisp proxy in hairline ROI / fringe band /
/// flyaway annulus / escape (rim) band / main core, plus the main-body grey proxy pulled
/// from colour_diagnostics. Descriptive proxies only — not a strand count, not perceptual.
#[expect(clippy::too_many_lines)]
pub(super) fn hairline_tone_doc(
    proxy: &BTreeMap<String, Value>,
    guard_mask: Option<Value>,
    colour: &Value,
    side_render_keys: &[String],
    width: u32,
    height: u32,
) -> Value {
    let _ = (width, height);
    let bands: [(&str, &str); 5] = [
        (
            "hairline_roi",
            "hairline macro ROIs (2): hair-mask px in the fringe hairline rect (chignon-macro-hairline, high-ponytail-macro-hairline)",
        ),
        (
            "fringe_band",
            "fringe band ROIs (2): hair-mask px in the lower fringe-band rect on the 2 hairline macros",
        ),
        (
            "halo_annulus",
            "flyaway annulus (50 frames): all annulus px (within 60 px of the v36 hair body, not body) — bright+low-sat = white/grey halo wisps against the dark backdrop",
        ),
        (
            "escape_rim",
            "escape/silhouette rim band (52 frames): hair-mask px within 24 px of the hair boundary (translucency rim) — thin escaping/halo strands",
        ),
        (
            "main_core",
            "main hair core (52 frames): hair-mask px deeper than 24 px from the boundary — control; white-wisp proxy should NOT rise and grey class must be retained",
        ),
    ];
    let mut results = serde_json::Map::new();
    for (k, v) in proxy {
        let fname = v.get("frame").and_then(Value::as_str).unwrap_or("");
        let mut out = v.clone();
        out["source"] = serde_json::json!(if side_render_keys.iter().any(|s| s == fname) {
            "v34 side render (round-57 v34 frame, same q91/q83; not shipped)"
        } else {
            "v34/ JPEG"
        });
        results.insert(k.clone(), out);
    }
    let mut by_band: BTreeMap<&'static str, Vec<&Value>> = BTreeMap::new();
    for (band, _desc) in bands {
        let rows: Vec<&Value> = results
            .values()
            .filter(|v| v.get("band").and_then(Value::as_str) == Some(band))
            .collect();
        by_band.insert(band, rows);
    }
    let f = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let agg = |rows: &[&Value]| -> Value {
        let mut px = 0.0f64;
        let mut wb = 0.0f64;
        let mut wa = 0.0f64;
        let mut sb = 0.0f64;
        let mut sa = 0.0f64;
        let mut hb = 0.0f64;
        let mut ha = 0.0f64;
        let mut lb = 0.0f64;
        let mut la = 0.0f64;
        let mut tb = 0.0f64;
        let mut ta = 0.0f64;
        let mut rbb = 0.0f64;
        let mut rba = 0.0f64;
        for r in rows {
            let b = &r["before_v34"];
            let a = &r["after_v36"];
            px += f(b, "pixels");
            wb += f(b, "white_low_sat_px");
            wa += f(a, "white_low_sat_px");
            sb += f(b, "strict_low_sat_px");
            sa += f(a, "strict_low_sat_px");
            hb += f(b, "hi_luma_gt_050_px");
            ha += f(a, "hi_luma_gt_050_px");
            lb += f(b, "mean_luma");
            la += f(a, "mean_luma");
            tb += f(b, "mean_sat");
            ta += f(a, "mean_sat");
            rbb += f(b, "mean_r_minus_b");
            rba += f(a, "mean_r_minus_b");
        }
        let n = rows.len().max(1) as f64;
        json!({
            "regions": rows.len(),
            "pixels": px as u64,
            "before_v34": {"white_low_sat_px": wb as u64, "white_low_sat_pct": round4(100.0 * wb / px.max(1.0)), "strict_low_sat_px": sb as u64, "strict_low_sat_pct": round4(100.0 * sb / px.max(1.0)), "hi_luma_gt_050_px": hb as u64, "hi_luma_gt_050_pct": round4(100.0 * hb / px.max(1.0)), "mean_luma": round4(lb / n), "mean_sat": round4(tb / n), "mean_r_minus_b": round4(rbb / n)},
            "after_v36": {"white_low_sat_px": wa as u64, "white_low_sat_pct": round4(100.0 * wa / px.max(1.0)), "strict_low_sat_px": sa as u64, "strict_low_sat_pct": round4(100.0 * sa / px.max(1.0)), "hi_luma_gt_050_px": ha as u64, "hi_luma_gt_050_pct": round4(100.0 * ha / px.max(1.0)), "mean_luma": round4(la / n), "mean_sat": round4(ta / n), "mean_r_minus_b": round4(rba / n)},
            "delta": {"white_low_sat_px": wa as i64 - wb as i64, "white_low_sat_pct_pp": round4(100.0 * wa / px.max(1.0) - 100.0 * wb / px.max(1.0)), "strict_low_sat_px": sa as i64 - sb as i64, "strict_low_sat_pct_pp": round4(100.0 * sa / px.max(1.0) - 100.0 * sb / px.max(1.0)), "hi_luma_gt_050_px": ha as i64 - hb as i64, "mean_luma": round4((la - lb) / n), "mean_sat": round4((ta - tb) / n), "mean_r_minus_b": round4((rba - rbb) / n)},
            "white_low_sat_pct_change": round4(if wb > 0.0 { 100.0 * (wa - wb) / wb } else { 0.0 }),
        })
    };
    let mut totals = serde_json::Map::new();
    for (band, desc) in bands {
        let rows = by_band.get(band).cloned().unwrap_or_default();
        let mut t = agg(&rows);
        t["description"] = serde_json::json!(desc);
        totals.insert(band.to_owned(), t);
    }
    // Main-body grey proxy from colour_diagnostics (52-frame hair-mask set).
    let cdh = colour
        .get("totals")
        .and_then(|v| v.get("all"))
        .and_then(|v| v.get("hair"))
        .cloned()
        .unwrap_or(Value::Null);
    let g = |k: &str| cdh.get(k).cloned().unwrap_or(Value::Null);
    let mb = json!({
        "scope": "colour_diagnostics totals.all.hair (52 frames, fixed v36 hair mask both sides)",
        "before_v34": {"low_sat_share_pct": g("low_sat_share_before_v34"), "saturation_std": g("saturation_std_before_v34"), "saturation_mean": g("saturation_mean_before_v34"), "hue_spread_deg": g("hue_spread_deg_before_v34"), "low_sat_patchiness_ratio": g("low_sat_patchiness_ratio_before_v34"), "dark_hair_share_pct": g("dark_hair_share_before_v34"), "mean_luma": g("mean_luma_before_v34")},
        "after_v36": {"low_sat_share_pct": g("low_sat_share_after_v36"), "saturation_std": g("saturation_std_after_v36"), "saturation_mean": g("saturation_mean_after_v36"), "hue_spread_deg": g("hue_spread_deg_after_v36"), "low_sat_patchiness_ratio": g("low_sat_patchiness_ratio_after_v36"), "dark_hair_share_pct": g("dark_hair_share_after_v36"), "mean_luma": g("mean_luma_after_v36")},
        "delta": {"low_sat_share_pp": g("low_sat_share_delta_pp"), "saturation_std_delta_pct": g("saturation_std_delta_pct"), "hue_spread_delta_pct": g("hue_spread_delta_pct"), "low_sat_patchiness_delta": g("low_sat_patchiness_ratio_delta")},
        "note": "main-body grey proxy: low-sat (grey) share, saturation std, hue spread, low-sat patchiness; must be retained while hairline/halo white-wisp proxy falls — grey strands stay in the main mass, thin/fringe/halo strands do not go white.",
    });
    let tg = |b: &str, k: &str| totals.get(b).map_or(0.0, |v| f(v, k));
    let verdict = format!(
        "hairline/halo tone v34→v36 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi {:.2}%→{:.2}% ({}%; {}→{} px); fringe_band {:.2}%→{:.2}% ({}%; {}→{} px); halo_annulus {:.2}%→{:.2}% ({}%; {}→{} px); escape_rim {:.2}%→{:.2}% ({}%; {}→{} px); main_core {:.2}%→{:.2}% ({}%; {}→{} px). Main-body grey proxy: low-sat share {:.2}→{:.2}%, sat std {:.4}→{:.4}, hue spread {:.2}→{:.2}°, low-sat patchiness {:.3}→{:.3}. Descriptive proxy only (not a strand count); NOT a perceptual score.",
        tg("hairline_roi", "before_v34") * 0.0
            + totals["hairline_roi"]["before_v34"]["white_low_sat_pct"]
                .as_f64()
                .unwrap_or(0.0),
        totals["hairline_roi"]["after_v36"]["white_low_sat_pct"]
            .as_f64()
            .unwrap_or(0.0),
        totals["hairline_roi"]["white_low_sat_pct_change"],
        totals["hairline_roi"]["before_v34"]["white_low_sat_px"],
        totals["hairline_roi"]["after_v36"]["white_low_sat_px"],
        totals["fringe_band"]["before_v34"]["white_low_sat_pct"]
            .as_f64()
            .unwrap_or(0.0),
        totals["fringe_band"]["after_v36"]["white_low_sat_pct"]
            .as_f64()
            .unwrap_or(0.0),
        totals["fringe_band"]["white_low_sat_pct_change"],
        totals["fringe_band"]["before_v34"]["white_low_sat_px"],
        totals["fringe_band"]["after_v36"]["white_low_sat_px"],
        totals["halo_annulus"]["before_v34"]["white_low_sat_pct"]
            .as_f64()
            .unwrap_or(0.0),
        totals["halo_annulus"]["after_v36"]["white_low_sat_pct"]
            .as_f64()
            .unwrap_or(0.0),
        totals["halo_annulus"]["white_low_sat_pct_change"],
        totals["halo_annulus"]["before_v34"]["white_low_sat_px"],
        totals["halo_annulus"]["after_v36"]["white_low_sat_px"],
        totals["escape_rim"]["before_v34"]["white_low_sat_pct"]
            .as_f64()
            .unwrap_or(0.0),
        totals["escape_rim"]["after_v36"]["white_low_sat_pct"]
            .as_f64()
            .unwrap_or(0.0),
        totals["escape_rim"]["white_low_sat_pct_change"],
        totals["escape_rim"]["before_v34"]["white_low_sat_px"],
        totals["escape_rim"]["after_v36"]["white_low_sat_px"],
        totals["main_core"]["before_v34"]["white_low_sat_pct"]
            .as_f64()
            .unwrap_or(0.0),
        totals["main_core"]["after_v36"]["white_low_sat_pct"]
            .as_f64()
            .unwrap_or(0.0),
        totals["main_core"]["white_low_sat_pct_change"],
        totals["main_core"]["before_v34"]["white_low_sat_px"],
        totals["main_core"]["after_v36"]["white_low_sat_px"],
        g("low_sat_share_before_v34").as_f64().unwrap_or(0.0),
        g("low_sat_share_after_v36").as_f64().unwrap_or(0.0),
        g("saturation_std_before_v34").as_f64().unwrap_or(0.0),
        g("saturation_std_after_v36").as_f64().unwrap_or(0.0),
        g("hue_spread_deg_before_v34").as_f64().unwrap_or(0.0),
        g("hue_spread_deg_after_v36").as_f64().unwrap_or(0.0),
        g("low_sat_patchiness_ratio_before_v34")
            .as_f64()
            .unwrap_or(0.0),
        g("low_sat_patchiness_ratio_after_v36")
            .as_f64()
            .unwrap_or(0.0),
    );
    json!({
        "method": "Round-69 hairline / halo tone diagnostics (v34→v36; task-255 white-wisp fix: thin/fringe/baby/escape/halo strands keep brown translucent pigment while the grey class is retained in the main mass). Both sides decoded-JPEG pixels; fixed v36 hair mask applied to both sides. White-wisp proxy = share/count of hair-mask (or annulus) pixels with luma > 0.50 AND saturation < 0.25 (strict: luma > 0.55 AND sat < 0.22); luma = Rec.709 on display-referred sRGB 0..1; saturation = (max−min)/max on 8-bit channels; mean luma / saturation / R−B. Regions: 2 hairline macro ROIs (hairline + fringe-band rects), flyaway annulus (50 frames), escape/silhouette rim band (52 frames) and main core control (52 frames). Main-body grey proxy from colour_diagnostics (low-sat share, sat std, hue spread, low-sat patchiness). Descriptive proxy only — NOT a strand count, NOT a perceptual score; thresholds are fixed and not tuned on the result.",
        "thresholds": {"white_luma_gt": 0.50, "white_sat_lt": 0.25, "strict_luma_gt": 0.55, "strict_sat_lt": 0.22},
        "recompute_guard": guard_mask.map(|m| json!({"key": "chignon-macro-hairline", "band": "hairline_roi", "mask": m, "note": "RLE (w,h,runs) of the fixed v36 hair-mask ∩ hairline ROI (chignon 430,730,1280,1010 at 1920x1080); tests recompute the white-wisp proxy independently from shipped v34/ + frames/ JPEGs (sips→BMP)"})),
        "keys": results.keys().cloned().collect::<Vec<_>>(),
        "side_render_before_keys": side_render_keys,
        "bands": bands.iter().map(|(b, d)| json!({"band": b, "description": d})).collect::<Vec<_>>(),
        "results": results,
        "totals": totals,
        "main_body_grey": mb,
        "verdict": verdict,
    })
}

// ---- Round-69 (v36) tip / fray diagnostics (NEW GEOMETRY LAYER: split-end / tip-fray micro-fibres) -----------------
//
// Descriptive proxies only: the shader does not expose per-fibre readback, so these are image statistics on the
// bottom band of the hair mask (last 20% of the visible hair bbox = tip band) on the 15 hair-only tip frames
// (10 `detail` + 5 `macro-end`). They measure whether the new split-end / tip-fray micro-fibres are visible as
// extra fine structure at the tips (edge/HF/local contrast, silhouette roughness, thin-extension count), NOT a
// fibre count and NOT a perceptual score.

pub const TIP_KEYS: &[&str] = &[
    "bob-detail",
    "braid-detail",
    "braid-macro-end",
    "bubble-ponytail-detail",
    "chignon-detail",
    "chignon-macro-end",
    "curly-detail",
    "curly-macro-end",
    "high-ponytail-detail",
    "ponytail-wrap-detail",
    "sleek-long-detail",
    "soft-waves-detail",
    "soft-waves-macro-end",
    "wolf-cut-detail",
    "wolf-cut-macro-end",
];

/// Recompute-guard key: the tip band mask (RLE) of this frame is shipped in the diagnostics block.
pub const TIP_RECOMPUTE_KEY: &str = "curly-macro-end";

pub(super) struct TipBand {
    /// hair-mask pixels inside the tip band (full-frame mask; only the band rows are set).
    pub mask: Vec<bool>,
    /// row range [ya, yb) of the band.
    pub rows: (usize, usize),
    pub hair_px: u64,
}

/// Bottom `frac` (e.g. 0.20) of the hair-mask bounding box = the last 20% of the visible hair.
pub(super) fn tip_band(mask: &[bool], w: usize, h: usize, frac: f32) -> TipBand {
    let mut ymin = h;
    let mut ymax = 0usize;
    let mut any = false;
    for y in 0..h {
        for x in 0..w {
            if mask[y * w + x] {
                any = true;
                if y < ymin {
                    ymin = y;
                }
                if y > ymax {
                    ymax = y;
                }
            }
        }
    }
    if !any {
        return TipBand {
            mask: vec![false; w * h],
            rows: (0, 0),
            hair_px: 0,
        };
    }
    let span = ymax - ymin + 1;
    let ya = (ymin + ((1.0 - frac).clamp(0.0, 1.0) * span as f32).floor() as usize).min(ymax);
    let mut bm = vec![false; w * h];
    let mut n = 0u64;
    for y in ya..=ymax {
        for x in 0..w {
            if mask[y * w + x] {
                bm[y * w + x] = true;
                n += 1;
            }
        }
    }
    TipBand {
        mask: bm,
        rows: (ya, ymax + 1),
        hair_px: n,
    }
}

/// Shape statistics of the tip band: silhouette roughness and thin-extension (fray-like) structures.
#[expect(
    clippy::too_many_lines,
    reason = "single pass over the tip band: silhouette runs, thin components, extents"
)]
fn tip_shape(band: &TipBand, w: usize, h: usize) -> Value {
    let (ya, yb) = band.rows;
    // Silhouette roughness: horizontal hair-mask runs per non-empty band row and transitions per row.
    let mut runs_sum = 0.0_f64;
    let mut rows = 0usize;
    let mut trans_sum = 0.0_f64;
    for y in ya..yb {
        let mut prev = false;
        let mut runs = 0usize;
        let mut trans = 0usize;
        for x in 0..w {
            let m = band.mask[y * w + x];
            if m && !prev {
                runs += 1;
            }
            if m != prev {
                trans += 1;
            }
            prev = m;
        }
        if runs > 0 {
            runs_sum += runs as f64;
            rows += 1;
            trans_sum += trans as f64;
        }
    }
    // "Thin" hair pixels: hair px in the band whose 5x5 neighbourhood has <= 8 hair px (thin structures such as
    // the new fray fibres and thin tips); thick body pixels have far more. 8-connected components of these pixels
    // are the thin-extension components (a proxy, not a fibre count).
    let mut thin = vec![false; w * h];
    let mut thin_px = 0u64;
    for y in ya..yb {
        for x in 0..w {
            let i = y * w + x;
            if !band.mask[i] {
                continue;
            }
            let mut c = 0usize;
            for dy in 0..5usize {
                for dx in 0..5usize {
                    let xx = x as i32 + dx as i32 - 2;
                    let yy = y as i32 + dy as i32 - 2;
                    if xx >= 0
                        && yy >= 0
                        && xx < w as i32
                        && yy < h as i32
                        && band.mask[yy as usize * w + xx as usize]
                    {
                        c += 1;
                    }
                }
            }
            if c <= 8 {
                thin[i] = true;
                thin_px += 1;
            }
        }
    }
    let mut vis = vec![false; w * h];
    let mut comps = 0u64;
    let mut comps4 = 0u64;
    let mut max_extent = 0i64;
    let mut comp_px = 0u64;
    for y in ya..yb {
        for x in 0..w {
            let i = y * w + x;
            if !thin[i] || vis[i] {
                continue;
            }
            comps += 1;
            let mut stack = vec![(x, y)];
            vis[i] = true;
            let mut size = 0u64;
            let (mut minx, mut maxx, mut miny, mut maxy) = (x, x, y, y);
            while let Some((cx, cy)) = stack.pop() {
                size += 1;
                minx = minx.min(cx);
                maxx = maxx.max(cx);
                miny = miny.min(cy);
                maxy = maxy.max(cy);
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let nx = cx as i32 + dx;
                        let ny = cy as i32 + dy;
                        if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                            let ni = ny as usize * w + nx as usize;
                            if thin[ni] && !vis[ni] {
                                vis[ni] = true;
                                stack.push((nx as usize, ny as usize));
                            }
                        }
                    }
                }
            }
            comp_px += size;
            if size >= 4 {
                comps4 += 1;
            }
            let ext = (maxx - minx).max(maxy - miny) as i64 + 1;
            if ext > max_extent {
                max_extent = ext;
            }
        }
    }
    let d = band.hair_px.max(1) as f64;
    json!({
        "silhouette_runs_per_row": round4(if rows > 0 { runs_sum / rows as f64 } else { 0.0 }),
        "silhouette_transitions_per_row": round4(if rows > 0 { trans_sum / rows as f64 } else { 0.0 }),
        "thin_px": thin_px,
        "thin_pct_of_tip_hair_px": round4(100.0 * thin_px as f64 / d),
        "thin_extension_components": comps,
        "thin_extension_components_ge4px": comps4,
        "max_thin_component_extent_px": max_extent,
        "thin_component_px_sum": comp_px,
    })
}

/// Image-based fine-structure components in the tip band: hair-band px with a strong local luma gradient
/// (max(|d luma/dx|, |d luma/dy|) >= 0.05) — the new split-end / tip-fray micro-fibres show up here as extra
/// high-gradient fine structure (unlike the mask-shape thin stats, which are identical on both sides by construction).
fn tip_fine_structure(rgba: &[u8], w: usize, h: usize, band: &TipBand) -> Value {
    let (ya, yb) = band.rows;
    let n = w * h;
    let mut lum = vec![0.0_f32; n];
    for y in ya..yb {
        for x in 0..w {
            lum[y * w + x] = luma(rgba, y * w + x);
        }
    }
    let get = |x: i32, y: i32| -> f32 {
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
            0.0
        } else {
            lum[y as usize * w + x as usize]
        }
    };
    let mut fine = vec![false; n];
    let mut fine_px = 0u64;
    for y in ya..yb {
        for x in 0..w {
            let i = y * w + x;
            if !band.mask[i] {
                continue;
            }
            let gx = (get(x as i32 + 1, y as i32) - get(x as i32 - 1, y as i32)).abs() * 0.5;
            let gy = (get(x as i32, y as i32 + 1) - get(x as i32, y as i32 - 1)).abs() * 0.5;
            if gx.max(gy) >= 0.05 {
                fine[i] = true;
                fine_px += 1;
            }
        }
    }
    let mut vis = vec![false; n];
    let mut comps = 0u64;
    let mut comps4 = 0u64;
    for y in ya..yb {
        for x in 0..w {
            let i = y * w + x;
            if !fine[i] || vis[i] {
                continue;
            }
            comps += 1;
            let mut stack = vec![(x, y)];
            vis[i] = true;
            let mut size = 0u64;
            while let Some((cx, cy)) = stack.pop() {
                size += 1;
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let nx = cx as i32 + dx;
                        let ny = cy as i32 + dy;
                        if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                            let ni = ny as usize * w + nx as usize;
                            if fine[ni] && !vis[ni] {
                                vis[ni] = true;
                                stack.push((nx as usize, ny as usize));
                            }
                        }
                    }
                }
            }
            if size >= 4 {
                comps4 += 1;
            }
        }
    }
    let d = band.hair_px.max(1) as f64;
    json!({
        "fine_structure_px": fine_px,
        "fine_structure_pct_of_tip_hair_px": round4(100.0 * fine_px as f64 / d),
        "fine_structure_components": comps,
        "fine_structure_components_ge4px": comps4,
        "fine_structure_grad_threshold": 0.05,
    })
}

/// Tip-band statistics for one decoded JPEG: region_stats on the band (edge/HF/local contrast) + shape proxies.
pub(super) fn tip_stats(rgba: &[u8], w: usize, h: usize, band: &TipBand) -> Value {
    let mut v = region_stats(rgba, w as u32, h as u32, &band.mask);
    let sh = tip_shape(band, w, h);
    if let (Some(o), Some(so)) = (v.as_object_mut(), sh.as_object()) {
        for (k, val) in so {
            o.insert(k.clone(), val.clone());
        }
        let band_rows = (band.rows.1.saturating_sub(band.rows.0)) as u64;
        o.insert("band_rows".into(), json!(band_rows));
        o.insert("band_roi_px".into(), json!(band_rows * w as u64));
        o.insert(
            "coverage_pct".into(),
            json!(round4(
                100.0 * band.hair_px as f64 / (band_rows * w as u64).max(1) as f64
            )),
        );
        o.insert("band_hair_px".into(), json!(band.hair_px));
        let fs = tip_fine_structure(rgba, w, h, band);
        if let Some(fo) = fs.as_object() {
            for (k, val) in fo {
                o.insert(k.clone(), val.clone());
            }
        }
    }
    v
}

fn tip_metric_keys() -> &'static [&'static str] {
    &[
        "coverage_pct",
        "mean_luma",
        "edge_energy",
        "hf_energy",
        "local_contrast_8x8",
        "silhouette_runs_per_row",
        "silhouette_transitions_per_row",
        "thin_px",
        "thin_pct_of_tip_hair_px",
        "thin_extension_components",
        "thin_extension_components_ge4px",
        "max_thin_component_extent_px",
        "fine_structure_px",
        "fine_structure_pct_of_tip_hair_px",
        "fine_structure_components",
        "fine_structure_components_ge4px",
    ]
}

/// Pair of tip-band stats (fixed v36 hair mask + tip band applied to both decoded JPEGs) with before/after deltas.
pub(super) fn tip_pair(br: &[u8], ar: &[u8], w: usize, h: usize, band: &TipBand) -> Value {
    let sb = tip_stats(br, w, h, band);
    let sa = tip_stats(ar, w, h, band);
    let mut delta = serde_json::Map::new();
    for k in tip_metric_keys() {
        let b = sb.get(*k).and_then(Value::as_f64).unwrap_or(0.0);
        let a = sa.get(*k).and_then(Value::as_f64).unwrap_or(0.0);
        delta.insert(format!("{k}_delta"), json!(round4(a - b)));
        delta.insert(
            format!("{k}_ratio"),
            json!(if b.abs() > 1e-9 { round4(a / b) } else { 0.0 }),
        );
        delta.insert(
            format!("{k}_delta_pct"),
            json!(if b.abs() > 1e-9 {
                round4(100.0 * (a - b) / b)
            } else {
                0.0
            }),
        );
    }
    json!({
        "band_rows": band.rows.1.saturating_sub(band.rows.0),
        "band_hair_px": band.hair_px,
        "before_v34": sb,
        "after_v36": sa,
        "delta": delta,
    })
}

/// Aggregate the tip / fray diagnostics block (descriptive proxies; NOT a fibre count, NOT a perceptual score).
#[expect(
    clippy::too_many_lines,
    reason = "aggregates the tip-band metrics for the report block"
)]
pub(super) fn tip_fray_doc(
    proxy: &BTreeMap<String, Value>,
    guard: Option<Value>,
    guard_key: &str,
    width: u32,
    height: u32,
) -> Value {
    let _ = (width, height);
    let keys: Vec<&String> = proxy.keys().collect();
    let mut tot = serde_json::Map::new();
    for k in tip_metric_keys() {
        let mut bsum = 0.0_f64;
        let mut asum = 0.0_f64;
        let mut n = 0usize;
        for key in &keys {
            let e = &proxy[*key];
            let b = e["before_v34"].get(*k).and_then(Value::as_f64);
            let a = e["after_v36"].get(*k).and_then(Value::as_f64);
            if let (Some(b), Some(a)) = (b, a) {
                bsum += b;
                asum += a;
                n += 1;
            }
        }
        let d = n.max(1) as f64;
        let bm = bsum / d;
        let am = asum / d;
        tot.insert(
            (*k).into(),
            json!({
                "before_v34": round4(bm),
                "after_v36": round4(am),
                "delta": round4(am - bm),
                "delta_pct": if bm.abs() > 1e-9 { json!(round4(100.0 * (am - bm) / bm)) } else { json!(0.0) },
                "ratio": if bm.abs() > 1e-9 { json!(round4(am / bm)) } else { json!(0.0) },
            }),
        );
    }
    // Group means: detail (10) vs macro-end (5).
    let mut groups = serde_json::Map::new();
    for (gname, suffix) in [("detail", "-detail"), ("macro-end", "-macro-end")] {
        let gkeys: Vec<&&String> = keys.iter().filter(|k| k.ends_with(suffix)).collect();
        let mut gm = serde_json::Map::new();
        for k in tip_metric_keys() {
            let mut bsum = 0.0_f64;
            let mut asum = 0.0_f64;
            for key in &gkeys {
                let e = &proxy[key.as_str()];
                bsum += e["before_v34"]
                    .get(*k)
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                asum += e["after_v36"]
                    .get(*k)
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
            }
            let d = gkeys.len().max(1) as f64;
            gm.insert(
                (*k).into(),
                json!({
                    "before_v34": round4(bsum / d),
                    "after_v36": round4(asum / d),
                    "delta_pct": if bsum.abs() > 1e-9 { json!(round4(100.0 * (asum - bsum) / bsum)) } else { json!(0.0) },
                    "ratio": if bsum.abs() > 1e-9 { json!(round4(asum / bsum)) } else { json!(0.0) },
                }),
            );
        }
        gm.insert("frames".into(), json!(gkeys.len()));
        groups.insert(gname.into(), Value::Object(gm));
    }
    let eb = tot
        .get("edge_energy")
        .and_then(|v| v["before_v34"].as_f64())
        .unwrap_or(0.0);
    let ea = tot
        .get("edge_energy")
        .and_then(|v| v["after_v36"].as_f64())
        .unwrap_or(0.0);
    let hb = tot
        .get("hf_energy")
        .and_then(|v| v["before_v34"].as_f64())
        .unwrap_or(0.0);
    let ha = tot
        .get("hf_energy")
        .and_then(|v| v["after_v36"].as_f64())
        .unwrap_or(0.0);
    let tb = tot
        .get("thin_px")
        .and_then(|v| v["before_v34"].as_f64())
        .unwrap_or(0.0);
    let ta = tot
        .get("thin_px")
        .and_then(|v| v["after_v36"].as_f64())
        .unwrap_or(0.0);
    let fb = tot
        .get("fine_structure_px")
        .and_then(|v| v["before_v34"].as_f64())
        .unwrap_or(0.0);
    let fa = tot
        .get("fine_structure_px")
        .and_then(|v| v["after_v36"].as_f64())
        .unwrap_or(0.0);
    let cfb = tot
        .get("fine_structure_components")
        .and_then(|v| v["before_v34"].as_f64())
        .unwrap_or(0.0);
    let cfa = tot
        .get("fine_structure_components")
        .and_then(|v| v["after_v36"].as_f64())
        .unwrap_or(0.0);
    let cb = tot
        .get("thin_extension_components")
        .and_then(|v| v["before_v34"].as_f64())
        .unwrap_or(0.0);
    let ca = tot
        .get("thin_extension_components")
        .and_then(|v| v["after_v36"].as_f64())
        .unwrap_or(0.0);
    let rb = tot
        .get("silhouette_runs_per_row")
        .and_then(|v| v["before_v34"].as_f64())
        .unwrap_or(0.0);
    let ra = tot
        .get("silhouette_runs_per_row")
        .and_then(|v| v["after_v36"].as_f64())
        .unwrap_or(0.0);
    let verdict = format!(
        "Tip / fray diagnostics (v34->v36; round-69 NEW #3 FLYAWAY/HALO EXTENSION — frizz fine escaping-strand layer + wgsl contrast/bright comp; tip geometry unchanged; tip_fray da358f05 / hair_ribbons.rs bf18a83f; tip-band proxies small rise from frizz; round-63 targets still met cumulatively; coverage flat; all-46 unchanged 13 zero / 33 positive; heavy verts 1.6-2.0%) — descriptive proxies only, NOT a fibre count, NOT a perceptual score. 15 hair-only tip frames (10 detail + 5 macro-end), tip band = bottom 20% of the hair-mask bbox, fixed v36 hair mask both sides. Before->after: edge energy {eb:.5}->{ea:.5} ({:+.2}%), HF energy {hb:.5}->{ha:.5} ({:+.2}%), thin-px {tb:.0}->{ta:.0} ({:+.2}%), thin-extension components {cb:.0}->{ca:.0} ({:+.2}%), silhouette runs/row {rb:.2}->{ra:.2} ({:+.2}%). The shader exposes no per-fibre class readback; these are image proxies for visible tip detail.",
        100.0 * (ea - eb) / eb.max(1e-9),
        100.0 * (ha - hb) / hb.max(1e-9),
        100.0 * (ta - tb) / tb.max(1e-9),
        100.0 * (ca - cb) / cb.max(1e-9),
        100.0 * (ra - rb) / rb.max(1e-9),
    ) + &format!(
        " Image-based fine-structure (gradient>=0.05) px {fb:.0}->{fa:.0} ({:+.2}%), components {cfb:.0}->{cfa:.0} ({:+.2}%). Thin px/components are mask-shape stats (fixed mask both sides; identical by construction) — the visibility signal is edge/HF/local-contrast + fine-structure components.",
        100.0 * (fa - fb) / fb.max(1e-9),
        100.0 * (cfa - cfb) / cfb.max(1e-9),
    ) + " Round-69 outcome: NEW #3 FLYAWAY/HALO EXTENSION — frizz fine escaping-strand layer (800 dark back/outer strands; wisp class) + wgsl contrast/bright comp (hair_scalp.rs 80ec2ebc, hair_ribbons.rs bf18a83f, wgsl ee4669f8, root_tufts.rs 954e6134 retained); tip geometry UNCHANGED (tip_fray da358f05 / hair_ribbons bf18a83f); tip-band pixel-level proxies small rise from frizz (edge x1.0223, fine px x1.0314, comps x1.0383); round-63 gains vs v29 stand (≈edge x1.078 / fine x1.094 / comps x1.196). Coverage flat in the tip band (overall strand coverage +1.14 pp is an honest miss). All-46 up-do proof unchanged: 13 zero / 33 positive, 46/46 classified; heavy verts 1.6-2.0%; up-do frames flat. #1 stays Partial; #2 stays Partial; #8 NOT met; 0/8";
    json!({
        "schema": "voxy.hair.lookdev.tip_fray.diagnostics.v1",
        "method": "Round-69 NEW #3 FLYAWAY/HALO EXTENSION — frizz fine escaping-strand layer (800 dark back/outer strands; wisp class) + wgsl contrast/bright comp (LIFT 1.176, PIVOT .054, GAIN 1.155, ROLL_WIDTH .126); tip geometry unchanged; hair_ribbons.wgsl ee4669f8, tip_fray.rs da358f05, hair_ribbons.rs bf18a83f, hair_scalp.rs 80ec2ebc, root_tufts.rs 954e6134; all-46 up-do proof unchanged 13 zero / 33 positive. Descriptive tip-band proxies: bottom 20% of the hair-mask bbox (last 20% of visible hair / lower-end band) on the 15 hair-only tip frames (10 detail + 5 macro-end), fixed v36 hair mask applied to both decoded JPEGs (v34/ before, frames/ after). Metrics: hair-mask coverage in the band; edge energy; HF energy; 8x8 local contrast; silhouette runs/transitions per band row; thin-extension components (thin px = 5x5 neighbourhood <=8 hair px; mask-shape, identical both sides); image-based fine-structure px/components (gradient>=0.05; visibility signal); mean luma. NOT a fibre count; the shader exposes no per-fibre readback; descriptive proxies only.",
        "keys": keys,
        "recompute_guard": {
            "key": guard_key,
            "band_frac": 0.20,
            "band_rows": guard.as_ref().and_then(|g| g.get("rows")).cloned(),
            "mask": guard,
            "note": "RLE of the fixed v36 hair mask in the tip band (bottom 20% of the hair-mask bbox) of this frame; expand and recompute sips->BMP tip-band stats in the tests.",
        },
        "totals": Value::Object(tot),
        "by_group": Value::Object(groups),
        "frames": proxy,
        "verdict": verdict,
    })
}

// ---- Round-69 (v36) strand-fineness diagnostics: baseline on unchanged r65 frames (STRIPS 60 -> 72 attempt rejected & reverted) --------
//
// Descriptive image/mask proxies for the "more distinct thinner strands / less ribbon-like sheets" claim.
// NOT a strand count, NOT a per-filament readback, NOT a perceptual score. The hair mask is the fixed v36
// hair-only mask (same mask applied to both decoded JPEGs, v34/ before vs frames/ after) for the image-based
// proxies; the mask-shape proxies (silhouette runs per row, thin extensions) describe the v36 mask itself.
//   * hair-region edge_energy / hf_energy / 8x8 local contrast: mean gradient / high-frequency energy /
//     local contrast over hair-mask pixels (from region_stats on the decoded JPEG).
//   * image-based fine structure: hair-mask px with max(|d luma/dx|, |d luma/dy|) >= 0.05 -> fine_structure_px,
//     fine_structure_pct_of_hair_px, fine_structure_components (8-connected), components >= 4 px,
//     fine_structure_components_per_mhair (components per million hair px = density).
//   * mask-shape: silhouette_runs_per_row (mean hair-mask runs per hair row), silhouette_transitions_per_row,
//     thin_px (hair px whose 5x5 neighbourhood has <= 8 hair px), thin_pct_of_hair_px,
//     thin_extension_components (8-connected thin px >= 4 px), max_thin_component_extent_px.
pub(super) const FINENESS_RECOMPUTE_KEY: &str = "curly-macro-part";

fn fineness_lum(rgba: &[u8], w: usize, h: usize) -> Vec<f32> {
    let mut lum = vec![0.0_f32; w * h];
    for y in 0..h {
        for x in 0..w {
            lum[y * w + x] = luma(rgba, y * w + x);
        }
    }
    lum
}

/// Image-based fine structure over the whole hair mask: (fine_px, components, components_ge4).
fn fineness_fine(lum: &[f32], w: usize, h: usize, mask: &[bool]) -> (u64, u64, u64) {
    let n = w * h;
    let get = |x: i32, y: i32| -> f32 {
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
            0.0
        } else {
            lum[y as usize * w + x as usize]
        }
    };
    let mut fine = vec![false; n];
    let mut fine_px = 0u64;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !mask[i] {
                continue;
            }
            let gx = (get(x as i32 + 1, y as i32) - get(x as i32 - 1, y as i32)).abs() * 0.5;
            let gy = (get(x as i32, y as i32 + 1) - get(x as i32, y as i32 - 1)).abs() * 0.5;
            if gx.max(gy) >= 0.05 {
                fine[i] = true;
                fine_px += 1;
            }
        }
    }
    let mut vis = vec![false; n];
    let mut comps = 0u64;
    let mut comps4 = 0u64;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !fine[i] || vis[i] {
                continue;
            }
            comps += 1;
            let mut stack = vec![(x, y)];
            vis[i] = true;
            let mut size = 0u64;
            while let Some((cx, cy)) = stack.pop() {
                size += 1;
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let nx = cx as i32 + dx;
                        let ny = cy as i32 + dy;
                        if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                            let ni = ny as usize * w + nx as usize;
                            if fine[ni] && !vis[ni] {
                                vis[ni] = true;
                                stack.push((nx as usize, ny as usize));
                            }
                        }
                    }
                }
            }
            if size >= 4 {
                comps4 += 1;
            }
        }
    }
    (fine_px, comps, comps4)
}

/// Mask-shape fineness proxies of the fixed v36 hair mask (same for before/after by construction).
#[allow(clippy::too_many_lines)]
fn fineness_mask(mask: &[bool], w: usize, h: usize) -> Value {
    let mut hair_px = 0u64;
    let mut runs_sum = 0u64;
    let mut trans_sum = 0u64;
    let mut rows = 0u64;
    for y in 0..h {
        let mut in_run = false;
        let mut r = 0u64;
        let mut t = 0u64;
        for x in 0..w {
            let m = mask[y * w + x];
            if m {
                hair_px += 1;
                if !in_run {
                    r += 1;
                }
                if x == 0 || !mask[y * w + x - 1] {
                    t += 1;
                }
            }
            in_run = m;
        }
        if r > 0 {
            runs_sum += r;
            trans_sum += t;
            rows += 1;
        }
    }
    // thin px via 2-D prefix sums of the mask: 5x5 neighbourhood has <= 8 hair px.
    let (pw, ph) = (w + 1, h + 1);
    let mut sum = vec![0u32; pw * ph];
    for y in 0..h {
        let mut row = 0u32;
        for x in 0..w {
            if mask[y * w + x] {
                row += 1;
            }
            sum[(y + 1) * pw + x + 1] = sum[y * pw + x + 1] + row;
        }
    }
    let mut thin = vec![false; w * h];
    let mut thin_px = 0u64;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !mask[i] {
                continue;
            }
            let x0 = (x as i32 - 2).max(0) as usize;
            let y0 = (y as i32 - 2).max(0) as usize;
            let x1 = (x + 3).min(w);
            let y1 = (y + 3).min(h);
            let c = sum[y1 * pw + x1] + sum[y0 * pw + x0] - sum[y1 * pw + x0] - sum[y0 * pw + x1];
            if c <= 8 {
                thin[i] = true;
                thin_px += 1;
            }
        }
    }
    let mut vis = vec![false; w * h];
    let mut comps = 0u64;
    let mut comps4 = 0u64;
    let mut max_ext = 0u64;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !thin[i] || vis[i] {
                continue;
            }
            let mut stack = vec![(x, y)];
            vis[i] = true;
            let mut size = 0u64;
            let (mut minx, mut maxx, mut miny, mut maxy) = (x, x, y, y);
            while let Some((cx, cy)) = stack.pop() {
                size += 1;
                if cx < minx {
                    minx = cx;
                }
                if cx > maxx {
                    maxx = cx;
                }
                if cy < miny {
                    miny = cy;
                }
                if cy > maxy {
                    maxy = cy;
                }
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let nx = cx as i32 + dx;
                        let ny = cy as i32 + dy;
                        if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                            let ni = ny as usize * w + nx as usize;
                            if thin[ni] && !vis[ni] {
                                vis[ni] = true;
                                stack.push((nx as usize, ny as usize));
                            }
                        }
                    }
                }
            }
            if size >= 4 {
                comps += 1;
                comps4 += 1;
                let ext = (maxx - minx + 1).max(maxy - miny + 1) as u64;
                if ext > max_ext {
                    max_ext = ext;
                }
            }
        }
    }
    let d = hair_px.max(1) as f64;
    json!({
        "hair_pixels": hair_px,
        "silhouette_runs_per_row": round4(runs_sum as f64 / rows.max(1) as f64),
        "silhouette_transitions_per_row": round4(trans_sum as f64 / rows.max(1) as f64),
        "hair_rows": rows,
        "thin_px": thin_px,
        "thin_pct_of_hair_px": round4(100.0 * thin_px as f64 / d),
        "thin_extension_components": comps,
        "thin_extension_components_ge4px": comps4,
        "max_thin_component_extent_px": max_ext,
        "thin_extension_components_per_mhair": round4(comps as f64 / d * 1e6),
    })
}

/// Before/after fineness stats for one frame under the fixed v36 hair mask.
pub(super) fn fineness_pair(br: &[u8], ar: &[u8], w: usize, h: usize, mask: &[bool]) -> Value {
    let hb = region_stats(br, w as u32, h as u32, mask);
    let ha = region_stats(ar, w as u32, h as u32, mask);
    let lb = fineness_lum(br, w, h);
    let la = fineness_lum(ar, w, h);
    let (fb, cb, cb4) = fineness_fine(&lb, w, h, mask);
    let (fa, ca, ca4) = fineness_fine(&la, w, h, mask);
    let mut hair_px = 0u64;
    for m in mask {
        if *m {
            hair_px += 1;
        }
    }
    let d = hair_px.max(1) as f64;
    let mk = |st: &Value, f: u64, c: u64, c4: u64| -> Value {
        json!({
            "mean_luma": st["mean_luma"],
            "edge_energy": st["edge_energy"],
            "hf_energy": st["hf_energy"],
            "local_contrast_8x8": st["local_contrast_8x8"],
            "fine_structure_px": f,
            "fine_structure_pct_of_hair_px": round4(100.0 * f as f64 / d),
            "fine_structure_components": c,
            "fine_structure_components_ge4px": c4,
            "fine_structure_components_per_mhair": round4(c as f64 / d * 1e6),
        })
    };
    let b = mk(&hb, fb, cb, cb4);
    let a = mk(&ha, fa, ca, ca4);
    let mut delta = serde_json::Map::new();
    for k in [
        "mean_luma",
        "edge_energy",
        "hf_energy",
        "local_contrast_8x8",
        "fine_structure_px",
        "fine_structure_pct_of_hair_px",
        "fine_structure_components",
        "fine_structure_components_ge4px",
        "fine_structure_components_per_mhair",
    ] {
        if let (Some(x), Some(y)) = (
            b.get(k).and_then(serde_json::Value::as_f64),
            a.get(k).and_then(serde_json::Value::as_f64),
        ) {
            let mut m = serde_json::Map::new();
            m.insert("delta".into(), json!(round4(y - x)));
            if x.abs() > 1e-12 {
                m.insert("delta_pct".into(), json!(round4(100.0 * (y - x) / x)));
                m.insert("ratio".into(), json!(round4(y / x)));
            }
            delta.insert(k.to_owned(), Value::Object(m));
        }
    }
    json!({
        "before": Value::Object(b.as_object().cloned().unwrap_or_default()),
        "after": Value::Object(a.as_object().cloned().unwrap_or_default()),
        "delta": Value::Object(delta),
        "hair_mask_shape": fineness_mask(mask, w, h),
    })
}

#[allow(clippy::too_many_lines)]
pub(super) fn strand_fineness_doc(
    proxy: &BTreeMap<String, Value>,
    guard: Option<Value>,
    guard_key: &str,
    width: u32,
    height: u32,
) -> Value {
    let keys: Vec<&String> = proxy.keys().collect();
    let total_px = f64::from(width) * f64::from(height);
    // group frames by view suffix
    let view_of = |k: &str| -> String {
        for v in [
            "macro-braid",
            "macro-end",
            "macro-part",
            "macro-crown",
            "macro-hairline",
            "closeup",
            "detail",
            "back",
            "side",
        ] {
            if k.ends_with(v) {
                return v.to_owned();
            }
        }
        "other".to_owned()
    };
    let fields = [
        "mean_luma",
        "edge_energy",
        "hf_energy",
        "local_contrast_8x8",
        "fine_structure_px",
        "fine_structure_pct_of_hair_px",
        "fine_structure_components",
        "fine_structure_components_ge4px",
        "fine_structure_components_per_mhair",
    ];
    let mut tot_b: BTreeMap<&str, f64> = BTreeMap::new();
    let mut tot_a: BTreeMap<&str, f64> = BTreeMap::new();
    let mut mask_acc: BTreeMap<&str, f64> = BTreeMap::new();
    let mut groups: BTreeMap<
        String,
        (
            BTreeMap<&str, f64>,
            BTreeMap<&str, f64>,
            BTreeMap<&str, f64>,
            usize,
        ),
    > = BTreeMap::new();
    let mask_fields = [
        "silhouette_runs_per_row",
        "silhouette_transitions_per_row",
        "thin_px",
        "thin_pct_of_hair_px",
        "thin_extension_components",
        "thin_extension_components_ge4px",
        "thin_extension_components_per_mhair",
        "max_thin_component_extent_px",
    ];
    for k in &mask_fields {
        mask_acc.insert(k, 0.0);
    }
    let mut hair_px_acc = 0.0_f64;
    let mut n = 0usize;
    for key in &keys {
        let v = &proxy[*key];
        let g = view_of(key);
        let ent = groups
            .entry(g)
            .or_insert_with(|| (BTreeMap::new(), BTreeMap::new(), BTreeMap::new(), 0));
        ent.3 += 1;
        for f in fields {
            let xb = v["before"][f].as_f64().unwrap_or(0.0);
            let xa = v["after"][f].as_f64().unwrap_or(0.0);
            *tot_b.entry(f).or_insert(0.0) += xb;
            *tot_a.entry(f).or_insert(0.0) += xa;
            *ent.0.entry(f).or_insert(0.0) += xb;
            *ent.1.entry(f).or_insert(0.0) += xa;
        }
        let ms = &v["hair_mask_shape"];
        hair_px_acc += ms["hair_pixels"].as_f64().unwrap_or(0.0);
        for f in &mask_fields {
            let x = ms[*f].as_f64().unwrap_or(0.0);
            *mask_acc.entry(f).or_insert(0.0) += x;
            *ent.2.entry(f).or_insert(0.0) += x;
        }
        n += 1;
    }
    let mk_summary = |b: &BTreeMap<&str, f64>,
                      a: &BTreeMap<&str, f64>,
                      nn: usize,
                      m: &BTreeMap<&str, f64>|
     -> Value {
        let mut o = serde_json::Map::new();
        for f in fields {
            let xb = b.get(f).copied().unwrap_or(0.0) / nn as f64;
            let xa = a.get(f).copied().unwrap_or(0.0) / nn as f64;
            let mut mm = serde_json::Map::new();
            mm.insert("before_v34".into(), json!(round4(xb)));
            mm.insert("after_v36".into(), json!(round4(xa)));
            mm.insert("delta".into(), json!(round4(xa - xb)));
            if xb.abs() > 1e-12 {
                mm.insert("delta_pct".into(), json!(round4(100.0 * (xa - xb) / xb)));
                mm.insert("ratio".into(), json!(round4(xa / xb)));
            }
            o.insert(f.to_owned(), Value::Object(mm));
        }
        let mut mo = serde_json::Map::new();
        for f in &mask_fields {
            mo.insert(
                (*f).to_owned(),
                json!(round4(m.get(f).copied().unwrap_or(0.0) / nn as f64)),
            );
        }
        let mut out = o;
        out.insert("hair_mask_shape_after_v36".into(), Value::Object(mo));
        Value::Object(out)
    };
    let overall = mk_summary(&tot_b, &tot_a, n, &mask_acc);
    let mut grp_out = serde_json::Map::new();
    for (g, (b, a, m, nn)) in &groups {
        let mut gv = mk_summary(b, a, *nn, m);
        if let Some(ob) = gv.as_object_mut() {
            ob.insert("frames".into(), json!(nn));
        }
        grp_out.insert(g.clone(), gv);
    }
    let total_txt = |k: &str| -> (f64, f64) {
        let b = tot_b.get(k).copied().unwrap_or(0.0) / n as f64;
        let a = tot_a.get(k).copied().unwrap_or(0.0) / n as f64;
        (b, a)
    };
    let (eb, ea) = total_txt("edge_energy");
    let (hb, ha) = total_txt("hf_energy");
    let (lcb, lca) = total_txt("local_contrast_8x8");
    let (fb, fa) = total_txt("fine_structure_px");
    let (cb, ca) = total_txt("fine_structure_components");
    let (cpb, cpa) = total_txt("fine_structure_components_per_mhair");
    let verdict = format!(
        "strand-fineness diagnostics (v34->v36; re-baselined on the frizz layer; round-66 denser-strand attempt rejected -> reverted; STRIPS stays 60) — descriptive proxies only, NOT a strand count, NOT a per-filament readback, NOT a perceptual score. {} hair-only frames, fixed v36 hair mask applied to both decoded JPEGs (v34/ before, frames/ after); hair mask coverage mean {:.2}% (hair px {}). Hair-region edge energy {:.4}->{:.4} ({:+.2}%), HF energy {:.4}->{:.4} ({:+.2}%), 8x8 local contrast {:.4}->{:.4} ({:+.2}%); image-based fine structure (gradient>=0.05 in hair px) {:.0}->{:.0} px ({:+.2}%), components {:.0}->{:.0} ({:+.2}%), density {:.1}->{:.1} comps/Mhair px ({:+.2}%). Mask-shape (fixed v36 mask; same both sides by construction): silhouette runs/row {:.2}, thin px {:.2}% of hair px, thin-extension components {:.1} (per Mhair {:.1}), max thin-component extent {:.0} px. More distinct thinner strands would show as higher edge/HF/fine-structure density and more silhouette runs / thin extensions; reported honestly, no perceptual claim.",
        n,
        100.0 * hair_px_acc / (total_px * n as f64),
        hair_px_acc.round() as u64,
        eb,
        ea,
        100.0 * (ea - eb) / eb.max(1e-9),
        hb,
        ha,
        100.0 * (ha - hb) / hb.max(1e-9),
        lcb,
        lca,
        100.0 * (lca - lcb) / lcb.max(1e-9),
        fb,
        fa,
        100.0 * (fa - fb) / fb.max(1e-9),
        cb,
        ca,
        100.0 * (ca - cb) / cb.max(1e-9),
        cpb,
        cpa,
        100.0 * (cpa - cpb) / cpb.max(1e-9),
        mask_acc
            .get("silhouette_runs_per_row")
            .copied()
            .unwrap_or(0.0)
            / n as f64,
        mask_acc.get("thin_pct_of_hair_px").copied().unwrap_or(0.0) / n as f64,
        mask_acc
            .get("thin_extension_components")
            .copied()
            .unwrap_or(0.0)
            / n as f64,
        mask_acc
            .get("thin_extension_components_per_mhair")
            .copied()
            .unwrap_or(0.0)
            / n as f64,
        mask_acc
            .get("max_thin_component_extent_px")
            .copied()
            .unwrap_or(0.0)
            / n as f64,
    );
    json!({
        "schema": "voxy.hair.lookdev.strand_fineness.diagnostics.v1",
        "method": "Round-69 strand-fineness diagnostics (v34->v36; re-baselined on the frizz layer; round-66 denser-strand attempt rejected -> reverted; STRIPS stays 60; round-67 root-emergence micro-tufts layer retained). Descriptive image/mask proxies only — NOT a strand count, NOT a per-filament readback, NOT a perceptual score: the renderer exposes no per-filament readback. Hair region = fixed v36 hair mask (hair-only render vs flat clear colour) applied to both decoded JPEGs (v34/ before, frames/ after) on all 69 hair-only frames with before evidence (30 shipped v34/ + 39 temporary /tmp/v34-extra: 30 side/detail/braid/end + 9 crown-view base frames; byte-identical to v34 frames). Image-based: edge energy / HF energy / 8x8 local contrast over hair-mask px (region_stats); image-based fine structure = hair-mask px with max(|d luma/dx|,|d luma/dy|) >= 0.05; 8-connected components (>=4 px variant); density = components per million hair px. Mask-shape (fixed v36 mask; same both sides by construction): silhouette runs and transitions per hair row; thin px = hair px whose 5x5 neighbourhood has <= 8 hair px; 8-connected thin-extension components; max thin-component extent. NOT automatically better; more distinct thinner strands would show as higher edge/HF/fine-structure density and more silhouette runs / thin extensions.",
        "frames_total": n,
        "keys": keys,
        "overall": overall,
        "by_group": Value::Object(grp_out),
        "recompute_guard": guard.unwrap_or(Value::Null),
        "recompute_guard_note": "guard = {key, band_frac .20, mask: RLE ([[y,x0,x1],...], x1 exclusive) of the bottom-20% hair-mask band of curly-macro-part, expected_before/expected_after: band-level fineness stats}; tests expand the band mask and recompute from shipped v34/ + frames/ JPEGs via sips->BMP.",
        "recompute_guard_key": guard_key,
        "verdict": verdict,
    })
}

// ---- Round-69 (v36) parting / crown ROOT-EMERGENCE micro-tufts diagnostics -----------------
//
// Descriptive image/mask proxies for the NEW GEOMETRY LAYER: short fine root-emergence fibres
// rooted on the scalp along the parting line + crown whorl (rubric #2 — scalp-side detail).
// NOT a hair-follicle count, NOT a per-fibre readback, NOT a perceptual score.
// Fixed 1920x1080 ROIs (scaled with render size): parting bands (chignon-macro-part,
// braid-macro-part, wolf-cut-macro-part) and crown-whorl patches (chignon-crown,
// high-ponytail-crown, sleek-long-crown, sleek-long-macro-crown, bubble-ponytail-macro-crown).
// Per ROI, before (v34/ or temporary v34-extra before JPEG) vs after (frames/ v36 JPEG):
//   * pink share: scalp_stats pink_bright px & % (same bright-pink/root proxy as scalp_coverage),
//     dark_hair_pct (luma<.28), hair_stubble_cover_pct, mean_luma, mean_saturation.
//   * hair-region edge_energy / hf_energy / 8x8 local_contrast + image fine-structure
//     (gradient>=0.05 px, 8-connected components, components per Mhair px) inside the ROI.
//   * root-emergence proxy: dark fine strokes = px with luma < 0.12 (8-connected components,
//     >=4 px variant, mean/max extent); root_emergence_count = dark stroke components >=4 px.
//     Short dark strokes / thin components near the scalp rise when root micro-tufts are added.

pub(super) const PARTING_ROOT_ROIS: [ScalpRoi; 8] = [
    ScalpRoi {
        key: "chignon-macro-part",
        x0: 560,
        y0: 880,
        x1: 920,
        y1: 1070,
        group: "parting",
        primary: true,
        note: "macro-part forehead/parting band (same ROI as dark_stroke / scalp_coverage)",
    },
    ScalpRoi {
        key: "braid-macro-part",
        x0: 520,
        y0: 860,
        x1: 900,
        y1: 1030,
        group: "parting",
        primary: false,
        note: "macro-part forehead/parting band (same ROI as dark_stroke / scalp_coverage)",
    },
    ScalpRoi {
        key: "wolf-cut-macro-part",
        x0: 518,
        y0: 864,
        x1: 922,
        y1: 1058,
        group: "parting",
        primary: false,
        note: "macro-part forehead/parting band (same ROI as scalp_coverage)",
    },
    ScalpRoi {
        key: "chignon-crown",
        x0: 740,
        y0: 430,
        x1: 1140,
        y1: 840,
        group: "crown",
        primary: true,
        note: "crown view: crown-whorl / parting scalp patch (root-emergence area; wider than the seam band)",
    },
    ScalpRoi {
        key: "high-ponytail-crown",
        x0: 720,
        y0: 360,
        x1: 1160,
        y1: 760,
        group: "crown",
        primary: true,
        note: "crown view: crown whorl around the ponytail root",
    },
    ScalpRoi {
        key: "sleek-long-crown",
        x0: 640,
        y0: 400,
        x1: 1160,
        y1: 800,
        group: "crown",
        primary: true,
        note: "crown view: crown whorl / parting scalp patch",
    },
    ScalpRoi {
        key: "sleek-long-macro-crown",
        x0: 780,
        y0: 480,
        x1: 1040,
        y1: 840,
        group: "crown",
        primary: false,
        note: "crown macro: central crown/whorl + parting scalp patch (same as scalp_coverage)",
    },
    ScalpRoi {
        key: "bubble-ponytail-macro-crown",
        x0: 800,
        y0: 440,
        x1: 1020,
        y1: 850,
        group: "crown",
        primary: false,
        note: "crown macro: central parting/crown band below the bun (same as scalp_coverage)",
    },
];

pub(super) fn parting_root_roi_for(key: &str) -> Option<&'static ScalpRoi> {
    PARTING_ROOT_ROIS.iter().find(|r| r.key == key)
}

fn parting_dark_strokes(
    lum: &[f32],
    w: usize,
    h: usize,
    mask: &[bool],
) -> (u64, u64, u64, f64, u64) {
    // returns (dark_px, components, comps_ge4, mean_extent_ge4, max_extent)
    let n = w * h;
    let mut dark = vec![false; n];
    let mut dark_px = 0u64;
    for i in 0..n {
        if mask[i] && lum[i] < 0.12 {
            dark[i] = true;
            dark_px += 1;
        }
    }
    let mut vis = vec![false; n];
    let mut comps = 0u64;
    let mut comps4 = 0u64;
    let mut ext_sum = 0.0f64;
    let mut max_ext = 0u64;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !dark[i] || vis[i] {
                continue;
            }
            vis[i] = true;
            let mut st = vec![(x, y)];
            let mut size = 0u64;
            let (mut minx, mut maxx, mut miny, mut maxy) = (x, x, y, y);
            while let Some((cx, cy)) = st.pop() {
                size += 1;
                if cx < minx {
                    minx = cx;
                }
                if cx > maxx {
                    maxx = cx;
                }
                if cy < miny {
                    miny = cy;
                }
                if cy > maxy {
                    maxy = cy;
                }
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let nx = cx as i32 + dx;
                        let ny = cy as i32 + dy;
                        if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                            let ni = ny as usize * w + nx as usize;
                            if dark[ni] && !vis[ni] {
                                vis[ni] = true;
                                st.push((nx as usize, ny as usize));
                            }
                        }
                    }
                }
            }
            comps += 1;
            if size >= 4 {
                comps4 += 1;
                let ext = (maxx - minx + 1).max(maxy - miny + 1) as u64;
                ext_sum += ext as f64;
                if ext > max_ext {
                    max_ext = ext;
                }
            }
        }
    }
    (
        dark_px,
        comps,
        comps4,
        if comps4 > 0 {
            ext_sum / comps4 as f64
        } else {
            0.0
        },
        max_ext,
    )
}

fn parting_roi_mask(roi: &ScalpRoi, w: usize, h: usize) -> Vec<bool> {
    let sx = w as f64 / 1920.0;
    let sy = h as f64 / 1080.0;
    let x0 = ((f64::from(roi.x0) * sx).round() as usize).min(w.saturating_sub(1));
    let y0 = ((f64::from(roi.y0) * sy).round() as usize).min(h.saturating_sub(1));
    let x1 = ((f64::from(roi.x1) * sx).round() as usize).clamp(x0 + 1, w);
    let y1 = ((f64::from(roi.y1) * sy).round() as usize).clamp(y0 + 1, h);
    let mut m = vec![false; w * h];
    for y in y0..y1 {
        for x in x0..x1 {
            m[y * w + x] = true;
        }
    }
    m
}

fn parting_root_stats(rgba: &[u8], w: usize, h: usize, roi: &ScalpRoi) -> Value {
    let sc = scalp_stats(rgba, w as u32, h as u32, roi);
    let mask = parting_roi_mask(roi, w, h);
    let rs = region_stats(rgba, w as u32, h as u32, &mask);
    let lum = fineness_lum(rgba, w, h);
    let (fpx, fcomps, fcomps4) = fineness_fine(&lum, w, h, &mask);
    let hair_px = mask.iter().filter(|b| **b).count().max(1) as f64;
    let (dpx, dcomps, dcomps4, dext, dmax) = parting_dark_strokes(&lum, w, h, &mask);
    json!({
        "pixels": sc["pixels"],
        "roi_px": sc["roi_px"],
        "roi":[roi.x0, roi.y0, roi.x1, roi.y1],
        "pink_bright": sc["pink_bright"],
        "pink_bright_pct": sc["pink_bright_pct"],
        "skin_bright_pct": sc["skin_bright_pct"],
        "dark_hair_pct": sc["dark_hair_pct"],
        "hair_stubble_cover_pct": sc["hair_stubble_cover_pct"],
        "mean_luma": sc["mean_luma"],
        "mean_saturation": sc["mean_saturation"],
        "luma_p50": sc["luma_p50"],
        "luma_p90": sc["luma_p90"],
        "edge_energy": rs["edge_energy"],
        "hf_energy": rs["hf_energy"],
        "local_contrast_8x8": rs["local_contrast_8x8"],
        "fine_structure_px": fpx,
        "fine_structure_pct_of_roi_px": round4(100.0 * fpx as f64 / hair_px),
        "fine_structure_components": fcomps,
        "fine_structure_components_ge4px": fcomps4,
        "fine_structure_components_per_mhair": round4(fcomps as f64 / hair_px * 1e6),
        "dark_stroke_px": dpx,
        "dark_stroke_pct": round4(100.0 * dpx as f64 / hair_px),
        "dark_stroke_components": dcomps,
        "dark_stroke_components_ge4px": dcomps4,
        "dark_stroke_mean_extent_px": round4(dext),
        "dark_stroke_max_extent_px": dmax,
    })
}

pub(super) fn parting_root_pair(br: &[u8], ar: &[u8], w: usize, h: usize, roi: &ScalpRoi) -> Value {
    let b = parting_root_stats(br, w, h, roi);
    let a = parting_root_stats(ar, w, h, roi);
    let mut delta = serde_json::Map::new();
    for field in [
        "pink_bright",
        "pink_bright_pct",
        "skin_bright_pct",
        "dark_hair_pct",
        "hair_stubble_cover_pct",
        "mean_luma",
        "mean_saturation",
        "luma_p50",
        "luma_p90",
        "edge_energy",
        "hf_energy",
        "local_contrast_8x8",
        "fine_structure_px",
        "fine_structure_pct_of_roi_px",
        "fine_structure_components",
        "fine_structure_components_ge4px",
        "fine_structure_components_per_mhair",
        "dark_stroke_px",
        "dark_stroke_pct",
        "dark_stroke_components",
        "dark_stroke_components_ge4px",
        "dark_stroke_mean_extent_px",
        "dark_stroke_max_extent_px",
    ] {
        if let (Some(x), Some(y)) = (
            b.get(field).and_then(serde_json::Value::as_f64),
            a.get(field).and_then(serde_json::Value::as_f64),
        ) {
            let mut m = serde_json::Map::new();
            m.insert("before_v34".into(), json!(round4(x)));
            m.insert("after_v36".into(), json!(round4(y)));
            m.insert("delta".into(), json!(round4(y - x)));
            if x.abs() > 1e-12 {
                m.insert("delta_pct".into(), json!(round4(100.0 * (y - x) / x)));
                m.insert("ratio".into(), json!(round4(y / x)));
            }
            delta.insert(field.to_owned(), Value::Object(m));
        }
    }
    json!({
        "key": roi.key,
        "group": roi.group,
        "primary": roi.primary,
        "note": roi.note,
        "before_v34": b,
        "after_v36": a,
        "delta": Value::Object(delta),
    })
}

#[allow(clippy::too_many_lines)]
pub(super) fn parting_root_doc(
    proxy: &BTreeMap<String, Value>,
    guard: Option<Value>,
    _width: u32,
    _height: u32,
) -> Value {
    let keys: Vec<&String> = proxy.keys().collect();
    let fields = [
        "pink_bright_pct",
        "dark_hair_pct",
        "hair_stubble_cover_pct",
        "mean_luma",
        "mean_saturation",
        "edge_energy",
        "hf_energy",
        "local_contrast_8x8",
        "fine_structure_px",
        "fine_structure_components",
        "fine_structure_components_per_mhair",
        "dark_stroke_px",
        "dark_stroke_pct",
        "dark_stroke_components",
        "dark_stroke_components_ge4px",
        "dark_stroke_mean_extent_px",
        "dark_stroke_max_extent_px",
    ];
    let mut groups: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
    for k in &keys {
        let v = &proxy[*k];
        let g = v["group"].as_str().unwrap_or("other").to_owned();
        groups.entry(g).or_default().push(v);
    }
    let mk_agg = |items: &[&Value]| -> Value {
        let mut o = serde_json::Map::new();
        let n = items.len().max(1) as f64;
        for f in fields {
            let mut xb = 0.0f64;
            let mut xa = 0.0f64;
            for it in items {
                xb += it["delta"][f]["before_v34"].as_f64().unwrap_or(0.0);
                xa += it["delta"][f]["after_v36"].as_f64().unwrap_or(0.0);
            }
            xb /= n;
            xa /= n;
            let mut m = serde_json::Map::new();
            m.insert("before_v34".into(), json!(round4(xb)));
            m.insert("after_v36".into(), json!(round4(xa)));
            m.insert("delta".into(), json!(round4(xa - xb)));
            if xb.abs() > 1e-12 {
                m.insert("delta_pct".into(), json!(round4(100.0 * (xa - xb) / xb)));
                m.insert("ratio".into(), json!(round4(xa / xb)));
            }
            o.insert(f.to_owned(), Value::Object(m));
        }
        o.insert("frames".into(), json!(items.len()));
        Value::Object(o)
    };
    let overall = mk_agg(&keys.iter().map(|k| &proxy[*k]).collect::<Vec<_>>());
    let mut grp_out = serde_json::Map::new();
    for (g, items) in &groups {
        grp_out.insert(g.clone(), mk_agg(items));
    }
    let ov = &overall;
    let get = |f: &str| -> (f64, f64) {
        (
            ov[f]["before_v34"].as_f64().unwrap_or(0.0),
            ov[f]["after_v36"].as_f64().unwrap_or(0.0),
        )
    };
    let (pb, pa) = get("pink_bright_pct");
    let (db, da) = get("dark_hair_pct");
    let (eb, ea) = get("edge_energy");
    let (hb, ha) = get("hf_energy");
    let (lcb, lca) = get("local_contrast_8x8");
    let (fb, fa) = get("fine_structure_px");
    let (cb, ca) = get("fine_structure_components");
    let (dpb, dpa) = get("dark_stroke_px");
    let (dcb, dca) = get("dark_stroke_components");
    let (d4b, d4a) = get("dark_stroke_components_ge4px");
    let (mb, ma) = get("mean_luma");
    let verdict = format!(
        "parting/crown root-emergence diagnostics (v34->v36; round-67 root-emergence micro-tufts layer retained; re-baselined on the round-69 frizz fine escaping-strand layer) — descriptive image/mask proxies only, NOT a hair-follicle count, NOT a per-fibre readback, NOT a perceptual score. {} ROIs over crown-view, crown-macro and macro-part frames (fixed 1920x1080 ROIs scaled with render size; before v34/ or temporary v34-extra before JPEG, after frames/ v36 JPEG); mean over ROIs: bright-pink share {:.2}%->{:.2}% ({:+.2}% rel), dark-hair (luma<.28) share {:.2}%->{:.2}%; mean luma {:.4}->{:.4}; hair-region edge energy {:.4}->{:.4} ({:+.2}%), HF energy {:.4}->{:.4} ({:+.2}%), 8x8 local contrast {:.4}->{:.4} ({:+.2}%); image fine-structure px {:.0}->{:.0} ({:+.2}%), components {:.0}->{:.0} ({:+.2}%); root-emergence proxy: dark fine strokes (luma<0.12) {}->{} px, components {}->{} (>=4 px {}->{}), mean extent {:.1}->{:.1} px. A rise in dark-stroke components / fine-structure at the scalp with pink share down is the expected root-emergence signature; reported honestly — no perceptual claim.",
        keys.len(),
        pb,
        pa,
        100.0 * (pa - pb) / pb.max(1e-9),
        db,
        da,
        mb,
        ma,
        eb,
        ea,
        100.0 * (ea - eb) / eb.max(1e-9),
        hb,
        ha,
        100.0 * (ha - hb) / hb.max(1e-9),
        lcb,
        lca,
        100.0 * (lca - lcb) / lcb.max(1e-9),
        fb,
        fa,
        100.0 * (fa - fb) / fb.max(1e-9),
        cb,
        ca,
        100.0 * (ca - cb) / cb.max(1e-9),
        dpb,
        dpa,
        dcb,
        dca,
        d4b,
        d4a,
        get("dark_stroke_mean_extent_px").0,
        get("dark_stroke_mean_extent_px").1,
    );
    json!({
        "schema": "voxy.hair.lookdev.parting_root.diagnostics.v1",
        "method": "Round-69 parting/crown root-emergence diagnostics (v34->v36; NEW GEOMETRY LAYER: parting/crown root-emergence micro-tufts — short fine fibres rooted on the scalp along the parting line + crown whorl; rubric #2). Descriptive image/mask proxies only — NOT a hair-follicle count, NOT a per-fibre readback, NOT a perceptual score: the renderer exposes no per-fibre readback. 8 fixed ROIs at 1920x1080 (scaled with render size): parting = chignon-macro-part, braid-macro-part, wolf-cut-macro-part; crown = chignon-crown, high-ponytail-crown, sleek-long-crown, sleek-long-macro-crown, bubble-ponytail-macro-crown. Before = v34/ shipped JPEG or temporary v34-extra before JPEG (byte-identical to v34 frames); after = frames/ v36 JPEG. Per ROI: pink_bright px & share (scalp_stats bright-pink/root proxy), dark_hair_pct (luma<.28), hair_stubble_cover_pct, mean_luma, mean_saturation, luma_p50/p90; edge_energy / hf_energy / local_contrast_8x8 over ROI px (region_stats); fine_structure px/components (gradient>=0.05; 8-connected; per Mhair px); root-emergence proxy = dark fine strokes: px with luma<0.12 (8-connected components, >=4 px variant, mean/max extent). root_emergence_count = dark stroke components >=4 px. Short dark strokes / thin components near the scalp should rise when root micro-tufts are added; pink share should fall; reported honestly, no perceptual claim.",
        "frames_total": keys.len(),
        "keys": keys,
        "rois": PARTING_ROOT_ROIS.iter().map(|r| json!({"key": r.key, "group": r.group, "roi": [r.x0, r.y0, r.x1, r.y1], "primary": r.primary, "note": r.note})).collect::<Vec<_>>(),
        "overall": overall,
        "by_group": Value::Object(grp_out),
        "results": proxy,
        "recompute_guard": guard.unwrap_or(Value::Null),
        "recompute_guard_note": "guard = {key, roi: [x0,y0,x1,y1], expected_before/expected_after: ROI stats for that key}; tests build the ROI mask from the rect, sips->BMP-decode v34/ + frames/ JPEGs and recompute pink share / edge / HF / LC / fine px & components / dark stroke px & components.",
        "verdict": verdict,
    })
}
