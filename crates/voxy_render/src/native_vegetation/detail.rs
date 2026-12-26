//! View- and light-space detail for instanced, wind-animated meshes. Alternate
//! levels address the same vertex buffer, material, and ordered instance stream.
use super::InstanceBounds;
use super::{
    ClipVolume, ComputeError, ComputeStorage, Mesh, NativeVegetation, PlantBounds, buffer,
};
use crate::{LodLevel, LodPolicy};
use glam::{DVec4, Mat4};
use std::ops::Range;

/// Additional index set in the native mesh's vertex domain. The switching
/// metric is an estimate for generated branches and leaf groups, not a bound
/// on alpha coverage, shading or the displacement of animated leaves.
#[derive(Clone, Debug)]
pub struct NativePlantLevel {
    pub object_error: f64,
    pub indices: Vec<u32>,
}

pub(super) struct Detail {
    indices: ComputeStorage,
    levels: Vec<LodLevel>,
    offsets: Vec<u32>,
}

fn validate(base: u32, vertices: usize, levels: &[NativePlantLevel]) -> Result<(), ComputeError> {
    let mut count = base as usize;
    let mut total = 0;
    let mut error = 0.;
    if levels.len() > 16 {
        return Err(ComputeError::Validation(
            "too many vegetation levels".into(),
        ));
    }
    for level in levels {
        let n = level.indices.len();
        if n == 0
            || n >= count
            || !n.is_multiple_of(3)
            || n > u32::MAX as usize - total
            || level.indices.iter().any(|&i| i as usize >= vertices)
            || !level.object_error.is_finite()
            || level.object_error <= error
        {
            return Err(ComputeError::Validation("invalid vegetation level".into()));
        }
        error = level.object_error;
        count = n;
        total += n;
    }
    Ok(())
}

impl NativeVegetation {
    /// Install explicitly generated levels atomically. Empty groups retain their
    /// original geometry. Streaming replaces instances, not these shared buffers.
    ///
    /// # Errors
    /// Rejects mismatched groups, non-decreasing costs, invalid domains, or
    /// unavailable GPU memory before changing any active group.
    pub fn set_detail_levels(
        &mut self,
        device: &wgpu::Device,
        groups: Vec<Vec<NativePlantLevel>>,
    ) -> Result<(), ComputeError> {
        if groups.len() != self.meshes.len() {
            return Err(ComputeError::Validation("missing vegetation groups".into()));
        }
        let mut prepared = Vec::with_capacity(groups.len());
        for (mesh, group) in self.meshes.iter().zip(groups) {
            validate(mesh.count, mesh.vertex_count, &group)?;
            if group.is_empty() {
                prepared.push(None);
                continue;
            }
            let mut levels = vec![LodLevel {
                object_error: 0.,
                index_count: mesh.count,
            }];
            let mut offsets = vec![0];
            let mut packed = Vec::new();
            for level in group {
                levels.push(LodLevel {
                    object_error: level.object_error,
                    index_count: level.indices.len() as u32,
                });
                offsets.push(packed.len() as u32);
                packed.extend(level.indices);
            }
            prepared.push(Some(Detail {
                indices: buffer(
                    device,
                    "native vegetation detail indices",
                    bytemuck::cast_slice(&packed),
                    wgpu::BufferUsages::INDEX,
                )?,
                offsets,
                levels,
            }));
        }
        for (mesh, detail) in self.meshes.iter_mut().zip(prepared) {
            mesh.instance_bounds.previous = Default::default();
            if let Some(batch) = &mut mesh.distant {
                batch.bounds.previous = Default::default();
            }
            mesh.detail = detail;
        }
        Ok(())
    }
}

struct Projection {
    x: DVec4,
    y: DVec4,
    w: DVec4,
    near: DVec4,
    scale: f64,
}

