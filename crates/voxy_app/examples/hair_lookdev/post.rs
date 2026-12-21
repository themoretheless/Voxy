//! Image-space studio presentation for the hair look-dev closeups.
//!
//! This is presentation only: a synthetic studio backdrop gradient replaces the
//! flat grey clear colour behind the rendered subject, then a gentle filmic
//! tone/contrast/saturation curve, a soft vignette and low-amplitude deterministic
//! grain are applied to the whole frame. No geometry, shading, hair colour,
//! sharpening, cloning, texture synthesis or depth-of-field blur is added; the
//! grain is uniform sensor-like noise, not strand detail. The flat-grey baseline
//! is the untouched render (used for the A/B comparison).

/// sRGB encoding of the renderer's `STUDIO_CLEAR` (0.11, 0.12, 0.14 linear).
pub const BG_SRGB: [u8; 3] = [93, 97, 105];

/// Tunable presentation parameters (all display-referred, deterministic).
#[derive(Clone, Copy, Debug)]
pub struct StudioLook {
    /// Linear-light exposure multiplier before the tone curve.
    pub exposure: f32,
    /// Contrast exponent around the 0.18 linear pivot (1.0 = neutral).
    pub contrast: f32,
    /// Linear-light saturation (1.0 = neutral).
    pub saturation: f32,
    /// Gentle highlight shoulder strength (`x / (1 + shoulder*x)`).
    pub shoulder: f32,
    /// Linear-light RGB balance (kept close to neutral: slight warm key).
    pub balance: [f32; 3],
    /// Vignette strength (0 = none, 1 = heavy); edge falloff is smooth.
    pub vignette: f32,
    /// Grain amplitude in 8-bit sRGB units (0 = none); uniform noise, not detail.
    pub grain: f32,
    /// Deterministic grain seed.
    pub seed: u64,
}

impl Default for StudioLook {
    fn default() -> Self {
        Self {
            exposure: 1.10,
            contrast: 1.06,
            saturation: 1.04,
            shoulder: 0.12,
            balance: [1.02, 1.0, 0.985],
            vignette: 0.22,
            grain: 2.0,
            seed: 0x5EED_1234,
        }
    }
}

