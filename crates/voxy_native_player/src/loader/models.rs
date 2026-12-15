//! Share one decoded revision between fixed-step model playback and uploads.
use super::{LoadedPlayerProject, StandaloneLocomotion, StandaloneModelPart};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use voxy_assets::{AssetId, AssetSourceProvider, SourcePath};
use voxy_model::{
    ImportedGltf, ModelAnimationGraph as Graph, ModelAsset, ModelGraphBatch, ModelLimits,
    ModelRetarget, import_project_gltf,
};
use voxy_model_runtime::{ModelInstance, locomotion};
use voxy_scene::{LoadedScene, NodeId, SceneGraph};

#[derive(Debug)]
pub(crate) struct Skin {
    pub asset: Arc<ModelAsset>,
    pub images: Vec<voxy_render::ImageAsset>,
    pub skinned_lod: Option<Arc<voxy_render::SkinnedLodMesh>>,
}

pub(crate) fn read_gltf(
    provider: &AssetSourceProvider,
    source: &SourcePath,
) -> Result<(Vec<u8>, ImportedGltf), String> {
    let raw = provider.read(&source.observation_id(), 16 * 1024 * 1024)?;
    let imported = import_project_gltf::<Box<dyn std::error::Error>>(&raw, |uri| {
        let sibling = source.sibling(uri)?;
        Ok(provider.read(&sibling.observation_id(), 16 * 1024 * 1024)?)
    })
    .map_err(|e| e.to_string())?;
    Ok((raw, imported))
}

pub(crate) fn parse_skin(raw: &[u8], buffers: &[Vec<u8>]) -> Result<Arc<ModelAsset>, String> {
    let refs: Vec<_> = buffers.iter().map(Vec::as_slice).collect();
    ModelAsset::parse_animated(
        raw,
        &refs,
        ModelLimits {
            bytes: 32 * 1024 * 1024,
            vertices: 65_536,
            indices: 196_608,
            keys: 65_536,
        },
    )
    .map(Arc::new)
    .map_err(|e| e.to_string())
}

#[derive(Debug, Default)]
pub(crate) struct ModelResources {
    pub revisions: BTreeMap<AssetId, Arc<ModelAsset>>,
    skins: BTreeMap<String, Skin>,
    static_lods: BTreeMap<AssetId, Arc<super::lod::StaticLodAsset>>,
}

fn asset_id(scene: &SceneGraph, owner: NodeId) -> Result<&str, String> {
    if scene
        .component::<StandaloneModelPart>(owner)
        .map_err(|e| e.to_string())?
        .is_some_and(|p| p.node != u32::MAX)
        || scene
            .component::<ModelRetarget>(owner)
            .map_err(|e| e.to_string())?
            .is_some()
        || scene
            .component::<StandaloneLocomotion>(owner)
            .map_err(|e| e.to_string())?
            .is_some()
        || scene
            .component::<voxy_gameplay::ModelFootPlacement>(owner)
            .map_err(|e| e.to_string())?
            .is_some_and(|p| !p.feet.is_empty())
    {
        return Err("Incompatible model graph binding.".into());
    }
    scene
        .component::<String>(owner)
        .map_err(|e| e.to_string())?
        .map(String::as_str)
        .ok_or_else(|| "Missing graph model.".into())
}

