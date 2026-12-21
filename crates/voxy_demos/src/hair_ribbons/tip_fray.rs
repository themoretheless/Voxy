//! Round-60/61 deterministic tip-fray / split-end micro-fibre layer.
//!
//! Round 61 medium tier: at the last ~8–15% (root arc 0.86–0.94) of a
//! hash-selected ~12% of strips on **free hanging ends only**, emit 1–2 forked
//! fine fibres (2–3 on long guides ≥ 0.30 m; 2–3 segments each) that diverge
//! 6.9–19.5° in azimuth/elevation, get a 0.6–2.2 mm lateral root offset, taper
//! from 0.08–0.17 mm to a thin tip and extend 0.014–0.070 m past the root so
//! the end reads as frayed/split fibres rather than one clean ribbon tip.
//! **True up-do/tie exclusion**: a guide's bind tip must be farther than
//! **3.20× the mean root radius from the scalp-root centroid** (bun/tie/crown
//! tips: chignon 2.83 R, low-bun 2.66 R, braided-bun 2.14 R, space-buns 2.04 R
//! are excluded; only far hanging ends like soft-waves 7.5 R, sleek-long 9.3 R,
//! braid 6.5 R, curly 4.1 R pass) **and** behind the head plane (`tip.z ≤ -0.01`,
//! excluding front/face-framing curls). Per-preset counts: chignon / space-buns /
//! low-bun / braided-bun = 0; high-pony/braid/soft-waves/curly/bob/sleek-long/
//! wolf-cut etc. > 0 at their hanging ends.
//! The layer is main-class (footprint 1.0, `uv.x = -7` hair marker, visibility
//! 0.68–0.82, no wisp flag), so the class-aware wisp treatment is untouched.
//! Full LOD only; lower LODs emit no fray layer. Physics/guides/presets/controls
//! are unchanged; deterministic from hashes.

use super::*;
use crate::hair_generator::hash_stream;

/// Fraction of long-guide strips that receive a split-end tip (deterministic).
pub(super) const FRAY_SELECT: f32 = 0.124;
/// Guides shorter than this (fringe/baby/short) get no split ends.
const MIN_GUIDE_LEN: f32 = 0.11;

fn polyline_len(points: &[[f64; 3]]) -> f32 {
    points
        .windows(2)
        .map(|w| {
            let a = Vec3::new(w[0][0] as f32, w[0][1] as f32, w[0][2] as f32);
            let b = Vec3::new(w[1][0] as f32, w[1][1] as f32, w[1][2] as f32);
            a.distance(b)
        })
        .sum()
}

pub(super) fn guide_len(rod: &Guide<'_>) -> f32 {
    polyline_len(rod.bind)
}

pub(super) struct PlanItem {
    pub guide: usize,
    pub strip: usize,
    pub forks: u8,
    pub segs: [u8; 4],
}

/// Deterministic selection: long guides only, hash-selected strips, 2–3 forks
/// per selected tip with 3–4 segments each (varies per fork).
pub(super) fn plan(rods: &[Guide<'_>], detail: RibbonDetail) -> Vec<PlanItem> {
    let mut out = Vec::new();
    if detail != RibbonDetail::Full {
        return out;
    }
    let strips = detail.strips();
    // TRUE up-do / tie exclusion: compare the bind tip's distance from the
    // scalp root centroid with the mean root radius. Bun / tie / crown tips stay
    // within ~3.2 R of the scalp centre (chignon 2.83 R, low-bun 2.66 R,
    // braided-bun 2.14 R, space-buns 2.04 R; near-tie guides of ponytails too)
    // and are excluded; only free hanging ends far outside the head (soft-waves
    // 7.5 R, sleek-long 9.3 R, braid 6.5 R, curly 4.1 R, ...) pass. The
    // z <= -0.01 test below additionally excludes front/face-framing hanging
    // tips so the central face stays clean.
    let n = rods.len().max(1) as f32;
    let mut centroid = Vec3::ZERO;
    for rod in rods {
        if let Some(p) = rod.bind.first() {
            centroid += Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
        }
    }
    centroid /= n;
    let mut radius_sum = 0.0f32;
    for rod in rods {
        if let Some(p) = rod.bind.first() {
            radius_sum += Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32).distance(centroid);
        }
    }
    let root_radius = (radius_sum / n).max(1e-4);
    for (gi, rod) in rods.iter().enumerate() {
        if guide_len(rod) < MIN_GUIDE_LEN {
            continue;
        }
        if let Some(p) = rod.bind.last() {
            let tip = Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
            if tip.distance(centroid) <= 3.20 * root_radius {
                continue;
            }
            // Free ends behind the head plane only: front/face-framing tips
            // (curly/sleek front curls over the cheeks or chest) are excluded so
            // the layer never crosses the central face box.
            if tip.z > -0.01 {
                continue;
            }
        }
        for strip in 0..strips {
            if hash_stream(gi as u32, 0x60F1, strip) >= FRAY_SELECT {
                continue;
            }
            // Medium tier: long guides get 2–3 forks, shorter hanging ends 1–2.
            let long = guide_len(rod) >= 0.30;
            let forks = if long {
                2 + u8::from(hash_stream(gi as u32, 0x60F2, strip) > 0.57)
            } else {
                1 + u8::from(hash_stream(gi as u32, 0x60F2, strip) > 0.35)
            };
            let mut segs = [0u8; 4];
            for f in 0..forks as usize {
                segs[f] = 2 + u8::from(hash_stream(gi as u32, 0x60F3 + f as u32, strip) > 0.40);
            }
            out.push(PlanItem {
                guide: gi,
                strip,
                forks,
                segs,
            });
        }
    }
    out
}

