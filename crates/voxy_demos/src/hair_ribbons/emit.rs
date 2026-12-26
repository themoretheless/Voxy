//! Transport cached offsets through the current rod directors, shade and
//! emit ribbons. The cache never replaces sampling the current light volume.
use super::*;

/// Round-42 strip width tuning: with STRIPS=60 the FOLLOWERS/strips factor is
/// 1.0, so each strip is 0.80× the round-41 48-strip width. 1.06 makes it
/// **0.848×** the old strip (inside the 0.84–0.88 target) while total strip
/// width rises 6% (60·1.06 = 63.6 vs 48·1.25 = 60).
pub(super) const STRAND_WIDTH: f32 = 1.06;
use follower::{Cut, Fibre, Knot, Style};
use std::sync::OnceLock;

struct Output<'a> {
    destination: Destination<'a>,
    next: usize,
}

struct Station {
    vis: f32,
    fill: f32,
    facing: f32,
    normal: Vec3,
    center: Vec3,
    slope: Vec3,
}

struct MovingGuide<'a> {
    style: Style<'a>,
    centers: Vec<Vec3>,
    frames: Vec<Quat>,
    visibility: Vec<Station>,
    pose: Mat4,
    scalp: Quat,
    braid: bool,
}

impl MovingGuide<'_> {
    fn shade(
        style: Style<'_>,
        centers: &[Vec3],
        pose: Mat4,
        density: &Density,
        light: Vec3,
        rear: Vec3,
    ) -> Vec<Station> {
        let Style {
            rod,
            woven,
            compact,
            ..
        } = style;
        let steps = (rod.solved.positions().len() - 1) * 2;
        (0..=steps)
            .map(|k| {
                let (p, slope) = if woven {
                    (
                        centers[k],
                        pose.transform_vector3(2. * derivative(centers, k)),
                    )
                } else {
                    (sample_curve(centers, k).0, Vec3::ZERO)
                };
                // Upper rear fill reaches the tops of crossing locks even
                // when the front key is fully occluded.
                let key = density.visibility(p, light);
                let fill = density.visibility(p, rear);
                let surface = density.surface(p);
                let facing = surface.dot(rear.normalize());
                let normal = pose.transform_vector3(surface);
                let center = pose.transform_point3(p);
                let fill = if compact {
                    let crossing = ramp((k as f32 / steps as f32 - 0.20) / 0.22);
                    fill * (1. - crossing * (1. - fill) * 1.22).max(0.12)
                } else {
                    fill
                };
                Station {
                    vis: key * 0.42 + fill * 0.58,
                    fill,
                    facing,
                    normal,
                    center,
                    slope,
                }
            })
            .collect()
    }

    fn directors(style: Style<'_>, centers: &[Vec3], scalp_delta: Quat, braid: bool) -> Vec<Quat> {
        let Style {
            rod, woven, cut, ..
        } = style;
        let (short, styled, draped, baby) = (
            style.short(),
            style.styled(),
            style.draped(),
            style.baby(braid),
        );
        let (canonical, bob, pony) = (cut == Cut::Canonical, cut == Cut::Bob, cut == Cut::Pony);
        let mut frames: Vec<_> = rod
            .solved
            .orientations()
            .iter()
            .map(|q| Quat::from_array(q.map(|v| v as f32)))
            .collect();
        if draped || woven || styled {
            let n = frames.len() as f32;
            for (j, (q, base)) in frames
                .iter_mut()
                .zip(rod.solved.rest_orientations())
                .enumerate()
            {
                let t = j as f32 / n;
                let hold = if pony {
                    1. - ramp((t - 0.44) / 0.26)
                } else if short {
                    1. - ramp((t - 0.22) / 0.70)
                } else if woven {
                    1. - ramp((t - 0.24) / 0.16)
                } else {
                    1. - ramp((t - 0.036) / 0.21)
                };
                let weight = hold * ramp((rod.bind[j][1] as f32 - 0.677) / 0.063);
                let axis = scalp_delta * Quat::from_array(base.map(|x| x as f32));
                *q = q.slerp(axis, weight);
            }
        }
        if (canonical || bob) && short && !baby {
            for (j, q) in frames.iter_mut().enumerate() {
                let axis = (*q * Vec3::Z).normalize_or_zero();
                let dir = (centers[j + 1] - centers[j]).normalize_or_zero();
                if axis.length_squared() > 0.5 && dir.length_squared() > 0.5 {
                    *q = Quat::from_rotation_arc(axis, dir) * *q;
                }
            }
        }

        frames
    }

    fn trace(
        &self,
        hair: &FemaleHair,
        f: Fibre,
        row: Option<&[Knot]>,
        points: &mut Vec<Vec3>,
        colors: &mut Vec<glam::Vec4>,
    ) {
        let Style {
            rod, woven, i, cut, ..
        } = self.style;
        let pose = self.pose;
        let fibre = f.id;
        let combed = matches!(cut, Cut::Canonical | Cut::Bob)
            && self.style.short()
            && !self.style.baby(self.braid);
        let root = rod.solved.positions()[0].map(|v| v as f32);
        points.clear();
        colors.clear();
        for (j, center) in self
            .centers
            .iter()
            .step_by(if woven { 2 } else { 1 })
            .enumerate()
        {
            let t = j as f32 / (rod.solved.positions().len() - 1) as f32;

            let knot = row.map_or_else(|| f.knot(self.style, hair, self.braid, j), |row| row[j]);
            let mut strand = self.frames[j.min(self.frames.len() - 1)] * knot.local;
            if combed {
                strand = strand * (0.16 + 0.27 * t) + self.scalp * knot.comb;
            }
            points.push(if woven {
                pose.transform_vector3(strand)
            } else {
                pose.transform_point3(*center + strand)
            });

            let ao = hair_fibre_exposure(&hair.parameters, i, fibre, t, knot.exposure_radius, root);
            let [r, g, b] = knot.rgb;
            colors.push(glam::Vec4::new(r, g, b, ao));
        }
    }

    /// Vary the direction of the free fringe in the moving scalp frame.
    fn sweep_fringe(&self, points: &mut [Vec3], params: &HairParameters, f: Fibre) {
        let Fibre {
            family, separation, ..
        } = f;
        let (pose, scalp) = (self.pose, self.scalp);
        let bind = self.style.rod.bind[0];
        let crown_weight = self.style.crown_weight;
        let x = bind[0] as f32;
        let z = bind[2] as f32;
        let normal = (Vec3::from_array(bind.map(|v| v as f32)) - Vec3::new(0., 0.72, 0.055))
            .normalize_or_zero();
        let up = pose.transform_vector3(scalp * normal);
        let side = pose.transform_vector3(scalp * Vec3::X);
        let arch = (184. * x + 29. * z + 0.63 * family).sin();
        let volume = 1.19 + 0.37 * arch + 0.43 * (family - 0.5) + 0.23 * separation;
        let bend = -0.0073 * params.fringe_side_sweep
            + 0.0068 * (99. * x + 26. * z).cos()
            + 0.0018 * separation;
        rake_fringe(
            points,
            up,
            side,
            volume,
            bend,
            0.67 * (1. - 0.84 * crown_weight),
        );
    }

    /// Arch short undercoat fibres across adjacent root cells. The quartic
    /// window has zero displacement and slope at both ends, so neither a
    /// pinned follicle nor the transition into the plait can slide.
    fn bridge_roots(&self, points: &mut [Vec3], fibre: usize) {
        let Style {
            rod,
            i,
            woven,
            crown,
            length,
            ..
        } = self.style;
        if crown <= 0. || points.len() < 3 {
            return;
        }
        let root = Vec3::from_array(rod.bind[0].map(|v| v as f32));
        let normal = (root - Vec3::new(0., 0.72, 0.055)).normalize_or_zero();
        let tangent = (Vec3::X - normal * normal.x).normalize_or_zero();
        let up = self.pose.transform_vector3(self.scalp * normal);
        let side = self.pose.transform_vector3(self.scalp * tangent);
        let random = |stream| hair_generator::hash_stream(i as u32, stream, fibre);
        let rise = 0.00055 + random(189) * 0.00205;
        let spread = (random(155) - 0.5) * 0.010;
        let delta = (up * rise + side * spread) * crown;
        let n = points.len() - 1;
        let reach = if woven { 0.070 } else { 0.035 };
        let scale = length / (n as f32 * reach);
        for (j, p) in points.iter_mut().enumerate().take(n).skip(1) {
            let t = j as f32 * scale;
            if t >= 1. {
                break;
            }
            let a = t * (1. - t) * 4.;
            *p += delta * a * a;
        }
    }

    fn comb(&self, params: &HairParameters, f: Fibre, points: &mut [Vec3]) {
        let Style {
            rod, cut, woven, i, ..
        } = self.style;
        let Fibre {
            id: fibre, lining, ..
        } = f;
        let random = |stream| hair_generator::hash_stream(i as u32, stream, fibre);
        let (draped, short, styled, baby) = (
            self.style.draped(),
            self.style.short(),
            self.style.styled(),
            self.style.baby(self.braid),
        );
        let (waves, bob, pony) = (cut == Cut::Waves, cut == Cut::Bob, cut == Cut::Pony);
        let steps = (rod.solved.positions().len() - 1) * 2;
        if woven {
            let mut prev = points[0];
            let n = points.len() - 1;
            for j in 1..n {
                let here = points[j];
                let arc = ramp((rod.bind[j][1] as f32 - 0.66) / 0.05);
                points[j] = here + ((prev + points[j + 1]) * 0.5 - here) * 0.41 * arc;
                prev = here;
            }
        }
        if self.style.band {
            fair_wrap(points);
        }
        if baby {
            short_arc(points);
        } else if draped {
            if short {
                comb_root(points, steps / 2 - 1, 0.12);
                fringe_arc(points, if lining { 0.62 } else { 0.90 });
                if waves && !lining {
                    self.sweep_fringe(points, params, f);
                }
            } else {
                comb_root(points, 5, 0.29);
                let mut prev = points[0];
                for j in 1..points.len() - 1 {
                    let here = points[j];
                    let rest = Vec3::from_array(rod.bind[j].map(|x| x as f32));
                    let weight = 0.42 * shoulder_turn(rest);
                    points[j] = here.lerp((prev + points[j + 1]) * 0.5, weight);
                    prev = here;
                }
            }
        }
        if styled {
            if pony {
                comb_root(points, 4, 0.16);
            } else {
                fair_wrap(points);
            }
            fair_wrap(points);
            feather(
                points,
                random(65).powi(2) * if pony { 0.175 } else { 0.116 },
            );
        }
        if draped {
            feather(
                points,
                random(65).powi(2)
                    * if short {
                        if lining { 0.32 } else { 0.125 }
                    } else if bob {
                        0.063
                    } else {
                        0.117
                    },
            );
        }
        if lining && (woven || (waves && !baby && short)) {
            self.bridge_roots(points, fibre);
        }
    }

    fn flyaway(&self, params: &HairParameters, f: Fibre) -> f32 {
        flyaway_weight(
            params,
            self.style.i,
            f.slot,
            self.style.band,
            self.style.baby(self.braid),
        )
    }

    /// Round-34 finishing pass: flyaway wisps curve off the coat and every strip
    /// gets a deterministic split/feathered tip trim. Roots remain pinned.
    fn finish(&self, params: &HairParameters, f: Fibre, points: &mut [Vec3]) {
        let w = self.flyaway(params, f);
        if w > 0.0 {
            let Style { rod, i, .. } = self.style;
            let random = |stream| hair_generator::hash_stream(i as u32, stream, f.id);
            let bind = rod.bind[0];
            let normal = (Vec3::from_array(bind.map(|v| v as f32)) - Vec3::new(0., 0.72, 0.055))
                .normalize_or_zero();
            let up = self.pose.transform_vector3(self.scalp * normal);
            let side = self.pose.transform_vector3(self.scalp * Vec3::X);
            let back = self.pose.transform_vector3(self.scalp * Vec3::Z);
            // Round-38 restraint: mostly upward/outward (smaller sideways and
            // back components => fewer criss-crossing directions), shorter
            // amplitude for long guides, later release for softer bends.
            let dir = (up * (0.55 + 0.45 * random(317))
                + side * ((random(318) - 0.5) * 0.65)
                + back * ((random(319) - 0.5) * 0.45))
                .normalize_or_zero();
            let long_scale = if self.style.length > 0.35 { 0.82 } else { 1.0 };
            let amplitude = (0.004 + 0.010 * random(320))
                * w
                * long_scale
                * if self.style.short() { 0.72 } else { 1.0 };
            let release = 0.35 + 0.40 * random(321);
            flyaway_curl(
                points,
                dir,
                side,
                amplitude,
                release,
                random(322) * std::f32::consts::TAU,
            );
        }
        shorten_tip(
            points,
            split_tip_trim(self.style.i, f.id, w, self.style.short()),
        );
    }

    fn takeoff(&self, f: Fibre, points: &[Vec3]) -> ([Vec3; 9], usize) {
        let Style { rod, woven, i, .. } = self.style;
        let (pose, scalp) = (self.pose, self.scalp);
        let (draped, short, styled, pony) = (
            self.style.draped(),
            self.style.short(),
            self.style.styled(),
            self.style.cut == Cut::Pony,
        );
        let Fibre {
            id: fibre,
            family,
            separation,
            lining,
            ..
        } = f;
        let visibility = &self.visibility;
        let bind = rod.bind[0];
        let random = |stream| hair_generator::hash_stream(i as u32, stream, fibre);
        let steps = (rod.solved.positions().len() - 1) * 2;
        let mut takeoff = [Vec3::ZERO; 9];
        let len = if woven {
            9.min(steps + 1)
        } else if (draped && !short) || (styled && pony) {
            7.min(steps + 1)
        } else if styled {
            3.min(steps + 1)
        } else {
            0
        };
        if len > 0 {
            for (k, pt) in takeoff[..len].iter_mut().enumerate() {
                *pt = sample_curve(points, k).0
                    + if woven {
                        visibility[k].center
                    } else {
                        Vec3::ZERO
                    };
            }
            let normal = (Vec3::from_array(bind.map(|v| v as f32)) - Vec3::new(0., 0.72, 0.055))
                .normalize_or_zero();
            let direction = pose.transform_vector3(scalp * normal).normalize_or_zero();
            comb_takeoff(
                &mut takeoff[..len],
                direction,
                lining,
                0.74 * (family - 0.5) + 0.26 * separation,
                random(114),
            );
        }
        (takeoff, len)
    }

    #[allow(clippy::too_many_lines)]
    fn emit(&self, out: &mut Output<'_>, f: Fibre, stroke: &Stroke<'_>, target: &Target<'_>) {
        let Style {
            rod,
            woven,
            compact,
            seam,
            ..
        } = self.style;
        let short = self.style.short();
        let baby = self.style.baby(self.braid);
        let visibility = &self.visibility;
        let Stroke { points, colors } = *stroke;
        let Target {
            density,
            detail,
            params,
            ..
        } = *target;
        let flyaway = self.flyaway(params, f);
        let steps = (rod.solved.positions().len() - 1) * 2;
        let (takeoff, len) = self.takeoff(f, points);
        for (
            k,
            &Station {
                vis,
                fill,
                facing,
                normal,
                center,
                slope,
            },
        ) in visibility.iter().enumerate().step_by(detail.stride())
        {
            let (p, d) = if k + 1 < len {
                (takeoff[k], derivative(&takeoff[..len], k) * 2.)
            } else {
                let (p, d) = sample_curve(points, k);
                if woven {
                    (p + center, d + slope)
                } else {
                    (p, d)
                }
            };
            let t = k as f32 / steps as f32;
            let mut color = colors[k / 2];
            if !k.is_multiple_of(2) {
                color = (color + colors[k / 2 + 1]) * 0.5;
            }
            // The normalized root-to-tip coordinate overexposes short
            // fringe ends that are still close to the scalp.
            if short && !baby {
                color.w *= 1. - 0.24 * params.ao_strength * ramp(t / 0.35);
            }
            let shadow = params.ao_strength * params.self_shadow_strength;
            // Approximate the difference in optical depth across a bundle.
            // End trimming shifts the sample along the tangent, so
            // only count transverse displacement.
            let axis = d.normalize_or_zero();
            let offset = p - center;
            let depth =
                ((offset - axis * axis.dot(offset)).dot(normal) / density.cell).clamp(-1., 1.);
            let envelope = 1.
                + shadow
                    * ((if short { 0.18 } else { 0.36 }) * depth
                        + (if compact {
                            0.75
                        } else if short {
                            0.16
                        } else {
                            0.32
                        }) * facing);
            color.w = (color.w * (1. - shadow * (1. - vis) * 0.50) * envelope).clamp(0.15, 1.);
            // Round-34 root feathering: `color.a` is exposure/AO brightness
            // (higher = more lit), not opacity. The baked root AO stays
            // physical; the ribbon path lifts the emitted exposure toward 1.0
            // over the first few percent of arc so the hairline/parting/crown
            // reads as strands rather than a solid dark cap. Flyaway wisps
            // carry less exposure (x0.58 at full weight); visible alpha is not
            // reduced by this factor.
            let fly_long = flyaway * ramp((self.style.length - 0.28) / 0.22);
            let lifted = root_exposure_lift(color.w, t, baby);
            // Round-38 dark-crossing-stroke mitigation: seam-rooted strips get
            // an extra exposure lift toward 1.0 over the first 10% of arc
            // (+0.55 at the root; 0.50 -> ~0.84), while the seam root-width
            // boost is retired. The root band is narrower and not dark, so the
            // wide crossing stroke at the front parting is attenuated; physical
            // AO still applies and the stubble layer covers the part.
            let lifted = seam_exposure_lift(lifted, t, seam);
            color.w = (lifted * (1. - 0.42 * flyaway - 0.12 * fly_long)).clamp(0.15, 1.);
            // Round-37 tip polish: settle the last ~28% of the arc toward a
            // darker pigment and lower exposure so subpixel/staggered ends do
            // not read pale/frosted/forked; the staggered trims and width
            // variation remain.
            let tip_blend = 0.55 * ramp((t - 0.72) / 0.28);
            let tip_r = color.x * 0.70 + 0.003;
            let tip_g = color.y * 0.70 + 0.002;
            let tip_b = color.z * 0.70 + 0.002;
            color.x += (tip_r - color.x) * tip_blend;
            color.y += (tip_g - color.y) * tip_blend;
            color.z += (tip_b - color.z) * tip_blend;
            color.w = (color.w * (1. - 0.20 * tip_blend)).clamp(0.15, 1.);
            let tangent = d.try_normalize().unwrap_or(Vec3::Y).to_array();

            // Round-38 flyaway restraint (fly_long above): the longest guides'
            // flyaways get extra radius/visibility reduction. Seam roots are
            // also thinned over the first 9% of arc (0.45x at the root) so the
            // dense seam-root overlap no longer reads as a dark crossing
            // stroke across the front parting; stubble fills the part.
            let seam_fade = if baby {
                0.0
            } else {
                seam * (1.0 - ramp(t / 0.090))
            };
            let radius = self.width(f, target, t)
                * root_width_feather(t, short, baby)
                * tip_width_variation(self.style.i, f.id, t)
                * (1. - 0.58 * flyaway - 0.12 * fly_long)
                * (1. - 0.55 * seam_fade);
            // Round-57: true wisp-class flag — front baby/short fringe guides and
            // flyaway strips get footprint + 1.0 (decoded as wisp=1 in the shader;
            // the shader subtracts it again, so all existing lateral zones stay).
            let wisp_class = baby || short || flyaway > 0.0;
            let footprint = self.footprint(f) + if wisp_class { 1.0 } else { 0.0 };
            out.destination.put(
                out.next,
                SceneRibbonSample {
                    centre: SceneVertex {
                        position: p.to_array(),
                        uv: [-7., t],
                        color: color.to_array(),
                    },
                    tangent,
                    profile: [
                        radius,
                        footprint,
                        (1. - shadow * (1. - fill * (0.70 + 0.18 * facing + 0.12 * depth)))
                            * (1. - 0.30 * flyaway - 0.10 * fly_long),
                    ],
                },
            );
            out.next += 1;
        }
    }

    fn footprint(&self, f: Fibre) -> f32 {
        let Style {
            compact,
            woven,
            crown,
            ..
        } = self.style;
        let (draped, short, styled, pony, baby) = (
            self.style.draped(),
            self.style.short(),
            self.style.styled(),
            self.style.cut == Cut::Pony,
            self.style.baby(self.braid),
        );
        let lining = f.lining;
        if baby {
            if lining { 0.48 } else { 0.68 }
        } else if short {
            if lining { 0.35 } else { 0.52 }
        } else if compact || (styled && pony) || (draped && !baby && lining && crown > 0.3) {
            if (woven || draped || styled) && lining {
                0.65
            } else {
                0.73
            }
        } else {
            1.
        }
    }

    fn width(&self, f: Fibre, target: &Target<'_>, t: f32) -> f32 {
        let Style {
            i,
            woven,
            crown,
            crown_weight,
            seam,
            band,
            cut,
            ..
        } = self.style;
        let Fibre {
            id: fibre,
            lining,
            gauge,
            ..
        } = f;
        let (draped, short, styled, pony, baby) = (
            self.style.draped(),
            self.style.short(),
            self.style.styled(),
            cut == Cut::Pony,
            self.style.baby(self.braid),
        );
        let canonical = cut == Cut::Canonical;
        let Target { detail, width, .. } = *target;
        let random = |stream| hair_generator::hash_stream(i as u32, stream, fibre);
        // A strip covers the projected diameter at every azimuth.
        // Conserve first-order width when sampling fewer followers.
        // Short fringe rods cover the part behind the hairline.
        // Thin their distal wisps, retaining coverage above the forehead.
        let root_width = if short {
            let bridge = if cut == Cut::Waves && !baby {
                crown_weight * 0.43 * (1. - ramp(t / 0.55))
            } else {
                0.
            };
            (1.12 + bridge + 0.62 * crown_weight - 0.69 * ramp((t - 0.50) / 0.40))
                * if canonical {
                    0.06 + 0.94 * ramp(t / 0.106)
                } else {
                    1.
                }
        } else if (woven || (styled && pony)) && lining {
            let bridge = if woven {
                crown * (0.24 + 0.25 * seam) * (1. - ramp(t / 0.048))
            } else {
                0.
            };
            (0.074
                + 0.14 * random(286)
                + 0.31 * seam
                + (0.81 - 0.31 * seam) * ramp(t / 0.035)
                + bridge)
                * (1. + (0.34 + 0.66 * crown) * (1. - ramp(t / 0.136)))
        } else if woven || styled {
            0.008 + 0.992 * ramp(t / 0.064)
        } else {
            0.62 + 0.38 * ramp(t / 0.055) + 0.74 * crown * (1. - ramp(t / 0.17))
        };
        // Round-35 root/parting stubble: additively widen the root-only
        // footprint of strips that emerge at the parting line (seam) and, for
        // gathered styles, around the crown/tie, then cap the total at 1.0
        // (the mid-strand half-width factor) so roots cannot become chunky.
        // Both terms decay to zero within ~6-7% of arc; wraps/baby are excluded.
        let kind = match (baby, band, short, styled || woven) {
            (true, ..) => RootKind::Baby,
            (_, true, ..) => RootKind::Wrap,
            (_, _, true, _) => RootKind::Short,
            (_, _, _, true) => RootKind::Gathered,
            _ => RootKind::Long,
        };
        // Round-37: short-fringe roots cap at 0.86 (others 1.0) after the boost.
        let boost = root_stubble_boost(seam, crown, t, kind);
        let root_width = cap_root_width_for_kind(root_width, boost, short, baby);
        width
            * if baby {
                0.30
            } else if short {
                if lining {
                    1.00 - 0.85 * ramp((t - 0.50) / 0.37)
                } else {
                    0.12 + 0.11 * t
                }
            } else if styled {
                if lining {
                    0.75 - 0.26 * (1. - ramp(t / 0.15))
                } else {
                    0.18
                }
            } else if draped {
                if lining {
                    0.93 - 0.32 * ramp((t - 0.48) / 0.44)
                } else {
                    0.21 + 0.085 * t
                }
            } else if woven {
                if lining {
                    0.73 - 0.34 * (1. - ramp(t / 0.19))
                } else {
                    0.13
                }
            } else {
                1.
            }
            * gauge
            * root_width
            // Round-42: with STRIPS=60 the FOLLOWERS/strips factor drops from
            // 1.25 to 1.0, so each strip is 0.80x the round-41 width. This
            // 1.06 factor makes it 0.848x the old strip (inside the intended
            // 0.84–0.88) and raises total strip width by 6% (60x1.06 vs
            // 48x1.25=60) so the parting/crown coverage does not thin out.
            * STRAND_WIDTH
            * (FOLLOWERS as f32 / detail.strips() as f32)
            * (1. - 0.54 * t)
            * (1. - 0.84 * ((t - 0.88) / 0.12).clamp(0., 1.))
    }
}
struct Stroke<'a> {
    points: &'a [Vec3],
    colors: &'a [glam::Vec4],
}
struct Target<'a> {
    params: &'a HairParameters,
    density: &'a Density,
    detail: RibbonDetail,
    width: f32,
}

