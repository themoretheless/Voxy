//! Collect visible world draws before selecting a shared projection for
//! geometry and depth-based composition. Overlays are appended afterwards.
use super::model_upload::select_geometry;
use super::{ClipOverride, PartGeometry, ProjectInstance, ProjectModel, error, shadows::Shadows};
use glam::Mat4;
use std::collections::BTreeMap;
use voxy_render::{
    DrawTransform, SceneCamera, SceneDepthBounds, SceneDraw, SceneGeometry, SceneLodHistory,
    SceneSkinner, SceneTexture, ShadowDraw,
};
use voxy_scene::{DirectionalLight, NodeId, SceneGraph};
use wasm_bindgen::JsValue;

/// One draw waiting for the final camera.
struct Draw<'a> {
    geometry: &'a SceneGeometry,
    texture: &'a SceneTexture,
    transform: &'a mut DrawTransform,
}

#[derive(Default)]
pub(super) struct Batch<'a> {
    draws: Vec<Draw<'a>>,
    placements: Vec<(Mat4, Option<&'a SceneDepthBounds>)>,
    casters: Vec<ShadowDraw<'a>>,
}

impl<'a> Batch<'a> {
    pub(super) fn prepare(
        self,
        camera: Option<SceneCamera>,
        shadow: Option<&Shadows>,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
    ) -> Result<(Option<SceneCamera>, Vec<SceneDraw<'a>>), JsValue> {
        let camera = camera.map(|c| c.fit_opaque_depth(self.placements.iter().copied()));
        let vp = camera
            .map_or(Ok(Mat4::IDENTITY), SceneCamera::view_projection)
            .map_err(error)?;
        let mut draws = Vec::with_capacity(self.draws.len());
        for (draw, (world, _)) in self.draws.into_iter().zip(self.placements) {
            draw.transform
                .update_camera(queue, vp * world)
                .map_err(error)?;
            draws.push(SceneDraw {
                geometry: draw.geometry,
                texture: draw.texture,
                transform: draw.transform.uniform(),
                overlay: false,
            });
        }
        if let Some(shadow) = shadow {
            shadow.map.encode(encoder, &self.casters).map_err(error)?;
        }
        Ok((camera, draws))
    }
}

pub(super) struct World<'a> {
    pub(super) graph: &'a SceneGraph,
    pub(super) light: Option<DirectionalLight>,
    pub(super) shadow: Option<&'a Shadows>,
    pub(super) fallback: &'a SceneTexture,
    pub(super) tick: u64,
    pub(super) overrides: &'a BTreeMap<NodeId, ClipOverride>,
    pub(super) skinner: Option<&'a SceneSkinner>,
    pub(super) update_skins: bool,
    pub(super) camera: Option<SceneCamera>,
    pub(super) viewport: [u32; 2],
    pub(super) lod_histories: &'a mut BTreeMap<NodeId, SceneLodHistory>,
}

