//! Camera-facing cubic fibres. The physical rods and resident scatter ABI stay intact.
use super::*;
use crate::hair_parameters::{Hairstyle, TieStyle};
use voxy_render::{SceneError, SceneMesh, SceneRibbonSample};

#[path = "hair_ribbon_lod.rs"]
mod lod;
pub(crate) use lod::{RibbonBounds, RibbonDetail, ribbon_bounds};

/// Round-42: all 60 followers per guide are sampled (was 48 of 60). The
/// width function's FOLLOWERS/strips compensation keeps total strip width
/// conserved while each strip is thinner (0.848× the old 48-strip width); see
/// `emit::width` / `STRAND_WIDTH`.
const STRIPS: usize = 60;

#[path = "hair_scalp.rs"]
mod scalp;
pub(crate) use scalp::ScalpStubble;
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
#[path = "hair_ribbons/root_tufts.rs"]
mod root_tufts;
#[path = "hair_ribbons/tip_fray.rs"]
mod tip_fray;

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
        let mut indices = ribbon_indices(&guides, self.layers(), detail, resident);
        // Round-60: the tip-fray layer sits between the guide ribbons and the
        // stubble block (Full LOD only). Its vertices follow the resident guide
        // vertices, so subsets map to resident fray indices only when both
        // detail and resident are Full; lower-LOD subsets omit the fray layer.
        let guide_count: usize = guides
            .iter()
            .map(|r| resident.span(r) * resident.strips())
            .sum();
        if detail == RibbonDetail::Full && resident == RibbonDetail::Full {
            let segs = tip_fray::segments(&guides, detail);
            indices.extend(tip_fray::indices(guide_count as u32, &segs));
        }
        // Round-36: the stubble section follows the resident ribbon vertices
        // (detail-shaped partitions map into the resident allocation).
        let base = self.ribbon_vertex_count(resident) as u32;
        indices.extend(self.scalp_stubble.indices(base));
        indices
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
        let stubble = self.stubble_samples(rods, pose, scalp_frame(rods));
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
        // Round-60 tip-fray / split-end micro-fibres: forked fine fibres at the
        // last ~8–15% of selected long/main strip tips (Full LOD only; main
        // class, no wisp flag). They sit between the guide ribbons and stubble.
        let fray = if detail == RibbonDetail::Full {
            let src = tip_fray::MeshSource {
                vertices: &vertices,
                normals: &normals,
                coords: &coords,
            };
            Some(tip_fray::build(rods, detail, &src))
        } else {
            None
        };
        let fray_base = count as u32;
        let fray_verts = fray.as_ref().map_or(0, |f| 2 * f.samples.len());
        if let Some(f) = &fray {
            for sample in &f.samples {
                let [radius, footprint, scatter] = sample.profile;
                vertices.push(sample.centre);
                vertices.push(sample.centre);
                normals.push(sample.tangent);
                normals.push(sample.tangent);
                coords.push([-radius, -footprint, scatter]);
                coords.push(sample.profile);
            }
        }
        // Round-36 scalp stubble: append the short rootlet stubs as ordinary
        // ribbon strips after the guide ribbons (same uv=-7 marker, material
        // coordinates, paired vertex layout and MSAA shader path).
        let base = (count + fray_verts) as u32;
        for sample in &stubble {
            let [radius, footprint, scatter] = sample.profile;
            vertices.push(sample.centre);
            vertices.push(sample.centre);
            normals.push(sample.tangent);
            normals.push(sample.tangent);
            coords.push([-radius, -footprint, scatter]);
            coords.push(sample.profile);
        }
        let mut indices = indices;
        if let Some(f) = &fray {
            indices.extend(tip_fray::indices(fray_base, &f.segments));
        }
        indices.extend(self.scalp_stubble.indices(base));
        debug_assert_eq!(
            vertices.len(),
            count + fray_verts + self.scalp_stubble.vertex_count()
        );
        debug_assert_eq!(normals.len(), vertices.len());
        debug_assert_eq!(coords.len(), vertices.len());
        let mesh = SceneMesh::new(vertices, indices)?
            .with_normals(normals)?
            .with_material_coordinates(coords)?;
        Ok((mesh, density))
    }

    /// Build the stubble samples attached to the posed scalp.
    fn stubble_samples(
        &self,
        rods: &[Guide<'_>],
        pose: Mat4,
        scalp: Quat,
    ) -> Vec<SceneRibbonSample> {
        self.scalp_stubble.samples(rods, pose, scalp)
    }

    /// Number of guide-ribbon vertices for `detail` (no fray, no stubble).
    fn guide_vertex_count(&self, detail: RibbonDetail) -> usize {
        let guides: Vec<_> = (0..self.system.rods().len())
            .map(|i| self.guide(i))
            .collect();
        guides
            .iter()
            .map(|guide| detail.span(guide) * detail.strips())
            .sum()
    }

    /// Number of ribbon-only vertices for `detail` (guides + tip-fray layer,
    /// before the stubble section). Tip-fray exists only at Full LOD.
    fn ribbon_vertex_count(&self, detail: RibbonDetail) -> usize {
        let guides: Vec<_> = (0..self.system.rods().len())
            .map(|i| self.guide(i))
            .collect();
        self.guide_vertex_count(detail) + tip_fray::vertex_count(&guides, detail)
    }

    /// (tip-fray vertex count, index count) for tests/budget checks.
    #[allow(dead_code)]
    /// Number of forked micro-fibres planned at Full LOD (for per-preset
    /// counts / proof tests; 0 for up-dos and lower LODs).
    #[allow(dead_code)]
    pub(crate) fn fray_forks_total(&self) -> usize {
        let guides: Vec<_> = (0..self.system.rods().len())
            .map(|i| self.guide(i))
            .collect();
        tip_fray::segments(&guides, RibbonDetail::Full).len()
    }

    #[allow(dead_code)]
    pub(crate) fn fray_counts(&self, detail: RibbonDetail) -> (usize, usize) {
        let guides: Vec<_> = (0..self.system.rods().len())
            .map(|i| self.guide(i))
            .collect();
        tip_fray::counts(&guides, detail)
    }

    /// (stubble vertex count, stubble index count) for tests/budget checks.
    #[allow(dead_code)]
    pub(crate) fn stubble_counts(&self) -> (usize, usize) {
        (
            self.scalp_stubble.vertex_count(),
            self.scalp_stubble.index_count(),
        )
    }

    /// Number of sampled rootlet stubs.
    #[allow(dead_code)]
    pub(crate) fn stubble_len(&self) -> usize {
        self.scalp_stubble.len()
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
        let density = self.solve_samples(
            &guides,
            Mat4::IDENTITY,
            detail,
            Destination::Centres(samples),
        );
        // Round-60: tip-fray samples follow the guide ribbons (Full LOD only),
        // then stubble, matching the mesh vertex order for paired transfers.
        if detail == RibbonDetail::Full {
            let src = tip_fray::SamplesSource(samples.as_slice());
            let fray = tip_fray::build(&guides, detail, &src);
            samples.extend(fray.samples);
        }
        // Round-36: stubble samples follow the guide ribbons in the same order
        // as the mesh, so the paired GPU transfer and LOD partitions stay valid.
        samples.extend(self.stubble_samples(&guides, Mat4::IDENTITY, scalp_frame(&guides)));
        let _ = &density;
        density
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
        assert_eq!(subfilament_count(-1.0), 6);
        for fringe in [0.0f32, 0.55, -1.0] {
            let count = subfilament_count(fringe);
            let gathered = fringe < 0.0;
            assert!((2..=6).contains(&count));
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
                        let (mask, k, f) = subfilament_mask(lat, seed, count, rootlet, gathered);
                        assert!(mask.is_finite() && (0.0..=1.0).contains(&mask), "{mask}");
                        assert!(k.is_finite() && k >= 0.0 && k < count as f32);
                        assert!((0.0..=1.0).contains(&f));
                        assert_eq!(
                            mask,
                            subfilament_mask(lat, seed, count, rootlet, gathered).0
                        );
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
                        subfilament_mask(lat, 0.37, count, rootlet, gathered).0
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
        // Round-38: the round-35 parting-seam width boost is retired (it made
        // the dark crossing root stroke at the front parting and stubble now
        // fills the part); only the gathered crown/tie additive boost (+1.10
        // crown, zero by 6% of arc) remains.
        for kind in [
            RootKind::Long,
            RootKind::Short,
            RootKind::Gathered,
            RootKind::Wrap,
            RootKind::Baby,
        ] {
            assert_eq!(
                root_stubble_boost(1.0, 0.0, 0.0, kind),
                0.0,
                "seam boost retired"
            );
        }
        let crown = root_stubble_boost(0.0, 1.0, 0.0, RootKind::Gathered);
        assert!(
            (crown - 1.10).abs() < 1e-5,
            "crown boost not additive 1.10: {crown}"
        );
        assert_eq!(root_stubble_boost(1.0, 1.0, 0.0, RootKind::Gathered), 1.10);
        assert_eq!(root_stubble_boost(0.0, 1.0, 0.060, RootKind::Gathered), 0.0);
        assert_eq!(root_stubble_boost(0.0, 1.0, 0.5, RootKind::Gathered), 0.0);
        // Wraps and baby wisps are excluded; long strips get no crown term.
        assert_eq!(root_stubble_boost(1.0, 1.0, 0.0, RootKind::Wrap), 0.0);
        assert_eq!(root_stubble_boost(1.0, 1.0, 0.0, RootKind::Baby), 0.0);
        assert_eq!(root_stubble_boost(0.0, 1.0, 0.0, RootKind::Long), 0.0);
        assert!(root_stubble_boost(0.5, 0.5, 0.0, RootKind::Gathered).is_finite());
        // Round-38 seam exposure lift: +0.55·seam toward 1.0 over the first 10%
        // of arc, zero at seam 0 or t >= 0.10.
        assert_eq!(seam_exposure_lift(0.42, 0.0, 0.0), 0.42);
        assert_eq!(
            seam_exposure_lift(0.42, 0.05, 1.0),
            0.42 + (1.0 - 0.42) * 0.55 * 0.5
        );
        assert_eq!(seam_exposure_lift(0.42, 0.10, 1.0), 0.42);
        assert_eq!(seam_exposure_lift(0.42, 0.5, 1.0), 0.42);
        let root_lifted = seam_exposure_lift(0.65, 0.0, 1.0);
        assert!(
            (root_lifted - 0.8425).abs() < 1e-5,
            "seam root exposure {root_lifted}"
        );
        assert!(root_lifted <= 1.0 && root_lifted > 0.65);
        let mut prev = root_lifted;
        for step in 1..=20 {
            let e = seam_exposure_lift(0.65, step as f32 / 20.0 * 0.2, 1.0);
            assert!(e <= prev + 1e-6 && e >= 0.65 - 1e-6);
            prev = e;
        }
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
            (-0.40, 0.50, 6, 1.0, 0.02, 0.10),
            (0.0, 0.93, 3, 0.5, 0.05, 0.55),
            (0.37, 0.0, 2, 0.0, 0.20, 0.80),
            (0.86, 1.0, 6, 1.0, 0.01, 0.03),
            (-0.55, 0.31, 6, 0.0, 0.40, 0.60),
        ] {
            let gathered = count == 6;
            let lane = if gathered { 1.0 } else { 0.0 };
            let nf = count as f32;
            let band = ((lat * 0.5 + 0.5) * nf + (seed - 0.5) * (0.62 + (1.05 - 0.62) * lane))
                .clamp(0.0, nf - 0.0001);
            let k = band.floor();
            let f = band - k;
            let fh_raw = ((k * 1.7 + seed * 13.1 + 1.0) * 12.9898).sin() * 43758.5453;
            let fh = fh_raw - fh_raw.floor();
            let inner_base = ((0.13 + 0.11 * rootlet) * (1.0 + 0.28 * lane)).min(0.30);
            let inner = (inner_base + (fh - 0.5) * 0.06).clamp(0.08, 0.33);
            let sstep = |e0: f32, e1: f32, x: f32| {
                let u = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
                u * u * (3.0 - 2.0 * u)
            };
            let lobe =
                sstep(inner * 0.30, inner, f) * (1.0 - sstep(1.0 - inner, 1.0 - inner * 0.30, f));
            let gap_base = 0.55 + 0.11 * lane;
            let gap_depth = gap_base + (0.97 - gap_base) * rootlet;
            let sub = 1.0 + (lobe - 1.0) * gap_depth;
            let edge = 1.0 - sstep(0.82 + 0.12 * seed, 1.0, lat.abs()) * (0.72 + 0.22 * rootlet);
            let (mirror_mask, mirror_k, mirror_f) =
                subfilament_mask(lat, seed, count, rootlet, gathered);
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
        // Round-37 short-fringe cap: (base + boost).min(0.86), including the
        // base-only short roots that were previously > 1.1.
        assert_eq!(short_fringe_root_width(1.12, 0.30), 0.86);
        assert_eq!(short_fringe_root_width(1.42, 0.0), 0.86);
        assert_eq!(short_fringe_root_width(0.90, 0.0), 0.86);
        assert_eq!(short_fringe_root_width(0.40, 0.0), 0.40);
        assert!((short_fringe_root_width(0.40, 0.30) - 0.70).abs() < 1e-6);
        assert_eq!(short_fringe_root_width(0.62, 2.20), 0.86);
        assert!(short_fringe_root_width(1.0, 1.0) <= 0.86);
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
    #[expect(
        clippy::too_many_lines,
        reason = "one test walks the sampled scalp in one place (round-36 stubble contract)"
    )]
    fn scalp_stubble_sampling_is_bounded_finite_and_masked() {
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let hair = FemaleHair::new(asset.mesh.vertices(), asset.mesh.indices()).unwrap();
        let (verts, idxs) = hair.stubble_counts();
        let n = hair.stubble_len();
        let main_n = hair.scalp_stubble.stubs().len();
        let baby_n = hair.scalp_stubble.baby_stubs().len();
        let wisp_n = hair.scalp_stubble.wisp_stubs().len();
        let escape_n = hair.scalp_stubble.escape_stubs().len();
        let fringe_n = hair.scalp_stubble.fringe_stubs().len();
        let halo_n = hair.scalp_stubble.halo_stubs().len();
        assert!(
            (7600..=8500).contains(&main_n),
            "round-41 stubble count {main_n} outside 7600..=8500"
        );
        assert!(
            (500..=1000).contains(&baby_n),
            "round-41 baby wisp count {baby_n} outside 500..=1000"
        );
        assert!(
            (1800..=2800).contains(&wisp_n),
            "round-43 long wisp count {wisp_n} outside 1800..=2800"
        );
        assert!(
            (1200..=1800).contains(&escape_n),
            "round-44 escape strand count {escape_n} outside 1200..=1800"
        );
        assert!(
            (700..=1000).contains(&fringe_n),
            "round-46 fringe strand count {fringe_n} outside 700..=1000"
        );
        assert!(
            (700..=1200).contains(&halo_n),
            "round-47 halo strand count {halo_n} outside 700..=1200"
        );
        assert_eq!(
            n,
            main_n + baby_n + wisp_n + escape_n + fringe_n + halo_n,
            "len = stubble + baby + wisps + escape + fringe + halo"
        );
        assert!(
            (12400..=14200).contains(&n),
            "total stubble+wisps+escape+fringe+halo {n}"
        );
        let candidate_anchors = hair.scalp_stubble.candidates;
        assert!(candidate_anchors > 0 && candidate_anchors <= main_n);
        assert!(
            main_n <= 3 * candidate_anchors,
            "main clusters exceed 3 stubs: {main_n}/{candidate_anchors}"
        );
        assert!(baby_n <= 2 * hair.scalp_stubble.baby_candidates.max(1));
        let wisp_cands: usize = hair.scalp_stubble.wisp_candidates.iter().sum();
        assert!(wisp_cands > 0 && wisp_n <= 2 * wisp_cands);
        assert!(hair.scalp_stubble.scalp_triangles >= 100);
        // Round-67/69: root micro-tufts + frizz live inside the stubble block
        // too (tufts 2–3 segs, frizz 3–5 segs => 4–12 vertices per stub).
        let n_all = n + hair.scalp_stubble.tuft_len() + hair.scalp_stubble.frizz_len();
        assert!(
            verts >= 4 * n_all && verts <= 12 * n_all,
            "stubble verts {verts} for {n_all} stubs"
        );
        assert_eq!(idxs, 3 * verts - 6 * n_all, "stubble index/vertex relation");
        let guides: Vec<_> = (0..hair.system.rods().len())
            .map(|i| hair.guide(i))
            .collect();
        let line_x = hair.parameters.parting.line_x();
        let mut seam = 0usize;
        let mut crown = 0usize;
        let mut segments = [0usize; 5];
        let mut clusters: std::collections::BTreeMap<u32, Vec<Vec3>> =
            std::collections::BTreeMap::new();
        for stub in hair.scalp_stubble.stubs() {
            assert!((1..=4).contains(&stub.segments));
            assert!(stub.cluster < stub.cluster_size);
            assert!((1..=3).contains(&stub.cluster_size));
            segments[stub.segments as usize] += 1;
            let root = Vec3::from_array(guides[stub.guide as usize].bind[0].map(|v| v as f32));
            let anchor = root + stub.offset;
            assert!(stub.offset.is_finite() && anchor.is_finite());
            assert!(
                scalp::is_scalp_point(anchor, stub.normal),
                "stub anchor outside scalp mask: {anchor:?}"
            );
            assert!(anchor.y > 0.735 && anchor.y < 0.86);
            assert!(anchor.z > -0.06 && anchor.z < 0.14);
            assert!(
                !(anchor.x.abs() > 0.070 && anchor.y < 0.785),
                "stub anchor in ear/sideburn band: {anchor:?}"
            );
            assert!(
                !(anchor.y < 0.775 && anchor.z > 0.095 && anchor.x.abs() < 0.075),
                "stub anchor on face: {anchor:?}"
            );
            assert!(anchor.y > 0.735, "stub anchor on neck: {anchor:?}");
            assert!(
                stub.length.is_finite() && (0.0012..=0.007).contains(&stub.length),
                "stub length {}",
                stub.length
            );
            assert!(
                stub.radius.is_finite() && (0.00011..=0.0005).contains(&stub.radius),
                "stub radius {}",
                stub.radius
            );
            assert!(stub.normal.is_finite() && stub.sweep.is_finite() && stub.dir.is_finite());
            assert!(stub.side.is_finite() && stub.bend.is_finite() && stub.curl.is_finite());
            assert!(stub.sag.is_finite());
            assert!((0.16..=0.56).contains(&stub.bend), "bend {}", stub.bend);
            assert!((-0.7..=0.7).contains(&stub.curl), "curl {}", stub.curl);
            assert!((0.08..=0.24).contains(&stub.sag), "sag {}", stub.sag);
            let tilt = stub
                .dir
                .dot(stub.normal)
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees();
            assert!(
                (4.5..=55.5).contains(&tilt),
                "stub tilt {tilt} outside 5–55°"
            );
            assert!(stub.dir.dot(stub.normal) > 0.0, "stub points into scalp");
            clusters.entry(stub.candidate).or_default().push(anchor);
            assert!(
                (0.28..=0.62).contains(&stub.exposure),
                "exposure {}",
                stub.exposure
            );
            assert!(
                stub.pigment
                    .iter()
                    .all(|c| c.is_finite() && (0.0..=1.0).contains(c))
            );
            let sum: f32 = stub.pigment.iter().sum();
            assert!(sum < 1.2, "stubble pigment too bright: {sum}");
            if line_x.is_some_and(|line| {
                (anchor.x - line).abs() < 0.030 && anchor.z > 0.02 && anchor.y > 0.745
            }) {
                seam += 1;
            }
            if anchor.distance(Vec3::new(0.0, 0.815, 0.020)) < 0.055 {
                crown += 1;
            }
        }
        for k in 1..=4 {
            assert!(segments[k] > 0, "segment mix missing {k}: {segments:?}");
        }
        // Follicle clusters: 1–3 stubs share a candidate with small jitter;
        // every cluster size 1/2/3 occurs and none exceeds 3.
        let mut cluster_sizes = [0usize; 4];
        for (id, anchors) in &clusters {
            let size = anchors.len();
            assert!((1..=3).contains(&size), "cluster {id} has {size} stubs");
            cluster_sizes[size] += 1;
            if size > 1 {
                let mut spread = 0.0f32;
                for i in 0..size {
                    for j in i + 1..size {
                        spread = spread.max(anchors[i].distance(anchors[j]));
                    }
                }
                assert!(
                    spread > 1e-5 && spread <= 0.0065,
                    "cluster {id} jitter spread {spread}"
                );
            }
        }
        assert!(
            cluster_sizes[1] > 0 && cluster_sizes[2] > 0 && cluster_sizes[3] > 0,
            "cluster size mix: {cluster_sizes:?}"
        );
        assert_eq!(
            clusters.len(),
            candidate_anchors,
            "candidate count vs cluster groups"
        );
        // Canonical defaults have no parting (line_x None); crown/whorl still covered.
        assert_eq!(seam, 0, "canonical default has no parting seam");
        assert!(crown > 2500, "round-40 crown/whorl stubs too few: {crown}");
        // Deterministic from the same body/parameters/roots; no time input.
        let roots: Vec<Vec3> = hair
            .system
            .rods()
            .iter()
            .map(|rod| Vec3::from_array(rod.rest_positions()[0].map(|v| v as f32)))
            .collect();
        let rest_guides: Vec<&[[f64; 3]]> = hair
            .system
            .rods()
            .iter()
            .map(HairRod::rest_positions)
            .collect();
        let again = scalp::ScalpStubble::sample(
            asset.mesh.vertices(),
            asset.mesh.indices(),
            &roots,
            &rest_guides,
            &HairParameters::default(),
        );
        assert_eq!(again.len(), n);
        assert_eq!(again.vertex_count(), verts);
        assert_eq!(again.index_count(), idxs);
        assert_eq!(format!("{again:?}"), format!("{:?}", hair.scalp_stubble));
    }

    #[test]
    fn scalp_stubble_fills_parting_seam_for_center_and_side_parts() {
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        for (name, expect_seam) in [
            ("chignon", true),
            ("soft-waves", true),
            ("high-ponytail", false),
        ] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/characters/hair-presets")
                .join(format!("{name}.json"));
            let parameters = HairParameters::from_file(&path).unwrap();
            let hair = FemaleHair::new_parameterized_with_groom_and_hair_parameters(
                asset.mesh.vertices(),
                asset.mesh.indices(),
                Default::default(),
                false,
                parameters.clone(),
            )
            .unwrap();
            let line_x = parameters.parting.line_x();
            assert_eq!(line_x.is_some(), expect_seam, "{name}: parting expectation");
            let guides: Vec<_> = (0..hair.system.rods().len())
                .map(|i| hair.guide(i))
                .collect();
            let mut seam = 0usize;
            let mut crown = 0usize;
            let mut closest_part = f32::INFINITY;
            for stub in hair.scalp_stubble.stubs() {
                let root = Vec3::from_array(guides[stub.guide as usize].bind[0].map(|v| v as f32));
                let anchor = root + stub.offset;
                if let Some(line) = line_x {
                    let d = (anchor.x - line).abs();
                    if anchor.z > 0.02 && anchor.y > 0.745 {
                        if d < 0.030 {
                            seam += 1;
                        }
                        if d < 0.020 && anchor.z > 0.04 {
                            closest_part = closest_part.min(d);
                        }
                    }
                }
                if anchor.distance(Vec3::new(0.0, 0.815, 0.020)) < 0.055 {
                    crown += 1;
                }
            }
            assert!(
                (12400..=14200).contains(&hair.stubble_len()),
                "{name}: count {}",
                hair.stubble_len()
            );
            assert!(crown > 2500, "{name}: crown/whorl stubs {crown}");
            if expect_seam {
                assert!(seam > 450, "{name}: parting-seam stubs {seam}");
                assert!(
                    closest_part < 0.015,
                    "{name}: no stubble within 15 mm of the part centre (closest {closest_part})"
                );
            } else {
                assert_eq!(seam, 0, "{name}: no parting line => no seam boost");
            }
        }
    }

    #[test]
    fn scalp_stubble_is_pose_attached_and_frame_stable() {
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let hair = FemaleHair::new(asset.mesh.vertices(), asset.mesh.indices()).unwrap();
        let rest = hair.ribbons(Mat4::IDENTITY).unwrap();
        let again = hair.ribbons(Mat4::IDENTITY).unwrap();
        let pose =
            Mat4::from_rotation_y(0.35) * Mat4::from_translation(Vec3::new(0.04, 0.02, -0.03));
        let moved = hair.ribbons(pose).unwrap();
        let base = hair.ribbon_vertex_count(RibbonDetail::Full);
        let (stub_verts, _) = hair.stubble_counts();
        assert_eq!(rest.vertices().len(), base + stub_verts);
        assert_eq!(moved.vertices().len(), rest.vertices().len());
        // Deterministic static seed: rebuilding in the same pose is identical.
        assert_eq!(rest.vertices(), again.vertices());
        assert_eq!(rest.indices(), again.indices());
        // Stubble moves rigidly with the posed scalp and keeps its rest pigment
        // (the seed hashes only color.rgb): no detached/floating stubble.
        let mut root_points = Vec::new();
        for i in base..base + stub_verts {
            let a = rest.vertices()[i];
            let b = moved.vertices()[i];
            assert!(a.position.iter().all(|x| x.is_finite()));
            assert!(b.position.iter().all(|x| x.is_finite()));
            assert_eq!(
                a.color[..3],
                b.color[..3],
                "stubble pigment changed with pose"
            );
            assert_eq!(a.color[3], b.color[3], "stubble exposure changed with pose");
            assert_eq!(a.uv[0], -7.0);
            assert!((0.20..=1.0).contains(&a.uv[1]));
            assert!((0.15..=1.0).contains(&a.color[3]));
            let expected = pose.transform_point3(Vec3::from_array(a.position));
            assert!(
                expected.distance(Vec3::from_array(b.position)) < 2e-4,
                "stubble vertex {i} detached from posed scalp"
            );
        }
        // Stub roots sit on the actual scalp: reconstruct the rest anchor per
        // stub from the first station of each stub's pair sequence.
        let stubs: Vec<&scalp::Stub> = hair
            .scalp_stubble
            .stubs()
            .iter()
            .chain(hair.scalp_stubble.baby_stubs())
            .chain(hair.scalp_stubble.wisp_stubs())
            .chain(hair.scalp_stubble.fringe_stubs())
            .chain(hair.scalp_stubble.halo_stubs())
            .chain(hair.scalp_stubble.escape_stubs())
            .chain(hair.scalp_stubble.tuft_stubs())
            .chain(hair.scalp_stubble.frizz_stubs())
            .collect();
        let mut at = base;
        for stub in &stubs {
            root_points.push(Vec3::from_array(rest.vertices()[at].position));
            at += 2 * (stub.segments as usize + 1);
        }
        assert_eq!(at, base + stub_verts);
        let mut on_scalp = 0usize;
        let guides: Vec<Guide<'_>> = (0..hair.system.rods().len())
            .map(|i| hair.guide(i))
            .collect();
        let scalp = scalp_frame(&guides);
        for (stub, root) in stubs.iter().zip(&root_points) {
            let guide = hair.guide(stub.guide as usize);
            let bind_root = Vec3::from_array(guide.bind[0].map(|v| v as f32));
            // Root-anchored stubble/baby/wisps reconstruct from the solved
            // root; round-44 escape strands reconstruct from the CURRENT
            // SOLVED guide point at attach_t (they follow the guide length, not
            // the root). Rest mesh: pose = identity.
            let anchor_current = if stub.attach_t > 0.0 {
                scalp::guide_point_at(guide.solved.positions(), stub.attach_t)
            } else {
                bind_root
            };
            if (*root - (anchor_current + scalp * stub.offset)).length() < 2e-4 {
                on_scalp += 1;
            }
        }
        assert_eq!(
            on_scalp,
            stubs.len(),
            "stub roots not reconstructed from anchors"
        );
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn scalp_stubble_partition_and_lod_cover_every_level() {
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let hair = FemaleHair::new(asset.mesh.vertices(), asset.mesh.indices()).unwrap();
        let (stub_verts, stub_indices) = hair.stubble_counts();
        let resident = hair
            .ribbon_frame(Mat4::IDENTITY, RibbonDetail::Full)
            .unwrap()
            .0;
        for detail in [
            RibbonDetail::Full,
            RibbonDetail::Portrait,
            RibbonDetail::Figure,
            RibbonDetail::Distant,
            RibbonDetail::Tiny,
        ] {
            let (mesh, _) = hair.ribbon_frame(Mat4::IDENTITY, detail).unwrap();
            let base = hair.ribbon_vertex_count(detail);
            assert_eq!(
                mesh.vertices().len(),
                base + stub_verts,
                "detail {detail:?}"
            );
            let mut samples = Vec::new();
            hair.ribbon_centres(detail, &mut samples);
            assert_eq!(
                samples.len() * 2,
                mesh.vertices().len(),
                "centres detail {detail:?}"
            );
            // The stubble section is always appended in full at the end (its
            // length is detail-independent), so slice it from the tail rather than
            // assuming base/2 equals the detail's guide-sample count.
            let stubble_samples = &samples[samples.len() - stub_verts / 2..];
            assert_eq!(stubble_samples.len() * 2, stub_verts);
            // Every stubble sample is the paired vertex pair at the end.
            // Round-57: footprint 1.0 = main root stubble (class 0); footprint 2.0
            // = wisp class (baby / long wisp / fringe / halo / escape layers; class 1).
            let stubble_coords = mesh.explicit_material_coordinates().unwrap();
            for (i, sample) in stubble_samples.iter().enumerate() {
                let v = 2 * i + base;
                assert_eq!(sample.centre, mesh.vertices()[v]);
                assert_eq!(sample.centre, mesh.vertices()[v + 1]);
                assert_eq!(sample.profile, stubble_coords[v + 1]);
                assert_eq!(
                    stubble_coords[v],
                    [-sample.profile[0], -sample.profile[1], sample.profile[2]]
                );
                assert_eq!(sample.profile[0], stubble_coords[v + 1][0]);
                assert_eq!(sample.profile[2], 0.82);
                assert!(
                    sample.profile[1] == 1.0 || sample.profile[1] == 2.0,
                    "stubble footprint is 1.0 (main) or 2.0 (wisp class)"
                );
            }
            let sb = &hair.scalp_stubble;
            // Each stub contributes `segments + 1` samples (4–8 stations), so the
            // expected sample count is the sum of stations of its layer's stubs.
            let wisp_expected: usize = sb
                .baby_stubs()
                .iter()
                .chain(sb.wisp_stubs())
                .chain(sb.fringe_stubs())
                .chain(sb.halo_stubs())
                .chain(sb.escape_stubs())
                .chain(sb.frizz_stubs())
                .map(|s| s.segments as usize + 1)
                .sum();
            let wisp_actual = stubble_samples
                .iter()
                .filter(|s| s.profile[1] == 2.0)
                .count();
            assert_eq!(
                wisp_actual, wisp_expected,
                "round-57 wisp-class flag covers baby/long-wisp/fringe/halo/escape layers"
            );
            let main_expected: usize = sb
                .stubs()
                .iter()
                .map(|s| s.segments as usize + 1)
                .sum::<usize>()
                + sb.tuft_stubs()
                    .iter()
                    .map(|s| s.segments as usize + 1)
                    .sum::<usize>();
            assert_eq!(
                stubble_samples
                    .iter()
                    .filter(|s| s.profile[1] == 1.0)
                    .count(),
                main_expected,
                "main root stubble stays outside the wisp class"
            );
            // Detail-shaped partition covers guide ribbons + all stubble.
            let part = hair.ribbon_partition(detail, detail);
            assert_eq!(
                part.len(),
                mesh.indices().len(),
                "partition length detail {detail:?}"
            );
            assert!(part.iter().all(|&i| (i as usize) < mesh.vertices().len()));
            let stubble_refs: Vec<u32> = part
                .iter()
                .copied()
                .filter(|&i| i as usize >= base)
                .collect();
            assert_eq!(
                stubble_refs.len(),
                stub_indices,
                "stubble index count detail {detail:?}"
            );
            let mut distinct = stubble_refs;
            distinct.sort_unstable();
            distinct.dedup();
            assert_eq!(
                distinct.len(),
                stub_verts,
                "not all stubble vertices referenced"
            );
            assert_eq!(distinct[0] as usize, base);
            assert_eq!(distinct[distinct.len() - 1] as usize, base + stub_verts - 1);
            // Subset partition maps the stubble section after the resident ribbons.
            let resident_base = hair.ribbon_vertex_count(RibbonDetail::Full);
            let subset = hair.ribbon_partition(detail, RibbonDetail::Full);
            assert!(
                subset
                    .iter()
                    .all(|&i| (i as usize) < resident.vertices().len())
            );
            let stubble_resident: Vec<u32> = subset
                .iter()
                .copied()
                .filter(|&i| i as usize >= resident_base)
                .collect();
            assert_eq!(stubble_resident.len(), stub_indices);
            assert!(stubble_resident.iter().all(|&i| {
                (i as usize) < resident_base + stub_verts && i as usize >= resident_base
            }));
        }
    }

    #[test]
    fn scalp_stubble_handles_empty_and_degenerate_inputs() {
        let params = HairParameters::default();
        let empty = scalp::ScalpStubble::sample(&[], &[], &[], &[], &params);
        assert_eq!(empty.len(), 0);
        assert_eq!(empty.vertex_count(), 0);
        assert_eq!(empty.index_count(), 0);
        assert!(empty.indices(12).is_empty());
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let body = asset.mesh.vertices();
        let no_roots = scalp::ScalpStubble::sample(body, asset.mesh.indices(), &[], &[], &params);
        assert_eq!(no_roots.len(), 0, "no guide roots must produce no stubs");
        let no_indices = scalp::ScalpStubble::sample(body, &[], &[Vec3::ZERO], &[], &params);
        assert_eq!(no_indices.len(), 0, "no triangles must produce no stubs");
        let bad_indices =
            scalp::ScalpStubble::sample(body, &[0, 1, 999_999], &[Vec3::ZERO], &[], &params);
        assert_eq!(
            bad_indices.len(),
            0,
            "out-of-range triangles must be ignored"
        );
        // A tiny valid sample still yields finite, bounded stubs.
        let small = scalp::ScalpStubble::sample(
            body,
            &asset.mesh.indices()[..300],
            &[Vec3::ZERO],
            &[],
            &params,
        );
        assert!(
            small.len() <= 1500,
            "small input stub count {}",
            small.len()
        );
        assert!(small.vertex_count() <= 10 * small.len());
        assert_eq!(small.vertex_count() % 2, 0);
        let _ = (
            small.scalp_triangles,
            small.candidates,
            small.is_empty(),
            small.stubs(),
        );
        let _ = no_roots.scalp_triangles;
        let _ = no_roots.candidates;
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one test walks the crown/whorl sampling contract in one place"
    )]
    fn crown_stubble_is_denser_tighter_and_whorl_radial() {
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let hair = FemaleHair::new(asset.mesh.vertices(), asset.mesh.indices()).unwrap();
        let whorl = Vec3::new(0.0, 0.815, 0.020);
        let n = hair.stubble_len();
        assert!(
            (12400..=14200).contains(&n),
            "round-44 total stubble+baby+wisp+escape count {n}"
        );
        let main_n = hair.scalp_stubble.stubs().len();
        assert!(
            (7600..=8500).contains(&main_n),
            "round-41 stubble count {main_n}"
        );
        let mut crown = 0usize;
        let mut crown_len = 0.0f32;
        let mut outer_len = 0.0f32;
        let mut outer = 0usize;
        let mut dirs: Vec<Vec3> = Vec::new();
        for stub in hair.scalp_stubble.stubs() {
            let root = Vec3::from_array(hair.guide(stub.guide as usize).bind[0].map(|v| v as f32));
            let anchor = root + stub.offset;
            let d = anchor.distance(whorl);
            if d < 0.055 {
                crown += 1;
                crown_len += stub.length;
                if d < 0.035 && stub.sweep.length_squared() > 0.5 {
                    dirs.push(stub.sweep);
                }
            } else {
                outer += 1;
                outer_len += stub.length;
            }
        }
        assert!(
            crown * 100 >= main_n * 45,
            "crown share {crown}/{main_n} < 45%"
        );
        assert!(crown > 3500, "crown stubs {crown} not denser than round 40");
        // Round-41 cluster-bias fix: inside the whorl (d<35 mm, near_whorl=1
        // with the new 35-65 mm falloff) clusters are strictly 2–3; the
        // round-40 formula inverted the bias (47.6/47.6/4.8% sizes 1/2/3).
        let whorl_sizes = |stubs: &[scalp::Stub]| {
            let mut sizes = [0usize; 4];
            for stub in stubs {
                let root =
                    Vec3::from_array(hair.guide(stub.guide as usize).bind[0].map(|v| v as f32));
                if (root + stub.offset).distance(whorl) < 0.035 {
                    sizes[stub.cluster_size as usize] += 1;
                }
            }
            sizes
        };
        let near = whorl_sizes(hair.scalp_stubble.stubs());
        assert_eq!(near[1], 0, "near-whorl size-1 clusters remain: {near:?}");
        assert!(
            near[2] > 500 && near[3] > 500,
            "near-whorl 2/3 mix: {near:?}"
        );
        assert!(
            near[2] * 100 <= (near[2] + near[3]) * 62,
            "near-whorl not biased to 2–3: {near:?}"
        );
        let outer_mean = {
            let mut sum = 0.0f32;
            let mut cnt = 0usize;
            for stub in hair.scalp_stubble.stubs() {
                let root =
                    Vec3::from_array(hair.guide(stub.guide as usize).bind[0].map(|v| v as f32));
                if (root + stub.offset).distance(whorl) >= 0.035 {
                    sum += stub.cluster_size as f32;
                    cnt += 1;
                }
            }
            sum / cnt.max(1) as f32
        };
        let near_mean =
            (near[2] as f32 * 2.0 + near[3] as f32 * 3.0) / (near[2] + near[3]).max(1) as f32;
        assert!(
            near_mean > outer_mean + 0.15,
            "cluster bias not positive: near {near_mean} outer {outer_mean}"
        );
        // Round-40 crown/whorl rootlets are biased longer (1.2–7 mm) than the
        // rest of the scalp (1.2–6 mm).
        let crown_avg = crown_len / crown.max(1) as f32;
        let outer_avg = outer_len / outer.max(1) as f32;
        assert!(
            crown_avg > outer_avg * 1.05,
            "crown stubs not longer: {crown_avg} vs {outer_avg}"
        );
        assert!(
            hair.scalp_stubble
                .stubs()
                .iter()
                .filter(|s| {
                    let root =
                        Vec3::from_array(hair.guide(s.guide as usize).bind[0].map(|v| v as f32));
                    (root + s.offset).distance(whorl) < 0.035
                })
                .all(|s| s.length <= 0.0071 && s.dir.dot(s.normal) > 0.0)
        );
        // Whorl-radial variation: rootlet sweeps in the whorl core are not one
        // uniform fan (many distinct tangent directions, both swirl senses).
        let mut quadrants = [false; 4];
        let mut mean = Vec3::ZERO;
        for d in &dirs {
            mean += *d;
            let q = match (d.x >= 0.0, d.z >= 0.0) {
                (true, true) => 0,
                (true, false) => 1,
                (false, false) => 2,
                (false, true) => 3,
            };
            quadrants[q] = true;
        }
        assert!(dirs.len() > 500, "whorl-core sweep samples {}", dirs.len());
        assert!(
            quadrants.iter().filter(|b| **b).count() >= 4,
            "whorl sweeps not radial: quadrants {quadrants:?}"
        );
        mean /= dirs.len() as f32;
        assert!(mean.length() < 0.75, "whorl sweeps too uniform: {mean:?}");
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one test walks the hairline baby-wisp contract in one place"
    )]
    fn baby_hair_wisps_are_fine_curved_and_hairline_only() {
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let hair = FemaleHair::new(asset.mesh.vertices(), asset.mesh.indices()).unwrap();
        let baby = hair.scalp_stubble.baby_stubs();
        assert!(
            (500..=1000).contains(&baby.len()),
            "baby wisp count {} outside 500..=1000",
            baby.len()
        );
        let mut sizes = [0usize; 3];
        let mut clusters: std::collections::BTreeMap<u32, Vec<Vec3>> = Default::default();
        for stub in baby {
            assert!(
                stub.length.is_finite() && (0.003..=0.008).contains(&stub.length),
                "baby length {}",
                stub.length
            );
            assert!(
                stub.radius.is_finite() && (0.00007..=0.00020).contains(&stub.radius),
                "baby radius {}",
                stub.radius
            );
            assert!(
                (2..=4).contains(&stub.segments),
                "baby segments {}",
                stub.segments
            );
            assert!(
                (0.50..=0.82).contains(&stub.exposure),
                "baby exposure {}",
                stub.exposure
            );
            assert!(
                (0.30..=0.75).contains(&stub.bend),
                "baby bend {}",
                stub.bend
            );
            assert!(stub.dir.dot(stub.normal) > 0.0, "baby points into scalp");
            // Swept down (negative y) and outward, not a straight radial spike.
            assert!(
                stub.sweep.y < -0.05,
                "baby sweep not downward: {:?}",
                stub.sweep
            );
            let tilt = stub
                .dir
                .dot(stub.normal)
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees();
            assert!((10.0..=62.0).contains(&tilt), "baby tilt {tilt}");
            assert!(
                stub.pigment
                    .iter()
                    .all(|c| c.is_finite() && (0.0..=1.0).contains(c)),
                "baby pigment"
            );
            assert!(
                stub.pigment.iter().sum::<f32>() < 1.2,
                "baby pigment too bright: {:?}",
                stub.pigment
            );
            assert!(stub.cluster < stub.cluster_size);
            assert!((1..=2).contains(&stub.cluster_size));
            sizes[stub.cluster_size as usize] += 1;
            let root = Vec3::from_array(hair.guide(stub.guide as usize).bind[0].map(|v| v as f32));
            let anchor = root + stub.offset;
            assert!(stub.offset.is_finite() && anchor.is_finite());
            assert!(
                scalp::is_scalp_point(anchor, stub.normal),
                "baby anchor outside scalp mask: {anchor:?}"
            );
            // Hairline/temple band only; no face, ear/sideburn or neck.
            let ax = anchor.x.abs();
            let front = anchor.z > 0.055
                && anchor.z < 0.116
                && anchor.y > 0.760
                && anchor.y < 0.819
                && ax < 0.080;
            let temple = ax > 0.060
                && ax < 0.110
                && anchor.y > 0.760
                && anchor.y < 0.823
                && anchor.z > 0.0
                && anchor.z < 0.070;
            assert!(
                front || temple,
                "baby anchor outside hairline/temple: {anchor:?}"
            );
            assert!(anchor.y > 0.735, "baby anchor on neck: {anchor:?}");
            assert!(
                !(anchor.y < 0.775 && anchor.z > 0.095 && ax < 0.075),
                "baby anchor on face: {anchor:?}"
            );
            assert!(
                !(ax > 0.070 && anchor.y < 0.785),
                "baby anchor in ear/sideburn band: {anchor:?}"
            );
            clusters.entry(stub.candidate).or_default().push(anchor);
        }
        assert!(
            sizes[1] > 0 && sizes[2] > 0,
            "baby cluster size mix missing 1–2: {sizes:?}"
        );
        for (id, anchors) in &clusters {
            let size = anchors.len();
            assert!((1..=2).contains(&size), "baby cluster {id} size {size}");
        }
        assert!(clusters.len() <= baby.len());
    }

    #[test]
    fn ribbon_strip_density_is_sixty_and_width_is_tuned() {
        use crate::hair_parameters::FOLLOWERS_PER_GUIDE as FOLLOWERS;
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let hair = FemaleHair::new(asset.mesh.vertices(), asset.mesh.indices()).unwrap();
        let guides = hair.system.rods().len();
        let span = 82usize;
        let (stub_verts, stub_indices) = hair.stubble_counts();
        let (fray_verts, fray_indices) = hair.fray_counts(RibbonDetail::Full);
        let mesh = hair.ribbons(Mat4::IDENTITY).unwrap();
        // Round-42 topology: all 60 followers/guide, 60 strips, 40 segments.
        // Round-60: + the Full-LOD tip-fray micro-fibre layer (guides + fray + stubble).
        assert_eq!(STRIPS, 60);
        assert_eq!(FOLLOWERS, 60);
        assert!(fray_verts > 0 && fray_indices > 0, "tip-fray layer missing");
        assert_eq!(
            mesh.vertices().len(),
            guides * 60 * span + fray_verts + stub_verts
        );
        assert_eq!(
            mesh.vertices().len(),
            guides * 4920 + fray_verts + stub_verts
        );
        assert_eq!(
            mesh.indices().len(),
            guides * 60 * 40 * 6 + fray_indices + stub_indices
        );
        assert_eq!(
            mesh.indices().len(),
            guides * 14_400 + fray_indices + stub_indices
        );
        let ribbon_verts = guides * 4920 + fray_verts;
        assert_eq!(
            hair.stubble_counts().0 + ribbon_verts,
            mesh.vertices().len()
        );
        // Width tuning: 1.06 * 60/60 = 0.848× the old 48-strip strip width;
        // total strip width is 60·1.06 = 1.06× the old 48·1.25 = 60.
        let new_w = emit::STRAND_WIDTH * FOLLOWERS as f32 / 60.0;
        let old_w = FOLLOWERS as f32 / 48.0;
        let ratio = new_w / old_w;
        assert!(
            (0.84..=0.88).contains(&ratio),
            "strip width ratio {ratio} outside 0.84–0.88"
        );
        assert!((ratio - 0.848).abs() < 1e-4);
        let total_ratio = 60.0 * new_w / (48.0 * old_w);
        assert!((total_ratio - 1.06).abs() < 1e-4);
        // Nested LOD tables (all divide 60; explicit; see ribbon_ribbon_lod).
        let levels = [
            RibbonDetail::Full,
            RibbonDetail::Portrait,
            RibbonDetail::Figure,
            RibbonDetail::Distant,
            RibbonDetail::Tiny,
        ];
        let strips: Vec<usize> = levels.iter().map(|d| d.strips()).collect();
        assert_eq!(strips, vec![60, 30, 15, 5, 3]);
        // Every Full-detail guide samples all 60 distinct followers.
        for guide in [0usize, 7, 123, guides - 1] {
            let mut f: Vec<usize> = (0..60)
                .map(|s| RibbonDetail::Full.follower(guide, s))
                .collect();
            f.sort_unstable();
            assert_eq!(f, (0..60).collect::<Vec<_>>());
        }
    }

    #[test]
    fn relative_width_is_the_float_ratio_of_strip_counts() {
        let levels = [
            RibbonDetail::Full,
            RibbonDetail::Portrait,
            RibbonDetail::Figure,
            RibbonDetail::Distant,
            RibbonDetail::Tiny,
        ];
        for &resident in &levels {
            for &detail in &levels {
                if detail < resident {
                    continue;
                }
                let expected = resident.strips() as f32 / detail.strips() as f32;
                let actual = detail.relative_width(resident);
                assert!(
                    (actual - expected).abs() < 1e-6,
                    "{detail:?} over {resident:?}: {actual} != {expected}"
                );
            }
        }
        // The only non-exact strip pair: Distant(5) -> Tiny(3) must be 5/3.
        assert!(
            (RibbonDetail::Tiny.relative_width(RibbonDetail::Distant) - 5.0 / 3.0).abs() < 1e-6
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "round-43 long-wisp contract: counts, bands, bounds, masks, attach, determinism"
    )]
    fn long_wisps_are_fine_banded_masked_and_attached() {
        use super::scalp::{WISP_CROWN, WISP_FRONT, WISP_SEAM, WISP_TARGET};
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let hair = FemaleHair::new(asset.mesh.vertices(), asset.mesh.indices()).unwrap();
        let wisps = hair.scalp_stubble.wisp_stubs();
        assert_eq!(WISP_TARGET, WISP_FRONT + WISP_SEAM + WISP_CROWN);
        assert!(
            (1800..=2800).contains(&wisps.len()),
            "wisp count {} outside 1800..=2800",
            wisps.len()
        );
        let whorl = Vec3::new(0.0, 0.815, 0.020);
        let line = hair.parameters.parting.line_x().unwrap_or(0.0);
        // Band classification mirrors the sampler's assignment: front (1050),
        // seam (500), crown (400); test counts are classified from the anchor
        // geometry with generous band tests, then checked against the quotas.
        let mut front = 0usize;
        let mut seam = 0usize;
        let mut crown = 0usize;
        let mut sizes = [0usize; 3];
        let mut clusters: std::collections::BTreeMap<u32, Vec<Vec3>> = Default::default();
        let mut lmin = f32::INFINITY;
        let mut lmax = 0.0f32;
        let mut rmin = f32::INFINITY;
        let mut rmax = 0.0f32;
        let mut emin = f32::INFINITY;
        let mut emax = 0.0f32;
        let mut min_tilt = f32::INFINITY;
        let mut max_tilt = 0.0f32;
        for stub in wisps {
            assert!(
                stub.length.is_finite() && (0.008..=0.028).contains(&stub.length),
                "wisp length {}",
                stub.length
            );
            assert!(
                stub.radius.is_finite() && (0.000045..=0.000130).contains(&stub.radius),
                "wisp radius {}",
                stub.radius
            );
            assert!(
                (3..=6).contains(&stub.segments),
                "wisp segments {}",
                stub.segments
            );
            assert!(
                (0.58..=0.86).contains(&stub.exposure),
                "wisp exposure {}",
                stub.exposure
            );
            assert!(
                (0.22..=0.60).contains(&stub.bend),
                "wisp bend {}",
                stub.bend
            );
            assert!((-0.7..=0.7).contains(&stub.curl), "wisp curl {}", stub.curl);
            assert!((0.12..=0.30).contains(&stub.sag), "wisp sag {}", stub.sag);
            assert!(stub.dir.dot(stub.normal) > 0.0, "wisp points into scalp");
            // Swept down/outward: the tangent sweep never points upward and
            // always has a real outward/forward/part-side horizontal part
            // (at the top hairline the tangent plane is nearly horizontal, so
            // the sweep is mostly forward/outward with the normal up-tilt
            // giving the rise; low hairline/temple sweeps also go down).
            assert!(
                stub.sweep.y <= 0.25,
                "wisp sweep strongly upward: {:?}",
                stub.sweep
            );
            assert!(
                stub.sweep.x.abs() + stub.sweep.z.abs() > 0.35,
                "wisp sweep not outward: {:?}",
                stub.sweep
            );
            let tilt = stub
                .dir
                .dot(stub.normal)
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees();
            assert!((11.0..=56.0).contains(&tilt), "wisp tilt {tilt}");
            assert!(
                stub.pigment
                    .iter()
                    .all(|c| c.is_finite() && (0.0..=1.0).contains(c)),
                "wisp pigment"
            );
            // Lighter than the dark stubble: pigment sum above the stubble's
            // 0.56-scale ceiling region but still < 1.2 and finite.
            assert!(stub.pigment.iter().sum::<f32>() < 1.2);
            assert!(stub.pigment.iter().sum::<f32>() > 0.01);
            assert!((1..=2).contains(&stub.cluster_size));
            assert!(stub.cluster < stub.cluster_size);
            assert!(
                stub.candidate >= 2_000_000,
                "wisp candidate id {}",
                stub.candidate
            );
            sizes[stub.cluster_size as usize] += 1;
            lmin = lmin.min(stub.length);
            lmax = lmax.max(stub.length);
            rmin = rmin.min(stub.radius);
            rmax = rmax.max(stub.radius);
            emin = emin.min(stub.exposure);
            emax = emax.max(stub.exposure);
            min_tilt = min_tilt.min(tilt);
            max_tilt = max_tilt.max(tilt);
            let root = Vec3::from_array(hair.guide(stub.guide as usize).bind[0].map(|v| v as f32));
            let anchor = root + stub.offset;
            assert!(stub.offset.is_finite() && anchor.is_finite());
            assert!(
                scalp::is_scalp_point(anchor, stub.normal),
                "wisp anchor outside scalp mask: {anchor:?}"
            );
            // No face, ear/sideburn or neck.
            assert!(anchor.y > 0.735, "wisp anchor on neck: {anchor:?}");
            assert!(
                !(anchor.y < 0.775 && anchor.z > 0.095 && anchor.x.abs() < 0.075),
                "wisp anchor on face: {anchor:?}"
            );
            assert!(
                !(anchor.x.abs() > 0.070 && anchor.y < 0.785),
                "wisp anchor in ear/sideburn band: {anchor:?}"
            );
            clusters.entry(stub.candidate).or_default().push(anchor);
            // Band counts mirror the sampler's weight assignment (same
            // formulas as hair_scalp): crown/whorl mask, part-line seam mask
            // (outside the whorl), front hairline/temple band (outside seam &
            // whorl); the band with the largest weight wins.
            let sm = |x: f32| {
                let x = x.clamp(0.0, 1.0);
                x * x * (3.0 - 2.0 * x)
            };
            let dw = anchor.distance(whorl);
            let ax = anchor.x.abs();
            let crown_mask = 1.0 - sm((dw - 0.012) / 0.048);
            let seam_raw = (1.0 - sm((anchor.x - line).abs() / 0.035))
                * sm((anchor.z - 0.015) / 0.025)
                * sm((anchor.y - 0.745) / 0.020);
            let seam_w = seam_raw * (1.0 - crown_mask);
            let front_w = sm((anchor.z - 0.055) / 0.015)
                * (1.0 - sm((anchor.z - 0.100) / 0.020))
                * sm((anchor.y - 0.760) / 0.012)
                * (1.0 - sm((anchor.y - 0.808) / 0.016))
                * (1.0 - sm((ax - 0.070) / 0.020));
            let temple_w = sm((ax - 0.064) / 0.012)
                * (1.0 - sm((ax - 0.108) / 0.020))
                * sm((anchor.z - 0.005) / 0.018)
                * (1.0 - sm((anchor.z - 0.060) / 0.025))
                * sm((anchor.y - 0.760) / 0.012)
                * (1.0 - sm((anchor.y - 0.816) / 0.016));
            let band_front = front_w.max(temple_w) * (1.0 - seam_raw) * (1.0 - crown_mask);
            if crown_mask >= band_front && crown_mask >= seam_w {
                crown += 1;
            } else if band_front >= seam_w {
                front += 1;
            } else {
                seam += 1;
            }
        }
        assert_eq!(
            front + seam + crown,
            wisps.len(),
            "some wisps outside the three bands: front {front} seam {seam} crown {crown} of {}",
            wisps.len()
        );
        // Quotas are exact before the small anchor jitter (≤~2 mm); the
        // jittered anchors can reclassify by at most a couple of wisps.
        assert!(
            (front as isize - WISP_FRONT as isize).abs() <= 5,
            "front/temple wisps {front}"
        );
        assert!(
            (seam as isize - WISP_SEAM as isize).abs() <= 5,
            "parting-seam wisps {seam}"
        );
        assert!(
            (crown as isize - WISP_CROWN as isize).abs() <= 5,
            "crown/whorl wisps {crown}"
        );
        assert!((900..=1200).contains(&front), "front/temple wisps {front}");
        assert!((400..=600).contains(&seam), "parting-seam wisps {seam}");
        assert!((300..=500).contains(&crown), "crown/whorl wisps {crown}");
        assert!(sizes[1] > 0 && sizes[2] > 0, "wisp cluster mix {sizes:?}");
        for (id, anchors) in &clusters {
            let size = anchors.len();
            assert!((1..=2).contains(&size), "wisp cluster {id} size {size}");
        }
        // Bounds realised over the canonical sample: 8–28 mm, 0.045–0.13 mm,
        // 3–6 segments, exposure 0.58–0.86.
        assert!(lmin >= 0.008 && lmax <= 0.028, "wisp length {lmin}..{lmax}");
        assert!(
            lmax - lmin > 0.012,
            "wisp lengths not varied: {lmin}..{lmax}"
        );
        assert!(
            rmin >= 0.000045 && rmax <= 0.000130,
            "wisp radius {rmin}..{rmax}"
        );
        assert!(emin >= 0.58 && emax <= 0.86, "wisp exposure {emin}..{emax}");
        assert!(
            min_tilt >= 11.0 && max_tilt <= 56.0,
            "wisp tilt {min_tilt}..{max_tilt}"
        );
        // Deterministic static seed: sampling again from the same inputs is
        // identical (no time/pose input), and the layer is pose-attached like
        // the stubble (the existing pose test covers all three layers).
        let roots: Vec<Vec3> = hair
            .system
            .rods()
            .iter()
            .map(|rod| Vec3::from_array(rod.rest_positions()[0].map(|v| v as f32)))
            .collect();
        let rest_guides: Vec<&[[f64; 3]]> = hair
            .system
            .rods()
            .iter()
            .map(HairRod::rest_positions)
            .collect();
        let again = scalp::ScalpStubble::sample(
            asset.mesh.vertices(),
            asset.mesh.indices(),
            &roots,
            &rest_guides,
            &HairParameters::default(),
        );
        assert_eq!(again.wisp_stubs().len(), wisps.len());
        assert_eq!(
            format!("{:?}", again.wisp_stubs()),
            format!("{:?}", wisps),
            "wisp layer not deterministic"
        );
        assert_eq!(hair.scalp_stubble.wisp_candidates, again.wisp_candidates);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "round-44 escape-strand contract: bands, bounds, guide-follow, masks, moved guide"
    )]
    fn escape_strands_are_guide_attached_fine_and_masked() {
        use super::scalp::{ESCAPE_TARGET, guide_point_at};
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let mut hair = FemaleHair::new(asset.mesh.vertices(), asset.mesh.indices()).unwrap();
        let escape = hair.scalp_stubble.escape_stubs();
        assert_eq!(ESCAPE_TARGET, 1500);
        assert_eq!(escape.len(), ESCAPE_TARGET, "escape strand count");
        let (stub_verts, _) = hair.stubble_counts();
        let base = hair.ribbon_vertex_count(RibbonDetail::Full);
        let rest = hair.ribbons(Mat4::IDENTITY).unwrap();
        let guides: Vec<Guide<'_>> = (0..hair.system.rods().len())
            .map(|i| hair.guide(i))
            .collect();
        let scalp = scalp_frame(&guides);
        let mut band_counts = [0usize; 3];
        let mut tmin = [f32::INFINITY; 3];
        let mut tmax = [f32::NEG_INFINITY; 3];
        let mut lmin = f32::INFINITY;
        let mut lmax = 0.0f32;
        let mut rmin = f32::INFINITY;
        let mut rmax = 0.0f32;
        let mut emin = f32::INFINITY;
        let mut emax = 0.0f32;
        let escape_verts: usize = escape.iter().map(|s| 2 * (s.segments as usize + 1)).sum();
        let tuft_verts: usize = hair
            .scalp_stubble
            .tuft_stubs()
            .iter()
            .map(|s| 2 * (s.segments as usize + 1))
            .sum();
        // Round-67/69: root micro-tufts + frizz are appended after escape.
        let frizz_verts: usize = hair
            .scalp_stubble
            .frizz_stubs()
            .iter()
            .map(|s| 2 * (s.segments as usize + 1))
            .sum();
        let escape_base = base + stub_verts - tuft_verts - frizz_verts - escape_verts;
        let mut at = escape_base;
        let mut eye_hits = 0usize;
        let mut neck_hits = 0usize;
        let mut not_root = 0usize;
        for stub in escape {
            assert!(
                (0.25..=0.98).contains(&stub.attach_t),
                "escape attach_t {} outside 0.25..=0.98",
                stub.attach_t
            );
            assert!((stub.guide as usize) < hair.system.rods().len());
            let guide = hair.guide(stub.guide as usize);
            let cat = ((stub.candidate - 3_000_000) / 100_000) as usize;
            assert!(cat < 3, "escape candidate id {}", stub.candidate);
            let arc: f32 = guide
                .bind
                .windows(2)
                .map(|w| {
                    Vec3::from_array(w[0].map(|v| v as f32))
                        .distance(Vec3::from_array(w[1].map(|v| v as f32)))
                })
                .sum();
            let arc_min = if cat == 0 { 0.04 } else { 0.16 };
            assert!(
                arc >= arc_min,
                "escape anchor on short guide: arc {arc} cat {cat}"
            );
            let root_rest = Vec3::from_array(guide.bind[0].map(|v| v as f32));
            // The mesh interpolates the CURRENT solved guide polyline (which
            // can differ slightly from rest after settle/contacts), not bind.
            let guide_point = guide_point_at(guide.solved.positions(), stub.attach_t);
            let anchor = guide_point + scalp * stub.offset;
            // Mesh root vertex at this stub's first station matches the SOLVED
            // GUIDE POINT at attach_t (+ scalp-rotated offset), not the root.
            let root_vertex = Vec3::from_array(rest.vertices()[at].position);
            assert!(
                (root_vertex - anchor).length() < 2e-4,
                "escape root not at guide point: {:?} vs {:?} (t={})",
                root_vertex,
                anchor,
                stub.attach_t
            );
            at += 2 * (stub.segments as usize + 1);
            if stub.attach_t >= 0.4 {
                not_root += 1;
                assert!(
                    guide_point.distance(root_rest) > 0.015,
                    "escape t={} barely off the root",
                    stub.attach_t
                );
                assert!(
                    (anchor - (root_rest + scalp * stub.offset)).length() > 0.01,
                    "escape anchor still root-attached at t={}",
                    stub.attach_t
                );
            }
            band_counts[cat] += 1;
            tmin[cat] = tmin[cat].min(stub.attach_t);
            tmax[cat] = tmax[cat].max(stub.attach_t);
            if cat == 0 {
                assert!(
                    root_rest.z > 0.045 && root_rest.y > 0.78,
                    "front/fringe escape on non-front root {root_rest:?}"
                );
            }
            assert!(stub.cluster == 0 && stub.cluster_size == 1);
            assert!(
                stub.length.is_finite() && (0.015..=0.045).contains(&stub.length),
                "escape length {}",
                stub.length
            );
            assert!(
                stub.radius.is_finite() && (0.00004..=0.00011).contains(&stub.radius),
                "escape radius {}",
                stub.radius
            );
            assert!(
                (3..=6).contains(&stub.segments),
                "escape segments {}",
                stub.segments
            );
            assert!(
                (0.55..=0.85).contains(&stub.exposure),
                "escape exposure {}",
                stub.exposure
            );
            let (bend_cap, sag_lo, sag_hi) = if cat == 0 {
                (0.56, 0.04, 0.12)
            } else {
                (0.71, 0.10, 0.26)
            };
            assert!(
                (0.25..=bend_cap).contains(&stub.bend),
                "escape bend {} cat {cat}",
                stub.bend
            );
            assert!(
                (-0.8..=0.8).contains(&stub.curl),
                "escape curl {}",
                stub.curl
            );
            assert!(
                (sag_lo..=sag_hi).contains(&stub.sag),
                "escape sag {} cat {cat}",
                stub.sag
            );
            let tilt = stub
                .dir
                .dot(stub.normal)
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees();
            assert!((14.0..=56.0).contains(&tilt), "escape tilt {tilt}");
            assert!(stub.dir.dot(stub.normal) > 0.0);
            assert!(stub.pigment.iter().sum::<f32>() < 1.2);
            lmin = lmin.min(stub.length);
            lmax = lmax.max(stub.length);
            rmin = rmin.min(stub.radius);
            rmax = rmax.max(stub.radius);
            emin = emin.min(stub.exposure);
            emax = emax.max(stub.exposure);
            // Rest tip from the same station formula as `samples` (identity
            // pose): must not enter the eye/nostril or front-neck boxes.
            let dir = scalp * stub.dir;
            let sweep = scalp * stub.sweep;
            let side = scalp * stub.side;
            let normal = scalp * stub.normal;
            let l = stub.length;
            let tip = anchor
                + dir * l
                + (sweep * stub.bend + normal * 0.10) * (l * 0.5)
                + side * (stub.curl * l * 0.22)
                + Vec3::new(0.0, -1.0, 0.0) * (l * stub.sag);
            for point in [anchor, tip] {
                // No eye, nostril or mouth poke. Forehead/hairline fringe above
                // the brow is allowed (anchors at y~0.80–0.81, z~0.09–0.10).
                let eye = point.y > 0.780
                    && point.y < 0.803
                    && point.z > 0.100
                    && point.x.abs() > 0.016
                    && point.x.abs() < 0.056;
                let nose =
                    point.y > 0.755 && point.y < 0.787 && point.z > 0.108 && point.x.abs() < 0.030;
                let mouth =
                    point.y > 0.735 && point.y < 0.758 && point.z > 0.105 && point.x.abs() < 0.028;
                if eye || nose || mouth {
                    eye_hits += 1;
                }
                if point.y > 0.700 && point.y < 0.770 && point.z > 0.015 && point.x.abs() < 0.030 {
                    neck_hits += 1;
                }
            }
        }
        assert_eq!(
            at,
            base + stub_verts - tuft_verts - frizz_verts,
            "escape stations cover stubble prefix (root tufts + frizz trail escape)"
        );
        assert_eq!(band_counts, [500, 500, 500], "escape band counts");
        assert!(tmax[0] - tmin[0] > 0.30, "front t range too narrow");
        assert!(tmax[1] - tmin[1] > 0.25, "mid t range too narrow");
        assert!(
            tmin[0] >= 0.25 && tmax[0] <= 0.75,
            "front t {:?}..{:?}",
            tmin[0],
            tmax[0]
        );
        assert!(
            tmin[1] >= 0.40 && tmax[1] <= 0.80,
            "mid t {:?}..{:?}",
            tmin[1],
            tmax[1]
        );
        assert!(
            tmin[2] >= 0.80 && tmax[2] <= 0.98,
            "ends t {:?}..{:?}",
            tmin[2],
            tmax[2]
        );
        assert!(tmax[2] - tmin[2] > 0.10, "ends t range too narrow");
        assert!(
            not_root > 1000,
            "too few non-root escape anchors: {not_root}"
        );
        assert!(lmin >= 0.015 && lmax <= 0.045 && lmax - lmin > 0.02);
        assert!(rmin >= 0.00004 && rmax <= 0.00011 && rmax - rmin > 0.00004);
        assert!(emin >= 0.55 && emax <= 0.85);
        assert_eq!(
            eye_hits, 0,
            "escape strands in eye/nostril/mouth box: {eye_hits}"
        );
        assert_eq!(
            neck_hits, 0,
            "escape strands in front-neck box: {neck_hits}"
        );
        // Deterministic static seed: resampling is identical.
        let roots: Vec<Vec3> = hair
            .system
            .rods()
            .iter()
            .map(|rod| Vec3::from_array(rod.rest_positions()[0].map(|v| v as f32)))
            .collect();
        let rest_guides: Vec<&[[f64; 3]]> = hair
            .system
            .rods()
            .iter()
            .map(HairRod::rest_positions)
            .collect();
        let again = scalp::ScalpStubble::sample(
            asset.mesh.vertices(),
            asset.mesh.indices(),
            &roots,
            &rest_guides,
            &HairParameters::default(),
        );
        assert_eq!(
            format!("{:?}", again.escape_stubs()),
            format!("{:?}", escape),
            "escape layer not deterministic"
        );
        // Moved-guide test: shift the solved mid/end nodes of the guide carrying
        // a late escape strand (same root, same pose) via a kinematic checkpoint;
        // re-emit: the strand root follows the guide point, the root stays put.
        let (g, t) = escape
            .iter()
            .find(|s| s.attach_t > 0.85 && (s.guide as usize) < hair.system.rods().len())
            .map(|s| (s.guide as usize, s.attach_t))
            .expect("no late escape strand");
        let moved_stubs: Vec<(usize, f32, Vec3)> = escape
            .iter()
            .filter(|s| s.guide as usize == g && s.attach_t > 0.55)
            .map(|s| (s.guide as usize, s.attach_t, s.offset))
            .collect();
        assert!(moved_stubs.len() >= 2, "too few escape stubs on guide {g}");
        let root_before = Vec3::from_array(hair.system.rods()[g].positions()[0].map(|v| v as f32));
        let mut cp = serde_json::to_value(hair.system.kinematic_checkpoint()).unwrap();
        let delta = [0.035f64, 0.012, -0.022];
        let positions = cp["rods"][g]["positions"].as_array_mut().unwrap();
        let count = positions.len();
        for p in positions.iter_mut().skip(6) {
            p[0] = (p[0].as_f64().unwrap() + delta[0]).into();
            p[1] = (p[1].as_f64().unwrap() + delta[1]).into();
            p[2] = (p[2].as_f64().unwrap() + delta[2]).into();
        }
        assert!(count >= 21);
        let cp: physics::hair::HairSystemCheckpoint = serde_json::from_value(cp).unwrap();
        hair.system.restore_kinematic_checkpoint(cp).unwrap();
        let moved_guide = hair.ribbons(Mat4::IDENTITY).unwrap();
        let _ = (root_before, t);
        let solved = hair.system.rods()[g].positions();
        let moved_root = Vec3::from_array(solved[0].map(|v| v as f32));
        for (stub_index, stub) in escape.iter().enumerate() {
            if stub.guide as usize != g {
                continue;
            }
            let mut at = escape_base;
            for prev in &escape[..stub_index] {
                at += 2 * (prev.segments as usize + 1);
            }
            let actual = Vec3::from_array(moved_guide.vertices()[at].position);
            let expected = guide_point_at(solved, stub.attach_t) + scalp * stub.offset;
            assert!(
                (actual - expected).length() < 2e-4,
                "moved-guide escape strand {stub_index} did not follow guide at t={}: {:?} vs {:?}",
                stub.attach_t,
                actual,
                expected
            );
            if moved_stubs.iter().any(|&(_, mt, _)| mt == stub.attach_t) {
                let old = Vec3::from_array(rest.vertices()[at].position);
                assert!(
                    (actual - old).length() > 0.003,
                    "moved-guide strand {stub_index} did not move (t={})",
                    stub.attach_t
                );
                assert!(
                    (actual - (moved_root + scalp * stub.offset)).length() > 0.01,
                    "moved-guide strand {stub_index} stayed root-attached"
                );
            }
        }
        // Two poses after the guide move: pose transforms guide point + offset.
        let pose =
            Mat4::from_rotation_y(0.28) * Mat4::from_translation(Vec3::new(0.03, -0.02, 0.02));
        let posed = hair.ribbons(pose).unwrap();
        for (stub_index, stub) in escape.iter().enumerate() {
            if stub.guide as usize != g || stub.attach_t < 0.6 {
                continue;
            }
            let mut at = escape_base;
            for prev in &escape[..stub_index] {
                at += 2 * (prev.segments as usize + 1);
            }
            let actual = Vec3::from_array(posed.vertices()[at].position);
            let expected =
                pose.transform_point3(guide_point_at(solved, stub.attach_t) + scalp * stub.offset);
            assert!(
                (actual - expected).length() < 2e-4,
                "posed escape strand {stub_index} detached from moved guide"
            );
        }
        // Synthetic moved polyline: same root, different bend -> t>0 point moves
        // by the guide displacement; t=0 stays at the root.
        let a: Vec<[f64; 3]> = (0..21).map(|i| [0.0, -0.02 * i as f64, 0.0]).collect();
        let b: Vec<[f64; 3]> = (0..21)
            .map(|i| [0.03 * (i as f64 / 20.0).powi(2), -0.02 * i as f64, 0.0])
            .collect();
        assert_eq!(guide_point_at(&a, 0.0), guide_point_at(&b, 0.0));
        let off = Vec3::new(0.001, 0.0, 0.0);
        let straight = guide_point_at(&a, 0.9) + off;
        let bent = guide_point_at(&b, 0.9) + off;
        assert!(
            bent.distance(straight) > 0.02,
            "moved guide point did not move"
        );
        assert!((bent - guide_point_at(&b, 0.0)).length() > 0.15);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "round-46 fringe contract: count, layers, bounds, root attach, strict mask boxes, determinism"
    )]
    fn feathered_fringe_is_long_layered_masked_and_attached() {
        use super::scalp::FRINGE_TARGET;
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let hair = FemaleHair::new(asset.mesh.vertices(), asset.mesh.indices()).unwrap();
        let fringe = hair.scalp_stubble.fringe_stubs();
        assert_eq!(FRINGE_TARGET, 1000);
        assert!((700..=1000).contains(&fringe.len()));
        assert!((998..=1000).contains(&fringe.len()), "fringe strand count");
        let (stub_verts, _) = hair.stubble_counts();
        let base = hair.ribbon_vertex_count(RibbonDetail::Full);
        let rest = hair.ribbons(Mat4::IDENTITY).unwrap();
        let guides: Vec<Guide<'_>> = (0..hair.system.rods().len())
            .map(|i| hair.guide(i))
            .collect();
        let scalp = scalp_frame(&guides);
        let fringe_verts: usize = fringe.iter().map(|s| 2 * (s.segments as usize + 1)).sum();
        let escape_verts: usize = hair
            .scalp_stubble
            .escape_stubs()
            .iter()
            .map(|s| 2 * (s.segments as usize + 1))
            .sum();
        let halo_verts: usize = hair
            .scalp_stubble
            .halo_stubs()
            .iter()
            .map(|s| 2 * (s.segments as usize + 1))
            .sum();
        let tuft_verts: usize = hair
            .scalp_stubble
            .tuft_stubs()
            .iter()
            .map(|s| 2 * (s.segments as usize + 1))
            .sum();
        // Order: stubs, baby, wisps, fringe, halo, escape, root tufts -> fringe starts
        // after the first three layers (before halo + trailing escape + tufts).
        let frizz_verts: usize = hair
            .scalp_stubble
            .frizz_stubs()
            .iter()
            .map(|s| 2 * (s.segments as usize + 1))
            .sum();
        let fringe_base =
            base + stub_verts - tuft_verts - frizz_verts - fringe_verts - escape_verts - halo_verts;
        let mut at = fringe_base;
        let mut lens = Vec::with_capacity(fringe.len());
        let mut rad_min = f32::INFINITY;
        let mut rad_max = 0.0f32;
        let mut seg_hist = [0usize; 4];
        let mut clusters = [0usize; 4];
        let mut candidates = std::collections::BTreeSet::new();
        let mut x_min = f32::INFINITY;
        let mut x_max = 0.0f32;
        let mut rel_temple = 0usize;
        for stub in fringe {
            assert_eq!(stub.attach_t, 0.0, "fringe is root-anchored");
            let guide = hair.guide(stub.guide as usize);
            let root = Vec3::from_array(guide.solved.positions()[0].map(|v| v as f32));
            let anchor = root + scalp * stub.offset;
            let mv = Vec3::from_array(rest.vertices()[at].position);
            assert!(
                (mv - anchor).length() < 2e-4,
                "fringe root detached: {mv:?} vs {anchor:?}"
            );
            at += 2 * (stub.segments as usize + 1);
            assert!(
                scalp::is_scalp_point(anchor, stub.normal),
                "fringe anchor outside scalp: {anchor:?}"
            );
            let ax = anchor.x.abs();
            x_min = x_min.min(anchor.x);
            x_max = x_max.max(anchor.x);
            if ax > 0.06 {
                rel_temple += 1;
            }
            assert!(
                anchor.y > 0.765 && anchor.y < 0.803,
                "fringe anchor y {}",
                anchor.y
            );
            assert!(
                anchor.z > 0.025 && anchor.z < 0.115,
                "fringe anchor z {}",
                anchor.z
            );
            assert!(ax <= 0.072, "fringe anchor x {ax}");
            assert!(
                stub.length.is_finite() && (0.025..=0.060).contains(&stub.length),
                "fringe length {}",
                stub.length
            );
            assert!(
                stub.radius.is_finite() && (0.000045..=0.000110).contains(&stub.radius),
                "fringe radius {}",
                stub.radius
            );
            assert!(
                (4..=7).contains(&stub.segments),
                "fringe segments {}",
                stub.segments
            );
            assert!(
                (0.62..=0.90).contains(&stub.exposure),
                "fringe exposure {}",
                stub.exposure
            );
            assert!(
                (0.26..=0.71).contains(&stub.bend),
                "fringe bend {}",
                stub.bend
            );
            assert!(
                (-1.0..=1.0).contains(&stub.curl),
                "fringe curl {}",
                stub.curl
            );
            assert!((0.08..=0.38).contains(&stub.sag), "fringe sag {}", stub.sag);
            let tilt = stub
                .dir
                .dot(stub.normal)
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees();
            assert!((59.0..=85.0).contains(&tilt), "fringe tilt {tilt}");
            assert!(stub.dir.dot(stub.normal) > 0.0);
            assert!(
                stub.pigment
                    .iter()
                    .all(|c| c.is_finite() && (0.0..=1.0).contains(c))
                    && stub.pigment.iter().sum::<f32>() < 1.2
            );
            assert!(
                (2..=3).contains(&stub.cluster_size),
                "fringe cluster_size {}",
                stub.cluster_size
            );
            assert!(stub.cluster < stub.cluster_size);
            assert!(stub.candidate >= 4_000_000, "fringe candidate id");
            candidates.insert(stub.candidate);
            clusters[stub.cluster_size as usize] += 1;
            seg_hist[stub.segments as usize - 4] += 1;
            lens.push(stub.length);
            rad_min = rad_min.min(stub.radius);
            rad_max = rad_max.max(stub.radius);
            // All stations (not just anchor/tip) must stay out of the eye,
            // nostril, mouth, ear and neck boxes; forehead/temple only.
            let dir = scalp * stub.dir;
            let sweep = scalp * stub.sweep;
            let side = scalp * stub.side;
            let normal = scalp * stub.normal;
            let l = stub.length;
            for j in 0..=stub.segments as usize {
                let t = j as f32 / stub.segments as f32;
                let p = anchor
                    + dir * (l * t)
                    + (sweep * stub.bend + normal * 0.10) * (l * 0.5 * t * t)
                    + side * (stub.curl * l * 0.22 * t * t)
                    + Vec3::new(0.0, -1.0, 0.0) * (l * stub.sag * t * t);
                let px = p.x.abs();
                let eye = p.y > 0.698 && p.y < 0.727 && p.z > 0.105 && px > 0.018 && px < 0.048;
                let nose = p.y > 0.665 && p.y < 0.700 && p.z > 0.125 && px < 0.030;
                let mouth = p.y > 0.635 && p.y < 0.665 && p.z > 0.115 && px < 0.032;
                let ear = px > 0.062 && p.y > 0.695 && p.y < 0.745 && p.z > -0.015 && p.z < 0.025;
                let neck = p.y < 0.700 && px < 0.045 && p.z > 0.020;
                assert!(!eye, "fringe station on eye box: {p:?} (t={t})");
                assert!(!nose, "fringe station on nostril box: {p:?} (t={t})");
                assert!(!mouth, "fringe station on mouth box: {p:?} (t={t})");
                assert!(!ear, "fringe station on ear box: {p:?} (t={t})");
                assert!(!neck, "fringe station on neck box: {p:?} (t={t})");
                assert!(p.y >= 0.690, "fringe station too low: {p:?}");
            }
        }
        assert_eq!(
            at,
            fringe_base + fringe_verts,
            "fringe stations cover the fringe prefix"
        );
        assert_eq!(
            fringe_base + fringe_verts + halo_verts + escape_verts + tuft_verts + frizz_verts,
            base + stub_verts,
            "fringe + halo + escape (+ root tufts + frizz) cover the stubble suffix"
        );
        let lmin = lens.iter().copied().fold(f32::INFINITY, f32::min);
        let lmax = lens.iter().copied().fold(0.0f32, f32::max);
        assert!(
            lmax - lmin > 0.025,
            "fringe lengths not layered: {lmin}..{lmax}"
        );
        let short = lens.iter().filter(|&&l| l < 0.035).count();
        let long = lens.iter().filter(|&&l| l > 0.050).count();
        assert!(
            short > 100 && long > 100,
            "layered length mix short {short} long {long}"
        );
        assert!(rad_min >= 0.000045 && rad_max <= 0.000110);
        assert!(
            seg_hist.iter().all(|&n| n > 0),
            "fringe segments mix {seg_hist:?}"
        );
        assert!(clusters[2] > 0 && clusters[3] > 0, "fringe cluster mix");
        assert_eq!(candidates.len(), hair.scalp_stubble.fringe_candidates);
        assert_eq!(
            clusters[2] + clusters[3],
            fringe.len(),
            "all fringe stubs belong to 2–3 strand clusters"
        );
        assert_eq!(
            candidates.len(),
            clusters[2] / 2 + clusters[3] / 3,
            "one candidate per fringe cluster"
        );
        assert!(
            x_min < -0.05 && x_max > 0.05,
            "fringe anchors not on both sides"
        );
        assert!(
            rel_temple > 50 && rel_temple < 300,
            "temple fringe {rel_temple}"
        );
        let roots: Vec<Vec3> = hair
            .system
            .rods()
            .iter()
            .map(|rod| Vec3::from_array(rod.rest_positions()[0].map(|v| v as f32)))
            .collect();
        let rest_guides: Vec<&[[f64; 3]]> = hair
            .system
            .rods()
            .iter()
            .map(HairRod::rest_positions)
            .collect();
        let again = scalp::ScalpStubble::sample(
            asset.mesh.vertices(),
            asset.mesh.indices(),
            &roots,
            &rest_guides,
            &HairParameters::default(),
        );
        assert_eq!(
            format!("{:?}", again.fringe_stubs()),
            format!("{:?}", fringe),
            "fringe layer not deterministic"
        );
        assert_eq!(
            again.fringe_candidates,
            hair.scalp_stubble.fringe_candidates
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "round-47 halo contract: count, bounds, guide-follow, masks, gentle arcs, determinism"
    )]
    fn fine_halo_is_short_gentle_guide_attached_and_masked() {
        use super::scalp::{HALO_TARGET, guide_point_at};
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let hair = FemaleHair::new(asset.mesh.vertices(), asset.mesh.indices()).unwrap();
        let halo = hair.scalp_stubble.halo_stubs();
        assert_eq!(HALO_TARGET, 900);
        assert!((700..=1200).contains(&halo.len()));
        assert_eq!(halo.len(), 900, "halo strand count");
        let (stub_verts, _) = hair.stubble_counts();
        let base = hair.ribbon_vertex_count(RibbonDetail::Full);
        let rest = hair.ribbons(Mat4::IDENTITY).unwrap();
        let guides: Vec<Guide<'_>> = (0..hair.system.rods().len())
            .map(|i| hair.guide(i))
            .collect();
        let scalp = scalp_frame(&guides);
        let halo_verts: usize = halo.iter().map(|s| 2 * (s.segments as usize + 1)).sum();
        let escape_verts: usize = hair
            .scalp_stubble
            .escape_stubs()
            .iter()
            .map(|s| 2 * (s.segments as usize + 1))
            .sum();
        let tuft_verts: usize = hair
            .scalp_stubble
            .tuft_stubs()
            .iter()
            .map(|s| 2 * (s.segments as usize + 1))
            .sum();
        // Order: stubs, baby, wisps, fringe, halo, escape, root tufts.
        let frizz_verts: usize = hair
            .scalp_stubble
            .frizz_stubs()
            .iter()
            .map(|s| 2 * (s.segments as usize + 1))
            .sum();
        let halo_base = base + stub_verts - tuft_verts - frizz_verts - halo_verts - escape_verts;
        let mut at = halo_base;
        let mut tmin = f32::INFINITY;
        let mut tmax = 0.0f32;
        let mut lmin = f32::INFINITY;
        let mut lmax = 0.0f32;
        let mut rmin = f32::INFINITY;
        let mut rmax = 0.0f32;
        let mut emin = f32::INFINITY;
        let mut emax = 0.0f32;
        let mut back = 0usize;
        let mut side = 0usize;
        let mut ends = 0usize;
        let mut max_turn = 0.0f32;
        let mut ids = std::collections::BTreeSet::new();
        let mut segs = [0usize; 3];
        for stub in halo {
            assert!(
                (0.50..=0.98).contains(&stub.attach_t),
                "halo attach_t {}",
                stub.attach_t
            );
            assert_eq!(stub.cluster, 0);
            assert_eq!(stub.cluster_size, 1);
            assert!(stub.candidate >= 5_000_000);
            ids.insert(stub.candidate);
            let guide = hair.guide(stub.guide as usize);
            let anchor =
                guide_point_at(guide.solved.positions(), stub.attach_t) + scalp * stub.offset;
            let mv = Vec3::from_array(rest.vertices()[at].position);
            assert!(
                (mv - anchor).length() < 2e-4,
                "halo root detached from guide point: {:?} vs {:?} (t={})",
                mv,
                anchor,
                stub.attach_t
            );
            at += 2 * (stub.segments as usize + 1);
            // Outer/back/side lengths & ends only: no front/top-face anchors.
            let ax = anchor.x.abs();
            assert!(
                anchor.z < 0.060 || ax > 0.045,
                "halo anchor on front/top: {anchor:?}"
            );
            assert!(anchor.y >= 0.575, "halo anchor too low: {anchor:?}");
            if anchor.z < 0.01 {
                back += 1;
            }
            if ax > 0.05 {
                side += 1;
            }
            if stub.attach_t > 0.80 {
                ends += 1;
            }
            assert!(stub.length.is_finite() && (0.005..=0.028).contains(&stub.length));
            assert!(stub.radius.is_finite() && (0.00003..=0.00008).contains(&stub.radius));
            assert!((2..=4).contains(&stub.segments));
            assert!((0.70..=0.95).contains(&stub.exposure));
            assert!((0.10..=0.35).contains(&stub.bend));
            assert!((-0.35..=0.35).contains(&stub.curl));
            assert!((0.02..=0.10).contains(&stub.sag));
            let tilt = stub
                .dir
                .dot(stub.normal)
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees();
            assert!((28.0..=67.0).contains(&tilt), "halo tilt {tilt}");
            assert!(stub.dir.dot(stub.normal) > 0.0);
            assert!(
                stub.sweep.y > 0.05,
                "halo not swept up/outward: {:?}",
                stub.sweep
            );
            assert!(
                stub.pigment
                    .iter()
                    .all(|c| c.is_finite() && (0.0..=1.0).contains(c))
                    && stub.pigment.iter().sum::<f32>() < 1.2
            );
            tmin = tmin.min(stub.attach_t);
            tmax = tmax.max(stub.attach_t);
            lmin = lmin.min(stub.length);
            lmax = lmax.max(stub.length);
            rmin = rmin.min(stub.radius);
            rmax = rmax.max(stub.radius);
            emin = emin.min(stub.exposure);
            emax = emax.max(stub.exposure);
            segs[stub.segments as usize - 2] += 1;
            // Gentle arc (no loop): stations turn only a few degrees. All
            // stations must stay out of eye/nostril/mouth/ear/neck boxes.
            let dir = scalp * stub.dir;
            let sweep = scalp * stub.sweep;
            let side_v = scalp * stub.side;
            let normal = scalp * stub.normal;
            let l = stub.length;
            let mut pts = Vec::new();
            for j in 0..=stub.segments as usize {
                let t = j as f32 / stub.segments as f32;
                let p = anchor
                    + dir * (l * t)
                    + (sweep * stub.bend + normal * 0.10) * (l * 0.5 * t * t)
                    + side_v * (stub.curl * l * 0.22 * t * t)
                    + Vec3::new(0.0, -1.0, 0.0) * (l * stub.sag * t * t);
                let px = p.x.abs();
                let eye = p.y > 0.698 && p.y < 0.727 && p.z > 0.105 && px > 0.018 && px < 0.048;
                let nose = p.y > 0.665 && p.y < 0.700 && p.z > 0.125 && px < 0.030;
                let mouth = p.y > 0.635 && p.y < 0.665 && p.z > 0.115 && px < 0.032;
                let ear = px > 0.062 && p.y > 0.695 && p.y < 0.745 && p.z > -0.015 && p.z < 0.025;
                let neck = p.y < 0.700 && px < 0.045 && p.z > 0.020;
                assert!(!eye, "halo station on eye box: {p:?}");
                assert!(!nose, "halo station on nostril box: {p:?}");
                assert!(!mouth, "halo station on mouth box: {p:?}");
                assert!(!ear, "halo station on ear box: {p:?}");
                assert!(!neck, "halo station on neck box: {p:?}");
                assert!(p.y >= 0.55, "halo station too low: {p:?}");
                pts.push(p);
            }
            let mut turn = 0f32;
            let mut prev: Option<Vec3> = None;
            for w in pts.windows(2) {
                let d = (w[1] - w[0]).normalize_or_zero();
                if let Some(pd) = prev {
                    turn += pd.dot(d).clamp(-1.0, 1.0).acos();
                }
                prev = Some(d);
            }
            let deg = turn.to_degrees();
            assert!(deg < 45.0, "halo strand loops (turn {deg}°)");
            max_turn = max_turn.max(deg);
        }
        assert_eq!(at, halo_base + halo_verts);
        assert_eq!(
            halo_base + halo_verts + escape_verts + tuft_verts + frizz_verts,
            base + stub_verts
        );
        assert!(tmin >= 0.50 && tmax <= 0.98 && tmax - tmin > 0.35);
        assert!(lmin >= 0.005 && lmax <= 0.028 && lmax - lmin > 0.015);
        assert!(rmin >= 0.00003 && rmax <= 0.00008 && rmax - rmin > 0.00003);
        assert!(emin >= 0.70 && emax <= 0.95);
        assert!(segs.iter().all(|&n| n > 50), "halo segment mix {segs:?}");
        assert!(
            back > 30 && side > 300 && ends > 150,
            "halo regions back {back} side {side} ends {ends}"
        );
        assert_eq!(ids.len(), halo.len(), "halo candidate ids not unique");
        // Deterministic static seed.
        let roots: Vec<Vec3> = hair
            .system
            .rods()
            .iter()
            .map(|rod| Vec3::from_array(rod.rest_positions()[0].map(|v| v as f32)))
            .collect();
        let rest_guides: Vec<&[[f64; 3]]> = hair
            .system
            .rods()
            .iter()
            .map(HairRod::rest_positions)
            .collect();
        let again = scalp::ScalpStubble::sample(
            asset.mesh.vertices(),
            asset.mesh.indices(),
            &roots,
            &rest_guides,
            &HairParameters::default(),
        );
        assert_eq!(
            format!("{:?}", again.halo_stubs()),
            format!("{:?}", halo),
            "halo layer not deterministic"
        );
    }

    #[test]
    fn flyaway_weights_are_disabled_at_zero_and_bounded() {
        use crate::hair_parameters::HairParameters;
        let neutral = HairParameters::default();
        for guide in 0..40 {
            for strip in 0..STRIPS {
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
            for strip in 0..STRIPS {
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
            for strip in 0..STRIPS {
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
        assert!(
            (0.012..=0.12).contains(&trim),
            "long trim {trim} outside 1.2–12%"
        );
        assert!(
            split_tip_trim(7, 13, 0.8, false) > trim,
            "flyaway trim should be longer"
        );
        // Round-37 tamed bounds: short 1.0–8.0%, long 1.2–11.7%, flyaway ×1.55
        // (max ~18.1%); the 0.22 safety cap is never reached.
        for (guide, fibre) in [(0usize, 0usize), (3, 7), (41, 23), (90, 59)] {
            for short in [false, true] {
                for flyaway in [0.0f32, 0.5, 1.0] {
                    let trim = split_tip_trim(guide, fibre, flyaway, short);
                    assert!(trim >= 0.010 && trim <= 0.22, "trim {trim}");
                    assert!(trim <= if short { 0.081 * 1.56 } else { 0.117 * 1.56 });
                }
            }
        }
        // Tip width variation is now ±19% (was ±31%) and unity at t <= 0.68.
        for guide in 0..20usize {
            for fibre in 0..48usize {
                assert_eq!(tip_width_variation(guide, fibre, 0.0), 1.0);
                assert_eq!(tip_width_variation(guide, fibre, 0.68), 1.0);
                for step in 0..=10 {
                    let w = tip_width_variation(guide, fibre, 0.68 + 0.32 * step as f32 / 10.0);
                    assert!((0.81..=1.19).contains(&w), "tip width factor {w}");
                }
            }
        }
        shorten_tip(&mut line, trim);
        assert_eq!(line[0], Vec3::ZERO, "root must stay pinned");
        assert!(line.iter().all(|p| p.is_finite()));
        // Distal part shrinks; early nodes stay on the original line.
        assert_eq!(line[10], Vec3::Y * 10.);
        assert!(line[20].y < before.y);
        assert!(line.windows(2).all(|p| p[0].y <= p[1].y));
        // Round-38 soft tip alpha fade: 1 until 0.90, monotone to 0.15 at the
        // tip; the last 10% is the only region affected.
        assert_eq!(tip_alpha_fade(0.0), 1.0);
        assert_eq!(tip_alpha_fade(0.90), 1.0);
        let mut prev = 1.0f32;
        for step in 0..=20 {
            let a = 0.90 + 0.10 * step as f32 / 20.0;
            let v = tip_alpha_fade(a);
            assert!((0.149..=1.0).contains(&v), "tip alpha {v}");
            assert!(v <= prev + 1e-6, "tip alpha not monotone at {a}");
            prev = v;
        }
        assert!((tip_alpha_fade(1.0) - 0.15).abs() < 1e-5);
        assert!((tip_alpha_fade(0.95) - 0.575).abs() < 1e-5);
        // Flyaway curl is pinned at the root, finite and bounded by amplitude.
        let mut strand: Vec<_> = (0..=20).map(|i| Vec3::Y * (i as f32 * 0.01)).collect();
        flyaway_curl(&mut strand, Vec3::X, Vec3::Z, 0.02, 0.3, 1.2);
        assert_eq!(strand[0], Vec3::ZERO);
        assert!(strand.iter().all(|p| p.is_finite()));
        let max_x = strand.iter().map(|p| p.x.abs()).fold(0.0f32, f32::max);
        assert!(max_x > 0.002 && max_x <= 0.03, "flyaway excursion {max_x}");
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one test covers root feathering, tip variation, flyaways and bounds together"
    )]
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
        let strips = STRIPS;
        let (stub_verts, stub_indices) = hair.stubble_counts();
        let (fray_verts, fray_indices) = hair.fray_counts(RibbonDetail::Full);
        assert!(
            stub_verts > 0 && stub_indices > 0,
            "no scalp stubble geometry"
        );
        assert!(fray_verts > 0 && fray_indices > 0, "no tip-fray geometry");
        assert_eq!(
            mesh.vertices().len(),
            guides * strips * span + fray_verts + stub_verts,
            "guide ribbons + tip-fray + stubble vertices"
        );
        assert_eq!(
            mesh.indices().len(),
            guides * strips * 40 * 6 + fray_indices + stub_indices,
            "guide ribbon + tip-fray + stubble indices"
        );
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
        let (fly_stub_verts, _) = fly_hair.stubble_counts();
        let (fly_fray_verts, _) = fly_hair.fray_counts(RibbonDetail::Full);
        assert_eq!(
            fly_pos.len(),
            fly_guides * strips * span + fly_fray_verts + fly_stub_verts
        );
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

#[cfg(test)]
mod r60_tip_fray_tests {
    use super::*;

    fn default_hair() -> FemaleHair {
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        FemaleHair::new(asset.mesh.vertices(), asset.mesh.indices()).unwrap()
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn tip_fray_counts_deterministic_masks_and_finite_lengths() {
        let hair = default_hair();
        let (fv, fi) = hair.fray_counts(RibbonDetail::Full);
        let guides: Vec<_> = (0..hair.system.rods().len())
            .map(|i| hair.guide(i))
            .collect();
        let segs_n = tip_fray::segments(&guides, RibbonDetail::Full).len();
        println!(
            "R60 FRAY COUNT default: guides={} forks={} verts={} indices={}",
            guides.len(),
            segs_n,
            fv,
            fi
        );
        assert!(fv > 0 && fi > 0, "no tip-fray geometry");
        // Bounded light layer: well under the guide-ribbon vertex count.
        let guide_verts = hair.guide_vertex_count(RibbonDetail::Full);
        assert!(
            fv < guide_verts / 10,
            "tip-fray too heavy: {fv} vs {guide_verts}"
        );
        assert_eq!(
            hair.fray_counts(RibbonDetail::Full),
            (fv, fi),
            "fray counts not deterministic"
        );
        for detail in [
            RibbonDetail::Portrait,
            RibbonDetail::Figure,
            RibbonDetail::Distant,
            RibbonDetail::Tiny,
        ] {
            assert_eq!(
                hair.fray_counts(detail),
                (0, 0),
                "fray must be Full-LOD only"
            );
        }
        let mesh = hair.ribbons(Mat4::IDENTITY).unwrap();
        let (stub_verts, stub_indices) = hair.stubble_counts();
        let base = hair.ribbon_vertex_count(RibbonDetail::Full);
        assert_eq!(mesh.vertices().len(), base + stub_verts);
        assert_eq!(
            mesh.vertices().len(),
            hair.guide_vertex_count(RibbonDetail::Full) + fv + stub_verts
        );
        let guide_idx = hair.system.rods().len() * 60 * 40 * 6;
        assert_eq!(mesh.indices().len(), guide_idx + fi + stub_indices);
        // Determinism: rebuilding the same pose is identical, including fray data.
        let again = hair.ribbons(Mat4::IDENTITY).unwrap();
        assert_eq!(mesh.vertices(), again.vertices());
        assert_eq!(mesh.indices(), again.indices());
        // Fray vertices are the block between guides and stubble; Full LOD only.
        let fray_start = hair.guide_vertex_count(RibbonDetail::Full);
        let guides: Vec<_> = (0..hair.system.rods().len())
            .map(|i| hair.guide(i))
            .collect();
        // Plan-level checks: 1–3 forks (2–3 only on long >=0.30 m guides), 2–3
        // segments, hash-selected ~13% of strips on eligible hanging guides.
        let items = tip_fray::plan(&guides, RibbonDetail::Full);
        assert!(!items.is_empty());
        let mut eligible = 0usize;
        for rod in &guides {
            let tip = rod.bind.last().unwrap();
            let root = rod.bind.first().unwrap();
            let _ = root;
            let _ = tip;
            eligible += 0; // counted below from the same rule as plan()
        }
        let n = guides.len().max(1) as f32;
        let mut centroid = Vec3::ZERO;
        for rod in &guides {
            if let Some(p) = rod.bind.first() {
                centroid += Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
            }
        }
        centroid /= n;
        let mut rsum = 0.0f32;
        for rod in &guides {
            if let Some(p) = rod.bind.first() {
                rsum += Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32).distance(centroid);
            }
        }
        let root_radius = (rsum / n).max(1e-4);
        for rod in &guides {
            let tip = Vec3::from_array([0.0; 3]);
            let _ = tip;
            if let Some(p) = rod.bind.last() {
                let tp = Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
                if tip_fray::guide_len(rod) >= 0.11
                    && tp.distance(centroid) > 3.20 * root_radius
                    && tp.z <= -0.01
                {
                    eligible += 1;
                }
            }
        }
        assert!(eligible > 0, "no eligible hanging guides");
        let sel = items.len() as f32 / (eligible as f32 * 60.0);
        assert!(
            (0.09..=0.14).contains(&sel),
            "fray selection fraction {sel} not ~FRAY_SELECT({})",
            tip_fray::FRAY_SELECT
        );
        assert!((0.10..=0.13).contains(&tip_fray::FRAY_SELECT));
        let mut n_forks = [0usize; 4];
        for it in &items {
            let long = tip_fray::guide_len(&guides[it.guide]) >= 0.30;
            assert!(
                (1..=3).contains(&it.forks),
                "fork count {} out of 1..=3",
                it.forks
            );
            if long {
                assert!(
                    (2..=3).contains(&it.forks),
                    "long guide fork count {}",
                    it.forks
                );
            } else {
                assert!(
                    (1..=2).contains(&it.forks),
                    "short guide fork count {}",
                    it.forks
                );
            }
            for f in 0..it.forks as usize {
                assert!(
                    (2..=3).contains(&it.segs[f]),
                    "segment count {} out of 2..=3",
                    it.segs[f]
                );
            }
            n_forks[it.forks as usize] += 1;
            // Rule proof: every selected guide's tip is far outside the head and
            // behind the head plane (up-do/tie/front tips never selected).
            let tp = guides[it.guide].bind.last().unwrap();
            let tpv = Vec3::new(tp[0] as f32, tp[1] as f32, tp[2] as f32);
            assert!(tpv.distance(centroid) > 3.20 * root_radius);
            assert!(tpv.z <= -0.01);
        }
        assert!(n_forks[2] + n_forks[3] > 0, "expected 2–3 fork long tips");
        let segs = tip_fray::segments(&guides, RibbonDetail::Full);
        assert_eq!(
            segs.iter().map(|&n| 2 * (n as usize + 1)).sum::<usize>(),
            fv
        );
        assert_eq!(segs.iter().map(|&n| 6 * n as usize).sum::<usize>(), fi);
        assert!(
            segs.len() > 100,
            "expected many forked micro-fibres, got {}",
            segs.len()
        );
        let coords = mesh.explicit_material_coordinates().unwrap();
        let mut at = fray_start;
        let mut fibre_len_max = 0.0f32;
        for &n in &segs {
            assert!((2..=3).contains(&n), "fork segment count {n} out of 2..=3");
            let mut prev = Vec3::from_array(mesh.vertices()[at].position);
            for k in 0..=n as usize {
                let a = mesh.vertices()[at + 2 * k];
                let b = mesh.vertices()[at + 2 * k + 1];
                assert_eq!(
                    a.position, b.position,
                    "paired fray vertices must share a centre"
                );
                assert_eq!(a.uv[0], -7.0, "fray must keep the hair uv=-7 marker");
                assert!(
                    (0.85..=1.0).contains(&a.uv[1]),
                    "fray arc must be at the tip"
                );
                assert!((coords[at + 2 * k][1].abs() - 1.0).abs() < 1e-5);
                assert!((coords[at + 2 * k + 1][1].abs() - 1.0).abs() < 1e-5);
                assert!((0.5..=0.9).contains(&coords[at + 2 * k][2]));
                assert!(coords[at + 2 * k][0] < 0.0 && coords[at + 2 * k + 1][0] > 0.0);
                assert!(a.position.iter().all(|v| v.is_finite()));
                assert!((0.15..=1.0).contains(&a.color[3]));
                let p = Vec3::from_array(a.position);
                if k > 0 {
                    let step = p.distance(prev);
                    assert!(
                        step.is_finite() && step > 0.0 && step < 0.06,
                        "fray station step {step}"
                    );
                    fibre_len_max = fibre_len_max
                        .max(p.distance(Vec3::from_array(mesh.vertices()[at].position)));
                }
                prev = p;
            }
            at += 2 * (n as usize + 1);
        }
        assert_eq!(at, base, "fray walk must end at the stubble block");
        assert!(
            fibre_len_max <= 0.12,
            "fray length {fibre_len_max} exceeds 0.12 m"
        );
        assert!(
            fibre_len_max >= 0.01,
            "fray length {fibre_len_max} too short"
        );
        // Wisp-class mask untouched: fray footprint is 1.0 not 2.0; the stubble
        // class counts are unchanged by the layer (same scalars as v26).
        let sb = &hair.scalp_stubble;
        assert!(!sb.baby_stubs().is_empty() && !sb.wisp_stubs().is_empty());
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn tip_fray_updo_zero_hanging_positive_per_preset() {
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/characters/hair-presets");
        let zero = ["chignon", "space-buns", "low-bun", "braided-bun"];
        let hanging = [
            "soft-waves",
            "curly",
            "braid",
            "bob",
            "sleek-long",
            "high-ponytail",
            "wolf-cut",
            "long-layers",
            "half-up",
            "twin-tails",
            "ponytail-wrap",
            "bubble-ponytail",
        ];
        for name in zero.iter().chain(hanging.iter()) {
            let p = dir.join(format!("{name}.json"));
            let params = HairParameters::from_file(&p).unwrap();
            let hair = FemaleHair::new_parameterized_with_groom_and_hair_parameters(
                asset.mesh.vertices(),
                asset.mesh.indices(),
                Default::default(),
                false,
                params,
            )
            .unwrap();
            let guides: Vec<_> = (0..hair.system.rods().len())
                .map(|i| hair.guide(i))
                .collect();
            let (fv, fi) = hair.fray_counts(RibbonDetail::Full);
            let forks = tip_fray::segments(&guides, RibbonDetail::Full).len();
            println!(
                "R61 PRESET {name:<16} fray_verts={fv:<6} fray_idx={fi:<6} forks={forks:<5} guides={}",
                guides.len()
            );
            let gv = hair.guide_vertex_count(RibbonDetail::Full);
            assert_eq!(fv == 0, fi == 0, "{name}: fray verts/idx mismatch");
            assert_eq!(fv == 0, forks == 0, "{name}: fray verts/forks mismatch");
            if zero.contains(name) {
                assert_eq!(
                    (fv, fi, forks),
                    (0, 0, 0),
                    "{name}: up-do must get NO tip-fray"
                );
            } else {
                assert!(
                    fv > 0 && fi > 0 && forks > 0,
                    "{name}: hanging ends need tip-fray"
                );
                // Medium tier: cap the layer at <3% of the guide vertices (the
                // heavy long-tail presets sit ~2.2–2.6%, others ~0.7–1.5%).
                assert!(
                    fv * 100 < gv * 3,
                    "{name}: fray {fv} vs guide verts {gv} too heavy"
                );
            }
            // Every planned guide's bind tip must be far outside the head and
            // behind the head plane (true up-do/tie/front exclusion).
            let items = tip_fray::plan(&guides, RibbonDetail::Full);
            if !items.is_empty() {
                let n = guides.len().max(1) as f32;
                let mut c = Vec3::ZERO;
                for g in &guides {
                    if let Some(p) = g.bind.first() {
                        c += Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
                    }
                }
                c /= n;
                let mut rs = 0.0f32;
                for g in &guides {
                    if let Some(p) = g.bind.first() {
                        rs += Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32).distance(c);
                    }
                }
                let r = (rs / n).max(1e-4);
                for it in &items {
                    let tp = guides[it.guide].bind.last().unwrap();
                    let tpv = Vec3::new(tp[0] as f32, tp[1] as f32, tp[2] as f32);
                    assert!(
                        tpv.distance(c) > 3.20 * r,
                        "{name}: selected tip too close to head"
                    );
                    assert!(
                        tpv.z <= -0.01,
                        "{name}: selected tip in front of head plane"
                    );
                }
            }
        }
    }

    #[test]
    fn tip_fray_rejects_empty_and_degenerate_guides() {
        // No rods: plan/counts are empty and build cannot panic.
        let empty: Vec<Guide<'_>> = Vec::new();
        assert_eq!(tip_fray::counts(&empty, RibbonDetail::Full), (0, 0));
        assert_eq!(tip_fray::counts(&empty, RibbonDetail::Portrait), (0, 0));
        let fray = tip_fray::build(&empty, RibbonDetail::Full, &tip_fray::SamplesSource(&[]));
        assert!(fray.samples.is_empty() && fray.segments.is_empty());
        assert!(tip_fray::indices(0, &[]).is_empty());
    }
}

#[cfg(test)]
mod r67_root_tufts_tests {
    use super::*;

    fn default_hair() -> FemaleHair {
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        FemaleHair::new(asset.mesh.vertices(), asset.mesh.indices()).unwrap()
    }

    #[test]
    fn root_tufts_deterministic_bounded_main_class_and_counts() {
        let hair = default_hair();
        let tufts = hair.scalp_stubble.tuft_stubs();
        let n = hair.scalp_stubble.tuft_len();
        let (sv, si) = hair.stubble_counts();
        println!("R67 TUFTS default: tufts={n} stubble_verts={sv} stubble_idx={si}");
        assert!(n > 500, "too few root tufts: {n}");
        assert!(n < 5000, "too many root tufts: {n}");
        for t in tufts {
            assert!(
                (0.003..=0.012).contains(&t.length),
                "tuft length {}",
                t.length
            );
            assert!(
                (0.00005..=0.00012).contains(&t.radius),
                "tuft radius {}",
                t.radius
            );
            assert!(
                (2..=3).contains(&t.segments),
                "tuft segments {}",
                t.segments
            );
            assert!(t.attach_t == 0.0, "tuft must be root-anchored");
            assert!(t.dir.is_finite() && t.dir.length() > 0.5);
            assert!(t.normal.is_finite() && t.normal.length() > 0.5);
            assert!(t.pigment.iter().all(|v| v.is_finite()));
            assert!((0.15..=0.98).contains(&t.exposure));
            assert_eq!(
                t.cluster_size,
                1 + u8::from(t.cluster > 0 || t.cluster_size > 1).min(1)
            );
        }
        // Determinism: rebuild => identical tuft records.
        let again = default_hair();
        assert_eq!(again.scalp_stubble.tuft_len(), n);
        let a: Vec<_> = tufts
            .iter()
            .map(|t| {
                (
                    t.guide,
                    t.length.to_bits(),
                    t.radius.to_bits(),
                    t.dir.to_array().map(f32::to_bits),
                )
            })
            .collect();
        let b: Vec<_> = again
            .scalp_stubble
            .tuft_stubs()
            .iter()
            .map(|t| {
                (
                    t.guide,
                    t.length.to_bits(),
                    t.radius.to_bits(),
                    t.dir.to_array().map(f32::to_bits),
                )
            })
            .collect();
        assert_eq!(a, b);
        // The tufts live inside the stubble block after the guide+fray vertices.
        let mesh = hair.ribbons(Mat4::IDENTITY).unwrap();
        assert_eq!(
            mesh.vertices().len(),
            hair.ribbon_vertex_count(RibbonDetail::Full) + sv
        );
        assert!(
            mesh.vertices()
                .iter()
                .all(|v| v.position.iter().all(|x| x.is_finite()))
        );
    }
}

#[cfg(test)]
mod r69_frizz_tests {
    use super::*;

    fn default_hair() -> FemaleHair {
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        FemaleHair::new(asset.mesh.vertices(), asset.mesh.indices()).unwrap()
    }

    #[test]
    fn frizz_is_deterministic_fine_wisp_class_and_counted() {
        use super::scalp::FRIZZ_TARGET;
        let hair = default_hair();
        let frizz = hair.scalp_stubble.frizz_stubs();
        let n = hair.scalp_stubble.frizz_len();
        let (sv, si) = hair.stubble_counts();
        println!("R69 FRIZZ default: frizz={n} stubble_verts={sv} stubble_idx={si}");
        assert_eq!(FRIZZ_TARGET, 800);
        assert_eq!(n, 800, "frizz strand count");
        for t in frizz {
            assert!(
                (0.020..=0.100).contains(&t.length),
                "frizz length {}",
                t.length
            );
            assert!(
                (0.000025..=0.00007).contains(&t.radius),
                "frizz radius {}",
                t.radius
            );
            assert!(
                (3..=5).contains(&t.segments),
                "frizz segments {}",
                t.segments
            );
            assert!(
                t.attach_t >= 0.32 && t.attach_t <= 0.98,
                "frizz attach_t {}",
                t.attach_t
            );
            assert!(t.dir.is_finite() && t.dir.length() > 0.5);
            assert!(t.normal.is_finite() && t.normal.length() > 0.5);
            assert!(t.pigment.iter().all(|v| v.is_finite()));
            assert!(
                (0.55..=0.82).contains(&t.exposure),
                "frizz exposure {}",
                t.exposure
            );
            assert_eq!(t.cluster_size, 1);
            // No face/neck anchors (same strict boxes as halo).
            let guide = hair.guide(t.guide as usize);
            let anchor = scalp::guide_point_at(guide.solved.positions(), t.attach_t);
            let ax = anchor.x.abs();
            assert!(
                !(anchor.y > 0.655 && anchor.y < 0.735 && anchor.z > 0.095 && ax < 0.062),
                "frizz anchor in eye/nose box: {anchor:?}"
            );
            assert!(
                !(anchor.y < 0.800 && anchor.z > 0.070 && ax < 0.060),
                "frizz anchor in face box: {anchor:?}"
            );
        }
        // Determinism.
        let again = default_hair();
        assert_eq!(again.scalp_stubble.frizz_len(), n);
        let a: Vec<_> = frizz
            .iter()
            .map(|t| {
                (
                    t.guide,
                    t.length.to_bits(),
                    t.radius.to_bits(),
                    t.curl.to_bits(),
                )
            })
            .collect();
        let b: Vec<_> = again
            .scalp_stubble
            .frizz_stubs()
            .iter()
            .map(|t| {
                (
                    t.guide,
                    t.length.to_bits(),
                    t.radius.to_bits(),
                    t.curl.to_bits(),
                )
            })
            .collect();
        assert_eq!(a, b);
        // The frizz layer sits inside the stubble block, after guide+fray verts.
        let mesh = hair.ribbons(Mat4::IDENTITY).unwrap();
        assert_eq!(
            mesh.vertices().len(),
            hair.ribbon_vertex_count(RibbonDetail::Full) + sv
        );
        assert!(
            mesh.vertices()
                .iter()
                .all(|v| v.position.iter().all(|x| x.is_finite()))
        );
    }
}
