//! Visibility of multi-part, simulated and asynchronously published bodies.
use glam::{Mat4, Vec3};
use voxy_render::{SceneBounds, SceneMesh, VisibilityMode};

// The mesh can contain an inactive probe at z=100 and grasped objects.
// Test complete triangle blocks so that these outliers do not force an
// otherwise off-screen character to remain visible. A single visible block
// is sufficient to retain all body draws and compute work.
pub(super) fn body_visible(mesh: &SceneMesh, mvp: Mat4, size: [u32; 2]) -> bool {
    VisibilityMode::configured() == VisibilityMode::Off
        || blocks(mesh, mesh.indices()).any(|block| block.visible(mvp, size))
}

/// Exact CPU appendages and GPU-deformed prefix share one draw. For
/// triangles crossing the boundary, reject only the union of both domains.
pub(super) fn shell_visible(
    mesh: &SceneMesh,
    prefix: usize,
    shell: SceneBounds,
    mvp: Mat4,
    size: [u32; 2],
) -> bool {
    if VisibilityMode::configured() == VisibilityMode::Off || shell.project(mvp, size).is_some() {
        return true;
    }
    let intersects = |chunk: &[u32]| {
        if chunk.iter().all(|&i| (i as usize) < prefix) {
            return false;
        }
        let mut block = blocks(mesh, chunk).next().expect("nonempty block");
        if chunk.iter().any(|&i| (i as usize) < prefix) {
            block.bounds.min = block.bounds.min.min(shell.min);
            block.bounds.max = block.bounds.max.max(shell.max);
        }
        block.visible(mvp, size)
    };
    // A block can span disjoint objects (the skin and a distant accessory).
    // Refine ambiguous blocks without losing triangles crossing the seam.
    mesh.indices()
        .chunks(512 * 3)
        .any(|chunk| intersects(chunk) && chunk.chunks_exact(3).any(intersects))
}

/// A published pose can outlive the camera used to build it. Retain
/// bounds only, never the worker's full mesh or a previous visibility bit.
#[derive(Debug)]
pub(super) struct PublishedBody {
    #[cfg(test)]
    pub(super) time: Option<f64>,
    body: Vec<Block>,
    hair: Option<SceneBounds>,
}

impl PublishedBody {
    // The initial pose can be presented while the first solver step
    // is still running. Include the separate globe layer in body bounds.
    pub(super) fn initial(body: &SceneMesh, combined: Option<&SceneMesh>) -> Self {
        Self {
            #[cfg(test)]
            time: None,
            body: blocks(body, body.indices()).collect(),
            hair: combined.map(Self::hair_bounds),
        }
    }

    fn hair_bounds(mesh: &SceneMesh) -> SceneBounds {
        SceneBounds::from_positions(
            mesh.vertices()
                .iter()
                .filter(|v| v.uv[0] == -7.)
                .map(|v| Vec3::from(v.position)),
        )
    }

    pub(super) fn new(frame: &crate::full_model_worker::Frame) -> Self {
        Self {
            #[cfg(test)]
            time: Some(frame.simulation_time),
            body: blocks(&frame.mesh, &frame.body_indices).collect(),
            hair: (!frame.hair_indices.is_empty()).then(|| Self::hair_bounds(&frame.mesh)),
        }
    }

    pub(super) fn visible(&self, mvp: Mat4, size: [u32; 2]) -> (bool, bool) {
        let all = VisibilityMode::configured() == VisibilityMode::Off;
        (
            all || self.body.iter().any(|b| b.visible(mvp, size)),
            self.hair
                .is_some_and(|b| all || b.project(mvp, size).is_some()),
        )
    }
}

#[derive(Debug)]
struct Block {
    bounds: SceneBounds,
    fibres: bool,
}

fn blocks<'a>(mesh: &'a SceneMesh, indices: &'a [u32]) -> impl Iterator<Item = Block> + 'a {
    indices.chunks(3 * 512).map(|block| {
        let mut fibres = false;
        let bounds = SceneBounds::from_positions(block.iter().map(|&i| {
            let v = &mesh.vertices()[i as usize];
            fibres |= v.uv[0] == -0.25;
            Vec3::from(v.position)
        }));
        Block { bounds, fibres }
    })
}

impl Block {
    fn visible(&self, mvp: Mat4, size: [u32; 2]) -> bool {
        let bounds = self.bounds;
        if bounds.project(mvp, size).is_some() {
            return true;
        }
        if !self.fibres {
            return false;
        }
        // Lashes and brows are expanded in the image plane by up to
        // 27 times an offset shorter than 1 mm. Away from the eye a box
        // of twice this radius bounds the perspective derivative. At an
        // eye crossing keep the draw without relying on this approximation.
        let w = mvp.row(3);
        let nearest = w.dot(((bounds.min + bounds.max) * 0.5).extend(1.))
            - w.truncate().abs().dot((bounds.max - bounds.min) * 0.5);
        if nearest <= 0.0001 + 0.056 * w.truncate().length() {
            return true;
        }
        let pad = Vec3::splat(0.056);
        SceneBounds {
            min: bounds.min - pad,
            max: bounds.max + pad,
        }
        .project(mvp, size)
        .is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_render::SceneVertex;

    #[test]
    fn mixed_faces_keep_the_bridge_between_disjoint_visibility_domains() {
        let tri = |x: f32| {
            [Vec3::ZERO, Vec3::Y, Vec3::Z].map(|p| SceneVertex {
                position: (Vec3::new(x, 0., 0.45) + 0.1 * p).to_array(),
                color: [1.; 4],
                uv: [0.; 2],
            })
        };
        let vertices = [tri(-3.), tri(3.)].concat();
        let shell =
            SceneBounds::from_positions(vertices[..3].iter().map(|v| Vec3::from(v.position)));
        let visible = |indices| {
            let mesh = SceneMesh::new(vertices.clone(), indices).unwrap();
            shell_visible(&mesh, 3, shell, Mat4::IDENTITY, [1024, 768])
        };
        let faces = (0..6).collect::<Vec<_>>();
        if VisibilityMode::configured() != VisibilityMode::Off {
            assert!(!visible(faces.clone()));
        }
        assert!(visible([faces, vec![0, 1, 3]].concat()));
    }
}
