//! An opt-in depth pass for the same opaque casters used in desktop Play.
use super::{Gpu, error};
use glam::{Mat4, Vec3};
use voxy_render::{
    DirectionalShadowCamera, OpaqueShadowCaster, SceneRenderer, ShadowMap, scene_fog::RasterFogPass,
};
use voxy_scene::{DirectionalLight, NodeId, SceneGraph};
use wasm_bindgen::JsValue;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Projection {
    camera: DirectionalShadowCamera,
    direction: [f32; 3],
}

#[derive(Debug)]
pub(super) struct Shadows {
    pub(super) map: ShadowMap,
    pub(super) matrix: Mat4,
    settings: voxy_render::ShadowSettings,
}

pub(super) fn validate(graph: &SceneGraph) -> Result<(), JsValue> {
    for (node, shadow) in graph.components::<DirectionalShadowCamera>() {
        let light = graph
            .component::<DirectionalLight>(node)
            .map_err(error)?
            .ok_or_else(|| error("shadow camera requires a light"))?;
        shadow
            .settings(Vec3::from_array(light.direction))
            .map_err(error)?;
    }
    for (node, _) in graph.components::<OpaqueShadowCaster>() {
        if graph.component::<String>(node).map_err(error)?.is_none() {
            return Err(error("opaque shadow caster requires a model"));
        }
    }
    Ok(())
}

fn active(graph: &SceneGraph, fog: bool) -> Result<Option<Projection>, JsValue> {
    let Some((owner, light)) = DirectionalLight::active(graph) else {
        return Ok(None);
    };
    if !fog
        && !graph.active_components::<String>().any(|(node, _)| {
            graph
                .component::<voxy_scene::SceneMaterial>(node)
                .ok()
                .flatten()
                .is_none_or(|m| m.lit)
        })
    {
        return Ok(None);
    }
    Ok(graph
        .component::<DirectionalShadowCamera>(owner)
        .map_err(error)?
        .filter(|camera| camera.enabled)
        .map(|camera| Projection {
            camera: *camera,
            direction: light.direction,
        }))
}

impl Shadows {
    pub(super) fn build(gpu: Gpu<'_>, projection: Projection) -> Result<Self, JsValue> {
        let settings = projection
            .camera
            .settings(Vec3::from_array(projection.direction))
            .map_err(error)?;
        let n = projection.camera.resolution;
        if n > gpu.device.limits().max_texture_dimension_2d {
            return Err(error("shadow map exceeds browser device dimensions"));
        }
        let map = ShadowMap::new(gpu.device, n, n).map_err(error)?;
        Ok(Self {
            settings,
            map,
            matrix: settings.light_from_world,
        })
    }

    pub(super) fn casts(graph: &SceneGraph, owner: NodeId) -> Result<bool, JsValue> {
        graph
            .component::<OpaqueShadowCaster>(owner)
            .map(|caster| caster.is_some_and(|c| c.enabled))
            .map_err(error)
    }
}

/// Only the light binding and its world renderer depend on which scene group
/// is currently visible. Model buffers, playback state and UI stay in place.
#[derive(Debug)]
pub(super) struct Lighting {
    pub(super) shadow: Option<Shadows>,
    pub(super) fog: Option<Box<RasterFogPass>>,
    pub(super) direct: Option<Box<SceneRenderer>>,
    projection: Option<Projection>,
}

impl Lighting {
    pub(super) fn new(gpu: Gpu<'_>, graph: &SceneGraph) -> Result<Self, JsValue> {
        let fog = voxy_scene::FogVolume::active_single(graph)
            .map_err(error)?
            .is_some();
        Self::build(gpu, active(graph, fog)?, fog)
    }

    fn build(gpu: Gpu<'_>, projection: Option<Projection>, fog: bool) -> Result<Self, JsValue> {
        let shadow = projection.map(|p| Shadows::build(gpu, p)).transpose()?;
        let format = gpu.renderer.color_format();
        let binding = shadow.as_ref().map(|s| (&s.map, s.settings));
        let (fog, direct) = if fog {
            let pass = RasterFogPass::new(gpu.device, format, binding).map_err(error)?;
            (Some(Box::new(pass)), None)
        } else if let Some((map, settings)) = binding {
            let world = SceneRenderer::new_shadowed_lambert(gpu.device, format, map, settings)
                .map_err(error)?;
            (None, Some(Box::new(world)))
        } else {
            (None, None)
        };
        Ok(Self {
            shadow,
            fog,
            direct,
            projection,
        })
    }

    pub(super) fn refresh(
        &mut self,
        gpu: Gpu<'_>,
        graph: &SceneGraph,
        fog: bool,
    ) -> Result<(), JsValue> {
        let projection = active(graph, fog)?;
        if self.projection != projection || self.fog.is_some() != fog {
            *self = Self::build(gpu, projection, fog)?;
        }
        Ok(())
    }
}
