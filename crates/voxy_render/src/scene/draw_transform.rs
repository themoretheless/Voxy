//! Scene transform that skips writing values it already holds. No other writer
//! may share its uniforms.
use super::{SceneError, SceneTransform};
use glam::Mat4;

/// A [`SceneTransform`] with the bits last written to its two buffers.
#[derive(Debug)]
pub struct DrawTransform {
    uniform: SceneTransform,
    camera: Option<[u32; 16]>,
    material: Option<Material>,
}

#[derive(Debug, PartialEq, Eq)]
struct Material {
    world: [u32; 16],
    tint: [u32; 4],
    light: [u32; 4],
    light_color: [u32; 3],
}

impl Material {
    fn new(world: Mat4, tint: [f32; 4], light: [f32; 4], light_color: [f32; 3]) -> Self {
        Self {
            world: world.to_cols_array().map(f32::to_bits),
            tint: tint.map(f32::to_bits),
            light: light.map(f32::to_bits),
            light_color: light_color.map(f32::to_bits),
        }
    }
}

impl From<SceneTransform> for DrawTransform {
    fn from(uniform: SceneTransform) -> Self {
        Self {
            uniform,
            camera: None,
            material: None,
        }
    }
}

impl DrawTransform {
    /// Writes the model-view-projection matrix unless it is already there.
    ///
    /// # Errors
    /// Returns an error for a non-finite matrix.
    pub fn update_camera(&mut self, queue: &wgpu::Queue, mvp: Mat4) -> Result<(), SceneError> {
        let camera = mvp.to_cols_array().map(f32::to_bits);
        if self.camera.as_ref() != Some(&camera) {
            self.uniform.update(queue, mvp)?;
            self.camera = Some(camera);
        }
        Ok(())
    }

    /// Writes the world matrix, tint and light unless they are already there.
    ///
    /// # Errors
    /// Returns an error for values the scene material rejects.
    pub fn update_material(
        &mut self,
        queue: &wgpu::Queue,
        world: Mat4,
        tint: [f32; 4],
        light: [f32; 4],
        light_color: [f32; 3],
    ) -> Result<(), SceneError> {
        let material = Material::new(world, tint, light, light_color);
        if self.material.as_ref() != Some(&material) {
            // A failure between the two writes must not look up to date.
            self.material = None;
            self.uniform
                .update_scene_material(queue, world, tint, light)?;
            self.uniform.update_scene_light_color(queue, light_color)?;
            self.material = Some(material);
        }
        Ok(())
    }

    /// Both updates at once, for a camera known before the material.
    ///
    /// # Errors
    /// Returns an error for a matrix or material the scene rejects.
    pub fn prepare(
        &mut self,
        queue: &wgpu::Queue,
        mvp: Mat4,
        world: Mat4,
        tint: [f32; 4],
        light: [f32; 4],
        light_color: [f32; 3],
    ) -> Result<&SceneTransform, SceneError> {
        self.update_camera(queue, mvp)?;
        self.update_material(queue, world, tint, light, light_color)?;
        Ok(&self.uniform)
    }

    /// The transform to draw with.
    #[must_use]
    pub const fn uniform(&self) -> &SceneTransform {
        &self.uniform
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rejected_value_is_not_remembered() {
        let (device, queue) = wgpu::Device::noop(&Default::default());
        let renderer = crate::SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let mut transform: DrawTransform = renderer
            .create_transform(&device, Mat4::IDENTITY)
            .unwrap()
            .into();
        let (tint, light, white) = ([1.; 4], [0., 0., 1., 1.], [1.; 3]);
        transform
            .prepare(&queue, Mat4::IDENTITY, Mat4::IDENTITY, tint, light, white)
            .unwrap();
        let camera = transform.camera;
        assert!(camera.is_some() && transform.material.is_some());
        let broken = Mat4::from_cols_array(&[f32::NAN; 16]);
        assert!(transform.update_camera(&queue, broken).is_err());
        assert_eq!(transform.camera, camera);
        // The material may be half written, so it must be written again.
        let color = [2.; 3];
        assert!(
            transform
                .update_material(&queue, Mat4::IDENTITY, tint, light, color)
                .is_err()
        );
        assert!(transform.material.is_none());
    }

    #[test]
    fn material_key_distinguishes_every_uniform_bit() {
        let tint = [1.; 4];
        let light = [0., 0., 1., 1.];
        let light_color = [1.; 3];
        let baseline = Material::new(Mat4::IDENTITY, tint, light, light_color);
        for i in 0..16 {
            let mut cols = Mat4::IDENTITY.to_cols_array();
            cols[i] = f32::from_bits(cols[i].to_bits() ^ 1);
            assert_ne!(
                baseline,
                Material::new(Mat4::from_cols_array(&cols), tint, light, light_color)
            );
        }
        assert_ne!(
            baseline,
            Material::new(Mat4::IDENTITY, tint, [-0., 0., 1., 1.], light_color)
        );
        assert_ne!(
            baseline,
            Material::new(Mat4::IDENTITY, [1., 1., 1., 0.], light, light_color)
        );
        assert_ne!(
            baseline,
            Material::new(Mat4::IDENTITY, tint, light, [0., 1., 1.])
        );
    }
}
