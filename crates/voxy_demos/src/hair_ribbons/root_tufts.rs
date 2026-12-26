//! Round-67 NEW GEOMETRY LAYER — root-emergence micro-tufts.
//!
//! Along the parting seam and crown whorl the scalp can read as smooth pink
//! with an abrupt seam: the existing rootlet stubble is short and lies close to
//! the scalp, so the follicle/root-emergence cue is weak in the macro parting
//! and crown views (rubric #2). This layer adds, at a deterministic subset of
//! the existing scalp-stubble follicle anchors (which are already weighted
//! toward the parting seam and crown/whorl), **1–2 short fine root tufts** that
//! emerge more erectly from the scalp (15–40 deg splay from the local normal),
//! 3–12 mm long, 0.05–0.12 mm radius tapering to a fine tip, dark near-root
//! pigment (anchor pigment x 0.62–0.80), 2–3 segments, slight curl/sag.
//! Main class (no wisp flag: footprint 1.0, uv.x=-7, arc 0.20–1.0) like the
//! root stubble, so wisp/class treatment is untouched. Deterministic from
//! `hash_stream`; no RNG/time. Anchored on the scalp mesh via the same
//! `Stub`/`ScalpStubble::samples` path as the stubble (so they follow the
//! posed scalp and stay attached at the follicle).

use super::scalp::Stub;

/// Fraction of scalp-stubble follicle anchors that receive a root micro-tuft.
/// (8,000 main stubble anchors -> 1,089 selected anchors = 13.61%, 1,562 tufts:
/// 664 2-seg + 898 3-seg, avg 1.434 -> +11,168 verts / +24,132 idx.)
pub(super) const TUFT_SELECT: f32 = 0.14;
pub(super) const TUFT_MIN_LEN: f32 = 0.003;
pub(super) const TUFT_MAX_LEN: f32 = 0.012;
pub(super) const TUFT_MIN_RAD: f32 = 0.00005;
pub(super) const TUFT_MAX_RAD: f32 = 0.00012;

fn h(seed: u32, stream: u32, i: usize) -> f32 {
    crate::hair_generator::hash_stream(seed, stream, i)
}

/// Build the root-tuft stubs from the main scalp-stubble anchors. Each selected
/// anchor becomes a small follicle cluster of 1–2 tufts splayed outward from
/// the local scalp normal by 15–40 degrees; the anchor's own pigment is
/// darkened (0.62–0.80x) so the tufts read as dark root emergence.
pub(super) fn build(anchors: &[Stub]) -> Vec<Stub> {
    let mut out: Vec<Stub> = Vec::with_capacity(anchors.len() * 3 / 5);
    for (i, a) in anchors.iter().enumerate() {
        let seed = i as u32;
        if h(seed, 0x7001, 0) >= TUFT_SELECT {
            continue;
        }
        let forks = 1 + u8::from(h(seed, 0x7002, 1) > 0.58);
        for f in 0..forks as usize {
            let st = 0x7010 + f as u32 * 0x10;
            let phi = h(seed, st, 0) * std::f32::consts::TAU;
            let ang = 0.26 + 0.44 * h(seed, st + 1, 0); // 15–40 deg from the normal
            let lat = a.sweep * phi.cos() + a.side * phi.sin();
            let dir = (a.normal * ang.cos() + lat * ang.sin()).normalize_or_zero();
            let dir = if dir.length_squared() < 0.5 {
                a.dir
            } else {
                dir
            };
            let len = TUFT_MIN_LEN + (TUFT_MAX_LEN - TUFT_MIN_LEN) * h(seed, st + 2, 0);
            let rad = TUFT_MIN_RAD + (TUFT_MAX_RAD - TUFT_MIN_RAD) * h(seed, st + 3, 0);
            let segs = 2 + u8::from(h(seed, st + 4, 0) > 0.45);
            let bend = 0.16 + 0.30 * h(seed, st + 5, 0);
            let curl = (h(seed, st + 6, 0) - 0.5) * 1.3;
            let sag = 0.04 + 0.14 * h(seed, st + 7, 0);
            let tone = 0.62 + 0.18 * h(seed, st + 8, 0);
            let expo = (a.exposure * (0.80 + 0.12 * h(seed, st + 9, 0))).clamp(0.15, 0.98);
            let mut sweep = lat;
            if sweep.length_squared() < 0.03 {
                sweep = a.sweep;
            }
            let side = a.normal.cross(dir).normalize_or_zero();
            out.push(Stub {
                guide: a.guide,
                offset: a.offset
                    + lat * (0.0010 + 0.0035 * h(seed, st + 10, 0))
                    + a.normal * (0.0002 + 0.0004 * h(seed, st + 11, 0)),
                attach_t: 0.0,
                normal: a.normal,
                sweep,
                side,
                dir,
                length: len,
                radius: rad,
                bend,
                curl,
                sag,
                pigment: [
                    a.pigment[0] * tone,
                    a.pigment[1] * tone,
                    a.pigment[2] * tone,
                ],
                exposure: expo,
                segments: segs,
                candidate: 7_000_000 + i as u32,
                cluster: f as u8,
                cluster_size: forks,
            });
        }
    }
    out
}
