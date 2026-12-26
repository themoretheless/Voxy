//! Round-47 fine halo + round-69 frizz layers.
//!
//! Extracted from `hair_scalp.rs` (round 73) to keep the production file
//! under the 1500-line source budget; behaviour is unchanged.

use super::*;

/// Round-47 fine halo: 900 short, very fine guide-attached strands on the
/// outer/back/side lengths and ends (t 0.5–0.98), gentle arcs, no loops.
pub(super) fn halo(rest_guides: &[&[[f64; 3]]], parameters: &HairParameters) -> Vec<Stub> {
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
        let g =
            ((h(0x4841, 31, i) * rest_guides.len() as f32).floor() as usize) % rest_guides.len();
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
    halo
}

/// Flyaway sweep, side vector and strand direction (pure hash-driven geometry).
fn frizz_directions(
    outward: Vec3,
    tangent: Vec3,
    lateral: Vec3,
    hb: &impl Fn(u32) -> f32,
) -> (Vec3, Vec3, Vec3) {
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
    (sweep, side_dir, dir)
}

/// Round-69 frizz / fine escaping-strand extension of halo+escape:
/// long, very thin, dark translucent flyaways on the outer/back/side
/// lengths and ends (wisp class; back/outer only; deterministic hash).
pub(super) fn frizz(rest_guides: &[&[[f64; 3]]], parameters: &HairParameters) -> Vec<Stub> {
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
        let g =
            ((h(0x4652, 31, i) * rest_guides.len() as f32).floor() as usize) % rest_guides.len();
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
        let (sweep, side_dir, dir) = frizz_directions(outward, tangent, lateral, &hb);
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
    frizz
}