impl<'a> World<'a> {
    #[expect(
        clippy::too_many_lines,
        reason = "static, skinned and certified LOD parts share one shadow, material and draw path"
    )]
    pub(super) fn add(
        &mut self,
        batch: &mut Batch<'a>,
        instance: &'a mut ProjectInstance,
        model: &'a ProjectModel,
        world: Mat4,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
    ) -> Result<(), JsValue> {
        let material = self
            .graph
            .component::<voxy_scene::SceneMaterial>(instance.owner)
            .map_err(error)?
            .copied();

        let caster = if self.shadow.is_some()
            && voxy_presentation::casts_shadow(self.graph, instance.owner).map_err(error)?
        {
            self.shadow
        } else {
            None
        };
        let sampled = match (model.animation.as_ref(), instance.playback.as_mut()) {
            (Some(model), Some(playback)) => {
                if let Some(state) = self.overrides.get(&instance.owner) {
                    Some((&state.pose, &playback.skins))
                } else {
                    playback.update_pose(model, self.tick)?;
                    playback
                        .sampled
                        .as_ref()
                        .map(|pose| (pose, &playback.skins))
                }
            }
            _ => None,
        };
        let mesh_matrix = sampled.map_or(Mat4::IDENTITY, |(pose, _)| pose.mesh_matrix);
        for (index, (part, transform)) in
            model.parts.iter().zip(&mut instance.transforms).enumerate()
        {
            let (geometry, matrix, bounds) = match &part.geometry {
                PartGeometry::Static(geometry) => (
                    &geometry.geometry,
                    mesh_matrix * part.matrix,
                    geometry.bounds.as_ref(),
                ),
                PartGeometry::Skin { .. } => {
                    let (pose, skins) =
                        sampled.ok_or_else(|| error("missing project skin pose"))?;
                    let skin = skins[index]
                        .as_ref()
                        .ok_or_else(|| error("missing project skin instance"))?;
                    if self.update_skins {
                        let skinner = self
                            .skinner
                            .ok_or_else(|| error("missing project skinner"))?;
                        let prepared = if pose.weights[index].is_empty() {
                            skinner.prepare_pose(skin, &pose.joints)
                        } else {
                            skinner.prepare_morph_pose(skin, &pose.joints, &pose.weights[index])
                        }
                        .map_err(error)?;
                        skinner
                            .encode_prepared_pose(queue, encoder, &prepared)
                            .map_err(error)?;
                    }
                    let geometry = instance
                        .skinned_lod
                        .as_ref()
                        .and_then(|state| {
                            state
                                .selected
                                .filter(|&level| level > 0)
                                .and_then(|level| state.gpu_levels.get(&level))
                        })
                        .map_or(skin.geometry(), |level| level.geometry());
                    (geometry, part.matrix, None)
                }
                PartGeometry::CpuSkin { .. } => {
                    let geometry = instance
                        .skinned_lod
                        .as_ref()
                        .and_then(|state| {
                            state
                                .selected
                                .filter(|&level| level > 0)
                                .and_then(|level| state.cpu_levels.get(&level))
                        })
                        .map(|(geometry, _)| geometry)
                        .or(instance.cpu_geometry[index].as_ref())
                        .ok_or_else(|| error("missing project CPU skin geometry"))?;
                    (geometry, part.matrix, None)
                }
                PartGeometry::CpuMorph => {
                    let geometry = instance
                        .skinned_lod
                        .as_ref()
                        .and_then(|state| {
                            state
                                .selected
                                .filter(|&level| level > 0)
                                .and_then(|level| state.cpu_levels.get(&level))
                        })
                        .map(|(geometry, _)| geometry)
                        .or(instance.cpu_geometry[index].as_ref())
                        .ok_or_else(|| error("missing project CPU morph geometry"))?;
                    (geometry, part.matrix, None)
                }
                PartGeometry::Lod => {
                    let lod = model
                        .lod
                        .as_ref()
                        .ok_or_else(|| error("missing project LOD model"))?;
                    let history = self.lod_histories.entry(instance.owner).or_default();
                    let geometry = select_geometry(
                        lod,
                        self.camera,
                        world * part.matrix,
                        self.viewport,
                        history,
                    )
                    .ok_or_else(|| error("missing static project LOD model"))?;
                    (geometry, part.matrix, None)
                }
                PartGeometry::PartLod(node) => {
                    let lod = model
                        .part_lods
                        .get(node)
                        .ok_or_else(|| error("missing static project part LOD model"))?;
                    let history = self.lod_histories.entry(instance.owner).or_default();
                    let geometry = select_geometry(
                        lod,
                        self.camera,
                        world * part.matrix,
                        self.viewport,
                        history,
                    )
                    .ok_or_else(|| error("missing static project part LOD model"))?;
                    (geometry, part.matrix, None)
                }
            };
            let model_world = world * matrix;
            if let Some(shadow) = caster {
                batch.casters.push(
                    shadow
                        .map
                        .prepare(geometry, shadow.matrix * model_world)
                        .map_err(error)?,
                );
            }
            batch.placements.push((model_world, bounds));
            if material.is_some() || self.light.is_some() {
                let surface = material.unwrap_or_default();
                transform
                    .update_material(
                        queue,
                        model_world,
                        surface.tint,
                        surface.direct_light(self.light),
                        surface.light_color(self.light),
                    )
                    .map_err(error)?;
            }
            batch.draws.push(Draw {
                geometry,
                texture: part.texture.as_deref().unwrap_or(self.fallback),
                transform,
            });
        }
        Ok(())
    }
}