impl FemaleHair {
    pub(super) fn fill_batch(
        &self,
        cache: Option<&[OnceLock<Box<[Knot]>>]>,
        batch: RibbonBatch<'_>,
    ) {
        let RibbonBatch {
            curves,
            first,
            destination,
            pose,
            density,
            light,
            rear,
            width,
            scalp_delta,
            scalp,
            braid,
            detail,
        } = batch;

        let mut out = Output {
            destination,
            next: 0,
        };
        let target = Target {
            params: &self.parameters,
            density,
            detail,
            width,
        };
        let mut points = Vec::new();
        let mut colors = Vec::new();
        for (slot, curve) in curves.iter_mut().enumerate() {
            let i = first + slot;
            let rod = self.guide(i);
            let mut centers = std::mem::take(curve);
            let steps = (rod.solved.positions().len() - 1) * 2;
            let woven = centers.len() == steps + 1;

            let style = Style::new(self, i, braid, woven);
            let compact = style.compact;
            if compact && !woven {
                let solved = centers.clone();
                for (j, center) in centers.iter_mut().enumerate() {
                    *center += crossing_lift(&solved, j);
                }
            }

            let frames = MovingGuide::directors(style, &centers, scalp_delta, braid);
            let visibility = MovingGuide::shade(style, &centers, pose, density, light, rear);
            let guide = MovingGuide {
                style,
                centers,
                frames,
                visibility,
                pose,
                scalp,
                braid,
            };
            let row = cache.map(|rows| rows[i].get_or_init(|| style.prepare(self, braid)));
            let span = rod.bind.len();
            for strip in 0..detail.strips() {
                let start = detail.slot(i, strip) * span;
                let source = row.map(|points| &points[start..start + span]);
                let f = Fibre::new(style, detail.follower(i, strip), strip);
                guide.trace(self, f, source, &mut points, &mut colors);
                guide.comb(&self.parameters, f, &mut points);
                guide.finish(&self.parameters, f, &mut points);
                guide.emit(
                    &mut out,
                    f,
                    &Stroke {
                        points: &points,
                        colors: &colors,
                    },
                    &target,
                );
            }
        }
        debug_assert_eq!(
            out.next,
            match out.destination {
                Destination::Pairs(v, ..) => v.len() / 2,
                Destination::Centres(s) => s.len(),
            }
        );
    }
}