impl Projection {
    fn new(matrix: Mat4, [width, height]: [u32; 2]) -> Self {
        let matrix = matrix.as_dmat4();
        let x = matrix.row(0) * (f64::from(width) * 0.5);
        let y = matrix.row(1) * (f64::from(height) * 0.5);
        let (a, b) = (x.truncate(), y.truncate());
        // Upper bound on the largest singular value of the two screen rows.
        let scale = (a.length_squared().max(b.length_squared()) + a.dot(b).abs()).sqrt();
        Self {
            x,
            y,
            w: matrix.row(3),
            near: matrix.row(3) - matrix.row(2),
            scale,
        }
    }
    fn pixels(&self, bounds: PlantBounds) -> Option<f64> {
        if self.scale <= 0. || !self.scale.is_finite() {
            return None;
        }
        if self.w == DVec4::W {
            return Some(self.scale);
        }
        let center = bounds.center.extend(1.);
        let spread = |axis: DVec4| axis.truncate().abs().dot(bounds.half_extent);
        // The world uses reverse-Z. An object can cross w = z without
        // crossing the eye. In either case, retain the full silhouette.
        let margin = self.near.abs().dot(center.abs()) * (64. * f64::from(f32::EPSILON));
        if self.near.dot(center) - spread(self.near) <= margin {
            return None;
        }
        let depth = self.w.dot(center) - spread(self.w);
        if depth <= 0. || !depth.is_finite() {
            return None;
        }
        let reach = |axis: DVec4| axis.dot(center).abs() + spread(axis);
        let radial = reach(self.x).hypot(reach(self.y)) / depth;
        Some((self.scale + self.w.truncate().length() * radial) / depth)
    }
}

const UNSET: u8 = u8::MAX;

// Distances within an orthographic pass have identical projection scale.
// Keep contiguous instances of similar size at the level required by the
// largest member. Only actual visible subranges are ever submitted.
pub(super) struct ScaleRun {
    end: u32,
    scale: f64,
}

#[derive(Default)]
pub(super) struct History {
    items: Vec<[u8; 2]>,
    runs: Vec<[u8; 2]>,
}

impl ScaleRun {
    pub(super) fn from_sorted(items: &[Option<PlantBounds>]) -> Vec<Self> {
        // No approximation for small batches, invalid transforms or
        // unordered data where the run table costs more than it saves.
        if items.len() < 64 {
            return Vec::new();
        }
        let mut runs = Vec::<Self>::new();
        let mut bin = f64::NAN;
        for (index, item) in items.iter().enumerate() {
            let Some(bounds) = item else {
                return Vec::new();
            };
            // Offset keeps all generated multiples of .005 away from
            // bin edges, including f32 errors in rotated transforms.
            let next = if bounds.scale >= 0.7 - 1e-5 {
                (bounds.scale * 10. + 0.025).floor()
            } else {
                -bounds.scale
            };
            let end = index as u32 + 1;
            if next == bin
                && let Some(last) = runs.last_mut()
            {
                last.scale = last.scale.max(bounds.scale);
                last.end = end;
            } else {
                if runs.len() >= items.len() / 8 {
                    return Vec::new();
                }
                bin = next;
                runs.push(Self {
                    end,
                    scale: bounds.scale,
                });
            }
        }
        runs
    }
}

// Advance in visible range order. A single level can span many runs,
// while the clipper may split the same run into several disjoint draws.
fn project_runs(
    policy: LodPolicy,
    levels: &[LodLevel],
    pixels: f64,
    runs: &[ScaleRun],
    history: &mut [[u8; 2]],
    phase: usize,
) {
    for (run, entry) in runs.iter().zip(history) {
        let last = entry[phase];
        let old = (last != UNSET).then_some(last as usize);
        entry[phase] = policy
            .select_validated(levels, run.scale * pixels, old)
            .unwrap_or(0) as u8;
    }
}
fn issue_runs(
    ranges: Vec<Range<u32>>,
    runs: &[ScaleRun],
    history: &[[u8; 2]],
    phase: usize,
    mut issue: impl FnMut(usize, Range<u32>),
) {
    let mut pos = 0;
    for range in ranges {
        let mut start = range.start;
        while runs[pos].end <= start {
            pos += 1;
        }
        let mut level = history[pos][phase];
        while runs[pos].end < range.end {
            let end = runs[pos].end;
            pos += 1;
            let next = history[pos][phase];
            if next != level {
                issue(level as usize, start..end);
                start = end;
                level = next;
            }
        }
        issue(level as usize, start..range.end);
    }
}

fn select(
    policy: LodPolicy,
    levels: &[LodLevel],
    view: &Projection,
    bounds: Option<PlantBounds>,
    previous: &mut u8,
) -> usize {
    let prior = (*previous != UNSET).then_some(*previous as usize);
    let next = bounds
        .and_then(|b| {
            policy
                .select_validated(levels, b.scale * view.pixels(b)?, prior)
                .ok()
        })
        .unwrap_or(0);
    *previous = next as u8;
    next
}

pub(super) struct PlantPass<'a> {
    pub(super) walls: Option<super::culling::SurfaceCover<'a>>,
    clip: Option<ClipVolume>,
    receivers: Option<&'a ClipVolume>,
    projection: Projection,
    shadow: bool,
    policy: Option<LodPolicy>,
    trace: bool,
    triangles: u64,
    original: u64,
    instances: u32,
    draws: u32,
    bound_index: Option<bool>,
}

