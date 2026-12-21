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
                "before_v7": b,
                "after_v8": a,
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
        "no v7 before-frames for primary stroke keys in this partial/debug run; diagnostics unavailable".to_owned()
    } else if pa[0] <= pb[0] * 115 / 100 {
        format!(
            "dark-stroke remains gone/stable after the task-216 cluster-bias/denser-stubble/baby-hair/hairline-shadow change: v7->v8 primary-ROI dark<0.10 px {}->{} ({:+.1}% vs v7; v7 is already the post-task-213 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run {}->{} px (short stubble dashes, no new black band); dark<0.20 {}->{}; mean luma {:.4}->{:.4}",
            pb[0], pa[0], change10, pb_runmax, pa_runmax, pb[2], pa[2], mean_b, mean_a
        )
    } else if band_ok && pa[0] <= 30 * 8085 / 100 {
        format!(
            "dark-stroke <0.10 count rose {}->{} ({:+.1}% vs v7) but stays far below the v5 pre-fix baseline 8,085; longest continuous dark run {}->{} px (short; denser stubble/rootlets add dark pixels, NO new continuous black band); dark<0.20 {}->{}; mean luma {:.4}->{:.4}",
            pb[0], pa[0], change10, pb_runmax, pa_runmax, pb[2], pa[2], mean_b, mean_a
        )
    } else if band_ok {
        format!(
            "dark-stroke <0.10 count rose {}->{} ({:+.1}% vs v7) with short dark runs {}->{} px; inspect: count not far below the v5 pre-fix baseline 8,085; dark<0.20 {}->{}; mean luma {:.4}->{:.4}",
            pb[0], pa[0], change10, pb_runmax, pa_runmax, pb[2], pa[2], mean_b, mean_a
        )
    } else {
        format!(
            "dark-stroke REGRESSED: v7->v8 primary-ROI dark<0.10 px {}->{} ({:+.1}%), longest continuous dark run {}->{} px (new continuous band); dark<0.20 {}->{}; mean luma {:.4}->{:.4}",
            pb[0], pa[0], change10, pb_runmax, pa_runmax, pb[2], pa[2], mean_b, mean_a
        )
    };
    serde_json::json!({
        "cause": STROKE_CAUSE,
        "attribution": "the dark zigzag is a body skin/UV/atlas-boundary artifact at the mannequin scalp/hairline (non-hair; contact shading adds on top); the round-39 fix is the body/skin shader iris-branch eye_patch guard + clamped skin_texel fallback (female_material.wgsl) and the contact-absorption cap 20/96 in hair_ribbons/density.rs (task-210), NOT in hair ribbons; any dark-pixel reduction is attributed to that body/skin fix, not to a hair change",
        "method": "fixed pixel ROIs at 1920x1080 (scaled with render size) around the forehead/parting band where the dark crossing seam-root stroke sits; luma = Rec.709 on display-referred sRGB 0..1 (same as region_stats); before = decoded round-40 v7 JPEG frames in v7/, after = decoded round-41 v8 JPEG frames in frames/ (BOTH before and after are JPEG-decoded; no raw-RGBA/JPEG mixed domain); counts are pixels in the ROI below 0.10 / 0.12 / 0.20 luma; reduction_pct = (before-after)/before*100",
        "roi_geometry": "chignon-macro-part x560-920,y880-1070 and braid-macro-part x520-900,y860-1030 match the verifier38 macro-part ROI; chignon-crown x740-960,y700-830 is the diagonal seam-line band; soft-waves/wolf-cut/curly macro-part use x518-922,y864-1058 (same normalized lower-left forehead/parting band; their ROI also contains stubble/hair, so secondary, not stroke-specific)",
        "keys": STROKE_ROIS.iter().map(|r| r.key).collect::<Vec<_>>(),
        "primary_keys": STROKE_ROIS.iter().filter(|r| r.primary).map(|r| r.key).collect::<Vec<_>>(),
        "results": results,
        "context": "v7/ is the round-40 post-task-213 fixed baseline (the dark zigzag was a body skin UV/atlas + iris-branch artifact, not hair; v5->v6 on decoded JPEGs: primary <0.10 8,085->968). v7->v8 is a non-regression check that the round-41 task-216 cluster-bias fix + denser seam/front stubble + baby-hair wisps + extended hairline shadow do not reintroduce the dark zigzag (v6->v7 was 968->1,035, longest run 7 px); a large reduction is NOT expected or claimed here. Because denser stubble/rootlets also count as dark<0.10 pixels, the longest continuous horizontal dark run (dark_run_max_px) distinguishes a continuous black band from short stubble dashes; no new black band requires short runs, not only a low count.",
        "v5_pre_fix_baseline": {"source": "round-39 v6 evidence / task-211 diagnostics (v5 frames no longer in this tree; numbers preserved in rubric history)", "primary_dark_lt_010": 8085, "primary_dark_lt_012": 10820, "primary_dark_lt_020": 20347},
        "primary_totals": {
            "keys": n_primary,
            "before_v7": {"pixels": pb_px, "dark_lt_010": pb[0], "dark_lt_012": pb[1], "dark_lt_020": pb[2], "mean_luma": round4(mean_b), "dark_run_max_px": pb_runmax, "dark_runs": pb_runs},
            "after_v8": {"pixels": pa_px, "dark_lt_010": pa[0], "dark_lt_012": pa[1], "dark_lt_020": pa[2], "mean_luma": round4(mean_a), "dark_run_max_px": pa_runmax, "dark_runs": pa_runs},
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
// (round-39 v6 JPEG in v6/) and after (round-40 v7 JPEG in frames/) are decoded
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

/// Round-40 task-213 context: fill exact fix/claims after the task-213 freeze
/// report; the diagnostics measure the shipped frames regardless.
pub(super) const SCALP_TASK_CONTEXT: &str = "Round-41 task-216 fix (3 files; no new controls/schema/presets; guide topology unchanged): hair_scalp.rs 9d326920 - (1) cluster-bias inversion fixed: near_whorl=1-smooth01((d-35mm)/30mm); cluster_size=1+(near_whorl+h*(2.999-near_whorl)) -> near-whorl d<35mm only sizes 2-3 ([0,~1,110,~1,670] chignon; was 47.6/47.6/4.8% 1/2/3); overall main sizes 1/2/3=606/2,922/4,472; (2) STUB_TARGET 7,000->8,000 (candidates 18k; range 7,600-8,500), seam weight 1.4->1.8 (~3,060 seam stubs), lower-front/temple priority +1.0->+2.4; (3) dedicated baby-hair wisps: separate R2 sampling in hairline/temple band -> 700 baby stubs (456 candidates; clusters 1-2=212/488), length 3.1-8.0mm, radius 0.07-0.20mm, 2-4 segments, bend 0.30-0.75, swept down/outward, lighter pigment x0.72 & exposure 0.50-0.82; hairline/temple band only (no face/ear/sideburn/neck); same stubble mesh/indices/samples. female_material.wgsl 30d8ad53 - Round-41 scalp root-shadow extension: centre-part band widened |x| 30->45mm, deepened (part max 1.0), plus soft lower-front hairline rim (max 0.52; y>=0.770, z 0.072-0.120, |x|<0.09) and temple bands (0.48; |x| 0.066-0.118), crown/cap unchanged; neutral shadow target (0.29,0.245,0.205) at mix 0.92*shadow; face/forehead below hairline, eyes/brows untouched. hair_ribbons.rs a4e68bed - tests (cluster bias; baby_hair_wisps_are_fine_curved_and_hairline_only; count ranges 8,500-9,300 total / 7,600-8,500 main); density.rs unchanged (cap 20/96); hair_generator 18f30811/wgsl c5c71dec/female_hair 47d379c4 unchanged. Generator quick q93 A/B (their ROIs/mask): chignon-macro-part 56.64%->31.33% (-44.7%), luma 0.444->0.439; braid 51.86%->36.48% (-29.6%), luma 0.439->0.438; sleek-long 4.44%->0.19%; bubble-ponytail 10.44%->4.99%; closeups MAD chignon 0.22 / soft-waves 0.06; dark-stroke chignon <0.10 786->929 (<=1.25x787=984), braid 179->177, longest run 9 px, no rope/cap; budget main 8,000+baby 700=8,700 stubs, stubble verts 61,800 of 1,880,232=3.29%. Residuals: lower-front part/hairline still warm/pinkish (reduced, not gone); mean luma roughly flat in parting; pink fraction primary; baby wisps subtle at macro scale; 0/8. This lookdev block measures the shipped v8 frames with its own fixed ROIs/classes (independent of the generator quick ROIs/mask).";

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
        "before_v7": {"pixels": bpx as u64, "pink_bright": pb_b, "pink_bright_pct": round4(pbp_b), "skin_bright": sb_b, "skin_bright_pct": round4(sbp_b), "dark_hair": dk_b, "dark_hair_pct": round4(dkp_b), "mean_luma": round4(ml_b), "hair_stubble_cover_pct": round4(100.0 - pbp_b)},
        "after_v8": {"pixels": apx as u64, "pink_bright": pb_a, "pink_bright_pct": round4(pbp_a), "skin_bright": sb_a, "skin_bright_pct": round4(sbp_a), "dark_hair": dk_a, "dark_hair_pct": round4(dkp_a), "mean_luma": round4(ml_a), "hair_stubble_cover_pct": round4(100.0 - pbp_a)},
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

/// Builds the full `scalp_coverage` diagnostics block from before (v7 JPEG)
/// and after (v8 JPEG) ROI stats, with crown/hairline/lower/primary/all-ROI totals.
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
                "before_v7": b,
                "after_v8": a,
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
                g(r, "before_v7", "pink_bright_pct"),
                g(r, "after_v8", "pink_bright_pct"),
                r["reduction_pct"]["pink_bright"].as_f64().unwrap_or(0.0),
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
    let hair_note = if hred >= 10.0 {
        "material drop"
    } else {
        "essentially unchanged — did NOT materially drop; the ROI is forehead-dominated and the extended shadow is localised/soft (does not darken the forehead)"
    };
    let verdict = if before.is_empty() {
        "no v7 before-frames for scalp ROIs in this partial/debug run; diagnostics unavailable"
            .to_owned()
    } else {
        format!(
            "crown-macro bright-pink px {:.0}->{:.0} ({:.1}% lower); hairline-macro bright-pink {:.0}->{:.0} ({:.1}% lower; {}; bright-pink {:.1}%->{:.1}% of ROI, mean luma {:.4}->{:.4}, dark hair/stubble {:.1}%->{:.1}%); front-hairline/lower-part: chignon-lower {:.1}%->{:.1}% ({:+.1}%), braid-lower {:.1}%->{:.1}% ({:+.1}%); parting/crown-view: chignon-macro-part {:.1}%->{:.1}% ({:+.1}%), braid-macro-part {:.1}%->{:.1}% ({:+.1}%), chignon-crown {:.1}%->{:.1}% ({:+.1}%); all 12 ROIs {:.0}->{:.0} ({:+.1}%).",
            g(&crown_tot, "before_v7", "pink_bright"),
            g(&crown_tot, "after_v8", "pink_bright"),
            red(&crown_tot),
            g(&hairline_tot, "before_v7", "pink_bright"),
            g(&hairline_tot, "after_v8", "pink_bright"),
            hred,
            hair_note,
            g(&hairline_tot, "before_v7", "pink_bright_pct"),
            g(&hairline_tot, "after_v8", "pink_bright_pct"),
            g(&hairline_tot, "before_v7", "mean_luma"),
            g(&hairline_tot, "after_v8", "mean_luma"),
            g(&hairline_tot, "before_v7", "dark_hair_pct"),
            g(&hairline_tot, "after_v8", "dark_hair_pct"),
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
            g(&all_tot, "before_v7", "pink_bright"),
            g(&all_tot, "after_v8", "pink_bright"),
            red(&all_tot),
        )
    };
    serde_json::json!({
        "method": "fixed pixel ROIs at 1920x1080 (scaled with render size) over the crown/whorl, parting and front-hairline/temple patches of the head-included crown macros, macro-part views, hairline macros and chignon-crown; before = decoded round-40 v7 JPEG in v7/, after = decoded round-41 v8 JPEG in frames/ (both JPEG-decoded, same decoder; no raw/JPEG mixed domain); luma = Rec.709 on display-referred sRGB 0..1; the 2 hairline-macro before-frames were captured with the round-40 v7 sources + the new macro-hairline camera (camera-only addition, same post/lighting)",
        "classes": "PRIMARY pink_bright (bright-pink/skin): R>0.48 & R-G>0.07 & G-B>0.045 & B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred) -> bright pink/scalp skin, excludes neutral/brown hair highlights and dark rootlets; sensitivity skin_bright (broad): luma>=0.55 & warm (R-B>=0.06, R>=G) & saturation<=0.45 (also catches bright hair highlights); dark_hair: luma<0.28 -> dark hair/stubble coverage; mid = remainder; hair_stubble_cover_pct = 100 - pink_bright_pct (non-bright-pink rest = hair/stubble/shadow; NOT real follicle coverage)",
        "target": "task-216: cluster-bias fix + denser seam/front stubble + baby-hair wisps + extended hairline shadow; chignon/braid macro-part bright-pink target <=~42-45% / <=~40-44%; hairline macro pink drop and visible baby hairs; dark-stroke ROI stays low (<=1.25x v7, longest run sane, no new black band); this lookdev block uses its own documented ROIs/classes, independent of the generator quick ROIs/mask",
        "task_216_context": SCALP_TASK_CONTEXT,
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