#[inline]
fn srgb_to_linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn linear_to_srgb(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// Studio backdrop: a warm charcoal vertical gradient with a soft overhead
/// studio-light pool behind the subject and a subtle darker floor falloff.
/// Pure procedural pixels; no photographic background is copied.
#[must_use]
pub fn backdrop(x: u32, y: u32, width: u32, height: u32) -> [f32; 3] {
    let u = x as f32 / (width.max(2) - 1) as f32;
    let v = y as f32 / (height.max(2) - 1) as f32;
    let top = [62.0_f32, 57.0, 53.0];
    let bottom = [24.0_f32, 22.0, 21.0];
    let mut c = [0.0_f32; 3];
    for i in 0..3 {
        c[i] = top[i] + (bottom[i] - top[i]) * v.powf(1.15);
    }
    // Soft studio pool centred slightly above the middle.
    let dx = (u - 0.5) / 0.62;
    let dy = (v - 0.42) / 0.46;
    let pool = (-(dx * dx + dy * dy)).exp() * 24.0;
    c[0] += pool * 1.00;
    c[1] += pool * 0.94;
    c[2] += pool * 0.84;
    // Subtle cool rim light low in the frame so the backdrop is not monochrome.
    let dx2 = (u - 0.82) / 0.40;
    let dy2 = (v - 0.78) / 0.34;
    let cool = (-(dx2 * dx2 + dy2 * dy2)).exp() * 7.0;
    c[0] += cool * 0.75;
    c[1] += cool * 0.88;
    c[2] += cool * 1.00;
    c
}

/// Soft subject/backdrop mask from the flat-grey render: 0 on the clear colour,
/// 1 on pixels clearly distinct from it, smooth over anti-aliased edges.
/// `d` = max channel distance in 8-bit sRGB units.
#[must_use]
pub fn subject_alpha(raw: &[u8], width: u32, height: u32, bg: [u8; 3]) -> Vec<f32> {
    let mut alpha = vec![0.0_f32; (width * height) as usize];
    for (index, slot) in alpha.iter_mut().enumerate() {
        let base = index * 4;
        let d = (0..3)
            .map(|c| (i32::from(raw[base + c]) - i32::from(bg[c])).abs())
            .max()
            .unwrap_or(0) as f32;
        *slot = ((d - 3.0) / (20.0 - 3.0)).clamp(0.0, 1.0);
    }
    alpha
}

/// Hair-only coverage mask: pixels where the hair-only render differs from the
/// flat clear colour. Body/skin/eyes are excluded by construction.
#[must_use]
pub fn hair_mask(hair_only: &[u8], width: u32, height: u32, bg: [u8; 3]) -> Vec<bool> {
    let mut mask = vec![false; (width * height) as usize];
    for (index, slot) in mask.iter_mut().enumerate() {
        let base = index * 4;
        *slot = (0..3).any(|c| i32::from(hair_only[base + c]).abs_diff(i32::from(bg[c])) > 3);
    }
    mask
}

/// Deterministic 2-D grain in [-1, 1] (splitmix-style integer hash of x, y, seed).
#[must_use]
pub fn grain_at(x: u32, y: u32, seed: u64) -> f32 {
    let mut z = seed
        .wrapping_add((x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add((y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    // 24-bit uniform -> triangular-ish [-1, 1].
    let a = ((z >> 40) & 0xFF_FFFF) as f32 / 16_777_215.0;
    let b = (z & 0xFF_FFFF) as f32 / 16_777_215.0;
    (a + b - 1.0).clamp(-1.0, 1.0)
}

/// Gentle filmic tone/contrast/saturation on one 8-bit sRGB pixel (linear
/// light, contrast around the 0.18 pivot, soft shoulder); returns display sRGB
/// floats in 0..255. Pure and monotone in each channel for a neutral grey ramp.
#[must_use]
pub fn tone_pixel(raw: [u8; 3], look: &StudioLook) -> [f32; 3] {
    let pivot = 0.18_f32;
    let mut lin = [0.0_f32; 3];
    for c in 0..3 {
        lin[c] = srgb_to_linear(f32::from(raw[c]) / 255.0) * look.exposure * look.balance[c];
    }
    let luma = 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2];
    let mapped = if look.contrast != 1.0 {
        let ratio = (luma.max(1e-6) / pivot).powf(look.contrast - 1.0);
        lin.map(|v| v * ratio)
    } else {
        lin
    };
    let mut out = [0.0_f32; 3];
    for c in 0..3 {
        let sat = mapped[c] * look.saturation + luma * (1.0 - look.saturation);
        let v = (sat / (1.0 + look.shoulder * sat.max(0.0))).max(0.0);
        out[c] = linear_to_srgb(v.min(1.0)) * 255.0;
    }
    out
}

/// Applies the full studio presentation to a flat-grey RGBA8 render.
#[must_use]
pub fn studio(raw: &[u8], width: u32, height: u32, look: &StudioLook) -> Vec<u8> {
    debug_assert_eq!(raw.len(), (width * height * 4) as usize);
    let alpha = subject_alpha(raw, width, height, BG_SRGB);
    let mut out = vec![0u8; raw.len()];
    let centre_x = (width as f32 - 1.0) * 0.5;
    let centre_y = (height as f32 - 1.0) * 0.5;
    let corner = (centre_x * centre_x + centre_y * centre_y).sqrt();
    for y in 0..height {
        for x in 0..width {
            let index = (y * width + x) as usize;
            let base = index * 4;
            // 1) Gentle filmic tone on the subject (linear light).
            let toned_f = tone_pixel([raw[base], raw[base + 1], raw[base + 2]], look);
            let toned = [
                toned_f[0].round().clamp(0.0, 255.0) as u8,
                toned_f[1].round().clamp(0.0, 255.0) as u8,
                toned_f[2].round().clamp(0.0, 255.0) as u8,
            ];
            // 2) Composite over the studio backdrop gradient using the flat-grey
            //    coverage mask (anti-aliased edge pixels blend smoothly).
            let m = alpha[index];
            let bg = backdrop(x, y, width, height);
            let dx = x as f32 - centre_x;
            let dy = y as f32 - centre_y;
            let r = (dx * dx + dy * dy).sqrt() / corner;
            let vig = 1.0 - look.vignette * r.powf(2.2);
            let mut rgb = [0.0_f32; 3];
            for c in 0..3 {
                let comp = m * f32::from(toned[c]) + (1.0 - m) * bg[c];
                rgb[c] = comp * vig;
            }
            // 3) Deterministic low-amplitude grain over the whole frame.
            let g = grain_at(x, y, look.seed) * look.grain;
            for c in 0..3 {
                let v = rgb[c] + g;
                out[base + c] = v.round().clamp(0.0, 255.0) as u8;
            }
            out[base + 3] = 255;
        }
    }
    out
}

/// Pure self-test of the presentation math (no GPU); used by `--self-test`.
pub fn self_test() -> Result<(), String> {
    let bg = BG_SRGB;
    // Backdrop: deterministic, finite, in range, warmer/brighter top than bottom.
    let a = backdrop(10, 10, 1920, 1080);
    let b = backdrop(10, 10, 1920, 1080);
    if a != b {
        return Err("backdrop not deterministic".into());
    }
    let top = backdrop(960, 40, 1920, 1080);
    let bottom = backdrop(960, 1040, 1920, 1080);
    if top[0] <= bottom[0] || a[0] < 0.0 || a[0] > 255.0 || !a[0].is_finite() {
        return Err("backdrop gradient/orientation/range".into());
    }
    // Subject alpha: exact clear -> 0; distinct -> 1; scales smoothly.
    let mut raw = vec![0u8; 4 * 16 * 8];
    for p in raw.chunks_exact_mut(4) {
        p.copy_from_slice(&[bg[0], bg[1], bg[2], 255]);
    }
    let mut distinct = raw.clone();
    distinct[0..3].copy_from_slice(&[200, 30, 40]);
    let al = subject_alpha(&distinct, 16, 8, bg);
    if al[0] != 1.0 || al[1] != 0.0 {
        return Err(format!("subject_alpha mask {} {}", al[0], al[1]));
    }
    let mut h = raw.clone();
    h[0..3].copy_from_slice(&[100, 98, 104]);
    let ah = subject_alpha(&h, 16, 8, bg);
    if !(ah[0] > 0.0 && ah[0] < 1.0) {
        return Err("subject_alpha not smooth".into());
    }
    // Hair mask: clear -> false, changed -> true.
    let hm = hair_mask(&distinct, 16, 8, bg);
    if !hm[0] || hm[1] {
        return Err("hair_mask".into());
    }
    // Grain deterministic, bounded, zero-mean-ish, low amplitude.
    let g1 = grain_at(7, 9, 1);
    let g2 = grain_at(7, 9, 1);
    let g3 = grain_at(8, 9, 1);
    if g1 != g2 || g1 == g3 {
        return Err(format!("grain determinism/diversity {g1} {g2} {g3}"));
    }
    let mut sum = 0.0_f32;
    for y in 0..64 {
        for x in 0..64 {
            let g = grain_at(x, y, 3);
            if !(-1.0..=1.0).contains(&g) {
                return Err("grain range".into());
            }
            sum += g;
        }
    }
    let mean = sum / 4096.0;
    if mean.abs() > 0.05 {
        return Err(format!("grain biased mean {mean}"));
    }
    // Studio: pure background becomes the backdrop (times vignette, no grain at 0);
    // a flat grey frame (all clear) stays in a plausible dark studio range.
    let look = StudioLook {
        grain: 0.0,
        ..StudioLook::default()
    };
    let flat_bg = [bg[0], bg[1], bg[2], 255].repeat(64 * 36);
    let out = studio(&flat_bg, 64, 36, &look);
    let centre = ((18 * 64) + 32) * 4;
    let expect = backdrop(32, 18, 64, 36);
    let dx: f32 = 32.0 - 31.5;
    let dy: f32 = 18.0 - 17.5;
    let r: f32 = (dx * dx + dy * dy).sqrt() / (31.5_f32 * 31.5 + 17.5_f32 * 17.5_f32).sqrt();
    let vig = 1.0 - look.vignette * r.powf(2.2);
    for c in 0..3 {
        let diff = (f32::from(out[centre + c]) - expect[c] * vig).abs();
        if diff > 1.0 {
            return Err(format!("studio background mismatch c{c}: {diff}"));
        }
        if out[centre + 3] != 255 {
            return Err("studio alpha".into());
        }
    }
    // Tone monotonicity on a neutral grey ramp: brighter input -> not darker
    // output (pure tone_pixel; vignette/alpha excluded).
    for step in 0..255usize {
        let a = tone_pixel([step as u8, step as u8, step as u8], &look);
        let b = tone_pixel(
            [(step + 1) as u8, (step + 1) as u8, (step + 1) as u8],
            &look,
        );
        if b[0] + 1e-4 < a[0] || b[1] + 1e-4 < a[1] || b[2] + 1e-4 < a[2] {
            return Err(format!("tone not monotone at {step}: {a:?} -> {b:?}"));
        }
    }
    // Vignette: centre of a flat grey subject is brighter than the corner (same tone
    // input, compare subject pixels only via a full-frame uniform grey).
    let grey = [128u8, 128, 128, 255].repeat(64 * 36);
    let g = studio(&grey, 64, 36, &look);
    let centre_l = f32::from(g[((18 * 64) + 32) * 4]);
    let corner_l = f32::from(g[4]);
    if centre_l <= corner_l {
        return Err(format!("vignette centre {centre_l} <= corner {corner_l}"));
    }
    Ok(())
}

// ===========================================================================
// Round-35 portrait post v2 (task-199)
// ===========================================================================
//
// Image-space presentation only, layered on top of the untouched flat render.
// The round-34 studio post (v1) is kept unchanged for the before/after sheet.
//
// v2 adds: (a) a richer procedural studio backdrop (warm key pool, cool rim
// falloff, soft floor/horizon, a few out-of-focus studio practical orbs) that is
// blurred as a *background layer only* (no subject pixel is spatially filtered);
// (b) linear-light highlight bloom + warm halation (thresholded, blurred,
// bounded additive light scatter); (c) refined filmic tone, vignette and grain.
// There is no geometry/shading/lighting change, no sharpening, cloning, texture
// synthesis or AI detail, and no subject-side depth-of-field blur: the renderer's
// depth buffer is not read back, so DOF is a background-layer defocus only.

/// Parameters of the round-35 portrait presentation (v2).
#[derive(Clone, Copy, Debug)]
pub struct PortraitLook {
    pub exposure: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub shoulder: f32,
    pub balance: [f32; 3],
    pub vignette: f32,
    pub grain: f32,
    pub seed: u64,
    /// Linear-light luminance above which a hair-partition pixel feeds the bloom blur.
    pub bloom_threshold: f32,
    /// Soft knee so the highlight map rises smoothly from the threshold.
    pub bloom_knee: f32,
    /// Higher bloom threshold for non-hair subject pixels (skin/eyes), so hair
    /// highlights bloom at a lower linear level without washing out the face.
    pub off_hair_bloom_threshold: f32,
    pub off_hair_bloom_knee: f32,
    /// Gaussian sigma (full-res pixels) of the bloom blur.
    pub bloom_sigma: f32,
    /// Bounded bloom gain applied to the blurred highlight colour.
    pub bloom_strength: f32,
    /// Lower linear-light luminance threshold for the warm halation blur (hair partitions).
    pub halation_threshold: f32,
    /// Halation threshold for non-hair subject pixels (higher: skin/eyes only).
    pub off_hair_halation_threshold: f32,
    /// Gaussian sigma (full-res pixels) of the halation blur.
    pub halation_sigma: f32,
    pub halation_strength: f32,
    pub halation_tint: [f32; 3],
    /// Hard cap on the linear-light bloom+halation contribution per channel.
    pub max_added: f32,
    /// Background-only defocus sigma (full-res pixels); subject-side is zero.
    pub dof_sigma: f32,
}

impl Default for PortraitLook {
    fn default() -> Self {
        Self {
            exposure: 1.10,
            contrast: 1.07,
            saturation: 1.05,
            shoulder: 0.11,
            balance: [1.02, 1.0, 0.985],
            vignette: 0.27,
            grain: 2.0,
            seed: 0x5EED_1234,
            bloom_threshold: 0.14,
            bloom_knee: 0.12,
            off_hair_bloom_threshold: 0.60,
            off_hair_bloom_knee: 0.30,
            bloom_sigma: 5.0,
            bloom_strength: 0.40,
            halation_threshold: 0.11,
            off_hair_halation_threshold: 0.42,
            halation_sigma: 12.0,
            halation_strength: 0.06,
            halation_tint: [1.0, 0.70, 0.52],
            max_added: 0.40,
            dof_sigma: 7.0,
        }
    }
}

/// Descriptive statistics of the portrait post for one frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct PortraitStats {
    pub highlight_pixels: usize,
    pub bloom_added_mean_8bit: f32,
    pub bloom_added_max_8bit: f32,
    pub halation_added_mean_8bit: f32,
    pub background_pixels: usize,
}

fn gaussian_kernel(sigma: f32) -> Vec<f32> {
    let sigma = sigma.max(0.05);
    let half = (sigma * 3.0).ceil() as i32;
    let mut kernel = Vec::with_capacity((half * 2 + 1) as usize);
    let mut sum = 0.0_f32;
    for i in -half..=half {
        let x = i as f32 / sigma;
        let value = (-0.5 * x * x).exp();
        kernel.push(value);
        sum += value;
    }
    for value in &mut kernel {
        *value /= sum;
    }
    kernel
}

/// Separable Gaussian blur of one scalar plane (edge-clamped).
fn blur_scalar(src: &[f32], width: usize, height: usize, sigma: f32) -> Vec<f32> {
    let kernel = gaussian_kernel(sigma);
    let half = (kernel.len() / 2) as i32;
    let mut temp = vec![0.0_f32; src.len()];
    for y in 0..height {
        let row = y * width;
        for x in 0..width {
            let mut acc = 0.0_f32;
            for (k, weight) in kernel.iter().enumerate() {
                let sx = (x as i32 + k as i32 - half).clamp(0, width as i32 - 1) as usize;
                acc += src[row + sx] * weight;
            }
            temp[row + x] = acc;
        }
    }
    let mut out = vec![0.0_f32; src.len()];
    for y in 0..height {
        for x in 0..width {
            let mut acc = 0.0_f32;
            for (k, weight) in kernel.iter().enumerate() {
                let sy = (y as i32 + k as i32 - half).clamp(0, height as i32 - 1) as usize;
                acc += temp[sy * width + x] * weight;
            }
            out[y * width + x] = acc;
        }
    }
    out
}

fn upsample_bilinear(src: &[f32], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<f32> {
    let mut out = vec![0.0_f32; dw * dh * 3];
    let sx_scale = sw as f32 / dw as f32;
    let sy_scale = sh as f32 / dh as f32;
    for y in 0..dh {
        let fy = ((y as f32 + 0.5) * sy_scale - 0.5).clamp(0.0, sh as f32 - 1.0);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let wy = fy - y0 as f32;
        for x in 0..dw {
            let fx = ((x as f32 + 0.5) * sx_scale - 0.5).clamp(0.0, sw as f32 - 1.0);
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let wx = fx - x0 as f32;
            let d = (y * dw + x) * 3;
            for c in 0..3 {
                let a = src[(y0 * sw + x0) * 3 + c] * (1.0 - wx) + src[(y0 * sw + x1) * 3 + c] * wx;
                let b = src[(y1 * sw + x0) * 3 + c] * (1.0 - wx) + src[(y1 * sw + x1) * 3 + c] * wx;
                out[d + c] = a * (1.0 - wy) + b * wy;
            }
        }
    }
    out
}

/// Analytic half-resolution studio backdrop v2: warm charcoal vertical gradient,
/// overhead warm key pool, cool rim falloff, a soft floor/horizon band with a
/// reflected floor pool, and four low-amplitude out-of-focus studio practicals.
/// Pure procedural pixels (no photograph, no copied texture, no hair detail).
fn backdrop_analytic_half(sw: usize, sh: usize, full_w: usize, full_h: usize) -> Vec<f32> {
    let mut out = vec![0.0_f32; sw * sh * 3];
    // (u, v, disc radius in full-res pixels, [r,g,b] amplitude) — studio
    // practical lights rendered as sharp-edged discs, then defocused by the
    // background DOF blur (the blur is what makes them bokeh).
    let orbs: [(f32, f32, f32, [f32; 3]); 7] = [
        (0.135, 0.265, 32.0, [18.0, 15.6, 13.0]),
        (0.855, 0.215, 40.0, [11.5, 14.2, 18.5]),
        (0.770, 0.520, 25.0, [14.0, 12.4, 10.4]),
        (0.225, 0.600, 21.0, [11.5, 12.4, 14.0]),
        (0.900, 0.790, 27.0, [12.5, 13.4, 15.0]),
        (0.070, 0.550, 22.0, [13.0, 13.6, 14.2]),
        (0.620, 0.170, 18.0, [14.0, 12.6, 11.2]),
    ];
    for y in 0..sh {
        let v = y as f32 / (sh.max(2) - 1) as f32;
        for x in 0..sw {
            let u = x as f32 / (sw.max(2) - 1) as f32;
            let top = [66.0_f32, 60.0, 54.0];
            let mid = [40.0_f32, 37.0, 34.0];
            let floor = [15.0_f32, 14.0, 14.0];
            let up = smooth01((v - 0.02) / 0.62);
            let down = smooth01((v - 0.66) / 0.20);
            let mut c = [0.0_f32; 3];
            for i in 0..3 {
                let base = top[i] + (mid[i] - top[i]) * up;
                c[i] = base + (floor[i] - base) * down;
            }
            // Overhead warm key pool behind the subject.
            let dx = (u - 0.48) / 0.62;
            let dy = (v - 0.34) / 0.44;
            let pool = (-(dx * dx + dy * dy)).exp() * 26.0;
            c[0] += pool * 1.00;
            c[1] += pool * 0.93;
            c[2] += pool * 0.82;
            // Cool rim falloff low/right (subtle).
            let dx2 = (u - 0.86) / 0.34;
            let dy2 = (v - 0.70) / 0.32;
            let cool = (-(dx2 * dx2 + dy2 * dy2)).exp() * 9.0;
            c[0] += cool * 0.72;
            c[1] += cool * 0.86;
            c[2] += cool * 1.00;
            // Reflected light pool on the floor behind the subject.
            let dx3 = (u - 0.50) / 0.40;
            let dy3 = (v - 0.84) / 0.085;
            let floor_pool = (-(dx3 * dx3 + dy3 * dy3)).exp() * 14.0;
            c[0] += floor_pool * 1.00;
            c[1] += floor_pool * 0.88;
            c[2] += floor_pool * 0.74;
            // Sharp-edged studio practical discs (defocused by the background
            // DOF blur in `backdrop_portrait`; a small soft edge avoids aliasing).
            let px = u * full_w as f32;
            let py = v * full_h as f32;
            for (ou, ov, radius, amp) in orbs {
                let ddx = px - ou * full_w as f32;
                let ddy = py - ov * full_h as f32;
                let dist = (ddx * ddx + ddy * ddy).sqrt();
                let g = smooth01((radius + 1.5 - dist) / 3.0);
                if g > 0.001 {
                    for i in 0..3 {
                        c[i] += amp[i] * g;
                    }
                }
            }
            let idx = (y * sw + x) * 3;
            out[idx] = c[0].clamp(0.0, 255.0);
            out[idx + 1] = c[1].clamp(0.0, 255.0);
            out[idx + 2] = c[2].clamp(0.0, 255.0);
        }
    }
    out
}

#[inline]
fn smooth01(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Builds the blurred background layer for the portrait post (v2): analytic
/// backdrop at half resolution -> Gaussian blur -> bilinear upsample. This is
/// the *only* spatial blur in the pipeline; it is never applied to subject/hair
/// pixels (they are composited on top with the flat-grey coverage mask).
pub fn backdrop_portrait(width: u32, height: u32, look: &PortraitLook) -> Vec<f32> {
    backdrop_layers(width, height, look).1
}

/// Builds (sharp, blurred) full-res backdrop layers. The sharp layer is used
/// only by [`dof_diagnostics`] to quantify what the background blur does.
fn backdrop_layers(width: u32, height: u32, look: &PortraitLook) -> (Vec<f32>, Vec<f32>) {
    let sw = (width as usize / 2).max(2);
    let sh = (height as usize / 2).max(2);
    let half = backdrop_analytic_half(sw, sh, width as usize, height as usize);
    let mut planes: [Vec<f32>; 3] = [vec![0.0; sw * sh], vec![0.0; sw * sh], vec![0.0; sw * sh]];
    for i in 0..sw * sh {
        planes[0][i] = half[i * 3];
        planes[1][i] = half[i * 3 + 1];
        planes[2][i] = half[i * 3 + 2];
    }
    let sigma = (look.dof_sigma * 0.5).max(0.3);
    let mut blurred_planes: [Vec<f32>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    for c in 0..3 {
        blurred_planes[c] = blur_scalar(&planes[c], sw, sh, sigma);
    }
    let mut sharp_half = vec![0.0_f32; sw * sh * 3];
    let mut blurred_half = vec![0.0_f32; sw * sh * 3];
    for i in 0..sw * sh {
        for c in 0..3 {
            sharp_half[i * 3 + c] = planes[c][i];
            blurred_half[i * 3 + c] = blurred_planes[c][i];
        }
    }
    (
        upsample_bilinear(&sharp_half, sw, sh, width as usize, height as usize),
        upsample_bilinear(&blurred_half, sw, sh, width as usize, height as usize),
    )
}

fn layer_structure(rgb: &[f32], w: usize, h: usize) -> (f64, f64) {
    let luma = |i: usize| -> f64 {
        (0.2126 * rgb[i * 3] as f64
            + 0.7152 * rgb[i * 3 + 1] as f64
            + 0.0722 * rgb[i * 3 + 2] as f64)
            / 255.0
    };
    let mut edge_sum = 0.0_f64;
    let mut edge_n = 0usize;
    let mut hf_sum = 0.0_f64;
    let mut hf_n = 0usize;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let l = luma(i);
            if x + 1 < w {
                edge_sum += (luma(i + 1) - l).abs();
                edge_n += 1;
            }
            if y + 1 < h {
                edge_sum += (luma(i + w) - l).abs();
                edge_n += 1;
            }
            if x > 0 && x + 1 < w && y > 0 && y + 1 < h {
                let mut s = 0.0;
                for dy in 0..3 {
                    for dx in 0..3 {
                        s += luma((y + dy - 1) * w + (x + dx - 1));
                    }
                }
                hf_sum += (l - s / 9.0).abs();
                hf_n += 1;
            }
        }
    }
    (edge_sum / edge_n.max(1) as f64, hf_sum / hf_n.max(1) as f64)
}

/// Objective proof of the background-only DOF: edge/high-frequency energy of
/// the sharp procedural backdrop versus the blurred backdrop layer. Subject
/// pixels are never part of this layer or this measurement.
#[must_use]
pub fn dof_diagnostics(width: u32, height: u32, look: &PortraitLook) -> serde_json::Value {
    let (sharp, blurred) = backdrop_layers(width, height, look);
    let (se, sh) = layer_structure(&sharp, width as usize, height as usize);
    let (be, bh) = layer_structure(&blurred, width as usize, height as usize);
    serde_json::json!({
        "scope": "background layer only (procedural backdrop: gradient + pool + floor + practical bokeh discs); never applied to subject/hair pixels",
        "dof_sigma_px": look.dof_sigma,
        "subject_blur_sigma_px": 0.0,
        "sharp_backdrop": {"edge_energy": (se * 1000000.0).round() / 1000000.0, "hf_energy": (sh * 1000000.0).round() / 1000000.0},
        "blurred_backdrop": {"edge_energy": (be * 1000000.0).round() / 1000000.0, "hf_energy": (bh * 1000000.0).round() / 1000000.0},
        "edge_energy_ratio": if se > 1e-12 { ((be / se) * 10000.0).round() / 10000.0 } else { 0.0 },
        "hf_energy_ratio": if sh > 1e-12 { ((bh / sh) * 10000.0).round() / 10000.0 } else { 0.0 },
        "note": "sharp vs blurred of the SAME synthetic backdrop layer; the ratio shows the background defocus. It is not an image-quality or realism score.",
    })
}

/// Refined linear-light filmic tone for v2 (same family as v1, slightly
/// stronger exposure/contrast; bloom/halation are added before this call).
fn tone_v2_linear(mut lin: [f32; 3], look: &PortraitLook) -> [f32; 3] {
    let pivot = 0.18_f32;
    let luma = 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2];
    if look.contrast != 1.0 {
        let ratio = (luma.max(1e-6) / pivot).powf(look.contrast - 1.0);
        lin = lin.map(|v| v * ratio);
    }
    let mut out = [0.0_f32; 3];
    for c in 0..3 {
        let sat = lin[c] * look.saturation + luma * (1.0 - look.saturation);
        let v = (sat / (1.0 + look.shoulder * sat.max(0.0))).max(0.0);
        out[c] = linear_to_srgb(v.min(1.0)) * 255.0;
    }
    out
}

/// Pixel value the v2 tone would produce for a subject pixel with no bloom and
/// no vignette/grain — used by self-tests to prove the subject is not blurred.
#[must_use]
pub fn tone_v2_pixel(raw: [u8; 3], look: &PortraitLook) -> [f32; 3] {
    let mut lin = [0.0_f32; 3];
    for c in 0..3 {
        lin[c] = srgb_to_linear(f32::from(raw[c]) / 255.0) * look.exposure * look.balance[c];
    }
    tone_v2_linear(lin, look)
}

/// Applies the portrait v2 presentation. `backdrop` must come from
/// [`backdrop_portrait`] for the same size/params (the background layer is the
/// only spatially blurred element). Returns RGBA8 and descriptive stats.
#[expect(
    clippy::too_many_lines,
    reason = "one documented portrait pass with half-res bloom/halation"
)]
pub fn studio_v2(
    raw: &[u8],
    width: u32,
    height: u32,
    look: &PortraitLook,
    backdrop: &[f32],
    hair_mask: &[bool],
) -> (Vec<u8>, PortraitStats) {
    let w = width as usize;
    let h = height as usize;
    debug_assert_eq!(raw.len(), w * h * 4);
    debug_assert_eq!(backdrop.len(), w * h * 3);
    debug_assert_eq!(hair_mask.len(), w * h);
    let alpha = subject_alpha(raw, width, height, BG_SRGB);
    let hw = (w / 2).max(2);
    let hh = (h / 2).max(2);
    let scale_x = w as f32 / hw as f32;
    let scale_y = h as f32 / hh as f32;
    // Half-resolution highlight maps: colour (3), bloom scalar (1), halation (1).
    let mut hl_colour = vec![0.0_f32; hw * hh * 3];
    let mut hal_scalar = vec![0.0_f32; hw * hh];
    let mut stats = PortraitStats::default();
    for by in 0..hh {
        let y0 = (by as f32 * scale_y) as usize;
        let y1 = (((by + 1) as f32 * scale_y) as usize).min(h).max(y0 + 1);
        for bx in 0..hw {
            let x0 = (bx as f32 * scale_x) as usize;
            let x1 = (((bx + 1) as f32 * scale_x) as usize).min(w).max(x0 + 1);
            let mut acc_colour = [0.0_f32; 3];
            let mut acc_hal = 0.0_f32;
            let mut n = 0.0_f32;
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = y * w + x;
                    let a = alpha[i];
                    let b = i * 4;
                    let mut lin = [0.0_f32; 3];
                    for c in 0..3 {
                        lin[c] = srgb_to_linear(f32::from(raw[b + c]) / 255.0)
                            * look.exposure
                            * look.balance[c];
                    }
                    let luma = 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2];
                    // Hair-weighted highlight extraction: hair highlights bloom
                    // at a lower linear threshold than skin/eyes, so the face
                    // does not wash out while hair speculars still glow.
                    let (thr, knee, hal_thr) = if hair_mask[i] {
                        (
                            look.bloom_threshold,
                            look.bloom_knee,
                            look.halation_threshold,
                        )
                    } else {
                        (
                            look.off_hair_bloom_threshold,
                            look.off_hair_bloom_knee,
                            look.off_hair_halation_threshold,
                        )
                    };
                    let e = (luma - thr).max(0.0);
                    let hval = if e > 0.0 { e * e / (e + knee) } else { 0.0 };
                    let hal = (luma - hal_thr).clamp(0.0, 1.0);
                    if hval > 0.001 && a > 0.5 {
                        stats.highlight_pixels += 1;
                    }
                    if luma > 1e-4 && a > 0.0 {
                        let k = hval * a / luma;
                        for c in 0..3 {
                            acc_colour[c] += lin[c] * k;
                        }
                    }
                    acc_hal += hal * a;
                    n += 1.0;
                }
            }
            let idx = by * hw + bx;
            for c in 0..3 {
                hl_colour[idx * 3 + c] = acc_colour[c] / n;
            }
            hal_scalar[idx] = acc_hal / n;
        }
    }
    let bloom_sigma = (look.bloom_sigma * 0.5).max(0.3);
    let hal_sigma = (look.halation_sigma * 0.5).max(0.3);
    let mut blurred_colour = vec![0.0_f32; hw * hh * 3];
    for c in 0..3 {
        let mut plane = vec![0.0_f32; hw * hh];
        for i in 0..hw * hh {
            plane[i] = hl_colour[i * 3 + c];
        }
        let b = blur_scalar(&plane, hw, hh, bloom_sigma);
        for i in 0..hw * hh {
            blurred_colour[i * 3 + c] = b[i];
        }
    }
    let blurred_hal = blur_scalar(&hal_scalar, hw, hh, hal_sigma);
    let mut out = vec![0u8; raw.len()];
    let centre_x = (w as f32 - 1.0) * 0.5;
    let centre_y = (h as f32 - 1.0) * 0.5;
    let corner = (centre_x * centre_x + centre_y * centre_y).sqrt();
    let mut added_sum = 0.0_f64;
    let mut hal_sum = 0.0_f64;
    let mut added_max = 0.0_f32;
    let mut added_count = 0usize;
    for y in 0..h {
        let fy = ((y as f32 + 0.5) / scale_y - 0.5).clamp(0.0, hh as f32 - 1.0);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(hh - 1);
        let wy = fy - y0 as f32;
        for x in 0..w {
            let i = y * w + x;
            let b = i * 4;
            let fx = ((x as f32 + 0.5) / scale_x - 0.5).clamp(0.0, hw as f32 - 1.0);
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(hw - 1);
            let wx = fx - x0 as f32;
            let mut lin = [0.0_f32; 3];
            for c in 0..3 {
                lin[c] =
                    srgb_to_linear(f32::from(raw[b + c]) / 255.0) * look.exposure * look.balance[c];
            }
            // Bilinear sample of the half-res blurred highlight maps.
            let mut add = [0.0_f32; 3];
            for c in 0..3 {
                let sample = |plane: &[f32]| -> f32 {
                    let a = plane[y0 * hw + x0] * (1.0 - wx) + plane[y0 * hw + x1] * wx;
                    let bb = plane[y1 * hw + x0] * (1.0 - wx) + plane[y1 * hw + x1] * wx;
                    a * (1.0 - wy) + bb * wy
                };
                let bloom_c = {
                    let a = blurred_colour[(y0 * hw + x0) * 3 + c] * (1.0 - wx)
                        + blurred_colour[(y0 * hw + x1) * 3 + c] * wx;
                    let bb = blurred_colour[(y1 * hw + x0) * 3 + c] * (1.0 - wx)
                        + blurred_colour[(y1 * hw + x1) * 3 + c] * wx;
                    a * (1.0 - wy) + bb * wy
                };
                let hal = sample(&blurred_hal);
                add[c] = (look.bloom_strength * bloom_c
                    + look.halation_strength * hal * look.halation_tint[c])
                    .clamp(0.0, look.max_added);
            }
            let mut with_bloom = [0.0_f32; 3];
            for c in 0..3 {
                with_bloom[c] = lin[c] + add[c];
            }
            let toned = tone_v2_linear(with_bloom, look);
            let m = alpha[i];
            let bg = &backdrop[i * 3..i * 3 + 3];
            let dx = x as f32 - centre_x;
            let dy = y as f32 - centre_y;
            let r = (dx * dx + dy * dy).sqrt() / corner;
            let vig = 1.0 - look.vignette * r.powf(2.2);
            let g = grain_at(x as u32, y as u32, look.seed) * look.grain;
            for c in 0..3 {
                let comp = m * toned[c] + (1.0 - m) * bg[c];
                let v = comp * vig + g;
                out[b + c] = v.round().clamp(0.0, 255.0) as u8;
            }
            out[b + 3] = 255;
            if m > 0.99 {
                let mean_added = (add[0] + add[1] + add[2]) / 3.0;
                added_sum += f64::from(mean_added);
                added_max = added_max.max(add[0].max(add[1]).max(add[2]));
                hal_sum += f64::from(mean_added);
                added_count += 1;
            }
            if m < 0.05 {
                stats.background_pixels += 1;
            }
        }
    }
    if added_count > 0 {
        stats.bloom_added_mean_8bit = (added_sum / added_count as f64 * 255.0) as f32;
        stats.bloom_added_max_8bit = added_max * 255.0;
        stats.halation_added_mean_8bit = (hal_sum / added_count as f64 * 255.0) as f32;
    }
    (out, stats)
}