impl<'a> PlantPass<'a> {
    pub(super) fn new(
        matrix: Mat4,
        size: [u32; 2],
        cull: bool,
        shadow: bool,
        receivers: Option<&'a ClipVolume>,
    ) -> Self {
        static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        Self {
            walls: None,
            clip: cull.then(|| ClipVolume::new(matrix)),
            receivers,
            projection: Projection::new(matrix, size),
            shadow,
            policy: LodPolicy::automatic(),
            trace: *TRACE.get_or_init(|| std::env::var("VOXY_LOD_TRACE").as_deref() == Ok("1")),
            triangles: 0,
            original: 0,
            instances: 0,
            draws: 0,
            bound_index: None,
        }
    }

    pub(super) fn draw(
        &mut self,
        pass: &mut wgpu::RenderPass<'_>,
        mesh: &Mesh,
        bounds: &InstanceBounds,
    ) {
        self.bound_index = None;
        let Some(clip) = &self.clip else {
            self.issue(pass, mesh, 0, 0..bounds.items.len() as u32);
            return;
        };
        let ranges = match &mut self.walls {
            Some(cover) if cover.active() => clip.surface_ranges(bounds, cover),
            _ => clip.visible_ranges_with(bounds, self.receivers),
        };
        if ranges.is_empty() {
            return;
        }
        let (Some(detail), Some(policy)) = (&mesh.detail, self.policy) else {
            for range in ranges {
                self.issue(pass, mesh, 0, range);
            }
            return;
        };
        let mut history = bounds
            .previous
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let phase = usize::from(self.shadow);
        if !bounds.runs.is_empty() && self.projection.w == DVec4::W && self.projection.scale > 0. {
            let memory = &mut history.runs;
            memory.resize(bounds.runs.len(), [UNSET; 2]);
            project_runs(
                policy,
                &detail.levels,
                self.projection.scale,
                &bounds.runs,
                memory,
                phase,
            );
            issue_runs(ranges, &bounds.runs, memory, phase, |level, range| {
                self.issue(pass, mesh, level, range);
            });
            return;
        }
        let history = &mut history.items;
        history.resize(bounds.items.len(), [UNSET; 2]);
        // Split only at level changes. first_instance must remain the true
        // index in both the instance ring and the prepared shadow wind buffer.
        for range in ranges {
            let mut start = range.start;
            let mut current = 0;
            for i in range.clone() {
                let level = select(
                    policy,
                    &detail.levels,
                    &self.projection,
                    bounds.items[i as usize],
                    &mut history[i as usize][phase],
                );
                if level != current {
                    if i > start {
                        self.issue(pass, mesh, current, start..i);
                    }
                    current = level;
                    start = i;
                }
            }
            self.issue(pass, mesh, current, start..range.end);
        }
    }

    fn issue(
        &mut self,
        pass: &mut wgpu::RenderPass<'_>,
        mesh: &Mesh,
        level: usize,
        instances: Range<u32>,
    ) {
        let (indices, first, count) = if level == 0 {
            (&mesh.indices, 0, mesh.count)
        } else {
            let detail = mesh.detail.as_ref().expect("selected native level");
            (
                &detail.indices,
                detail.offsets[level],
                detail.levels[level].index_count,
            )
        };
        if self.trace {
            let n = instances.end - instances.start;
            self.triangles += u64::from(n) * u64::from(count / 3);
            self.original += u64::from(n) * u64::from(mesh.count / 3);
            self.draws += 1;
            self.instances += n;
        }
        if self.bound_index != Some(level == 0) {
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
            self.bound_index = Some(level == 0);
        }
        pass.draw_indexed(first..first + count, 0, instances);
    }

