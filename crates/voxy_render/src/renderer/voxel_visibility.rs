//! Cull by the quads actually in each layer. Chunk origins are camera
//! relative and can change on reanchoring, so keep all stored boxes local.
mod walls;
use super::{Renderer, actor_draws::Draws, pipelines::ChunkLayerDraws};
use crate::{
    SceneBounds, VisibilityMode,
    visibility::planes::{Clip, Planes},
};
use glam::{Mat4, Vec3};
use std::ops::Range;
use voxy_mesher::{ChunkMesh, FaceDir, Quad};
pub(crate) use walls::Walls as TerrainWalls;

#[derive(Debug, Clone, Copy)]
struct Local {
    min: [u16; 3],
    max: [u16; 3],
}

impl Local {
    const EMPTY: Self = Self {
        min: [u16::MAX; 3],
        max: [0; 3],
    };

    // Match the axis mapping of voxel.wgsl and far_lod.wgsl. Use the
    // actual stream even for a caller-supplied mesh with missing bounds.
    fn run(quads: &[Quad], face: FaceDir) -> Self {
        match face {
            FaceDir::NegX | FaceDir::PosX => Self::aligned::<2, 1>(quads),
            FaceDir::NegY | FaceDir::PosY => Self::aligned::<0, 2>(quads),
            FaceDir::NegZ | FaceDir::PosZ => Self::aligned::<0, 1>(quads),
        }
    }

    fn aligned<const U: usize, const V: usize>(quads: &[Quad]) -> Self {
        let mut local = Self::EMPTY;
        for q in quads {
            let start = q.origin.map(u16::from);
            let mut end = start;
            end[U] += u16::from(q.extent_u.get());
            end[V] += u16::from(q.extent_v.get());
            local.include(Self {
                min: start,
                max: end,
            });
        }
        local
    }

    #[inline]
    fn include(&mut self, other: Self) {
        for i in 0..3 {
            self.min[i] = self.min[i].min(other.min[i]);
            self.max[i] = self.max[i].max(other.max[i]);
        }
    }

    fn layer(quads: &[Quad]) -> Self {
        let mut local = Self::EMPTY;
        for group in quads.chunk_by(|a, b| a.face == b.face) {
            local.include(Self::run(group, group[0].face));
        }
        local
    }

    fn placed(self, origin: Vec3, scale: f32) -> SceneBounds {
        SceneBounds {
            min: origin + Vec3::from_array(self.min.map(f32::from)) * scale,
            max: origin + Vec3::from_array(self.max.map(f32::from)) * scale,
        }
    }
}

#[derive(Debug, Clone)]
struct FaceRun {
    start: u32,
    end: u32,
    face: FaceDir,
    bounds: Local,
}

#[derive(Debug, Clone)]
pub(super) struct Domain {
    pub(super) center: Vec3,
    opaque: Local,
    cutout: Local,
    translucent: Local,
    faces: Box<[FaceRun]>,
    walls: Box<[walls::Wall]>,
}

impl Domain {
    pub(super) fn new(mesh: &ChunkMesh) -> Self {
        // Greedy meshing normally emits up to six consecutive directions.
        // Arbitrarily interleaved input retains one exact range. Never
        // reorder a quad or detach far lighting from its packed index.
        let mut split = mesh.opaque.len() >= 256;
        let mut runs = Vec::with_capacity(if split { 6 } else { 0 });
        let mut opaque = Local::EMPTY;
        let mut start = 0;
        for group in mesh.opaque.chunk_by(|a, b| a.face == b.face) {
            let face = group[0].face;
            let bounds = Local::run(group, face);
            opaque.include(bounds);
            if split {
                if runs.len() == 6 {
                    runs.clear();
                    split = false;
                    continue;
                }
                let end = start + group.len() as u32;
                runs.push(FaceRun {
                    start,
                    end,
                    face,
                    bounds,
                });
                start = end;
            }
        }
        Self {
            center: Vec3::splat(16.),
            opaque,
            cutout: Local::layer(&mesh.cutout),
            translucent: Local::layer(&mesh.translucent),
            faces: runs.into_boxed_slice(),
            walls: walls::candidates(&mesh.opaque),
        }
    }
}