impl ModelResources {
    #[expect(
        clippy::too_many_lines,
        reason = "static and skinned .vmodel resources join the animated publication pass"
    )]
    pub fn load(project: &mut LoadedPlayerProject) -> Result<Self, String> {
        let mut models = Self::default();
        let graph = &mut project.loaded.graph;
        let bindings: Vec<_> = graph
            .components::<String>()
            .map(|(owner, asset)| (owner, AssetId(asset.clone())))
            .collect();
        let visible: BTreeSet<_> = bindings.iter().map(|(_, asset)| asset.clone()).collect();
        let sources: BTreeSet<_> = graph
            .components::<ModelRetarget>()
            .map(|(_, profile)| AssetId(profile.source.clone()))
            .collect();
        let mut retained_pixels = 0usize;
        for id in visible.union(&sources) {
            let source = project
                .assets
                .source(id)
                .ok_or_else(|| format!("Unknown model asset {}.", id.0))?;
            let extension = std::path::Path::new(source.as_str())
                .extension()
                .and_then(|extension| extension.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if extension == "vmodel" {
                let loaded = super::lod::load_lod_model(&project.provider, source)
                    .map_err(|error| format!("model {}: {error}", id.0))?;
                match loaded {
                    super::lod::LoadedLodModel::Static(static_asset) => {
                        if sources.contains(id) {
                            return Err("Retarget source needs an animation rig.".into());
                        }
                        if visible.contains(id) {
                            models
                                .static_lods
                                .insert(id.clone(), Arc::new(static_asset));
                        }
                    }
                    super::lod::LoadedLodModel::Skinned(skinned) => {
                        models.revisions.insert(id.clone(), skinned.model.clone());
                        if visible.contains(id) {
                            for image in &skinned.images {
                                retained_pixels = retained_pixels
                                    .checked_add(image.rgba().len())
                                    .filter(|&n| n <= 256 * 1024 * 1024)
                                    .ok_or("Model texture budget exceeded.")?;
                            }
                            models.skins.insert(
                                id.0.clone(),
                                Skin {
                                    asset: skinned.model,
                                    images: skinned.images,
                                    skinned_lod: Some(skinned.lod),
                                },
                            );
                        }
                    }
                }
                continue;
            }
            if extension == "obj" {
                if sources.contains(id) {
                    return Err("Retarget source needs an animation rig.".into());
                }
                continue;
            }
            let raw = project
                .provider
                .read(&source.observation_id(), 16 * 1024 * 1024)?;
            let imported =
                voxy_model::import_playback_gltf::<Box<dyn std::error::Error>>(&raw, |uri| {
                    let sibling = source.sibling(uri)?;
                    Ok(project
                        .provider
                        .read(&sibling.observation_id(), 16 * 1024 * 1024)?)
                })
                .map_err(|e| e.to_string())?;
            let Some(ImportedGltf::Animated { buffers, images }) = imported else {
                if sources.contains(id) {
                    return Err(format!("{} has no animation rig.", id.0));
                }
                continue;
            };
            let asset = parse_skin(&raw, &buffers)?;
            models.revisions.insert(id.clone(), asset.clone());
            if visible.contains(id) {
                for image in &images {
                    retained_pixels = retained_pixels
                        .checked_add(image.rgba().len())
                        .filter(|&n| n <= 256 * 1024 * 1024)
                        .ok_or("Model texture budget exceeded.")?;
                }
                models.skins.insert(
                    id.0.clone(),
                    Skin {
                        asset,
                        images,
                        skinned_lod: None,
                    },
                );
            }
        }
        // The durable string stays identical to Play. Checkpointing projects
        // the typed runtime mirror back out of the portable document.
        for (node, asset) in bindings {
            graph
                .insert_component(node, ModelInstance { asset })
                .map_err(|e| e.to_string())?;
        }
        models.validate(graph)?;
        models.prepare(graph, 0.)?.publish(graph)?;
        Ok(models)
    }

    fn validate(&self, graph: &SceneGraph) -> Result<(), String> {
        locomotion::validate_scene(graph, &self.revisions).map_err(|e| e.to_string())?;
        let mut owners = 0;
        for (node, instance) in graph.components::<ModelInstance>() {
            if self.revisions.contains_key(&instance.asset) {
                owners += 1;
                if owners > voxy_model_runtime::animation_runtime::MAX_OWNERS {
                    return Err("Too many animated model owners.".into());
                }
                if graph
                    .component::<StandaloneModelPart>(node)
                    .map_err(|e| e.to_string())?
                    .is_some_and(|part| part.node != u32::MAX)
                {
                    return Err("Animated models require a whole-model owner.".into());
                }
            }
        }
        for node in graph
            .components::<ModelRetarget>()
            .map(|(node, _)| node)
            .chain(
                graph
                    .components::<voxy_model::ModelAnimation>()
                    .map(|(node, _)| node),
            )
            .chain(
                graph
                    .components::<voxy_gameplay::ModelFootPlacement>()
                    .map(|(node, _)| node),
            )
        {
            let instance = graph
                .component::<ModelInstance>(node)
                .map_err(|e| e.to_string())?
                .ok_or("Animation needs a model owner.")?;
            if !self.revisions.contains_key(&instance.asset) {
                return Err("Animation needs a rigged model.".into());
            }
        }
        Ok(())
    }

    pub fn get(&self, asset: &str) -> Option<&Skin> {
        self.skins.get(asset)
    }
    pub(crate) fn static_lod(&self, asset: &str) -> Option<&Arc<super::lod::StaticLodAsset>> {
        self.static_lods.get(&AssetId(asset.to_owned()))
    }
    pub fn prepare(&self, scene: &SceneGraph, dt: f64) -> Result<ModelGraphBatch, String> {
        ModelGraphBatch::prepare(scene, dt, |node| {
            let id = asset_id(scene, node)?;
            self.get(id)
                .map(|skin| skin.asset.clone())
                .ok_or_else(|| format!("Missing decoded graph model {id}."))
        })
    }
    pub fn check_slot(authored: &LoadedScene, loaded: &LoadedScene) -> Result<(), String> {
        if authored.graph.components::<String>().count()
            != loaded.graph.components::<String>().count()
        {
            return Err("Model set changed in slot.".into());
        }
        for (node, id) in authored.graph.components::<String>() {
            let restored = authored
                .reserved_identity(node)
                .and_then(|identity| loaded.reserved_node(identity))
                .ok_or("Model owner changed in slot.")?;
            if loaded
                .graph
                .component::<String>(restored)
                .map_err(|e| e.to_string())?
                != Some(id)
                || !voxy_model_runtime::same_binding(&authored.graph, node, &loaded.graph, restored)
                    .map_err(|e| e.to_string())?
            {
                return Err("Model differs from project binding.".into());
            }
        }
        if authored.graph.components::<Graph>().count()
            != loaded.graph.components::<Graph>().count()
        {
            return Err("Model graph set changed in slot.".into());
        }
        for (node, binding) in authored.graph.components::<Graph>() {
            let target = authored
                .reserved_identity(node)
                .and_then(|id| loaded.reserved_node(id))
                .ok_or("Model graph owner changed in slot.")?;
            if loaded
                .graph
                .component::<Graph>(target)
                .map_err(|e| e.to_string())?
                .is_none_or(|g| g.document() != binding.document())
                || asset_id(&authored.graph, node)? != asset_id(&loaded.graph, target)?
            {
                return Err("Model graph differs from project binding.".into());
            }
        }
        Ok(())
    }
}
