//! Per-view, same-frame visibility for immutable triangle models.
//! Shadow and reflection passes need their own camera or an unfiltered list.
pub(crate) mod occlusion;
pub(crate) mod planes;
mod project;
pub(crate) mod skin;
use crate::SceneMesh;
use glam::Mat4;
use occlusion::{Face, Occluders};
pub use project::{SceneBounds, ScreenBounds};

/// Immutable local data shared by all instances. Only the largest triangle
/// pairs are kept as possible occluders. The box itself never occludes.
#[derive(Debug)]
pub struct SceneVisibilityMesh {
    bounds: SceneBounds,
    faces: Box<[Face]>,
    opaque: bool,
    triangles: usize,
}

impl SceneVisibilityMesh {
    #[must_use]
    pub fn new(mesh: &SceneMesh) -> Self {
        let opaque = mesh.vertices().iter().all(|v| v.color[3] >= 1.);
        Self {
            bounds: SceneBounds::from_mesh(mesh),
            faces: if opaque {
                occlusion::faces(mesh)
            } else {
                Box::default()
            },
            opaque,
            triangles: mesh.indices().len() / 3,
        }
    }

    /// CPU snapshot size, including its bounded list of occluder candidates.
    #[must_use]
    pub fn allocation_bytes(&self) -> u64 {
        (std::mem::size_of::<Self>() + std::mem::size_of_val(self.faces.as_ref())) as u64
    }

    #[must_use]
    pub fn bounds(&self) -> SceneBounds {
        self.bounds
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VisibilityMode {
    Off,
    Frustum,
    #[default]
    Full,
}

impl VisibilityMode {
    /// Desktop diagnostic controls. The standard path enables both stages.
    #[must_use]
    pub fn configured() -> Self {
        static MODE: std::sync::OnceLock<VisibilityMode> = std::sync::OnceLock::new();
        *MODE.get_or_init(|| match std::env::var("VOXY_VISIBILITY").as_deref() {
            Ok("off") => Self::Off,
            Ok("frustum") => Self::Frustum,
            _ => Self::Full,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct VisibilityStats {
    pub tested: usize,
    pub outside: usize,
    pub occluded: usize,
    pub source_triangles: u64,
    pub culled_triangles: u64,
}

/// One entry per submitted part, in original draw order. Unbounded draws and
/// unknown indices fail open. The result has no references into GPU storage.
#[derive(Debug, Default)]
pub struct VisibilityMask {
    visible: Vec<bool>,
    pub stats: VisibilityStats,
}

impl VisibilityMask {
    #[must_use]
    pub fn visible(&self, index: usize) -> bool {
        self.visible.get(index).copied().unwrap_or(true)
    }
}

#[derive(Debug)]
struct Item {
    rect: Option<ScreenBounds>,
    triangles: usize,
}

/// Build one set for each viewport using exact model-view-projection matrices.
/// Uses ordinary zero-to-one depth, with smaller z nearer. For reverse-Z use
/// frustum mode. Never reuse results across camera changes or animation ticks.
#[derive(Debug)]
pub struct SceneVisibility {
    viewport: [u32; 2],
    mode: VisibilityMode,
    items: Vec<Item>,
    blockers: Occluders,
    all_opaque: bool,
}

impl SceneVisibility {
    #[must_use]
    pub fn new(viewport: [u32; 2], mode: VisibilityMode) -> Self {
        Self {
            viewport,
            mode,
            items: Vec::new(),
            blockers: Occluders::default(),
            all_opaque: true,
        }
    }

    /// Submit part in draw order. Set opaque only for an exact static,
    /// double-sided, depth-writing triangle list with no cutouts, displacement,
    /// translucency or LOD substitution. Other parts can still be culled.
    pub fn add(&mut self, mesh: &SceneVisibilityMesh, mvp: Mat4, opaque: bool) -> usize {
        self.add_static(mesh, mvp, opaque, true)
    }

    /// A level chosen later may have a different silhouette. It can still
    /// be known to write opaque fragments (e.g. shared opaque vertex stream),
    /// but its full-detail faces cannot be used to hide any other object.
    pub fn add_static(
        &mut self,
        mesh: &SceneVisibilityMesh,
        mvp: Mat4,
        opaque: bool,
        exact: bool,
    ) -> usize {
        let index = self.push(Some(mesh.bounds), mvp, mesh.triangles);
        if let Some(rect) = self.items[index].rect {
            self.all_opaque &= opaque && mesh.opaque;
            if self.mode == VisibilityMode::Full
                && exact
                && opaque
                && mesh.opaque
                && rect.extent_px().min_element() > 6.
            {
                self.blockers.add(index, &mesh.faces, mvp, self.viewport);
            }
        }
        index
    }

    /// Accept a conservative deformed domain or None when bounds are unknown.
    pub fn add_bounds(
        &mut self,
        bounds: Option<SceneBounds>,
        mvp: Mat4,
        triangles: usize,
    ) -> usize {
        self.all_opaque = false;
        self.push(bounds, mvp, triangles)
    }

    fn push(&mut self, bounds: Option<SceneBounds>, mvp: Mat4, triangles: usize) -> usize {
        let index = self.items.len();
        let rect = match (self.mode, bounds) {
            (VisibilityMode::Off, _) | (_, None) => Some(ScreenBounds::UNCERTAIN),
            (_, Some(aabb)) => aabb.project(mvp, self.viewport),
        };
        self.items.push(Item { rect, triangles });
        index
    }

    #[must_use]
    pub fn finish(self) -> VisibilityMask {
        let mut mask = VisibilityMask {
            visible: Vec::with_capacity(self.items.len()),
            stats: VisibilityStats {
                tested: self.items.len(),
                ..VisibilityStats::default()
            },
        };
        for (index, item) in self.items.into_iter().enumerate() {
            mask.stats.source_triangles += item.triangles as u64;
            let visible = if let Some(rect) = item.rect {
                // When any part might blend while writing depth, a later
                // blocker cannot safely erase an earlier layer behind it.
                if self.blockers.hidden(index, rect, self.all_opaque) {
                    mask.stats.occluded += 1;
                    false
                } else {
                    true
                }
            } else {
                mask.stats.outside += 1;
                false
            };
            if !visible {
                mask.stats.culled_triangles += item.triangles as u64;
            }
            mask.visible.push(visible);
        }
        mask
    }
}

#[cfg(test)]
mod tests;
