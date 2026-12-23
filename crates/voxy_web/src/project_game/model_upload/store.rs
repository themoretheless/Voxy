//! Uploaded models that stay resident between the scenes of one package.
//!
//! The store shares GPU buffers with the scene on screen and never charges
//! idle models to it, so budgets and level-of-detail choices see exactly what a
//! freshly loaded scene would. One device and one package own a store.
use super::super::{Gpu, ModelPartComponent, ProjectModel, error};
use super::{ProjectLod, UploadBudget, load_model};
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};
use voxy_assets::{AssetId, AssetLocations, ResourcePackage};
use voxy_presentation::SceneCache;
use voxy_render::SceneSkinner;
use voxy_scene::SceneGraph;
use wasm_bindgen::JsValue;

/// Asset and optional glTF node.
type ModelKey = (AssetId, Option<u32>);

#[derive(Debug)]
struct StoredModel {
    model: ProjectModel,
    geometry: u64,
    bounds: u64,
}

#[derive(Debug, Default)]
pub(crate) struct ModelStore {
    cache: SceneCache<ModelKey, StoredModel>,
    /// Skin sources and poses of every scene belong to one skinner.
    pub(crate) skinner: Option<Rc<SceneSkinner>>,
}

pub(crate) struct SceneModels {
    pub(crate) whole: BTreeMap<AssetId, ProjectModel>,
    pub(crate) parts: BTreeMap<(AssetId, u32), ProjectModel>,
    pub(crate) remaining_geometry: u64,
}

impl SceneModels {
    fn insert(&mut self, (asset, part): ModelKey, model: ProjectModel) {
        match part {
            None => self.whole.insert(asset, model),
            Some(node) => self.parts.insert((asset, node), model),
        };
    }
}

impl ModelStore {
    /// The models `graph` draws, uploading only what is not resident yet.
    pub(crate) fn enter_scene(
        &mut self,
        package: &ResourcePackage,
        assets: &AssetLocations,
        graph: &SceneGraph,
        gpu: Gpu<'_>,
    ) -> Result<SceneModels, JsValue> {
        let mut budget = UploadBudget::new();
        let mut scene = SceneModels {
            whole: BTreeMap::new(),
            parts: BTreeMap::new(),
            remaining_geometry: 0,
        };
        self.cache.begin_scene();
        let mut keys = Vec::new();
        let mut seen = BTreeSet::new();
        for (owner, model) in graph.components::<String>() {
            let part = graph
                .component::<ModelPartComponent>(owner)
                .map_err(error)?
                .map(|part| part.node);
            // Expanded-hierarchy containers (`u32::MAX`) draw nothing; children
            // carry concrete part indices and render imported node meshes.
            if part == Some(u32::MAX) {
                continue;
            }
            let key = (AssetId(model.clone()), part);
            if seen.insert(key.clone()) {
                // Whatever this scene needs is no longer idle.
                self.cache.get(&key, &());
                keys.push(key);
            }
        }
        // Budgets are charged in scene order, as if every model were loaded.
        for key in keys {
            let stored = self.cache.peek(&key);
            // Without room for its depth bounds a fresh upload would omit some.
            if let Some(stored) = stored.filter(|stored| stored.bounds <= budget.bounds) {
                budget.charge(stored.geometry)?;
                budget.bounds -= stored.bounds;
                let model = stored.model.share();
                scene.insert(key, model);
                continue;
            }
            // Free memory step by step before the uploads that may need it.
            self.cache.trim(budget.geometry);
            let before = budget;
            let model = match self.load(package, assets, &key, gpu, &mut budget) {
                Err(_) if self.cache.idle_bytes() > 0 => {
                    // Models nobody draws must never cost the scene an upload.
                    self.cache.trim(0);
                    budget = before;
                    self.load(package, assets, &key, gpu, &mut budget)?
                }
                result => result?,
            };
            // The depth bounds that did not fit this scene may fit the next.
            if !budget.bounds_skipped {
                let geometry = before.geometry - budget.geometry;
                let bounds = before.bounds - budget.bounds;
                let decoded = budget.decoded - before.decoded;
                let bytes = geometry + bounds + decoded + model.texture_bytes();
                let stored = StoredModel {
                    model: model.share(),
                    geometry,
                    bounds,
                };
                self.cache.insert(key.clone(), stored, (), bytes);
            }
            budget.bounds_skipped = false;
            scene.insert(key, model);
        }
        self.trim(budget.geometry);
        scene.remaining_geometry = budget.geometry;
        Ok(scene)
    }

    /// Keep only the idle models that fit what the running scene leaves free.
    pub(crate) fn trim(&mut self, remaining_geometry: u64) {
        self.cache.trim(remaining_geometry);
    }

    fn load(
        &mut self,
        package: &ResourcePackage,
        assets: &AssetLocations,
        (asset, part): &ModelKey,
        gpu: Gpu<'_>,
        budget: &mut UploadBudget,
    ) -> Result<ProjectModel, JsValue> {
        let source = assets
            .source(asset)
            .ok_or_else(|| error(format!("missing model {}", asset.0)))?;
        load_model(
            package,
            source,
            *part,
            gpu.renderer,
            gpu.device,
            gpu.queue,
            budget,
            &mut self.skinner,
        )
    }
}

impl ProjectModel {
    /// The same resources as they were right after the upload.
    fn share(&self) -> Self {
        let part_lods = self.part_lods.iter();
        Self {
            parts: self.parts.clone(),
            animation: self.animation.clone(),
            lod: self.lod.as_ref().map(ProjectLod::share),
            part_lods: part_lods.map(|(node, lod)| (*node, lod.share())).collect(),
        }
    }

    fn texture_bytes(&self) -> u64 {
        let mut seen = BTreeSet::new();
        self.parts
            .iter()
            .filter_map(|part| part.texture.as_ref())
            .filter(|texture| seen.insert(Rc::as_ptr(texture)))
            .map(|texture| texture.allocation_bytes())
            .sum()
    }
}
