use super::mesh::generate_meshes;
use super::texture::generate_textures;
use super::{EyeConfig, EyeError, EyeMesh, EyePart, EyePose, EyeTextures};

/// Complete generated asset. Mesh order is sclera, iris, pupil, cornea.
#[derive(Clone, Debug)]
pub struct GeneratedEye {
    pub config: EyeConfig,
    pub meshes: Vec<EyeMesh>,
    pub textures: EyeTextures,
}

impl GeneratedEye {
    #[must_use]
    pub fn mesh(&self, part: EyePart) -> &EyeMesh {
        self.meshes
            .iter()
            .find(|mesh| mesh.part == part)
            .expect("generator always emits all four anatomical parts")
    }

    /// Applies an absolute gaze rotation and pupil diameter without rebuilding textures.
    /// Existing material overrides are retained, so repeated animation updates are cheap.
    pub fn apply_pose(&mut self, pose: EyePose) -> Result<(), EyeError> {
        pose.validate()?;
        let mut config = self.config;
        config.anatomy.pupil_radius_mm = pose.pupil_diameter_mm * 0.5;
        config.validate()?;
        let mut meshes = generate_meshes(&config);
        for (mesh, previous) in meshes.iter_mut().zip(&self.meshes) {
            mesh.material = previous.material;
            for vertex in &mut mesh.vertices {
                vertex.position =
                    (pose.gaze_rotation * glam::Vec3::from_array(vertex.position)).to_array();
                vertex.normal =
                    (pose.gaze_rotation * glam::Vec3::from_array(vertex.normal)).to_array();
                let tangent = pose.gaze_rotation
                    * glam::Vec3::new(vertex.tangent[0], vertex.tangent[1], vertex.tangent[2]);
                vertex.tangent[..3].copy_from_slice(&tangent.to_array());
            }
        }
        self.meshes = meshes;
        Ok(())
    }

    /// Total number of triangles across all anatomical parts.
    #[must_use]
    pub fn triangle_count(&self) -> usize {
        self.meshes.iter().map(|mesh| mesh.indices.len() / 3).sum()
    }
}

/// Generates all geometry and textures without filesystem, network or renderer access.
pub fn generate(config: &EyeConfig) -> Result<GeneratedEye, EyeError> {
    config.validate()?;
    Ok(GeneratedEye {
        config: *config,
        meshes: generate_meshes(config),
        textures: generate_textures(config),
    })
}