/// (vertex count, index count) of the tip-fray layer for `detail`.
pub(super) fn counts(rods: &[Guide<'_>], detail: RibbonDetail) -> (usize, usize) {
    let items = plan(rods, detail);
    let mut verts = 0;
    let mut idx = 0;
    for it in &items {
        for f in 0..it.forks as usize {
            let n = it.segs[f] as usize;
            verts += 2 * (n + 1);
            idx += 6 * n;
        }
    }
    (verts, idx)
}

pub(super) fn vertex_count(rods: &[Guide<'_>], detail: RibbonDetail) -> usize {
    counts(rods, detail).0
}

/// Index buffer for the fray layer; `base` is the first fray vertex index.
pub(super) fn indices(base: u32, segments: &[u8]) -> Vec<u32> {
    let mut out = Vec::with_capacity(segments.iter().map(|&n| 6 * n as usize).sum());
    let mut at = base;
    for &n in segments {
        for k in 0..n as u32 {
            let a = at + 2 * k;
            let b = a + 2;
            out.extend_from_slice(&[a, a + 1, b, b, a + 1, b + 1]);
        }
        at += 2 * (n as u32 + 1);
    }
    out
}

/// One fibre's segment count, in plan order (for partition index buffers).
pub(super) fn segments(rods: &[Guide<'_>], detail: RibbonDetail) -> Vec<u8> {
    let mut out = Vec::new();
    for it in plan(rods, detail) {
        for f in 0..it.forks as usize {
            out.push(it.segs[f]);
        }
    }
    out
}

pub(super) struct TipFray {
    pub samples: Vec<SceneRibbonSample>,
    pub segments: Vec<u8>,
}

/// Read-only access to the guide-strip samples the fray is derived from
/// (works for both the mesh arrays and `ribbon_centres` samples).
pub(super) trait StrandSource {
    fn centre(&self, i: usize) -> &SceneVertex;
    fn tangent(&self, i: usize) -> [f32; 3];
    fn coord(&self, i: usize) -> [f32; 3];
}

pub(super) struct MeshSource<'a> {
    pub vertices: &'a [SceneVertex],
    pub normals: &'a [[f32; 3]],
    pub coords: &'a [[f32; 3]],
}

impl StrandSource for MeshSource<'_> {
    fn centre(&self, i: usize) -> &SceneVertex {
        &self.vertices[i]
    }
    fn tangent(&self, i: usize) -> [f32; 3] {
        self.normals[i]
    }
    fn coord(&self, i: usize) -> [f32; 3] {
        self.coords[i]
    }
}

pub(super) struct SamplesSource<'a>(pub &'a [SceneRibbonSample]);

impl StrandSource for SamplesSource<'_> {
    // The frame builder indexes paired vertices (2 per station); `ribbon_centres`
    // stores one sample per station, so map pair index i -> station i/2.
    fn centre(&self, i: usize) -> &SceneVertex {
        &self.0[i / 2].centre
    }
    fn tangent(&self, i: usize) -> [f32; 3] {
        self.0[i / 2].tangent
    }
    fn coord(&self, i: usize) -> [f32; 3] {
        self.0[i / 2].profile
    }
}

