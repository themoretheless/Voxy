//! Cubic interpolation and local combing in a moving frame.
use super::*;

pub(super) fn derivative(points: &[Vec3], j: usize) -> Vec3 {
    let lo = j.saturating_sub(1);
    let hi = (j + 1).min(points.len() - 1);
    (points[hi] - points[lo]) / (hi - lo) as f32
}

// Midpoint and derivative of a cubic Hermite segment, in station units.
pub(super) fn sample_curve(points: &[Vec3], k: usize) -> (Vec3, Vec3) {
    let j = k / 2;
    let a = points[j];
    let u = derivative(points, j);
    if k.is_multiple_of(2) {
        return (a, u);
    }
    let b = points[j + 1];
    let v = derivative(points, j + 1);
    // Clamp only the Hermite handle length. A very short first or
    // trimmed span must not double back before the next sample.
    let max_handle = 2. * (b - a).length();
    let u = u.clamp_length_max(max_handle);
    let v = v.clamp_length_max(max_handle);
    (
        (a + b) * 0.5 + (u - v) * 0.125,
        (b - a) * 1.5 - (u + v) * 0.25,
    )
}

pub(super) fn ramp(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

// Shorten the last part along the existing curve instead of pulling the
// endpoint back along a single tangent, which can fold the last segment.
pub(super) fn feather(points: &mut [Vec3], trim: f32) {
    let n = points.len() - 1;
    for j in (1..=n).rev() {
        let t = j as f32 / n as f32;
        let x = (t - trim * ramp((t - 0.55) / 0.45)) * n as f32;
        let a = (x as usize).min(n - 1);
        points[j] = points[a].lerp(points[a + 1], x - a as f32);
    }
}

// Near a follicle, local frame rotation can dwarf the spacing
// of the knots. Limit the transverse bow and keep the inner knot
// between its neighbours. The anchored ends never move.
pub(super) fn comb_root(points: &mut [Vec3], length: usize, weight: f32) {
    let end = (points.len() - 1).min(length + 1);
    for i in 1..end {
        let a = points[i - 1];
        let u = points[i] - a;
        let chord = points[i + 1] - a;
        let l2 = chord.length_squared();
        if l2 < 1e-14 {
            continue;
        }
        let along = u.dot(chord) / l2;
        let lateral = u - chord * along;
        let fraction = along.clamp(0.22, 0.78);
        let bound = 0.77 * fraction.min(1. - fraction) * l2.sqrt();
        let knot = a + chord * fraction + lateral.clamp_length_max(bound) * (1. - weight);
        points[i] = knot;
    }
}

// A short wisp occupies only a few millimetres across the skin.
// Fit the endpoint positions and transverse offsets with a cubic.
// Equal longitudinal steps give monotone progress through the arc.
pub(super) fn short_arc(points: &mut [Vec3]) {
    let n = points.len() - 1;
    let start = points[0];
    let chord = points[n] - start;
    let l = chord.length();
    if l < 1e-6 {
        return;
    }
    let axis = chord / l;
    let offset = |q: Vec3| {
        let v = q - start;
        ((v - axis * v.dot(axis)) * 1.5).clamp_length_max(l * 0.41)
    };
    let left = offset(points[n / 3]);
    let right = offset(points[2 * n / 3]);
    for (i, p) in points.iter_mut().enumerate().take(n).skip(1) {
        let t = i as f32 / n as f32;
        *p = start + chord * t + 3. * t * (1. - t) * left.lerp(right, t);
    }
}

// Fit a cubic to the visible fringe. Estimate its two transverse
// controls in the plane orthogonal to the chord. Keep the endpoints
// and the full motion of the guide, reject only local frame kinks.
pub(super) fn fringe_arc(points: &mut [Vec3], strength: f32) {
    let n = points.len() - 1;
    let a = points[0];
    let axis = points[n] - a;
    let len = axis.length();
    if len < 1e-6 || n < 3 {
        return;
    }
    let dir = axis / len;
    let mut l = Vec3::ZERO;
    let mut r = Vec3::ZERO;
    let (mut ll, mut lr) = (0., 0.);
    for (k, &p) in points.iter().enumerate().take(n).skip(1) {
        let t = k as f32 / n as f32;
        let w = 3. * t * (1. - t);
        let x = w * (1. - t);
        let y = w * t;
        let v = p - a;
        let offset = v - dir * dir.dot(v);
        l += x * offset;
        r += y * offset;
        ll += x * x;
        lr += x * y;
    }
    let inv = 1. / (ll * ll - lr * lr);
    let h0 = ((l * ll - r * lr) * inv).clamp_length_max(0.53 * len);
    let h1 = ((r * ll - l * lr) * inv).clamp_length_max(0.53 * len);
    for (k, p) in points.iter_mut().enumerate().take(n).skip(1) {
        let t = k as f32 / n as f32;
        let q = a + t * axis + 3. * t * (1. - t) * h0.lerp(h1, t);
        *p = p.lerp(q, strength);
    }
}

// Arrange the outer tips on shallow swept arches. Use the solved
// root and tip as endpoints to keep the direction and stride of the motion.
pub(super) fn rake_fringe(
    points: &mut [Vec3],
    up: Vec3,
    across: Vec3,
    height: f32,
    bend: f32,
    gain: f32,
) {
    let n = points.len() - 1;
    let first = points[0];
    let line = points[n] - first;
    let span = line.length();
    if span < 1e-5 {
        return;
    }
    let axis = line / span;
    let radial = (up - axis * axis.dot(up)).normalize_or_zero();
    let across =
        (across - radial * radial.dot(across) - axis * axis.dot(across)).normalize_or_zero();
    // Shorter hairs barely leave the scalp. Keep the lift on the
    // underside of long locks low enough for adjacent fibres to overlap.
    let reach = (0.0018 + 0.12 * span) * height;
    for (k, p) in points.iter_mut().enumerate().take(n).skip(1) {
        let t = k as f32 / n as f32;
        let arc = 4. * t * (1. - t);
        let fold = (1. - t) * 1.21 + 0.79 * t;
        let target = first + t * line + (radial * reach * fold + across * bend * (1.22 - t)) * arc;
        *p = p.lerp(target, gain);
    }
}

// Shape the visible take-off from the scalp in the same coordinates
// as the rendered knots. The far handle follows the moving lock and the
// near one leaves the scalp tangentially with a small independent lift.
pub(super) fn comb_takeoff(p: &mut [Vec3], normal: Vec3, bulk: bool, bend: f32, lift: f32) {
    if p.len() < 5 {
        return;
    }
    let n = p.len() - 2;
    let a = p[0];
    let b = p[n];
    let chord = b - a;
    let l = chord.length();
    if l < 0.002 {
        return;
    }
    let dir = chord - normal * normal.dot(chord);
    let side = normal.cross(dir).normalize_or_zero();
    let arch = if bulk {
        0.21 + 0.12 * lift
    } else {
        0.34 + 0.14 * lift
    };
    let u = dir + (side * (bend * 0.42) + normal * arch) * l;
    let v = (p[n + 1] - p[n - 1]).normalize_or_zero() * l;
    for j in 1..n {
        let t = j as f32 / n as f32;
        let target = a.lerp(b, ramp(t)) + t * (1. - t) * ((1. - t) * u - t * v);
        p[j] = p[j].lerp(target, if bulk { 0.49 } else { 0.91 });
    }
}

pub(super) fn fair_wrap(points: &mut [Vec3]) {
    let mut prev = points[0];
    let n = points.len() - 1;
    for j in 1..n {
        let p = points[j];
        points[j] = (prev + 4. * p + points[j + 1]) / 6.;
        prev = p;
    }
}

// Restoring part of the curvature lost to 20-station resampling keeps
// the outer arc of each crossing convex. Project onto the normal plane
// so unequal segment lengths do not slide hairs along the strand.
// ---------------------------------------------------------------------------
// Round-34 root feathering, flyaway wisps and split-tip variation.
// ---------------------------------------------------------------------------

/// Width multiplier over the first few percent of arc. Roots taper into the
/// scalp instead of starting as full-width slats; baby wisps stay visible and
/// only fade slightly.
pub(super) fn root_width_feather(t: f32, short: bool, baby: bool) -> f32 {
    if baby {
        0.76 + 0.24 * ramp(t / 0.030)
    } else if short {
        // Round-37: narrower short-fringe root (was 0.36) so wolf-cut/bob
        // fringe roots read as fine strands instead of chunky tabs.
        0.26 + 0.74 * ramp(t / 0.060)
    } else {
        0.28 + 0.72 * ramp(t / 0.055)
    }
}

/// Lift the emitted exposure `color.a` toward `1.0` over the first few percent
/// of arc. `color.a` is exposure/AO brightness (higher = more lit), not
/// opacity: the baked root AO makes the first samples dark, and the ribbon path
/// adds part of the missing light back (`exposure + (1 - exposure) * weight`)
/// so the hairline/parting/crown reads as individual strands instead of a
/// solid dark cap. Weight `0.30 * (1 - smoothstep(t / 0.075))` at the root for
/// regular ribbons (`0.10` over `t / 0.035` for baby wisps); at `t >= 0.075`
/// (0.035) the exposure is returned unchanged, and the result is clamped to
/// `0.15..=1.0`. Physical AO (root, layer, self-shadow) is unchanged.
pub(super) fn root_exposure_lift(exposure: f32, t: f32, baby: bool) -> f32 {
    let fade = 1.0 - ramp(t / if baby { 0.035 } else { 0.075 });
    if fade <= 0.0 {
        return exposure.clamp(0.15, 1.0);
    }
    let weight = (if baby { 0.10 } else { 0.30 }) * fade;
    (exposure + (1.0 - exposure) * weight).clamp(0.15, 1.0)
}

/// Number of flyaway strips per guide: `round(strength · 3)` (0..=3 of 48,
/// i.e. at most 6.25% — inside the 2–6% target band for typical presets).
pub(super) fn flyaway_count(parameters: &HairParameters) -> usize {
    let strength = (parameters.flyaways.clamp(0.0, 1.0) + 0.35 * parameters.frizz.clamp(0.0, 1.0))
        .clamp(0.0, 1.0);
    ((strength * 3.0).round() as usize).min(3)
}

/// Deterministic flyaway weight in `0..=1` for one `(guide, strip)` ribbon.
/// Driven by the existing `flyaways` and `frizz` follower controls: zero when
/// both are zero (legacy look preserved), and exactly `flyaway_count` strips
/// per guide are selected (rotated across guides so the wisps do not line up).
/// Wraps and baby-hair guides are never reclassified.
pub(super) fn flyaway_weight(
    parameters: &HairParameters,
    guide: usize,
    slot: usize,
    band: bool,
    baby: bool,
) -> f32 {
    if band || baby {
        return 0.0;
    }
    let count = flyaway_count(parameters);
    if count == 0 {
        return 0.0;
    }
    let strength = (parameters.flyaways.clamp(0.0, 1.0) + 0.35 * parameters.frizz.clamp(0.0, 1.0))
        .clamp(0.0, 1.0);
    if (slot + guide * 5) % STRIPS < count {
        0.35 + 0.65 * strength
    } else {
        0.0
    }
}

/// Fraction of the distal curve removed for a split/feathered tip. Deterministic
/// per follower; flyaway wisps are trimmed more so they read as broken ends.
pub(super) fn split_tip_trim(guide: usize, fibre: usize, flyaway: f32, short: bool) -> f32 {
    let r = hair_generator::hash_stream(guide as u32, 0x12F, fibre);
    // Round-37: tame the extreme trim (long was 2.0–17.5%, flyaway up to
    // 33.25%) while keeping staggered ends and thin flyaway tips.
    let base = if short {
        0.010 + 0.070 * r
    } else {
        0.012 + 0.105 * r
    };
    (base * (1.0 + 0.55 * flyaway)).min(0.22)
}

/// Per-follower tip width variation (`1 ± 19%` near the tip, was ±31%) so
/// adjacent strips end in uneven, tapered points instead of a blunt or forked
/// edge.
pub(super) fn tip_width_variation(guide: usize, fibre: usize, t: f32) -> f32 {
    let r = hair_generator::hash_stream(guide as u32, 0x131, fibre);
    1.0 + (r - 0.5) * 0.38 * ramp((t - 0.68) / 0.32)
}

/// Shorten the distal part of a strand along its existing curve (root pinned).
pub(super) fn shorten_tip(points: &mut [Vec3], trim: f32) {
    if trim <= 0.0 || points.len() < 3 {
        return;
    }
    let root = points[0];
    let n = (points.len() - 1) as f32;
    for (j, p) in points.iter_mut().enumerate().skip(1) {
        let t = j as f32 / n;
        let u = ramp((t - 0.62) / 0.38);
        *p = root + (*p - root) * (1.0 - trim * u);
    }
}

/// Bend a flyaway strip away from the coat towards the tip: an outward lift in
/// `dir` with a small S-curve, released after `release` along the arc. Root
/// stays pinned; amplitude is bounded by the caller.
pub(super) fn flyaway_curl(
    points: &mut [Vec3],
    dir: Vec3,
    side: Vec3,
    amplitude: f32,
    release: f32,
    phase: f32,
) {
    if amplitude <= 0.0 || points.len() < 3 {
        return;
    }
    let n = (points.len() - 1) as f32;
    let release = release.clamp(0.0, 0.9);
    for (j, p) in points.iter_mut().enumerate().skip(1) {
        let t = j as f32 / n;
        let u = ramp(((t - release) / (1.0 - release)).clamp(0.0, 1.0));
        let bend = u * u * (1.0 + 0.38 * (u * 5.0 + phase).sin());
        // Round-38 restraint: a gentler sideways curl (0.18 vs 0.28) keeps
        // the wisp curved without long straight criss-cross strips.
        *p += dir * (amplitude * bend) + side * (0.18 * amplitude * u * (u * 4.0 + phase).sin());
    }
}

// ---------------------------------------------------------------------------
// Round-35 multi-filament ribbon breakup and root-only stubble.
// These helpers mirror the WGSL fragment math so the bounds, count and
// determinism can be tested on the CPU without a GPU. All inputs are rest /
// anatomy derived (pigment, visibility, lateral coordinate, arc); there is no
// time or frame term, so the pattern is stable in motion.
// ---------------------------------------------------------------------------

#[cfg(test)]
pub(super) const SUBFILAMENT_ROOT_START: f32 = 0.010;
#[cfg(test)]
pub(super) const SUBFILAMENT_ROOT_END: f32 = 0.085;

/// 2 sub-fibres for short fringe, 6 for gathered braid/tie bundles (round 38:
/// was 4), 3 otherwise.
#[cfg(test)]
pub(super) fn subfilament_count(fringe: f32) -> usize {
    if fringe > 0.5 {
        2
    } else if fringe < 0.0 {
        6
    } else {
        3
    }
}

/// Round-38 soft tip alpha/coverage fade over the last 10% of arc: `1` at
/// `arc <= 0.90`, `0.15` at the tip (`1 - 0.85·smoothstep(0.90, 1.0, arc)`),
/// mirrored from the WGSL `tip_alpha`.
#[cfg(test)]
pub(super) fn tip_alpha_fade(arc: f32) -> f32 {
    1.0 - 0.85 * ramp((arc - 0.90) / 0.10)
}

/// Rootlet/stubble weight over arc: 1 at the follicle, 0 from the end of the
/// root window onward (`smoothstep(0.010, 0.085, t)`).
#[cfg(test)]
pub(super) fn rootlet_envelope(t: f32) -> f32 {
    1.0 - ramp((t - SUBFILAMENT_ROOT_START) / (SUBFILAMENT_ROOT_END - SUBFILAMENT_ROOT_START))
}

#[cfg(test)]
fn fade(x: f32) -> f32 {
    ramp(x)
}

/// WGSL `fract(x)` semantics: `x - floor(x)` (Rust `f32::fract` truncates
/// toward zero for negative inputs and is not the same function).
#[cfg(test)]
pub(super) fn wgsl_fract(x: f32) -> f32 {
    x - x.floor()
}

/// Per-ribbon seed, mirrored exactly from the WGSL:
/// `fract(sin(dot(pigment * K + offset, K2)) * 43758.5453)` with
/// K=(127.1,311.7,74.7), offset=(0.0,3.73,7.17), K2=(12.9898,78.233,37.719).
/// ONLY rest pigment is hashed — no visibility (`params.z`), time or pose.
#[cfg(test)]
pub(super) fn subfilament_seed(rgb: [f32; 3]) -> f32 {
    let d = (rgb[0] * 127.1 + 0.0) * 12.9898
        + (rgb[1] * 311.7 + 3.73) * 78.233
        + (rgb[2] * 74.7 + 7.17) * 37.719;
    wgsl_fract(d.sin() * 43758.5453)
}

/// Sub-filament alpha mask across the clamp-space lateral coordinate
/// `lat = radial.y / radius` in `-1..=1`: narrow lobes (rootlets at the root)
/// with gaps whose depth grows from 0.55 mid-strand to 0.97 at the root.
#[cfg(test)]
pub(super) fn subfilament_mask(
    lat: f32,
    seed: f32,
    count: usize,
    rootlet: f32,
    gathered: bool,
) -> (f32, f32, f32) {
    let nf = count as f32;
    let lane = if gathered { 1.0 } else { 0.0 };
    let band = ((lat * 0.5 + 0.5) * nf + (seed - 0.5) * (0.62 + (1.05 - 0.62) * lane))
        .clamp(0.0, nf - 0.0001);
    let k = band.floor();
    let f = band - k;
    let fh_raw = ((k * 1.7 + seed * 13.1 + 1.0) * 12.9898).sin() * 43758.5453;
    let fh = fh_raw - fh_raw.floor();
    let inner_base = ((0.13 + 0.11 * rootlet) * (1.0 + 0.28 * lane)).min(0.30);
    let inner = (inner_base + (fh - 0.5) * 0.06).clamp(0.08, 0.33);
    // Match WGSL smoothstep edges exactly: span = edge1 - edge0.
    let span = inner - inner * 0.30;
    let lobe = ramp((f - inner * 0.30) / span) * (1.0 - ramp((f - (1.0 - inner)) / span));
    let gap_base = 0.55 + 0.11 * lane;
    let gap_depth = gap_base + (0.97 - gap_base) * rootlet;
    let sub_mask = 1.0 + (lobe - 1.0) * gap_depth;
    let edge_fade = 1.0
        - ramp((lat.abs() - (0.82 + 0.12 * seed)) / (1.0 - (0.82 + 0.12 * seed)))
            * (0.72 + 0.22 * rootlet);
    (sub_mask * edge_fade, k, f)
}

/// Per-filament exposure multiplier (0.84–1.10), darkened in the rootlet
/// window (multiplier 0.82–0.96, up to ~18% darker) so rootlets read as dark stubble without
/// undoing the root exposure lift.
#[cfg(test)]
pub(super) fn subfilament_exposure(fh: f32, rootlet: f32) -> f32 {
    // Exact WGSL mix() forms: mix(0.84,1.10,fh) * mix(1.0,0.82+0.14*fh,rootlet*0.75).
    let mid = 0.84 * (1.0 - fh) + 1.10 * fh;
    let t = rootlet * 0.75;
    let root = 1.0 * (1.0 - t) + (0.82 + 0.14 * fh) * t;
    mid * root
}

/// Deterministic root follicle stipple density (0..1) in the gaps between
/// rootlets: `smoothstep(0.48, 0.84, pore) * rootlet * (1 - sub_mask*0.65)`.
#[cfg(test)]
pub(super) fn rootlet_stipple(lat: f32, seed: f32, t: f32, sub_mask: f32) -> f32 {
    let rootlet = rootlet_envelope(t);
    let pore_v = t * 61.0;
    let pore_u = lat * 2.7 + seed * 11.7;
    let pore =
        wgsl_fract(((pore_u + pore_v * 0.37) * 12.9898 + pore_v * 78.233).sin() * 43758.5453);
    fade((pore - 0.48) / (0.84 - 0.48)) * rootlet * (1.0 - sub_mask * 0.65)
}

/// Strip category for the round-35 root-only width boost.
#[derive(Clone, Copy)]
pub(super) enum RootKind {
    Short,
    Baby,
    Wrap,
    Gathered,
    Long,
}

/// Root-only ADDITIVE width boost for the gathered crown/tie: +1.10·crown for
/// styled/woven guides. Round 38 retired the round-35 parting-seam boost
/// (`+2.20·seam` long / `+0.30·seam` short): it widened seam-rooted long
/// guides to the 1.0 cap, producing the dark crossing root stroke across the
/// chignon/braid front parting now that the dedicated stubble layer fills the
/// part. The caller adds this to the base root-width factor and caps the total
/// at `1.0` (`capped_root_width`) or `0.86` for short fringe; a long seam strip
/// now keeps base 0.62 instead of 1.0. Fades to exact zero by 6% of arc; wraps,
/// baby wisps and non-gathered long strips get no crown term. `seam` is kept
/// in the signature for the documented seam-exposure lift in emit.
pub(super) fn root_stubble_boost(seam: f32, crown: f32, t: f32, kind: RootKind) -> f32 {
    let _ = seam;
    match kind {
        RootKind::Baby | RootKind::Wrap | RootKind::Short | RootKind::Long => 0.0,
        RootKind::Gathered => crown * 1.10 * (1.0 - ramp(t / 0.060)),
    }
}

/// Add the round-38 gathered crown/tie boost to the base root-width factor and
/// cap the total at `1.0` (the mid-strand half-width factor): gathered crown
/// 0.008 + 1.10 -> 1.00. The round-35 seam boost was retired in round 38, so a
/// long seam strip now keeps its 0.62 base. Strips without a boost keep their
/// base root width unchanged. The boost is additive, not a multiplier.
/// Round-37 short-fringe root-width cap: `(base + boost).min(0.86)` so a
/// short fringe root cannot exceed 86% of the mid-strand half-width factor
/// (round-35 allowed up to 1.0 and short roots alone were > 1.1). Long,
/// gathered and baby strips keep the 1.0 `capped_root_width` rule.
pub(super) fn short_fringe_root_width(root_width: f32, boost: f32) -> f32 {
    (root_width + boost).min(0.86)
}

/// Apply the round-37 short-fringe cap (0.86) or the general round-35 cap
/// (1.0) after the additive seam/crown boost. Baby and wrap strips are never
/// short-fringe capped.
pub(super) fn cap_root_width_for_kind(root_width: f32, boost: f32, short: bool, baby: bool) -> f32 {
    if short && !baby {
        short_fringe_root_width(root_width, boost)
    } else {
        capped_root_width(root_width, boost)
    }
}

pub(super) fn capped_root_width(root_width: f32, boost: f32) -> f32 {
    if boost > 0.0 {
        (root_width + boost).min(1.0)
    } else {
        root_width
    }
}

/// Round-38 seam exposure lift: seam-rooted strips get an extra lift toward
/// 1.0 over the first 10% of arc (`+0.55·seam` at the root, fading to 0 at
/// `t = 0.10`). The seam root-width boost is retired, so this attenuates the
/// dark crossing root stroke at the front parting. `exposure` is the already
/// `root_exposure_lift`-ed value.
pub(super) fn seam_exposure_lift(exposure: f32, t: f32, seam: f32) -> f32 {
    let lift = 0.55 * seam * (1.0 - ramp(t / 0.10));
    (exposure + (1.0 - exposure) * lift).clamp(0.15, 1.0)
}

pub(super) fn crossing_lift(points: &[Vec3], j: usize) -> Vec3 {
    if j == 0 || j + 1 == points.len() {
        return Vec3::ZERO;
    }
    let t = derivative(points, j).normalize_or_zero();
    let sag = points[j] - 0.5 * (points[j - 1] + points[j + 1]);
    let arc = j as f32 / (points.len() - 1) as f32;
    let lift = (sag - t * sag.dot(t)) * 0.27;
    lift.clamp_length_max(0.0022) * ramp((arc - 0.40) / 0.20) * ramp((1. - arc) / 0.12)
}