/// Pure self-tests for the v2 portrait post: subject untouched by DOF, backdrop
/// actually blurred, bloom thresholded/soft/bounded, halation warm, deterministic.
#[expect(
    clippy::too_many_lines,
    reason = "comprehensive pure v2 post self-test: backdrop, DOF, bloom, halation, determinism"
)]
pub fn self_test_v2() -> Result<(), String> {
    let w = 64u32;
    let h = 36u32;
    let look = PortraitLook::default();
    let bg = backdrop_portrait(w, h, &look);
    if bg.len() != (w * h * 3) as usize {
        return Err("backdrop size".into());
    }
    for v in &bg {
        if !v.is_finite() || *v < 0.0 || *v > 255.0 {
            return Err(format!("backdrop out of range: {v}"));
        }
    }
    let (wu, hu) = (w as usize, h as usize);
    let top = bg[((4 * wu) + 8) * 3];
    let bottom = bg[((hu - 4) * wu + 8) * 3];
    if top <= bottom {
        return Err(format!(
            "backdrop not brighter top than floor: {top} <= {bottom}"
        ));
    }
    // DOF proof: the same backdrop layer is visibly softened by the blur.
    let dof = dof_diagnostics(w, h, &look);
    let hf_ratio = dof["hf_energy_ratio"].as_f64().unwrap_or(1.0);
    let edge_ratio = dof["edge_energy_ratio"].as_f64().unwrap_or(1.0);
    if hf_ratio >= 0.9 || edge_ratio >= 0.9 {
        return Err(format!(
            "DOF did not soften backdrop: hf {hf_ratio}, edge {edge_ratio}"
        ));
    }
    // Direct blur test: a scalar impulse spreads and its energy is conserved.
    let mut imp = vec![0.0_f32; 16 * 16];
    imp[8 * 16 + 8] = 1.0;
    let blurred = blur_scalar(&imp, 16, 16, 2.0);
    if blurred[8 * 16 + 8] >= 0.99 || blurred[8 * 16 + 9] <= 0.0 {
        return Err("blur_scalar did not spread the impulse".into());
    }
    let energy: f32 = blurred.iter().sum();
    if (energy - 1.0).abs() > 1e-3 {
        return Err(format!("blur_scalar energy {energy}"));
    }
    // A dark subject region (below the bloom threshold) must stay pointwise
    // equal to the pure tone: proving the subject is not spatially filtered by
    // the DOF pass (background-only blur).
    let mut raw = vec![0u8; (w * h * 4) as usize];
    let mut hair_mask = vec![false; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let p = if x >= 32 { [40u8, 40, 40] } else { BG_SRGB };
            raw[i..i + 4].copy_from_slice(&[p[0], p[1], p[2], 255]);
            hair_mask[y as usize * wu + x as usize] = x >= 32;
        }
    }
    let flat_look = PortraitLook {
        grain: 0.0,
        vignette: 0.0,
        ..PortraitLook::default()
    };
    let (out, stats) = studio_v2(&raw, w, h, &flat_look, &bg, &hair_mask);
    if stats.highlight_pixels != 0 {
        return Err(format!(
            "dark subject produced {} highlights",
            stats.highlight_pixels
        ));
    }
    let idx = ((18 * w + 40) * 4) as usize;
    let expected = tone_v2_pixel([40, 40, 40], &flat_look);
    for c in 0..3 {
        if (f32::from(out[idx + c]) - expected[c]).abs() > 1.0 {
            return Err(format!(
                "subject pixel changed by spatial post: got {} expected {:.1}",
                out[idx + c],
                expected[c]
            ));
        }
    }
    // Hair-weighted highlight threshold: a mid-grey hair region blooms (linear
    // ~0.34 > hair threshold 0.14), but the same mid-grey as non-hair does not
    // (below the 0.60 skin/eye threshold). This is the anti-face-washout rule.
    let mut mid = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let p = if x >= 32 { [150u8, 150, 150] } else { BG_SRGB };
            mid[i..i + 4].copy_from_slice(&[p[0], p[1], p[2], 255]);
        }
    }
    let (_, hair_stats) = studio_v2(&mid, w, h, &flat_look, &bg, &hair_mask);
    let no_hair_mask = vec![false; (w * h) as usize];
    let (_, skin_stats) = studio_v2(&mid, w, h, &flat_look, &bg, &no_hair_mask);
    if hair_stats.highlight_pixels == 0 || skin_stats.highlight_pixels != 0 {
        return Err(format!(
            "hair-weighted thresholds wrong: hair {} skin {}",
            hair_stats.highlight_pixels, skin_stats.highlight_pixels
        ));
    }
    // Bloom: a bright highlight patch adds bounded glow to nearby subject
    // pixels; the same patch without bloom differs; results are deterministic.
    let mut bright = raw.clone();
    for y in 10..26 {
        for x in 44..56 {
            let i = ((y * w + x) * 4) as usize;
            bright[i..i + 3].copy_from_slice(&[250, 250, 250]);
        }
    }
    let (with_bloom, bstats) = studio_v2(&bright, w, h, &flat_look, &bg, &hair_mask);
    let no_bloom_look = PortraitLook {
        bloom_strength: 0.0,
        halation_strength: 0.0,
        ..flat_look
    };
    let (without_bloom, _) = studio_v2(&bright, w, h, &no_bloom_look, &bg, &hair_mask);
    if bstats.highlight_pixels == 0 {
        return Err("bright patch produced no highlights".into());
    }
    if bstats.bloom_added_max_8bit <= 0.0 || bstats.bloom_added_max_8bit > 255.0 * 0.41 {
        return Err(format!(
            "bloom added out of bounds: {}",
            bstats.bloom_added_max_8bit
        ));
    }
    let near = ((18 * w + 42) * 4) as usize;
    let near_diff = (0..3)
        .map(|c| i32::from(with_bloom[near + c]) - i32::from(without_bloom[near + c]))
        .sum::<i32>();
    if near_diff <= 0 {
        return Err("bloom did not brighten the neighbourhood of a highlight".into());
    }
    let (again, _) = studio_v2(&bright, w, h, &flat_look, &bg, &hair_mask);
    if again != with_bloom {
        return Err("studio_v2 not deterministic".into());
    }
    Ok(())
}

