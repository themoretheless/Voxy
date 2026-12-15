//! Per-buffer comparison for opaque draw slots. No other writer shares these
//! uniforms. Rebuilding a scene recreates both buffers and both comparison keys.
use super::{Mat4, SceneTransform};

#[derive(Debug)]
pub(super) struct DrawTransform {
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
    pub(super) fn prepare(
        &mut self,
        queue: &wgpu::Queue,
        mvp: Mat4,
        world: Mat4,
        tint: [f32; 4],
        light: [f32; 4],
        light_color: [f32; 3],
    ) -> Result<&SceneTransform, String> {
        let camera = mvp.to_cols_array().map(f32::to_bits);
        if self.camera.as_ref() != Some(&camera) {
            self.uniform.update(queue, mvp).map_err(|e| e.to_string())?;
            self.camera = Some(camera);
        }
        let material = Material::new(world, tint, light, light_color);
        if self.material.as_ref() != Some(&material) {
            self.uniform
                .update_scene_material(queue, world, tint, light)
                .map_err(|e| e.to_string())?;
            self.uniform
                .update_scene_light_color(queue, light_color)
                .map_err(|e| e.to_string())?;
            self.material = Some(material);
        }
        Ok(&self.uniform)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
