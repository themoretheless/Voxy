//! Round-36/37 scalp/follicle stubble geometry.
//!
//! The round-35 shader rootlets/stipple can only paint on ribbon strips, so the
//! centre of a wide parting or crown stays clean pink scalp where no ribbon
//! exists. This module samples short rootlet stubs directly on the actual body
//! scalp mesh (parting seam, crown/whorl, hairline/temple; face, ears and neck
//! excluded), deterministically from the rest body and hair parameters. Stubs
//! are attached to the nearest guide root and emitted as tiny ribbon strips so
//! they reuse the ribbon shader's MSAA coverage, alpha blend and LOD/paired
//! upload path without new attributes or controls.
//!
//! Round 41 raises the stubble budget to 8,000 (plus 700 dedicated baby-hair
//! wisps on the front hairline/temple), with a denser seam/front priority and
//! radial whorl sweep; round 40 had 7,000, round 37 5,600
//! clusters with deterministic jitter, wider length/radius/tilt/segment/curl
//! variation and stronger parting-seam and crown/whorl weighting.

use super::*;

/// Deterministic stubble budget (round-41 range 7600–8500; round-40 was 6500–7500).
pub(crate) const STUB_TARGET: usize = 8000;
/// Candidate surface points before priority selection (18000 R2 points).
const STUB_CANDIDATES: usize = 18000;
/// Maximum stubs generated around one follicle candidate.
const MAX_CLUSTER: usize = 3;
/// Round-41 dedicated baby-hair wisp budget (separate from stubble) and
/// hairline/temple candidate samples.
pub(crate) const BABY_TARGET: usize = 700;
const BABY_CANDIDATES: usize = 3000;
/// Round-43 long-wisp layer: finer, longer escape strands anchored on three
/// scalp bands (front hairline/temple, parting seam, crown/whorl).
pub(crate) const WISP_TARGET: usize = 1950;
pub(crate) const WISP_FRONT: usize = 1050;
pub(crate) const WISP_SEAM: usize = 500;
pub(crate) const WISP_CROWN: usize = 400;
const WISP_QUOTAS: [usize; 3] = [WISP_FRONT, WISP_SEAM, WISP_CROWN];
const WISP_BAND_CANDIDATES: usize = 6000;
/// Round-44 escape-strand layer: loose strands anchored along the guide
/// lengths (mid-guide/ends), following the current solved guide point.
pub(crate) const ESCAPE_TARGET: usize = 1500;
/// Round-46 feathered fringe: long fine root-anchored strands on the front
/// hairline / temple band, draping forward/down + part-side over the forehead.
pub(crate) const FRINGE_TARGET: usize = 1000;
const FRINGE_CANDIDATES: usize = 6000;
/// Round-47 fine halo layer: many short, very fine guide-attached strands
/// (radius 0.03–0.08 mm, 5–28 mm, 2–4 segments) on outer/back/side lengths
/// and ends, swept outward/up/away with gentle arcs (no loops).
pub(crate) const HALO_TARGET: usize = 900;
const HALO_ATTEMPTS: usize = 30000;
/// Round-69 frizz / fine escaping-strand extension of the halo+escape layers:
/// long, very thin, light translucent flyaways on the outer/back/side lengths
/// and ends (varied length 2–10 cm, varied curl/bend/sag), wisp class with a
/// dark fine pigment (×0.62–0.92, exposure .55–.82) so they add thin dark
/// halo/escape coverage + edge texture while staying below the white-wisp class.
pub(crate) const FRIZZ_TARGET: usize = 800;
const FRIZZ_ATTEMPTS: usize = 60000;

/// One rest-space rootlet stub attached to a guide root.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stub {
    /// Guide whose root anchors the stub in the posed scalp.
    pub guide: u16,
    /// Rest anchor minus the guide's rest root (root-anchored stubble/baby/
    /// wisps) or minus the rest guide point at `attach_t` (escape strands).
    pub offset: Vec3,
    /// Guide arc position of the anchor: 0 for root-anchored stubble/baby/
    /// wisps; 0.25–0.98 for round-44 escape strands (interpolated on the
    /// CURRENT solved guide polyline in `samples`).
    pub attach_t: f32,
    /// Rest-space outward scalp normal.
    pub normal: Vec3,
    /// Rest-space groom/sweep direction in the tangent plane.
    pub sweep: Vec3,
    /// Rest-space tangent perpendicular to `sweep` (curl side).
    pub side: Vec3,
    /// Rest-space stub direction (normal tilted 5–55° toward sweep).
    pub dir: Vec3,
    pub length: f32,
    pub radius: f32,
    /// Bending toward the sweep over the arc (0.16–0.56).
    pub bend: f32,
    /// Signed sideways curl (about ±0.7 of the bend scale).
    pub curl: f32,
    /// Gravity sag over the arc (0.08–0.24).
    pub sag: f32,
    pub pigment: [f32; 3],
    pub exposure: f32,
    pub segments: u8,
    /// Deterministic follicle candidate id shared by a cluster (tests).
    #[allow(dead_code)]
    pub candidate: u32,
    /// Index of this stub inside its follicle cluster (tests).
    #[allow(dead_code)]
    pub cluster: u8,
    /// Number of stubs in this follicle cluster (1–3; tests).
    #[allow(dead_code)]
    pub cluster_size: u8,
}

/// Deterministic set of stubble stubs sampled from the body mesh.
#[derive(Clone, Debug, Default)]
pub(crate) struct ScalpStubble {
    stubs: Vec<Stub>,
    /// Round-41 dedicated baby-hair wisps along the front hairline/temple.
    baby: Vec<Stub>,
    /// Round-43 long-wisp layer: longer, finer escape strands on the front
    /// hairline/temple, parting seam and crown/whorl bands.
    wisps: Vec<Stub>,
    /// Round-44 escape-strand layer: loose strands anchored along guide
    /// lengths/ends at `attach_t` in 0.25–0.98.
    escape: Vec<Stub>,
    /// Round-46 feathered fringe: long fine root-anchored strands on the
    /// front hairline / temple band (root attach, attach_t = 0), ordered
    /// before `escape` so the existing stubble/escape offsets stay valid.
    fringe: Vec<Stub>,
    /// Round-47 fine halo: short very fine guide-attached strands on
    /// outer/back/side lengths and ends (attach_t 0.5–0.98), ordered before
    /// `escape` (last) so existing stubble/escape offsets stay valid.
    halo: Vec<Stub>,
    /// Round-69 frizz / fine escaping-strand extension of halo+escape (wisp
    /// class; very thin, 2–10 cm, darker/translucent; anchored along the guide
    /// length on outer/back/side lengths and ends). Appended after the tufts.
    frizz: Vec<Stub>,
    /// Round-67 root-emergence micro-tufts (main class, anchored on the
    /// main stubble follicle anchors; seeded on the parting seam / crown whorl
    /// weighted anchors). Appended after `escape` in the stubble block.
    tufts: Vec<Stub>,
    /// Number of scalp triangles considered (diagnostics/tests).
    #[allow(dead_code)]
    pub(crate) scalp_triangles: usize,
    /// Number of selected follicle candidates before cluster expansion.
    #[allow(dead_code)]
    pub(crate) candidates: usize,
    /// Number of baby-wisp candidates selected before cluster expansion.
    #[allow(dead_code)]
    pub(crate) baby_candidates: usize,
    /// Number of long-wisp candidates selected per band (front, seam, crown).
    #[allow(dead_code)]
    pub(crate) wisp_candidates: [usize; 3],
    /// Number of feathered-fringe candidates selected before cluster expansion.
    #[allow(dead_code)]
    pub(crate) fringe_candidates: usize,
}