// All built-in voxel materials use a right-handed camera and CCW front
// faces. Reverse-Z changes depth only. The cutout pipeline is two-sided
// and must never be tested for orientation.
struct Facing {
    eye: Vec3,
    ortho: Option<Vec3>,
    edge_on: [bool; 3],
}

impl Facing {
    fn new(vp: Mat4, eye: Vec3) -> Self {
        let ortho = (vp.row(3).truncate() == Vec3::ZERO).then(|| {
            vp.row(0)
                .truncate()
                .cross(vp.row(1).truncate())
                .normalize_or_zero()
        });
        let edge_on = [0, 1, 2].map(|axis| {
            // A tangent projects identically to a point. Only reject these
            // exactly degenerate orthographic projections inside all planes.
            ortho.is_some() && (0..3).any(|i| i != axis && vp.col(i).x == 0. && vp.col(i).y == 0.)
        });
        Self {
            eye,
            ortho,
            edge_on,
        }
    }

    fn may_face(&self, face: FaceDir, b: SceneBounds, inside: bool) -> bool {
        let code = super::pipelines::face_code(face);
        let axis = usize::from(code / 2);
        let positive = !code.is_multiple_of(2);
        // Keep grazing angles for clipping and subpixel raster rounding.
        if let Some(n) = self.ortho {
            if inside && self.edge_on[axis] {
                return false;
            }
            let dot = if positive { n[axis] } else { -n[axis] };
            return dot >= -0.02;
        }
        let extent = (self.eye - b.min).abs().max((self.eye - b.max).abs());
        let margin = 0.025 * extent.max_element() + 0.001;
        if positive {
            self.eye[axis] >= b.min[axis] - margin
        } else {
            self.eye[axis] <= b.max[axis] + margin
        }
    }
}

/// Actual near and far work at the current camera. Counts precede hardware
/// clipping, depth rejection, and the separate skinned/indirect passes.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoxelViewStats {
    pub source_chunks: usize,
    pub visible_chunks: usize,
    /// Whole frustum-intersecting chunks proven hidden by other opaque walls.
    pub occluded_chunks: usize,
    pub source_quads: u64,
    pub submitted_quads: u64,
    pub draws: usize,
}

#[derive(Default)]
pub(super) struct VisibleChunks {
    pub(super) opaque: Vec<Range<u32>>,
    pub(super) cutout: Vec<Range<u32>>,
    pub(super) translucent: Vec<(f32, Range<u32>)>,
    stats: VoxelViewStats,
}

fn push(spans: &mut Vec<Range<u32>>, range: Range<u32>) {
    if let Some(last) = spans.last_mut()
        && last.end == range.start
    {
        last.end = range.end;
    } else {
        spans.push(range);
    }
}

impl ChunkLayerDraws {
    fn position(&self) -> Vec3 {
        Vec3::new(
            self.origin[0] as f32,
            self.origin[1] as f32,
            self.origin[2] as f32,
        )
    }
}

struct View {
    planes: Option<Planes>,
    facing: Option<Facing>,
    walls: Option<walls::Walls>,
    eye: Vec3,
}

impl VisibleChunks {
    #[cfg(test)]
    pub(super) fn new(chunks: &[ChunkLayerDraws], vp: Mat4, eye: Vec3) -> Self {
        Self::for_mode(chunks, vp, eye, VisibilityMode::configured())
    }

    #[cfg(test)]
    fn for_mode(chunks: &[ChunkLayerDraws], vp: Mat4, eye: Vec3, mode: VisibilityMode) -> Self {
        let [near, _] = Self::pair([chunks, &[]], vp, eye, [720, 720], mode);
        near
    }

    #[cfg(test)]
    fn pair(
        chunks: [&[ChunkLayerDraws]; 2],
        vp: Mat4,
        eye: Vec3,
        viewport: [u32; 2],
        mode: VisibilityMode,
    ) -> [Self; 2] {
        Self::prepare(chunks, vp, eye, viewport, mode, None).0
    }

