//! What the active light, the fog and the shadow of a scene ask the renderer to do.
use crate::PresentationError;
use voxy_render::{
    DirectionalScatteringOptions, DirectionalShadowCamera, ExtinctionGridView, OpaqueShadowCaster,
};
use voxy_scene::{DirectionalLight, FogBounds, FogVolume, NodeId, SceneGraph, SceneMaterial};

#[cfg(test)]
mod tests;

/// The fog of one frame.
#[derive(Clone, Copy, Debug)]
pub struct FogScene {
    /// Optical properties of the medium.
    pub volume: FogVolume,
    /// Box the medium fills, in world space.
    pub bounds: FogBounds,
    /// Light authored in the scene. Without one the fog only absorbs: a default
    /// preview light must not brighten the medium of an unlit scene.
    pub light: Option<DirectionalLight>,
}

impl FogScene {
    /// The medium as a grid of one uniform cell.
    #[must_use]
    pub fn grid(&self) -> ExtinctionGridView<'_> {
        ExtinctionGridView {
            origin: self.bounds.origin,
            spacing: self.bounds.extent,
            shape: [1; 3],
            extinction_m_inverse: std::slice::from_ref(&self.volume.extinction_m_inverse),
        }
    }

    /// How the medium scatters the light of the scene.
    #[must_use]
    pub fn scattering(&self) -> Option<DirectionalScatteringOptions> {
        self.light.map(|light| DirectionalScatteringOptions {
            direction_to_light: light.direction,
            irradiance_rgb: light.irradiance(),
            albedo: self.volume.single_scattering_albedo,
            asymmetry: self.volume.asymmetry,
            samples: self.volume.samples,
        })
    }
}

/// The enabled shadow camera of the active light, with the direction to that light.
///
/// # Errors
/// Fails when the scene graph rejects the lookup.
pub fn active_shadow(
    scene: &SceneGraph,
) -> Result<Option<(DirectionalShadowCamera, [f32; 3])>, PresentationError> {
    let Some((owner, light)) = DirectionalLight::active(scene) else {
        return Ok(None);
    };
    Ok(scene
        .component::<DirectionalShadowCamera>(owner)?
        .filter(|camera| camera.enabled)
        .map(|camera| (*camera, light.direction)))
}

/// Whether any visible model is lit. Without fog a shadow is useless when no
/// model can receive it; fog receives light regardless of the models.
#[must_use]
pub fn has_lit_receiver(scene: &SceneGraph) -> bool {
    scene.active_components::<String>().any(|(node, _)| {
        scene
            .component::<SceneMaterial>(node)
            .ok()
            .flatten()
            .is_none_or(|material| material.lit)
    })
}

/// Whether a node opted into casting opaque shadows.
///
/// # Errors
/// Fails when the scene graph rejects the lookup.
pub fn casts_shadow(scene: &SceneGraph, node: NodeId) -> Result<bool, PresentationError> {
    Ok(scene
        .component::<OpaqueShadowCaster>(node)?
        .is_some_and(|caster| caster.enabled))
}
