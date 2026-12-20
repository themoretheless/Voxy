//! Camera-facing cubic fibres. The physical rods and resident scatter ABI stay intact.
use super::*;
use crate::hair_parameters::{Hairstyle, TieStyle};
use voxy_render::{SceneError, SceneMesh, SceneRibbonSample};

#[path = "hair_ribbon_lod.rs"]
mod lod;
pub(crate) use lod::{RibbonBounds, RibbonDetail, ribbon_bounds};

const STRIPS: usize = 48;

#[path = "hair_ribbons/curves.rs"]
mod curves;
#[path = "hair_ribbons/density.rs"]
mod density;
#[path = "hair_ribbons/emit.rs"]
mod emit;
#[path = "hair_ribbons/follower.rs"]
mod follower;
#[path = "hair_ribbons/locks.rs"]
mod locks;
#[path = "hair_ribbons/plait.rs"]
mod plait;

use curves::*;
pub(crate) use density::Density;
pub(super) use follower::GroomCache;
use locks::*;
use plait::*;
// Submit the body of the locks before the tapered ends. A translucent
// tip still writes depth. If drawn first it can occlude the dense coat
// behind it and leave the skin visible through the entire bundle.
// Fixed stations give a view-independent order that cannot pop on turns.
fn ribbon_indices(
    rods: &[Guide<'_>],
    layers: usize,
    detail: RibbonDetail,
    resident: RibbonDetail,
) -> Vec<u32> {
    debug_assert!(detail >= resident);
    let stride = detail.stride() / resident.stride();
    let strips = detail.strips();
    let count: usize = rods.iter().map(|rod| detail.span(rod) * strips).sum();
    let mut indices = Vec::with_capacity((count - 2 * strips * rods.len()) * 3);
    let divisions = (layers / 2).max(1);
    // Preserve guide order within each pass. Classify the strips once, not
    // once per layer on every tick of the simulation.
    let mut groups = [Vec::new(), Vec::new()];
    let mut base = 0;
    for (i, rod) in rods.iter().enumerate() {
        let span = resident.span(rod);
        let steps = detail.span(rod) / 2 - 1;
        for strip in 0..strips {
            let outer = layers > 1 && !hair_generator::undercoat(i, detail.follower(i, strip));
            let index = detail.slot(i, strip) / (STRIPS / resident.strips());
            groups[usize::from(outer)].push((base + index * span, steps));
        }
        base += span * resident.strips();
    }
    for pass in 0..layers {
        let layer = pass / 2;
        for &(base, steps) in &groups[pass % 2] {
            for k in (steps * layer / divisions)..(steps * (layer + 1) / divisions) {
                let a = (base + k * 2 * stride) as u32;
                let b = a + (2 * stride) as u32;
                indices.extend_from_slice(&[a, a + 1, b, b, a + 1, b + 1]);
            }
        }
    }
    indices
}

#[derive(Clone, Copy)]
struct Guide<'a> {
    solved: &'a HairRod,
    bind: &'a [[f64; 3]],
}

impl FemaleHair {
    fn guide(&self, i: usize) -> Guide<'_> {
        let solved = &self.system.rods()[i];
        let bind = self
            .groom_bind
            .as_ref()
            .map_or_else(|| solved.rest_positions(), |gait| &gait.curves[i]);
        Guide { solved, bind }
    }
}

/// Every consumer gets the same ordered stations. A complete mesh is
/// needed only when creating topology, capturing or using the CPU fallback.
enum Destination<'a> {
    Pairs(
        &'a mut [SceneVertex],
        &'a mut [[f32; 3]],
        &'a mut [[f32; 3]],
    ),
    Centres(&'a mut [SceneRibbonSample]),
}

impl Destination<'_> {
    fn take(&mut self, pairs: usize) -> Self {
        match self {
            Self::Pairs(v, n, c) => Self::Pairs(
                v.split_off_mut(..pairs * 2).expect("batch fits stream"),
                n.split_off_mut(..pairs * 2).expect("batch fits stream"),
                c.split_off_mut(..pairs * 2).expect("batch fits stream"),
            ),
            Self::Centres(s) => Self::Centres(s.split_off_mut(..pairs).expect("batch fits stream")),
        }
    }

    fn centre(&self, i: usize) -> Vec3 {
        Vec3::from_array(match self {
            Self::Pairs(v, ..) => v[2 * i].position,
            Self::Centres(s) => s[i].centre.position,
        })
    }

    fn put(&mut self, i: usize, s: SceneRibbonSample) {
        match self {
            Self::Centres(samples) => samples[i] = s,
            Self::Pairs(v, n, c) => {
                let [radius, footprint, scatter] = s.profile;
                v[2 * i] = s.centre;
                v[2 * i + 1] = s.centre;
                n[2 * i] = s.tangent;
                n[2 * i + 1] = s.tangent;
                c[2 * i] = [-radius, -footprint, scatter];
                c[2 * i + 1] = s.profile;
            }
        }
    }
}

struct RibbonBatch<'a> {
    curves: &'a mut [Vec<Vec3>],
    first: usize,
    destination: Destination<'a>,
    pose: Mat4,
    density: &'a Density,
    light: Vec3,
    rear: Vec3,
    width: f32,
    scalp_delta: Quat,
    scalp: Quat,
    braid: bool,
    detail: RibbonDetail,
}

