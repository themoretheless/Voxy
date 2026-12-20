//! Camera selection for the resident (four-sided) fibre scatter. Frames
//! span compute chunks, so draw links refer to the final vertex allocation.
//! No GPU readback and no change to the solver or the follower population.
mod expand;
use super::{SceneError, SceneGeometry};
use crate::{
    FiberSurfaceFrame, FiberSurfaceInput, LodPolicy, SceneBounds, SceneCamera, VisibilityMode,
};
use glam::{Mat3, Mat3A, Mat4, Vec3, Vec3A};
use std::ops::Range;

#[derive(Debug, Clone, Copy)]
struct Station {
    point: Vec3,
    radius: f32,
    basis: Mat3A,
    margin: f32,
}
#[derive(Debug)]
struct Guide {
    stations: Range<usize>,
    bounds: SceneBounds,
}

#[derive(Debug)]
pub struct SceneTubeView {
    id: u64,
    last: Option<(SceneCamera, Mat4, [u32; 2], bool)>,
    base: u32,
    followers: u32,
    guides: Vec<Guide>,
    radii: Vec<f32>,
    offsets: Vec<Vec3A>,
    radius: f32,
    stations: Vec<Station>,
    bounds: SceneBounds,
    links: Option<expand::Expansion>,
}

// Test the actual posed follower centres, not the guide or a static
// chord. Followers can have large offsets that compensate for twist.
// Both endpoint radii and numerical error are charged by the caller.
fn simplify(
    points: &[Vec3A],
    stride: usize,
    first: usize,
    last: usize,
    tolerance2: f32,
    emitted: &mut Vec<usize>,
) {
    if last == first + 1 {
        emitted.push(last);
        return;
    }
    let mid = usize::midpoint(first, last);
    let row = |i: usize| &points[i * stride..(i + 1) * stride];
    let a = row(first);
    let b = row(last);
    let valid = (first + 1..last).all(|j| {
        let t = (j - first) as f32 / (last - first) as f32;
        a.iter()
            .zip(b)
            .zip(row(j))
            .all(|((&p, &q), s)| p.lerp(q, t).distance_squared(*s) <= tolerance2)
    });
    if valid {
        emitted.push(last);
    } else {
        simplify(points, stride, first, mid, tolerance2, emitted);
        simplify(points, stride, mid, last, tolerance2, emitted);
    }
}

fn source_guides(frames: &[FiberSurfaceFrame]) -> Option<Vec<Guide>> {
    let mut guides = Vec::new();
    let mut start = 0;
    for (j, frame) in frames.iter().enumerate() {
        let arc = frame.position_arc[3];
        if j == start {
            if arc != 0. {
                return None;
            }
        } else if arc <= frames[j - 1].position_arc[3] {
            return None;
        } else if arc == 1. {
            // Cap recursion even on an unusual imported strand.
            if j - start > 128 {
                return None;
            }
            guides.push(Guide {
                stations: start..j + 1,
                bounds: SceneBounds::from_positions([]),
            });
            start = j + 1;
        }
    }
    (start == frames.len() && start != 0).then_some(guides)
}

impl SceneTubeView {
    /// Bind to a full hair-only partition. Validate its exact topology,
    /// winding and guide boundaries once. Unknown layouts retain their
    /// original draw and cannot lose arbitrary triangles.
    pub async fn new(
        device: &wgpu::Device,
        geometry: &mut SceneGeometry,
        input: &FiberSurfaceInput,
        base: u32,
        pose: Mat4,
    ) -> Option<Self> {
        let guides = source_guides(input.frames())?;
        let followers = input.followers();
        if base.checked_add(input.vertex_count())? as usize > geometry.vertex_capacity
            || !geometry.partitioned_indices
            || !expand::matches_source(&guides, followers, base, &geometry.partition_cache)
        {
            return None;
        }
        let links = if LodPolicy::automatic().is_some()
            || VisibilityMode::configured() != VisibilityMode::Off
        {
            expand::Expansion::new(
                device,
                geometry,
                followers,
                input.frame_count() - guides.len(),
            )
            .await
        } else {
            None
        };
        // The temporary allocation during selection only holds one guide.
        // Retain at most 32 MiB of immutable local offsets. On constrained
        // devices we can still cull whole guides without simplifying them.
        let mut offsets = Vec::new();
        if links.is_some()
            && LodPolicy::automatic().is_some()
            && std::mem::size_of_val(input.offsets()) <= 32 * 1024 * 1024
            && offsets.try_reserve_exact(input.offsets().len()).is_ok()
        {
            offsets.extend(input.offsets().iter().map(|o| Vec3A::from_slice(o)));
        }
        let mut view = Self {
            id: geometry.identity,
            last: None,
            base,
            followers,
            guides,
            radii: input.station_radii(),
            offsets,
            radius: input.radius(),
            stations: Vec::with_capacity(input.frame_count()),
            bounds: SceneBounds::from_positions([]),
            links,
        };
        view.refresh(input.frames(), pose).ok()?;
        // The full partition is immutable except through the link owner.
        geometry.partition_cache = Vec::new();
        Some(view)
    }

