use super::{
    ArchiveInstance,
    detail::{History, ScaleRun},
};
use crate::visibility::planes::Clip;
mod perspective;
mod surface;
use glam::{DVec2, DVec3, DVec4, Mat4, Vec3, Vec4};
use std::ops::Range;
pub(super) use surface::SurfaceCover;

#[derive(Clone, Copy)]
pub(super) struct PlantBounds {
    pub(super) center: DVec3,
    pub(super) scale: f64,
    pub(super) half_extent: DVec3,
    transform_magnitude: DVec3,
}

pub(super) fn wind_bounds(
    canopy_top: f32,
    positions: impl Iterator<Item = Vec3>,
) -> Option<(DVec3, DVec3)> {
    let (mut min, mut max) = (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY));
    for p in positions {
        min = min.min(p.as_dvec3());
        max = max.max(p.as_dvec3());
    }
    let magnitude = min.abs().max(max.abs());
    if !magnitude.is_finite() || magnitude.max_element() > 1e6 {
        return None;
    }
    let height = max.y.max(0.);
    let reach = magnitude.x.hypot(magnitude.z);
    // The shader's canopy top is at least 0.5. Gust and sine magnitudes are
    // at most one. These envelopes include bend, limb sway and leaf flutter.
    // Use the same per-material canopy height as wind_from_terms in WGSL.
    // The small padding includes trigonometric and transform rounding.
    let top = f64::from(canopy_top.max(0.5));
    let bend = 0.05 * height * height / top + 0.007;
    let sway = 0.03 * reach * height / top + 0.014;
    let margin = DVec3::new(bend, sway, bend) + magnitude * 1e-6;
    Some((min - margin, max + margin))
}

impl PlantBounds {
    pub(super) fn transformed(
        local: Option<(DVec3, DVec3)>,
        instance: &ArchiveInstance,
    ) -> Option<Self> {
        let (min, max) = local?;
        let world = Mat4::from_cols_array_2d(&instance.world);
        if !world.is_finite()
            || world.row(3) != glam::Vec4::W
            || world.to_cols_array().iter().any(|v| v.abs() > 1e12)
        {
            return None;
        }
        let world = world.as_dmat4();
        let local_center = (min + max) * 0.5;
        let local_extent = (max - min) * 0.5;
        let absolute_product = |point: DVec3| {
            world.x_axis.truncate().abs() * point.x
                + world.y_axis.truncate().abs() * point.y
                + world.z_axis.truncate().abs() * point.z
        };
        // Bound the operator norm with the largest absolute row sum of
        // AᵀA. Exact for rotation followed by uniform scale, safe with shear.
        let axes = [
            world.x_axis.truncate(),
            world.y_axis.truncate(),
            world.z_axis.truncate(),
        ];
        let scale = axes
            .map(|a| axes.iter().map(|b| a.dot(*b).abs()).sum::<f64>())
            .into_iter()
            .fold(0., f64::max)
            .sqrt();
        Some(Self {
            scale,
            center: world.transform_point3(local_center),
            half_extent: absolute_product(local_extent),
            transform_magnitude: absolute_product(min.abs().max(max.abs()))
                + world.w_axis.truncate().abs(),
        })
    }
}

// A two-stage conservative test keeps the cost of a close-up independent
// of most individual transforms, without changing GPU instance indices.
const BLOCK: usize = 16;
pub(super) struct InstanceBounds {
    pub(super) previous: std::sync::Mutex<History>,
    pub(super) runs: Vec<ScaleRun>,
    pub(super) items: Vec<Option<PlantBounds>>,
    blocks: Vec<Option<PlantBounds>>,
    enclosing: Option<PlantBounds>,
}