impl FemaleHair {
    fn layers(&self) -> usize {
        match self.parameters.style {
            Hairstyle::Braid => 12,
            Hairstyle::SoftWaves => 40,
            Hairstyle::Curly | Hairstyle::Bob => 20,
            _ if ponytail(&self.parameters) || self.parameters.geometry_is_default() => 20,
            _ => 1,
        }
    }

    pub(crate) fn ribbon_partition(
        &self,
        detail: RibbonDetail,
        resident: RibbonDetail,
    ) -> Vec<u32> {
        let guides: Vec<_> = (0..self.system.rods().len())
            .map(|i| self.guide(i))
            .collect();
        ribbon_indices(&guides, self.layers(), detail, resident)
    }

    pub(crate) fn ribbons(&self, pose: Mat4) -> Result<SceneMesh, SceneError> {
        self.ribbon_frame(pose, RibbonDetail::Full)
            .map(|(mesh, _)| mesh)
    }

    pub(crate) fn ribbon_frame(
        &self,
        pose: Mat4,
        detail: RibbonDetail,
    ) -> Result<(SceneMesh, Density), SceneError> {
        let guides: Vec<_> = (0..self.system.rods().len())
            .map(|i| self.guide(i))
            .collect();
        let rods = guides.as_slice();
        let count: usize = rods.iter().map(|r| detail.span(r) * detail.strips()).sum();
        // Give each job disjoint output slices in guide order. Neither
        // the index order nor the seeds depend on scheduling.
        let mut vertices = vec![
            SceneVertex {
                position: [0.; 3],
                uv: [0.; 2],
                color: [0.; 4]
            };
            count
        ];
        let mut normals = vec![[0.; 3]; count];
        let mut coords = vec![[0.; 3]; count];
        let layers = self.layers();
        let (indices, density) = std::thread::scope(|scope| {
            let job = scope.spawn(move || ribbon_indices(rods, layers, detail, detail));
            let density = self.solve_samples(
                rods,
                pose,
                detail,
                Destination::Pairs(&mut vertices, &mut normals, &mut coords),
            );
            (job.join().unwrap(), density)
        });
        let mesh = SceneMesh::new(vertices, indices)?
            .with_normals(normals)?
            .with_material_coordinates(coords)?;
        Ok((mesh, density))
    }

    pub(crate) fn ribbon_centres(
        &self,
        detail: RibbonDetail,
        samples: &mut Vec<SceneRibbonSample>,
    ) -> Density {
        let guides: Vec<_> = (0..self.system.rods().len())
            .map(|i| self.guide(i))
            .collect();
        let count = guides
            .iter()
            .map(|r| detail.span(r) * detail.strips() / 2)
            .sum();
        samples.resize(
            count,
            SceneRibbonSample {
                centre: SceneVertex {
                    position: [0.; 3],
                    uv: [0.; 2],
                    color: [0.; 4],
                },
                tangent: [0.; 3],
                profile: [0.; 3],
            },
        );
        self.solve_samples(
            &guides,
            Mat4::IDENTITY,
            detail,
            Destination::Centres(samples),
        )
    }

    fn solve_samples(
        &self,
        rods: &[Guide<'_>],
        pose: Mat4,
        detail: RibbonDetail,
        mut destination: Destination<'_>,
    ) -> Density {
        let braid = self.parameters.resolved_tie() == crate::hair_parameters::TieStyle::Braid;

        let mut curves = self.render_curves(rods, braid);
        // A rebased rod already carries the initial gait rotation, so
        // recover the change from its actual rest roots for its directors.
        let scalp = scalp_frame(rods);
        let scalp_delta = fit_rotation(rods.iter().map(|rod| {
            (
                Vec3::from_array(rod.solved.rest_positions()[0].map(|x| x as f32)),
                Vec3::from_array(rod.solved.positions()[0].map(|x| x as f32)),
            )
        }));
        let mut density = Density::new(&curves);
        let light = pose
            .inverse()
            .transform_vector3(Vec3::new(-0.4, 0.7, 0.6))
            .normalize();
        let width = render_fibre_radius(&self.parameters);
        let rear = pose
            .inverse()
            .transform_vector3(Vec3::new(0.3495, 0.5493, -0.7590));
        let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(6));
        let chunk = rods.len().div_ceil(workers).max(1);
        std::thread::scope(|scope| {
            let mut target = match &mut destination {
                Destination::Pairs(v, n, c) => Destination::Pairs(v, n, c),
                Destination::Centres(s) => Destination::Centres(s),
            };
            let density = &density;

            let cache = self.groom_cache.guides(rods, detail);
            for (batch, curves) in curves.chunks_mut(chunk).enumerate() {
                let size = rods[batch * chunk..batch * chunk + curves.len()]
                    .iter()
                    .map(|c| detail.span(c) * detail.strips())
                    .sum::<usize>();
                let destination = target.take(size / 2);
                scope.spawn(move || {
                    self.fill_batch(
                        cache,
                        RibbonBatch {
                            curves,
                            first: batch * chunk,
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
                        },
                    );
                });
            }
        });
        density.include_roots(rods, &destination, pose, detail);
        density
    }