// ===========================================================================
// Round-36 subject-aware depth-of-field (task-202, studio v3)
// ===========================================================================
//
// The offscreen SceneRenderer does not retain a depth buffer, but it exposes a
// single-sample `encode` pass with a caller-supplied Depth32Float target, and
// `new_msaa4` keeps the single-sample pipelines. `hair_lookdev` therefore runs
// one extra 1x depth pass per view with the same renderer, geometry, camera,
// clear colour and draw set, copies the depth texture to a readback buffer and
// reconstructs linear view depth. A thin-lens-style circle of confusion (CoC)
// is computed per pixel from that depth:
//   z_view = near*far / (far - depth_ndc*(far-near)), focus = camera distance
//   rel = |z_view - focus| / z_view
//   coc_px = max_coc * clamp((rel - deadzone)/(1 - deadzone), 0, 1)^falloff
//   hair-mask pixels are pinned to CoC 0 (hair/focal plane stays sharp).
// The v2 studio image is then blended toward a Gaussian-blurred copy per pixel
// by coc/max_coc. This is image-space post applied AFTER the render: it does not
// alter geometry/BSDF/lighting; the background and out-of-focus subject pixels
// are defocused; hair pixels are byte-identical to v2 (proved in v3_vs_v2).
// No polygon-bokeh / cat-eye aperture shape, no ray-traced lens, no fake
// foreground occlusion: it is a depth-driven CoC approximation.

