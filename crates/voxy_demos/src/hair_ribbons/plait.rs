//! Fit the gathered section to the moving scalp. Reconstruct individual crossings below the tie.
use super::*;

// Fit the head rotation from all moving follicle anchors. Subtract the
// centroid before solving so body translation cannot tilt the gather.
pub(super) fn scalp_frame(rods: &[Guide<'_>]) -> Quat {
    let anchors = rods.iter().map(|rod| {
        (
            Vec3::from_array(rod.bind[0].map(|x| x as f32)),
            Vec3::from_array(rod.solved.positions()[0].map(|x| x as f32)),
        )
    });
    fit_rotation(anchors)
}

pub(super) fn fit_rotation(anchors: impl ExactSizeIterator<Item = (Vec3, Vec3)> + Clone) -> Quat {
    let (rest, posed) = anchors
        .clone()
        .fold((Vec3::ZERO, Vec3::ZERO), |(a, b), (r, p)| (a + r, b + p));
    let n = anchors.len().max(1) as f32;
    let mut covariance = glam::Mat3::ZERO;
    let mut moment = glam::Mat3::ZERO;
    for (r, p) in anchors {
        let r = r - rest / n;
        let p = p - posed / n;
        covariance += glam::Mat3::from_cols(p * r.x, p * r.y, p * r.z);
        moment += glam::Mat3::from_cols(r * r.x, r * r.y, r * r.z);
    }
    if moment.determinant().abs() < 1e-10 {
        return Quat::IDENTITY;
    }
    let basis = covariance * moment.inverse();
    let x = basis.x_axis.normalize_or_zero();
    let z = x.cross(basis.y_axis).normalize_or_zero();
    if z.length_squared() < 0.5 {
        return Quat::IDENTITY;
    }
    Quat::from_mat3(&glam::Mat3::from_cols(x, z.cross(x), z)).normalize()
}

// A plait is bound across guides. The independent rods can splay under
// acceleration, so transport each woven section by the mean solved motion
// at its rest height. Retain some local slip and leave scalp anchors alone.
// Only the displayed curves change, never the collision or solver state.
pub(super) fn bind_gathered(
    rods: &[Guide<'_>],
    curves: &mut [Vec<Vec3>],
    tie: Option<Vec3>,
    tail: Option<f32>,
) {
    let rotation = scalp_frame(rods);
    const PITCH: f32 = 0.024;
    let mut sections = BTreeMap::<i32, glam::Vec4>::new();
    let weights = |y: f32| {
        let h = y / PITCH;
        let j = h.floor() as i32;
        let f = h - h.floor();
        [(j, 1. - f), (j + 1, f)]
    };
    for (rod, curve) in rods.iter().zip(curves.iter()) {
        for (&p, r) in curve.iter().zip(rod.bind) {
            let rest = Vec3::from_array(r.map(|c| c as f32));
            for (j, w) in weights(rest.y) {
                *sections.entry(j).or_default() += (p - rotation * rest).extend(1.) * w;
            }
        }
    }
    for (rod, curve) in rods.iter().zip(curves) {
        let steps = curve.len() - 1;
        let anchor = curve[0] - rotation * Vec3::from_array(rod.bind[0].map(|v| v as f32));
        for (k, (p, r)) in curve.iter_mut().zip(rod.bind).enumerate() {
            let rest = Vec3::from_array(r.map(|c| c as f32));
            let weight = if tail.is_some() {
                if k == 0 { 0. } else { 1. }
            } else if let Some(origin) = tie {
                ramp((origin.y + 0.032 - rest.y) / 0.040)
                    * ramp((origin.z + 0.058 - rest.z) / 0.042)
            } else {
                ramp((k as f32 / steps as f32 - 0.32) / 0.20) * ramp((0.675 - rest.y) / 0.085)
            };
            if weight == 0. {
                continue;
            }
            let mut motion = Vec3::ZERO;
            for (j, w) in weights(rest.y) {
                let section = sections[&j];
                motion += section.truncate() * (w / section.w.max(1e-6));
            }
            if let Some(origin) = tie {
                // One hanging braid has a common deflection per section,
                // even when underlying unbound rods splay as the head turns.
                // Transfer sway relative to the tie, limit axial stretch
                // and retain a small amount of actual local displacement.
                let mut h = (origin.y - rest.y).max(0.);
                if tail.is_some() {
                    let near = ramp((origin.z + 0.014 - rest.z) / 0.023);
                    let gather = ramp((k as f32 / steps as f32 - 0.28) / 0.16);
                    h *= near * gather;
                }
                let mut travel = rotation.conjugate() * (motion - anchor);
                travel.y = travel.y.clamp(-0.002 - 0.055 * h, 0.002 + 0.10 * h);
                travel.z = travel.z.min(0.006 + 0.065 * h);
                travel = travel.clamp_length_max(0.004 + 0.65 * h) * ramp(h / 0.114);
                let target = anchor + rotation * (rest + travel);
                let limit = if let Some(hold) = tail {
                    0.0018 + (0.013 - 0.005 * hold) * ramp(h / 0.23)
                } else {
                    0.0013 + 0.0012 * ramp(h / 0.2)
                };
                let slip = (*p - target).clamp_length_max(limit);
                *p = p.lerp(target + slip, weight);
            } else {
                let delta = rotation * rest + motion - *p;
                *p += weight * 0.92 * ramp((delta.length() - 0.001) / 0.004) * delta;
            }
            if tail.is_some() {
                continue;
            }
            // Vary crossing spacing and width coherently across the three
            // locks in rest space. Never feed this back to the length solver.
            let height = 0.675 - rest.y;
            let slack = (height * 42.0).sin();
            let drift = (height * 23.0).sin();
            let lateral = rest.x.clamp(-0.022, 0.022) * (0.13 * slack + 0.09 * drift);
            *p += rotation
                * (weight
                    * Vec3::new(
                        lateral + 0.0035 * drift,
                        0.004 * slack,
                        -0.002 * (1. + drift),
                    ));
        }
    }
}

// Reconstruct the weave at every render station. Resampling the component
// rods alone loses depth between the physical knots, especially where a lock
// dives under the next one. All three locks use the same rest-height clock.
pub(super) fn woven_curve(
    rod: &Guide<'_>,
    centers: &[Vec3],
    scalp: Quat,
    tie: Vec3,
    params: &crate::hair_parameters::HairParameters,
    guide: usize,
) -> Vec<Vec3> {
    let rest: Vec<_> = rod
        .bind
        .iter()
        .map(|r| Vec3::from_array(r.map(|x| x as f32)))
        .collect();
    let phase_offset = (guide % 3) as f32 / 3.;
    let radius = hair_generator::hash_stream(guide as u32, 219, 0).sqrt();
    let radial = guide as f32 * 2.399963;
    let pitch = 0.153 - 0.029 * params.tie_tightness;
    let mut points = Vec::with_capacity(2 * rest.len() - 1);
    points.push(centers[0]);
    for k in 1..2 * rest.len() - 1 {
        let r = sample_curve(&rest, k).0;
        let p = sample_curve(centers, k).0;
        let gate = ramp((r.y - tie.y + 0.055) / 0.036);
        // Fit a tangent through the transition where the physical guide
        // changes from the scalp arc to the first interlocked section.
        let round = |q: &[Vec3]| {
            let j = k / 2;
            let a = q[j];
            let b = q[j + 1];
            let prev = if j == 0 { 2. * a - b } else { q[j - 1] };
            let cubic = if k % 2 == 0 {
                (prev + 4. * a + b) / 6.
            } else {
                (prev + 23. * (a + b) + q[(j + 2).min(q.len() - 1)]) / 48.
            };
            let mid = sample_curve(q, k).0;
            mid.lerp(cubic, gate)
        };
        let (r, p) = if gate > 0. && k + 2 < 2 * rest.len() {
            (round(&rest), round(centers))
        } else {
            (r, p)
        };
        let h = tie.y - r.y;
        // Keep gathered sections against the skull. Let the simulated
        // displacement take over as the lock leaves the tie.
        let target = centers[0] + scalp * (r - rest[0]);
        let free = ramp((h + 0.012) / 0.072) * ramp((tie.z + 0.04 - r.z) / 0.04);
        let slip = p - target;
        let p = p - (1. - free) * (slip - slip.clamp_length_max(0.0022));
        let front = ramp((rest[0].z - 0.060) / 0.04);
        let release = 1. - ramp((k as f32 - 0.3) / 3.6);
        let rise = (0.25 * std::f32::consts::PI * k.min(4) as f32).sin();
        let outer = 1. - ramp((rest[0].y - 0.779) / 0.035);
        let p = p + scalp
            * Vec3::new(
                -0.24 * (r.x - rest[0].x) * release,
                0.0029 * rise,
                0.0018 * rise,
            )
            * front
            * (0.44 + 0.56 * outer);
        let weight = ramp((h + 0.012) / 0.042) * ramp((tie.z + 0.032 - r.z) / 0.032);
        if weight == 0. {
            points.push(p);
            continue;
        }
        // A figure eight exchanges near and far at every crossing. Stagger
        // the section slightly across the lock rather than stacking all the
        // followers of every guide on a single cylindrical axis.
        let cycle = h / pitch;
        let twist = cycle + 0.032 * (3.7 * cycle).sin() + 0.016 * (6.1 * cycle).sin();
        let phase = std::f32::consts::TAU * (twist + phase_offset) + 0.101 * radius * radial.sin();
        let taper = 1. - 0.56 * ramp((h / (params.length_m * 0.68).max(0.01) - 0.42) / 0.58);
        let angle = radial + cycle * 1.85 + 0.26 * (phase + radial).sin();
        let width = 0.00982 * radius * taper.sqrt() * (1. + 0.12 * (phase + 0.81 * cycle).cos());
        let (s, c) = phase.sin_cos();
        let lateral =
            (0.01405 + 0.00155 * (phase + 1.4 * cycle).cos()) * s + 0.0022 * (cycle * 4.2).sin();
        let depth = 0.0105 * (2. * phase + 0.24 * (phase + 2.1 * cycle).cos()).sin();
        let axis = Vec3::new(
            lateral * taper + width * angle.cos() * (1.0 + 0.22 * c * c),
            r.y,
            tie.z - 0.012 - 0.026 * ramp(h / 0.15) + depth * taper + 0.98 * width * angle.sin(),
        );
        let delta = (axis - r).clamp_length_max(0.031);
        points.push(p + scalp * delta * (weight * 0.94));
    }
    points
}