impl FromIterator<Option<PlantBounds>> for InstanceBounds {
    fn from_iter<I: IntoIterator<Item = Option<PlantBounds>>>(iter: I) -> Self {
        iter.into_iter().collect::<Vec<_>>().into()
    }
}
impl From<Vec<Option<PlantBounds>>> for InstanceBounds {
    fn from(items: Vec<Option<PlantBounds>>) -> Self {
        let blocks = items.chunks(BLOCK).map(envelope).collect::<Vec<_>>();
        Self {
            enclosing: envelope(&blocks),
            runs: ScaleRun::from_sorted(&items),
            items,
            blocks,
            previous: Default::default(),
        }
    }
}
impl InstanceBounds {
    pub(super) fn extend_heights(&self, span: &mut [f64; 2]) -> Option<()> {
        if !self.items.is_empty() {
            let b = self.enclosing?;
            if b.transform_magnitude.max_element() > 8192. {
                return None;
            }
            span[0] = span[0].min(b.center.y - b.half_extent.y);
            span[1] = span[1].max(b.center.y + b.half_extent.y);
        }
        Some(())
    }
}

fn envelope(batch: &[Option<PlantBounds>]) -> Option<PlantBounds> {
    if batch.is_empty() {
        return None;
    }
    let mut low = DVec3::splat(f64::INFINITY);
    let mut high = -low;
    let mut magnitude = DVec3::ZERO;
    for &item in batch {
        let item = item?;
        low = low.min(item.center - item.half_extent);
        high = high.max(item.center + item.half_extent);
        magnitude = magnitude.max(item.transform_magnitude);
    }
    Some(PlantBounds {
        center: (low + high) * 0.5,
        half_extent: (high - low) * 0.5 + magnitude * 1e-13,
        transform_magnitude: magnitude,
        scale: 0.,
    })
}

// Parameterize view depth by world Y. A wide orthographic view sees a
// relatively thin slab of actual surfaces. Projecting the entire empty
// depth range would admit casters far beyond the footprint of the map.
// Slanted and vertical rays are supported. Fall back near the horizon.
fn height_slab(view: glam::DMat4, [lo, hi]: [f64; 2]) -> Option<glam::DMat4> {
    let y = view.row(1);
    let axis = view.z_axis.truncate();
    if !lo.is_finite()
        || !hi.is_finite()
        || lo > hi
        || lo < -8192.
        || hi > 8192.
        || y.z.abs() < 1.
        || y.z.abs() < 0.4 * axis.length()
    {
        return None;
    }
    // Includes depth quantization, subpixel raster precision, wind and
    // loss of significance in the bounded f32 transforms. The same remap
    // is used for both inverses, so the receiver reconstruction follows it.
    let pad = 2. + (y.x.abs() + y.y.abs()) * 0.001;
    let extent = hi - lo + 2. * pad;
    if extent >= y.z.abs() {
        return None;
    }
    let mut remap = glam::DMat4::IDENTITY;
    remap.x_axis.z = -y.x / y.z;
    remap.y_axis.z = -y.y / y.z;
    remap.z_axis.z = extent / y.z;
    remap.w_axis.z = (lo - pad - y.w) / y.z;
    Some(remap)
}

pub(super) struct ClipVolume {
    planes: [(DVec4, DVec4); 6],
}

impl ClipVolume {
    pub(super) fn new(matrix: Mat4) -> Self {
        let matrix = matrix.as_dmat4();
        let [x, y, z, w] = [0, 1, 2, 3].map(|row| matrix.row(row));
        Self {
            planes: [
                (w + x, w.abs() + x.abs()),
                (w - x, w.abs() + x.abs()),
                (w + y, w.abs() + y.abs()),
                (w - y, w.abs() + y.abs()),
                (z, z.abs()),
                (w - z, w.abs() + z.abs()),
            ],
        }
    }

    /// Conservative bands in shadow XY for the current camera volume.
    /// Include both the raster inverse and the inverse used by depth receivers.
    #[cfg(test)]
    pub(super) fn shadow_receivers(camera: Mat4, shadow: Mat4, size: u32) -> Option<Self> {
        Self::bounded_receivers(camera, shadow, size, None)
    }

