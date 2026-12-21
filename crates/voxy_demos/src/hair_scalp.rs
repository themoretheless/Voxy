//! Round-36 scalp/follicle stubble geometry.
//!
//! The round-35 shader rootlets/stipple can only paint on ribbon strips, so the
//! centre of a wide parting or crown stays clean pink scalp where no ribbon
//! exists. This module samples short rootlet stubs directly on the actual body
//! scalp mesh (parting seam, crown/whorl, hairline/temple; face, ears and neck
//! excluded), deterministically from the rest body and hair parameters. Stubs
//! are attached to the nearest guide root and emitted as tiny ribbon strips so
//! they reuse the ribbon shader's MSAA coverage, alpha blend and LOD/paired
//! upload path without new attributes or controls.

use super::*;

/// Deterministic stub budget (within the 1500–5000 requirement).
pub(crate) const STUB_TARGET: usize = 3400;
/// Candidate surface points before priority selection.
const STUB_CANDIDATES: usize = 9000;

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
    /// Rest-space stub direction (normal tilted 10–40° toward sweep).
    pub dir: Vec3,
    pub length: f32,
    pub radius: f32,
    pub pigment: [f32; 3],
    pub exposure: f32,
    pub segments: u8,
}

/// Deterministic set of stubble stubs sampled from the body mesh.
#[derive(Clone, Debug, Default)]
pub(crate) struct ScalpStubble {
    stubs: Vec<Stub>,
    /// Number of scalp triangles considered (diagnostics/tests).
    #[allow(dead_code)]
    pub(crate) scalp_triangles: usize,
    /// Number of surface candidates before selection (diagnostics/tests).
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
                // Priority: concentrate stubble on the bare parting seam and
                // the crown/whorl, with a smaller hairline/temple boost.
                let mut weight = 1.0f32;
                if let Some(line) = line_x {
                    let seam = (1.0 - smooth01((p.x - line).abs() / 0.055))
                        * smooth01((p.z - 0.010) / 0.025)
                        * smooth01((p.y - 0.745) / 0.020);
                    weight += 2.6 * seam;
                }
                let d = p.distance(whorl);
                weight += 1.9 * (1.0 - smooth01((d - 0.022) / 0.045));
                weight +=
                    0.8 * smooth01((p.z - 0.030) / 0.040) * (1.0 - smooth01((p.y - 0.76) / 0.03));
                let priority = h(0x5354, 7, k) / weight.max(0.05);
                candidates.push((p, n, priority, k));
                taken += 1;
                serial += 1;
            }
        }
        // Take the requested budget by deterministic priority, then restore
        // surface order so the mesh is stable and cache-friendly.
        candidates.sort_by(|x, y| {
            x.2.partial_cmp(&y.2)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| x.3.cmp(&y.3))
        });
        candidates.truncate(STUB_TARGET.min(candidates.len()));
        candidates.sort_by_key(|c| c.3);

        let mut stubs = Vec::with_capacity(candidates.len());
        for (index, (p, n, _priority, k)) in candidates.iter().enumerate() {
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
            let raw_sweep = if p.z > 0.065 && p.y < 0.795 {
                Vec3::new(side * 0.55, -0.28, 0.26)
            } else if p.y > 0.79 {
                Vec3::new(side * 0.38, -0.24, -0.62)
            } else {
                Vec3::new(side * 0.30, -0.42, -0.70)
            };
            let sweep = {
                let projected = raw_sweep - *n * raw_sweep.dot(*n);
                if projected.length_squared() > 1e-8 {
                    projected.normalize()
                } else {
                    (Vec3::X - *n * n.x).normalize_or_zero()
                }
            };
            let angle = 0.175 + 0.525 * h(0x5354, 11, *k); // 10–40° off normal
            let dir = (*n * angle.cos() + sweep * angle.sin()).normalize_or_zero();
            let length = 0.0015 + 0.0035 * h(0x5354, 12, *k);
            let radius = 0.00015 + 0.00030 * h(0x5354, 13, *k);
            let segments = 1 + (h(0x5354, 14, *k) * 2.999) as u8;
            let fibre = (index * 7 + 3) % crate::hair_parameters::FOLLOWERS_PER_GUIDE;
            let base = crate::hair_parameters::hair_fibre_color(parameters, guide, fibre, 0.0);
            let tone = 0.86 + 0.26 * h(0x5354, 15, *k);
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
                dir,
                length,
                radius,
                pigment,
                exposure,
                segments: segments.clamp(1, 3),
            });
        }
        Self {
            stubs,
            scalp_triangles: tris.len(),
            candidates: candidates.len(),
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
            let normal = pose
                .transform_vector3(scalp * stub.normal)
                .normalize_or_zero();
            let n = stub.segments as usize;
            let mut centres = [Vec3::ZERO; 4];
            let mut tangents = [Vec3::ZERO; 4];
            let len_t = stub.length;
            for (j, (centre, tangent)) in centres
                .iter_mut()
                .zip(&mut tangents)
                .enumerate()
                .take(n + 1)
            {
                let t = j as f32 / n as f32;
                let bend = t * t;
                // Short curve: rise along dir, bend toward the local sweep and
                // a little world-space gravity, never folding back into skin.
                let p = anchor
                    + dir * (len_t * t)
                    + (sweep * 0.24 + normal * 0.10) * (len_t * 0.50 * bend)
                    + down * (len_t * 0.14 * bend);
                *centre = p;
                *tangent = (dir * len_t
                    + (sweep * 0.24 + normal * 0.10) * (len_t * t)
                    + down * (len_t * 0.28 * t))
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
