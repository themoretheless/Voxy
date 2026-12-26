//! Rest-frame offsets and pigment for a nested set of ribbon followers.
//! Neither current roots, light, directors nor simulated positions are cached.
use super::*;
use std::sync::OnceLock;

#[derive(Debug, Default)]
pub(in crate::female_hair) struct GroomCache(OnceLock<Vec<OnceLock<Box<[Knot]>>>>);

impl GroomCache {
    pub(super) fn guides(
        &self,
        guides: &[Guide<'_>],
        detail: RibbonDetail,
    ) -> Option<&[OnceLock<Box<[Knot]>>]> {
        // Avoid expanding a distant groom just to build a cache. A later
        // close-up can publish it. Limit memory for unusually long guides.
        if let Some(rows) = self.0.get() {
            return Some(rows);
        }
        let count = guides.iter().map(|g| g.bind.len()).sum::<usize>();
        if detail != RibbonDetail::Full || count > 800_000 / STRIPS {
            return None;
        }
        Some(
            self.0
                .get_or_init(|| (0..guides.len()).map(|_| OnceLock::new()).collect()),
        )
    }

    pub(in crate::female_hair) fn reset(&mut self) {
        self.0.take();
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Knot {
    pub local: Vec3,
    pub comb: Vec3,
    pub rgb: [f32; 3],
    pub exposure_radius: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Cut {
    Waves,
    Canonical,
    Bob,
    Curly,
    Pony,
    Other,
}

#[derive(Clone, Copy)]
pub(super) struct Style<'a> {
    pub rod: Guide<'a>,
    pub cut: Cut,
    pub i: usize,
    pub length: f32,
    pub woven: bool,
    pub compact: bool,
    pub band: bool,
    pub crown: f32,
    pub crown_weight: f32,
    pub lock_phase: f32,
    pub seam: f32,
    wrap: f32,
    families: usize,
}

impl<'a> Style<'a> {
    pub(super) fn new(hair: &'a FemaleHair, i: usize, braid: bool, woven: bool) -> Self {
        let rod = hair.guide(i);
        let families = crate::hair_parameters::clump_count(&hair.parameters);
        let wrap = hair.wrap_color_mul(i);
        let waves = hair.parameters.style == crate::hair_parameters::Hairstyle::SoftWaves
            && hair.parameters.resolved_tie() == crate::hair_parameters::TieStyle::None;
        let canonical = hair.parameters.geometry_is_default();
        let bob = hair.parameters.style == crate::hair_parameters::Hairstyle::Bob
            && hair.parameters.resolved_tie() == crate::hair_parameters::TieStyle::None;
        let draped = waves || canonical || bob;
        let curly = hair.parameters.style == Hairstyle::Curly
            && hair.parameters.resolved_tie() == TieStyle::None;
        let pony = ponytail(&hair.parameters);
        let wrap_guide = hair.wrap_guides.get(i).copied().unwrap_or(false);
        let length = rod
            .bind
            .windows(2)
            .map(|pair| {
                let a = Vec3::from_array(pair[0].map(|v| v as f32));
                a.distance(Vec3::from_array(pair[1].map(|v| v as f32)))
            })
            .sum::<f32>();
        let compact = braid && !hair.wrap_guides.get(i).copied().unwrap_or(false) && length > 0.1;
        let short = draped && length < 0.1;

        let styled = (pony || curly) && !wrap_guide && length > 0.1;
        let bind = rod.bind[0];
        let crown = if draped || compact || styled {
            ramp((bind[1] as f32 - 0.775) / 0.030)
        } else {
            0.
        };
        // Let a subset of high fringe fibres bridge adjacent scalp cells.
        // Use rest height so head motion cannot change their spread.
        let crown_weight = if short {
            ramp((rod.bind[0][1] as f32 - 0.78) / 0.035)
        } else {
            0.
        };
        let lock_phase = std::f32::consts::TAU * hair_generator::hash_stream(i as u32, 62, 0);
        let seam = hair.parameters.parting.line_x().map_or(0., |line| {
            ramp((0.026 - (bind[0] as f32 - line).abs()) / 0.018)
                * ramp((bind[2] as f32 - 0.040) / 0.034)
        });

        let cut = if waves {
            Cut::Waves
        } else if canonical {
            Cut::Canonical
        } else if bob {
            Cut::Bob
        } else if curly {
            Cut::Curly
        } else if pony {
            Cut::Pony
        } else {
            Cut::Other
        };
        Self {
            rod,
            cut,
            i,
            length,
            woven,
            compact,
            band: (braid || pony) && wrap_guide,
            crown,
            crown_weight,
            lock_phase,
            seam,
            wrap,
            families,
        }
    }
    pub fn draped(self) -> bool {
        matches!(self.cut, Cut::Waves | Cut::Canonical | Cut::Bob)
    }
    pub fn short(self) -> bool {
        self.draped() && self.length < 0.1
    }
    pub fn baby(self, braid: bool) -> bool {
        (braid || !matches!(self.cut, Cut::Other | Cut::Canonical)) && self.length < 0.035
    }
    pub fn styled(self) -> bool {
        matches!(self.cut, Cut::Pony | Cut::Curly) && !self.band && self.length > 0.1
    }
    pub fn prepare(self, hair: &FemaleHair, braid: bool) -> Box<[Knot]> {
        let mut points = Vec::with_capacity(self.rod.bind.len() * STRIPS);
        for strip in 0..STRIPS {
            let id = RibbonDetail::Full.follower(self.i, strip);
            let fibre = Fibre::new(self, id, strip);
            for j in 0..self.rod.bind.len() {
                points.push(fibre.knot(self, hair, braid, j));
            }
        }
        points.into_boxed_slice()
    }
}

#[derive(Clone, Copy)]
pub(super) struct Fibre {
    pub id: usize,
    /// Strip/slot index `0..STRIPS` within the guide.
    pub slot: usize,
    pub gauge: f32,
    pub family: f32,
    pub lining: bool,
    pub separation: f32,
    phase: f32,
    tone: f32,
    escape: f32,
    inner: f32,
}
impl Fibre {
    pub fn new(style: Style<'_>, fibre: usize, slot: usize) -> Self {
        let Style {
            i,
            compact,
            woven,
            families,
            lock_phase,
            wrap,
            ..
        } = style;
        let short = style.short();
        let draped = style.draped();
        let random = |stream| hair_generator::hash_stream(i as u32, stream, fibre);
        let phase = random(63) * std::f32::consts::TAU;
        let gauge = 0.69 + 0.55 * random(64);
        let family = hair_generator::hash_stream(i as u32, 75, fibre % families);
        let glint = if short {
            0.89 + 0.21 * family + 0.055 * random(69)
        } else if draped {
            0.73 + 0.42 * family + 0.105 * random(69)
        } else {
            0.87 + 0.26 * random(69) + if woven { 0.36 * (family - 0.5) } else { 0. }
        };
        let lock_tone = 1. + (if draped || compact { 0.30 } else { 0.11 }) * lock_phase.sin();
        // The three interleaved groups retain slightly different
        // pigment along their full length, including the crown.
        let lock_tone = if compact {
            lock_tone * [1.08, 0.91, 1.01][i % 3]
        } else {
            lock_tone
        };
        let separation = random(70) - 0.5;
        let lining = hair_generator::undercoat(i, fibre);
        let escape = random(84).powi(12);
        let inner = ramp((hair_generator::hash_stream(i as u32, 280, 0) - 0.62) / 0.23);

        Self {
            id: fibre,
            slot,
            family,
            phase,
            gauge,
            separation,
            lining,
            escape,
            inner,
            tone: wrap * glint * lock_tone,
        }
    }

    pub fn knot(self, style: Style<'_>, hair: &FemaleHair, braid: bool, j: usize) -> Knot {
        let Style { i, rod, cut, .. } = style;
        let fibre = self.id;
        let short = style.short();
        let compact = style.compact;
        let waves = cut == Cut::Waves;
        let offset = hair.render_offsets[i][j * FOLLOWERS + fibre];
        let t = j as f32 / (rod.solved.positions().len() - 1) as f32;

        let mut local = self.offset(style, j, offset, t);
        local = self.dress(style, local, t);
        if style.baby(braid) {
            // A flyaway sized for a long guide can fold back
            // past the follicle on a 20 mm vellus hair.
            let limit = 0.0015 + 0.0017 * t;
            local = local.lerp(local.clamp_length_max(limit), ramp(t / 0.13));
        }

        let comb = if matches!(cut, Cut::Bob | Cut::Canonical) && short && !style.baby(braid) {
            self.fringe(style, &hair.parameters, t)
        } else {
            Vec3::ZERO
        };
        // A combed displacement over the ear does not make a
        // strand a flyaway. Keep its parent lock's exposure.
        let radius = if short || compact {
            offset.length().min(0.005)
        } else if waves && t < 0.45 {
            offset.length().min(0.0055 + 0.02 * ramp((t - 0.32) / 0.13))
        } else {
            offset.length()
        };

        let rgb = crate::hair_parameters::hair_fibre_color(&hair.parameters, i, fibre, t)
            .map(|v| v * self.tone);
        Knot {
            local,
            comb,
            rgb,
            exposure_radius: radius,
        }
    }

    fn offset(self, style: Style<'_>, j: usize, offset: Vec3, t: f32) -> Vec3 {
        let Style {
            rod,
            i,
            compact,
            woven,
            crown_weight,
            lock_phase,
            ..
        } = style;
        let Self {
            id: fibre,
            lining,
            phase,
            family,
            separation,
            escape,
            ..
        } = self;
        let short = style.short();
        let bind = rod.bind[0];
        let random = |stream| hair_generator::hash_stream(i as u32, stream, fibre);
        // Compact loose fibres into each braided lock after gathering.
        // Leave roots, short wisps, wraps and the central guides alone.
        let mut local = offset;
        if short && crown_weight > 0. && lining {
            // Stagger the underlayer across the crown before the
            // fringe separates. No change to the follicle itself.
            let bridge = ramp(t / 0.14) * (1. - ramp((t - 0.29) / 0.43));
            local.x += (random(85) - 0.5) * 0.002 * bridge * crown_weight;
        }
        if style.band {
            // Keep the coil around the junction narrow and distinct.
            local *= 1. - 0.82 * ramp((t - 0.26) / 0.24);
        }
        if compact {
            let u = ((t - 0.22) / 0.24).clamp(0., 1.);
            let below_tie = ramp((0.75 - rod.bind[j][1] as f32) / 0.05);
            let scale = 1. - 0.41 * below_tie.max(ramp(u) * ramp((t - 0.38) / 0.19));
            local.x *= scale;
            local.y *= scale;
            if woven {
                let held = ramp((0.722 - rod.bind[j][1] as f32) / 0.052);
                // Fine loose fibres do not all follow the same bend at a crossover.
                let f = phase + 21. * t;
                let stray = Vec3::new(f.sin(), f.cos(), 0.) * (0.00045 + 0.0043 * escape);
                local = local.lerp((local * 0.51).clamp_length_max(0.0024) + stray, held);
            }
        }

        if style.cut == Cut::Waves && !short {
            local = self.wave(style, j, local, t);
        }
        if compact {
            let crown =
                ramp(t / 0.068) * (1. - ramp((t - 0.16) / 0.22)) * if lining { 0.53 } else { 1. };
            let bend = lock_phase + 26. * t;
            local += Vec3::new(bend.sin(), bend.cos(), 0.) * ((0.0022 + 0.0018 * family) * crown);
        }
        if short {
            // Separate the fringe into arcs anchored to the rod.
            let release = ramp((t - 0.32) / 0.68);
            let sweep = if lining {
                lock_phase.sin() * 0.0035
            } else {
                0.0042 * (187. * bind[0] as f32 + 11. * bind[2] as f32).sin()
            } + separation * 0.0007;
            let arc = (t * std::f32::consts::PI).sin();
            local.x += arc * (family - 0.5) * if lining { 0.0022 } else { 0.0019 };
            // Gather the ends into smaller locks while keeping
            // broad coverage at the roots of the fringe.
            let gather = 1. - 0.39 * ramp((t - 0.44) / 0.47);
            local.x *= gather;
            local.y *= gather;
            local.x += (sweep + 0.004 * (family - 0.5)) * release;
            local.y += 0.00042 * release * (phase + 2. * t).cos();
        }
        if crown_weight > 0. {
            let fan = (std::f32::consts::PI * t).sin();
            let width = crown_weight * (0.00063 + 0.0011 * fan) * (1. - ramp((t - 0.56) / 0.44));
            local += Vec3::new(phase.cos(), phase.sin(), 0.)
                * (width * (0.42 * random(68) + 0.58 * family));
        }

        local
    }
    fn wave(self, style: Style<'_>, j: usize, mut local: Vec3, t: f32) -> Vec3 {
        let Style {
            rod, i, lock_phase, ..
        } = style;
        let Self {
            id: fibre,
            phase,
            family,
            inner,
            ..
        } = self;
        let bind = rod.bind[0];
        let random = |stream| hair_generator::hash_stream(i as u32, stream, fibre);
        // Separate the body of the wave into broad locks and
        // finer sublocks; keep the feathered tips independent.
        let body = ramp((t - 0.14) / 0.20) * (1. - 0.49 * ramp((t - 0.86) / 0.14));
        // Preserve the fitted fan over the ear. Compressing the
        // full offset here collapses the bridge between drapes.
        let rest = rod.bind[j];
        let temple = ramp((rest[1] as f32 - 0.55) / 0.12)
            * ramp((0.11 - (rest[2] as f32 - 0.03).abs()) / 0.06)
            * ramp((rest[0].abs() as f32 - 0.03) / 0.04);
        let body = body * (1. - 0.88 * temple);
        let shoulder = shoulder_turn(Vec3::from_array(rest.map(|x| x as f32)));
        let sub = std::f32::consts::TAU * family + t * (8. + 6. * family);
        local.x *= 1. - 0.87 * body;
        local.y *= 1. - 0.87 * body;
        local += Vec3::new(sub.cos(), sub.sin(), 0.) * (body * 0.0020);
        let bend = phase + t * (16. + 13. * random(66));
        let fan = ramp((t - 0.63) / 0.37);
        // Avoid shortening a curved lock twice. Tube offsets
        // use tangent trim. Ribbon tips travel along the curve.
        local.z *= 1. - 0.94 * ramp((t - 0.69) / 0.22);
        let turn = 38. * bind[0] as f32
            + 23. * bind[2] as f32
            + 0.85 * lock_phase.sin()
            + t * (14. + 4. * random(67))
            + 0.49 * (family - 0.5);
        let separation = if bind[2] >= 0.030 { 0.012 } else { 0.003 };
        local += ramp(t / 0.16)
            * (1. - 0.89 * shoulder)
            * (Vec3::new(turn.cos(), turn.sin(), 0.)
                * (0.0025 + (separation + 0.004 * inner) * body)
                + Vec3::new(bend.sin(), bend.cos(), 0.) * (0.00045 + 0.00045 * fan)
                + Vec3::new(phase.sin(), phase.cos(), 0.) * (0.00098 * fan));
        local = local.lerp(local.clamp_length_max(0.004), 0.82 * shoulder);
        let rest = Vec3::from_array(rod.bind[j].map(|x| x as f32));
        let lift = shoulder_turn(rest);
        let separation = 0.0017 + 0.0028 * family;
        let bend = phase + 4.3 * t;
        local += Vec3::new(bend.cos(), bend.sin(), 0.) * (separation * lift);

        local
    }
    fn dress(self, style: Style<'_>, mut local: Vec3, t: f32) -> Vec3 {
        let Self {
            phase,
            lining,
            family,
            ..
        } = self;
        let lock_phase = style.lock_phase;
        let pony = style.cut == Cut::Pony;
        let canonical = style.cut == Cut::Canonical;
        let bob = style.cut == Cut::Bob;
        let short = style.short();
        let styled = style.styled();
        if styled {
            let body = ramp(t / 0.25);
            let tip = ramp((t - 0.54) / 0.42);
            let f = lock_phase + 5.3 * family + 6. * t;
            let fiber = Vec3::new(phase.cos(), phase.sin(), 0.);
            let lock = Vec3::new(f.cos(), f.sin(), 0.);
            let wander = if pony {
                0.006 * tip + 0.0015
            } else {
                0.002 + 0.002 * body
            };
            let radius = if lining { 0.008 } else { 0.004 };
            local = if pony {
                let body = local.clamp_length_max(radius) * (0.91 - 0.25 * tip);
                local.lerp(body, ramp((t - 0.063) / 0.146))
            } else {
                local * 0.12 + local.clamp_length_max(radius) * (0.53 - 0.15 * tip)
            };
            local += (lock * wander + fiber * (0.0008 + 0.0019 * tip)) * ramp(t / 0.11);
            local.z *= 1. - 0.76 * tip;
        }
        if (canonical || bob) && !short {
            let end = ramp((t - 0.46) / 0.54);
            let f = 5.9 * family + 0.31 * phase + 3.8 * t + 1.9 * t * family;
            let rephase = Vec3::new(f.cos(), f.sin(), 0.);
            let fan = ramp(t / 0.15);
            local *= 1. - 0.34 * fan;
            let radius = if lining { 0.0094 } else { 0.0043 };
            let radius = if bob { radius * 0.72 } else { radius };
            local += rephase * (radius * (0.29 + 0.71 * family) * fan);
            local += Vec3::new(phase.cos(), phase.sin(), 0.) * (0.0027 * end);
        }

        local
    }
    fn fringe(self, style: Style<'_>, parameters: &HairParameters, t: f32) -> Vec3 {
        let Self {
            id: fibre,
            lining,
            family,
            ..
        } = self;
        let i = style.i;
        let canonical = style.cut == Cut::Canonical;
        let bind = style.rod.bind[0];
        let random = |stream| hair_generator::hash_stream(i as u32, stream, fibre);
        let origin = Vec3::from_array(bind.map(|x| x as f32));
        let radial = (origin - Vec3::new(0., 0.72, 0.05)).normalize_or_zero();
        let line = parameters.parting.line_x().unwrap_or(0.);
        let x0 = origin.x - line;
        let side = (x0 + 0.0025 * (origin.z * 71.).sin()).signum();
        let part = if canonical {
            0.12
        } else {
            ramp((0.030 - x0.abs()) / 0.022) * ramp((origin.y - 0.754) / 0.029)
        };
        let u = random(312) - 0.5;
        let v = random(313) - 0.5;
        let taper = 1. - ramp((t - 0.22) / 0.71);
        let lower = 1. - ramp(t / 0.66);
        let across = if lining { 0.020 } else { 0.009 };
        let skew = if lining { 0.014 } else { 0.0052 };
        let x = across * u - side * skew * part * (0.34 + 1.2 * family);
        let seed = Vec3::new(
            x,
            ((if canonical { 0.026 } else { 0.021 }) * v + 0.003 * u) * (1. - 0.32 * part),
            0.021 * v,
        );
        let tangent = seed - radial * seed.dot(radial);
        let height = if lining {
            -0.0036 + 0.0018 * v
        } else {
            0.0032 + 0.0019 * v + 0.0031 * (family - 0.5)
        };
        let depth = 0.0015 * lower + height * ramp(t / 0.4);
        let shift = Vec3::new(0., -0.0017 * family, 0.0019 * family);
        tangent * (0.35 + 0.65 * taper) + shift + radial * depth
    }
}