/// Frames that get depth/CoC diagnostic maps (v8: 5 keys / 10 maps; parting + 2 crown
/// macros + 2 new hairline macros; the earlier braid-closeup / braid-macro-braid /
/// soft-waves-macro-end maps were retired to make budget room for the hairline views).
pub const DOF_KEYS: [&str; 5] = [
    "chignon-macro-part",
    "sleek-long-macro-crown",
    "bubble-ponytail-macro-crown",
    "chignon-macro-hairline",
    "high-ponytail-macro-hairline",
];

/// Depth-of-field parameters for v3/v4.
#[derive(Clone, Copy, Debug)]
pub struct DofLook {
    pub near_m: f32,
    pub far_m: f32,
    /// Relative defocus below which pixels stay sharp (focus tolerance).
    pub deadzone_rel: f32,
    /// CoC in pixels at full defocus (background).
    pub max_coc_px: f32,
    pub falloff: f32,
    /// Gaussian sigma of the max-blur copy (px) = max_coc_px * blur_sigma_per_coc.
    pub blur_sigma_per_coc: f32,
}

impl Default for DofLook {
    fn default() -> Self {
        Self {
            near_m: 0.01,
            far_m: 10.0,
            deadzone_rel: 0.22,
            max_coc_px: 9.0,
            falloff: 1.3,
            blur_sigma_per_coc: 0.45,
        }
    }
}

