//! Minkowski sums of axis-aligned boxes, balls and vertical line segments.
//! A capsule is a rounded segment. Adding two shapes adds both their core
//! half extents and their radii. No sampling along a long capsule is needed.
use crate::math::{add, dot, finite3, norm, scale, sub};

type V = [f64; 3];

#[derive(Clone, Copy, Debug)]
pub(super) struct Shape {
    pub(super) half: V,
    pub(super) radius: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hit {
    pub(super) time: f64,
    pub(super) normal: V,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Gap {
    pub(super) distance: f64,
    pub(super) normal: V,
}

impl Shape {
    pub(super) const fn block(half: V) -> Self {
        Self { half, radius: 0. }
    }

    pub(super) const fn round(radius: f64, half_height: f64) -> Self {
        Self {
            half: [0., half_height, 0.],
            radius,
        }
    }

    pub(super) fn plus(self, other: Self) -> Self {
        Self {
            half: add(self.half, other.half),
            radius: self.radius + other.radius,
        }
    }

    pub(super) fn envelope(self) -> V {
        self.half.map(|h| h + self.radius)
    }

    /// Signed separation and outward normal, including a point inside the core.
    pub(super) fn gap(self, p: V, v: V) -> Gap {
        let offset = std::array::from_fn(|i| p[i] - p[i].clamp(-self.half[i], self.half[i]));
        let length = norm(offset);
        if length > 0. {
            return Gap {
                distance: length - self.radius,
                normal: scale(offset, length.recip()),
            };
        }
        let mut normal = [0.; 3];
        let mut best = f64::NEG_INFINITY;
        for i in 0..3 {
            if self.half[i] == 0. && self.radius == 0. {
                continue; // Inactive axis of a planar box.
            }
            let distance = p[i].abs() - self.half[i];
            let side = if p[i] < 0. { -1. } else { 1. };
            // At a shared edge, entering the solid requires closing *all*
            // separating axes. A tangent plane permits continued sliding.
            if distance > best || (distance == best && side * v[i] > dot(v, normal)) {
                best = distance;
                normal = [0.; 3];
                normal[i] = side;
            }
        }
        Gap {
            distance: best - self.radius,
            normal,
        }
    }

    pub(super) fn impact(self, p: V, v: V, max: f64) -> Option<Hit> {
        if self.radius == 0. {
            let (entry, exit) = slabs(p, v, self.half)?;
            if (0..3).any(|k| self.half[k] > 0. && v[k] == 0. && p[k].abs() >= self.half[k]) {
                return None;
            }
            return (entry.time > 0. && entry.time < exit.time && entry.time <= max)
                .then_some(entry);
        }
        self.cast(p, v, max)
    }

    /// Earliest positive intersection. Starting inside returns the exit.
    pub(super) fn cast(self, p: V, v: V, max: f64) -> Option<Hit> {
        let (near, far) = slabs(p, v, self.envelope())?;
        if near.time > max || far.time <= 0. {
            return None;
        }
        if self.radius == 0. {
            let hit = if near.time > 0. { near } else { far };
            return (hit.time <= max && hit.time.is_finite()).then_some(hit);
        }
        // Squared distance to the core is quadratic between crossings of
        // its six planes. The expanded bounding box is only a broad phase.
        let mut cuts = [0.; 8];
        let mut end = 1;
        for i in 0..3 {
            if v[i] == 0. {
                continue;
            }
            for plane in [-self.half[i], self.half[i]] {
                let time = (plane - p[i]) / v[i];
                if time > 0. && time < max {
                    cuts[end] = time;
                    end += 1;
                }
            }
        }
        cuts[1..end].sort_unstable_by(f64::total_cmp);
        cuts[end] = max;
        for pair in cuts[..=end].windows(2) {
            let (lo, hi) = (pair[0], pair[1]);
            if hi < near.time || lo > far.time || hi <= lo {
                continue;
            }
            if let Some(hit) = self.segment(p, v, lo, hi) {
                return Some(hit);
            }
        }
        None
    }

    fn segment(self, p: V, v: V, lo: f64, hi: f64) -> Option<Hit> {
        let mid = lo + 0.5 * (hi - lo);
        let mut start = [0.; 3];
        let mut delta = [0.; 3];
        for i in 0..3 {
            let x = v[i].mul_add(mid, p[i]);
            if x.abs() > self.half[i] {
                let plane = self.half[i].copysign(x);
                start[i] = v[i].mul_add(lo, p[i] - plane);
                delta[i] = v[i];
            }
        }
        let roots = sphere_roots(start, delta, self.radius)?;
        for root in roots {
            let time = lo + root.time;
            if root.time >= 0. && time > 0. && time <= hi {
                return Some(Hit { time, ..root });
            }
        }
        None
    }
}

fn slabs(p: V, v: V, half: V) -> Option<(Hit, Hit)> {
    let mut near = Hit {
        time: f64::NEG_INFINITY,
        normal: [0.; 3],
    };
    let mut far = Hit {
        time: f64::INFINITY,
        normal: [0.; 3],
    };
    for i in 0..3 {
        if v[i] == 0. {
            if p[i].abs() > half[i] {
                return None;
            }
            continue;
        }
        let side = half[i].copysign(v[i]);
        let entry = (-side - p[i]) / v[i];
        let exit = (side - p[i]) / v[i];
        if entry > near.time {
            near.time = entry;
            near.normal = [0.; 3];
            near.normal[i] = -v[i].signum();
        }
        if exit < far.time {
            far.time = exit;
            far.normal = [0.; 3];
            far.normal[i] = v[i].signum();
        }
        if near.time > far.time {
            return None;
        }
    }
    Some((near, far))
}

/// Solve in the plane through the closest approach. This avoids subtracting
/// two large squared distances for small targets far from the ray origin.
pub(super) fn sphere_roots(p: V, v: V, radius: f64) -> Option<[Hit; 2]> {
    let speed2 = dot(v, v);
    if speed2 <= 0. || !speed2.is_finite() {
        return None;
    }
    let base = -dot(p, v) / speed2;
    let closest = std::array::from_fn(|i| v[i].mul_add(base, p[i]));
    let residual = radius.mul_add(radius, -dot(closest, closest));
    if residual < 0. {
        return None;
    }
    let offset = (residual / speed2).sqrt();
    Some([-offset, offset].map(|t| {
        let radial = add(closest, scale(v, t));
        Hit {
            time: base + t,
            normal: scale(radial, norm(radial).recip()),
        }
    }))
}

/// Intersect an axis-aligned box rounded by a sphere. A zero core yields a
/// sphere, [0,h,0] yields a vertical capsule. For unit direction the returned
/// parameter is distance. The normal points outward, also for exit hits.
#[must_use]
pub fn raycast_rounded_box(
    origin: V,
    direction: V,
    center: V,
    half: V,
    radius: f64,
    max_distance: f64,
) -> Option<(f64, V)> {
    let p = sub(origin, center);
    if !finite3(p)
        || !finite3(direction)
        || !finite3(half)
        || !radius.is_finite()
        || radius < 0.
        || half.iter().any(|&h| h < 0. || (radius == 0. && h == 0.))
        || !max_distance.is_finite()
        || max_distance <= 0.
    {
        return None;
    }
    let hit = Shape { half, radius }.cast(p, direction, max_distance)?;
    finite3(hit.normal).then_some((hit.time, hit.normal))
}
