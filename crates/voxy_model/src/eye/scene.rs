use voxy_render::{ImageAsset, ImageLimits, SceneMesh, SceneVertex};

use super::error::fail;
use super::{EyeError, EyeMesh, EyePart, GeneratedEye, PbrMaterial, Rgba8Image};

/// An anatomical eye surface validated and uploaded through Voxy's scene resource API.
#[derive(Clone, Debug)]
pub struct SceneEyeMesh {
    pub part: EyePart,
    pub geometry: SceneMesh,
    /// Full PBR values remain available even when a particular Voxy shader uses only
    /// a subset of them. The cornea needs a transmissive material path for final display.
    pub material: PbrMaterial,
}

impl EyeMesh {
    /// Converts generated positions, UVs, colors and authored normals into `SceneMesh`.
    pub fn to_scene_mesh(&self) -> Result<SceneMesh, EyeError> {
        let vertices = self
            .vertices
            .iter()
            .map(|vertex| SceneVertex {
                position: vertex.position,
                uv: vertex.uv,
                color: self.material.base_color_factor,
            })
            .collect();
        let normals = self.vertices.iter().map(|vertex| vertex.normal).collect();
        SceneMesh::new(vertices, self.indices.clone())
            .and_then(|mesh| mesh.with_normals(normals))
            .map_err(|error| fail(format!("{} scene mesh: {error}", self.part.as_str())))
    }
}

impl GeneratedEye {
    /// Converts all four parts while retaining their renderer-neutral PBR materials.
    pub fn to_scene_meshes(&self) -> Result<Vec<SceneEyeMesh>, EyeError> {
        self.meshes
            .iter()
            .map(|mesh| {
                Ok(SceneEyeMesh {
                    part: mesh.part,
                    geometry: mesh.to_scene_mesh()?,
                    material: mesh.material,
                })
            })
            .collect()
    }
}

impl Rgba8Image {
    /// Clones this CPU texture into Voxy's validated image resource representation.
    pub fn to_image_asset(&self, limits: ImageLimits) -> Result<ImageAsset, EyeError> {
        ImageAsset::from_rgba(self.width(), self.height(), self.as_raw().to_vec(), limits)
            .map_err(|error| fail(format!("eye image asset: {error}")))
    }
}