    pub(super) fn report(&self) {
        if self.trace {
            eprintln!(
                "vegetation pass={} groups={} draws={} triangles={} base={}",
                if self.shadow { "shadow" } else { "surface" },
                self.instances,
                self.draws,
                self.triangles,
                self.original
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive_scene::ArchiveInstance;
    use glam::camera::rh::proj::directx::perspective;
    use glam::{DVec3, Vec3};

    #[test]
    fn alternate_indices_must_be_finite_bounded_and_decreasing() {
        let level = |object_error, indices: Vec<u32>| NativePlantLevel {
            object_error,
            indices,
        };
        let one = level(0.02, vec![0, 1, 2]);
        assert!(validate(6, 3, std::slice::from_ref(&one)).is_ok());
        assert!(validate(6, 2, std::slice::from_ref(&one)).is_err());
        assert!(validate(3, 3, std::slice::from_ref(&one)).is_err());
        assert!(validate(9, 3, &[level(0.1, vec![0, 1, 2, 1, 0, 2]), one]).is_err());
        assert!(validate(9, 3, &[level(f64::NAN, vec![0, 1, 2])]).is_err());
        assert!(validate(9, 3, &[level(0.1, vec![0, 1])]).is_err());
    }

    fn bounds(z: f32, scale: f32) -> Option<PlantBounds> {
        let transform = Mat4::from_translation(Vec3::Z * z) * Mat4::from_scale(Vec3::splat(scale));
        PlantBounds::transformed(
            Some((-DVec3::ONE, DVec3::ONE)),
            &ArchiveInstance::new(transform),
        )
    }

    #[test]
    fn perspective_depth_transform_size_and_near_crossing_control_detail() {
        let matrix = perspective(1., 1., 512., 0.02);
        let screen = Projection::new(matrix, [800, 800]);
        let policy = LodPolicy {
            target_pixels: 1.,
            hysteresis: 0.15,
        };
        let levels = [
            LodLevel {
                object_error: 0.,
                index_count: 300,
            },
            LodLevel {
                object_error: 0.02,
                index_count: 6,
            },
        ];
        let mut history = UNSET;
        let mut test = |bounds| select(policy, &levels, &screen, bounds, &mut history);
        assert_eq!(test(bounds(-3., 1.)), 0);
        assert_eq!(test(bounds(-40., 1.)), 1);
        assert_eq!(test(bounds(-40., 4.)), 0);
        assert!(screen.pixels(bounds(-1.01, 1.).unwrap()).is_none());
        assert!(screen.pixels(bounds(-1.05, 1.).unwrap()).is_some());
        assert_eq!(test(bounds(0., 1.)), 0);
        assert_eq!(test(None), 0);
    }

    #[test]
    fn orthographic_camera_and_shadow_keep_distinct_history_and_dead_bands() {
        let policy = LodPolicy {
            target_pixels: 1.,
            hysteresis: 0.15,
        };
        let levels = [
            LodLevel {
                object_error: 0.,
                index_count: 300,
            },
            LodLevel {
                object_error: 0.01,
                index_count: 6,
            },
        ];
        let mut history = [UNSET; 2];
        let mut project = |pass: usize, size| {
            select(
                policy,
                &levels,
                &Projection::new(Mat4::IDENTITY, [size, size]),
                bounds(-1., 1.),
                &mut history[pass],
            )
        };
        assert_eq!(project(0, 180), 1);
        assert_eq!(project(1, 240), 0);
        assert_eq!(project(0, 210), 1);
        assert_eq!(project(1, 180), 0);
        assert_eq!(project(0, 250), 0);
        assert_eq!(project(1, 160), 1);
    }

    #[test]
    fn ortho_group_uses_largest_scale_without_filling_visibility_gaps() {
        let mut items = (0..96)
            .map(|i| bounds(-5., [0.71, 0.85, 0.94][i / 32]))
            .collect::<Vec<_>>();
        items[12] = bounds(-5., 0.79);
        let runs = ScaleRun::from_sorted(&items);
        assert_eq!(runs.len(), 3);
        assert_eq!(runs[0].end, 32);
        assert!(runs[0].scale >= 0.79);
        let levels = [
            LodLevel {
                object_error: 0.,
                index_count: 300,
            },
            LodLevel {
                object_error: 0.025,
                index_count: 60,
            },
            LodLevel {
                object_error: 0.05,
                index_count: 12,
            },
        ];
        let policy = LodPolicy {
            target_pixels: 1.,
            hysteresis: 0.15,
        };
        let mut history = vec![[UNSET; 2]; 3];
        project_runs(policy, &levels, 24., &runs, &mut history, 0);
        project_runs(policy, &levels, 52., &runs, &mut history, 1);
        for (phase, px) in [(0, 24.), (1, 52.)] {
            let ranges = vec![2..5, 7..59, 62..72, 94..96];
            let mut actual = Vec::new();
            issue_runs(ranges.clone(), &runs, &history, phase, |level, range| {
                actual.extend(range.map(|i| (i, level)));
            });
            assert_eq!(
                actual.iter().map(|x| x.0).collect::<Vec<_>>(),
                ranges.into_iter().flatten().collect::<Vec<_>>()
            );
            for (i, level) in actual {
                let bound = items[i as usize].unwrap();
                assert!(levels[level].object_error * bound.scale * px <= policy.target_pixels);
            }
        }
        assert_ne!(history[0][0], history[0][1]);
        items[9] = None;
        assert!(ScaleRun::from_sorted(&items).is_empty());
    }
}
