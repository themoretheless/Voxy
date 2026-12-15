//! Bind each owner to its clip source, event track and independently posed skins.
use super::{
    GEOMETRY_BYTES, PartGeometry, ProjectEventSource, ProjectModel, ProjectPlayback,
    RetargetPlayback, clip_event_track, error, root_motion,
};
use std::{collections::BTreeMap, sync::Arc};
use voxy_assets::{AssetId, AssetLocations, ResourcePackage};
use voxy_model::{ModelAnimation, ModelAsset, ModelRetarget};
use voxy_render::{SceneRenderer, SceneSkinInstance, SceneSkinner};
use voxy_scene::{LoadedScene, NodeId};
use wasm_bindgen::JsValue;

pub(super) struct Bindings<'a> {
    pub(super) loaded: &'a LoadedScene,
    pub(super) package: &'a ResourcePackage,
    pub(super) assets: &'a AssetLocations,
    pub(super) models: &'a BTreeMap<AssetId, ProjectModel>,
    pub(super) renderer: &'a SceneRenderer,
    pub(super) skinner: Option<&'a SceneSkinner>,
    pub(super) remaining_geometry: u64,
    pub(super) animation_sources: BTreeMap<AssetId, Arc<ModelAsset>>,
    pub(super) event_sources: Vec<ProjectEventSource>,
}

impl Bindings<'_> {
    pub(super) fn attach(
        &mut self,
        owner: NodeId,
        model: &ProjectModel,
    ) -> Result<Option<ProjectPlayback>, JsValue> {
        let graph = &self.loaded.graph;
        let settings = graph.component::<ModelAnimation>(owner).map_err(error)?;
        let profile = graph.component::<ModelRetarget>(owner).map_err(error)?;
        let playback = if let Some(animation) = &model.animation {
            let retarget = profile
                .map(|profile| {
                    RetargetPlayback::load(
                        self.package,
                        self.assets,
                        self.models,
                        &mut self.animation_sources,
                        profile,
                        animation,
                    )
                })
                .transpose()?;
            let source = retarget
                .as_ref()
                .map_or(animation.as_ref(), |retarget| retarget.source.as_ref());
            let mut settings = settings.cloned().unwrap_or_else(|| ModelAnimation {
                clip: (!source.animations.is_empty()).then_some(0),
                ..Default::default()
            });
            settings
                .validate(
                    Some(source.animations.len()),
                    Some(source.skeleton.joints().len()),
                )
                .map_err(error)?;
            settings.clip = settings.resolve_clip(source).map_err(error)?;
            let root_basis =
                root_motion::root_basis(graph, owner, source, &settings, retarget.as_ref())?;
            if !settings.events.is_empty()
                && settings.speed > 0.0
                && let Some(index) = settings.clip
            {
                let track =
                    clip_event_track(&settings, &source.animations[index]).map_err(error)?;
                let identity = self
                    .loaded
                    .identity(owner)
                    .ok_or_else(|| error("unidentified animation event owner"))?;
                self.event_sources.push(ProjectEventSource {
                    owner,
                    identity: identity.0.clone(),
                    track,
                    speed: f64::from(settings.speed),
                });
            }
            let initial = ProjectPlayback::sample(animation, &settings, 0, retarget.as_ref())?;
            let skins = self.skins(model, animation, &initial)?;
            Some(ProjectPlayback {
                settings,
                retarget,
                skins,
                root_basis,
                sampled: None,
            })
        } else {
            if profile.is_some() {
                return Err(error("retarget target must contain an animation rig"));
            }
            if settings.is_some() {
                return Err(error("model animation requires an animated model"));
            }
            None
        };
        Ok(playback)
    }

    fn skins(
        &mut self,
        model: &ProjectModel,
        animation: &ModelAsset,
        initial: &voxy_animation::AnimatorFrame,
    ) -> Result<Vec<Option<SceneSkinInstance>>, JsValue> {
        let weights = animation.frame_weights(initial).map_err(error)?;
        let mut skins = Vec::with_capacity(model.parts.len());
        for (part, weights) in model.parts.iter().zip(weights) {
            let skin = if let PartGeometry::Skin { source, color } = &part.geometry {
                let skinner = self
                    .skinner
                    .ok_or_else(|| error("missing project skinner"))?;
                let live = GEOMETRY_BYTES - self.remaining_geometry;
                let instance = if weights.is_empty() {
                    skinner.create_instance(
                        self.renderer,
                        source.clone(),
                        &initial.skin_matrices,
                        *color,
                        live,
                        GEOMETRY_BYTES,
                    )
                } else {
                    skinner.create_morph_instance(
                        self.renderer,
                        source.clone(),
                        &initial.skin_matrices,
                        &weights,
                        *color,
                        live,
                        GEOMETRY_BYTES,
                    )
                }
                .map_err(error)?;
                self.remaining_geometry -= instance.allocation_bytes();
                Some(instance)
            } else {
                None
            };
            skins.push(skin);
        }
        Ok(skins)
    }
}