/// Converts a standard (non-reverse) wgpu Depth32Float value to linear view depth.
#[must_use]
pub fn linear_depth(depth_ndc: f32, near: f32, far: f32) -> f32 {
    if depth_ndc >= 0.999_99 {
        far
    } else {
        let d = depth_ndc.clamp(0.0, 1.0);
        near * far / (far - d * (far - near))
    }
}

/// Per-pixel circle of confusion in pixels. Hair-mask pixels are pinned to 0 so
/// the hair/focal plane is never blurred; `focus_m` is the camera's focus
/// distance (look-dev uses the fitted camera target distance = hair plane).
#[must_use]
pub fn depth_coc(
    depth: &[f32],
    width: u32,
    height: u32,
    look: &DofLook,
    hair_mask: &[bool],
    focus_m: f32,
) -> Vec<f32> {
    let n = (width * height) as usize;
    let mut coc = vec![0.0_f32; n];
    for i in 0..n {
        if i < hair_mask.len() && hair_mask[i] {
            continue;
        }
        let z = linear_depth(
            depth.get(i).copied().unwrap_or(1.0),
            look.near_m,
            look.far_m,
        );
        let rel = (z - focus_m).abs() / z.max(1e-4);
        let t = ((rel - look.deadzone_rel) / (1.0 - look.deadzone_rel)).clamp(0.0, 1.0);
        coc[i] = look.max_coc_px * t.powf(look.falloff);
    }
    coc
}

