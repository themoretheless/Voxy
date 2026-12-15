//! Desktop authoring and transaction boundary for per-model state machines.
use crate::{
    App, EditorError, ModelFootPlacement, ModelInstance, ModelLocomotion, ModelPart, ModelRetarget,
};
use std::{collections::BTreeMap, sync::Arc};
use voxy_assets::AssetId;
use voxy_model::{ModelAnimation, ModelAnimationGraph as Graph, ModelAsset, ModelGraphBatch};
use voxy_scene::{NodeId, SceneGraph};

fn check_owner(scene: &SceneGraph, owner: NodeId) -> Result<(), EditorError> {
    if scene
        .component::<ModelPart>(owner)?
        .is_some_and(|p| p.node != u32::MAX)
        || scene.component::<ModelLocomotion>(owner)?.is_some()
        || scene.component::<ModelRetarget>(owner)?.is_some()
        || scene
            .component::<ModelFootPlacement>(owner)?
            .is_some_and(|p| !p.feet.is_empty())
    {
        return Err(
            "Bind a graph to a whole model without locomotion, retargeting or foot placement."
                .into(),
        );
    }
    Graph::speed(scene.component::<ModelAnimation>(owner)?)?;
    Ok(())
}

pub(crate) fn prepare(
    scene: &SceneGraph,
    models: &BTreeMap<AssetId, Arc<ModelAsset>>,
    dt: f64,
) -> Result<ModelGraphBatch, String> {
    ModelGraphBatch::prepare(scene, dt, |owner| {
        check_owner(scene, owner).map_err(|e| e.to_string())?;
        let instance = scene
            .component::<ModelInstance>(owner)
            .map_err(|e| e.to_string())?
            .ok_or("A graph needs a model owner.")?;
        models.get(&instance.asset).cloned().ok_or_else(|| {
            format!(
                "Animation graph needs the loaded model {}.",
                instance.asset.0
            )
        })
    })
}

pub(crate) fn bind(
    scene: &mut SceneGraph,
    models: &BTreeMap<AssetId, Arc<ModelAsset>>,
) -> Result<(), String> {
    prepare(scene, models, 0.)?.publish(scene)
}

impl App {
    pub(super) fn validate_graphs(&self, scene: &SceneGraph) -> Result<(), EditorError> {
        for (index, (node, graph)) in scene.components::<Graph>().enumerate() {
            if index >= ModelGraphBatch::LIMIT {
                return Err("Too many model graphs.".into());
            }
            check_owner(scene, node)?;
            let id = scene
                .component::<String>(node)?
                .ok_or("A graph needs a model asset.")?;
            // Resources may still be arriving. Play and export require the final revision.
            if let Some(asset) = self.catalog.snapshot(&AssetId(id.clone())) {
                let model = asset
                    .value()
                    .animated
                    .as_ref()
                    .ok_or("This model has no skeleton.")?;
                graph.clone().bind(model)?;
            }
        }
        Ok(())
    }

    pub(super) fn playing_frame(
        &self,
        owner: NodeId,
        model: &Arc<ModelAsset>,
    ) -> Option<Arc<voxy_animation::AnimatorFrame>> {
        if let Some(controller) = self.scene.component::<Graph>(owner).ok()? {
            controller.frame_for(model)
        } else {
            self.play.animations.frame(owner, model)
        }
    }
}

/// Validate each distinct model once, including dormant owners and prefab expansions.
pub(crate) fn validate_sources(
    scene: &SceneGraph,
    mut resolve: impl FnMut(&AssetId) -> Result<Arc<ModelAsset>, Box<dyn std::error::Error>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut bindings = BTreeMap::<AssetId, Vec<&Graph>>::new();
    for (index, (node, graph)) in scene.components::<Graph>().enumerate() {
        if index >= ModelGraphBatch::LIMIT {
            return Err("Too many model graphs.".into());
        }
        check_owner(scene, node)?;
        let id = scene
            .component::<String>(node)?
            .ok_or("A graph needs a model asset.")?;
        bindings.entry(AssetId(id.clone())).or_default().push(graph);
    }
    for (id, bindings) in bindings {
        let model = resolve(&id)?;
        for graph in bindings {
            graph.clone().bind(&model)?;
        }
    }
    Ok(())
}

impl crate::project::OpenProject {
    pub fn validate_model_graphs(
        &self,
        scene: &SceneGraph,
    ) -> Result<(), Box<dyn std::error::Error>> {
        use crate::import;
        use voxy_assets::{FileInputs, ImportInputs};
        if scene.components::<Graph>().next().is_none() {
            return Ok(());
        }
        let provider = FileInputs::new(&self.root)?;
        validate_sources(scene, |id| {
            let source = self.assets.source(id).ok_or("Missing graph source.")?;
            let mut inputs = ImportInputs::new(import::MODEL_INPUTS, import::MODEL_INPUT_BYTES);
            let asset = import::load_from(
                source,
                &|id, limit| provider.read_optional(id, limit),
                &mut inputs,
            )?;
            inputs
                .finish((), |id, limit| provider.read(id, limit))
                .map_err(|e| format!("Model inputs changed during graph validation. {e:?}"))?;
            asset
                .animated
                .ok_or_else(|| "A graph needs an animated model.".into())
        })
    }
}
