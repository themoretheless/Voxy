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
//! Round 40 raises the budget to 7,000 stubs with a dedicated stronger,
//! tighter crown/whorl priority and radial whorl sweep; round 37 had 5,600
//! clusters with deterministic jitter, wider length/radius/tilt/segment/curl
//! variation and stronger parting-seam and crown/whorl weighting.

use super::*;

/// Deterministic stub budget (round-40 range 6500–7500; round-37 was 5000–6000).
pub(crate) const STUB_TARGET: usize = 7000;
/// Candidate surface points before priority selection (16000 R2 points).
const STUB_CANDIDATES: usize = 16000;
/// Maximum stubs generated around one follicle candidate.
const MAX_CLUSTER: usize = 3;

/// One rest-space rootlet stub attached to a guide root.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stub {
    /// Guide whose root anchors the stub in the posed scalp.
    pub guide: u16,
    /// Rest anchor minus the guide's rest root.
    pub offset: Vec3,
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
    /// Number of scalp triangles considered (diagnostics/tests).
    #[allow(dead_code)]
    pub(crate) scalp_triangles: usize,
    /// Number of selected follicle candidates before cluster expansion.
    #[allow(dead_code)]
    pub(crate) candidates: usize,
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
                    let seam = (1.0 - smooth01((p.x - line).abs() / 0.055))
                        * smooth01((p.z - 0.010) / 0.025)
                        * smooth01((p.y - 0.745) / 0.020);
                    weight += 1.4 * seam;
                }
                let d = p.distance(whorl);
                // Round-40: stronger, tighter crown/whorl priority at two
                // scales (broad crown + dense whorl core); the round-37 term
                // was +2.8 with a 20–75 mm falloff.
                weight += 4.6 * (1.0 - smooth01((d - 0.018) / 0.048));
                weight += 2.0 * (1.0 - smooth01(d / 0.030));
                weight +=
                    1.0 * smooth01((p.z - 0.030) / 0.040) * (1.0 - smooth01((p.y - 0.76) / 0.03));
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
            // Round-40: bias follicle clusters towards 2–3 stubs inside the
            // crown/whorl zone (still 1–3, all sizes remain represented).
            let near_whorl = 1.0 - smooth01((p.distance(whorl) - 0.015) / 0.050);
            let cluster_size = (1
                + (h(0x5354, 21, *k) * (MAX_CLUSTER as f32 - 0.001 - 0.90 * near_whorl)) as u8)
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
        Self {
            stubs,
            scalp_triangles: tris.len(),
            candidates: selected_candidates,
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.stubs.len()
    }

    #[allow(dead_code)]
    pub(crate) fn is_empty(&self) -> bool {
        self.stubs.is_empty()
    }

    #[allow(dead_code)]
    pub(crate) fn stubs(&self) -> &[Stub] {
        &self.stubs
    }

    /// Vertex count of the stubble section (`2` per station).
    pub(crate) fn vertex_count(&self) -> usize {
        self.stubs
            .iter()
            .map(|s| 2 * (s.segments as usize + 1))
            .sum()
    }

    /// Triangle index count of the stubble section (`6` per segment).
    pub(crate) fn index_count(&self) -> usize {
        self.stubs.iter().map(|s| 6 * s.segments as usize).sum()
    }

    /// Indices for the stubble section appended after `base` ribbon vertices.
    pub(super) fn indices(&self, base: u32) -> Vec<u32> {
        let mut indices = Vec::with_capacity(self.index_count());
        let mut at = base;
        for stub in &self.stubs {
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
        for stub in &self.stubs {
            let Some(rod) = rods.get(stub.guide as usize) else {
                continue;
            };
            let current_root = Vec3::from_array(rod.solved.positions()[0].map(|v| v as f32));
            let anchor = pose.transform_point3(current_root + scalp * stub.offset);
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
            let mut centres = [Vec3::ZERO; 5];
            let mut tangents = [Vec3::ZERO; 5];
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
                    profile: [stub.radius * taper, 1.0, 0.82],
                });
            }
        }
        samples
    }
}