    fn render_curves(&self, rods: &[Guide<'_>], braid: bool) -> Vec<Vec<Vec3>> {
        let mut curves: Vec<Vec<Vec3>> = rods
            .iter()
            .map(|rod| {
                rod.solved
                    .positions()
                    .iter()
                    .map(|p| Vec3::from_array(p.map(|v| v as f32)))
                    .collect()
            })
            .collect();
        if braid {
            let tie = (self.parameters.style == crate::hair_parameters::Hairstyle::Braid)
                .then(|| hair_generator::tie_origin(&self.parameters));
            bind_gathered(rods, &mut curves, tie, None);
            if let Some(tie) = tie {
                let scalp = scalp_frame(rods);
                for (i, (rod, centers)) in rods.iter().zip(&mut curves).enumerate() {
                    if self.wrap_guides.get(i).copied().unwrap_or(false) {
                        // The decorative wrap was authored around the physical
                        // centreline. Fit it to the gathered render section.
                        let root = centers[0];
                        let first = Vec3::from_array(rod.bind[0].map(|v| v as f32));
                        for (point, rest) in centers.iter_mut().zip(rod.bind) {
                            let target =
                                root + scalp * (Vec3::from_array(rest.map(|v| v as f32)) - first);
                            *point = target + (*point - target).clamp_length_max(0.0016);
                            let join = ramp((tie.y + 0.008 - rest[1] as f32) / 0.023);
                            let r = rest[2] as f32 - tie.z + 0.004;
                            let shift = Vec3::new(-0.14 * rest[0] as f32, 0., -0.0094 - 0.47 * r);
                            *point += scalp * (join * shift);
                        }
                        continue;
                    }
                    if rod.solved.rest_lengths().iter().sum::<f64>() < 0.1 {
                        continue;
                    }
                    *centers = woven_curve(rod, centers, scalp, tie, &self.parameters, i);
                }
            }
        }
        if self.parameters.style == crate::hair_parameters::Hairstyle::SoftWaves
            && self.parameters.resolved_tie() == crate::hair_parameters::TieStyle::None
        {
            shape_waves(rods, &mut curves, &self.parameters);
        }
        if self.parameters.geometry_is_default()
            || (self.parameters.style == crate::hair_parameters::Hairstyle::Bob
                && self.parameters.resolved_tie() == crate::hair_parameters::TieStyle::None)
        {
            sweep_layers(rods, &mut curves, &self.parameters);
        }
        if ponytail(&self.parameters) {
            bind_gathered(
                rods,
                &mut curves,
                Some(hair_generator::tie_origin(&self.parameters)),
                Some(self.parameters.tie_hold),
            );
        }
        if ponytail(&self.parameters)
            || (self.parameters.style == Hairstyle::Curly
                && self.parameters.resolved_tie() == TieStyle::None)
        {
            arrange_locks(rods, &mut curves, &self.parameters, &self.wrap_guides);
        }

        curves
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gather_rotation_tracks_rigid_scalp_and_ignores_translation() {
        let q = Quat::from_rotation_y(0.42) * Quat::from_rotation_x(-0.17);
        let points = [Vec3::X, Vec3::Y, Vec3::Z, -Vec3::X, Vec3::ZERO];
        let frame = fit_rotation(points.into_iter().map(|v| {
            let p = v * 0.09 + Vec3::Y * 0.76;
            (p, q * p + Vec3::new(0.4, 0.55, -0.23))
        }));
        assert!((frame.dot(q).abs() - 1.).abs() < 1e-5);
        assert_eq!(
            fit_rotation([(Vec3::ZERO, Vec3::Y)].into_iter()),
            Quat::IDENTITY
        );
    }

    #[test]
    fn crossings_are_bounded_and_do_not_pull_the_roots() {
        let mut p: Vec<_> = (0..=20).map(|i| Vec3::Y * (i as f32 * 0.025)).collect();
        assert_eq!(crossing_lift(&p, 0), Vec3::ZERO);
        assert_eq!(crossing_lift(&p, 20), Vec3::ZERO);
        assert_eq!(crossing_lift(&p, 10), Vec3::ZERO);
        p[10].z = 0.020;
        let lift = crossing_lift(&p, 10);
        assert!(lift.z > 0. && lift.length() <= 0.002801);
        assert!(lift.y.abs() < 1e-6);
    }

    #[test]
    fn feather_preserves_roots_and_never_reverses_the_tip() {
        let mut line: Vec<_> = (0..=20).map(|i| Vec3::Y * i as f32).collect();
        feather(&mut line, 0.22);
        assert_eq!(line[0], Vec3::ZERO);
        assert_eq!(line[10], Vec3::Y * 10.);
        assert!(line.windows(2).all(|p| p[0].y < p[1].y));
        assert!((line[20].y - 15.6).abs() < 1e-5);
    }

    #[test]
    fn root_feathering_is_monotone_and_bounded() {
        for (short, baby) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut prev = 0.0f32;
            for step in 0..=20 {
                let t = step as f32 / 20.0;
                let width = root_width_feather(t, short, baby);
                assert!(width.is_finite());
                assert!((0.0..=1.0).contains(&width), "width {width}");
                assert!(width >= prev - 1e-6, "width not monotone at t={t}");
                prev = width;
            }
            assert!((root_width_feather(1.0, short, baby) - 1.0).abs() < 1e-6);
            let root_width = root_width_feather(0.0, short, baby);
            if baby {
                assert!(root_width > 0.7);
            } else {
                assert!(root_width <= 0.4, "root width {root_width} too blunt");
            }
        }
        // Exposure lift: color.a is exposure (higher = brighter), so the root
        // must be *brighter* than the baked AO, never darker. Regular ribbons
        // get a 30% lift at t=0, baby wisps only 10%; both decay monotonically
        // back to the unmodified exposure and are exact at t=1.
        let base = 0.50f32;
        let regular_lift = root_exposure_lift(base, 0.0, false);
        let baby_lift = root_exposure_lift(base, 0.0, true);
        assert!(
            regular_lift > base + 0.10,
            "root exposure not lifted: {base} -> {regular_lift}"
        );
        assert!(
            baby_lift > base && baby_lift < regular_lift,
            "baby lift must be positive but smaller: {baby_lift} vs {regular_lift}"
        );
        assert!((regular_lift - 0.65).abs() < 1e-5);
        for baby in [false, true] {
            let mut prev = root_exposure_lift(base, 0.0, baby);
            for step in 1..=20 {
                let t = step as f32 / 20.0;
                let lifted = root_exposure_lift(base, t, baby);
                assert!(lifted.is_finite() && (0.15..=1.0).contains(&lifted));
                assert!(lifted <= prev + 1e-6, "lift not decaying at t={t}");
                assert!(lifted >= base - 1e-6, "lift dropped below base at t={t}");
                prev = lifted;
            }
            assert!(
                (root_exposure_lift(base, 1.0, baby) - base).abs() < 1e-6,
                "t=1 must be unchanged"
            );
            // Clamp bounds: a dark 0.15 root is lifted toward 1.0 (0.405 regular,
            // 0.235 baby), full exposure stays exactly 1.0, and out-of-range
            // input is clamped to at least 0.15.
            let low = root_exposure_lift(0.15, 0.0, baby);
            assert!(low > 0.15 && low <= 1.0, "low-exposure lift {low}");
            assert!((root_exposure_lift(1.0, 0.0, baby) - 1.0).abs() < 1e-6);
            assert!(root_exposure_lift(0.0, 0.0, baby) >= 0.15);
            assert!(root_exposure_lift(-1.0, 0.0, baby) >= 0.15);
        }
        // At/after the fade window the exposure is exact and untouched.
        for t in [0.075f32, 0.10, 0.5, 1.0] {
            assert_eq!(root_exposure_lift(0.42, t, false), 0.42);
        }
        for t in [0.035f32, 0.10, 1.0] {
            assert_eq!(root_exposure_lift(0.42, t, true), 0.42);
        }
    }

    #[test]
    fn subfilament_breakup_and_rootlet_stipple_are_bounded_and_deterministic() {
        assert_eq!(subfilament_count(0.0), 3);
        assert_eq!(subfilament_count(1.0), 2);
        assert_eq!(subfilament_count(-1.0), 4);
        for fringe in [0.0f32, 0.55, -1.0] {
            let count = subfilament_count(fringe);
            assert!((2..=4).contains(&count));
            // Rootlet envelope: 1 at the follicle, exact 0 from the end of the
            // window onward, monotone decay in between.
            assert!((rootlet_envelope(0.0) - 1.0).abs() < 1e-6);
            assert_eq!(rootlet_envelope(SUBFILAMENT_ROOT_END), 0.0);
            assert_eq!(rootlet_envelope(0.2), 0.0);
            let mut prev = 1.0f32;
            for step in 1..=20 {
                let t = step as f32 * 0.01;
                let e = rootlet_envelope(t);
                assert!((0.0..=1.0).contains(&e));
                assert!(e <= prev + 1e-6, "rootlet envelope not monotone at {t}");
                prev = e;
            }
            // Lobe/gap mask: finite, bounded, deterministic, has lobes and gaps.
            for seed in [0.0f32, 0.17, 0.5, 0.93, 1.0] {
                for rootlet in [0.0f32, 1.0] {
                    let mut min = 1.0f32;
                    let mut max = 0.0f32;
                    for i in 0..=200 {
                        let lat = -1.0 + 2.0 * i as f32 / 200.0;
                        let (mask, k, f) = subfilament_mask(lat, seed, count, rootlet);
                        assert!(mask.is_finite() && (0.0..=1.0).contains(&mask), "{mask}");
                        assert!(k.is_finite() && k >= 0.0 && k < count as f32);
                        assert!((0.0..=1.0).contains(&f));
                        assert_eq!(mask, subfilament_mask(lat, seed, count, rootlet).0);
                        min = min.min(mask);
                        max = max.max(mask);
                    }
                    assert!(
                        max > 0.7,
                        "no lobe: seed {seed} rootlet {rootlet} max {max}"
                    );
                    assert!(
                        min < 0.30,
                        "no gap: seed {seed} rootlet {rootlet} min {min}"
                    );
                    if rootlet > 0.9 {
                        assert!(min < 0.08, "root gaps not deep enough: {min}");
                    }
                }
            }
            // Rootlets are thinner on average than mid-strand sub-fibres.
            let average = |rootlet: f32| {
                (0..=200)
                    .map(|i| {
                        let lat = -1.0 + 2.0 * i as f32 / 200.0;
                        subfilament_mask(lat, 0.37, count, rootlet).0
                    })
                    .sum::<f32>()
                    / 201.0
            };
            assert!(
                average(1.0) < average(0.0) * 0.92,
                "rootlets not narrower: {} vs {}",
                average(1.0),
                average(0.0)
            );
            // Follicle stipple: bounded, deterministic, zero outside the root
            // window, and present at the root in the gaps.
            let mut stipple_max = 0.0f32;
            for i in 0..=40 {
                let lat = -1.0 + 2.0 * i as f32 / 40.0;
                let s = rootlet_stipple(lat, 0.37, 0.0, 0.10);
                assert!(s.is_finite() && (0.0..=1.0).contains(&s));
                assert_eq!(s, rootlet_stipple(lat, 0.37, 0.0, 0.10));
                stipple_max = stipple_max.max(s);
                assert_eq!(rootlet_stipple(lat, 0.37, 0.2, 0.10), 0.0);
            }
            assert!(stipple_max > 0.2, "root stipple absent: {stipple_max}");
        }
        // Rest-derived seed: finite, bounded, deterministic (no time input).
        let rgb = [0.21, 0.12, 0.07];
        let seed = subfilament_seed(rgb);
        assert!(seed.is_finite() && (0.0..=1.0).contains(&seed));
        assert_eq!(seed, subfilament_seed(rgb));
        assert_ne!(seed, subfilament_seed([0.9, 0.8, 0.7]));
        // Per-filament exposure: bounded; rootlets are up to ~18% darker,
        // never undoing the root exposure lift.
        for fh in [0.0f32, 0.5, 1.0] {
            let mid = subfilament_exposure(fh, 0.0);
            let root = subfilament_exposure(fh, 1.0);
            assert!((0.84..=1.10).contains(&mid), "mid exposure {mid}");
            assert!(root < mid && root >= 0.68, "root exposure {root}");
        }
    }

    #[test]
    fn root_stubble_boost_is_root_only_and_handles_wraps_and_baby() {
        // Raw boosts are ADDITIVE (not multipliers): +2.20 seam for long strips,
        // +1.10 crown for gathered styles, +0.30 seam for short fringe; they
        // decay to zero by 7%/6% of arc and are capped by `capped_root_width`.
        let seam = root_stubble_boost(1.0, 0.0, 0.0, RootKind::Long);
        assert!(
            (seam - 2.20).abs() < 1e-5,
            "seam boost not additive 2.20: {seam}"
        );
        assert_eq!(root_stubble_boost(1.0, 0.0, 0.070, RootKind::Long), 0.0);
        assert_eq!(root_stubble_boost(1.0, 0.0, 0.5, RootKind::Long), 0.0);
        let crown = root_stubble_boost(0.0, 1.0, 0.0, RootKind::Gathered);
        assert!(
            (crown - 1.10).abs() < 1e-5,
            "crown boost not additive 1.10: {crown}"
        );
        assert_eq!(root_stubble_boost(0.0, 1.0, 0.060, RootKind::Gathered), 0.0);
        // Wraps and baby wisps are excluded; non-gathered long strips get no
        // crown term; short fringe only gets the smaller seam term.
        assert_eq!(root_stubble_boost(1.0, 1.0, 0.0, RootKind::Wrap), 0.0);
        assert_eq!(root_stubble_boost(1.0, 1.0, 0.0, RootKind::Baby), 0.0);
        let long_crown = root_stubble_boost(0.0, 1.0, 0.0, RootKind::Long);
        assert_eq!(long_crown, 0.0);
        let fringe = root_stubble_boost(1.0, 0.0, 0.0, RootKind::Short);
        assert!(
            (fringe - 0.30).abs() < 1e-5,
            "fringe boost not additive 0.30: {fringe}"
        );
        assert!(root_stubble_boost(0.5, 0.5, 0.0, RootKind::Gathered).is_finite());
    }

    #[test]
    fn subfilament_seed_is_rest_only_and_matches_wgsl_exactly() {
        // Exact WGSL formula: fract(sin(dot(rgb*K + C, K2))*43758.5453) with
        // K=(127.1,311.7,74.7), C=(0.0,3.73,7.17), K2=(12.9898,78.233,37.719)
        // and WGSL fract = x - floor(x). There is no visibility/time argument.
        for rgb in [
            [0.0f32, 0.0, 0.0],
            [0.21, 0.12, 0.07],
            [0.35, 0.20, 0.11],
            [0.9, 0.8, 0.7],
            [0.02, 0.015, 0.01],
        ] {
            let d = (rgb[0] * 127.1 + 0.0) * 12.9898
                + (rgb[1] * 311.7 + 3.73) * 78.233
                + (rgb[2] * 74.7 + 7.17) * 37.719;
            let raw = d.sin() * 43758.5453;
            let expected = raw - raw.floor();
            let got = subfilament_seed(rgb);
            assert_eq!(
                got, expected,
                "seed mirror differs from WGSL formula for {rgb:?}"
            );
            assert!(got.is_finite() && (0.0..=1.0).contains(&got));
            assert_eq!(got, subfilament_seed(rgb), "seed not deterministic");
        }
        // WGSL fract semantics for negative inputs (Rust f32::fract would give -0.25).
        assert!((wgsl_fract(-0.25) - 0.75).abs() < 1e-6);
        assert!((wgsl_fract(1.25) - 0.25).abs() < 1e-6);
        assert_eq!(wgsl_fract(0.0), 0.0);
        // Different rest pigment gives a different seed (the only seed input).
        assert_ne!(
            subfilament_seed([0.21, 0.12, 0.07]),
            subfilament_seed([0.9, 0.8, 0.7])
        );
    }

    #[test]
    fn subfilament_mask_and_stipple_mirrors_match_wgsl_fract_semantics() {
        // Recompute the WGSL lane/gap and stipple expressions in the test with
        // floor-based fract; the CPU mirrors must match exactly.
        for &(lat, seed, count, rootlet, t, sub_mask) in &[
            (-0.93f32, 0.17f32, 3usize, 0.0f32, 0.30f32, 0.41f32),
            (-0.40, 0.50, 4, 1.0, 0.02, 0.10),
            (0.0, 0.93, 3, 0.5, 0.05, 0.55),
            (0.37, 0.0, 2, 0.0, 0.20, 0.80),
            (0.86, 1.0, 4, 1.0, 0.01, 0.03),
        ] {
            let nf = count as f32;
            let band = ((lat * 0.5 + 0.5) * nf + (seed - 0.5) * 0.62).clamp(0.0, nf - 0.0001);
            let k = band.floor();
            let f = band - k;
            let inner = 0.13 + 0.11 * rootlet;
            let sstep = |e0: f32, e1: f32, x: f32| {
                let u = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
                u * u * (3.0 - 2.0 * u)
            };
            let lobe =
                sstep(inner * 0.30, inner, f) * (1.0 - sstep(1.0 - inner, 1.0 - inner * 0.30, f));
            let gap_depth = 0.55 + 0.42 * rootlet;
            let sub = 1.0 + (lobe - 1.0) * gap_depth;
            let edge = 1.0 - sstep(0.82 + 0.12 * seed, 1.0, lat.abs()) * (0.72 + 0.22 * rootlet);
            let (mirror_mask, mirror_k, mirror_f) = subfilament_mask(lat, seed, count, rootlet);
            assert_eq!(mirror_mask, sub * edge, "mask mirror differs");
            assert_eq!(mirror_k, k);
            assert_eq!(mirror_f, f);
            // Stipple: pore = fract(sin((lat*2.7+seed*11.7 + t*61*0.37)*12.9898
            // + t*61*78.233)*43758.5453); smoothstep(0.48,0.84,pore)*rootlet*(1-sub*0.65).
            let pore_v = t * 61.0;
            let pore_u = lat * 2.7 + seed * 11.7;
            let raw = ((pore_u + pore_v * 0.37) * 12.9898 + pore_v * 78.233).sin() * 43758.5453;
            let pore = raw - raw.floor();
            let expected =
                sstep(0.48, 0.84, pore) * (1.0 - sstep(0.010, 0.085, t)) * (1.0 - sub_mask * 0.65);
            let mirror = rootlet_stipple(lat, seed, t, sub_mask);
            assert_eq!(mirror, expected, "stipple mirror differs");
            assert!((0.0..=1.0).contains(&mirror));
            assert_eq!(mirror, rootlet_stipple(lat, seed, t, sub_mask));
            // Negative pre-sin values use floor-based fract in both places.
            let neg = wgsl_fract(-3.7);
            assert!((0.0..1.0).contains(&neg));
        }
    }

    #[test]
    fn root_width_cap_bounds_seam_and_crown_boost() {
        // Additive boost + total cap at 1.0 (mid-strand half-width factor).
        assert_eq!(capped_root_width(0.62, 2.20), 1.0); // long seam: 0.62→1.00 (+61%)
        assert_eq!(capped_root_width(0.008, 1.10), 1.0); // gathered/woven crown: 0.008→1.00
        assert_eq!(capped_root_width(0.008, 3.30), 1.0); // seam+crown: 3.308→1.00
        assert_eq!(capped_root_width(1.12, 0.30), 1.0); // short fringe seam: 1.42→1.00
        assert!((capped_root_width(0.62, 2.20) / 0.62 - 1.61).abs() < 0.01);
        // Strips without a boost keep their base root width unchanged.
        assert_eq!(capped_root_width(0.62, 0.0), 0.62);
        assert_eq!(capped_root_width(0.008, 0.0), 0.008);
        assert_eq!(capped_root_width(1.12, 0.0), 1.12);
        assert_eq!(capped_root_width(0.30, 0.0), 0.30);
        // Boosted roots never exceed 1.0 regardless of base or boost size.
        for base in [0.0f32, 0.008, 0.3, 0.62, 1.12, 2.0] {
            for boost in [0.01f32, 0.3, 1.1, 2.2, 3.3, 10.0] {
                let capped = capped_root_width(base, boost);
                assert!(capped.is_finite() && capped <= 1.0 && capped >= 0.0);
                assert!(capped >= base.min(1.0) - 1e-6);
            }
        }
    }

    #[test]
    fn pigment_and_seed_are_identical_across_two_poses() {
        // The seed hashes only `color.rgb` (rest pigment). A ribbon rebuilt in
        // a different pose must expose identical pigment, hence an identical
        // multi-filament pattern: no re-randomisation in motion/frames.
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let hair = FemaleHair::new(asset.mesh.vertices(), asset.mesh.indices()).unwrap();
        let rest = hair.ribbons(Mat4::IDENTITY).unwrap();
        let pose =
            Mat4::from_rotation_y(0.35) * Mat4::from_translation(Vec3::new(0.03, 0.01, -0.02));
        let moved = hair.ribbons(pose).unwrap();
        assert_eq!(rest.vertices().len(), moved.vertices().len());
        assert!(
            rest.vertices()
                .iter()
                .zip(moved.vertices())
                .all(|(a, b)| a.color[..3] == b.color[..3])
        );
        let displaced = rest
            .vertices()
            .iter()
            .zip(moved.vertices())
            .filter(|(a, b)| {
                Vec3::from_array(a.position).distance(Vec3::from_array(b.position)) > 1e-4
            })
            .count();
        assert!(
            displaced > rest.vertices().len() / 2,
            "pose did not move ribbons"
        );
        // Same seed for identical pigment at every sampled station, and the
        // seed is a function of pigment only (signature has no visibility arg).
        let mut checked = 0usize;
        for a in rest.vertices().iter().step_by(37) {
            let rgb = [a.color[0], a.color[1], a.color[2]];
            let s1 = subfilament_seed(rgb);
            let s2 = subfilament_seed(rgb);
            assert_eq!(s1, s2);
            assert!((0.0..=1.0).contains(&s1));
            checked += 1;
        }
        assert!(checked > 1000);
    }

    #[test]
    fn flyaway_weights_are_disabled_at_zero_and_bounded() {
        use crate::hair_parameters::HairParameters;
        let neutral = HairParameters::default();
        for guide in 0..40 {
            for strip in 0..48 {
                assert_eq!(flyaway_weight(&neutral, guide, strip, false, false), 0.0);
            }
        }
        let active = neutral
            .patched(&serde_json::json!({"flyaways": 1.0, "frizz": 1.0}))
            .unwrap();
        let mut selected = 0usize;
        let mut total = 0usize;
        for guide in 0..80 {
            let mut per_guide = 0usize;
            for strip in 0..48 {
                let w = flyaway_weight(&active, guide, strip, false, false);
                assert!(w.is_finite() && (0.0..=1.0).contains(&w));
                assert_eq!(w, flyaway_weight(&active, guide, strip, false, false));
                if w > 0.0 {
                    per_guide += 1;
                    selected += 1;
                }
                total += 1;
            }
            assert_eq!(
                per_guide,
                flyaway_count(&active),
                "guide {guide}: flyaway count {per_guide}"
            );
        }
        assert!(selected > 0, "flyaways never selected at full strength");
        assert!(
            selected * 100 <= total * 8,
            "flyaway share {selected}/{total} exceeds 8%"
        );
        // Wraps and baby hairs are never reclassified as flyaways.
        assert_eq!(flyaway_weight(&active, 3, 4, true, false), 0.0);
        assert_eq!(flyaway_weight(&active, 3, 4, false, true), 0.0);
        // A gentle preset selects fewer wisps than the maximum.
        let gentle = neutral
            .patched(&serde_json::json!({"flyaways": 0.12, "frizz": 0.0}))
            .unwrap();
        assert_eq!(flyaway_count(&gentle), 0);
        let mut gentle_count = 0usize;
        for guide in 0..80 {
            for strip in 0..48 {
                if flyaway_weight(&gentle, guide, strip, false, false) > 0.0 {
                    gentle_count += 1;
                }
            }
        }
        assert_eq!(gentle_count, 0);
    }

    #[test]
    fn split_tips_shorten_distal_curve_and_keep_the_root() {
        let mut line: Vec<_> = (0..=20).map(|i| Vec3::Y * i as f32).collect();
        let before = line[20];
        let trim = split_tip_trim(7, 13, 0.0, false);
        assert!((0.020..=0.18).contains(&trim));
        assert!(
            split_tip_trim(7, 13, 0.8, false) > trim,
            "flyaway trim should be longer"
        );
        shorten_tip(&mut line, trim);
        assert_eq!(line[0], Vec3::ZERO, "root must stay pinned");
        assert!(line.iter().all(|p| p.is_finite()));
        // Distal part shrinks; early nodes stay on the original line.
        assert_eq!(line[10], Vec3::Y * 10.);
        assert!(line[20].y < before.y);
        assert!(line.windows(2).all(|p| p[0].y <= p[1].y));
        // Flyaway curl is pinned at the root, finite and bounded by amplitude.
        let mut strand: Vec<_> = (0..=20).map(|i| Vec3::Y * (i as f32 * 0.01)).collect();
        flyaway_curl(&mut strand, Vec3::X, Vec3::Z, 0.02, 0.3, 1.2);
        assert_eq!(strand[0], Vec3::ZERO);
        assert!(strand.iter().all(|p| p.is_finite()));
        let max_x = strand.iter().map(|p| p.x.abs()).fold(0.0f32, f32::max);
        assert!(max_x > 0.002 && max_x <= 0.03, "flyaway excursion {max_x}");
    }

    #[test]
    fn ribbon_mesh_feathers_roots_varies_tips_and_bounds_flyaways() {
        use crate::hair_parameters::HairParameters;
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let hair = FemaleHair::new(asset.mesh.vertices(), asset.mesh.indices()).unwrap();
        let mesh = hair.ribbons(Mat4::IDENTITY).unwrap();
        let guides = hair.system.rods().len();
        let span = 82usize;
        let strips = 48usize;
        assert_eq!(mesh.vertices().len(), guides * strips * span);
        let coords = mesh.explicit_material_coordinates().unwrap();
        let pos: Vec<Vec3> = mesh
            .vertices()
            .iter()
            .map(|v| Vec3::from_array(v.position))
            .collect();
        assert!(
            pos.iter().all(|p| p.is_finite()),
            "nonfinite ribbon position"
        );
        assert!(coords.iter().all(|c| {
            c[0].is_finite() && c[2].is_finite() && (0.0..=1.0).contains(&c[2]) && c[0].abs() > 0.0
        }));
        // Hairline/root feathering: root radius is much smaller than mid-arc
        // radius for sampled guides/strips, and root alpha is not a dark cap.
        for guide in [0usize, 11, 120, 300, guides - 1] {
            let alpha_root = mesh.vertices()[(guide * strips) * span].color[3];
            assert!((0.15..=1.0).contains(&alpha_root));
            for strip in [0usize, 7, 23, 47] {
                let base = (guide * strips + strip) * span;
                let root_radius = coords[base][0].abs();
                let mid_radius = coords[base + 40][0].abs();
                assert!(mid_radius > 0.0);
                assert!(
                    root_radius < 0.80 * mid_radius,
                    "guide {guide} strip {strip}: root radius {root_radius} vs mid {mid_radius}"
                );
            }
        }
        // Split/feathered tips: within one guide the distal endpoints vary in
        // length across followers (staggered tips rather than a blunt edge).
        let tip_distance = |guide: usize, strip: usize| {
            let base = (guide * strips + strip) * span;
            pos[base + span - 1].distance(pos[base])
        };
        let tips: Vec<f32> = (0..strips).map(|s| tip_distance(0, s)).collect();
        let min_tip = tips.iter().copied().fold(f32::INFINITY, f32::min);
        let max_tip = tips.iter().copied().fold(0.0f32, f32::max);
        assert!(
            max_tip - min_tip > 0.004,
            "tip lengths not varied: {min_tip}..{max_tip}"
        );
        // Flyaway controls: zero controls select none; active controls select a
        // bounded minority and extend some ends beyond the zero-control reach.
        let active = HairParameters::default()
            .patched(&serde_json::json!({"flyaways": 1.0, "frizz": 1.0}))
            .unwrap();
        let fly_hair = FemaleHair::new_parameterized_with_groom_and_hair_parameters(
            asset.mesh.vertices(),
            asset.mesh.indices(),
            Default::default(),
            false,
            active.clone(),
        )
        .unwrap();
        let fly_mesh = fly_hair.ribbons(Mat4::IDENTITY).unwrap();
        let fly_pos: Vec<Vec3> = fly_mesh
            .vertices()
            .iter()
            .map(|v| Vec3::from_array(v.position))
            .collect();
        assert!(fly_pos.iter().all(|p| p.is_finite()));
        let fly_guides = fly_hair.system.rods().len();
        assert_eq!(fly_pos.len(), fly_guides * strips * span);
        let mut selected = 0usize;
        let mut max_fly_reach = 0.0f32;
        for guide in 0..fly_guides.min(60) {
            for strip in 0..strips {
                if flyaway_weight(&active, guide, strip, false, false) > 0.0 {
                    selected += 1;
                    let base = (guide * strips + strip) * span;
                    max_fly_reach =
                        max_fly_reach.max(fly_pos[base + span - 1].distance(fly_pos[base]));
                }
            }
        }
        assert!(
            selected > 0,
            "no flyaway strips emitted under active controls"
        );
        assert!(
            selected <= 60 * strips / 12,
            "too many flyaway strips: {selected}"
        );
        // Canonical zero-control mesh emits no flyaways.
        let zero_selected = (0..guides.min(60))
            .flat_map(|guide| (0..strips).map(move |strip| (guide, strip)))
            .filter(|&(guide, strip)| {
                flyaway_weight(&HairParameters::default(), guide, strip, false, false) > 0.0
            })
            .count();
        assert_eq!(zero_selected, 0);
        assert!(max_fly_reach.is_finite() && max_fly_reach > 0.0);
    }

    #[test]
    fn cubic_stations_preserve_knots_and_straight_midpoints() {
        let p = [Vec3::ZERO, Vec3::X, 2. * Vec3::X];
        for k in 0..=4 {
            let (v, t) = sample_curve(&p, k);
            assert_eq!(v, Vec3::X * (k as f32 * 0.5));
            assert_eq!(t, Vec3::X);
        }
    }
}
