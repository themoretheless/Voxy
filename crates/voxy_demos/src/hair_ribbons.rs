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
    fn cubic_stations_preserve_knots_and_straight_midpoints() {
        let p = [Vec3::ZERO, Vec3::X, 2. * Vec3::X];
        for k in 0..=4 {
            let (v, t) = sample_curve(&p, k);
            assert_eq!(v, Vec3::X * (k as f32 * 0.5));
            assert_eq!(t, Vec3::X);
        }
    }
}