/// Build the forked micro-fibre samples from the already-sampled guide strips.
/// `src` must hold the guide ribbon samples in the mesh layout (guide-major,
/// strip slot, station pair). Only valid for `RibbonDetail::Full`.
#[allow(clippy::too_many_lines)]
pub(super) fn build<S: StrandSource>(rods: &[Guide<'_>], detail: RibbonDetail, src: &S) -> TipFray {
    let items = plan(rods, detail);
    let strips = detail.strips();
    let mut bases = Vec::with_capacity(rods.len());
    let mut acc = 0usize;
    for rod in rods {
        bases.push(acc);
        acc += detail.span(rod) * strips;
    }
    let mut samples = Vec::new();
    let mut segments = Vec::new();
    for it in items {
        let rod = &rods[it.guide];
        let span = detail.span(rod);
        let stations = span / 2;
        let base = bases[it.guide] + it.strip * span;
        let tip_k = stations - 1;
        let p_tip = Vec3::from_array(src.centre(base + 2 * tip_k).position);
        let tip_t = Vec3::from_array(src.tangent(base + 2 * tip_k));
        let tip_col = src.centre(base + 2 * tip_k).color;
        let rt = src.coord(base + 2 * tip_k)[0].abs();
        let rt = if rt.is_finite() && rt > 1e-7 {
            rt
        } else {
            0.00022
        };
        let h_sel = hash_stream(it.guide as u32, 0x60F4, it.strip);
        let frac = 0.86 + 0.08 * h_sel;
        let k0 = ((frac * (stations - 1) as f32).round() as usize).min(tip_k);
        let p_root = Vec3::from_array(src.centre(base + 2 * k0).position);
        let mut t_dir = if tip_t.length_squared() > 1e-12 {
            tip_t.normalize()
        } else {
            (p_tip - p_root).normalize_or_zero()
        };
        if t_dir.length_squared() < 0.5 {
            t_dir = Vec3::Y;
        }
        let up = Vec3::Y;
        let mut side = t_dir.cross(up);
        if side.length_squared() < 1e-5 {
            side = t_dir.cross(Vec3::X);
        }
        let side = side.normalize_or_zero();
        let nrm = t_dir.cross(side).normalize_or_zero();
        let glen = guide_len(rod);
        for f in 0..it.forks as usize {
            let st = 0x6100 + (f as u32) * 0x10;
            let h_phi = hash_stream(it.guide as u32, st, it.strip);
            let h_theta = hash_stream(it.guide as u32, st + 1, it.strip);
            let h_root = hash_stream(it.guide as u32, st + 2, it.strip);
            let h_len = hash_stream(it.guide as u32, st + 3, it.strip);
            let h_rad = hash_stream(it.guide as u32, st + 4, it.strip);
            let h_curl = hash_stream(it.guide as u32, st + 5, it.strip);
            let h_sag = hash_stream(it.guide as u32, st + 6, it.strip);
            let h_tone = hash_stream(it.guide as u32, st + 7, it.strip);
            let h_vis = hash_stream(it.guide as u32, st + 8, it.strip);
            let h_arc = hash_stream(it.guide as u32, st + 9, it.strip);
            let phi = h_phi * std::f32::consts::TAU;
            let theta = 0.12 + 0.22 * h_theta; // ~6.9–19.5 deg divergence
            let lat = side * phi.cos() + nrm * phi.sin();
            let dir = (t_dir * theta.cos() + lat * theta.sin()).normalize_or_zero();
            let dir = if dir.length_squared() < 0.5 {
                t_dir
            } else {
                dir
            };
            let root = p_root + lat * (0.0006 + 0.0016 * h_root) + t_dir * (-0.001 - 0.004 * h_arc);
            let len_scale = (glen / 0.36).clamp(0.60, 1.15);
            let lon = ((0.019 + 0.046 * h_len) * len_scale).clamp(0.013, 0.065);
            let curl = (h_curl - 0.5) * 0.55;
            let sag = (h_sag - 0.5) * 0.30;
            let r0 = (0.00008 + 0.00009 * h_rad) * (rt / 0.00022).clamp(0.85, 1.15);
            let a0 = 0.86 + 0.06 * h_arc;
            let n = it.segs[f];
            let tone = 0.92 + 0.12 * h_tone;
            let expo = (tip_col[3] * (0.84 + 0.14 * h_vis)).clamp(0.15, 0.98);
            // Warm/brown micro-fibre tone: keeps the frayed tips in the main
            // warm-brown lane (not neutral white wisps / pink class).
            let warm = [1.0, 0.90, 0.80];
            let col = [
                (tip_col[0] * tone * warm[0]).clamp(0.0, 1.0),
                (tip_col[1] * tone * warm[1]).clamp(0.0, 1.0),
                (tip_col[2] * tone * warm[2]).clamp(0.0, 1.0),
                expo,
            ];
            // Exposed but below main-mass peaks: visibility 0.68–0.82.
            let vis = (0.68 + 0.14 * h_vis).clamp(0.55, 0.86);
            for j in 0..=n as usize {
                let t = j as f32 / n as f32;
                let bend = t * t;
                let p = root
                    + dir * (lon * t)
                    + lat * (curl * lon * bend * 0.5)
                    + up * (sag * lon * bend * 0.5);
                let tang =
                    (dir * lon + lat * (curl * lon * t) + up * (sag * lon * t)).normalize_or_zero();
                let taper = (1.0 - 0.84 * t.powf(0.9)).max(0.16);
                let radius = (r0 * taper).max(0.000006);
                let arc = a0 + (1.0 - a0) * t;
                samples.push(SceneRibbonSample {
                    centre: SceneVertex {
                        position: p.to_array(),
                        uv: [-7.0, arc],
                        color: col,
                    },
                    tangent: tang.to_array(),
                    profile: [radius, 1.0, vis],
                });
            }
            segments.push(n);
        }
    }
    TipFray { samples, segments }
}