    pub(super) fn bounded_receivers(
        camera: Mat4,
        shadow: Mat4,
        size: u32,
        heights: Option<[f64; 2]>,
    ) -> Option<Self> {
        if shadow.row(3) != Vec4::W || size == 0 {
            return None;
        }
        if camera.row(3) != Vec4::W {
            return perspective::receivers(camera, shadow, size);
        }
        let inverse = camera.as_dmat4().inverse();
        let shader_inverse = camera.inverse().as_dmat4();
        let shadow = shadow.as_dmat4();
        let slice = heights
            .and_then(|span| height_slab(inverse, span))
            .unwrap_or(glam::DMat4::IDENTITY);
        let projected = shadow * inverse * slice;
        let receiver = shadow * shader_inverse * slice;
        let xy = |value: DVec4| DVec2::new(value.x, value.y);
        let center = |matrix: glam::DMat4| xy(matrix.w_axis + matrix.z_axis * 0.5);
        let axes = |matrix: glam::DMat4| {
            [
                xy(matrix.x_axis),
                xy(matrix.y_axis),
                xy(matrix.z_axis) * 0.5,
            ]
        };
        let raster_axes = axes(projected);
        let receiver_axes = axes(receiver);
        // Restrict the proof to the bounded camera matrices used by the voxel
        // renderer. A degenerate or poorly conditioned projection keeps all casters.
        if [inverse, shader_inverse, shadow, projected, receiver]
            .iter()
            .any(|matrix| !matrix.is_finite())
            || inverse
                .to_cols_array()
                .iter()
                .any(|value| value.abs() > 4096.)
            || shadow.to_cols_array().iter().any(|value| value.abs() > 16.)
            || (camera.as_dmat4() * inverse - glam::DMat4::IDENTITY)
                .to_cols_array()
                .iter()
                .any(|value| value.abs() > 1e-8)
        {
            return None;
        }
        let mut planes = [(DVec4::ZERO, DVec4::ZERO); 6];
        for (index, axis) in raster_axes.into_iter().enumerate() {
            if axis.length_squared() <= 1e-20 {
                continue;
            }
            let normal = DVec2::new(-axis.y, axis.x).normalize();
            for (side, normal) in [normal, -normal].into_iter().enumerate() {
                let support = |matrix, axes: [DVec2; 3]| {
                    normal.dot(center(matrix))
                        + axes.iter().map(|axis| normal.dot(*axis).abs()).sum::<f64>()
                };
                // The largest receiver kernel spans ±2 texels with linear
                // comparison filtering. Four texels also cover edge interpolation.
                let pcf = normal.abs().element_sum() * 8. / f64::from(size);
                let axis_row = shadow.row(0) * normal.x + shadow.row(1) * normal.y;
                let rounding_scale =
                    shadow.row(0).abs() * normal.x.abs() + shadow.row(1).abs() * normal.y.abs();
                let world_magnitude = inverse.x_axis.abs()
                    + inverse.y_axis.abs()
                    + inverse.z_axis.abs()
                    + inverse.w_axis.abs();
                let rounding =
                    rounding_scale.dot(world_magnitude) * (256. * f64::from(f32::EPSILON)) + 0.001;
                let upper = support(projected, raster_axes).max(support(receiver, receiver_axes))
                    + pcf
                    + rounding;
                planes[index * 2 + side] = (DVec4::W * upper - axis_row, rounding_scale);
            }
        }
        Some(Self { planes })
    }

    fn intersects(&self, bounds: PlantBounds) -> bool {
        self.classify::<false>(bounds) != Clip::Outside
    }

    #[inline]
    fn classify<const TEST_INSIDE: bool>(&self, bounds: PlantBounds) -> Clip {
        let mut inside = TEST_INSIDE;
        for &(plane, magnitude) in &self.planes {
            let center = plane.dot(bounds.center.extend(1.));
            let radius = plane.truncate().abs().dot(bounds.half_extent);
            let error_scale = magnitude.dot(bounds.transform_magnitude.extend(1.));
            // Covers roundoff in both matrix-vector orderings used by WGSL,
            // including cancellation before evaluation of a clip plane.
            let roundoff = error_scale * (64. * f64::from(f32::EPSILON)) + 1e-20;
            if error_scale < f64::from(f32::MAX) / 128. && center + radius < -roundoff {
                return Clip::Outside;
            }
            inside &= center - radius >= roundoff;
        }
        if inside { Clip::Inside } else { Clip::Partial }
    }

