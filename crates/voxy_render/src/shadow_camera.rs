//! Durable projection and caster settings for opaque directional shadows.
use crate::{SceneCamera, SceneProjection, ShadowFilter, ShadowSettings};
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// Calibrated world-space orthographic shadow camera.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DirectionalShadowCamera {
    pub enabled: bool,
    pub center: [f32; 3],
    pub extent: [f32; 3],
    pub up: [f32; 3],
    pub resolution: u32,
    pub bias: f32,
    pub filter: ShadowFilter,
}

/// Explicit opt-in to opaque triangle shadows. Texture alpha/transmission are
/// ignored; do not attach to transparent, cutout or liquid materials.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpaqueShadowCaster {
    pub enabled: bool,
}
impl Default for OpaqueShadowCaster {
    fn default() -> Self {
        Self { enabled: true }
    }
}

impl DirectionalShadowCamera {
    /// Derive the immutable sampling and raster projection for this frame.
    /// # Errors
    /// Rejects invalid dimensions, bias, basis or non-invertible projection.
    pub fn settings(self, direction: Vec3) -> Result<ShadowSettings, String> {
        let up = Vec3::from_array(self.up);
        if !direction.is_finite()
            || direction.length_squared() <= 1e-8
            || !Vec3::from_array(self.center).is_finite()
            || !up.is_finite()
            || up == Vec3::ZERO
            || !self.extent.iter().all(|n| n.is_finite() && *n > 0.)
            || !(1..=4096).contains(&self.resolution)
            || !(0. ..=1.).contains(&self.bias)
        {
            return Err("invalid directional shadow calibration".into());
        }
        let direction = (direction / direction.abs().max_element()).normalize();
        let up = (up / up.abs().max_element()).normalize();
        if direction.cross(up).length_squared() < 1e-8 {
            return Err("shadow camera up is parallel to light direction".into());
        }
        let center = Vec3::from_array(self.center);
        let [w, h, z] = self.extent;
        let camera = SceneCamera {
            eye: center + direction * (z * 0.5),
            target: center,
            up,
            projection: SceneProjection::Orthographic {
                left: -w * 0.5,
                right: w * 0.5,
                bottom: -h * 0.5,
                top: h * 0.5,
                near: 0.,
                far: z,
            },
        };
        let light_from_world = camera.view_projection().map_err(|e| e.to_string())?;
        let det = light_from_world.determinant();
        if !det.is_finite() || det == 0. || !light_from_world.inverse().is_finite() {
            return Err("unrepresentable shadow projection".into());
        }
        Ok(ShadowSettings {
            light_from_world,
            bias: self.bias,
            enabled: self.enabled,
            filter: self.filter,
        })
    }
}