/// Applies the depth-driven CoC blend to the v2 studio image. Hair-mask pixels
/// have CoC 0 and are copied byte-for-byte from v2 (the DOF pass cannot change
/// hair detail). Returns RGBA8 plus descriptive DOF metrics.
pub fn apply_depth_dof(
    v2: &[u8],
    depth: &[f32],
    width: u32,
    height: u32,
    look: &DofLook,
    hair_mask: &[bool],
    focus_m: f32,
) -> (Vec<u8>, serde_json::Value) {
    let w = width as usize;
    let h = height as usize;
    let n = w * h;
    debug_assert_eq!(v2.len(), n * 4);
    debug_assert_eq!(depth.len(), n);
    debug_assert_eq!(hair_mask.len(), n);
    let coc = depth_coc(depth, width, height, look, hair_mask, focus_m);
    let sigma = (look.max_coc_px * look.blur_sigma_per_coc).max(0.3);
    let mut planes: [Vec<f32>; 3] = [vec![0.0; n], vec![0.0; n], vec![0.0; n]];
    for i in 0..n {
        planes[0][i] = f32::from(v2[i * 4]);
        planes[1][i] = f32::from(v2[i * 4 + 1]);
        planes[2][i] = f32::from(v2[i * 4 + 2]);
    }
    let mut blurred: [Vec<f32>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    for c in 0..3 {
        blurred[c] = blur_scalar(&planes[c], w, h, sigma);
    }
    let mut out = vec![0u8; n * 4];
    let mut blurred_px = 0usize;
    let mut bg_blurred = 0usize;
    let mut subj_blurred = 0usize;
    let mut hair_px = 0usize;
    let mut depth_min = f32::INFINITY;
    let mut depth_max = f32::NEG_INFINITY;
    for i in 0..n {
        let z = linear_depth(depth[i], look.near_m, look.far_m);
        depth_min = depth_min.min(z);
        depth_max = depth_max.max(z);
        let is_hair = hair_mask[i];
        if is_hair {
            hair_px += 1;
        }
        let wgt = (coc[i] / look.max_coc_px).clamp(0.0, 1.0);
        if wgt <= 0.0 {
            out[i * 4..i * 4 + 4].copy_from_slice(&v2[i * 4..i * 4 + 4]);
            continue;
        }
        blurred_px += 1;
        let is_background = z > focus_m * 1.6;
        if is_background {
            bg_blurred += 1;
        } else {
            subj_blurred += 1;
        }
        for c in 0..3 {
            let v = f32::from(v2[i * 4 + c]) * (1.0 - wgt) + blurred[c][i] * wgt;
            out[i * 4 + c] = v.round().clamp(0.0, 255.0) as u8;
        }
        out[i * 4 + 3] = 255;
    }
    let stats = serde_json::json!({
        "focus_m": (focus_m * 1000.0).round() / 1000.0,
        "deadzone_rel": look.deadzone_rel,
        "max_coc_px": look.max_coc_px,
        "coc_falloff": look.falloff,
        "max_blur_sigma_px": (sigma * 100.0).round() / 100.0,
        "depth_source": "one extra 1x Depth32Float pass per view via the same SceneRenderer/geometry/camera/draws (renderer does not retain its MSAA depth; 1x depth is read back through a COPY_SRC texture + MAP_READ buffer)",
        "depth_range_m": [ (depth_min * 1000.0).round() / 1000.0, (depth_max * 1000.0).round() / 1000.0 ],
        "hair_pixels_protected": hair_px,
        "hair_pixels_blurred": 0,
        "pixels_blurred": blurred_px,
        "background_pixels_blurred": bg_blurred,
        "non_hair_subject_pixels_blurred": subj_blurred,
        "fraction_of_frame_blurred": ((blurred_px as f64 / n as f64) * 10000.0).round() / 10000.0,
        "note": "CoC from linearized depth; hair-mask pixels pinned to CoC 0 (byte-identical to v2); background/far subject and near foreground blurred; Gaussian CoC blend approximation, not ray-traced lens bokeh; no fake foreground occlusion",
    });
    (out, stats)
}

/// Grayscale visualisation of linear depth (near = bright, far = dark).
#[must_use]
pub fn depth_image(depth: &[f32], width: u32, height: u32, look: &DofLook) -> Vec<u8> {
    let n = (width * height) as usize;
    let mut rgb = vec![0u8; n * 3];
    for i in 0..n {
        let z = linear_depth(depth[i], look.near_m, look.far_m);
        let t = (1.0 - (z / look.far_m).sqrt()).clamp(0.0, 1.0);
        let v = (t * 255.0).round() as u8;
        rgb[i * 3] = v;
        rgb[i * 3 + 1] = v;
        rgb[i * 3 + 2] = v;
    }
    rgb
}

/// Grayscale visualisation of the CoC map (bright = more blur).
#[must_use]
pub fn coc_image(
    depth: &[f32],
    width: u32,
    height: u32,
    look: &DofLook,
    hair_mask: &[bool],
    focus_m: f32,
) -> Vec<u8> {
    let coc = depth_coc(depth, width, height, look, hair_mask, focus_m);
    let n = (width * height) as usize;
    let mut rgb = vec![0u8; n * 3];
    for i in 0..n {
        let t = (coc[i] / look.max_coc_px).clamp(0.0, 1.0);
        let v = (t * 255.0).round() as u8;
        rgb[i * 3] = v;
        rgb[i * 3 + 1] = v;
        rgb[i * 3 + 2] = v;
    }
    rgb
}

/// Pure self-test of the depth DOF: linear depth mapping, CoC=0 at focus and on
/// hair, background blurred, hair pixels byte-identical to v2, deterministic.
pub fn self_test_v3() -> Result<(), String> {
    let look = DofLook::default();
    if (linear_depth(0.0, look.near_m, look.far_m) - look.near_m).abs() > 1e-4
        || (linear_depth(1.0, look.near_m, look.far_m) - look.far_m).abs() > 1e-4
        || linear_depth(0.5, look.near_m, look.far_m) <= look.near_m
    {
        return Err("linear_depth mapping".into());
    }
    let (w, h) = (48u32, 24u32);
    let n = (w * h) as usize;
    // Left half: sharp subject at focus (hair). Right half: far background.
    let focus = 0.8_f32;
    let mut depth = vec![1.0_f32; n];
    let mut hair = vec![false; n];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            if x < 24 {
                // subject at the focus plane: invert z = near*far/(far - d*(far-near))
                let z = focus;
                depth[i] = (look.far_m - look.near_m * look.far_m / z) / (look.far_m - look.near_m);
                hair[i] = true;
            }
        }
    }
    let coc = depth_coc(&depth, w, h, &look, &hair, focus);
    if coc[5] != 0.0 {
        return Err(format!("hair pixel got CoC {}", coc[5]));
    }
    if coc[(10 * w + 40) as usize] < 4.0 {
        return Err(format!(
            "background CoC too small: {}",
            coc[(10 * w + 40) as usize]
        ));
    }
    // v2 image: subject with a hard edge (checker) + flat background.
    let mut v2 = vec![0u8; n * 4];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let (r, g, b) = if x < 24 {
                if (x + y) % 2 == 0 {
                    (200u8, 60, 40)
                } else {
                    (40, 90, 160)
                }
            } else {
                (100u8, 100, 100)
            };
            v2[i * 4..i * 4 + 4].copy_from_slice(&[r, g, b, 255]);
        }
    }
    let (v3, stats) = apply_depth_dof(&v2, &depth, w, h, &look, &hair, focus);
    // Hair pixels must be byte-identical to v2 (CoC pinned to 0).
    for i in 0..n {
        if hair[i] && v3[i * 4..i * 4 + 4] != v2[i * 4..i * 4 + 4] {
            return Err(format!("hair pixel {i} changed by DOF"));
        }
    }
    if stats["hair_pixels_blurred"] != 0 || stats["pixels_blurred"].as_u64().unwrap_or(0) == 0 {
        return Err(format!("DOF stats wrong: {stats}"));
    }
    // Background must change (blurred) except at its own edges; a far pixel away
    // from the boundary should differ from v2 only near the subject boundary,
    // and near-boundary background should be a blend (changed).
    let bg_edge = ((12 * w + 25) as usize) * 4;
    if v3[bg_edge] == v2[bg_edge] && v3[bg_edge + 1] == v2[bg_edge + 1] {
        return Err("background next to the subject was not blurred".into());
    }
    let bg_far = ((5 * w + 44) as usize) * 4;
    if (0..3).any(|c| v3[bg_far + c] != v2[bg_far + c]) {
        return Err("flat far background should stay flat after blur".into());
    }
    // Near foreground (in front of focus, far from deadzone) gets blur too.
    let mut near_depth = depth.clone();
    let near_z = 0.30_f32;
    let near_d = (look.far_m - look.near_m * look.far_m / near_z) / (look.far_m - look.near_m);
    for y in 0..h {
        for x in 0..8 {
            near_depth[(y * w + x) as usize] = near_d;
        }
    }
    let mut near_mask = hair.clone();
    for y in 0..h {
        for x in 0..8 {
            near_mask[(y * w + x) as usize] = false;
        }
    }
    let coc_near = depth_coc(&near_depth, w, h, &look, &near_mask, focus);
    if coc_near[(12 * w + 2) as usize] <= 0.0 {
        return Err("near foreground got no CoC".into());
    }
    let (v3b, _) = apply_depth_dof(&v2, &near_depth, w, h, &look, &near_mask, focus);
    let (v3c, _) = apply_depth_dof(&v2, &near_depth, w, h, &look, &near_mask, focus);
    if v3b != v3c {
        return Err("DOF not deterministic".into());
    }
    // Depth/CoC visualisations are finite grayscale images of the right size.
    if depth_image(&depth, w, h, &look).len() != n * 3
        || coc_image(&depth, w, h, &look, &hair, focus).len() != n * 3
    {
        return Err("depth/CoC visualisation size".into());
    }
    Ok(())
}