    fn prepare<'a>(
        [near, far]: [&[ChunkLayerDraws]; 2],
        vp: Mat4,
        eye: Vec3,
        viewport: [u32; 2],
        mode: VisibilityMode,
        actor: Option<&'a Renderer>,
    ) -> ([Self; 2], Draws<'a>, Option<TerrainWalls>) {
        if near.is_empty() && far.is_empty() && actor.is_none() {
            return (Default::default(), Draws::Full, None);
        }
        let safe = vp.is_finite()
            && eye.is_finite()
            && vp.to_cols_array().iter().all(|v| v.abs() < f32::MAX / 4.);
        let planes = (safe && mode != VisibilityMode::Off).then(|| Planes::new(vp));
        let facing = (safe && mode == VisibilityMode::Full).then(|| Facing::new(vp, eye));
        let walls = facing
            .as_ref()
            .and_then(|f| walls::Walls::gather(near.iter().chain(far), f, vp, viewport));
        let view = View {
            planes,
            facing,
            walls,
            eye,
        };
        let visible = actor.map_or(Draws::Full, |r| {
            r.actor_draws(
                vp,
                viewport,
                safe && mode != VisibilityMode::Off,
                |bounds| {
                    view.walls
                        .as_ref()
                        .is_some_and(|walls| walls.hides_object(bounds))
                },
            )
        });
        (
            [
                Self::select(near, 0, &view),
                Self::select(far, near.len(), &view),
            ],
            visible,
            // Do not spend plant queries on the ground in an open landscape.
            view.walls.filter(|w| w.vertical),
        )
    }

    fn select(chunks: &[ChunkLayerDraws], first: usize, view: &View) -> Self {
        let View {
            planes,
            facing,
            walls,
            eye,
        } = view;
        let mut result = Self {
            opaque: Vec::with_capacity(chunks.len()),
            ..Default::default()
        };
        result.stats.source_chunks = chunks.len();
        for (index, c) in chunks.iter().enumerate() {
            let origin = c.position();
            let scale = f32::from(c.cell_size);
            // Guard candidate boxes only. An occluder must still cover
            // the unexpanded wall rectangle to prove any rejection.
            let candidate = |local: Local| {
                let b = local.placed(origin, scale);
                let guard = Vec3::splat(super::camera_math::MAX_EDGE_GUARD);
                SceneBounds {
                    min: b.min - guard,
                    max: b.max + guard,
                }
            };
            let classify = |local: Local| {
                planes
                    .as_ref()
                    .map_or(Clip::Inside, |p| p.classify(candidate(local)))
            };
            let mut submitted = 0;
            let source = c.translucent.end - c.opaque.start;
            result.stats.source_quads += u64::from(source);
            if source != 0
                && let Some(walls) = walls
            {
                let mut whole = c.domain.opaque;
                whole.include(c.domain.cutout);
                whole.include(c.domain.translucent);
                if classify(whole) == Clip::Outside {
                    continue;
                }
                if walls.hidden(first + index, candidate(whole)) {
                    result.stats.occluded_chunks += 1;
                    continue;
                }
            }
            if !c.opaque.is_empty() {
                let clip = classify(c.domain.opaque);
                if clip != Clip::Outside {
                    if c.domain.faces.is_empty() || planes.is_none() {
                        push(&mut result.opaque, c.opaque.clone());
                        submitted += c.opaque.end - c.opaque.start;
                    } else {
                        for run in &c.domain.faces {
                            let state = if clip == Clip::Inside {
                                clip
                            } else {
                                classify(run.bounds)
                            };
                            if state == Clip::Outside
                                || facing.as_ref().is_some_and(|f| {
                                    !f.may_face(
                                        run.face,
                                        run.bounds.placed(origin, scale),
                                        state == Clip::Inside,
                                    )
                                })
                            {
                                continue;
                            }
                            push(
                                &mut result.opaque,
                                c.opaque.start + run.start..c.opaque.start + run.end,
                            );
                            submitted += run.end - run.start;
                        }
                    }
                }
            }
            if !c.cutout.is_empty() && classify(c.domain.cutout) != Clip::Outside {
                push(&mut result.cutout, c.cutout.clone());
                submitted += c.cutout.end - c.cutout.start;
            }
            if !c.translucent.is_empty() && classify(c.domain.translucent) != Clip::Outside {
                let center = origin + c.domain.center * scale;
                result
                    .translucent
                    .push((center.distance_squared(*eye), c.translucent.clone()));
                submitted += c.translucent.end - c.translucent.start;
            }
            result.stats.visible_chunks += usize::from(submitted != 0);
            result.stats.submitted_quads += u64::from(submitted);
        }
        result.translucent.sort_by(|a, b| b.0.total_cmp(&a.0));
        result.stats.draws = result.opaque.len() + result.cutout.len() + result.translucent.len();
        result
    }
}

