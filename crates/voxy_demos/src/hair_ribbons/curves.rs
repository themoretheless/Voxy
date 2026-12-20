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
