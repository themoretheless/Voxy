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