    #[cfg(test)]
    pub(super) fn visible_ranges(&self, bounds: &[Option<PlantBounds>]) -> Vec<Range<u32>> {
        self.visible_ranges_with(&InstanceBounds::from(bounds.to_vec()), None)
    }

    pub(super) fn visible_ranges_with(
        &self,
        bounds: &InstanceBounds,
        additional: Option<&Self>,
    ) -> Vec<Range<u32>> {
        self.ranges::<false>(bounds, additional, |_, _| false)
    }

    pub(super) fn surface_ranges(
        &self,
        bounds: &InstanceBounds,
        cover: &mut SurfaceCover<'_>,
    ) -> Vec<Range<u32>> {
        self.ranges::<true>(bounds, None, |b, group| cover.hidden(b, group))
    }

    fn ranges<const SURFACE: bool>(
        &self,
        bounds: &InstanceBounds,
        additional: Option<&Self>,
        mut hidden: impl FnMut(PlantBounds, bool) -> bool,
    ) -> Vec<Range<u32>> {
        let mut ranges: Vec<Range<u32>> = Vec::new();
        let mut append = |range: Range<u32>| {
            if let Some(last) = ranges.last_mut().filter(|last| last.end == range.start) {
                last.end = range.end;
            } else {
                ranges.push(range);
            }
        };
        for (block, group) in bounds.items.chunks(BLOCK).enumerate() {
            let start = (block * BLOCK) as u32;
            let mut view = Clip::Partial;
            let mut light = Clip::Partial;
            if group.len() == BLOCK
                && let Some(b) = bounds.blocks[block]
            {
                view = self.classify::<true>(b);
                if view == Clip::Outside {
                    continue;
                }
                light = additional.map_or(Clip::Inside, |v| v.classify::<true>(b));
                if light == Clip::Outside || hidden(b, true) {
                    continue;
                }
                if view == Clip::Inside && light == Clip::Inside && !SURFACE {
                    append(start..start + BLOCK as u32);
                    continue;
                }
            }
            for (offset, item) in group.iter().enumerate() {
                if item.is_none_or(|b| {
                    (view == Clip::Inside || self.intersects(b))
                        && (light == Clip::Inside || additional.is_none_or(|v| v.intersects(b)))
                        && !hidden(b, false)
                }) {
                    let index = start + offset as u32;
                    append(index..index + 1);
                }
            }
        }
        ranges
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spatial_blocks_match_individual_testing_through_camera_and_shadow_motion() {
        let items = (0..BLOCK * 67 + 5)
            .map(|i| {
                if i == 209 {
                    return None;
                }
                let k = (i / BLOCK) as f32;
                let position = Vec3::new(k * 0.13 - 4., (k * 2.).sin(), i as f32 * 0.001);
                PlantBounds::transformed(
                    Some((-DVec3::splat(0.07), DVec3::splat(0.07))),
                    &ArchiveInstance::new(Mat4::from_translation(position)),
                )
            })
            .collect::<InstanceBounds>();
        for i in 0..32 {
            let view = ClipVolume::new(Mat4::from_translation(Vec3::new(
                i as f32 * 0.25 - 4.,
                0.,
                0.,
            )));
            let light = ClipVolume::new(Mat4::from_scale(Vec3::new(0.4, 2., 0.9)));
            for receiver in [None, Some(&light)] {
                let bulk = view
                    .visible_ranges_with(&items, receiver)
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>();
                let scalar = items
                    .items
                    .iter()
                    .enumerate()
                    .filter_map(|(index, item)| {
                        item.is_none_or(|b| {
                            view.intersects(b) && receiver.is_none_or(|v| v.intersects(b))
                        })
                        .then_some(index as u32)
                    })
                    .collect::<Vec<_>>();
                assert_eq!(bulk, scalar);
            }
        }
    }

    #[test]
    fn receiver_footprint_keeps_off_camera_casters_and_filter_margin() {
        let shadow = Mat4::from_cols(Vec4::X, Vec4::Y, Vec4::new(1., 0., 1., 0.), Vec4::W);
        let receiver = ClipVolume::shadow_receivers(Mat4::IDENTITY, shadow, 4096).unwrap();
        let local = Some((DVec3::ZERO, DVec3::ZERO));
        let at = |x, z| {
            PlantBounds::transformed(
                local,
                &ArchiveInstance::new(Mat4::from_translation(Vec3::new(x, 0., z))),
            )
            .unwrap()
        };
        assert!(!ClipVolume::new(Mat4::IDENTITY).intersects(at(1.4, 0.5)));
        assert!(receiver.intersects(at(1.4, 0.5)));
        assert!(receiver.intersects(at(2.001, 0.)));
        assert!(!receiver.intersects(at(2.1, 0.)));
        assert!(
            ClipVolume::shadow_receivers(
                glam::camera::rh::proj::directx::perspective(1., 1., 0.1, 512.),
                shadow,
                4096,
            )
            .is_none()
        );
    }

    #[test]
    fn clip_ranges_preserve_order_edges_and_unknown_bounds() {
        let local = wind_bounds(
            0.5,
            [Vec3::new(-0.1, 0., 0.4), Vec3::new(0.1, 0.1, 0.6)].into_iter(),
        );
        let at = |x| {
            PlantBounds::transformed(
                local,
                &ArchiveInstance {
                    world: Mat4::from_translation(Vec3::X * x).to_cols_array_2d(),
                    normal: [[0.; 4]; 3],
                },
            )
        };
        let bounds = [at(0.), at(3.), at(1.1), None, at(-3.)];
        assert_eq!(
            ClipVolume::new(Mat4::IDENTITY).visible_ranges(&bounds),
            [0..1, 2..4]
        );
        assert_eq!(
            ClipVolume::new(Mat4::from_translation(-3. * Vec3::X)).visible_ranges(&bounds),
            [1..2, 3..4],
        );
    }

    #[test]
    fn remapped_clip_box_covers_all_rays_through_a_sloped_height_slab() {
        use glam::camera::rh::{proj::directx::orthographic, view::look_at_mat4};
        let center = Vec3::new(-53., 12., 4.);
        for yaw in [0.03_f32, 1.4, 2.35, 3.61, 5.2] {
            for pitch in [28_f32, 45., 55., 75.] {
                let (h, v) = pitch.to_radians().sin_cos();
                let ray = Vec3::new(v * yaw.cos(), h, v * yaw.sin());
                let vp = orthographic(-810., 810., -455., 455., 2080., 0.01)
                    * look_at_mat4(center + ray * 1024., center, Vec3::Y);
                let inv = vp.as_dmat4().inverse();
                let slab = height_slab(inv, [-2., 58.]).unwrap();
                let shadow = orthographic(-1000., 1000., -1000., 1000., 0.01, 3200.)
                    * look_at_mat4(center + Vec3::new(512., 1400., 600.), center, Vec3::Y);
                let active =
                    ClipVolume::bounded_receivers(vp, shadow, 4096, Some([-2., 58.])).unwrap();
                for x in [-1., 0., 1.] {
                    for y in [-1., 0., 1.] {
                        let ground = inv * slab * DVec4::new(x, y, 0., 1.);
                        let roof = inv * slab * DVec4::new(x, y, 1., 1.);
                        assert!(ground.y < -2. && roof.y > 58.);
                        for t in [0.05, 0.5, 0.95] {
                            let point = ground.lerp(roof, t);
                            let toward_light =
                                shadow.as_dmat4().inverse().z_axis.truncate().normalize();
                            let center = point.truncate() - toward_light * 45.;
                            let caster = PlantBounds {
                                center,
                                scale: 1.,
                                half_extent: DVec3::ZERO,
                                transform_magnitude: center.abs(),
                            };
                            assert!(active.intersects(caster));
                        }
                    }
                }
            }
        }
        assert!(height_slab(glam::DMat4::IDENTITY, [0., 2.]).is_none());
    }
}
