//! Direct evidence of coverage from greedy opaque quads, in either terrain
//! ring. Never fill gaps, infer solids from a chunk box or reuse a result
//! after a camera move. All opaque terrain writes depth before translucency.
use super::{ChunkLayerDraws, Facing, Local};
use crate::{SceneBounds, visibility::occlusion::Occluders};
use glam::{Mat4, Vec2};
use voxy_mesher::{FaceDir, Quad};

#[derive(Debug, Clone, Copy)]
pub(super) struct Wall {
    face: FaceDir,
    rect: Local,
}

fn axis(face: FaceDir) -> usize {
    usize::from(super::super::pipelines::face_code(face) / 2)
}

pub(super) fn candidates(quads: &[Quad]) -> Box<[Wall]> {
    // Only the largest real rectangle per direction. Interleaved input
    // and either diagonal are valid. Never combine across a T-junction.
    let mut largest = [0; 6];
    let mut panels = [None; 6];
    for q in quads {
        let w = q.extent_u.get();
        let h = q.extent_v.get();
        if w.min(h) < 8 {
            continue;
        }
        let dir = usize::from(super::super::pipelines::face_code(q.face));
        let area = u16::from(w) * u16::from(h);
        if area > largest[dir] {
            largest[dir] = area;
            panels[dir] = Some(Wall {
                face: q.face,
                rect: Local::run(std::slice::from_ref(q), q.face),
            });
        }
    }
    panels.into_iter().flatten().collect()
}

pub(crate) struct Walls {
    pub(super) vertical: bool,
    occluders: Occluders,
    vp: Mat4,
    viewport: [u32; 2],
    size: Vec2,
}

impl Walls {
    pub(super) fn gather<'a>(
        chunks: impl Iterator<Item = &'a ChunkLayerDraws>,
        facing: &Facing,
        vp: Mat4,
        viewport: [u32; 2],
    ) -> Option<Self> {
        if viewport.contains(&0) {
            return None;
        }
        let size = Vec2::new(viewport[0] as f32, viewport[1] as f32);
        let mut vertical = false;
        let mut occluders = Occluders::default();
        for (index, c) in chunks.enumerate() {
            for wall in &c.domain.walls {
                let b = wall.rect.placed(c.position(), f32::from(c.cell_size));
                let a = axis(wall.face);
                let sign = if super::super::pipelines::face_code(wall.face).is_multiple_of(2) {
                    -1.
                } else {
                    1.
                };
                let to_eye = facing.ortho.unwrap_or(facing.eye - b.min);
                // Silhouette and edge-on cases may be affected by rounding.
                if sign * to_eye[a] <= 0.025 * to_eye.abs().max_element() {
                    continue;
                }
                let mut p = b.min;
                let mut q = b.min;
                p[(a + 1) % 3] = b.max[(a + 1) % 3];
                q[(a + 2) % 3] = b.max[(a + 2) % 3];
                if occluders.add_reverse_quad(index, [b.min, p, b.max, q], vp, size) {
                    vertical |= a != 1;
                }
            }
        }
        if occluders.is_empty() {
            return None;
        }
        Some(Self {
            vertical,
            occluders,
            vp,
            viewport,
            size,
        })
    }

    pub(crate) fn hides_object(&self, bounds: SceneBounds) -> bool {
        self.hidden(usize::MAX, bounds)
    }

    pub(super) fn hidden(&self, index: usize, bounds: SceneBounds) -> bool {
        bounds
            .project(self.vp, self.viewport)
            .is_some_and(|rect| self.occluders.hidden_reversed(index, rect, self.size))
    }
}