    /// Replace CPU bounds when the solved pose is published (possibly less
    /// often than a camera change). Supply the frames and affine transform
    /// accepted by the scatter for this pose, with its original topology.
    /// # Errors
    /// Rejects a changed number of frames.
    pub fn refresh(&mut self, frames: &[FiberSurfaceFrame], pose: Mat4) -> Result<(), SceneError> {
        if frames.len() != self.radii.len() {
            return Err(SceneError::InvalidGeometry);
        }
        self.last = None;
        let linear = Mat3::from_mat4(pose);
        let scale = (linear.transpose() * linear)
            .abs()
            .mul_vec3(Vec3::ONE)
            .max_element()
            .sqrt();
        let absolute = linear.abs();
        let translation = pose.w_axis.truncate().abs();
        self.stations.clear();
        for (f, &radius) in frames.iter().zip(&self.radii) {
            let p = Vec3::from_slice(&f.position_arc);
            // Include f32 roundoff even for translated, cancelling products.
            let size = absolute * (p.abs() + Vec3::splat(radius)) + translation;
            let pad = 64. * f32::EPSILON * (1. + size.max_element());
            self.stations.push(Station {
                point: pose.transform_point3(p),
                radius: radius * scale + pad,
                basis: (linear
                    * Mat3::from_cols(
                        Vec3::from_slice(&f.u_red),
                        Vec3::from_slice(&f.v_green),
                        Vec3::from_slice(&f.w_blue),
                    ))
                .into(),
                margin: 1.001 * self.radius * scale + pad,
            });
        }
        for guide in &mut self.guides {
            guide.bounds = SceneBounds::from_positions(
                self.stations[guide.stations.clone()].iter().flat_map(|s| {
                    let pad = Vec3::splat(s.radius);
                    [s.point - pad, s.point + pad]
                }),
            );
        }
        self.bounds = SceneBounds::from_positions(
            self.guides
                .iter()
                .flat_map(|g| [g.bounds.min, g.bounds.max]),
        );
        Ok(())
    }

    /// Resolve against the camera *now*, even when no worker frame arrived.
    /// A hidden view does not invalidate the last published GPU inputs.
    /// # Errors
    /// Rejects use with a different draw allocation.
    pub fn select(
        &mut self,
        queue: &wgpu::Queue,
        geometry: &mut SceneGeometry,
        camera: SceneCamera,
        model: Mat4,
        size: [u32; 2],
    ) -> Result<bool, SceneError> {
        if self.id != geometry.identity
            || !geometry.partitioned_indices
            || !geometry.partition_cache.is_empty()
            || geometry.index_count == 0
        {
            return Err(SceneError::InvalidGeometry);
        }
        if let Some((previous, transform, viewport, visible)) = self.last
            && (previous, transform, viewport) == (camera, model, size)
        {
            return Ok(visible);
        }
        let cull = VisibilityMode::configured() != VisibilityMode::Off;
        let mvp = camera
            .view_projection()
            .map_err(|_| SceneError::InvalidGeometry)?
            * model;
        if cull && self.bounds.project(mvp, size).is_none() {
            return Ok(false);
        }
        let Some(links) = &mut self.links else {
            return Ok(true);
        };
        let tolerance = LodPolicy::automatic()
            .filter(|_| !self.offsets.is_empty())
            .and_then(|policy| {
                let bounds = camera
                    .lod_bounds(model, self.bounds.min, self.bounds.max)
                    .ok()?;
                let pixels = camera
                    .lod_pixel_scale(bounds.view_min, bounds.view_max, size)
                    .ok()??;
                let value = policy.target_pixels / (pixels * bounds.error_scale);
                value.is_finite().then_some(value as f32)
            })
            .unwrap_or(0.);
        links.begin(tolerance);
        let mut chosen = Vec::with_capacity(24);
        let stride = self.followers as usize;
        let mut points = Vec::new();
        for guide in &self.guides {
            if cull && guide.bounds.project(mvp, size).is_none() {
                continue;
            }
            let start = guide.stations.start;
            let end = guide.stations.end - 1;
            chosen.clear();
            let stations = &self.stations[guide.stations.clone()];
            let margin = stations.iter().map(|s| s.margin).fold(0., f32::max);
            let tolerance = links.tolerance - 2. * margin;
            // Do not spend CPU time testing sub-2mm chords in a portrait.
            if tolerance > 0.002 {
                points.clear();
                let offsets = &self.offsets[start * stride..(end + 1) * stride];
                for (s, fibres) in stations.iter().zip(offsets.chunks_exact(stride)) {
                    let p = Vec3A::from(s.point);
                    points.extend(fibres.iter().map(|&o| p + s.basis * o));
                }
                chosen.push(0);
                simplify(
                    &points,
                    stride,
                    0,
                    end - start,
                    tolerance * tolerance,
                    &mut chosen,
                );
                for i in &mut chosen {
                    *i += start;
                }
            } else {
                chosen.extend(start..=end);
            }
            links.append(self.base, &chosen);
        }
        let visible = links.publish(queue, geometry);
        self.last = Some((camera, model, size, visible));
        Ok(visible)
    }

    /// Encode after selection and before any draw consuming its index stream.
    pub fn encode(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if let Some(links) = &mut self.links {
            links.encode(encoder);
        }
    }
}

#[cfg(test)]
mod tests;