fn smooth01(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn h(seed: u32, stream: u32, index: usize) -> f32 {
    hair_generator::hash_stream(seed, stream, index)
}

/// Existing hairline mask from `female_hair` (scalp only, no face/ears/neck).
pub(crate) fn is_scalp_point(p: Vec3, normal: Vec3) -> bool {
    let outward = (p - Vec3::new(0.0, 0.72, 0.055)).normalize_or_zero();
    p.y > 0.735
        && p.y < 0.86
        && (p.z < 0.095 || p.y > 0.775 || p.x.abs() > 0.075)
        // Ears/sideburn: the lateral band below the temple is excluded even
        // though it shares the upper hairline mask; neck is below y=0.735.
        && !(p.x.abs() > 0.070 && p.y < 0.785)
        && normal.dot(outward) > 0.5
}

/// Round-44: interpolate a guide polyline (rest or current solved positions)
/// at arc parameter `t` in 0..=1. Same linear interpolation in rest sampling
/// and in `samples()`; at t=0 this equals the root, so root-anchored stubble
/// is unchanged. Exposed to tests to prove anchored strands follow a moved
/// guide point rather than the root.
pub(super) fn guide_point_at(positions: &[[f64; 3]], t: f32) -> Vec3 {
    if positions.is_empty() {
        return Vec3::ZERO;
    }
    let u = t.clamp(0.0, 1.0) * (positions.len() - 1) as f32;
    let i0 = (u.floor() as usize).min(positions.len() - 1);
    let i1 = (i0 + 1).min(positions.len() - 1);
    let f = u - i0 as f32;
    Vec3::from_array(positions[i0].map(|v| v as f32))
        .lerp(Vec3::from_array(positions[i1].map(|v| v as f32)), f)
}

impl ScalpStubble {
    /// Sample the stubble layer from the rest body mesh. `roots[i]` is the rest
    /// root of guide `i`; every stub stores the nearest guide and the rest
    /// offset so it can follow that root in the posed scalp (gallery and
    /// physics paths alike). Deterministic: only body geometry and hair
    /// parameters enter; there is no time/frame term.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn sample(
        body: &[voxy_render::SceneVertex],
        indices: &[u32],
        roots: &[Vec3],
        rest_guides: &[&[[f64; 3]]],
        parameters: &HairParameters,
    ) -> Self {
        if body.len() < 3 || indices.len() < 3 || roots.is_empty() {
            return Self::default();
        }
        // Area-weighted vertex normals from the same body triangles.
        let mut normals = vec![Vec3::ZERO; body.len()];
        for tri in indices.chunks_exact(3) {
            let [a, b, c] = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
            if a >= body.len() || b >= body.len() || c >= body.len() {
                continue;
            }
            let pa = Vec3::from_array(body[a].position);
            let pb = Vec3::from_array(body[b].position);
            let pc = Vec3::from_array(body[c].position);
            let n = (pb - pa).cross(pc - pa);
            for i in [a, b, c] {
                normals[i] += n;
            }
        }
        for n in &mut normals {
            *n = n.normalize_or_zero();
        }
        let positions: Vec<Vec3> = body.iter().map(|v| Vec3::from_array(v.position)).collect();
        // Scalp triangles: all three vertices pass the hair-bearing scalp mask.
        let mut tris: Vec<(usize, usize, usize, f32)> = Vec::new();
        let mut total_area = 0.0f32;
        for tri in indices.chunks_exact(3) {
            let ids = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
            if ids.iter().any(|&i| i >= body.len()) {
                continue;
            }
            if !ids
                .iter()
                .all(|&i| is_scalp_point(positions[i], normals[i]))
            {
                continue;
            }
            let area = (positions[ids[1]] - positions[ids[0]])
                .cross(positions[ids[2]] - positions[ids[0]])
                .length()
                * 0.5;
            if area.is_finite() && area > 0.0 {
                tris.push((ids[0], ids[1], ids[2], area));
                total_area += area;
            }
        }
        if tris.len() < 4 || total_area <= 0.0 {
            return Self::default();
        }
        // Deterministic area-proportional surface candidates using an R2
        // low-discrepancy sequence (one point set per triangle, ordered).
        let mut candidates: Vec<(Vec3, Vec3, f32, usize)> = Vec::with_capacity(STUB_CANDIDATES);
        let mut acc = 0.0f32;
        let mut taken = 0usize;
        let scale = STUB_CANDIDATES as f32 / total_area;
        let line_x = parameters.parting.line_x();
        let whorl = Vec3::new(0.0, 0.815, 0.020);
        let mut serial = 0usize;
        for (a, b, c, area) in &tris {
            acc += *area * scale;
            let upto = (acc.floor() as usize).min(STUB_CANDIDATES);
            while taken < upto {
                let k = taken + serial;
                let u = (0.5 + k as f32 * 0.754_877_7).fract();
                let v = (0.5 + k as f32 * 0.569_840_3).fract();
                let r = u.sqrt();
                let (b0, b1, b2) = (1.0 - r, r * (1.0 - v), r * v);
                let p = positions[*a] * b0 + positions[*b] * b1 + positions[*c] * b2;
                let n =
                    (normals[*a] * b0 + normals[*b] * b1 + normals[*c] * b2).normalize_or_zero();
                if !is_scalp_point(p, n) {
                    taken += 1;
                    continue;
                }
                // Round-37 priority: stronger parting-seam and crown/whorl
                // weighting (the two spots still sparse after round 36), plus
                // the smaller hairline/temple band boost.
                let mut weight = 1.0f32;
                if let Some(line) = line_x {
                    // Round-41: denser parting seam (round-40 was 1.4) to
                    // close the remaining pink band between stubble dashes.
                    let seam = (1.0 - smooth01((p.x - line).abs() / 0.055))
                        * smooth01((p.z - 0.010) / 0.025)
                        * smooth01((p.y - 0.745) / 0.020);
                    weight += 1.8 * seam;
                }
                let d = p.distance(whorl);
                // Round-40: stronger, tighter crown/whorl priority at two
                // scales (broad crown + dense whorl core); the round-37 term
                // was +2.8 with a 20–75 mm falloff.
                weight += 4.6 * (1.0 - smooth01((d - 0.018) / 0.048));
                weight += 2.0 * (1.0 - smooth01(d / 0.030));
                // Round-41: lower-front hairline/temple priority (was +1.0).
                weight +=
                    2.4 * smooth01((p.z - 0.030) / 0.040) * (1.0 - smooth01((p.y - 0.76) / 0.03));
                let priority = h(0x5354, 7, k) / weight.max(0.05);
                candidates.push((p, n, priority, k));
                taken += 1;
                serial += 1;
            }
        }
        // Take candidates by deterministic priority and expand each into a
        // small 1–3-stub follicle cluster with jitter, stopping exactly at the
        // 7,000 budget (round 40; round 37 was 5,600). Candidate ids keep the
        // cluster grouping deterministic.
        candidates.sort_by(|x, y| {
            x.2.partial_cmp(&y.2)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| x.3.cmp(&y.3))
        });
        let mut clustered: Vec<(usize, u8, Vec3, Vec3, u8)> = Vec::with_capacity(STUB_TARGET);
        let mut selected_candidates = 0usize;
        for (p, n, _priority, k) in &candidates {
            if clustered.len() >= STUB_TARGET {
                break;
            }
            // Round-41: proper positive offset — verifier40 found the round-40
            // formula multiplied the roll by (2.999-0.90*near_whorl), which
            // *reduced* 3-stub clusters near the whorl (47.6/47.6/4.8% sizes
            // 1/2/3). Now the roll spans [near_whorl, 2.999]: near_whorl=1
            // gives only sizes 2–3 (50/50); away from the whorl 1–3 remain.
            let near_whorl = 1.0 - smooth01((p.distance(whorl) - 0.035) / 0.030);
            let cluster_size = (1
                + (near_whorl + h(0x5354, 21, *k) * (MAX_CLUSTER as f32 - 0.001 - near_whorl))
                    as u8)
                .clamp(1, MAX_CLUSTER as u8);
            let t1 = {
                let projected = Vec3::X - *n * n.x;
                if projected.length_squared() > 1e-8 {
                    projected.normalize()
                } else {
                    (Vec3::Y - *n * n.y).normalize_or_zero()
                }
            };
            let t2 = n.cross(t1).normalize_or_zero();
            selected_candidates += 1;
            for j in 0..cluster_size {
                if clustered.len() >= STUB_TARGET {
                    break;
                }
                let s = k * 4 + j as usize;
                let radius = if j == 0 { 0.0011 } else { 0.0045 };
                let jitter = t1 * ((h(0x5354, 31, s) - 0.5) * radius)
                    + t2 * ((h(0x5354, 32, s) - 0.5) * radius)
                    + *n * (0.00004 + 0.00034 * h(0x5354, 33, s));
                let mut pj = *p + jitter;
                if !is_scalp_point(pj, *n) {
                    pj = *p;
                }
                clustered.push((*k, j, pj, *n, cluster_size));
            }
        }
        // Restore candidate/surface order so the mesh is stable and cache-friendly.
        clustered.sort_by_key(|c| (c.0, c.1));

        let mut stubs = Vec::with_capacity(clustered.len());
        for (index, (k, j, p, n, cluster_size)) in clustered.iter().enumerate() {
            let s = *k * 4 + *j as usize;
            // Nearest guide root anchors the stub in the posed scalp.
            let mut guide = 0usize;
            let mut best = f32::INFINITY;
            for (g, root) in roots.iter().enumerate() {
                let d = root.distance_squared(*p);
                if d < best {
                    best = d;
                    guide = g;
                }
            }
            let offset = *p - roots[guide];
            let side = if p.x >= line_x.unwrap_or(0.0) {
                1.0
            } else {
                -1.0
            };
            // Sweep toward the local groom: front hairline/temple forward +
            // sideways, crown/back down/back; project onto the tangent plane.
            let mut raw_sweep = if p.z > 0.065 && p.y < 0.795 {
                Vec3::new(side * 0.55, -0.28, 0.26)
            } else if p.y > 0.79 {
                Vec3::new(side * 0.38, -0.24, -0.62)
            } else {
                Vec3::new(side * 0.30, -0.42, -0.70)
            };
            // Round-40 whorl-radial variation: inside the crown/whorl zone
            // blend the local groom sweep with a per-stub radial/swirl
            // direction (hash-chosen swirl sense and outward ratio) so the
            // crown rootlets read as a whorl pattern, not one uniform fan.
            let crown_near = 1.0 - smooth01((p.distance(whorl) - 0.010) / 0.045);
            let whorl_mix = 0.80 * crown_near;
            if whorl_mix > 0.0 {
                let rel = Vec3::new(p.x - whorl.x, 0.0, p.z - whorl.z);
                let radial = if rel.length_squared() > 1e-10 {
                    rel.normalize()
                } else {
                    Vec3::Z
                };
                let swirl = Vec3::new(-radial.z, 0.0, radial.x)
                    * if h(0x5354, 24, s) < 0.5 { -1.0 } else { 1.0 };
                let toward = radial * (0.20 + 0.55 * h(0x5354, 25, s));
                let whorl_dir = (toward + swirl).normalize_or_zero();
                raw_sweep = raw_sweep * (1.0 - whorl_mix) + whorl_dir * whorl_mix;
            }
            let sweep = {
                let projected = raw_sweep - *n * raw_sweep.dot(*n);
                if projected.length_squared() > 1e-8 {
                    projected.normalize()
                } else {
                    (Vec3::X - *n * n.x).normalize_or_zero()
                }
            };
            let side_dir = sweep.cross(*n).normalize_or_zero();
            // Round-37 spread: 5–55° off normal (some flatter, some standing),
            // 1.2–6 mm length, 0.11–0.5 mm radius, 1–4 segments, per-stub curl,
            // bend and gravity sag.
            let angle = 0.0873 + 0.8727 * h(0x5354, 11, s);
            let dir = (*n * angle.cos() + sweep * angle.sin()).normalize_or_zero();
            // Round-40: 1.2–7.0 mm (was 1.2–6), crown/whorl rootlets biased longer.
            let lmax = 0.0058 + 0.0012 * crown_near;
            let length = (0.0012 + (lmax - 0.0012) * h(0x5354, 12, s)).min(0.007);
            let radius = 0.00011 + 0.00039 * h(0x5354, 13, s);
            let segments = 1 + (h(0x5354, 14, s) * 3.999) as u8;
            let bend = 0.16 + 0.40 * h(0x5354, 16, s);
            let curl = (h(0x5354, 17, s) - 0.5) * 1.4;
            let sag = 0.08 + 0.16 * h(0x5354, 18, s);
            let fibre = (index * 7 + 3) % crate::hair_parameters::FOLLOWERS_PER_GUIDE;
            let base = crate::hair_parameters::hair_fibre_color(parameters, guide, fibre, 0.0);
            let tone = 0.84 + 0.30 * h(0x5354, 15, s);
            // Dark root/stubble pigment, still derived from the preset colour.
            let pigment = [
                (base[0] * 0.56 * tone + 0.003).clamp(0.0, 1.0),
                (base[1] * 0.56 * tone + 0.002).clamp(0.0, 1.0),
                (base[2] * 0.56 * tone + 0.002).clamp(0.0, 1.0),
            ];
            let exposure = crate::hair_parameters::hair_fibre_exposure(
                parameters,
                guide,
                fibre,
                0.0,
                0.0004,
                roots[guide].to_array(),
            )
            .clamp(0.28, 0.62);
            stubs.push(Stub {
                guide: guide as u16,
                offset,
                attach_t: 0.0,
                normal: *n,
                sweep,
                side: side_dir,
                dir,
                length,
                radius,
                bend,
                curl,
                sag,
                pigment,
                exposure,
                segments: segments.clamp(1, 4),
                candidate: *k as u32,
                cluster: *j,
                cluster_size: *cluster_size,
            });
        }
        // Round-41 dedicated baby-hair wisps: fine short curved hairs along the
        // front hairline and temples (3–8 mm, radius 0.07–0.20 mm, clusters 1–2,
        // swept down/outward, lighter exposure/pigment than stubble). Sampled
        // from the same scalp triangles with an independent R2 sequence; the
        // hairline/temple band mask plus `is_scalp_point` excludes face, ears,
        // sideburn and neck.
        let mut baby_cands: Vec<(Vec3, Vec3, f32, usize)> = Vec::with_capacity(BABY_CANDIDATES);
        let baby_scale = BABY_CANDIDATES as f32 / total_area;
        let mut acc_b = 0.0f32;
        let mut taken_b = 0usize;
        let mut serial_b = 0usize;
        let baby_band = |p: Vec3| -> f32 {
            let ax = p.x.abs();
            let front = smooth01((p.z - 0.060) / 0.012)
                * (1.0 - smooth01((p.z - 0.100) / 0.016))
                * smooth01((p.y - 0.768) / 0.010)
                * (1.0 - smooth01((p.y - 0.800) / 0.010))
                * (1.0 - smooth01((ax - 0.055) / 0.020));
            let temple = smooth01((ax - 0.068) / 0.010)
                * (1.0 - smooth01((ax - 0.105) / 0.018))
                * smooth01((p.z - 0.008) / 0.018)
                * (1.0 - smooth01((p.z - 0.055) / 0.022))
                * smooth01((p.y - 0.768) / 0.010)
                * (1.0 - smooth01((p.y - 0.806) / 0.010));
            front.max(temple)
        };
        for (a, b, c, area) in &tris {
            acc_b += *area * baby_scale;
            let upto = (acc_b.floor() as usize).min(BABY_CANDIDATES);
            while taken_b < upto {
                let k = taken_b + serial_b + 4099;
                let u = (0.5 + k as f32 * 0.754_877_7).fract();
                let v = (0.5 + k as f32 * 0.569_840_3).fract();
                let r = u.sqrt();
                let (b0, b1, b2) = (1.0 - r, r * (1.0 - v), r * v);
                let p = positions[*a] * b0 + positions[*b] * b1 + positions[*c] * b2;
                let n =
                    (normals[*a] * b0 + normals[*b] * b1 + normals[*c] * b2).normalize_or_zero();
                let band = baby_band(p);
                if !is_scalp_point(p, n) || band < 0.15 {
                    taken_b += 1;
                    continue;
                }
                let weight = band * (1.0 + 0.5 * h(0x4242, 7, k));
                baby_cands.push((p, n, h(0x4242, 8, k) / weight.max(0.05), k));
                taken_b += 1;
                serial_b += 1;
            }
        }
        baby_cands.sort_by(|x, y| {
            x.2.partial_cmp(&y.2)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| x.3.cmp(&y.3))
        });
        let mut baby: Vec<Stub> = Vec::with_capacity(BABY_TARGET);
        let mut baby_selected = 0usize;
        for (p, n, _priority, k) in &baby_cands {
            if baby.len() >= BABY_TARGET {
                break;
            }
            baby_selected += 1;
            let frontness =
                smooth01((p.z - 0.060) / 0.012) * (1.0 - smooth01((p.y - 0.800) / 0.016));
            let cluster_size = 1 + (h(0x4242, 21, *k) * 1.999) as u8; // 1–2
            let t1 = {
                let projected = Vec3::X - *n * n.x;
                if projected.length_squared() > 1e-8 {
                    projected.normalize()
                } else {
                    (Vec3::Y - *n * n.y).normalize_or_zero()
                }
            };
            let t2 = n.cross(t1).normalize_or_zero();
            for j in 0..cluster_size {
                if baby.len() >= BABY_TARGET {
                    break;
                }
                let s = *k * 4 + j as usize + 100_000;
                let jitter_radius = if j == 0 { 0.0009 } else { 0.0028 };
                let jitter = t1 * ((h(0x4242, 31, s) - 0.5) * jitter_radius)
                    + t2 * ((h(0x4242, 32, s) - 0.5) * jitter_radius)
                    + *n * (0.00004 + 0.00020 * h(0x4242, 33, s));
                let mut pj = *p + jitter;
                if !is_scalp_point(pj, *n) {
                    pj = *p;
                }
                let mut guide = 0usize;
                let mut best = f32::INFINITY;
                for (g, root) in roots.iter().enumerate() {
                    let d = root.distance_squared(pj);
                    if d < best {
                        best = d;
                        guide = g;
                    }
                }
                let offset = pj - roots[guide];
                let side = if pj.x >= 0.0 { 1.0 } else { -1.0 };
                // Sweep down and outward: front band forward/down/sideways,
                // temple band sideways/down. Projected onto the tangent plane.
                let raw_sweep = if frontness > 0.5 {
                    Vec3::new(side * 0.38, -0.52, 0.48)
                } else {
                    Vec3::new(side * 0.86, -0.46, 0.12)
                };
                let sweep = {
                    let projected = raw_sweep - *n * raw_sweep.dot(*n);
                    if projected.length_squared() > 1e-8 {
                        projected.normalize()
                    } else {
                        (Vec3::X - *n * n.x).normalize_or_zero()
                    }
                };
                let side_dir = sweep.cross(*n).normalize_or_zero();
                let angle = 0.26 + 0.75 * h(0x4242, 11, s); // 15–58° off normal
                let dir = (*n * angle.cos() + sweep * angle.sin()).normalize_or_zero();
                let length = 0.003 + 0.005 * h(0x4242, 12, s); // 3–8 mm
                let radius = 0.00007 + 0.00013 * h(0x4242, 13, s); // 0.07–0.20 mm
                let segments = 2 + (h(0x4242, 14, s) * 2.999) as u8; // 2–4
                let bend = 0.30 + 0.45 * h(0x4242, 16, s);
                let curl = (h(0x4242, 17, s) - 0.5) * 1.6;
                let sag = 0.10 + 0.15 * h(0x4242, 18, s);
                let fibre = (baby.len() * 7 + 3) % crate::hair_parameters::FOLLOWERS_PER_GUIDE;
                let base = crate::hair_parameters::hair_fibre_color(parameters, guide, fibre, 0.0);
                let tone = 0.86 + 0.30 * h(0x4242, 15, s);
                // Lighter baby-hair pigment (×0.72 vs stubble ×0.56).
                let pigment = [
                    (base[0] * 0.72 * tone + 0.004).clamp(0.0, 1.0),
                    (base[1] * 0.72 * tone + 0.003).clamp(0.0, 1.0),
                    (base[2] * 0.72 * tone + 0.003).clamp(0.0, 1.0),
                ];
                // Lighter exposure than stubble (0.50–0.82 vs 0.28–0.62).
                let exposure = (0.50 + 0.32 * h(0x4242, 19, s)).clamp(0.50, 0.82);
                baby.push(Stub {
                    guide: guide as u16,
                    offset,
                    attach_t: 0.0,
                    normal: *n,
                    sweep,
                    side: side_dir,
                    dir,
                    length,
                    radius,
                    bend,
                    curl,
                    sag,
                    pigment,
                    exposure,
                    segments: segments.clamp(2, 4),
                    candidate: 1_000_000 + *k as u32,
                    cluster: j,
                    cluster_size,
                });
            }
        }
        // Round-43 long-wisp layer: deterministic longer, finer escape strands
        // (8–28 mm, radius 0.045–0.13 mm, 3–6 segments, gentle bend/curl/sag,
        // lighter pigment/exposure, tapered tip via the shared taper). Three
        // disjoint scalp bands by max weight: front hairline/temple (quota
        // 1,050), parting seam (500), crown/whorl (400) = 1,950 wisps. Anchors
        // are strict scalp points (is_scalp_point): no face, ear, sideburn or
        // neck; each wisp carries its nearest guide root offset like stubble.
        let line = line_x.unwrap_or(0.0);
        let mut wisp_cands: [Vec<(Vec3, Vec3, f32, usize)>; 3] =
            [Vec::new(), Vec::new(), Vec::new()];
        let wisp_scale = WISP_BAND_CANDIDATES as f32 / total_area;
        let mut acc_w = 0.0f32;
        let mut taken_w = 0usize;
        let mut serial_w = 0usize;
        for (a, b, c, area) in &tris {
            acc_w += *area * wisp_scale;
            let upto = (acc_w.floor() as usize).min(WISP_BAND_CANDIDATES);
            while taken_w < upto {
                let k = taken_w + serial_w + 8191;
                let u = (0.5 + k as f32 * 0.754_877_7).fract();
                let v = (0.5 + k as f32 * 0.569_840_3).fract();
                let r = u.sqrt();
                let (b0, b1, b2) = (1.0 - r, r * (1.0 - v), r * v);
                let p = positions[*a] * b0 + positions[*b] * b1 + positions[*c] * b2;
                let n =
                    (normals[*a] * b0 + normals[*b] * b1 + normals[*c] * b2).normalize_or_zero();
                if !is_scalp_point(p, n) {
                    taken_w += 1;
                    continue;
                }
                let ax = p.x.abs();
                let dw = p.distance(whorl);
                let crown_mask = 1.0 - smooth01((dw - 0.012) / 0.048);
                let seam_raw = (1.0 - smooth01((p.x - line).abs() / 0.035))
                    * smooth01((p.z - 0.015) / 0.025)
                    * smooth01((p.y - 0.745) / 0.020);
                let seam = seam_raw * (1.0 - crown_mask);
                let front = smooth01((p.z - 0.055) / 0.015)
                    * (1.0 - smooth01((p.z - 0.100) / 0.020))
                    * smooth01((p.y - 0.760) / 0.012)
                    * (1.0 - smooth01((p.y - 0.808) / 0.016))
                    * (1.0 - smooth01((ax - 0.070) / 0.020));
                let temple = smooth01((ax - 0.064) / 0.012)
                    * (1.0 - smooth01((ax - 0.108) / 0.020))
                    * smooth01((p.z - 0.005) / 0.018)
                    * (1.0 - smooth01((p.z - 0.060) / 0.025))
                    * smooth01((p.y - 0.760) / 0.012)
                    * (1.0 - smooth01((p.y - 0.816) / 0.016));
                let band_front = front.max(temple) * (1.0 - seam_raw) * (1.0 - crown_mask);
                let (cat, bw) = if crown_mask >= band_front && crown_mask >= seam {
                    (2usize, crown_mask)
                } else if band_front >= seam {
                    (0usize, band_front)
                } else {
                    (1usize, seam)
                };
                if bw > 0.12 {
                    let weight = bw * (1.0 + 0.3 * h(0x5753, 7, k));
                    let priority = h(0x5753, 8, k) / weight.max(0.05);
                    wisp_cands[cat].push((p, n, priority, k));
                }
                taken_w += 1;
                serial_w += 1;
            }
        }
        let mut wisps: Vec<Stub> = Vec::with_capacity(WISP_TARGET);
        let mut wisp_candidates = [0usize; 3];
        for cat in 0..3 {
            let mut cands = std::mem::take(&mut wisp_cands[cat]);
            cands.sort_by(|x, y| {
                x.2.partial_cmp(&y.2)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| x.3.cmp(&y.3))
            });
            let quota = WISP_QUOTAS[cat];
            let start_len = wisps.len();
            let mut selected = 0usize;
            for (p, n, _priority, k) in &cands {
                if wisps.len() - start_len >= quota {
                    break;
                }
                selected += 1;
                let cluster_size = 1 + (h(0x5753, 21, *k) * 1.999) as u8; // 1–2
                let t1 = {
                    let projected = Vec3::X - *n * n.x;
                    if projected.length_squared() > 1e-8 {
                        projected.normalize()
                    } else {
                        (Vec3::Y - *n * n.y).normalize_or_zero()
                    }
                };
                let t2 = n.cross(t1).normalize_or_zero();
                for j in 0..cluster_size {
                    if wisps.len() - start_len >= quota {
                        break;
                    }
                    let s = *k * 4 + j as usize + 200_000 + cat * 50_000;
                    let jitter_radius = if j == 0 { 0.0018 } else { 0.0042 };
                    let jitter = t1 * ((h(0x5753, 31, s) - 0.5) * jitter_radius)
                        + t2 * ((h(0x5753, 32, s) - 0.5) * jitter_radius)
                        + *n * (0.00005 + 0.00025 * h(0x5753, 33, s));
                    let mut pj = *p + jitter;
                    if !is_scalp_point(pj, *n) {
                        pj = *p;
                    }
                    let mut guide = 0usize;
                    let mut best = f32::INFINITY;
                    for (g, root) in roots.iter().enumerate() {
                        let d = root.distance_squared(pj);
                        if d < best {
                            best = d;
                            guide = g;
                        }
                    }
                    let offset = pj - roots[guide];
                    let side = if pj.x >= line { 1.0 } else { -1.0 };
                    let hb = |stream: u32| h(0x5753, stream, s);
                    let raw_sweep = match cat {
                        0 => {
                            let frontness = smooth01((pj.z - 0.055) / 0.015)
                                * (1.0 - smooth01((pj.y - 0.800) / 0.016));
                            if frontness > 0.5 {
                                Vec3::new(side * 0.38, -0.62, 0.44) // down/out/forward
                            } else {
                                Vec3::new(side * 0.80, -0.55, 0.12) // temple: out/down
                            }
                        }
                        // Parting seam: swept down/outward toward its own side
                        // of the part (varied lateral ratio).
                        1 => Vec3::new(side * (0.55 + 0.22 * hb(25)), -0.55, 0.14),
                        // Crown/whorl: radial outward + swirl + gravity.
                        _ => {
                            let rel = Vec3::new(pj.x - whorl.x, 0.0, pj.z - whorl.z);
                            let radial = if rel.length_squared() > 1e-10 {
                                rel.normalize()
                            } else {
                                Vec3::Z
                            };
                            let swirl = Vec3::new(-radial.z, 0.0, radial.x)
                                * if hb(24) < 0.5 { -1.0 } else { 1.0 };
                            radial * (0.35 + 0.30 * hb(25))
                                + swirl * 0.55
                                + Vec3::new(0.0, -0.55, 0.0)
                        }
                    };
                    let sweep = {
                        let projected = raw_sweep - *n * raw_sweep.dot(*n);
                        if projected.length_squared() > 1e-8 {
                            projected.normalize()
                        } else {
                            (Vec3::X - *n * n.x).normalize_or_zero()
                        }
                    };
                    let side_dir = sweep.cross(*n).normalize_or_zero();
                    let angle = 0.22 + 0.72 * hb(11); // 12–54° off normal
                    let dir = (*n * angle.cos() + sweep * angle.sin()).normalize_or_zero();
                    let length = match cat {
                        0 => 0.010 + 0.018 * hb(12), // 10–28 mm hairline/temple
                        1 => 0.008 + 0.016 * hb(12), // 8–24 mm parting seam
                        _ => 0.008 + 0.014 * hb(12), // 8–22 mm crown/whorl
                    };
                    let radius = 0.000045 + 0.000085 * hb(13); // 0.045–0.13 mm
                    let segments = 3 + (hb(14) * 3.999) as u8; // 3–6
                    let bend = 0.22 + 0.38 * hb(16);
                    let curl = (hb(17) - 0.5) * 1.4;
                    let sag = 0.12 + 0.18 * hb(18);
                    let fibre = (wisps.len() * 7 + 3) % crate::hair_parameters::FOLLOWERS_PER_GUIDE;
                    let base =
                        crate::hair_parameters::hair_fibre_color(parameters, guide, fibre, 0.0);
                    let tone = 0.86 + 0.30 * hb(15);
                    // Lighter wisp pigment (×0.82) and exposure (0.58–0.86).
                    let pigment = [
                        (base[0] * 0.82 * tone + 0.004).clamp(0.0, 1.0),
                        (base[1] * 0.82 * tone + 0.003).clamp(0.0, 1.0),
                        (base[2] * 0.82 * tone + 0.003).clamp(0.0, 1.0),
                    ];
                    let exposure = (0.58 + 0.28 * hb(19)).clamp(0.58, 0.86);
                    wisps.push(Stub {
                        guide: guide as u16,
                        offset,
                        attach_t: 0.0,
                        normal: *n,
                        sweep,
                        side: side_dir,
                        dir,
                        length,
                        radius,
                        bend,
                        curl,
                        sag,
                        pigment,
                        exposure,
                        segments: segments.clamp(3, 6),
                        candidate: 2_000_000 + cat as u32 * 100_000 + *k as u32,
                        cluster: j,
                        cluster_size,
                    });
                }
            }
            wisp_candidates[cat] = selected;
        }
        let _ = WISP_TARGET;
        // Round-44 escape-strand layer: 1,500 loose strands anchored along the
        // guide LENGTH (not the root): 500 fringe/front at t 0.25–0.75, 500 mid
        // at t 0.40–0.80, 500 ends at t 0.80–0.98. Only long guides (≥0.16 m)
        // are used, and "front" requires a front root (z>0.045, y<0.802), so
        // strands stay on the hair lengths and do not swing into eyes/nostrils.
        // Anchor = rest guide point at t + small outward/lateral offset;
        // `samples` interpolates the CURRENT solved guide point at attach_t, so
        // the strand follows pose/physics (not the rigid root).
        let mut escape: Vec<Stub> = Vec::with_capacity(ESCAPE_TARGET);
        let mut eligible: Vec<usize> = Vec::new();
        let mut front_eligible: Vec<usize> = Vec::new();
        for (g, pts) in rest_guides.iter().enumerate() {
            if pts.len() < 2 {
                continue;
            }
            let arc: f32 = pts
                .windows(2)
                .map(|w| {
                    Vec3::from_array(w[0].map(|v| v as f32))
                        .distance(Vec3::from_array(w[1].map(|v| v as f32)))
                })
                .sum();
            if arc >= 0.16 {
                eligible.push(g);
            }
            // Fringe/front includes the SHORT fringe/temple guides (5 cm):
            // their t 0.25–0.75 anchors sit at the hairline/temple. Mid/ends
            // only use long guides (>=0.16 m) further along the hair length.
            let r = Vec3::from_array(pts[0].map(|v| v as f32));
            // Hairline/temple roots only: roots further forward (z>=0.095)
            // are over-face fringe/drape guides and would put wisps in front
            // of the eyes/nose.
            if arc >= 0.04 && r.z > 0.045 && r.z < 0.095 && r.y > 0.78 {
                front_eligible.push(g);
            }
        }
        if !eligible.is_empty() {
            for i in 0..ESCAPE_TARGET {
                let cat = i % 3; // 0 fringe/front, 1 mid, 2 ends (500 each)
                let pool = if cat == 0 && !front_eligible.is_empty() {
                    &front_eligible
                } else {
                    &eligible
                };
                let hg = h(0x4553, 31, i);
                let guide = pool[((hg * pool.len() as f32).floor() as usize) % pool.len()];
                let pts = rest_guides[guide];
                let (t_lo, t_hi, len_lo, len_hi, bend_hi) = match cat {
                    0 => (0.25f32, 0.75f32, 0.015f32, 0.034f32, 0.55f32),
                    1 => (0.40, 0.80, 0.015, 0.040, 0.66),
                    _ => (0.80, 0.98, 0.018, 0.045, 0.70),
                };
                let t = t_lo + (t_hi - t_lo) * h(0x4553, 12, i);
                let u = t * (pts.len() - 1) as f32;
                let i0 = (u.floor() as usize).min(pts.len() - 1);
                let i1 = (i0 + 1).min(pts.len() - 1);
                let frac = u - i0 as f32;
                let pa = Vec3::from_array(pts[i0].map(|v| v as f32));
                let pb = Vec3::from_array(pts[i1].map(|v| v as f32));
                let p = pa.lerp(pb, frac);
                let tangent = (pb - pa).normalize_or_zero();
                let radial = (p - Vec3::new(0.0, 0.72, 0.055)).normalize_or_zero();
                let mut out = radial - tangent * radial.dot(tangent);
                if out.length_squared() < 1e-8 {
                    out = Vec3::Y - tangent * tangent.y;
                }
                let out = out.normalize_or_zero();
                let lateral = tangent.cross(out).normalize_or_zero();
                // Fringe/front escapes start a little further outside the guide
                // surface than mid/end escapes, with a small lateral jitter.
                let rest_anchor = p
                    + out * (0.0006 + 0.0026 * h(0x4553, 33, i))
                    + lateral * ((h(0x4553, 34, i) - 0.5) * 0.004);
                let offset = rest_anchor - p;
                // Swept along/away the guide tangent + outward, with a little
                // gravity bias; a minority sweep back along the lock.
                let along_sign = if h(0x4553, 35, i) < 0.35 { -1.0 } else { 1.0 };
                let raw = if cat == 0 {
                    // Fringe/front: flare outward + slightly up/back, away from
                    // the eyes/face (not down across the forehead).
                    tangent * (along_sign * 0.35 * (0.5 + 0.5 * h(0x4553, 36, i)))
                        + out * (0.75 + 0.35 * h(0x4553, 37, i))
                        + Vec3::new(0.0, 0.10, -0.12)
                } else {
                    tangent * (along_sign * (0.42 + 0.36 * h(0x4553, 36, i)))
                        + out * (0.34 + 0.36 * h(0x4553, 37, i))
                        + Vec3::new(0.0, -0.12, 0.0)
                };
                let sweep = {
                    let projected = raw - out * raw.dot(out);
                    if projected.length_squared() > 1e-8 {
                        projected.normalize()
                    } else {
                        tangent
                    }
                };
                let side_dir = sweep.cross(out).normalize_or_zero();
                let angle = 0.26 + 0.70 * h(0x4553, 11, i); // 15–55° off normal
                let dir = (out * angle.cos() + sweep * angle.sin()).normalize_or_zero();
                let length = len_lo + (len_hi - len_lo) * h(0x4553, 13, i); // 15–45 mm
                let radius = 0.00004 + 0.00007 * h(0x4553, 15, i); // 0.04–0.11 mm
                let segments = 3 + (h(0x4553, 14, i) * 3.999) as u8; // 3–6
                let bend = 0.25 + (bend_hi - 0.25) * h(0x4553, 16, i);
                let curl = (h(0x4553, 17, i) - 0.5) * 1.6; // ±0.8
                // Fringe/front wisps stay light on gravity (no forehead/eye
                // fall); mid/end strands sag more.
                let sag = if cat == 0 {
                    0.04 + 0.08 * h(0x4553, 18, i)
                } else {
                    0.10 + 0.16 * h(0x4553, 18, i)
                };
                let fibre = (i * 7 + 5) % crate::hair_parameters::FOLLOWERS_PER_GUIDE;
                let base = crate::hair_parameters::hair_fibre_color(parameters, guide, fibre, t);
                let tone = 0.86 + 0.30 * h(0x4553, 19, i);
                // Lighter escape-strand pigment (×0.78) and exposure (0.55–0.85).
                let pigment = [
                    (base[0] * 0.78 * tone + 0.004).clamp(0.0, 1.0),
                    (base[1] * 0.78 * tone + 0.003).clamp(0.0, 1.0),
                    (base[2] * 0.78 * tone + 0.003).clamp(0.0, 1.0),
                ];
                let exposure = (0.55 + 0.30 * h(0x4553, 20, i)).clamp(0.55, 0.85);
                escape.push(Stub {
                    guide: guide as u16,
                    offset,
                    attach_t: t,
                    normal: out,
                    sweep,
                    side: side_dir,
                    dir,
                    length,
                    radius,
                    bend,
                    curl,
                    sag,
                    pigment,
                    exposure,
                    segments: segments.clamp(3, 6),
                    candidate: 3_000_000 + cat as u32 * 100_000 + i as u32,
                    cluster: 0,
                    cluster_size: 1,
                });
            }
        }
        // Round-46 feathered fringe: 1,000 long fine strands anchored on the
        // front hairline / temple scalp band (root attach like the round-43
        // wisps), layered 25–60 mm, swept forward/down + outward/part-side so
        // they drape over the forehead edge / temples. Strictly forehead/temple
        // only: centre strands are shorter and sweep sideways above the brow;
        // temple strands drape down beside the face. Anchors are scalp points
        // (no face/ear/neck); tests check ALL station points against eye /
        // nostril / mouth / ear / neck boxes.
        let mut fringe_cands: Vec<(Vec3, Vec3, f32, usize)> = Vec::new();
        let f_scale = FRINGE_CANDIDATES as f32 / total_area;
        let mut acc_f = 0.0f32;
        let mut taken_f = 0usize;
        for (a, b, c, area) in &tris {
            acc_f += *area * f_scale;
            let upto = (acc_f.floor() as usize).min(FRINGE_CANDIDATES);
            while taken_f < upto {
                let k = taken_f + 12000;
                let u = (0.5 + k as f32 * 0.754_877_7).fract();
                let v = (0.5 + k as f32 * 0.569_840_3).fract();
                let r = u.sqrt();
                let (b0, b1, b2) = (1.0 - r, r * (1.0 - v), r * v);
                let p = positions[*a] * b0 + positions[*b] * b1 + positions[*c] * b2;
                let n =
                    (normals[*a] * b0 + normals[*b] * b1 + normals[*c] * b2).normalize_or_zero();
                let ax = p.x.abs();
                let front = smooth01((p.z - 0.080) / 0.008)
                    * (1.0 - smooth01((p.z - 0.104) / 0.010))
                    * smooth01((p.y - 0.768) / 0.004)
                    * (1.0 - smooth01((p.y - 0.794) / 0.008))
                    * (1.0 - smooth01((ax - 0.068) / 0.012));
                let temple = smooth01((ax - 0.056) / 0.010)
                    * (1.0 - smooth01((ax - 0.090) / 0.012))
                    * smooth01((p.z - 0.030) / 0.010)
                    * (1.0 - smooth01((p.z - 0.086) / 0.012))
                    * smooth01((p.y - 0.772) / 0.008)
                    * (1.0 - smooth01((p.y - 0.814) / 0.010));
                let band = front.max(temple);
                if band > 0.12 && is_scalp_point(p, n) {
                    // Bias toward the front rim over the temples (front covers
                    // the central forehead pink; temples still get a layer).
                    let bias = if front >= temple { 1.50 } else { 0.65 };
                    // The rim candidate pool is naturally sparse at the centre
                    // (fewer scalp triangles near the widow-peak apex); boost
                    // the centre weight so the curtain covers the central
                    // forehead instead of only the temples/sides.
                    let centre_boost = 1.0 + 1.6 * (1.0 - smooth01((ax - 0.020) / 0.030));
                    let weight = band * bias * centre_boost * (1.0 + 0.25 * h(0x4652, 7, k));
                    let priority = h(0x4652, 8, k) / weight.max(0.05);
                    fringe_cands.push((p, n, priority, k));
                }
                taken_f += 1;
            }
        }
        fringe_cands.sort_by(|x, y| {
            x.2.partial_cmp(&y.2)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| x.3.cmp(&y.3))
        });
        let mut fringe: Vec<Stub> = Vec::with_capacity(FRINGE_TARGET);
        let mut fringe_selected = 0usize;
        for (p, n, _priority, k) in &fringe_cands {
            if fringe.len() >= FRINGE_TARGET {
                break;
            }
            // Layered locks: 2–3 overlapping fine strands per fringe root so the
            // soft curtain reads with real coverage (not single sparse sticks).
            // Stop at the target without splitting a cluster (998–1,000 total).
            let cluster_size = 2 + (h(0x4652, 21, *k) * 1.999) as u8; // 2–3
            if fringe.len() + cluster_size as usize > FRINGE_TARGET {
                break;
            }
            fringe_selected += 1;
            let t1 = {
                let projected = Vec3::X - *n * n.x;
                if projected.length_squared() > 1e-8 {
                    projected.normalize()
                } else {
                    (Vec3::Y - *n * n.y).normalize_or_zero()
                }
            };
            let t2 = n.cross(t1).normalize_or_zero();
            for j in 0..cluster_size {
                if fringe.len() >= FRINGE_TARGET {
                    break;
                }
                let s = *k * 4 + j as usize + 300_000;
                let jitter_radius = if j == 0 { 0.0012 } else { 0.0024 };
                let jitter = t1 * ((h(0x4652, 31, s) - 0.5) * jitter_radius)
                    + t2 * ((h(0x4652, 32, s) - 0.5) * jitter_radius)
                    + *n * (0.0002 + 0.0007 * h(0x4652, 33, s));
                let mut pj = *p + jitter;
                if !is_scalp_point(pj, *n) {
                    pj = *p;
                }
                let mut guide = 0usize;
                let mut best = f32::INFINITY;
                for (g, root) in roots.iter().enumerate() {
                    let d = root.distance_squared(pj);
                    if d < best {
                        best = d;
                        guide = g;
                    }
                }
                let offset = pj - roots[guide];
                let ax = pj.x.abs();
                let hb = |stream: u32| h(0x4652, stream, s);
                // Part-side / outward: centre strands fan to their own side;
                // near-centre roots pick a side deterministically by hash.
                let sg = if ax > 0.012 {
                    pj.x.signum()
                } else if hb(51) < 0.5 {
                    -1.0
                } else {
                    1.0
                };
                let side_mix = smooth01((ax - 0.044) / 0.020); // 0 centre, 1 temple
                // Front/centre: down + forward + slight part-side sweep so the
                // strands drape over the forehead edge above the brow (not out
                // into the air). Temple: down along the side of the face,
                // slightly forward/outward (in front of the ear, outside eyes).
                let raw = if side_mix < 0.5 {
                    Vec3::new(
                        sg * (0.03 + 0.08 * hb(22) + 0.22 * side_mix),
                        -(0.86 + 0.14 * hb(23)),
                        0.30 + 0.18 * hb(24),
                    )
                } else {
                    Vec3::new(
                        sg * (0.30 + 0.28 * hb(22)),
                        -(0.72 + 0.16 * hb(23)),
                        0.36 + 0.20 * hb(24),
                    )
                };
                let sweep = {
                    let projected = raw - *n * raw.dot(*n);
                    if projected.length_squared() > 1e-8 {
                        projected.normalize()
                    } else {
                        (Vec3::Y - *n * n.y).normalize_or_zero()
                    }
                };
                let side_dir = sweep.cross(*n).normalize_or_zero();
                let angle = 1.05 + 0.42 * hb(25); // 60–84° off normal: drape along the scalp/sides
                let dir = (*n * angle.cos() + sweep * angle.sin()).normalize_or_zero();
                let bend = 0.26 + 0.44 * hb(16); // 0.26–0.70
                let curl = (hb(17) - 0.5) * 2.0; // ±1.0
                let sag = if side_mix < 0.5 {
                    0.08 + 0.14 * hb(18)
                } else {
                    0.16 + 0.22 * hb(18)
                };
                // Layered lengths: 25–60 mm. Centre strands are clamped so the
                // tip stays above the eyes (y >= 0.731); temple strands may
                // drape lower beside the face (y >= 0.700, |x| > 0.06).
                let len_base = if side_mix < 0.5 {
                    0.025 + 0.035 * hb(12).powf(1.15)
                } else {
                    0.028 + 0.032 * hb(12).powf(1.20)
                };
                let rate = -(dir.y + 0.5 * (sweep.y * bend + 0.10 * n.y) - sag);
                let y_floor = if side_mix < 0.5 { 0.727 } else { 0.700 };
                let len_cap = ((pj.y - y_floor) / rate.max(0.25)).clamp(0.025, 0.060);
                let length = len_base.min(len_cap).max(0.025);
                let radius = 0.000105 + 0.000005 * hb(13); // 0.105–0.11 mm (spec 0.045–0.11)
                let segments = 4 + (hb(14) * 3.999) as u8; // 4–7
                let fibre = (fringe.len() * 7 + 11) % crate::hair_parameters::FOLLOWERS_PER_GUIDE;
                let base = crate::hair_parameters::hair_fibre_color(parameters, guide, fibre, 0.06);
                let tone = 0.85 + 0.13 * hb(19); // pigment ×0.85–0.98
                let pigment = [
                    (base[0] * tone + 0.004).clamp(0.0, 1.0),
                    (base[1] * tone + 0.003).clamp(0.0, 1.0),
                    (base[2] * tone + 0.003).clamp(0.0, 1.0),
                ];
                let exposure = (0.62 + 0.14 * hb(20)).clamp(0.62, 0.90);
                fringe.push(Stub {
                    guide: guide as u16,
                    offset,
                    attach_t: 0.0,
                    normal: *n,
                    sweep,
                    side: side_dir,
                    dir,
                    length,
                    radius,
                    bend,
                    curl,
                    sag,
                    pigment,
                    exposure,
                    segments: segments.clamp(4, 7),
                    candidate: 4_000_000 + *k as u32,
                    cluster: j,
                    cluster_size,
                });
            }
        }
        // Round-47 fine halo layer: 900 short, very fine guide-attached
        // strands on outer/back/side lengths and ends (t 0.5–0.98), swept
        // outward/up/away with gentle arcs (no loops). Anchors are points on
        // the rest guide curves (offset relative to the guide point at t, like
        // the round-44 escape layer, so they follow the current solved guide).
        // Front/face, eye/nose/mouth, ear and front-neck zones are rejected;
        // tests check all stations against the same strict boxes.
        let mut halo: Vec<Stub> = Vec::with_capacity(HALO_TARGET);
        let halo_head = Vec3::new(0.0, 0.72, 0.055);
        let mut halo_attempt = 0usize;
        while halo.len() < HALO_TARGET && halo_attempt < HALO_ATTEMPTS {
            let i = halo_attempt;
            halo_attempt += 1;
            let g = ((h(0x4841, 31, i) * rest_guides.len() as f32).floor() as usize)
                % rest_guides.len();
            let pts = rest_guides[g];
            if pts.len() < 2 {
                continue;
            }
            let t = 0.50 + 0.48 * h(0x4841, 12, i).powf(0.85);
            let p = guide_point_at(pts, t);
            let ax = p.x.abs();
            // Outer/back/side/ends only: reject front/top-face anchors.
            if p.z > 0.055 && ax < 0.050 {
                continue;
            }
            // Strict no face/ear/neck: reject anchors in expanded boxes.
            let eyenose = p.y > 0.655 && p.y < 0.735 && p.z > 0.095 && ax < 0.062;
            let face = p.y < 0.800 && p.z > 0.070 && ax < 0.060;
            let ear = ax > 0.058 && p.y > 0.680 && p.y < 0.760 && p.z > -0.030 && p.z < 0.035;
            let neck = p.y < 0.710 && ax < 0.052 && p.z > 0.005;
            if eyenose || face || ear || neck || p.y < 0.58 {
                continue;
            }
            // Outward normal = radial from head; tangent from the guide.
            let outward = (p - halo_head).normalize_or_zero();
            let tangent = {
                let u = t * (pts.len() - 1) as f32;
                let i0 = (u.floor() as usize).min(pts.len() - 1);
                let i1 = (i0 + 1).min(pts.len() - 1);
                (Vec3::from_array(pts[i1].map(|v| v as f32))
                    - Vec3::from_array(pts[i0].map(|v| v as f32)))
                .normalize_or_zero()
            };
            let lateral = tangent.cross(outward).normalize_or_zero();
            let rest_anchor = p
                + outward * (0.0012 + 0.0028 * h(0x4841, 33, i))
                + lateral * ((h(0x4841, 34, i) - 0.5) * 0.0035);
            let offset = rest_anchor - p;
            let hb = |stream: u32| h(0x4841, stream, i);
            // Swept outward/up/away: outward radial + up + light tangent /
            // away-from-lock randomization.
            let raw = outward * (0.30 + 0.25 * hb(22))
                + Vec3::new(0.0, 0.85 + 0.35 * hb(23), 0.0)
                + tangent * ((hb(24) - 0.5) * 0.45)
                + Vec3::new(0.0, 0.0, -(0.05 + 0.15 * hb(25)));
            let sweep = {
                let projected = raw - outward * raw.dot(outward);
                let mut sw = if projected.length_squared() > 1e-8 {
                    projected.normalize()
                } else {
                    (Vec3::Y - outward * outward.y).normalize_or_zero()
                };
                // Swept upward/outward/away even at lower/back lengths: if the
                // tangent component would point the arc down, use the pure
                // up-projected plane direction instead.
                if sw.y < 0.08 {
                    let alt = Vec3::Y - outward * outward.y;
                    if alt.length_squared() > 1e-8 {
                        sw = alt.normalize();
                    }
                }
                sw
            };
            let side_dir = sweep.cross(outward).normalize_or_zero();
            let angle = 0.52 + 0.62 * hb(26); // 30–65° off outward: gentle outward arc
            let dir = (outward * angle.cos() + sweep * angle.sin()).normalize_or_zero();
            let length = 0.005 + 0.023 * hb(13).powf(1.50); // 5–28 mm, short-biased
            let radius = 0.00003 + 0.00005 * hb(14); // 0.03–0.08 mm
            let segments = 2 + (hb(15) * 2.999) as u8; // 2–4 segments
            let bend = 0.10 + 0.25 * hb(16); // gentle 0.10–0.35
            let curl = (hb(17) - 0.5) * 0.70; // ±0.35, no loop
            let sag = 0.02 + 0.08 * hb(18); // 0.02–0.10, floaty
            let fibre = (halo.len() * 7 + 17) % crate::hair_parameters::FOLLOWERS_PER_GUIDE;
            let base = crate::hair_parameters::hair_fibre_color(parameters, g, fibre, t);
            let tone = 0.90 + 0.10 * hb(19); // lighter pigment ×0.90–1.0
            let pigment = [
                (base[0] * tone + 0.005).clamp(0.0, 1.0),
                (base[1] * tone + 0.004).clamp(0.0, 1.0),
                (base[2] * tone + 0.004).clamp(0.0, 1.0),
            ];
            let exposure = (0.70 + 0.25 * hb(20)).clamp(0.70, 0.95);
            halo.push(Stub {
                guide: g as u16,
                offset,
                attach_t: t,
                normal: outward,
                sweep,
                side: side_dir,
                dir,
                length,
                radius,
                bend,
                curl,
                sag,
                pigment,
                exposure,
                segments: segments.clamp(2, 4),
                candidate: 5_000_000 + i as u32,
                cluster: 0,
                cluster_size: 1,
            });
        }
        // Round-69 frizz / fine escaping-strand extension of halo+escape:
        // long, very thin, light translucent flyaways on the outer/back/side
        // lengths and ends (attach_t 0.32–0.98, many swept outward/away), so
        // they reach the silhouette annulus. Wisp class; dark fine pigment
        // ×0.62–0.92, exposure 0.55–0.82 (stays below the white-wisp class;
        // the wgsl compensation recovers the bright/contrast margin). Face/ear/
        // neck/front zones are rejected with the halo boxes; deterministic hash.
        let mut frizz: Vec<Stub> = Vec::with_capacity(FRIZZ_TARGET);
        let frizz_head = Vec3::new(0.0, 0.72, 0.055);
        let mut frizz_attempt = 0usize;
        while frizz.len() < FRIZZ_TARGET && frizz_attempt < FRIZZ_ATTEMPTS {
            let i = frizz_attempt;
            frizz_attempt += 1;
            let g = ((h(0x4652, 31, i) * rest_guides.len() as f32).floor() as usize)
                % rest_guides.len();
            let pts = rest_guides[g];
            if pts.len() < 2 {
                continue;
            }
            // Long/medium guides only (frizz rides the outer hair lengths); no
            // roots, so the crown/parting stays the r67 tuft layer's job.
            let arc: f32 = pts
                .windows(2)
                .map(|w| {
                    Vec3::from_array(w[0].map(|v| v as f32))
                        .distance(Vec3::from_array(w[1].map(|v| v as f32)))
                })
                .sum();
            if arc < 0.12 {
                continue;
            }
            // Mix of mid-lengths and ends: t 0.32–0.98, biased toward the ends.
            let t = 0.32 + 0.66 * h(0x4652, 12, i).powf(0.80);
            let p = guide_point_at(pts, t);
            let ax = p.x.abs();
            // Round-69 face guard: frizz is a BACK/OUTER halo only. Reject the
            // whole front half near the face (side/front locks can drift over
            // the cheek): allow only back anchors (z<=.015) or the far side
            // (|x|>=.085), then apply the strict halo face/ear/neck boxes.
            if !(p.z <= 0.015 || ax >= 0.085) {
                continue;
            }
            let eyenose = p.y > 0.655 && p.y < 0.735 && p.z > 0.095 && ax < 0.062;
            let face = p.y < 0.800 && p.z > 0.070 && ax < 0.060;
            let ear = ax > 0.058 && p.y > 0.680 && p.y < 0.760 && p.z > -0.030 && p.z < 0.035;
            let neck = p.y < 0.710 && ax < 0.052 && p.z > 0.005;
            if eyenose || face || ear || neck || p.y < 0.57 {
                continue;
            }
            let outward = (p - frizz_head).normalize_or_zero();
            let tangent = {
                let u = t * (pts.len() - 1) as f32;
                let i0 = (u.floor() as usize).min(pts.len() - 1);
                let i1 = (i0 + 1).min(pts.len() - 1);
                (Vec3::from_array(pts[i1].map(|v| v as f32))
                    - Vec3::from_array(pts[i0].map(|v| v as f32)))
                .normalize_or_zero()
            };
            let lateral = tangent.cross(outward).normalize_or_zero();
            let rest_anchor = p
                + outward * (0.0010 + 0.0032 * h(0x4652, 33, i))
                + lateral * ((h(0x4652, 34, i) - 0.5) * 0.0050);
            let offset = rest_anchor - p;
            let hb = |stream: u32| h(0x4652, stream, i);
            // Varied flyaway direction: outward radial + up + strong lateral/
            // tangential scatter so curvature and reach vary (some stand off
            // the mass, some hug the silhouette).
            let raw = outward * (0.34 + 0.34 * hb(22))
                + Vec3::new(0.0, 0.55 + 0.45 * hb(23), 0.0)
                + tangent * ((hb(24) - 0.5) * 0.95)
                + lateral * ((hb(25) - 0.5) * 0.70);
            let sweep = {
                let projected = raw - outward * raw.dot(outward);
                let mut sw = if projected.length_squared() > 1e-8 {
                    projected.normalize()
                } else {
                    (Vec3::Y - outward * outward.y).normalize_or_zero()
                };
                if sw.y < -0.20 {
                    let alt = Vec3::Y - outward * outward.y;
                    if alt.length_squared() > 1e-8 {
                        sw = alt.normalize();
                    }
                }
                // Keep the flyaway sweep from pointing forward (over the face).
                if sw.z > 0.08 {
                    sw.z = 0.08;
                    sw = sw.normalize_or_zero();
                }
                sw
            };
            let side_dir = sweep.cross(outward).normalize_or_zero();
            let angle = 0.42 + 0.78 * hb(26); // 24–69° off outward: flyaway splay
            let dir = (outward * angle.cos() + sweep * angle.sin()).normalize_or_zero();
            // Varied length 2–10 cm, long-biased for a real escaping halo.
            let length = 0.020 + 0.080 * hb(13).powf(0.85);
            let radius = 0.000025 + 0.000045 * hb(14); // 0.025–0.07 mm, very fine
            let segments = 3 + (hb(15) * 2.999) as u8; // 3–5 segments
            let bend = 0.12 + 0.34 * hb(16); // 0.12–0.46, varied curvature
            let curl = (hb(17) - 0.5) * 1.7; // ±0.85 (some hooked/curled flyaways)
            let sag = 0.02 + 0.14 * hb(18); // 0.02–0.16, floaty to slight droop
            let fibre = (frizz.len() * 7 + 23) % crate::hair_parameters::FOLLOWERS_PER_GUIDE;
            let base = crate::hair_parameters::hair_fibre_color(parameters, g, fibre, t);
            // Fine dark translucent flyaways (×0.62–0.92 tone, exposure
            // 0.55–0.82): they read as thin broken halo against the bright hair
            // and stay below the white-wisp class (luma>0.50 & sat<0.25), so
            // the annulus/rim white-wisp proxies do not rise; the wgsl comp
            // recovers the bright/contrast margin the extra thin coverage costs.
            let tone = 0.62 + 0.30 * hb(19);
            let pigment = [
                (base[0] * tone + 0.003).clamp(0.0, 1.0),
                (base[1] * tone + 0.003).clamp(0.0, 1.0),
                (base[2] * tone + 0.003).clamp(0.0, 1.0),
            ];
            let exposure = (0.55 + 0.27 * hb(20)).clamp(0.55, 0.82);
            frizz.push(Stub {
                guide: g as u16,
                offset,
                attach_t: t,
                normal: outward,
                sweep,
                side: side_dir,
                dir,
                length,
                radius,
                bend,
                curl,
                sag,
                pigment,
                exposure,
                segments: segments.clamp(3, 5),
                candidate: 8_000_000 + i as u32,
                cluster: 0,
                cluster_size: 1,
            });
        }
        let tufts = super::root_tufts::build(&stubs);
        Self {
            stubs,
            baby,
            wisps,
            escape,
            fringe,
            halo,
            frizz,
            tufts,
            scalp_triangles: tris.len(),
            candidates: selected_candidates,
            baby_candidates: baby_selected,
            wisp_candidates,
            fringe_candidates: fringe_selected,
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.stubs.len()
            + self.baby.len()
            + self.wisps.len()
            + self.escape.len()
            + self.fringe.len()
            + self.halo.len()
    }

    /// Round-67 root-emergence micro-tuft count (not included in `len()`:
    /// `len()` keeps the historical stubble-layer count used by tests).
    #[allow(dead_code)]
    pub(crate) fn tuft_len(&self) -> usize {
        self.tufts.len()
    }

    /// Round-67 root-emergence micro-tufts (anchored follicles on the scalp).
    #[allow(dead_code)]
    pub(crate) fn tuft_stubs(&self) -> &[Stub] {
        &self.tufts
    }

    /// Round-69 frizz / fine escaping-strand extension of halo+escape.
    #[allow(dead_code)]
    pub(crate) fn frizz_stubs(&self) -> &[Stub] {
        &self.frizz
    }

    /// Round-69 frizz strand count (not in `len()`: that keeps the historical
    /// stubble-layer count used by tests).
    #[allow(dead_code)]
    pub(crate) fn frizz_len(&self) -> usize {
        self.frizz.len()
    }

    #[allow(dead_code)]
    pub(crate) fn is_empty(&self) -> bool {
        self.stubs.is_empty()
            && self.baby.is_empty()
            && self.wisps.is_empty()
            && self.escape.is_empty()
            && self.fringe.is_empty()
            && self.halo.is_empty()
    }

    #[allow(dead_code)]
    pub(crate) fn stubs(&self) -> &[Stub] {
        &self.stubs
    }

    /// Round-41 dedicated baby-hair wisps (front hairline/temple band only).
    #[allow(dead_code)]
    pub(crate) fn baby_stubs(&self) -> &[Stub] {
        &self.baby
    }

    /// Round-43 long-wisp layer (front hairline/temple, parting seam, crown).
    #[allow(dead_code)]
    pub(crate) fn wisp_stubs(&self) -> &[Stub] {
        &self.wisps
    }

    /// Round-44 escape-strand layer (guide lengths/ends, attach_t 0.25–0.98).
    #[allow(dead_code)]
    pub(crate) fn escape_stubs(&self) -> &[Stub] {
        &self.escape
    }

    /// Round-46 feathered fringe (front hairline/temple, root attach).
    #[allow(dead_code)]
    pub(crate) fn fringe_stubs(&self) -> &[Stub] {
        &self.fringe
    }

    /// Round-47 fine halo (outer/back/side guide lengths and ends, attach_t 0.5–0.98).
    #[allow(dead_code)]
    pub(crate) fn halo_stubs(&self) -> &[Stub] {
        &self.halo
    }

    /// Vertex count of the stubble section (`2` per station).
    pub(crate) fn vertex_count(&self) -> usize {
        self.stubs
            .iter()
            .chain(self.baby.iter())
            .chain(self.wisps.iter())
            .chain(self.fringe.iter())
            .chain(self.halo.iter())
            .chain(self.escape.iter())
            .chain(self.tufts.iter())
            .chain(self.frizz.iter())
            .map(|s| 2 * (s.segments as usize + 1))
            .sum()
    }

    /// Triangle index count of the stubble section (`6` per segment).
    pub(crate) fn index_count(&self) -> usize {
        self.stubs
            .iter()
            .chain(self.baby.iter())
            .chain(self.wisps.iter())
            .chain(self.fringe.iter())
            .chain(self.halo.iter())
            .chain(self.escape.iter())
            .chain(self.tufts.iter())
            .chain(self.frizz.iter())
            .map(|s| 6 * s.segments as usize)
            .sum()
    }

    /// Indices for the stubble section appended after `base` ribbon vertices.
    pub(super) fn indices(&self, base: u32) -> Vec<u32> {
        let mut indices = Vec::with_capacity(self.index_count());
        let mut at = base;
        for stub in self
            .stubs
            .iter()
            .chain(self.baby.iter())
            .chain(self.wisps.iter())
            .chain(self.fringe.iter())
            .chain(self.halo.iter())
            .chain(self.escape.iter())
            .chain(self.tufts.iter())
            .chain(self.frizz.iter())
        {
            let segments = stub.segments as u32;
            for k in 0..segments {
                let a = at + 2 * k;
                let b = a + 2;
                indices.extend_from_slice(&[a, a + 1, b, b, a + 1, b + 1]);
            }
            at += 2 * (segments + 1);
        }
        indices
    }

    /// Build ribbon samples for the stubble section attached to the posed
    /// scalp: the rest offset is carried by the nearest guide root and its
    /// scalp rotation (`scalp`), then transformed by `pose` exactly like the
    /// ribbon strands. `arc` starts at 0.20 so the shader treats stubs as
    /// ordinary fine sub-filament strands (no root-cap gaps or stipple); they
    /// still get the MSAA footprint, soft edges and per-filament variation.
    pub(super) fn samples(
        &self,
        rods: &[Guide<'_>],
        pose: Mat4,
        scalp: Quat,
    ) -> Vec<SceneRibbonSample> {
        let mut samples = Vec::with_capacity(self.vertex_count() / 2);
        let down = Vec3::new(0.0, -1.0, 0.0);
        // Round-57: true wisp-class flag. The wisp layers (baby / long wisps /
        // fringe / halo / escape) carry footprint + 1.0 (i.e. 2.0) in their
        // material `coord.y`, which the vertex shader decodes as `wisp=1` and
        // subtracts again so the existing lateral/footprint zones are unchanged.
        // The main root stubble keeps footprint 1.0 and class 0.
        for (stub, wisp_flag) in self
            .stubs
            .iter()
            .map(|s| (s, 0.0f32))
            .chain(self.baby.iter().map(|s| (s, 1.0)))
            .chain(self.wisps.iter().map(|s| (s, 1.0)))
            .chain(self.fringe.iter().map(|s| (s, 1.0)))
            .chain(self.halo.iter().map(|s| (s, 1.0)))
            .chain(self.escape.iter().map(|s| (s, 1.0)))
            .chain(self.tufts.iter().map(|s| (s, 0.0)))
            .chain(self.frizz.iter().map(|s| (s, 1.0)))
        {
            let Some(rod) = rods.get(stub.guide as usize) else {
                continue;
            };
            // Root-anchored stubble/baby/wisps use the solved root; round-44
            // escape strands interpolate the CURRENT solved guide polyline at
            // `attach_t` so they follow the moving guide, not a rigid root.
            let base_point = if stub.attach_t > 0.0 {
                guide_point_at(rod.solved.positions(), stub.attach_t)
            } else {
                Vec3::from_array(rod.solved.positions()[0].map(|v| v as f32))
            };
            let anchor = pose.transform_point3(base_point + scalp * stub.offset);
            let dir = pose.transform_vector3(scalp * stub.dir).normalize_or_zero();
            let sweep = pose
                .transform_vector3(scalp * stub.sweep)
                .normalize_or_zero();
            let side_dir = pose
                .transform_vector3(scalp * stub.side)
                .normalize_or_zero();
            let normal = pose
                .transform_vector3(scalp * stub.normal)
                .normalize_or_zero();
            let n = stub.segments as usize;
            // 3–6 segment wisps/escape (n+1 ≤ 7) and 4–7 segment fringe
            // strands (n+1 ≤ 8) need up to 8 stations.
            let mut centres = [Vec3::ZERO; 8];
            let mut tangents = [Vec3::ZERO; 8];
            let len_t = stub.length;
            for (j, (centre, tangent)) in centres
                .iter_mut()
                .zip(&mut tangents)
                .enumerate()
                .take(n + 1)
            {
                let t = j as f32 / n as f32;
                let bend = t * t;
                // Short curved stub: rise along dir, bend toward the local
                // sweep, add per-stub sideways curl and a little gravity; never
                // fold back into the scalp.
                let p = anchor
                    + dir * (len_t * t)
                    + (sweep * stub.bend + normal * 0.10) * (len_t * 0.50 * bend)
                    + side_dir * (stub.curl * len_t * 0.22 * bend)
                    + down * (len_t * stub.sag * bend);
                *centre = p;
                *tangent = (dir * len_t
                    + (sweep * stub.bend + normal * 0.10) * (len_t * t)
                    + side_dir * (stub.curl * len_t * 0.44 * t)
                    + down * (len_t * stub.sag * 2.0 * t))
                    .normalize_or_zero();
            }
            for j in 0..=n {
                let t = j as f32 / n as f32;
                let taper = if j == n {
                    0.18
                } else {
                    (1.0 - 0.72 * t.powf(1.2)).max(0.18)
                };
                let arc = 0.20 + 0.80 * t;
                samples.push(SceneRibbonSample {
                    centre: SceneVertex {
                        position: centres[j].to_array(),
                        uv: [-7., arc],
                        color: [
                            stub.pigment[0],
                            stub.pigment[1],
                            stub.pigment[2],
                            stub.exposure,
                        ],
                    },
                    tangent: tangents[j].to_array(),
                    profile: [stub.radius * taper, 1.0 + wisp_flag, 0.82],
                });
            }
        }
        samples
    }
}
