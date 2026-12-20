//! Group loose guides into drapes and vary the offset within each lock.
use super::*;

// The fitted guide already routes around the shoulder. A wide turn
// of the material frame here would double the apparent excursion.
pub(super) fn shoulder_turn(p: Vec3) -> f32 {
    ramp((0.115 - (p.y - 0.559).abs()) / 0.079)
        * ramp((p.x.abs() - 0.053) / 0.034)
        * ramp((0.116 - p.z.abs()) / 0.065)
}

fn attach_roots(rods: &[Guide<'_>], curves: &mut [Vec<Vec3>], scalp: Quat) {
    // Keep the base of a lifted lock attached to its combed part. The
    // contact solver can move short, neighbouring guides independently.
    for (rod, curve) in rods.iter().zip(curves.iter_mut()) {
        let root = curve[0];
        let origin = Vec3::from_array(rod.bind[0].map(|x| x as f32));
        let n = curve.len() - 1;
        let short = rod.solved.rest_lengths().iter().sum::<f64>() < 0.10;
        for (j, p) in curve.iter_mut().enumerate().skip(1) {
            let rest = Vec3::from_array(rod.bind[j].map(|x| x as f32));
            let t = j as f32 / n as f32;
            let hold = if short {
                1. - ramp((t - 0.22) / 0.70)
            } else {
                1. - ramp((t - 0.036) / 0.21)
            };
            let weight = hold * ramp((rest.y - 0.705) / 0.082);
            let delta = *p - (root + scalp * (rest - origin));
            *p -= weight * (delta - delta.clamp_length_max(0.0011));
        }
    }
}

fn weights(y: f32) -> [(i32, f32); 2] {
    let q = y / 0.018;
    let i = q.floor() as i32;
    let k = q - q.floor();
    [(i, 1. - k), (i + 1, k)]
}

type Lock = (bool, i32);
#[derive(Default, Copy, Clone)]
struct Section {
    bind: glam::Vec4,
    drift: Vec3,
}

struct WaveField {
    groups: Vec<Option<Lock>>,
    cells: BTreeMap<(Lock, i32), Section>,
}

impl WaveField {
    fn collect(rods: &[Guide<'_>], curves: &[Vec<Vec3>], scalp: Quat, clump_size: f32) -> Self {
        let width = 0.010 + 0.022 * clump_size;
        let lock_id = |rod: &Guide<'_>| {
            let root = rod.bind[0].map(|x| x as f32);
            if rod.solved.rest_lengths().iter().sum::<f64>() < 0.10 {
                return None;
            }
            let x = root[0];
            let z = root[2];
            let front = z >= 0.030;
            let coordinate = if front {
                x.signum() * (0.25 + (z - 0.030) * 0.9 + 0.22 * x.abs())
            } else {
                x * 1.24 + 0.1 * z + 0.003 * (93. * x - 25. * z).sin()
            };
            let group = (coordinate / width).round() as i32;
            Some((front, group))
        };
        let mut field = BTreeMap::<(Lock, i32), Section>::new();
        let groups: Vec<_> = rods.iter().map(lock_id).collect();
        for ((rod, curve), &group) in rods.iter().zip(curves).zip(&groups) {
            let Some(group) = group else { continue };
            let origin = Vec3::from_array(rod.bind[0].map(|x| x as f32));
            for (&p, &v) in rod.bind.iter().zip(curve) {
                let p = Vec3::from_array(p.map(|x| x as f32));
                for (bin, weight) in weights(p.y) {
                    let section = field.entry((group, bin)).or_default();
                    section.bind += p.extend(1.) * weight;
                    section.drift += (v - curve[0] - scalp * (p - origin)) * weight;
                }
            }
        }
        Self {
            groups,
            cells: field,
        }
    }

    fn section(&self, id: Lock, y: f32) -> (Vec3, Vec3, f32) {
        let mut mean = Vec3::ZERO;
        let mut drift = Vec3::ZERO;
        let mut support = 0.;
        for (bin, w) in weights(y) {
            let cell = self.cells[&(id, bin)];
            let k = w / cell.bind.w.max(1e-6);
            mean += cell.bind.truncate() * k;
            drift += cell.drift * k;
            support += w * cell.bind.w;
        }
        (mean, drift, support)
    }
}

// A single rod bouncing off the collar can lift its entire bundle out of
// the drape. Correct only motion relative to the same section of the lock.
// Collective motion, the free slip radius, sparse tips and roots stay free.
fn excess_drift(relative: Vec3, support: f32, strength: f32, slip: f32, drop: f32) -> Vec3 {
    let coupling =
        ramp((support - 1.8) / 3.4) * ramp((drop - 0.103) / 0.126) * ramp(strength / 0.48);
    coupling * (relative - relative.clamp_length_max(0.014 + 0.005 * slip))
}

// Collect neighbouring long guides at the same anatomical height. A short
// fringe, and a long guide still travelling over the temple, stay independent.
pub(super) fn shape_waves(
    rods: &[Guide<'_>],
    curves: &mut [Vec<Vec3>],
    params: &crate::hair_parameters::HairParameters,
) {
    let scalp = scalp_frame(rods);
    attach_roots(rods, curves, scalp);
    let strength = params.clump_strength.clamp(0., 1.);
    let field = WaveField::collect(rods, curves, scalp, params.clump_size);
    let amplitude = (params.wave_amplitude_m * 3.8).clamp(0., 0.024);
    let frequency =
        std::f32::consts::TAU * params.wave_frequency.clamp(0., 3.3) / params.length_m.max(0.32);
    for (i, ((rod, curve), &group)) in rods.iter().zip(curves).zip(&field.groups).enumerate() {
        let Some(id @ (front, key)) = group else {
            continue;
        };
        let noise = |j| hair_generator::hash_stream(key as u32, j, 0) - 0.5;
        let phase = if front {
            0.41 * key as f32 + 1.46 * noise(277)
        } else {
            0.49 * key as f32 + 1.83 * noise(277)
        };
        let bend = frequency * (1. + 0.28 * noise(278));
        let radius = amplitude * (1. + 0.55 * noise(279));
        let slip = hair_generator::hash_stream(i as u32, 280, 0);
        let inner = ramp((slip - 0.58) / 0.24);
        let n = curve.len() - 1;
        let anchor = curve[0];
        let rest = rod.bind;
        let pos = |j: usize| Vec3::from_array(rest[j].map(|x| x as f32));
        for (j, center) in curve.iter_mut().enumerate().skip(1) {
            let p = pos(j);
            let h = 0.79 - p.y;
            let weight = ramp((h - 0.018) / 0.12) * ramp((j as f32 / n as f32 - 0.05) / 0.18);
            let temple = ramp((p.y - 0.54) / 0.11)
                * ramp((0.11 - (p.z - 0.03).abs()) / 0.06)
                * ramp((p.x.abs() - 0.03) / 0.04);
            let shoulder = shoulder_turn(p);
            // Route the centreline around the outer arc of the
            // shoulder. A straight vertical path up to the contact point
            // leaves a right angle where the hair turns down the back.
            let neck = ramp((0.074 - p.z.abs()) / 0.052);
            let fall = 0.0093 + 0.004 * noise(306) + 0.003 * slip;
            let solved = *center;
            let lift = shoulder * neck;
            *center += scalp
                * Vec3::new(
                    0.0030 * p.x.signum(),
                    0.004,
                    if front { fall * 0.72 } else { -fall },
                )
                * lift;
            let weight = weight
                * (1. - (if front { 0.64 } else { 0.90 }) * temple)
                * (1. - 0.56 * inner)
                * (1. - 0.44 * shoulder);
            if weight <= 0. {
                continue;
            }
            let (mean, drift, support) = field.section(id, p.y);
            let target = anchor + scalp * (p - pos(0)) + drift;
            *center -= excess_drift(solved - target, support, strength, slip, h);
            // Compress transverse scatter while leaving a few strays. Do
            // not drag the back in through a shoulder when gathering a lock.
            let outward = if front { 1. } else { -1. };
            let gather = Vec3::new(mean.x - p.x, 0., (mean.z - p.z) * 0.61).clamp_length_max(0.026)
                * ((1.08 + 0.61 * ramp((h - 0.21) / 0.20)) * strength).min(1.)
                * (1. - 0.68 * slip.powi(5));
            let curl = ramp((h - 0.25) / 0.16);
            let angle = h * bend
                + curl * (0.72 * (phase * 2.).cos() + 0.21 * (19. * h + phase).sin())
                + phase
                + 0.36 * (13. * h + phase).sin()
                + 0.43 * (slip - 0.5);
            let lateral = 1.10 * angle.sin() + 0.16 * (2. * angle + phase).sin();
            let lift = 0.98 + 0.94 * angle.cos();
            let swing = Vec3::new(lateral, 0., outward * lift) * radius * (1. + 0.45 * curl);
            let lock_key = hair_generator::hash_stream(key as u32, 289, i % 3);
            let lay = phase + 4.6 * (lock_key - 0.5) + 0.75 * angle;
            let coil = Vec3::new(lay.cos(), 0., outward * lay.sin()) * curl * (0.48 * radius);
            let delta = (gather + swing + coil).clamp_length_max(0.041)
                * weight
                * if front { 0.83 } else { 1. };
            *center += scalp * delta;
        }
        for _ in 0..2 {
            let mut prev = curve[0];
            for j in 1..n {
                let p = pos(j);
                let here = curve[j];
                let weight = 0.68 * shoulder_turn(p);
                let delta = (prev + curve[j + 1]) * 0.5 - here;
                let radial = scalp
                    * Vec3::new(p.x.signum() * 0.25, 1., if front { 1. } else { -1. }).normalize();
                curve[j] += weight * (delta - radial * delta.dot(radial).min(0.));
                prev = here;
            }
        }
    }
}

pub(super) fn ponytail(p: &HairParameters) -> bool {
    matches!(p.style, Hairstyle::LowPonytail | Hairstyle::HighPonytail)
        && matches!(
            p.resolved_tie(),
            TieStyle::LowPonytail | TieStyle::HighPonytail | TieStyle::Ponytail
        )
}

pub(super) fn arrange_locks(
    rods: &[Guide<'_>],
    curves: &mut [Vec<Vec3>],
    params: &HairParameters,
    wrap_guides: &[bool],
) {
    let scalp = scalp_frame(rods);
    let tied = ponytail(params);
    for (i, (rod, curve)) in rods.iter().zip(curves).enumerate() {
        let seed = i as u32;
        let n = curve.len() - 1;
        let pos = |j: usize| Vec3::from_array(rod.bind[j].map(|x| x as f32));
        let root = pos(0);
        if wrap_guides.get(i).copied().unwrap_or(false) {
            fair_wrap(curve);
            fair_wrap(curve);
            continue;
        }
        if rod.solved.rest_lengths().iter().sum::<f64>() < 0.1 {
            continue;
        }
        let noise = hair_generator::hash_stream(seed, 381, 0) - 0.5;
        let phase = 41. * root.x + 28. * root.z + 1.9 * noise;
        // Keep the actual solved displacement. Bias only the rest shape,
        // parallel-transported by the fitted scalp. Never move the anchor.
        if tied {
            let tip = pos(n);
            let taper = ramp((0.67 - tip.y) / 0.14);
            for (j, v) in curve.iter_mut().enumerate().skip(1) {
                let p = pos(j);
                let end = j as f32 / n as f32;
                let drop = ramp((0.77 - p.y) / 0.23) * ramp((end - 0.32) / 0.26);
                let wave = phase + 7.6 * drop;
                let out = Vec3::new(wave.sin(), 0., -1. - wave.cos());
                let tail = Vec3::new(0.013 * (1.6 * phase).sin(), 0., -0.015 * (0.6 + noise));
                *v += scalp * (out * 0.0067 + tail * (0.50 + end)) * drop * taper;
            }
        } else {
            let side = pos(n / 2).x.signum();
            let front = ramp((root.z - 0.025) / 0.056);
            for (j, v) in curve.iter_mut().enumerate().skip(1) {
                let p = pos(j);
                let z = p.z - 0.043;
                let face = ramp((p.z - 0.034) / 0.086);
                let t = j as f32 / n as f32;
                let release = ramp(t / 0.23) * ramp((0.82 - p.y) / 0.11);
                let bias = front * face * release * (0.44 + 0.25 * noise);
                let angle = side * bias * (1. - ramp((p.x.abs() - 0.067) / 0.042));
                let xz = Vec3::new(p.x, 0., z);
                let moved = Quat::from_rotation_y(angle) * xz;
                let ear = ramp((p.x.abs() - 0.044) / 0.044) * ramp((0.070 - z.abs()) / 0.058);
                let near = ramp((0.058 - (root.z - 0.030).abs()) / 0.031)
                    * ramp((p.x.abs() - 0.049) / 0.038);
                let fold = if root.z < 0.03 { 1. } else { -1. };
                let layer = 0.46 + 0.52 * noise + 0.17 * (root.y * 82. + root.x * 14.).sin();
                let spread = 0.055 * fold * layer * near;
                let flow = Vec3::new(p.x.signum() * 0.004 * ear, 0., spread + 0.014 * noise * ear);
                *v += scalp * ((moved - xz) + flow * release);
            }
        }
    }
}

// The short canonical guides sweep out from the scalp. Follow an
// ellipsoidal arc over the temple to lay their ends along longer locks,
// with the solver still contributing bending relative to the root.
pub(super) fn sweep_layers(rods: &[Guide<'_>], curves: &mut [Vec<Vec3>], params: &HairParameters) {
    let canonical = params.geometry_is_default();
    let scalp = scalp_frame(rods);
    let radii = Vec3::new(0.079, 0.100, 0.091);
    let centre = Vec3::new(0., 0.72, 0.05);
    for (i, (rod, curve)) in rods.iter().zip(curves).enumerate() {
        let seed = i as u32;
        let root = Vec3::from_array(rod.bind[0].map(|x| x as f32));
        let anchor = curve[0];
        let len = rod.solved.rest_lengths().iter().sum::<f64>() as f32;
        let count = (curve.len() - 1) as f32;
        let phase = hair_generator::hash_stream(seed, 325, 0) * std::f32::consts::TAU;
        let flow = 33. * root.x + 15. * root.z + 0.5 * phase.sin();
        if len < 0.10 && (canonical || len > 0.034) {
            let p = (root - centre) / radii;
            let n = p.normalize_or_zero();
            let temple = ramp((root.x.abs() - 0.037) / 0.034);
            let aim = if canonical {
                let backward = ramp((0.095 - root.z) / 0.036);
                let central = (root.x / 0.054 + 0.39 + 0.18 * (root.z * 89.).sin()).clamp(-1., 1.);
                let up = (1. - temple) * ramp((root.z - 0.064) / 0.039);
                Vec3::new(
                    (0.67 - 0.37 * temple) * central,
                    -0.44 - 0.23 * temple + 0.59 * up,
                    -0.76 - 0.12 * backward - 0.18 * temple + 0.18 * flow.sin(),
                )
            } else {
                let separation = (root.x - params.parting.line_x().unwrap_or(0.)).signum();
                Vec3::new(
                    0.29 * separation + 0.66 * params.fringe_side_sweep,
                    -0.68 - 0.15 * flow.cos(),
                    0.52 + 0.08 * flow.sin(),
                )
            };
            let tangent = (aim - n * n.dot(aim)).normalize_or_zero();
            let travel = len / (radii * tangent).length().max(0.01);
            for (j, v) in curve.iter_mut().enumerate().skip(1) {
                let r = Vec3::from_array(rod.bind[j].map(|x| x as f32));
                let t = j as f32 / count;
                let angle = travel * t * (0.95 + 0.09 * phase.sin());
                let out = n * angle.cos() + tangent * angle.sin();
                let ease = ramp(t / 0.68);
                let body = p.length() + (1. - p.length()) * 0.65 * ease;
                let arch = (0.0023 + 0.0011 * phase.cos() + 0.0020 * flow.sin())
                    * (std::f32::consts::PI * t).sin();
                let lift = arch + (0.0068 + 0.0057 * (1. - temple)) * ramp(t / 0.24);
                let path = centre + out * radii * body + out * lift;
                let delta = *v - anchor - scalp * (r - root);
                *v = anchor + scalp * (path - root) + delta.clamp_length_max(0.004);
            }
        } else if len >= 0.10 {
            let back = ramp((0.063 - root.z) / 0.046);
            for (j, v) in curve.iter_mut().enumerate().skip(1) {
                let p = Vec3::from_array(rod.bind[j].map(|x| x as f32));
                let t = j as f32 / count;
                let along = ramp((t - 0.09) / 0.42);
                let a = flow + 7.8 * t + phase.sin() * 1.22;
                let swing = Vec3::new(a.sin(), 0., (a + 1.27).sin());
                let outer = Vec3::new(p.x.signum() * 0.41, 0., -back);
                let tip = ramp((t - 0.69) / 0.31);
                let style = if canonical { 1.0 } else { 0.65 };
                // Put the first visible long drape on the rear side of
                // the temple, then let some layers fall in front of the ear.
                let temple = ramp((root.z + 0.009) / 0.028)
                    * ramp((p.y - 0.51) / 0.13)
                    * ramp((p.x.abs() - 0.033) / 0.039);
                let layer = hair_generator::hash_stream(seed, 326, 0);
                let sheet = Vec3::new(
                    p.x.signum() * 0.002,
                    0.,
                    (0.017 + 0.009 * phase.cos()) * layer,
                );
                if canonical {
                    *v += scalp * sheet * temple * ramp(t / 0.30);
                }
                let arc = (swing * (0.0045 + 0.0035 * tip)
                    + outer * (0.008 + 0.007 * flow.cos() + 0.014 * tip))
                    * style
                    * along;
                *v += scalp * arc;
            }
        }
    }
}

#[test]
fn only_large_motion_relative_to_a_supported_lock_is_gathered() {
    let ordinary = Vec3::new(0.002, -0.006, 0.009);
    let jump = Vec3::new(-0.021, 0.076, -0.018);
    for (drift, support, strength, drop) in [
        (ordinary, 16., 0.55, 0.35),
        (jump, 1., 0.55, 0.35),
        (jump, 16., 0., 0.35),
        (jump, 16., 0.55, 0.075),
    ] {
        assert_eq!(
            excess_drift(drift, support, strength, 0.5, drop),
            Vec3::ZERO
        );
    }
    let limited = jump - excess_drift(jump, 16., 0.55, 0.5, 0.35);
    assert!((limited.length() - 0.0165).abs() < 1e-6);
    assert!(limited.normalize().dot(jump.normalize()) > 0.99999);
}