impl Renderer {
    /// Re-evaluate the resident near and far lists for diagnostics outside a
    /// timed pass. Supply the actual render size and projection of that pass.
    #[must_use]
    pub fn voxel_view_stats(&self, size: [u32; 2], perspective: bool) -> [VoxelViewStats; 2] {
        let vp = if perspective {
            super::camera_math::perspective_camera_view_projection(size[0], size[1], self.camera)
        } else {
            super::camera_math::camera_view_projection(size[0], size[1], self.camera)
        };
        // A diagnostic query must not advance actor level history.
        VisibleChunks::prepare(
            [&self.chunk_draws, &self.far_draws],
            vp,
            self.camera.eye,
            size,
            VisibilityMode::configured(),
            None,
        )
        .0
        .map(|list| list.stats)
    }

    // Only the opaque world and actors precede the vegetation receiver
    // pass. The GPU-only indirect stream has no CPU-space proof of bounds.
    pub(super) fn vegetation_receiver_heights(&self) -> Option<[f64; 2]> {
        if self.indirect_mesh.is_some() {
            return None;
        }
        let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
        for chunk in self.chunk_draws.iter().chain(&self.far_draws) {
            let origin = chunk.position();
            let scale = f32::from(chunk.cell_size);
            for local in [
                chunk.domain.opaque,
                chunk.domain.cutout,
                chunk.domain.translucent,
            ] {
                if local.min == Local::EMPTY.min {
                    continue;
                }
                let bounds = local.placed(origin, scale);
                if bounds.min.abs().max(bounds.max.abs()).max_element() > 8192. {
                    return None;
                }
                low = low.min(bounds.min.y);
                high = high.max(bounds.max.y);
            }
        }
        if self.skinned.is_some() {
            let motion = self.skinned_motion.as_ref()?;
            let bounds = self
                .skinned_envelope
                .as_ref()?
                .posed(&motion.joints, &[])?
                .transformed(motion.model)?;
            if bounds.min.abs().max(bounds.max.abs()).max_element() > 8192. {
                return None;
            }
            low = low.min(bounds.min.y);
            high = high.max(bounds.max.y);
        }
        Some([f64::from(low), f64::from(high)])
    }

    pub(super) fn visible_chunks(
        &self,
        vp: Mat4,
        size: [u32; 2],
    ) -> ([VisibleChunks; 2], Draws<'_>, Option<TerrainWalls>) {
        VisibleChunks::prepare(
            [&self.chunk_draws, &self.far_draws],
            vp,
            self.camera.eye,
            size,
            VisibilityMode::configured(),
            self.skinned_envelope.as_ref().map(|_| self),
        )
    }
}

// The photoreal vertex shader expands animal fibres by at most 0.65 px,
// within the one-pixel guard of project(). Decline to cull malformed widths.
pub(super) fn actor_envelope(mesh: &crate::SkinnedMesh) -> Option<crate::SceneSkinEnvelope> {
    for vertex in mesh.vertices() {
        let tag = -vertex.uv[1];
        if tag >= 13000. {
            let mut fraction = tag.fract();
            if fraction >= 0.5 {
                fraction -= 0.5;
            }
            let along = (fraction - 0.0625) / 0.125;
            if along > 1.25 {
                return None;
            }
        }
    }
    Some(crate::SceneSkinEnvelope::from_mesh(mesh))
}

#[cfg(test)]
mod tests;
